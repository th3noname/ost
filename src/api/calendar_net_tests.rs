// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The calendar's requests against the local test server
//! ([`crate::test_support::MockServer`]): what Graph, Teams' middle tier,
//! the chat service and Outlook on the web are sent, and how their answers
//! (and failures) are read.

use super::*;
use crate::test_support::{self as ts, MockServer, Reply, Request};
use serde_json::{Value, json};

const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";
const OWA: &str = "https://outlook.office.com/owa/service.svc?action=";
const OWS: &str = "https://outlook.office.com/ows/";
const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";
const MAIL: &str = "test.user@example.test";

/// A personal account (Teams free): its middle tier takes the access token
/// and the Skype token.
fn personal_config() -> crate::config::Config {
    let mut c = ts::signed_in_config();
    c.set_identity(crate::identity::AccountIdentity {
        kind: crate::identity::AccountKind::Personal,
        mri: "8:live:.cid.abc123".into(),
        object_id: "00000000-0000-0000-0000-000000abc123".into(),
        tenant_id: None,
        display_name: Some("Pat Personal".into()),
        upn: Some("pat@outlook.test".into()),
    });
    c
}

/// A work account signed in through Teams web (Outlook's actions work).
fn web(server: &MockServer) -> TeamsClient {
    server.mint_tokens();
    server.sign_in_with(ts::signed_in_web_config())
}

/// An Outlook action's request JSON, from its URL-encoded header or its body.
fn owa_json(r: &Request) -> Value {
    match r.header("x-owa-urlpostdata") {
        Some(d) => serde_json::from_str(&crate::text::percent_decode_strict(d).unwrap()).unwrap(),
        None => r.json(),
    }
}

fn owa_ok() -> Value {
    json!({"Body": {"ResponseClass": "Success", "ResponseMessages": {"Items": [{"ResponseCode": "NoError"}]}}})
}

fn form(start: &str, end: &str) -> MeetingForm {
    MeetingForm {
        subject: " Plan ".into(),
        start: start.into(),
        end: end.into(),
        time_zone: "PacificSt".into(),
        ..Default::default()
    }
}

fn me() -> Me {
    Me {
        name: "Test User".into(),
        mail: MAIL.into(),
        mri: format!("8:orgid:{}", ts::ME_OID),
    }
}

fn one(server: &MockServer, method: &str, prefix: &str) -> Request {
    let got: Vec<Request> = server
        .requests_to(prefix)
        .into_iter()
        .filter(|r| r.method == method)
        .collect();
    assert_eq!(got.len(), 1, "{method} {prefix}: {got:?}");
    got.into_iter().next().unwrap()
}

#[tokio::test]
async fn calendar_view_reads_every_graph_page_and_marks_your_channel_meetings() {
    let server = MockServer::start();
    let client = server.sign_in();
    let uid = format!(
        "{{\"uid\":\"8:orgid:{}\",\"cid\":\"19:abc@thread.tacv2\"}}",
        ts::ME_OID
    );
    let first = json!({
        "value": [{
            "id": "E1", "subject": "Design review", "isOrganizer": false,
            "start": {"dateTime": "2026-12-01T18:00:00.0000000"},
            "end": {"dateTime": "2026-12-01T18:30:00.0000000"},
            "organizer": {"emailAddress": {"name": "Team", "address": "team@example.test"}},
            "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/19%3aabc%40thread.tacv2/1700000000000?context=%7b%7d"},
            "attendees": [
                {"type": "required", "emailAddress": {"name": "Me Myself", "address": MAIL}, "status": {"response": "none"}},
                {"type": "required", "emailAddress": {"name": "Team", "address": "TEAM@example.test"}}
            ],
            "singleValueExtendedProperties": [{"id": "x", "value": uid}],
        }],
        "@odata.nextLink": format!("{GRAPH}/me/calendarView?startDateTime=a&$skip=1"),
    });
    server.on("GET", &format!("{GRAPH}/me/calendarView"), move |r| {
        if r.query("$skip").is_some() {
            Reply::json(
                200,
                json!({"value": [{"id": "E2", "subject": "Lunch", "isAllDay": true,
                    "start": {"dateTime": "2026-12-02T00:00:00.0000000"},
                    "end": {"dateTime": "2026-12-03T00:00:00.0000000"},
                    "responseStatus": {"response": "tentativelyAccepted"}}]}),
            )
        } else {
            Reply::json(200, first.clone())
        }
    });
    let events = calendar_view(&client, "2026-12-01T00:00:00Z", "2026-12-08T00:00:00Z")
        .await
        .unwrap();
    let sent = server.requests_to(&format!("{GRAPH}/me/calendarView"));
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].header("authorization"), Some("Bearer test-graph"));
    assert_eq!(sent[0].header("prefer"), Some("IdType=\"ImmutableId\""));
    assert_eq!(sent[0].query("$top").as_deref(), Some("250"));
    assert_eq!(
        sent[0].query("startDateTime").as_deref(),
        Some("2026-12-01T00:00:00Z")
    );
    assert!(
        sent[0]
            .query("$expand")
            .unwrap()
            .contains(super::super::channel_meetings::TEAMS_PROPERTY)
    );
    assert_eq!(sent[1].query("$skip").as_deref(), Some("1"));
    // (No Outlook view without the browser sign-in.)
    assert!(server.requests_to(OWA).is_empty());
    assert_eq!(events.len(), 2);
    let e = &events[0];
    assert_eq!(e.start_utc, "2026-12-01T18:00:00Z");
    assert_eq!(e.channel_id, "19:abc@thread.tacv2");
    assert_eq!(e.channel_message_id, "1700000000000");
    assert!(e.is_organizer);
    assert_eq!(e.group_address, "team@example.test");
    assert_eq!(e.organizer, "Me Myself");
    assert_eq!(e.organizer_address, MAIL);
    assert_eq!(e.attendees.len(), 1, "the team isn't an attendee");
    let lunch = &events[1];
    assert!(lunch.is_all_day);
    assert_eq!(lunch.start_utc, "2026-12-02T00:00:00");
    assert_eq!(lunch.response, "tentativelyAccepted");
    assert!(lunch.response_requested);

    // A Graph failure is the caller's error.
    server.json(
        "GET",
        &format!("{GRAPH}/me/calendarView"),
        503,
        json!({"error": {"code": "ServiceUnavailable"}}),
    );
    let err = calendar_view(&client, "a", "b").await.unwrap_err();
    assert!(format!("{err:#}").contains("503"), "{err:#}");
}

#[tokio::test]
async fn calendar_view_adds_what_outlooks_own_view_knows() {
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "GET",
        &format!("{GRAPH}/me/calendarView"),
        200,
        json!({"value": [{"id": "AAkALg_x-y", "subject": "Hold"}, {"id": "Other", "subject": "Plain"}]}),
    );
    server.json(
        "POST",
        &format!("{OWA}GetCalendarView"),
        200,
        json!({"Body": {"Items": [{
            "ItemId": {"Id": ews_id("AAkALg_x-y")},
            "IsMeeting": true,
            "EventPollMetadata": "Type:OrganizerHold|VoteType:Yes",
            "CalendarEventClassifications": ["DeskBooking"],
            "RequestedAttendanceMode": "InPersonRequired",
            "CharmId": 57,
            "Charm": "None",
        }]}}),
    );
    let events = calendar_view(&client, "2026-12-01T00:00:00Z", "2026-12-02T00:00:00.5Z")
        .await
        .unwrap();
    let hold = &events[0];
    assert_eq!(hold.is_meeting, Some(true));
    assert_eq!(hold.poll_hold, "OrganizerHold");
    assert_eq!(hold.poll_vote, "Yes");
    assert!(hold.is_desk_booking);
    assert_eq!(hold.attendance_mode, "InPersonRequired");
    assert_eq!(hold.charm, "57");
    assert_eq!(events[1].is_meeting, None);

    let r = one(&server, "POST", &format!("{OWA}GetCalendarView"));
    assert!(r.url.ends_with("&app=Calendar"));
    assert!(r.header("authorization").unwrap().starts_with("Bearer "));
    assert_eq!(r.header("action"), Some("GetCalendarView"));
    assert_eq!(r.header("x-owa-actionsource"), Some("GetCalendarView"));
    assert_eq!(r.header("x-req-source"), Some("Calendar"));
    assert_eq!(r.header("x-owa-hosted-ux"), Some("true"));
    assert_eq!(r.header("x-owa-host-app"), Some("teams_desktop"));
    assert_eq!(r.header("x-tenantid"), Some(ts::TENANT));
    assert_eq!(
        r.header("x-anchormailbox").unwrap(),
        format!("OID:{}@{}", ts::ME_OID, ts::TENANT)
    );
    assert_eq!(r.header("user-agent"), Some(OWA_USER_AGENT));
    assert!(r.body.is_empty(), "a small request goes in the header");
    let body = owa_json(&r);
    assert_eq!(body["Body"]["RangeStart"], "2026-12-01T00:00:00.000");
    assert_eq!(body["Body"]["RangeEnd"], "2026-12-02T00:00:00.000");
    assert_eq!(body["Body"]["CalendarId"]["BaseFolderId"]["Id"], "calendar");

    // Outlook failing leaves Graph's events as they are.
    server.json(
        "POST",
        &format!("{OWA}GetCalendarView"),
        500,
        json!({"Body": {"ResponseClass": "Error", "MessageText": "busy"}}),
    );
    let events = calendar_view(&client, "a", "b").await.unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].is_meeting, None);
    assert!(events[0].charm.is_empty());
}

#[tokio::test]
async fn a_personal_calendar_is_read_from_the_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    server.json(
        "GET",
        &format!("{MT}/v2.0/me/calendars/default/calendarView"),
        200,
        json!({"value": [
            {"objectId": "O1", "subject": "Call", "startTime": "2026-11-27T19:00:00+00:00",
             "endTime": "2026-11-27T19:30:00+00:00", "myResponseType": "Accept", "showAs": "Busy",
             "eventType": "Occurrence", "isPrivate": true, "categories": ["Red", 3],
             "skypeTeamsMeetingUrl": "https://teams.live.com/meet/123",
             "skypeTeamsDataObject": {"cid": "19:meeting_x@thread.v2"}},
            {"objectId": "O2", "subject": "Holiday", "isAllDayEvent": true,
             "startTime": "2026-11-27T00:00:00+00:00", "endTime": "2026-11-28T00:00:00+00:00",
             "myResponseType": "Organizer", "eventType": "RecurringMaster"},
            {"objectId": "O3", "myResponseType": "Declined", "startTime": "not a time",
             "skypeTeamsDataObject": {"cid": "8:live:someone"}}
        ]}),
    );
    let events = calendar_view(&client, "2026-11-27T00:00:00Z", "2026-11-28T00:00:00Z")
        .await
        .unwrap();
    let r = one(
        &server,
        "GET",
        &format!("{MT}/v2.0/me/calendars/default/calendarView"),
    );
    assert_eq!(
        r.query("StartDate").as_deref(),
        Some("2026-11-27T00:00:00Z")
    );
    assert_eq!(r.query("EndDate").as_deref(), Some("2026-11-28T00:00:00Z"));
    assert_eq!(r.query("shouldDecryptData").as_deref(), Some("false"));
    assert_eq!(r.header("authorization"), Some("Bearer test-access"));
    assert_eq!(r.header("x-skypetoken"), Some("test-skype"));
    assert!(server.requests_to(GRAPH).is_empty());
    assert_eq!(events.len(), 3);
    let call = &events[0];
    assert_eq!(call.id, "O1");
    assert_eq!(call.start_utc, "2026-11-27T19:00:00Z");
    assert_eq!(call.response, "accepted");
    assert_eq!(call.show_as, "busy");
    assert_eq!(call.event_type, "occurrence");
    assert_eq!(call.sensitivity, "private");
    assert_eq!(call.categories, ["Red"]);
    assert_eq!(call.chat_id, "19:meeting_x@thread.v2");
    assert_eq!(
        call.join_url.as_deref(),
        Some("https://teams.live.com/meet/123")
    );
    let holiday = &events[1];
    assert!(holiday.is_all_day);
    assert_eq!(holiday.start_utc, "2026-11-27T00:00:00");
    assert_eq!(holiday.end_utc, "2026-11-28T00:00:00");
    assert_eq!(holiday.response, "organizer");
    assert_eq!(holiday.event_type, "seriesMaster");
    assert_eq!(holiday.sensitivity, "normal");
    assert!(holiday.join_url.is_none());
    assert_eq!(events[2].response, "declined");
    assert_eq!(events[2].start_utc, "not a time");
    assert!(events[2].chat_id.is_empty());

    server.json(
        "GET",
        &format!("{MT}/v2.0/me/calendars/default/calendarView"),
        401,
        json!({}),
    );
    let err = calendar_view(&client, "a", "b").await.unwrap_err();
    assert!(format!("{err:#}").contains("Calendar"), "{err:#}");
}

#[tokio::test]
async fn a_personal_events_page_delete_and_removal_go_to_the_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    let ev = format!("{MT}/v2.0/me/calendars/events/O1");
    server.json(
        "GET",
        &ev,
        200,
        json!({"value": {
            "objectId": "O1",
            "bodyContent": "<p>Agenda</p><script>alert(1)</script>",
            "teamsVtcConferenceId": "123",
            "isReminderSet": true, "reminderMinutesBeforeStart": 5,
            "isResponseRequested": false,
            "attendees": [
                {"type": "Organizer", "name": "Pat", "address": "pat@outlook.test"},
                {"type": "Required", "name": "Ann", "address": "ann@x.test", "status": {"response": "Accepted"}},
                {"type": "Optional", "name": "Bo", "mri": "8:live:.cid.000ca2", "response": "Tentative"},
                {"type": "Required", "name": "Cy", "address": "cy@x.test", "response": "Decline"}
            ]
        }}),
    );
    let d = event_detail(&client, "", "O1").await.unwrap();
    let r = one(&server, "GET", &ev);
    assert_eq!(r.header("authorization"), Some("Bearer test-access"));
    assert_eq!(r.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(d["id"], "O1");
    assert!(d["body_html"].as_str().unwrap().contains("Agenda"));
    assert!(!d["body_html"].as_str().unwrap().contains("script"));
    assert_eq!(d["conference_id"], "123");
    assert_eq!(d["reminder"], 5);
    assert_eq!(d["response_requested"], false);
    let people = d["attendees"].as_array().unwrap();
    assert_eq!(people.len(), 3, "the organizer isn't listed");
    assert_eq!(people[0]["response"], "accepted");
    assert_eq!(people[1]["response"], "tentativelyAccepted");
    assert_eq!(people[1]["mri"], "8:live:.cid.ca2");
    assert_eq!(people[1]["kind"], "optional");
    assert_eq!(people[2]["response"], "declined");

    // Delete (cancel) and Remove from calendar.
    server.on("DELETE", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });
    delete_event(&client, "O1").await.unwrap();
    personal_remove_from_calendar(&client, "UID-1")
        .await
        .unwrap();
    let gone = server.requests_to(&format!("{MT}/v2.0/me/calendars/events/"));
    let deletes: Vec<&Request> = gone.iter().filter(|r| r.method == "DELETE").collect();
    assert_eq!(deletes.len(), 2);
    assert_eq!(
        deletes[0].path(),
        "/api/mt/amer/v2.0/me/calendars/events/O1"
    );
    assert_eq!(
        deletes[1].path(),
        "/api/mt/amer/v2.0/me/calendars/events/UID-1"
    );
    assert_eq!(deletes[1].header("x-skypetoken"), Some("test-skype"));
    assert!(delete_event(&client, "").await.is_err());
    assert!(personal_remove_from_calendar(&client, "").await.is_err());
    server.on("DELETE", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(403)
    });
    let err = delete_event(&client, "O1").await.unwrap_err();
    assert!(err.to_string().contains("wasn't cancelled (403"), "{err}");
    let err = personal_remove_from_calendar(&client, "O1")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("wasn't removed (403"), "{err}");
}

#[tokio::test]
async fn a_personal_events_settings_and_edits_are_put_back_whole() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    server.json(
        "GET",
        &format!("{MT}/v2.0/me/calendars/events/O1"),
        200,
        json!({"objectId": "O1", "subject": "Call", "showAs": "Busy", "isPrivate": false,
               "seriesMasterId": "M1", "startTime": "2026-12-08T18:00:00+00:00",
               "bodyContent": "<p>old</p>", "organizerAddress": "pat@outlook.test",
               "attendees": [{"type": "Required", "address": "ann@x.test", "name": "Ann"},
                             {"type": "Required", "mri": "8:live:.cid.000ca2", "name": "Bo"}]}),
    );
    server.json(
        "GET",
        &format!("{MT}/v2.0/me/calendars/events/M1"),
        200,
        json!({"objectId": "M1", "subject": "Call", "startTime": "2026-12-01T18:00:00+00:00",
               "eventType": "RecurringMaster", "eventRecurrencePattern": {"type": "Weekly"},
               "eventRecurrenceRange": {"startDate": "2026-12-01"}, "attendees": []}),
    );
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });

    // The tile menu's settings.
    assert!(
        patch_event(&client, "O1", &json!({"subject": "ignored"}))
            .await
            .unwrap_err()
            .to_string()
            .contains("Nothing to change")
    );
    patch_event(
        &client,
        "O1",
        &json!({"showAs": "tentative", "sensitivity": "private", "isReminderOn": false,
                "responseRequested": true, "categories": ["Blue"], "reminderMinutesBeforeStart": 30}),
    )
    .await
    .unwrap();
    let put = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/events/O1"));
    assert_eq!(put.query("isOnlineMeeting").as_deref(), Some("false"));
    let ev = &put.json()["updatedCalendarEvent"];
    assert_eq!(ev["objectId"], "O1");
    assert_eq!(ev["subject"], "Call");
    assert_eq!(ev["showAs"], "Tentative");
    assert_eq!(ev["isPrivate"], true);
    assert_eq!(ev["isReminderSet"], false);
    assert_eq!(ev["isResponseRequested"], true);
    assert_eq!(ev["categories"], json!(["Blue"]));
    assert_eq!(ev["reminderMinutesBeforeStart"], 30);

    // Edit: this and following isn't Teams free's.
    let mut f = form("2026-12-08T10:00:00-08:00", "2026-12-08T10:30:00-08:00");
    f.scope = "following".into();
    assert!(send_event_update(&client, "O1", &f).await.is_err());
    // This event: the form on the event, the invitees it never loaded kept.
    f.scope = String::new();
    f.attendees = vec![FormAttendee {
        address: "new@x.test".into(),
        name: "New".into(),
        kind: "Required".into(),
        ..Default::default()
    }];
    send_event_update(&client, "O1", &f).await.unwrap();
    let puts = server.requests_to(&format!("{MT}/v2.0/me/calendars/events/O1"));
    let ev = puts.last().unwrap().json()["updatedCalendarEvent"].clone();
    assert_eq!(ev["subject"], "Plan");
    assert_eq!(ev["organizerName"], "Pat Personal");
    assert_eq!(ev["organizerAddress"], "pat@outlook.test");
    assert_eq!(ev["objectId"], "O1");
    assert_eq!(ev["bodyContent"], "<p>old</p>");
    assert!(ev.get("clientOptimisticEventId").is_none());
    let addresses: Vec<String> = ev["attendees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            a["address"]
                .as_str()
                .or(a["mri"].as_str())
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    assert!(
        addresses.contains(&"new@x.test".to_string()),
        "{addresses:?}"
    );
    assert!(
        addresses.contains(&"ann@x.test".to_string()),
        "{addresses:?}"
    );
    assert!(
        addresses.contains(&"8:live:.cid.ca2".to_string()),
        "{addresses:?}"
    );
    // All events: the series' own event, on its first date.
    f.scope = "series".into();
    send_event_update(&client, "O1", &f).await.unwrap();
    let put = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/events/M1"));
    let ev = &put.json()["updatedCalendarEvent"];
    assert_eq!(ev["objectId"], "M1");
    assert_eq!(ev["eventType"], "RecurringMaster");
    assert_eq!(ev["eventRecurrencePattern"]["type"], "Weekly");
    assert!(
        ev["startTime"].as_str().unwrap().starts_with("2026-12-01T"),
        "{}",
        ev["startTime"]
    );

    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(500)
    });
    f.scope = String::new();
    let err = send_event_update(&client, "O1", &f).await.unwrap_err();
    assert!(err.to_string().contains("wasn't updated (500"), "{err}");
    let err = patch_event(&client, "O1", &json!({"showAs": "busy"}))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("wasn't updated (500"), "{err}");
}

#[tokio::test]
async fn work_events_are_made_changed_and_deleted_through_graph() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("POST", &format!("{GRAPH}/me/events"), |r| {
        let b = r.json();
        Reply::json(
            201,
            json!({"id": "NEW1", "subject": b["subject"], "start": b["start"], "end": b["end"],
                   "isOnlineMeeting": b["isOnlineMeeting"],
                   "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/19%3ameeting_a%40thread.v2/0"}}),
        )
    });
    let e = create_event(
        &client,
        "  Sync ",
        "2026-12-01T18:00:00Z",
        "2026-12-01T18:30:00Z",
        &["ann@x.test".into(), "not an address".into()],
        true,
    )
    .await
    .unwrap();
    assert_eq!(e.id, "NEW1");
    assert_eq!(e.subject, "Sync");
    assert_eq!(e.start_utc, "2026-12-01T18:00:00Z");
    assert!(e.is_online_meeting);
    assert!(e.channel_id.is_empty(), "a meeting chat isn't a channel");
    let b = one(&server, "POST", &format!("{GRAPH}/me/events")).json();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-01T18:00:00", "timeZone": "UTC"})
    );
    assert_eq!(b["attendees"].as_array().unwrap().len(), 1);
    assert_eq!(b["attendees"][0]["emailAddress"]["address"], "ann@x.test");
    assert_eq!(b["onlineMeetingProvider"], "teamsForBusiness");
    assert!(
        create_event(&client, "x", "soon", "later", &[], false)
            .await
            .is_err()
    );

    server.on("PATCH", &format!("{GRAPH}/me/events/"), |_| {
        Reply::json(200, json!({}))
    });
    update_event(
        &client,
        "E-1_=",
        "",
        "2026-12-01T19:00:00Z",
        "2026-12-01T19:30:00Z",
    )
    .await
    .unwrap();
    let b = one(&server, "PATCH", &format!("{GRAPH}/me/events/E-1_=")).json();
    assert_eq!(b["subject"], "New meeting");
    assert!(b.get("attendees").is_none(), "invitees stay as they are");
    assert!(b.get("isOnlineMeeting").is_none());

    patch_event(
        &client,
        "E2",
        &json!({"showAs": "free", "categories": ["Red"], "hideAttendees": true, "subject": "no"}),
    )
    .await
    .unwrap();
    let b = one(&server, "PATCH", &format!("{GRAPH}/me/events/E2")).json();
    assert_eq!(
        b,
        json!({"showAs": "free", "categories": ["Red"], "hideAttendees": true})
    );
    assert!(
        patch_event(&client, "../me", &json!({"showAs": "free"}))
            .await
            .is_err()
    );
    // A dragged event: only its new times.
    patch_event(
        &client,
        "E4",
        &json!({"start": {"dateTime": "2026-12-10T19:00:00", "timeZone": "UTC", "x": 1},
                "end": {"dateTime": "2026-12-10T19:30:00", "timeZone": "UTC"}}),
    )
    .await
    .unwrap();
    let b = one(&server, "PATCH", &format!("{GRAPH}/me/events/E4")).json();
    assert_eq!(
        b,
        json!({"start": {"dateTime": "2026-12-10T19:00:00", "timeZone": "UTC"},
               "end": {"dateTime": "2026-12-10T19:30:00", "timeZone": "UTC"}})
    );
    assert!(
        patch_event(
            &client,
            "E4",
            &json!({"start": {"dateTime": "soon", "timeZone": "UTC"}})
        )
        .await
        .is_err()
    );

    server.on("DELETE", &format!("{GRAPH}/me/events/"), |_| {
        Reply::status(204)
    });
    delete_event(&client, "E3").await.unwrap();
    one(&server, "DELETE", &format!("{GRAPH}/me/events/E3"));
    assert!(delete_event(&client, "a/b").await.is_err());
    server.on("DELETE", &format!("{GRAPH}/me/events/"), |_| {
        Reply::status(404)
    });
    assert!(delete_event(&client, "E3").await.is_err());
}

#[tokio::test]
async fn your_calendars_and_your_groups_calendars_from_graph() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/me/calendars"),
        200,
        json!({"value": [
            {"id": "C1", "name": "Calendar", "isDefaultCalendar": true, "canShare": true, "hexColor": "",
             "owner": {"address": MAIL}},
            {"id": "C2", "name": "Holidays", "hexColor": "#ff0000"}
        ]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/memberOf/microsoft.graph.group"),
        200,
        json!({"value": [
            {"id": "g1", "displayName": "Team A", "groupTypes": ["Unified"]},
            {"id": "g2", "displayName": "Hidden", "groupTypes": ["Unified"]},
            {"id": "g3", "displayName": "Security", "groupTypes": []}
        ]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/groups/g1?"),
        200,
        json!({"hideFromOutlookClients": false}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/groups/g2?"),
        200,
        json!({"hideFromOutlookClients": true}),
    );
    let cals = calendars(&client).await.unwrap();
    let ids: Vec<&str> = cals.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["C1", "C2", "group:g1"]);
    assert!(cals[0].is_default && cals[0].can_share);
    assert_eq!(cals[0].section_kind, "mine");
    assert_eq!(cals[1].color, "#ff0000");
    assert_eq!(cals[2].name, "Team A");
    assert_eq!(cals[2].section, "Groups");
    let m = one(&server, "GET", &format!("{GRAPH}/me/memberOf/"));
    assert_eq!(m.query("$top").as_deref(), Some("100"));
    assert_eq!(
        one(&server, "GET", &format!("{GRAPH}/groups/g1?"))
            .query("$select")
            .as_deref(),
        Some("hideFromOutlookClients")
    );
    // No groups when Graph can't list them; no calendars at all is an error.
    server.json("GET", &format!("{GRAPH}/me/memberOf/"), 403, json!({}));
    assert_eq!(calendars(&client).await.unwrap().len(), 2);
    server.json("GET", &format!("{GRAPH}/me/calendars"), 500, json!({}));
    assert!(calendars(&client).await.is_err());
}

#[tokio::test]
async fn with_the_browser_sign_in_the_pane_is_outlooks_groups() {
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "GET",
        &format!("{GRAPH}/me/calendars"),
        200,
        json!({"value": [
            {"id": "AAMk-a_b", "name": "Calendar", "isDefaultCalendar": true, "canShare": true},
            {"id": "AAMkOther", "name": "Birthdays"},
            {"id": "AAMkLost", "name": "Not in Outlook"},
            {"id": "AAMkTheirs", "name": "Ann", "owner": {"address": "ann@x.test"}}
        ]}),
    );
    server.json(
        "POST",
        &format!("{OWA}GetCalendarFoldersV2"),
        200,
        json!({"CalendarGroups": [
            {"GroupType": 0, "GroupId": "G0", "GroupName": "My calendars", "Calendars": [
                {"CalendarName": "Calendar", "IsDefaultCalendar": true, "CalendarFolderId": {"Id": "AAMk/a+b=="}, "HexColor": 0},
                {"CalendarName": "Birthdays", "CalendarFolderId": {"Id": "zz"}, "HexColor": 5, "HexColorString": "#00ff00"},
                {"CalendarName": "Web", "CalendarFolderId": {"Id": "AAMk/web"}}
            ]},
            {"GroupType": 2, "GroupId": "G2", "GroupName": "People's calendars", "Calendars": [
                {"__type": "LinkedCalendarEntry:#Exchange", "CalendarName": "Ann", "OwnerEmailAddress": "Ann@X.test"},
                {"__type": "LinkedCalendarEntryV2:#Exchange", "CalendarName": "Ann again", "OwnerEmailAddress": "ann@x.test"},
                {"__type": "LinkedCalendarEntry:#Exchange", "CalendarName": "Me", "OwnerEmailAddress": MAIL}
            ]},
            {"GroupType": 7, "GroupId": "G7", "GroupName": "Team: Boss", "Calendars": [{"CalendarName": "Nowhere"}]}
        ]}),
    );
    server.json(
        "POST",
        &format!("{OWA}GetUserUnifiedGroups"),
        200,
        json!({"Body": {"GroupsSets": [
            {"Groups": [{"ExternalDirectoryObjectId": "g1", "DisplayName": "Team A", "SmtpAddress": "a@x.test", "MailboxGuid": "m1"}]},
            {"Groups": [
                {"ExternalDirectoryObjectId": "G1", "DisplayName": "Team A", "SmtpAddress": "a@x.test", "MailboxGuid": "m1"},
                {"ExternalDirectoryObjectId": "g2", "DisplayName": "No mailbox", "SmtpAddress": "b@x.test"}
            ]}
        ]}}),
    );
    let cals = calendars(&client).await.unwrap();
    let ids: Vec<(&str, &str)> = cals
        .iter()
        .map(|c| (c.id.as_str(), c.section_kind.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            ("AAMk-a_b", "mine"),
            ("AAMkOther", "mine"),
            ("AAMk-web", "mine"),
            ("linked:ann@x.test", "people"),
            ("AAMkLost", "mine"),
            ("group:g1", "groups"),
        ],
        "{cals:?}"
    );
    assert!(cals[0].can_share);
    assert_eq!(cals[1].color, "#00ff00");
    assert_eq!(cals[3].section, "People's calendars");
    assert_eq!(
        owa_json(&one(&server, "POST", &format!("{OWA}GetUserUnifiedGroups")))["Body"]["RequestedGroupsSets"]
            [0]["FilterType"],
        1
    );
    assert!(
        server
            .requests_to(&format!("{GRAPH}/me/memberOf"))
            .is_empty()
    );

    // Outlook without sets (or failing): Graph's groups, Graph's list.
    server.json(
        "POST",
        &format!("{OWA}GetUserUnifiedGroups"),
        200,
        json!({"Body": {}}),
    );
    server.json(
        "POST",
        &format!("{OWA}GetCalendarFoldersV2"),
        500,
        json!({}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/memberOf/"),
        200,
        json!({"value": [{"id": "g9", "displayName": "Nine", "groupTypes": ["Unified"]}]}),
    );
    let cals = calendars(&client).await.unwrap();
    assert_eq!(cals.len(), 5);
    assert_eq!(cals[4].id, "group:g9", "{cals:?}");
}

#[tokio::test]
async fn other_calendars_views_and_free_busy() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/calendar/getSchedule"),
        200,
        json!({"value": [{"scheduleItems": [
            {"subject": "Busy thing", "location": "Room 1", "status": "tentative", "isPrivate": true,
             "start": {"dateTime": "2026-12-01T18:00:00.0000000"}, "end": {"dateTime": "2026-12-01T19:00:00Z"}},
            {"start": {"dateTime": ""}, "end": {}}
        ]}]}),
    );
    let events = calendar_view_of(
        &client,
        "linked:ann@x.test",
        "2026-12-01T00:00:00Z",
        "2026-12-02T00:00:00Z",
    )
    .await
    .unwrap();
    let b = one(&server, "POST", &format!("{GRAPH}/me/calendar/getSchedule")).json();
    assert_eq!(b["schedules"], json!(["ann@x.test"]));
    assert_eq!(
        b["startTime"],
        json!({"dateTime": "2026-12-01T00:00:00", "timeZone": "UTC"})
    );
    assert_eq!(b["availabilityViewInterval"], 30);
    assert_eq!(events.len(), 2);
    assert!(events[0].free_busy);
    assert_eq!(events[0].calendar_id, "linked:ann@x.test");
    assert_eq!(events[0].start_utc, "2026-12-01T18:00:00Z");
    assert_eq!(events[0].end_utc, "2026-12-01T19:00:00Z");
    assert_eq!(events[0].show_as, "tentative");
    assert_eq!(events[0].sensitivity, "private");
    assert_eq!(events[1].show_as, "busy");
    assert_eq!(events[1].start_utc, "");
    for bad in ["linked:", "linked:nobody", "linked:a@b/c"] {
        assert!(
            calendar_view_of(&client, bad, "a", "b").await.is_err(),
            "{bad}"
        );
    }

    server.json(
        "GET",
        &format!("{GRAPH}/groups/0a1b-2c/calendarView"),
        200,
        json!({"value": [{"id": "GE1", "subject": "Team thing"}]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/calendars/CAL1/calendarView"),
        200,
        json!({"value": [{"id": "CE1"}, {"id": "CE2"}]}),
    );
    let g = calendar_view_of(&client, "group:0a1b-2c", "s", "e")
        .await
        .unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].calendar_id, "group:0a1b-2c");
    let c = calendar_view_of(&client, "CAL1", "s", "e").await.unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c[1].calendar_id, "CAL1");
    let r = one(
        &server,
        "GET",
        &format!("{GRAPH}/me/calendars/CAL1/calendarView"),
    );
    assert_eq!(r.query("startDateTime").as_deref(), Some("s"));
    assert_eq!(r.query("endDateTime").as_deref(), Some("e"));
    for bad in ["group:", "group:x y", "a/b"] {
        assert!(
            calendar_view_of(&client, bad, "a", "b").await.is_err(),
            "{bad}"
        );
    }

    // A calendar of your own.
    server.json(
        "POST",
        &format!("{GRAPH}/me/calendars"),
        201,
        json!({"id": "NEWCAL"}),
    );
    assert_eq!(create_calendar(&client, "Side").await.unwrap(), "NEWCAL");
    assert_eq!(
        one(&server, "POST", &format!("{GRAPH}/me/calendars")).json(),
        json!({"name": "Side"})
    );
    server.on("DELETE", &format!("{GRAPH}/me/calendars/"), |_| {
        Reply::status(204)
    });
    delete_calendar(&client, "NEWCAL").await.unwrap();
    one(&server, "DELETE", &format!("{GRAPH}/me/calendars/NEWCAL"));
    assert!(delete_calendar(&client, "../x").await.is_err());
}

#[tokio::test]
async fn events_by_ical_uid_and_their_bodies() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/me/events?$filter="),
        200,
        json!({"value": [{"id": "EV1", "subject": "Weekly",
            "body": {"content": "<p>Join</p>"},
            "recurrence": {"pattern": {"type": "weekly"}}}]}),
    );
    let ev = event_by_ical_uid(&client, "040000008200E0'7")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ev.subject, "Weekly");
    assert_eq!(ev.body_html, "<p>Join</p>");
    assert_eq!(ev.recurrence.unwrap()["pattern"]["type"], "weekly");
    let r = &server.requests_to(&format!("{GRAPH}/me/events?$filter="))[0];
    assert_eq!(
        r.query("$filter").as_deref(),
        Some("iCalUId eq '040000008200E0''7'")
    );
    assert_eq!(r.query("$top").as_deref(), Some("1"));
    assert_eq!(
        event_id_by_ical_uid(&client, "u@google.com").await.unwrap(),
        "EV1"
    );
    for bad in ["", ".", "..", "a\nb"] {
        assert!(event_by_ical_uid(&client, bad).await.is_err(), "{bad:?}");
        assert!(event_id_by_ical_uid(&client, bad).await.is_err(), "{bad:?}");
    }
    server.json(
        "GET",
        &format!("{GRAPH}/me/events?$filter="),
        200,
        json!({"value": []}),
    );
    assert!(event_by_ical_uid(&client, "x").await.unwrap().is_none());
    assert_eq!(event_id_by_ical_uid(&client, "x").await.unwrap(), "");

    server.json(
        "GET",
        &format!("{GRAPH}/me/events/EV1?"),
        200,
        json!({"body": {"content": "<p>Dial in</p>"}}),
    );
    assert_eq!(event_body(&client, "EV1").await.unwrap(), "<p>Dial in</p>");
    assert_eq!(
        one(&server, "GET", &format!("{GRAPH}/me/events/EV1?"))
            .query("$select")
            .as_deref(),
        Some("body")
    );
    assert!(event_body(&client, "EV1?x").await.is_err());
}

#[tokio::test]
async fn an_invitations_page_names_its_teams_meetings_organizer() {
    let server = MockServer::start();
    let client = server.sign_in();
    let organizer = "01c4860d-5776-4b16-8736-6a739fcc8b34";
    let props = json!({"cid": "19:meeting_x@thread.v2", "uid": null, "private": true}).to_string();
    let event = |is_organizer: bool| {
        json!({"id": "EV1", "body": {"content": ""}, "isOrganizer": is_organizer,
               "organizer": {"emailAddress": {"name": "OST Test 3", "address": "ost-test3@x.test"}},
               "singleValueExtendedProperties": [{"id": "p", "value": props}]})
    };
    server.json("GET", &format!("{GRAPH}/me/events/EV1?"), 200, event(false));
    server.json(
        "GET",
        &format!("{GRAPH}/users/ost-test3%40x.test"),
        200,
        json!({"id": organizer, "displayName": "OST Test 3", "mail": "ost-test3@x.test"}),
    );
    let d = event_detail(&client, "", "EV1").await.unwrap();
    let r = one(&server, "GET", &format!("{GRAPH}/me/events/EV1?"));
    assert!(r.query("$select").unwrap().contains("isOrganizer"));
    let u = one(&server, "GET", &format!("{GRAPH}/users/"));
    assert_eq!(u.query("$select").as_deref(), Some("id,displayName,mail"));
    assert_eq!(d["teams_organizer"]["mri"], format!("8:orgid:{organizer}"));
    assert_eq!(d["teams_organizer"]["name"], "OST Test 3");
    assert_eq!(d["teams_organizer"]["address"], "ost-test3@x.test");
    assert_eq!(d["teams_thread"], "19:meeting_x@thread.v2");

    // Your own meeting: no lookup (the page has you).
    server.json("GET", &format!("{GRAPH}/me/events/EV1?"), 200, event(true));
    let d = event_detail(&client, "", "EV1").await.unwrap();
    assert_eq!(d["teams_organizer"], Value::Null);
    assert_eq!(server.requests_to(&format!("{GRAPH}/users/")).len(), 1);

    // An organizer Graph can't name (another tenant's): none.
    server.json("GET", &format!("{GRAPH}/me/events/EV1?"), 200, event(false));
    server.json("GET", &format!("{GRAPH}/users/"), 404, json!({}));
    let d = event_detail(&client, "", "EV1").await.unwrap();
    assert_eq!(d["teams_organizer"], Value::Null);
}

#[tokio::test]
async fn an_events_page_reads_its_series_and_channel_organizer() {
    let server = MockServer::start();
    let client = server.sign_in();
    let organizer = "9f0e1d2c-3b4a-5968-7766-554433221100";
    let props = format!("{{\"uid\":\"{organizer}\",\"cid\":\"19:chan@thread.tacv2\"}}");
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/OCC1?"),
        200,
        json!({"id": "OCC1", "type": "occurrence", "seriesMasterId": "M1",
               "body": {"content": "<b>Hi</b><img src=x onerror=alert(1)>"},
               "onlineMeeting": {"conferenceId": "998877"},
               "createdDateTime": "2026-11-01T10:00:00Z",
               "isReminderOn": false, "responseRequested": false, "hideAttendees": true,
               "isAllDay": false, "showAs": "busy",
               "attendees": [{"type": "required", "emailAddress": {"name": "Ann", "address": "ann@x.test"},
                   "status": {"response": "accepted"},
                   "proposedNewTime": {"start": {"dateTime": "2026-12-01T18:00:00.0000000", "timeZone": "UTC"},
                                       "end": {"dateTime": "2026-12-01T18:30:00", "timeZone": "Pacific Standard Time"}}}],
               "singleValueExtendedProperties": [{"id": "p", "value": props}]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/M1?"),
        200,
        json!({"recurrence": {"pattern": {"type": "daily", "interval": 1}}}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/users/{organizer}"),
        200,
        json!({"displayName": "Olive Organizer", "mail": "olive@x.test"}),
    );
    let d = event_detail(&client, "", "OCC1").await.unwrap();
    let r = one(&server, "GET", &format!("{GRAPH}/me/events/OCC1?"));
    assert_eq!(r.header("prefer"), Some("IdType=\"ImmutableId\""));
    assert!(r.query("$select").unwrap().contains("recurrence"));
    assert!(
        r.query("$expand")
            .unwrap()
            .contains("singleValueExtendedProperties")
    );
    let m = one(&server, "GET", &format!("{GRAPH}/me/events/M1?"));
    assert_eq!(m.query("$select").as_deref(), Some("recurrence"));
    assert_eq!(d["recurrence"]["pattern"]["type"], "daily");
    assert_eq!(d["teams_organizer"]["name"], "Olive Organizer");
    assert_eq!(d["teams_organizer"]["address"], "olive@x.test");
    assert_eq!(d["teams_organizer"]["mri"], format!("8:orgid:{organizer}"));
    assert_eq!(d["conference_id"], "998877");
    assert_eq!(d["teams_thread"], "19:chan@thread.tacv2");
    assert_eq!(d["reminder"], -1);
    assert_eq!(d["response_requested"], false);
    assert_eq!(d["hide_attendees"], true);
    assert_eq!(d["show_as"], "busy");
    assert_eq!(d["created"], "2026-11-01T10:00:00Z");
    assert!(!d["body_html"].as_str().unwrap().contains("onerror"));
    assert_eq!(d["attendees"][0]["proposed_start"], "2026-12-01T18:00:00Z");
    assert!(d["attendees"][0].get("proposed_end").is_none());

    // A team's calendar: its own ids (no immutable ids), and an organizer
    // Graph can't name.
    server.json(
        "GET",
        &format!("{GRAPH}/groups/abc-1/events/GE1?"),
        200,
        json!({"body": {"content": ""}, "singleValueExtendedProperties": [{"id": "p", "value": props}],
               "recurrence": {"pattern": {}}}),
    );
    server.json("GET", &format!("{GRAPH}/users/"), 404, json!({}));
    let d = event_detail(&client, "group:abc-1", "GE1").await.unwrap();
    let r = one(&server, "GET", &format!("{GRAPH}/groups/abc-1/events/GE1?"));
    assert_eq!(r.header("prefer"), None);
    assert_eq!(d["reminder"], 15);
    assert_eq!(d["teams_organizer"]["name"], Value::Null);
    assert_eq!(d["recurrence"]["pattern"], json!({}));
    assert!(event_detail(&client, "group:", "GE1").await.is_err());
    assert!(event_detail(&client, "", "x/y").await.is_err());
}

#[tokio::test]
async fn answers_without_the_browser_sign_in_go_to_teams_calendar_service() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });
    let ev = RsvpTarget {
        id: "E1".into(),
        ical_uid: "040000008200E00074C5B7101A82E008".into(),
        event_type: "occurrence".into(),
        start_utc: "2026-12-01T18:00:00Z".into(),
    };
    respond(&client, &ev, "Follow", true, "  see you  ")
        .await
        .unwrap();
    let r = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/events/"));
    assert_eq!(
        r.path(),
        "/api/mt/amer/v2.0/me/calendars/events/040000008200E00074C5B7101A82E008/respond"
    );
    assert_eq!(r.query("eventType").as_deref(), Some("Occurrence"));
    assert_eq!(
        r.query("eventStartDateTime").as_deref(),
        Some("2026-12-01T18:00:00.000Z")
    );
    assert!(r.header("authorization").unwrap().starts_with("Bearer "));
    assert_eq!(r.header("x-skypetoken"), None);
    assert_eq!(
        r.json(),
        json!({"responseType": "TentativelyAccept", "sendResponse": true, "comment": "see you", "attendance": "Follow"})
    );
    for (answer, kind, ty, want) in [
        ("Accept", "seriesMaster", "RecurringMaster", "Accept"),
        ("Decline", "exception", "Exception", "Decline"),
        ("Tentative", "singleInstance", "Single", "TentativelyAccept"),
    ] {
        let ev = RsvpTarget {
            event_type: kind.into(),
            ..ev.clone()
        };
        respond(&client, &ev, answer, false, "").await.unwrap();
        let sent = server.requests_to(&format!("{MT}/v2.0/me/calendars/events/"));
        let last = sent.last().unwrap();
        assert_eq!(last.query("eventType").as_deref(), Some(ty));
        assert_eq!(last.json()["responseType"], want);
        assert_eq!(last.json()["attendance"], "None");
    }
    // An all-day event's start (its floating local midnight) is sent as
    // that midnight in UTC, not left empty.
    let all_day = RsvpTarget {
        start_utc: "2026-12-01T00:00:00".into(),
        ..ev.clone()
    };
    respond(&client, &all_day, "Accept", false, "")
        .await
        .unwrap();
    let sent = server.requests_to(&format!("{MT}/v2.0/me/calendars/events/"));
    let want = crate::clock::format(
        crate::api::calendar::event_instant("2026-12-01T00:00:00").unwrap(),
        "%Y-%m-%dT%H:%M:%S.000Z",
    );
    assert_eq!(
        sent.last().unwrap().query("eventStartDateTime").as_deref(),
        Some(want.as_str())
    );
    assert!(respond(&client, &ev, "Maybe", true, "").await.is_err());
    let bad = RsvpTarget {
        ical_uid: String::new(),
        ..ev.clone()
    };
    assert!(respond(&client, &bad, "Accept", true, "").await.is_err());
    // No proposals without Outlook.
    assert!(
        propose_new_time(
            &client,
            &ev,
            "Tentative",
            "2026-12-01T10:00:00-08:00",
            "2026-12-01T11:00:00-08:00",
            true,
            ""
        )
        .await
        .unwrap_err()
        .to_string()
        .contains("browser sign-in")
    );
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::text(409, "conflict here")
    });
    let err = respond(&client, &ev, "Accept", true, "").await.unwrap_err();
    assert!(err.to_string().contains("conflict here"), "{err}");
}

#[tokio::test]
async fn a_personal_accounts_answer_goes_to_its_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });
    let ev = RsvpTarget {
        id: "O1".into(),
        ..Default::default()
    };
    respond(&client, &ev, "Tentative", false, " ok ")
        .await
        .unwrap();
    let r = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/events/"));
    assert_eq!(r.path(), "/api/mt/amer/v2.0/me/calendars/events/O1/respond");
    assert_eq!(r.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(
        r.json(),
        json!({"responseType": "TentativelyAccept", "sendResponse": false, "comment": "ok"})
    );
    // No Follow and no proposals for this account; an id is needed.
    assert!(respond(&client, &ev, "Follow", true, "").await.is_err());
    assert!(
        respond_with_time(
            &client,
            &ev,
            "Decline",
            true,
            "",
            Some((
                crate::clock::parse_rfc3339("2026-12-01T10:00:00Z").unwrap(),
                crate::clock::parse_rfc3339("2026-12-01T11:00:00Z").unwrap()
            ))
        )
        .await
        .is_err()
    );
    let none = RsvpTarget::default();
    assert!(respond(&client, &none, "Accept", true, "").await.is_err());
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::text(403, "ErrorAccountSuspend")
    });
    let err = respond(&client, &ev, "Accept", true, "").await.unwrap_err();
    assert!(
        err.to_string()
            .contains("(403 Forbidden): ErrorAccountSuspend"),
        "{err}"
    );
}

#[tokio::test]
async fn with_the_browser_sign_in_answers_go_to_teams_calendar_service_first() {
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "GET",
        &format!("{GRAPH}/me/mailboxSettings/timeZone"),
        200,
        json!({"value": "Pacific Standard Time"}),
    );
    server.json(
        "POST",
        &format!("{OWA}RespondToCalendarEvent"),
        200,
        owa_ok(),
    );
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });
    let ev = RsvpTarget {
        id: "AAkA-b_c".into(),
        ical_uid: "040000008200E00074C5B7101A82E008".into(),
        event_type: "singleInstance".into(),
        start_utc: "2026-12-01T18:00:00Z".into(),
    };
    // Teams' calendar service answers: Outlook isn't asked.
    respond(&client, &ev, "Accept", true, " ok ").await.unwrap();
    let r = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/events/"));
    assert_eq!(
        r.path(),
        "/api/mt/amer/v2.0/me/calendars/events/040000008200E00074C5B7101A82E008/respond"
    );
    assert_eq!(
        r.json(),
        json!({"responseType": "Accept", "sendResponse": true, "comment": "ok", "attendance": "None"})
    );
    assert!(
        server
            .requests_to(&format!("{OWA}RespondToCalendarEvent"))
            .is_empty()
    );

    // The service refusing it: Outlook answers instead.
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(500)
    });
    respond(&client, &ev, "Follow", false, "").await.unwrap();
    let b = owa_json(&one(
        &server,
        "POST",
        &format!("{OWA}RespondToCalendarEvent"),
    ));
    assert_eq!(b["Body"]["EventId"]["Id"], "AAkA/b+c");
    assert_eq!(b["Body"]["Response"], "Tentative");
    assert_eq!(b["Body"]["Attendance"], 3);
    assert_eq!(
        server
            .requests_to(&format!("{MT}/v2.0/me/calendars/events/"))
            .last()
            .unwrap()
            .json()["attendance"],
        "Follow"
    );
}

#[tokio::test]
async fn an_answer_the_service_may_have_taken_isnt_sent_again_through_outlook() {
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "POST",
        &format!("{OWA}RespondToCalendarEvent"),
        200,
        owa_ok(),
    );
    // The request reaches the service and the connection drops before its
    // answer (a timeout or a lost connection, as OST sees it).
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::hang_up()
    });
    let ev = RsvpTarget {
        id: "AAkA-b_c".into(),
        ical_uid: "040000008200E00074C5B7101A82E008".into(),
        event_type: "singleInstance".into(),
        start_utc: "2026-12-01T18:00:00Z".into(),
    };
    // The event has this answer, given just now: done, and Outlook isn't
    // asked.
    let now = crate::clock::format(jiff::Timestamp::now(), "%Y-%m-%dT%H:%M:%SZ");
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/"),
        200,
        json!({"responseStatus": {"response": "accepted", "time": now}}),
    );
    respond(&client, &ev, "Accept", true, "").await.unwrap();
    let g = one(&server, "GET", &format!("{GRAPH}/me/events/"));
    assert_eq!(g.path(), "/v1.0/me/events/AAkA-b_c");
    assert_eq!(g.query("$select").as_deref(), Some("responseStatus"));
    // The same answer from before (an accepted invitation answered again
    // with a note): it doesn't say this one went; the error stands.
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/"),
        200,
        json!({"responseStatus": {"response": "accepted", "time": "2026-12-01T17:00:00Z"}}),
    );
    let err = respond(&client, &ev, "Accept", true, "see you")
        .await
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("may not have been sent"),
        "{err:#}"
    );
    // It hasn't: the error stands, and Outlook still isn't asked (a second
    // answer would mail the organizer twice).
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/"),
        200,
        json!({"responseStatus": {"response": "notResponded"}}),
    );
    let err = respond(&client, &ev, "Decline", true, "")
        .await
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("may not have been sent"),
        "{err:#}"
    );
    // Follow can't be told from a tentative answer there: the error, no
    // reading.
    let reads = server.requests_to(&format!("{GRAPH}/me/events/")).len();
    assert!(respond(&client, &ev, "Follow", true, "").await.is_err());
    assert_eq!(
        server.requests_to(&format!("{GRAPH}/me/events/")).len(),
        reads
    );
    assert_eq!(
        server
            .requests_to(&format!("{MT}/v2.0/me/calendars/events/"))
            .len(),
        4
    );
    assert!(
        server
            .requests_to(&format!("{OWA}RespondToCalendarEvent"))
            .is_empty()
    );
}

#[tokio::test]
async fn answers_and_proposals_through_outlook() {
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "GET",
        &format!("{GRAPH}/me/mailboxSettings/timeZone"),
        200,
        json!({"value": "Pacific Standard Time"}),
    );
    server.json(
        "POST",
        &format!("{OWA}RespondToCalendarEvent"),
        200,
        owa_ok(),
    );
    let ev = RsvpTarget {
        id: "AAkA-b_c".into(),
        ..Default::default()
    };
    respond(&client, &ev, "Follow", false, "a < b & c\nnext")
        .await
        .unwrap();
    let r = one(&server, "POST", &format!("{OWA}RespondToCalendarEvent"));
    let b = owa_json(&r);
    assert_eq!(b["Body"]["EventId"]["Id"], "AAkA/b+c");
    assert_eq!(b["Body"]["Response"], "Tentative");
    assert_eq!(b["Body"]["Attendance"], 3);
    assert_eq!(b["Body"]["SendResponse"], false);
    assert_eq!(
        b["Body"]["Notes"]["Value"],
        "<div>a &lt; b &amp; c<br>next</div>"
    );
    assert!(server.requests_to(MT).is_empty());

    // A proposal: Outlook's local times beside the answer.
    propose_new_time(
        &client,
        &ev,
        "Decline",
        "2026-12-01T10:00:00-08:00",
        "2026-12-01T11:00:00-08:00",
        true,
        "",
    )
    .await
    .unwrap();
    let sent = server.requests_to(&format!("{OWA}RespondToCalendarEvent"));
    let b = owa_json(sent.last().unwrap());
    assert_eq!(b["Body"]["Response"], "Decline");
    assert_eq!(b["Body"]["ProposedStartTime"], "2026-12-01T10:00:00.000");
    assert_eq!(b["Body"]["ProposedEndTime"], "2026-12-01T11:00:00.000");
    for (answer, start, end) in [
        ("Accept", "2026-12-01T10:00:00Z", "2026-12-01T11:00:00Z"),
        ("Decline", "2026-12-01T11:00:00Z", "2026-12-01T10:00:00Z"),
        ("Decline", "soon", "2026-12-01T10:00:00Z"),
        ("Decline", "2026-12-01T10:00:00Z", "later"),
    ] {
        assert!(
            propose_new_time(&client, &ev, answer, start, end, true, "")
                .await
                .is_err(),
            "{answer} {start} {end}"
        );
    }

    // Outlook refusing the proposal: Graph's decline sends it.
    server.json(
        "POST",
        &format!("{OWA}RespondToCalendarEvent"),
        200,
        json!({"Body": {"ResponseClass": "Error", "MessageText": "Not now"}}),
    );
    server.on("POST", &format!("{GRAPH}/me/events/"), |_| {
        Reply::status(202)
    });
    propose_new_time(
        &client,
        &ev,
        "Tentative",
        "2026-12-01T10:00:00-08:00",
        "2026-12-01T11:00:00-08:00",
        false,
        " later ",
    )
    .await
    .unwrap();
    let g = one(&server, "POST", &format!("{GRAPH}/me/events/"));
    assert_eq!(g.path(), "/v1.0/me/events/AAkA-b_c/tentativelyAccept");
    assert_eq!(
        g.json(),
        json!({"comment": "later", "sendResponse": false, "proposedNewTime": {
            "start": {"dateTime": "2026-12-01T18:00:00", "timeZone": "UTC"},
            "end": {"dateTime": "2026-12-01T19:00:00", "timeZone": "UTC"}}})
    );
    // An answer Outlook refuses is an error (no Graph fallback).
    let err = respond(&client, &ev, "Accept", true, "").await.unwrap_err();
    assert!(err.to_string().contains("Not now"), "{err}");
}

#[tokio::test]
async fn outlook_actions_are_checked_and_their_failures_read() {
    let server = MockServer::start();
    let _client = web(&server);
    assert!(owa_action("Get/../X", &json!({})).await.is_err());
    assert!(server.requests_to(OWA).is_empty());

    server.on("POST", &format!("{OWA}Empty"), |_| Reply::status(204));
    let err = owa_action("Empty", &json!({})).await.unwrap_err();
    assert!(err.to_string().contains("no answer (204)"), "{err}");

    server.json(
        "POST",
        &format!("{OWA}Faulty"),
        200,
        json!({"Body": {"ResponseClass": "Error", "FaultMessage": "fault!"}}),
    );
    let err = owa_action("Faulty", &json!({})).await.unwrap_err();
    assert!(err.to_string().contains("fault!"), "{err}");

    server.on("POST", &format!("{OWA}Broken"), |_| {
        Reply::text(500, "<html>oops</html>").header("x-owa-error", "Microsoft.Exchange.Oops")
    });
    let err = owa_action("Broken", &json!({})).await.unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("500"), "{msg}");
    assert!(
        msg.contains("Microsoft.Exchange.Oops <html>oops</html>"),
        "{msg}"
    );

    // A large request goes as the body (a picture in an event's details).
    server.json(
        "POST",
        &format!("{OWA}Big"),
        200,
        json!({"Body": {"ok": 1}}),
    );
    let big = json!({"Body": {"Html": "x ".repeat(3000)}});
    let v = owa_action("Big", &big).await.unwrap();
    assert_eq!(v["Body"]["ok"], 1);
    let r = one(&server, "POST", &format!("{OWA}Big"));
    assert!(r.header("x-owa-urlpostdata").is_none());
    assert_eq!(r.json(), big);
    assert_eq!(
        r.header("content-type"),
        Some("application/json; charset=utf-8")
    );
    // A small one in the header, a space as %20.
    server.json("POST", &format!("{OWA}Small"), 200, json!({}));
    owa_action("Small", &json!({"Id": "Pacific Standard Time"}))
        .await
        .unwrap();
    let r = one(&server, "POST", &format!("{OWA}Small"));
    let data = r.header("x-owa-urlpostdata").unwrap();
    assert!(data.contains("Pacific%20Standard%20Time"), "{data}");
    assert!(r.body.is_empty());
}

#[tokio::test]
async fn charms_and_cancellations_through_outlook() {
    let server = MockServer::start();
    let _client = web(&server);
    server.json("POST", &format!("{OWA}UpdateItem"), 200, owa_ok());
    set_charm("AAkA-1", 57).await.unwrap();
    let b = owa_json(&one(&server, "POST", &format!("{OWA}UpdateItem")));
    let change = &b["Body"]["ItemChanges"][0];
    assert_eq!(change["ItemId"]["Id"], "AAkA/1==");
    assert_eq!(change["Updates"][0]["Item"]["Charm"], 57);
    assert_eq!(
        b["Body"]["SendCalendarInvitationsOrCancellations"],
        "SendToNone"
    );
    assert!(set_charm("a b", 1).await.is_err());
    server.json(
        "POST",
        &format!("{OWA}UpdateItem"),
        200,
        json!({"Body": {"ResponseMessages": {"Items": [{"ResponseCode": "ErrorItemNotFound"}]}}}),
    );
    let err = set_charm("AAkA-1", 3).await.unwrap_err();
    assert!(err.to_string().contains("ErrorItemNotFound"), "{err}");

    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    let ev = json!({"id": "OCC-1", "series_master_id": "MASTER_1"});
    cancel_event(&ev, "series", "Sorry").await.unwrap();
    cancel_event(&ev, "occurrence", "").await.unwrap();
    let sent = server.requests_to(&format!("{OWA}CancelCalendarEvent"));
    assert_eq!(sent.len(), 2);
    let all = owa_json(&sent[0]);
    assert_eq!(all["Body"]["EventId"]["Id"], "MASTER+1");
    assert_eq!(all["Body"]["EventScope"], 3);
    assert_eq!(all["Body"]["Notes"]["Value"], "<div>Sorry</div>");
    let this = owa_json(&sent[1]);
    assert_eq!(this["Body"]["EventId"]["Id"], "OCC/1===");
    assert_eq!(this["Body"]["EventScope"], 1);
    assert!(cancel_event(&json!({"id": "a/b"}), "", "").await.is_err());
    server.json(
        "POST",
        &format!("{OWA}CancelCalendarEvent"),
        200,
        json!({"Body": {"ResponseCode": "ErrorCalendarIsCancelledForRemove"}}),
    );
    let err = cancel_event(&ev, "", "").await.unwrap_err();
    assert!(
        err.to_string().contains("ErrorCalendarIsCancelled"),
        "{err}"
    );
}

/// A cancel counts only when Outlook's answer says so (TASK-0836): a 200
/// without a ResponseCode (empty, a page, another shape) isn't a cancelled
/// meeting.
#[tokio::test]
async fn a_cancel_outlook_doesnt_confirm_is_a_failure() {
    let server = MockServer::start();
    let _client = web(&server);
    server.sequence(
        "POST",
        &format!("{OWA}CancelCalendarEvent"),
        vec![
            Reply::text(200, ""),
            Reply::bytes(200, "text/html", b"<html><body>Sign in</body></html>".to_vec()),
            Reply::json(200, json!({"Body": {"__type": "CancelCalendarEventResponse:#Exchange"}})),
            Reply::json(200, json!({"Body": {"ResponseClass": "Success", "ResponseCode": "NoError"}})),
            Reply::json(200, json!({"Body": {"ResponseMessages": {"Items": [{"ResponseClass": "Success", "ResponseCode": "NoError"}]}}})),
            Reply::json(200, json!({"Body": {"ResponseMessages": {"Items": [{"ResponseClass": "Warning", "ResponseCode": "ErrorItemNotFound"}]}}})),
        ],
    );
    let ev = json!({"id": "OCC-1"});
    for shape in ["an empty answer", "a page", "an answer without a code"] {
        let err = cancel_event(&ev, "", "").await.unwrap_err();
        assert!(
            err.to_string()
                .contains("Outlook didn't confirm that it could cancel the event"),
            "{shape}: {err}"
        );
    }
    cancel_event(&ev, "", "").await.unwrap();
    cancel_event(&ev, "", "").await.unwrap();
    let err = cancel_event(&ev, "", "").await.unwrap_err();
    assert!(
        err.to_string()
            .contains("Outlook didn't cancel the event: ErrorItemNotFound"),
        "{err}"
    );
    assert_eq!(
        server
            .requests_to(&format!("{OWA}CancelCalendarEvent"))
            .len(),
        6
    );
}

#[tokio::test]
async fn the_calendars_own_settings_live_in_outlooks_service() {
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "GET",
        &format!("{OWS}v1.0/OutlookOptions"),
        200,
        json!({"options": [{"feature": 3}, {"feature": "CalendarSurfaceOptions", "timeScaleSetting": 15, "numDaysInDayRange": 0}]}),
    );
    server.json(
        "GET",
        &format!("{OWS}v1/OutlookCloudSettings/settings/?settingname=calendar_filters"),
        200,
        json!([{"name": "Calendar_Filters", "value": "[[1,[\"Free\"]]]"}]),
    );
    server.json(
        "GET",
        &format!("{OWS}v1/OutlookCloudSettings/settings/?settingname=calendar_minimonthcount"),
        200,
        json!({"value": [{"name": "calendar_minimonthcount", "value": 2}]}),
    );
    // (Outlook writes it as text: "true" or "false".)
    server.json(
        "GET",
        &format!(
            "{OWS}v1/OutlookCloudSettings/settings/?settingname=onlinemeetings_enabledbydefault"
        ),
        200,
        json!([{"name": "OnlineMeetings_EnabledByDefault", "value": "True"}]),
    );
    server.json(
        "GET",
        &format!("{OWS}v1/SaveCalendarView"),
        200,
        json!({"savedViews": [{"id": "v1", "viewName": "Mine"}]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/mailboxSettings/workingHours"),
        200,
        json!({"daysOfWeek": ["monday"], "startTime": "08:00:00.0000000", "endTime": "17:00:00.0000000"}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/outlook/masterCategories"),
        200,
        json!({"value": [{"displayName": "Red category", "color": "preset0"}]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/calendar?"),
        200,
        json!({"id": "AAMk-a_b"}),
    );
    // Outlook's own week (Calendar settings), from its user configuration.
    server.json(
        "POST",
        &format!("{OWA}GetOwaUserConfiguration"),
        200,
        json!({"UserOptions": {"WeekStartDay": 1, "ShowWeekNumbers": true,
            "WorkingHours": {"WorkDays": 62, "WorkHoursStartTimeInMinutes": 540,
                "WorkHoursEndTimeInMinutes": 1080}}}),
    );
    let p = calendar_prefs(&client).await.unwrap();
    assert_eq!(p["week"]["weekStart"], 1);
    assert_eq!(p["week"]["weekNumbers"], true);
    assert_eq!(p["week"]["workDays"], json!([1, 2, 3, 4, 5]));
    assert_eq!(p["week"]["workStart"], 540);
    assert_eq!(p["week"]["workEnd"], 1080);
    assert_eq!(p["timeScale"], 15);
    assert_eq!(p["numDays"], 1, "0 is the default");
    assert_eq!(p["filters"], json!([[1, ["Free"]]]));
    assert_eq!(p["miniMonths"], 2);
    assert_eq!(p["onlineByDefault"], true);
    assert_eq!(p["savedViews"][0]["id"], "v1");
    assert_eq!(
        p["categories"],
        json!([{"name": "Red category", "color": "preset0"}])
    );
    assert_eq!(p["workingHours"]["days"], json!(["monday"]));
    assert_eq!(p["workingHours"]["start"], "08:00:00.0000000");
    assert_eq!(p["calendarId"], "AAMk/a+b");
    assert_eq!(p["objectId"], ts::ME_OID);
    assert_eq!(p["tenantId"], ts::TENANT);
    assert_eq!(p["copilot"], false);
    let r = one(&server, "GET", &format!("{OWS}v1.0/OutlookOptions"));
    assert_eq!(r.header("x-outlook-client"), Some("owa"));
    assert_eq!(r.header("x-req-source"), Some("Calendar"));
    assert_eq!(r.header("user-agent"), Some(OWA_USER_AGENT));
    assert_eq!(
        r.header("x-anchormailbox").unwrap(),
        format!("OID:{}@{}", ts::ME_OID, ts::TENANT)
    );
}

#[tokio::test]
async fn the_calendars_settings_have_defaults_when_nothing_answers() {
    let server = MockServer::start();
    let client = web(&server);
    // (Every Outlook and Graph read answers 404.)
    let p = calendar_prefs(&client).await.unwrap();
    assert_eq!(p["timeScale"], 30);
    assert_eq!(p["numDays"], 1);
    assert_eq!(p["filters"], Value::Null);
    assert_eq!(p["miniMonths"], 1);
    // (Not read: unknown.)
    assert_eq!(p["onlineByDefault"], Value::Null);
    assert_eq!(p["savedViews"], json!([]));
    assert_eq!(p["categories"], json!([]));
    assert_eq!(p["calendarId"], "");
    assert_eq!(p["workingHours"]["days"], Value::Null);
    // A mini month count out of range is ignored too.
    server.json(
        "GET",
        &format!("{OWS}v1/OutlookCloudSettings/settings/?settingname=calendar_minimonthcount"),
        200,
        json!([{"name": "calendar_minimonthcount", "value": "7"}]),
    );
    server.json(
        "GET",
        &format!("{OWS}v1/OutlookCloudSettings/settings/?settingname=calendar_filters"),
        200,
        json!([{"name": "calendar_filters", "value": null}]),
    );
    let p = calendar_prefs(&client).await.unwrap();
    assert_eq!(p["miniMonths"], 1);
    assert_eq!(p["filters"], Value::Null);
}

#[tokio::test]
async fn the_calendars_settings_are_saved_as_teams_saves_them() {
    let server = MockServer::start();
    let _client = web(&server);
    server.on("PATCH", OWS, |_| Reply::json(200, json!({})));
    server.on("POST", OWS, |_| Reply::json(201, json!({})));
    server.on("PUT", OWS, |_| Reply::json(200, json!({})));
    server.on("DELETE", OWS, |_| Reply::status(204));

    set_calendar_filters(&json!([[1, ["Free"]]])).await.unwrap();
    let r = one(
        &server,
        "PATCH",
        &format!("{OWS}v1/OutlookCloudSettings/settings/global"),
    );
    assert_eq!(
        r.json(),
        json!([{"itemClass": "RoamingSetting", "name": "calendar_filters", "scope": "global",
                "type": "JSON", "value": "[[1,[\"Free\"]]]"}])
    );

    assert!(set_mini_month_count(0).await.is_err());
    assert!(set_mini_month_count(3).await.is_err());
    set_mini_month_count(2).await.unwrap();
    let sent = server.requests_to(&format!("{OWS}v1/OutlookCloudSettings/settings/global"));
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].json()[0]["name"], "calendar_minimonthcount");
    assert_eq!(sent[1].json()[0]["type"], "Int");
    assert_eq!(sent[1].json()[0]["value"], "2");

    // Surface options: POSTed the first time (no options yet) ...
    set_surface_options(&json!({"timeScaleSetting": 60}))
        .await
        .unwrap();
    let r = one(
        &server,
        "POST",
        &format!("{OWS}v1.0/OutlookOptions/CalendarSurfaceOptions"),
    );
    let b = r.json();
    assert_eq!(b["options"], json!({"feature": 15, "timeScaleSetting": 60}));
    assert!(!b["correlationId"].as_str().unwrap().is_empty());
    // ... then PATCHed, the feature's other fields kept.
    server.json(
        "GET",
        &format!("{OWS}v1.0/OutlookOptions"),
        200,
        json!({"options": [{"feature": 15, "timeScaleSetting": 30, "numDaysInDayRange": 3,
            "lastModifiedDateTime": "2026-11-01T00:00:00Z", "createdDateTime": "x", "feature@odata.type": "#Int32"}]}),
    );
    set_surface_options(&json!({"numDaysInDayRange": 5}))
        .await
        .unwrap();
    let r = one(
        &server,
        "PATCH",
        &format!("{OWS}v1.0/OutlookOptions/CalendarSurfaceOptions"),
    );
    assert_eq!(
        r.json()["options"],
        json!({"feature": 15, "timeScaleSetting": 30, "numDaysInDayRange": 5})
    );

    // Saved views.
    let saved = save_calendar_view(&json!({"viewName": "Mine", "filterState": [[1, ["Free"]]]}))
        .await
        .unwrap();
    let id = saved["id"].as_str().unwrap().to_string();
    assert!(uuid::Uuid::parse_str(&id).is_ok(), "{id}");
    assert_eq!(saved["filterState"], "[[1,[\"Free\"]]]");
    assert_eq!(
        one(&server, "PUT", &format!("{OWS}v1/SaveCalendarView")).json(),
        saved
    );
    let kept = save_calendar_view(&json!({"id": "v1", "filterState": "x"}))
        .await
        .unwrap();
    assert_eq!(kept, json!({"id": "v1", "filterState": "x"}));
    delete_calendar_view("0a1b-2c").await.unwrap();
    one(
        &server,
        "DELETE",
        &format!("{OWS}v1/SaveCalendarView/0a1b-2c"),
    );
    for bad in ["", "v1", "../x"] {
        assert!(delete_calendar_view(bad).await.is_err(), "{bad}");
    }

    // Paths outside Outlook's service, and its failures.
    assert!(ows(reqwest::Method::GET, "/ows/x", None).await.is_err());
    assert!(ows(reqwest::Method::GET, "ows/../x", None).await.is_err());
    assert!(ows(reqwest::Method::GET, "owa/x", None).await.is_err());
    server.on("PATCH", OWS, |_| {
        Reply::text(400, "Requested scope doesn't match")
    });
    let err = set_calendar_filters(&json!([])).await.unwrap_err();
    assert!(err.to_string().contains("400"), "{err}");
    assert!(err.to_string().contains("scope doesn't match"), "{err}");
    // An answer that isn't JSON reads as null.
    server.on("GET", &format!("{OWS}v1/plain"), |_| {
        Reply::text(200, "fine")
    });
    assert_eq!(
        ows(reqwest::Method::GET, "ows/v1/plain", None)
            .await
            .unwrap(),
        Value::Null
    );
}

#[tokio::test]
async fn the_organizer_and_free_busy_as_teams_form_asks() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    // Known already: no request.
    let known = organizer(&client, &me()).await;
    assert_eq!(known.mail, MAIL);
    assert!(server.requests().is_empty());
    server.json(
        "GET",
        &format!("{GRAPH}/me?"),
        200,
        json!({"mail": "graph@x.test", "displayName": "Graph Name", "id": "abc"}),
    );
    let filled = organizer(&client, &Me::default()).await;
    assert_eq!(filled.mail, "graph@x.test");
    assert_eq!(filled.name, "Graph Name");
    assert_eq!(filled.mri, "8:orgid:abc");
    let partial = organizer(
        &client,
        &Me {
            name: "Kept".into(),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(partial.name, "Kept");
    assert_eq!(partial.mail, "graph@x.test");

    server.json(
        "PUT",
        &format!("{MT}/v2.0/me/calendars/schedules"),
        200,
        json!([
            {"userPrincipalName": "TEST.USER@example.test", "timeZone": "PacificSt", "freeBusyEvents": []},
            {"userPrincipalName": "ann@x.test", "freeBusyEvents": [
                {"startTime": "2026-12-01T09:00:00-08:00", "endTime": "2026-12-01T10:15:00-08:00", "freeBusyStatus": "Tentative"},
                {"startTime": "2026-12-01T10:00:00-08:00", "endTime": "2026-12-01T11:00:00-08:00", "freeBusyStatus": "Busy"},
                {"startTime": "2026-12-01T12:00:00-08:00", "endTime": "2026-12-01T13:00:00-08:00", "freeBusyStatus": "Oof"},
                {"startTime": "bad", "endTime": "2026-12-01T13:00:00-08:00", "freeBusyStatus": "Oof"}
            ]},
            {"userPrincipalName": "bo@x.test", "freeBusyEvents": [
                {"startTime": "2026-12-01T10:00:00-08:00", "endTime": "2026-12-01T10:30:00-08:00", "freeBusyStatus": "WorkingElsewhere"}
            ]}
        ]),
    );
    let (out, tz) = availability(
        &client,
        &me(),
        &[
            ("ann@x.test".into(), "Ann".into()),
            ("bo@x.test".into(), "Bo".into()),
        ],
        "2026-12-01T10:00:00-08:00",
        "2026-12-01T10:30:00-08:00",
    )
    .await
    .unwrap();
    assert_eq!(tz, "PacificSt");
    assert_eq!(out["test.user@example.test"], "Free");
    assert_eq!(out["ann@x.test"], "Busy");
    assert_eq!(out["bo@x.test"], "WorkingElsewhere");
    let b = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/schedules")).json();
    assert_eq!(b["attendees"][0]["type"], "Organizer");
    assert_eq!(b["attendees"][0]["address"], MAIL);
    assert_eq!(
        b["attendees"][1],
        json!({"type": "Required", "address": "ann@x.test", "name": "Ann", "role": "Admin"})
    );
    assert_eq!(b["numberOfDays"], 5);
    assert_eq!(b["requestType"], "AttendeeAvailabilityOnly");
    assert_eq!(b["meetingDurationInMinutes"], 30);
    assert_eq!(b["startDate"], "2026-12-01T08:00:00.000Z");
    assert_eq!(b["endTime"], "2026-12-06T08:00:00.000Z");
    assert!(
        availability(&client, &me(), &[], "soon", "2026-12-01T10:30:00-08:00")
            .await
            .is_err()
    );
    server.json(
        "PUT",
        &format!("{MT}/v2.0/me/calendars/schedules"),
        500,
        json!({}),
    );
    let err = availability(
        &client,
        &me(),
        &[],
        "2026-12-01T10:00:00-08:00",
        "2026-12-01T10:30:00-08:00",
    )
    .await
    .unwrap_err();
    assert!(format!("{err:#}").contains("Availability"), "{err:#}");
}

#[tokio::test]
async fn scheduling_sends_teams_forms_event() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "PUT",
        &format!("{MT}/v2.0/me/calendars/schedules"),
        200,
        json!([{"userPrincipalName": MAIL, "timeZone": "EasternSt"}]),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/me/calendarEvents/privateMeeting/schedulingService/create"),
        200,
        json!({"value": {"links": {"join": "https://teams.microsoft.com/l/meetup-join/x"}, "id": "SSE"}}),
    );
    server.on("POST", &format!("{MT}/v2.0/"), |r| {
        Reply::json(200, json!({"value": {"objectId": "OBJ", "echo": r.json()}}))
    });

    // A plain event, its zone asked of free/busy first.
    let mut f = form("2026-12-01T10:00:00-05:00", "2026-12-01T10:30:00-05:00");
    f.time_zone = String::new();
    let v = schedule(&client, &f, &me()).await.unwrap();
    assert_eq!(v["objectId"], "OBJ");
    let r = one(
        &server,
        "POST",
        &format!("{MT}/v2.0/me/calendars/default/events"),
    );
    assert_eq!(r.query("isOnlineMeeting").as_deref(), Some("false"));
    assert_eq!(r.query("shouldDecryptData").as_deref(), Some("true"));
    let ev = &r.json()["calendarEvent"];
    assert_eq!(ev["eventTimeZone"], "EasternSt");
    assert_eq!(ev["subject"], "Plan");
    assert_eq!(ev["isAppointment"], true);
    assert_eq!(ev["utcOffset"], -300);
    assert!(r.json().get("schedulingServiceEvent").is_none());
    assert!(server.requests_to(&format!("{MT}/beta/")).is_empty());

    // An online meeting: its Teams meeting first, then the event with it.
    let mut f = form("2026-12-01T10:00:00-08:00", "2026-12-01T10:30:00-08:00");
    f.online = true;
    f.attendees = vec![FormAttendee {
        address: "ann@x.test".into(),
        kind: "Optional".into(),
        ..Default::default()
    }];
    schedule(&client, &f, &me()).await.unwrap();
    let c = one(&server, "POST", &format!("{MT}/beta/"));
    assert_eq!(
        c.json(),
        json!({"isStreamEnabled": false, "meetingType": "Scheduled"})
    );
    let sent = server.requests_to(&format!("{MT}/v2.0/me/calendars/default/events"));
    let b = sent.last().unwrap().json();
    assert_eq!(b["schedulingServiceEvent"]["id"], "SSE");
    assert_eq!(b["calendarEvent"]["eventTimeZone"], "PacificSt");
    assert_eq!(b["calendarEvent"]["isAppointment"], false);
    assert_eq!(b["calendarEvent"]["attendees"][1]["type"], "Optional");
    assert_eq!(b["calendarEvent"]["attendees"][1]["name"], "ann@x.test");
    assert_eq!(
        sent.last().unwrap().query("isOnlineMeeting").as_deref(),
        Some("true")
    );
    // One made already (a personal account's Meeting options) isn't made again.
    f.scheduling_event = Some(json!({"id": "MADE"}));
    schedule(&client, &f, &me()).await.unwrap();
    assert_eq!(server.requests_to(&format!("{MT}/beta/")).len(), 1);
    let sent = server.requests_to(&format!("{MT}/v2.0/me/calendars/default/events"));
    assert_eq!(
        sent.last().unwrap().json()["schedulingServiceEvent"]["id"],
        "MADE"
    );

    // A channel meeting goes to its team's calendar.
    server.json(
        "GET",
        &format!("{GRAPH}/groups/0a1b-2c?"),
        200,
        json!({"mail": "team@x.test"}),
    );
    let mut f = form("2026-12-01T10:00:00-08:00", "2026-12-01T10:30:00-08:00");
    f.channel = Some(FormChannel {
        team_id: "0a1b-2c".into(),
        channel_id: "19:chan@thread.tacv2".into(),
        ..Default::default()
    });
    schedule(&client, &f, &me()).await.unwrap();
    let r = one(&server, "POST", &format!("{MT}/v2.0/groups/"));
    assert_eq!(
        r.path(),
        "/api/mt/amer/v2.0/groups/smtp:team@x.test/calendars/default/events"
    );
    assert_eq!(r.query("isOnlineMeeting").as_deref(), Some("true"));
    let ev = r.json();
    assert_eq!(ev["mailboxAddress"], "team@x.test");
    assert_eq!(
        ev["attendees"].as_array().unwrap().last().unwrap()["address"],
        "team@x.test"
    );
    let data: Value = serde_json::from_str(ev["skypeTeamsData"].as_str().unwrap()).unwrap();
    assert_eq!(data["cid"], "19:chan@thread.tacv2");
    f.channel.as_mut().unwrap().team_id = "nope!".into();
    assert!(schedule(&client, &f, &me()).await.is_err());
    server.json(
        "GET",
        &format!("{GRAPH}/groups/0a1b-2c?"),
        200,
        json!({"mail": null}),
    );
    f.channel.as_mut().unwrap().team_id = "0a1b-2c".into();
    assert!(
        schedule(&client, &f, &me())
            .await
            .unwrap_err()
            .to_string()
            .contains("no mailbox")
    );

    // The service refusing it.
    server.on("POST", &format!("{MT}/v2.0/"), |_| {
        Reply::text(400, "bad event")
    });
    let f = form("2026-12-01T10:00:00-08:00", "2026-12-01T10:30:00-08:00");
    let err = schedule(&client, &f, &me()).await.unwrap_err();
    assert!(err.to_string().contains("bad event"), "{err}");
    let bad = form("tomorrow", "2026-12-01T10:30:00-08:00");
    assert!(schedule(&client, &bad, &me()).await.is_err());
}

#[tokio::test]
async fn meet_now_and_new_personal_meetings() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    let create = format!("{MT}/beta/me/calendarEvents/privateMeeting/schedulingService/create");
    server.json(
        "POST",
        &create,
        200,
        json!({"value": {"links": {"join": "https://teams.live.com/meet/9988?p=abc"},
                         "groupContext": {"threadId": "19:meeting_nowabc@thread.v2"}}}),
    );
    let link = meet_now(&client, "Quick chat").await.unwrap();
    assert_eq!(link, "https://teams.live.com/meet/9988?p=abc");
    assert_eq!(
        meeting_thread_of(&link).as_deref(),
        Some("19:meeting_nowabc@thread.v2")
    );
    let r = one(&server, "POST", &create);
    assert_eq!(r.header("authorization"), Some("Bearer test-access"));
    assert_eq!(r.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(r.json()["meetingType"], "MeetNow");
    assert_eq!(r.json()["subject"], "Quick chat");
    assert_eq!(r.json()["unhideChatThread"], true);

    let made = personal_meeting_create(&client).await.unwrap();
    assert_eq!(
        made["links"]["join"],
        "https://teams.live.com/meet/9988?p=abc"
    );
    let sent = server.requests_to(&create);
    assert_eq!(
        sent.last().unwrap().json(),
        json!({"isStreamEnabled": false, "meetingType": "Scheduled"})
    );

    server.json("POST", &create, 200, json!({"value": {"links": {}}}));
    assert!(meet_now(&client, "x").await.is_err());
    assert!(personal_meeting_create(&client).await.is_err());
    server.json("POST", &create, 503, json!({}));
    assert!(meet_now(&client, "x").await.is_err());
    assert!(personal_meeting_create(&client).await.is_err());
}

#[tokio::test]
async fn your_meeting_links_from_the_chat_service() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", &format!("{CHAT}/v1/threads?"), |r| {
        let ids = r.query("threadIds").unwrap_or_default();
        let threads: Vec<Value> = ids
            .split(',')
            .enumerate()
            .map(|(i, id)| {
                let kind = if id.contains("sched") { "Scheduled" } else { "MeetNow" };
                let meeting = json!({"meetingType": kind, "isCancelled": id.contains("gone"),
                    "meetingJoinUrl": format!("https://teams.live.com/meet/{i}"),
                    "subject": "From meeting", "startTime": "2026-01-01T00:00:00Z"});
                let created = if id.contains("old") {
                    json!("not a number")
                } else {
                    json!((1_790_000_000_000i64 + id.len() as i64 * 1000).to_string())
                };
                json!({"id": id, "properties": {"meeting": meeting.to_string(),
                    "topic": if id.contains("topic") { "Named" } else { "" }, "createdat": created}})
            })
            .collect();
        Reply::json(200, json!({"threads": threads}))
    });
    let mut ids: Vec<String> = (0..21)
        .map(|i| format!("19:meeting_{}@thread.v2", "a".repeat(i + 1)))
        .collect();
    ids.extend([
        "19:meeting_sched@thread.v2".to_string(),
        "19:meeting_gone@thread.v2".to_string(),
        "19:meeting_topic@thread.v2".to_string(),
        "19:meeting_old@thread.v2".to_string(),
        "19:abc@thread.tacv2".to_string(),
        "19:meeting_x@thread.skype".to_string(),
    ]);
    let links = meeting_links(&client, &ids).await.unwrap();
    let sent = server.requests_to(&format!("{CHAT}/v1/threads?"));
    assert_eq!(sent.len(), 2, "20 threads a request");
    assert_eq!(sent[0].query("view").as_deref(), Some("msnp24Equivalent"));
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    assert_eq!(sent[0].query("threadIds").unwrap().split(',').count(), 20);
    assert!(!sent[1].query("threadIds").unwrap().contains("tacv2"));
    // 21 + topic + old (Scheduled and cancelled ones aren't links).
    assert_eq!(links.len(), 23);
    assert_eq!(links[0].thread_id, ids[20], "newest first");
    let topic = links
        .iter()
        .find(|l| l.thread_id.contains("topic"))
        .unwrap();
    assert_eq!(topic.title, "Named");
    let old = links.iter().find(|l| l.thread_id.contains("old")).unwrap();
    assert_eq!(old.title, "From meeting");
    assert_eq!(old.created, "2026-01-01T00:00:00Z");
    assert!(meeting_links(&client, &[]).await.unwrap().is_empty());
    server.json("GET", &format!("{CHAT}/v1/threads?"), 500, json!({}));
    assert!(meeting_links(&client, &ids[..1]).await.is_err());
}

#[tokio::test]
async fn a_meet_nows_chat_is_updated_as_teams_does() {
    let server = MockServer::start();
    let client = server.sign_in();
    let join = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_upd%40thread.v2/0?context=x";
    let thread = format!("{CHAT}/v1/threads/19%3Ameeting_upd%40thread.v2");
    server.json(
        "GET",
        &thread,
        200,
        json!({"properties": {"meeting": "{\"subject\":\"old\",\"meetingType\":\"Scheduled\",\"organizerId\":\"o\"}"}}),
    );
    server.on("PUT", &thread, |_| Reply::json(200, json!({})));
    update_instant_meeting(&client, join, " New title ", true)
        .await
        .unwrap();
    let get = one(&server, "GET", &thread);
    assert_eq!(get.query("view").as_deref(), Some("msnp24Equivalent"));
    let puts: Vec<Request> = server
        .requests_to(&thread)
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 2);
    assert_eq!(puts[0].query("name").as_deref(), Some("topic"));
    assert_eq!(puts[0].json(), json!({"topic": "New title"}));
    assert_eq!(puts[1].query("name").as_deref(), Some("meeting"));
    let m: Value = serde_json::from_str(puts[1].json()["meeting"].as_str().unwrap()).unwrap();
    assert_eq!(m["subject"], " New title ");
    assert_eq!(m["meetingType"], "MeetNow");
    assert_eq!(m["organizerId"], "o");
    assert!(m["startTime"].is_string());
    assert_eq!(m["startTime"], m["endTime"]);

    // A link to share: no start; a meeting property already an object.
    server.json(
        "GET",
        &thread,
        200,
        json!({"properties": {"meeting": {"subject": "x"}}}),
    );
    update_instant_meeting(&client, join, "Share", false)
        .await
        .unwrap();
    let puts = server.requests_to(&thread);
    let m: Value =
        serde_json::from_str(puts.last().unwrap().json()["meeting"].as_str().unwrap()).unwrap();
    assert!(m.get("startTime").is_none());
    server.json("GET", &thread, 200, json!({"properties": {}}));
    assert!(
        update_instant_meeting(&client, join, "x", true)
            .await
            .is_err()
    );
    server.json(
        "GET",
        &thread,
        200,
        json!({"properties": {"meeting": "{not json"}}),
    );
    assert!(
        update_instant_meeting(&client, join, "x", true)
            .await
            .is_err()
    );
    assert!(
        update_instant_meeting(&client, "https://example.test/", "x", true)
            .await
            .is_err()
    );
}

// TASK-0976: a Meet now's chat the chat service doesn't have yet (404 just
// after the meeting is made) is asked for again, then updated.
#[tokio::test]
async fn a_meet_nows_chat_not_there_yet_is_asked_for_again() {
    let server = MockServer::start();
    let client = server.sign_in();
    let join =
        "https://teams.microsoft.com/l/meetup-join/19%3ameeting_late%40thread.v2/0?context=x";
    let thread = format!("{CHAT}/v1/threads/19%3Ameeting_late%40thread.v2");
    let gets = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = gets.clone();
    server.on("GET", &thread, move |_| {
        if seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Reply::json(
                404,
                json!({"errorCode": 404, "message": "Thread not found"}),
            )
        } else {
            Reply::json(200, json!({"properties": {"meeting": {"subject": "x"}}}))
        }
    });
    server.on("PUT", &thread, |_| Reply::json(200, json!({})));
    update_instant_meeting(&client, join, "Started", true)
        .await
        .unwrap();
    assert_eq!(gets.load(std::sync::atomic::Ordering::SeqCst), 2);
    let puts: Vec<Request> = server
        .requests_to(&thread)
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 2, "the topic and the meeting property");
    // Any other failure isn't asked again.
    let gets2 = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen2 = gets2.clone();
    server.on("GET", &thread, move |_| {
        seen2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Reply::json(403, json!({}))
    });
    assert!(
        update_instant_meeting(&client, join, "x", true)
            .await
            .is_err()
    );
    assert_eq!(gets2.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_new_work_events_id_is_translated_to_its_immutable_id() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/translateExchangeIds"),
        200,
        json!({"value": [{"targetId": "AAkA/imm+id="}]}),
    );
    let mut answer = json!({"objectId": "AAMk-rest_id=", "subject": "New"});
    with_immutable_id(&client, &mut answer).await;
    assert_eq!(answer["immutableId"], "AAkA-imm_id=");
    let t = one(&server, "POST", &format!("{GRAPH}/me/translateExchangeIds")).json();
    assert_eq!(
        t,
        json!({"inputIds": ["AAMk-rest_id="], "sourceIdType": "restId", "targetIdType": "restImmutableEntryId"})
    );
}

#[tokio::test]
async fn a_new_event_keeps_its_answer_when_its_id_cant_be_translated() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/translateExchangeIds"),
        400,
        json!({"error": {"code": "ErrorInvalidIdMalformed"}}),
    );
    let mut answer = json!({"objectId": "AAMk-rest_id="});
    with_immutable_id(&client, &mut answer).await;
    assert_eq!(answer, json!({"objectId": "AAMk-rest_id="}));
    // An answer without an objectId asks nothing.
    let mut graph = json!({"id": "g1"});
    with_immutable_id(&client, &mut graph).await;
    assert_eq!(graph, json!({"id": "g1"}));
    one(&server, "POST", &format!("{GRAPH}/me/translateExchangeIds"));
}

#[tokio::test]
async fn a_meetings_update_goes_to_its_rest_id() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/translateExchangeIds"),
        200,
        json!({"value": [{"targetId": "AAMk/rest+id="}]}),
    );
    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });
    let mut f = form("2026-12-01T10:00:00-08:00", "2026-12-01T10:30:00-08:00");
    f.online = true;
    update_meeting(
        &client,
        "IMMUTABLE-1",
        &f,
        &me(),
        "https://teams.microsoft.com/l/meetup-join/19%3ameeting_m%40thread.v2/0",
        "occurrence",
    )
    .await
    .unwrap();
    let t = one(&server, "POST", &format!("{GRAPH}/me/translateExchangeIds")).json();
    assert_eq!(
        t,
        json!({"inputIds": ["IMMUTABLE-1"], "sourceIdType": "restImmutableEntryId", "targetIdType": "restId"})
    );
    let r = one(&server, "PUT", &format!("{MT}/v2.0/me/calendars/events/"));
    assert_eq!(
        r.path(),
        "/api/mt/amer/v2.0/me/calendars/events/AAMk-rest_id="
    );
    assert_eq!(r.query("isOnlineMeeting").as_deref(), Some("true"));
    let ev = &r.json()["updatedCalendarEvent"];
    assert_eq!(ev["objectId"], "AAMk-rest_id=");
    assert_eq!(ev["eventType"], "Occurrence");
    assert!(ev.get("TransactionId").is_none());
    let data: Value = serde_json::from_str(ev["skypeTeamsData"].as_str().unwrap()).unwrap();
    assert_eq!(data["cid"], "19:meeting_m@thread.v2");
    assert_eq!(data["private"], true);

    server.on("PUT", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::text(400, "Conversation id cannot be null")
    });
    let err = update_meeting(&client, "IMMUTABLE-1", &f, &me(), "", "seriesMaster")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("Conversation id"), "{err}");
    server.json(
        "POST",
        &format!("{GRAPH}/me/translateExchangeIds"),
        200,
        json!({"value": []}),
    );
    assert!(
        update_meeting(&client, "IMMUTABLE-1", &f, &me(), "", "")
            .await
            .is_err()
    );
    assert!(
        update_meeting(&client, "a/b", &f, &me(), "", "")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn an_event_update_goes_to_outlook_as_its_form_sends_it() {
    let server = MockServer::start();
    let client = web(&server);
    let select = |r: &Request| r.query("$select").unwrap_or_default();
    server.on("GET", &format!("{GRAPH}/me/events/OCC1?"), move |r| {
        assert!(select(r).contains("seriesMasterId"));
        Reply::json(
            200,
            json!({"subject": "Plan", "isAllDay": false, "showAs": "busy", "seriesMasterId": "MASTER1",
                   "type": "occurrence",
                   "start": {"dateTime": "2026-12-01T18:00:00.0000000", "timeZone": "UTC"},
                   "end": {"dateTime": "2026-12-01T18:30:00.0000000", "timeZone": "UTC"},
                   "location": {"displayName": ""}, "attendees": []}),
        )
    });
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/MASTER1?"),
        200,
        json!({"subject": "Plan", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
               "start": {"dateTime": "2026-11-03T18:00:00.0000000", "timeZone": "UTC"},
               "end": {"dateTime": "2026-11-03T18:30:00.0000000", "timeZone": "UTC"},
               "location": {"displayName": ""}, "attendees": [],
               "recurrence": {"pattern": {"type": "weekly", "interval": 1, "daysOfWeek": ["tuesday"]},
                              "range": {"type": "noEnd", "startDate": "2026-11-03"}}}),
    );
    server.json("POST", &format!("{OWA}UpdateCalendarEvent"), 200, owa_ok());
    let mut f = form("2026-12-01T10:00:00-08:00", "2026-12-01T10:30:00-08:00");
    f.subject = "Plan 2".into();
    f.show_as = "Busy".into();
    send_event_update(&client, "OCC1", &f).await.unwrap();
    let get = one(&server, "GET", &format!("{GRAPH}/me/events/OCC1?"));
    assert_eq!(
        get.header("prefer"),
        Some("IdType=\"ImmutableId\", outlook.timezone=\"UTC\"")
    );
    let b = owa_json(&one(&server, "POST", &format!("{OWA}UpdateCalendarEvent")));
    assert_eq!(b["Body"]["EventId"]["Id"], "OCC1");
    assert!(b.to_string().contains("Plan 2"), "{b}");
    assert!(
        server
            .requests_to(&format!("{GRAPH}/me/events/MASTER1"))
            .is_empty()
    );

    // All events in the series: the series master's.
    f.scope = "series".into();
    send_event_update(&client, "OCC1", &f).await.unwrap();
    one(&server, "GET", &format!("{GRAPH}/me/events/MASTER1?"));
    let sent = server.requests_to(&format!("{OWA}UpdateCalendarEvent"));
    assert_eq!(
        owa_json(sent.last().unwrap())["Body"]["EventId"]["Id"],
        "MASTER1="
    );

    server.json(
        "POST",
        &format!("{OWA}UpdateCalendarEvent"),
        200,
        json!({"Body": {"ResponseMessages": {"Items": [{"ResponseCode": "ErrorIrresolvableConflict"}]}}}),
    );
    f.scope = String::new();
    let err = send_event_update(&client, "OCC1", &f).await.unwrap_err();
    assert!(
        err.to_string().contains("ErrorIrresolvableConflict"),
        "{err}"
    );
    // An answer without a code isn't a saved update (TASK-0836).
    server.json(
        "POST",
        &format!("{OWA}UpdateCalendarEvent"),
        200,
        json!({"Body": {}}),
    );
    let err = send_event_update(&client, "OCC1", &f).await.unwrap_err();
    assert!(
        err.to_string()
            .contains("Outlook didn't confirm that it could update the event"),
        "{err}"
    );
    assert!(send_event_update(&client, "a/b", &f).await.is_err());
    server.json("GET", &format!("{GRAPH}/me/events/OCC1?"), 404, json!({}));
    assert!(send_event_update(&client, "OCC1", &f).await.is_err());
}

#[tokio::test]
async fn cancelling_a_meeting_by_account_and_kind() {
    let server = MockServer::start();
    // A personal account's: deleted through its middle tier.
    let client = server.sign_in_with(personal_config());
    server.json(
        "GET",
        &format!("{MT}/v2.0/me/calendars/events/OCC"),
        200,
        json!({"objectId": "OCC", "seriesMasterId": "SER"}),
    );
    server.on("DELETE", &format!("{MT}/v2.0/me/calendars/events/"), |_| {
        Reply::status(204)
    });
    let ev = json!({"id": "OCC"});
    assert!(
        cancel_meeting(&client, &ev, "", "", "following")
            .await
            .is_err()
    );
    cancel_meeting(&client, &ev, "", "", "series")
        .await
        .unwrap();
    cancel_meeting(&client, &ev, "", "", "occurrence")
        .await
        .unwrap();
    cancel_meeting(
        &client,
        &json!({"id": "OCC", "series_master_id": "KNOWN"}),
        "",
        "",
        "series",
    )
    .await
    .unwrap();
    let deleted: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "DELETE")
        .map(|r| r.path())
        .collect();
    assert_eq!(
        deleted,
        [
            "/api/mt/amer/v2.0/me/calendars/events/SER",
            "/api/mt/amer/v2.0/me/calendars/events/OCC",
            "/api/mt/amer/v2.0/me/calendars/events/KNOWN"
        ]
    );
    assert_eq!(
        server
            .requests_to(&format!("{MT}/v2.0/me/calendars/events/OCC"))
            .iter()
            .filter(|r| r.method == "GET")
            .count(),
        1,
        "the series is looked up only when the event doesn't name it"
    );
}

#[tokio::test]
async fn a_channel_meeting_is_cancelled_in_its_teams_calendar() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/groups/0a1b-2c?"),
        200,
        json!({"mail": "team@x.test"}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/SER1?"),
        200,
        json!({"iCalUId": "ABCDEF01", "start": {"dateTime": "2026-11-03T18:00:00.0000000", "timeZone": "UTC"}}),
    );
    server.on("PUT", &format!("{MT}/v2.0/groups/"), |_| Reply::status(204));
    let ev = json!({"id": "OCC1", "channel_id": "19:chan@thread.tacv2", "channel_message_id": "1700",
                    "ical_uid": "00FF", "start_utc": "2026-12-01T18:00:00Z", "event_type": "occurrence",
                    "series_master_id": "SER1"});
    cancel_meeting(&client, &ev, "0a1b-2c", "", "occurrence")
        .await
        .unwrap();
    cancel_meeting(&client, &ev, "0a1b-2c", "", "series")
        .await
        .unwrap();
    let puts = server.requests_to(&format!("{MT}/v2.0/groups/"));
    assert_eq!(puts.len(), 2);
    assert_eq!(
        puts[0].path(),
        "/api/mt/amer/v2.0/groups/smtp:team@x.test/calendars/events/00ff/cancel"
    );
    assert_eq!(
        puts[0].json(),
        json!({"conversationId": "19:chan@thread.tacv2", "messageId": "1700", "rootMessageId": "1700",
               "cancellationMessageFormat": "The meeting \"{0}\" is cancelled",
               "fetchEventContract": {"eventType": "Occurrence", "eventTimeZone": "UTC",
                                      "startTime": "2026-12-01T18:00:00.000Z"}})
    );
    assert_eq!(
        puts[1].path(),
        "/api/mt/amer/v2.0/groups/smtp:team@x.test/calendars/events/abcdef01/cancel"
    );
    assert_eq!(
        puts[1].json()["fetchEventContract"],
        json!({"eventType": "RecurringMaster", "eventTimeZone": "UTC", "startTime": "2026-11-03T18:00:00.000Z"})
    );
    assert!(
        cancel_meeting(&client, &ev, "0a1b-2c", "", "following")
            .await
            .is_err()
    );
    let not_hex = json!({"channel_id": "19:c@thread.tacv2", "ical_uid": "uid@google.com",
                         "start_utc": "2026-12-01T18:00:00Z"});
    assert!(
        cancel_meeting(&client, &not_hex, "0a1b-2c", "", "")
            .await
            .is_err()
    );
    server.on("PUT", &format!("{MT}/v2.0/groups/"), |_| Reply::status(500));
    let err = cancel_meeting(&client, &ev, "0a1b-2c", "", "")
        .await
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("Cancel the channel meeting"),
        "{err:#}"
    );
    // Any other event of yours goes to Outlook, which needs a work
    // account's sign-in that can broker Outlook's token (the browser sign-in
    // or, issue #402, a work device-code one): a personal device-code
    // sign-in has none, and Outlook isn't asked.
    let mut personal = ts::signed_in_config();
    personal.auth_flow = Some(crate::auth::TEAMS_LIVE_DEVICE_FLOW.into());
    let client = server.sign_in_with(personal);
    assert!(
        cancel_meeting(&client, &json!({"id": "E1"}), "", "", "")
            .await
            .is_err()
    );
    assert!(server.requests_to(OWA).is_empty());
}

#[tokio::test]
async fn forwarding_a_meeting_from_your_calendar_or_its_teams() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/translateExchangeIds"),
        200,
        json!({"value": [{"targetId": "REST/1"}]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/groups/0a1b-2c?"),
        200,
        json!({"mail": "team@x.test"}),
    );
    server.on("POST", &format!("{MT}/v2.0/"), |_| Reply::status(204));
    let people = [
        ForwardTo {
            address: "ann@x.test".into(),
            name: String::new(),
        },
        ForwardTo {
            address: "nobody".into(),
            name: "No".into(),
        },
    ];
    forward_meeting(&client, "", "IMM1", &people, "FYI")
        .await
        .unwrap();
    forward_meeting(&client, "0a1b-2c", "AAMkTeam", &people, "")
        .await
        .unwrap();
    let sent = server.requests_to(&format!("{MT}/v2.0/"));
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].path(),
        "/api/mt/amer/v2.0/me/calendars/events/REST-1/forward"
    );
    assert_eq!(sent[0].query("useICalUId").as_deref(), Some("false"));
    assert_eq!(
        sent[0].json(),
        json!({"forwardAttendees": [{"address": "ann@x.test", "name": "ann@x.test", "type": "Required"}],
               "messageBodyPrefix": "FYI"})
    );
    assert_eq!(
        sent[1].path(),
        "/api/mt/amer/v2.0/groups/smtp:team@x.test/calendars/events/AAMkTeam/forward"
    );
    assert_eq!(
        sent[1].query("isBackedBySubstrateGroup").as_deref(),
        Some("false")
    );
    assert!(
        sent[1]
            .header("authorization")
            .unwrap()
            .starts_with("Bearer ")
    );
    assert!(
        forward_meeting(&client, "", "IMM1", &people[1..], "")
            .await
            .unwrap_err()
            .to_string()
            .contains("At least one recipient")
    );
    for bad in ["", "a/b", "a?b", "a#b"] {
        assert!(
            forward_meeting(&client, "", bad, &people, "")
                .await
                .is_err()
        );
    }
    server.on("POST", &format!("{MT}/v2.0/"), |_| {
        Reply::text(403, "not yours")
    });
    let err = forward_meeting(&client, "", "IMM1", &people, "")
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("(403 Forbidden): not yours"),
        "{err}"
    );
}

#[tokio::test]
async fn a_channel_meetings_update_carries_the_loaded_meeting() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/groups/0a1b-2c?"),
        200,
        json!({"mail": "team@x.test"}),
    );
    let loaded = format!("{MT}/v2.0/groups/smtp:team@x.test/calendars/events/iCalUId/");
    server.json(
        "GET",
        &loaded,
        200,
        json!({"value": {"subject": "Old", "startTime": "2026-11-03T10:00:00-08:00",
        "skypeTeamsMeetingUrl": "https://teams.microsoft.com/l/meetup-join/x",
        "location": "Microsoft Teams Meeting", "showAs": "Busy",
        "attendees": [
            {"type": "Organizer", "address": "team@x.test"},
            {"type": "Required", "address": MAIL, "name": "Me"},
            {"type": "Required", "address": "ann@x.test", "name": "Ann", "response": "Accept"},
            {"type": "Required", "address": "gone@x.test"},
            {"type": "Resource", "address": "room1@x.test"},
            {"type": "Resource", "address": "room2@x.test"}
        ]}}),
    );
    server.on("PUT", &format!("{MT}/v2.0/groups/"), |_| Reply::status(204));
    let mut f = form("2026-12-01T11:00:00-08:00", "2026-12-01T11:30:00-08:00");
    f.online = true;
    f.attendees = vec![
        FormAttendee {
            address: "ann@x.test".into(),
            kind: "Optional".into(),
            ..Default::default()
        },
        FormAttendee {
            address: "new@x.test".into(),
            name: "New".into(),
            ..Default::default()
        },
    ];
    f.rooms = Some(vec!["ROOM1@x.test".into()]);
    let team_event = TeamEventRef {
        team_id: "0a1b-2c".into(),
        ical_uid: "ABCDEF01".into(),
        start_utc: "2026-12-01T18:00:00.0000000Z".into(),
        event_type: "occurrence".into(),
    };
    update_team_meeting(&client, &team_event, &f, &me())
        .await
        .unwrap();
    let get = one(&server, "GET", &loaded);
    assert!(get.path().ends_with("/iCalUId/ABCDEF01"), "{}", get.path());
    assert_eq!(
        get.query("eventStartDateTime").as_deref(),
        Some("2026-12-01T18:00:00.000Z")
    );
    assert_eq!(get.query("shouldDecryptData").as_deref(), Some("false"));
    let put = one(&server, "PUT", &format!("{MT}/v2.0/groups/"));
    assert_eq!(
        put.path(),
        "/api/mt/amer/v2.0/groups/smtp:team@x.test/calendars/events/ABCDEF01"
    );
    assert_eq!(put.query("isOnlineMeeting").as_deref(), Some("true"));
    let b = put.json();
    assert_eq!(b["updateMessageFormat"], "The meeting has been updated");
    assert_eq!(
        b["fetchEventContract"],
        json!({"eventType": "Occurrence", "startTime": "2026-12-01T18:00:00.000Z", "eventTimeZone": "UTC"})
    );
    let ev = &b["updatedCalendarEvent"];
    assert_eq!(ev["subject"], "Plan");
    assert_eq!(ev["startTime"], "2026-12-01T11:00:00-08:00");
    assert_eq!(ev["showAs"], "Busy");
    assert_eq!(
        ev["skypeTeamsMeetingUrl"],
        "https://teams.microsoft.com/l/meetup-join/x"
    );
    let people: Vec<(&str, &str)> = ev["attendees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["address"].as_str().unwrap(), a["type"].as_str().unwrap()))
        .collect();
    assert_eq!(
        people,
        [
            (MAIL, "Organizer"),
            ("team@x.test", "Organizer"),
            ("ann@x.test", "Optional"),
            ("room1@x.test", "Resource"),
            ("new@x.test", "Required"),
        ]
    );

    // Edit series: the form's time on the series' first date.
    let series = TeamEventRef {
        event_type: "seriesMaster".into(),
        ..team_event.clone()
    };
    update_team_meeting(&client, &series, &f, &me())
        .await
        .unwrap();
    let puts = server.requests_to(&format!("{MT}/v2.0/groups/"));
    let b = puts.last().unwrap().json();
    assert_eq!(b["fetchEventContract"]["eventType"], "RecurringMaster");
    assert!(
        b["updatedCalendarEvent"]["startTime"]
            .as_str()
            .unwrap()
            .starts_with("2026-11-03T11:00:00"),
        "{}",
        b["updatedCalendarEvent"]["startTime"]
    );

    let bad = TeamEventRef {
        ical_uid: "not-hex".into(),
        ..team_event.clone()
    };
    assert!(update_team_meeting(&client, &bad, &f, &me()).await.is_err());
    server.json("GET", &loaded, 200, json!(["not", "an", "event"]));
    assert!(
        update_team_meeting(&client, &team_event, &f, &me())
            .await
            .is_err()
    );
    server.json("GET", &loaded, 404, json!({}));
    assert!(
        update_team_meeting(&client, &team_event, &f, &me())
            .await
            .is_err()
    );
    server.json("GET", &loaded, 200, json!({"subject": "Bare"}));
    server.on("PUT", &format!("{MT}/v2.0/groups/"), |_| {
        Reply::text(400, "Offline to Online conversion not supported yet")
    });
    let err = update_team_meeting(&client, &team_event, &f, &me())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("Offline to Online"), "{err}");
}

/// A mailbox never opened in Outlook on the web (OST Test 4 and 6,
/// TASK-0809): every action answered an empty 204 until Outlook's start-up
/// saved its language and time zone. The first Outlook request now waits
/// for the start-up, as Teams' hosted calendar boots: StartupData, its
/// language/time-zone error, `lang.owa`, StartupData again (`bO=1`), then
/// the action; once a run.
#[tokio::test]
async fn outlooks_start_up_saves_a_new_mailboxs_language_and_time_zone_before_its_first_action() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    const LANG: &str = "https://outlook.office.com/owa/lang.owa";
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.sequence(
        "POST",
        STARTUP,
        vec![
            Reply::status(500).header(
                "x-owa-error",
                "Microsoft.Exchange.Clients.Owa2.Server.Core.OwaInvalidTimezoneException",
            ),
            Reply::json(200, json!({"owaUserConfig": {}})),
        ],
    );
    server.on("POST", LANG, |_| Reply::status(204));
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_1"}), "", "").await.unwrap();

    let outlook: Vec<String> = server
        .requests()
        .into_iter()
        .map(|r| r.url)
        .filter(|u| u.starts_with("https://outlook.office.com/"))
        .collect();
    assert_eq!(outlook.len(), 4, "{outlook:?}");
    assert_eq!(outlook[0], format!("{STARTUP}?app=Calendar&n=0"));
    assert_eq!(outlook[1], format!("{LANG}?app=Calendar"));
    assert_eq!(outlook[2], format!("{STARTUP}?bO=1&app=Calendar&n=0"));
    assert!(
        outlook[3].starts_with(&format!("{OWA}CancelCalendarEvent")),
        "{outlook:?}"
    );

    let startup = server.requests_to(STARTUP);
    let r = &startup[0];
    assert!(r.header("authorization").unwrap().starts_with("Bearer "));
    assert_eq!(r.header("action"), Some("StartupData"));
    assert_eq!(r.header("x-owa-actionsource"), Some("StartupData"));
    assert_eq!(r.header("x-req-source"), Some("Calendar"));
    assert_eq!(r.header("x-owa-hosted-ux"), Some("true"));
    assert_eq!(r.header("x-owa-host-app"), Some("teams_desktop"));
    assert!(r.header("x-anchormailbox").unwrap().starts_with("OID:"));
    let lang = &server.requests_to(LANG)[0];
    assert!(lang.header("authorization").unwrap().starts_with("Bearer "));
    assert_eq!(
        lang.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        lang.header("x-owa-canary"),
        Some("X-OWA-CANARY_cookie_is_null_or_empty")
    );
    let body = lang.text();
    assert!(body.starts_with("localeName=en-US&tzid="), "{body}");
    assert!(body.ends_with("&saveLanguageAndTimezone=1"), "{body}");

    // Once a run: the next action goes straight to Outlook.
    cancel_event(&json!({"id": "EV_2"}), "", "").await.unwrap();
    assert_eq!(server.requests_to(STARTUP).len(), 2);
    assert_eq!(server.requests_to(LANG).len(), 1);
}

/// TASK-0799: the weather's gate is the start-up's answer (its flights in
/// applicationSettings ▸ settings ▸ Features, and optional connected
/// experiences), kept for the run; a start-up that never answers leaves it
/// unknown, so the weather stays hidden.
#[tokio::test]
async fn outlooks_start_up_answer_sets_the_weathers_gate() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.json(
        "POST",
        STARTUP,
        200,
        json!({"owaUserConfig": {"PrimeSettings": {"Items": [{"Id": "PrivacyConfiguration",
            "Value": {"settings": {"enableOptionalConnectedExperiences": null}}}]}},
            "features": [{"name": "a"}],
            "applicationSettings": {"settings": {"Features": {"cal-mf-calendarWeatherDetails": true}}}}),
    );
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    assert_eq!(weather_gate(), None);
    cancel_event(&json!({"id": "EV_1"}), "", "").await.unwrap();
    let g = weather_gate().expect("the start-up's gate");
    assert!(g.allows(), "{g:?}");

    // The privacy feature on and its settings roaming: unknown, hidden.
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.json(
        "POST",
        STARTUP,
        200,
        json!({"owaUserConfig": {"PrimeSettings": {"Items": [{"Id": "PrivacyConfiguration",
            "Value": {"settings": {"enableOptionalConnectedExperiences": true}}}]}},
            "applicationSettings": {"settings": {"Features": {"cal-mf-calendarWeatherDetails": true,
                "settings-privacySettings": true, "settings-privacySettingsRoaming": true}}}}),
    );
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_2"}), "", "").await.unwrap();
    assert!(!weather_gate().unwrap().allows());

    // No start-up at all (it keeps failing): no gate.
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.on("POST", STARTUP, |_| Reply::status(403));
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_3"}), "", "").await.unwrap();
    assert_eq!(weather_gate(), None);
}

/// A mailbox Outlook on the web already knows: one StartupData, no
/// language post; a start-up that keeps failing is logged and the action
/// still goes (it then fails as Outlook answers it: an empty 204 is no
/// answer, not a success).
#[tokio::test]
async fn outlooks_start_up_is_one_request_for_a_known_mailbox_and_never_blocks_the_action() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.json("POST", STARTUP, 200, json!({"owaUserConfig": {}}));
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_1"}), "", "").await.unwrap();
    assert_eq!(server.requests_to(STARTUP).len(), 1);
    assert!(
        server
            .requests_to("https://outlook.office.com/owa/lang.owa")
            .is_empty()
    );

    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.on("POST", STARTUP, |_| Reply::status(403));
    server.on("POST", &format!("{OWA}GetCalendarEvent"), |_| {
        Reply::status(204)
    });
    let err = crate::api::event_form::outlook_event("EV_1")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("no answer (204)"), "{err}");
    // (A 403 isn't asked again.)
    assert_eq!(server.requests_to(STARTUP).len(), 1);
}

/// A start-up that keeps failing: four tries (asked again on its retry
/// answers, a moment more each time), then the action goes without it;
/// the next request doesn't try it again so soon (never in a loop).
#[tokio::test]
async fn a_start_up_that_keeps_failing_gives_up_after_four_tries_and_is_not_retried_at_once() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.on("POST", STARTUP, |_| Reply::status(503));
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_1"}), "", "").await.unwrap();
    assert_eq!(server.requests_to(STARTUP).len(), 4);
    assert!(
        server
            .requests_to("https://outlook.office.com/owa/lang.owa")
            .is_empty()
    );
    cancel_event(&json!({"id": "EV_2"}), "", "").await.unwrap();
    assert_eq!(server.requests_to(STARTUP).len(), 4);
    assert_eq!(
        server
            .requests_to(&format!("{OWA}CancelCalendarEvent"))
            .len(),
        2
    );
}

/// OST Test 5's first run (2026-12-14): StartupData answered 204 with
/// OwaInvalidUserLanguageException, the language post answered 417, and
/// the mailbox worked all the same. As the page, the start-up is asked
/// again after the post however it went.
#[tokio::test]
async fn the_start_up_is_asked_again_after_a_language_post_outlook_refuses() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    const LANG: &str = "https://outlook.office.com/owa/lang.owa";
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.sequence(
        "POST",
        STARTUP,
        vec![
            Reply::status(204).header("x-owa-error", "OwaInvalidUserLanguageException"),
            Reply::json(200, json!({"owaUserConfig": {}})),
        ],
    );
    server.on("POST", LANG, |_| Reply::status(417));
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_1"}), "", "").await.unwrap();
    let startup = server.requests_to(STARTUP);
    assert_eq!(startup.len(), 2);
    assert_eq!(startup[1].url, format!("{STARTUP}?bO=1&app=Calendar&n=0"));
    assert_eq!(server.requests_to(LANG).len(), 1);
    // Made: the next request doesn't start Outlook up again.
    cancel_event(&json!({"id": "EV_2"}), "", "").await.unwrap();
    assert_eq!(server.requests_to(STARTUP).len(), 2);
}

/// The language post goes as the page's fetch: with the cookies the
/// start-up's answers set (its credentials) and the canary from them, the
/// zone as written (its slash), a browser's Accept and Accept-Language.
#[tokio::test]
async fn the_language_post_carries_the_start_ups_cookies_and_canary_as_the_page() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    const LANG: &str = "https://outlook.office.com/owa/lang.owa";
    let server = MockServer::start();
    let _client = web(&server);
    boot_outlook_in_tests();
    server.sequence(
        "POST",
        STARTUP,
        vec![
            Reply::status(500)
                .header("x-owa-error", "OwaInvalidUserLanguageException")
                .header("set-cookie", "X-OWA-CANARY=canary-1; path=/; secure")
                .header("set-cookie", "UC=uc-1; path=/; secure; HttpOnly"),
            Reply::json(200, json!({"owaUserConfig": {}})),
        ],
    );
    server.on("POST", LANG, |_| Reply::status(204));
    server.json("POST", &format!("{OWA}CancelCalendarEvent"), 200, owa_ok());
    cancel_event(&json!({"id": "EV_1"}), "", "").await.unwrap();
    let lang = &server.requests_to(LANG)[0];
    assert_eq!(lang.header("x-owa-canary"), Some("canary-1"));
    assert_eq!(
        lang.header("cookie"),
        Some("X-OWA-CANARY=canary-1; UC=uc-1")
    );
    assert_eq!(lang.header("accept"), Some("*/*"));
    assert_eq!(lang.header("accept-language"), Some("en-US,en;q=0.9"));
    assert!(lang.header("expect").is_none());
    let body = lang.text();
    assert!(body.starts_with("localeName=en-US&tzid="), "{body}");
    assert!(!body.contains("%2F"), "{body}");
    // The start-up asked again carries them too.
    let again = &server.requests_to(STARTUP)[1];
    assert_eq!(
        again.header("cookie"),
        Some("X-OWA-CANARY=canary-1; UC=uc-1")
    );
}

/// The language and time zone post on its own (a mailbox Outlook starts up
/// for but whose language was never saved): one StartupData for its
/// cookies, then the post with them; a refusal is an error naming it.
#[tokio::test]
async fn the_start_ups_language_post_on_its_own_uses_its_cookies_and_names_a_refusal() {
    const STARTUP: &str = "https://outlook.office.com/owa/startupdata.ashx";
    const LANG: &str = "https://outlook.office.com/owa/lang.owa";
    let server = MockServer::start();
    let _client = web(&server);
    server.on("POST", STARTUP, |_| {
        Reply::json(200, json!({"owaUserConfig": {}})).header("set-cookie", "UC=uc-9; path=/")
    });
    server.on("POST", LANG, |_| Reply::status(204));
    let got = save_outlook_language_and_time_zone().await.unwrap();
    assert_eq!(got["status"], 204);
    assert_eq!(got["locale"], "en-US");
    let lang = &server.requests_to(LANG)[0];
    assert_eq!(lang.header("cookie"), Some("UC=uc-9"));
    assert!(lang.text().ends_with("&saveLanguageAndTimezone=1"));

    server.on("POST", LANG, |_| {
        Reply::text(417, "nope").header("x-owa-error", "SomeOwaException")
    });
    let err = save_outlook_language_and_time_zone().await.unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("417") && msg.contains("SomeOwaException"),
        "{msg}"
    );
}

#[tokio::test]
async fn an_events_people_are_read_for_the_harness_check() {
    // (TASK-0841: a harness run acts on test accounts' events only.)
    let server = MockServer::start();
    let client = server.sign_in();
    let organizer = json!({ "emailAddress": { "address": "ost-test6@scnetsolutions.com", "name": "OST Test 6" } });
    let attendees = json!([{ "emailAddress": { "address": "ost-test5@scnetsolutions.com" }, "type": "required" }]);
    let (o, a) = (organizer.clone(), attendees.clone());
    server.on("GET", &format!("{GRAPH}/me/events/AAMkOrg"), move |_| {
        Reply::json(
            200,
            json!({ "organizer": o.clone(), "attendees": a.clone() }),
        )
    });
    assert_eq!(
        event_people(&client, "AAMkOrg").await.unwrap(),
        json!({ "organizer": organizer, "attendees": attendees })
    );
    let r = one(&server, "GET", &format!("{GRAPH}/me/events/AAMkOrg"));
    assert!(r.url.contains("$select=organizer,attendees"), "{}", r.url);
    assert_eq!(r.header("prefer"), Some("IdType=\"ImmutableId\""));
}

#[tokio::test]
async fn an_event_named_by_its_schedule_results_rest_id_is_read_under_its_immutable_id() {
    // (TASK-0869: the middle tier's create answers with the event's REST id,
    // 152 characters with its padding, which Graph won't read under
    // IdType="ImmutableId": 400 ErrorInvalidIdMalformed. The harness check
    // read the people of a meeting OST had just made from that id, failed,
    // and refused the cancel. Now it translates the id and reads again.)
    let rest = format!("AAMkAGI2NGVh{}AAA=", "Q".repeat(136));
    assert_eq!(rest.len(), 152);
    let immutable = "AAkALgAAAAAAHYQDEapmEc2byACqAC-EWg0AOdy1kHPzrkmQ8-8_8yvJmwAAAA";
    let server = MockServer::start();
    let client = server.sign_in();
    let attendees = json!([{ "emailAddress": { "address": "ost-test5@scnetsolutions.com" } }]);
    let a = attendees.clone();
    server.on("GET", &format!("{GRAPH}/me/events/{rest}"), |_| {
        Reply::json(
            400,
            json!({ "error": { "code": "ErrorInvalidIdMalformed", "message": "Id is malformed." } }),
        )
    });
    let (r2, i2) = (rest.clone(), immutable.to_string());
    server.on(
        "POST",
        &format!("{GRAPH}/me/translateExchangeIds"),
        move |_| {
            Reply::json(
                200,
                json!({ "value": [{ "sourceId": r2.clone(), "targetId": i2.clone() }] }),
            )
        },
    );
    server.on("GET", &format!("{GRAPH}/me/events/{immutable}"), move |_| {
        Reply::json(200, json!({ "organizer": { "emailAddress": { "address": "ost-test3@scnetsolutions.com" } }, "attendees": a.clone() }))
    });
    let people = event_people(&client, &rest).await.unwrap();
    assert_eq!(people["attendees"], attendees);
    let t = one(&server, "POST", &format!("{GRAPH}/me/translateExchangeIds"));
    let body: Value = serde_json::from_str(&t.text()).unwrap();
    assert_eq!(
        body,
        json!({ "inputIds": [rest], "sourceIdType": "restId", "targetIdType": "restImmutableEntryId" })
    );
    // The people read so are the check's: a test account's meeting goes
    // ahead; one with someone else on it is still refused.
    assert!(crate::api::harness_guard::decide("x", &Value::Null, Ok(&people)).is_ok());
    let real = json!({ "attendees": [{ "emailAddress": { "address": "someone@example.com" } }] });
    assert!(crate::api::harness_guard::decide("x", &Value::Null, Ok(&real)).is_err());
}

#[tokio::test]
async fn an_event_id_that_cant_be_translated_still_refuses() {
    // (Fail closed: a 400 whose id doesn't translate is an error, which the
    // harness check turns into a refusal.)
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", &format!("{GRAPH}/me/events/AAMkBad"), |_| {
        Reply::json(
            400,
            json!({ "error": { "code": "ErrorInvalidIdMalformed" } }),
        )
    });
    server.on("POST", &format!("{GRAPH}/me/translateExchangeIds"), |_| {
        Reply::json(200, json!({ "value": [{ "sourceId": "AAMkBad", "errorDetails": { "code": "ErrorInvalidIdMalformed" } }] }))
    });
    let e = event_people(&client, "AAMkBad").await.unwrap_err();
    assert!(format!("{e:#}").contains("No id for the event"), "{e:#}");
    // Another failure (403) isn't retried under another id.
    server.on("GET", &format!("{GRAPH}/me/events/AAMkNo"), |_| {
        Reply::json(403, json!({ "error": { "code": "ErrorAccessDenied" } }))
    });
    assert!(event_people(&client, "AAMkNo").await.is_err());
    assert_eq!(
        server
            .requests_to(&format!("{GRAPH}/me/translateExchangeIds"))
            .len(),
        1
    );
}

#[tokio::test]
async fn a_teams_members_are_read_from_every_page() {
    // (TASK-0841: a later page may hold the one who isn't a test account.)
    let server = MockServer::start();
    let client = server.sign_in();
    let team = "11111111-2222-3333-4444-555555555555";
    let next = format!("{GRAPH}/groups/{team}/members?$skiptoken=p2");
    let first =
        json!({ "value": [{ "mail": "ost-test2@scnetsolutions.com" }], "@odata.nextLink": next });
    server.on("GET", &format!("{GRAPH}/groups/{team}/members"), move |r| {
        if r.url.contains("skiptoken=p2") {
            Reply::json(200, json!({ "value": [{ "mail": "someone@example.com" }] }))
        } else {
            Reply::json(200, first.clone())
        }
    });
    let members = team_member_addresses(&client, team).await.unwrap();
    assert_eq!(
        members,
        json!([{ "address": "ost-test2@scnetsolutions.com" }, { "address": "someone@example.com" }])
    );
}

#[tokio::test]
async fn an_ical_lookup_that_finds_nothing_is_an_error() {
    // (TASK-0841: "no event" must never read as "no one to check".)
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", &format!("{GRAPH}/me/events"), |_| {
        Reply::json(200, json!({ "value": [] }))
    });
    assert!(
        event_people_by_ical(&client, "040000008200e00074c5b7101a82e00800000000")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_personal_events_people_by_ical_come_from_the_middle_tier() {
    // (TASK-0841: Teams for personal use names its event page's event by
    // iCalUId; its Graph token reaches only OneDrive.)
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    let ical = "040000008200e00074c5b7101a82e00800000000";
    server.json(
        "GET",
        &format!("{MT}/v2.0/me/calendars/events/{ical}"),
        200,
        json!({ "value": { "organizerAddress": "someone@outlook.test",
            "attendees": [{ "type": "Required", "name": "Pat", "address": "pat@outlook.test" }] } }),
    );
    let people = event_people_by_ical(&client, ical).await.unwrap();
    assert_eq!(
        people[0]["organizer"],
        json!({ "address": "someone@outlook.test" })
    );
    assert!(server.requests_to(GRAPH).is_empty());
}

#[tokio::test]
async fn this_and_following_with_its_start_moved_sends_the_masters_own_rule() {
    // (TASK-1015) "The first Monday, 12 times": its occurrence of February 1
    // edited this and following, only its Start date moved a week later.
    // Graph gives the occurrence no recurrence: the master's is read.
    let server = MockServer::start();
    let client = web(&server);
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/OCC1?"),
        200,
        json!({"subject": "Plan", "isAllDay": false, "showAs": "busy", "seriesMasterId": "MASTER1",
               "type": "occurrence",
               "start": {"dateTime": "2027-02-01T18:00:00.0000000", "timeZone": "UTC"},
               "end": {"dateTime": "2027-02-01T18:30:00.0000000", "timeZone": "UTC"},
               "location": {"displayName": ""}, "attendees": []}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/events/MASTER1?"),
        200,
        json!({"subject": "Plan", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
               "start": {"dateTime": "2027-01-04T18:00:00.0000000", "timeZone": "UTC"},
               "end": {"dateTime": "2027-01-04T18:30:00.0000000", "timeZone": "UTC"},
               "location": {"displayName": ""}, "attendees": [],
               "recurrence": {"pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday"], "index": "first"},
                              "range": {"type": "numbered", "startDate": "2027-01-04", "numberOfOccurrences": 12}}}),
    );
    server.json("POST", &format!("{OWA}UpdateCalendarEvent"), 200, owa_ok());
    let mut f = form("2027-02-08T10:00:00-08:00", "2027-02-08T10:30:00-08:00");
    f.subject = "Plan".into();
    f.show_as = "Busy".into();
    f.scope = "following".into();
    f.recurrence = Some(
        json!({"pattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 8}},
                               "range": {"startDate": "2027-02-08T00:00:00-08:00", "endDate": null}}),
    );
    f.recurrence_changed = true;
    f.recurrence_kept = true;
    send_event_update(&client, "OCC1", &f).await.unwrap();
    one(&server, "GET", &format!("{GRAPH}/me/events/MASTER1?"));
    let b = owa_json(&one(&server, "POST", &format!("{OWA}UpdateCalendarEvent")));
    // To the occurrence, this and following, with the master's rule.
    assert_eq!(b["Body"]["EventId"]["Id"], "OCC1");
    assert_eq!(b["Body"]["EventScope"], 2);
    let rec = b["Body"]["ItemChange"]["Updates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["Path"]["FieldURI"] == "Recurrence")
        .map(|u| u["Item"]["Recurrence"].clone())
        .unwrap_or_default();
    assert_eq!(
        rec["RecurrencePattern"]["__typename"],
        "RelativeMonthlyRecurrence"
    );
    assert_eq!(rec["RecurrencePattern"]["DayOfWeekIndex"], "First");
    assert_eq!(rec["RecurrenceRange"]["NumberOfOccurrences"], 12);
    assert_eq!(rec["RecurrenceRange"]["StartDate"], "2027-02-08");
}

#[test]
fn outlooks_online_meeting_default_is_read_as_outlook_reads_it() {
    let v = |value: serde_json::Value| json!([{"name": "onlinemeetings_enabledbydefault", "value": value}]);
    assert_eq!(
        cloud_setting_on(&v(json!("true")), "onlinemeetings_enabledbydefault"),
        Some(true)
    );
    assert_eq!(
        cloud_setting_on(&v(json!("TRUE")), "onlinemeetings_enabledbydefault"),
        Some(true)
    );
    assert_eq!(
        cloud_setting_on(&v(json!(true)), "onlinemeetings_enabledbydefault"),
        Some(true)
    );
    assert_eq!(
        cloud_setting_on(&v(json!("false")), "onlinemeetings_enabledbydefault"),
        Some(false)
    );
    assert_eq!(
        cloud_setting_on(&v(json!("yes")), "onlinemeetings_enabledbydefault"),
        Some(false)
    );
    assert_eq!(
        cloud_setting_on(&json!({"value": []}), "onlinemeetings_enabledbydefault"),
        None
    );
    assert_eq!(
        cloud_setting_on(&json!({}), "onlinemeetings_enabledbydefault"),
        None
    );
}

// TASK-1091: the scheduling form's Options pane. The meeting is made once,
// then the options picked are set on its link; what wasn't set is in the
// answer, and nothing makes the meeting again.
#[tokio::test]
async fn a_new_meetings_picked_options_are_set_after_it_is_made() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    let thread = "19_meeting_NEW@thread.v2";
    let join = format!(
        "https://teams.microsoft.com/l/meetup-join/19%3ameeting_NEW%40thread.v2/0?context=%7b%22Tid%22%3a%22{}%22%2c%22Oid%22%3a%22{}%22%7d",
        ts::TENANT,
        ts::ME_OID
    );
    let options = format!(
        "{MT}/beta/meetings/v1/options/{}/{}/{thread}/0/0",
        ts::TENANT,
        ts::ME_OID
    );
    server.json(
        "POST",
        &format!("{MT}/beta/me/calendarEvents/privateMeeting/schedulingService/create"),
        200,
        json!({"value": {"links": {"join": join.clone()}, "id": "SSE"}}),
    );
    let made = json!({"value": {"objectId": "OBJ", "skypeTeamsMeetingUrl": join.clone()}});
    server.json(
        "POST",
        &format!("{MT}/v2.0/me/calendars/default/events"),
        200,
        made,
    );
    server.json(
        "GET",
        &options,
        200,
        json!({"options": [
            {"name": "AutoAdmittedUsers", "type": "List", "currentValue": "EveryoneInCompanyExcludingGuests"},
            {"name": "AutoRecordAndTranscribeMode", "type": "List", "currentValue": "Off"},
        ]}),
    );
    server.json(
        "POST",
        &options,
        200,
        json!({"success": true, "options": [
            {"name": "AutoAdmittedUsers", "currentValue": "OrganizerOnly", "success": true},
            {"name": "AutoRecordAndTranscribeMode", "currentValue": "AutoRecordingAndTranscription", "success": true},
        ]}),
    );
    let mut f = form("2026-12-01T10:00:00-08:00", "2026-12-01T10:30:00-08:00");
    f.online = true;
    let picked = [
        ("AutoAdmittedUsers", json!("OrganizerOnly")),
        (
            "AutoRecordAndTranscribeMode",
            json!("AutoRecordingAndTranscription"),
        ),
    ];
    let v = schedule_with_options(&client, &f, &me(), &picked)
        .await
        .unwrap();
    assert_eq!(v["objectId"], "OBJ");
    assert_eq!(
        v["meetingOptions"],
        json!({"set": ["AutoAdmittedUsers", "AutoRecordAndTranscribeMode"], "failed": [], "error": "", "subject": "Plan"})
    );
    // Made, then set: the options' save comes after the event's create.
    let order: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| {
            r.method == "POST"
                && (r.url.contains("/calendars/default/events")
                    || r.url.contains("/meetings/v1/options/"))
        })
        .map(|r| {
            if r.url.contains("/options/") {
                "options".to_string()
            } else {
                "event".to_string()
            }
        })
        .collect();
    assert_eq!(order, ["event", "options"]);
    let set = one(&server, "POST", &options).json();
    let sent = |n: &str| {
        set["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == n)
            .unwrap()["currentValue"]
            .clone()
    };
    assert_eq!(sent("AutoAdmittedUsers"), "OrganizerOnly");
    assert_eq!(
        sent("AutoRecordAndTranscribeMode"),
        "AutoRecordingAndTranscription"
    );

    // A refused save: the meeting stands, made once; the options are named.
    server.on("POST", &options, |_| Reply::text(500, "down"));
    let v = schedule_with_options(&client, &f, &me(), &picked[..1])
        .await
        .unwrap();
    assert_eq!(v["objectId"], "OBJ");
    assert_eq!(v["meetingOptions"]["failed"], json!(["AutoAdmittedUsers"]));
    assert!(
        v["meetingOptions"]["error"]
            .as_str()
            .unwrap()
            .contains("500")
    );
    assert_eq!(
        server
            .requests_to(&format!("{MT}/v2.0/me/calendars/default/events"))
            .len(),
        2,
        "one create per save"
    );

    // Nothing picked: no options asked, no meetingOptions.
    let n = server.requests_to(&options).len();
    let v = schedule_with_options(&client, &f, &me(), &[])
        .await
        .unwrap();
    assert!(v.get("meetingOptions").is_none());
    assert_eq!(server.requests_to(&options).len(), n);

    // A made event without a Teams link: named, nothing asked.
    server.json(
        "POST",
        &format!("{MT}/v2.0/me/calendars/default/events"),
        200,
        json!({"value": {"objectId": "OBJ2"}}),
    );
    let v = schedule_with_options(&client, &f, &me(), &picked[..1])
        .await
        .unwrap();
    assert_eq!(v["meetingOptions"]["failed"], json!(["AutoAdmittedUsers"]));
    assert_eq!(server.requests_to(&options).len(), n);
}
