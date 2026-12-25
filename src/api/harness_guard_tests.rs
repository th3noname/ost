// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The harness's choke point for calendar changes (TASK-0841).

use super::*;
use reqwest::header::{HeaderMap, HeaderValue};

fn url(s: &str) -> reqwest::Url {
    reqwest::Url::parse(s).unwrap()
}

fn none() -> HeaderMap {
    HeaderMap::new()
}

#[test]
fn only_ost_test_accounts_count_as_test_accounts() {
    for ok in [
        "ost-test1@scnetsolutions.com",
        "OST-Test5@ScNetSolutions.com",
        "mailto:ost-test-room@scnetsolutions.com",
        " ost-testpk@scnetsolutions.com ",
        "SMTP:ost-test2@scnetsolutions.com",
    ] {
        assert!(is_test_account(ok), "{ok}");
    }
    for bad in [
        "someone@scnetsolutions.com",
        "ost-test1@example.com",
        "ost-@scnetsolutions.com",
        "ost-test1@scnetsolutions.com.evil.example",
        "ost-te st@scnetsolutions.com",
        "",
    ] {
        assert!(!is_test_account(bad), "{bad}");
    }
}

#[test]
fn extra_test_accounts_come_from_the_environment_list() {
    let extra = vec!["ost.personal.x@outlook.example".to_string()];
    assert!(is_test_account_in("OST.Personal.X@Outlook.example", &extra));
    assert!(!is_test_account_in("someone@outlook.example", &extra));
    assert!(is_test_account_in("ost-test2@scnetsolutions.com", &[]));
}

#[test]
fn every_shape_a_person_comes_in_is_found() {
    // The form's attendees, Forward's people, a plain list, an event's
    // attendees, a virtual appointment's guests, Graph's attendee shape,
    // Outlook's EmailAddress, a personal event's organizerAddress.
    let body = json!({
        "form": { "required": [{ "address": "ost-test5@scnetsolutions.com", "name": "OST Test 5" }],
                  "optional": [{ "address": "a@example.com" }],
                  "guests": [{ "displayName": "G", "emailAddress": "b@example.com" }] },
        "people": [{ "address": "c@example.com" }],
        "attendees": ["d@example.com", "ost-test3@scnetsolutions.com"],
        "event": { "attendees": [{ "email": "e@example.com" }, { "emailAddress": { "address": "f@example.com" } }] },
        "Body": { "Items": [{ "Mailbox": { "EmailAddress": "g@example.com" } }] },
        "organizerAddress": "h@example.com"
    });
    let mut got = non_test_addresses(&body);
    got.sort();
    assert_eq!(
        got,
        [
            "a@example.com",
            "b@example.com",
            "c@example.com",
            "d@example.com",
            "e@example.com",
            "f@example.com",
            "g@example.com",
            "h@example.com"
        ]
    );
}

#[test]
fn a_person_known_only_by_an_mri_counts() {
    // PersonalEventPage's attendees: { address: "", mri, name }.
    let page = json!({ "attendees": [{ "address": "", "mri": "8:live:someone", "name": "Someone" },
        { "address": "ost-test2@scnetsolutions.com", "mri": "8:orgid:abc", "name": "OST Test 2" }] });
    assert_eq!(
        non_test_addresses(&page),
        vec!["8:live:someone".to_string()]
    );
}

#[test]
fn thread_ids_and_text_are_not_people() {
    let ok = json!({ "channel": "19:abc@thread.tacv2", "links": ["19:meeting_x@thread.v2", "48:notes@unq.gbl.spaces",
        "a sentence with @ in it"], "teamId": "19:t@thread.skype", "subject": "mail me at a@example.com" });
    assert!(non_test_addresses(&ok).is_empty());
}

#[test]
fn a_normal_build_is_never_a_harness_run() {
    let flags = vec!["--cal-test".to_string()];
    assert!(!harness_flags(false, &flags));
    assert!(!harness_flags(false, &[]));
    assert!(!harness_flags(true, &[]));
    assert!(!harness_flags(
        true,
        &["msteams:/l/meetup-join/19%3ameeting_a%40thread.v2/0".to_string()]
    ));
    for ordinary in [
        "--autostart",
        "--room",
        "--check-web",
        "--print-policy",
        "--version",
        "--help",
    ] {
        assert!(!harness_flags(true, &[ordinary.to_string()]), "{ordinary}");
    }
    assert!(harness_flags(true, &flags));
    assert!(harness_flags(
        true,
        &["--room".to_string(), "--cal-test".to_string()]
    ));
}

#[test]
fn graph_calendar_writes_are_found_with_what_they_reach() {
    let c = |m: Method, u: &str| classify(&m, &url(u), &none(), &Value::Null);
    let g = "https://graph.microsoft.com/v1.0";
    assert_eq!(
        c(Method::POST, &format!("{g}/me/events")),
        Some(Target::Nothing)
    );
    assert_eq!(
        c(Method::PATCH, &format!("{g}/me/events/AAMkA")),
        Some(Target::Event("AAMkA".into()))
    );
    assert_eq!(
        c(Method::DELETE, &format!("{g}/me/events/AAMkB")),
        Some(Target::Event("AAMkB".into()))
    );
    assert_eq!(
        c(Method::POST, &format!("{g}/me/events/AAMkC/cancel")),
        Some(Target::Event("AAMkC".into()))
    );
    assert_eq!(
        c(
            Method::POST,
            &format!("{g}/me/calendars/cal1/events/AAMkD/forward")
        ),
        Some(Target::Event("AAMkD".into()))
    );
    assert_eq!(
        c(Method::POST, &format!("{g}/groups/g-1/calendar/events")),
        Some(Target::Group("g-1".into(), None))
    );
    // Reads (free/busy, suggestions; any GET) and what isn't a calendar's.
    assert_eq!(
        c(Method::POST, &format!("{g}/me/calendar/getSchedule")),
        None
    );
    assert_eq!(c(Method::POST, &format!("{g}/me/findMeetingTimes")), None);
    assert_eq!(c(Method::GET, &format!("{g}/me/events/AAMkA")), None);
    assert_eq!(
        c(Method::POST, &format!("{g}/chats/19:a@thread.v2/messages")),
        None
    );
}

#[test]
fn outlook_actions_are_found_with_the_event_they_name() {
    let svc = |a: &str| {
        url(&format!(
            "https://outlook.office.com/owa/service.svc?action={a}&app=Calendar"
        ))
    };
    let cancel =
        json!({ "Body": { "EventId": { "__type": "ItemId:#Exchange", "Id": "AAkALg/x+y==" } } });
    assert_eq!(
        classify(&Method::POST, &svc("CancelCalendarEvent"), &none(), &cancel),
        Some(Target::Event("AAkALg-x_y==".into()))
    );
    // Reads, the start-up and the language post change no one's calendar.
    assert_eq!(
        classify(
            &Method::POST,
            &svc("GetCalendarView"),
            &none(),
            &Value::Null
        ),
        None
    );
    assert_eq!(
        classify(&Method::POST, &svc("FindItem"), &none(), &Value::Null),
        None
    );
    assert_eq!(
        classify(
            &Method::POST,
            &url("https://outlook.office.com/owa/startupdata.ashx?app=Calendar&n=0"),
            &none(),
            &Value::Null
        ),
        None
    );
    // An action this code doesn't know is a change: its body is checked.
    assert_eq!(
        classify(&Method::POST, &svc("MadeUpAction"), &none(), &Value::Null),
        Some(Target::Nothing)
    );
    // (The action in the header instead of the address.)
    let mut h = HeaderMap::new();
    h.insert("action", HeaderValue::from_static("UpdateCalendarEvent"));
    let upd = json!({ "Body": { "ItemChanges": [{ "ItemId": { "__type": "ItemId:#Exchange", "Id": "AAkX" } }] } });
    assert_eq!(
        classify(
            &Method::POST,
            &url("https://outlook.office.com/owa/service.svc"),
            &h,
            &upd
        ),
        Some(Target::Event("AAkX".into()))
    );
}

#[test]
fn middle_tier_calendar_writes_are_found_with_what_they_reach() {
    let mt = "https://teams.microsoft.com/api/mt/amer/v2.0";
    let c = |m: Method, u: &str| classify(&m, &url(u), &none(), &Value::Null);
    let ical = "040000008200e00074c5b7101a82e00800000000";
    assert_eq!(
        c(
            Method::PUT,
            &format!("{mt}/me/calendars/events/{ical}/respond")
        ),
        Some(Target::ICalUid(ical.into()))
    );
    assert_eq!(
        c(
            Method::DELETE,
            &format!("{mt}/me/calendars/events/AAMkPersonal")
        ),
        Some(Target::Event("AAMkPersonal".into()))
    );
    assert_eq!(
        c(
            Method::POST,
            &format!("{mt}/groups/smtp:team@example.com/calendars/default/events")
        ),
        Some(Target::GroupMail("team@example.com".into(), None))
    );
    assert_eq!(
        c(Method::POST, &format!("{mt}/me/calendars/events")),
        Some(Target::Nothing)
    );
    assert_eq!(
        c(Method::PUT, &format!("{mt}/me/calendars/schedules")),
        None
    );
    assert_eq!(c(Method::POST, &format!("{mt}/users/me/chats")), None);
}

#[test]
fn outlooks_url_encoded_body_is_read() {
    let mut h = HeaderMap::new();
    h.insert(
        "x-owa-urlpostdata",
        HeaderValue::from_static("%7B%22Body%22%3A%7B%22To%22%3A%5B%7B%22EmailAddress%22%3A%22z%40example.com%22%7D%5D%7D%7D"),
    );
    assert_eq!(
        non_test_addresses(&request_json(&h, Body::Bytes(None)).unwrap()),
        vec!["z@example.com".to_string()]
    );
    // (An upload's file body beside the header: the header is what names people.)
    assert!(request_json(&h, Body::Bytes(Some(b"\x89PNG"))).is_some());
    assert_eq!(
        request_json(&none(), Body::Bytes(Some(b"{\"a\":1}"))),
        Some(json!({ "a": 1 }))
    );
    assert_eq!(request_json(&none(), Body::Bytes(None)), Some(Value::Null));
    assert_eq!(
        request_json(&none(), Body::Bytes(Some(b" \n"))),
        Some(Value::Null)
    );
    // Bodies that can't be read: not JSON, a stream, a header that isn't JSON.
    assert_eq!(request_json(&none(), Body::Bytes(Some(b"not json"))), None);
    assert_eq!(request_json(&none(), Body::Stream), None);
    let mut bad = HeaderMap::new();
    bad.insert(
        "x-owa-urlpostdata",
        HeaderValue::from_static("%7Bnot%20json"),
    );
    assert_eq!(request_json(&bad, Body::Bytes(None)), None);
}

#[test]
fn an_address_under_any_key_counts() {
    // (Fail closed: a key the list doesn't know still names a person when
    // its string reads as a mail address.)
    let body = json!({ "to": "someone@example.com", "SmtpAddress": "y@example.com",
        "Recipients": { "Primary": "x@example.com" }, "ok": "ost-test2@scnetsolutions.com",
        "thread": "19:meeting_x@thread.v2", "joinUrl": "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0",
        "note": "write to a@example.com",
        "space": "48:notes@unq.gbl.spaces" });
    let mut got = non_test_addresses(&body);
    got.sort();
    assert_eq!(
        got,
        ["someone@example.com", "x@example.com", "y@example.com"]
    );
}

#[tokio::test]
async fn a_body_that_cant_be_read_is_refused() {
    let mt = url("https://teams.microsoft.com/api/mt/amer/v2.0/me/calendars/events");
    let owa =
        url("https://outlook.office.com/owa/service.svc?action=CreateCalendarEvent&app=Calendar");
    let meeting = url("https://graph.microsoft.com/v1.0/me/onlineMeetings");
    let chat = url("https://graph.microsoft.com/v1.0/chats/19:a@thread.v2/messages");
    harness_run_in_tests(true);
    for (u, body) in [
        (
            &mt,
            Body::Bytes(Some(b"attendee=someone@example.com".as_slice())),
        ),
        (&owa, Body::Stream),
        (
            &meeting,
            Body::Bytes(Some(b"participants=someone@example.com".as_slice())),
        ),
    ] {
        let e = check_from(&Method::POST, u, &none(), body, false)
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("couldn't be read"), "{u}: {e}");
    }
    // Not a calendar's: untouched whatever its body.
    assert!(
        check_from(&Method::POST, &chat, &none(), Body::Stream, false)
            .await
            .is_ok()
    );
    // A normal run: untouched.
    harness_run_in_tests(false);
    assert!(
        check_from(&Method::POST, &mt, &none(), Body::Stream, true)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn the_calendar_codes_unrecognised_changes_are_still_checked() {
    // (The middle tier's private meeting, which the classifier doesn't
    // place: from the calendar code, a change naming anyone is held to
    // the rule; one naming no one goes through; reads stay reads.)
    let private = url(
        "https://teams.microsoft.com/api/mt/amer/beta/me/calendarEvents/privateMeeting/schedulingService/create",
    );
    let names = serde_json::to_vec(&json!({ "meetingType": "Scheduled",
        "attendees": [{ "address": "someone@example.com" }] }))
    .unwrap();
    let plain =
        serde_json::to_vec(&json!({ "isStreamEnabled": false, "meetingType": "Scheduled" }))
            .unwrap();
    let schedules = url("https://teams.microsoft.com/api/mt/amer/v2.0/me/calendars/schedules");
    let lookup =
        serde_json::to_vec(&json!({ "attendees": [{ "address": "someone@example.com" }] }))
            .unwrap();
    harness_run_in_tests(true);
    let e = check_from(
        &Method::POST,
        &private,
        &none(),
        Body::Bytes(Some(&names)),
        true,
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(e.contains("aren't OST test accounts"), "{e}");
    assert!(
        check_from(
            &Method::POST,
            &private,
            &none(),
            Body::Bytes(Some(&plain)),
            true
        )
        .await
        .is_ok()
    );
    assert!(
        check_from(
            &Method::PUT,
            &schedules,
            &none(),
            Body::Bytes(Some(&lookup)),
            true
        )
        .await
        .is_ok()
    );
    // Graph's other writes (not the calendar code's) pass as before.
    assert!(
        check_from(
            &Method::POST,
            &private,
            &none(),
            Body::Bytes(Some(&names)),
            false
        )
        .await
        .is_ok()
    );
    harness_run_in_tests(false);
}

#[test]
fn people_named_by_id_are_collected() {
    // A middle-tier event (organizer and attendees with MRIs), a Graph
    // Teams meeting's participants (directory ids), and ids that aren't
    // people: a thread, a meeting, a join link, a bot, the event's own id.
    let body = json!({
        "objectId": "AAMkAGI2",
        "meetingId": "9c1d0f3e-7b2a-4c1e-8f00-0a1b2c3d4e5f",
        "threadId": "19:meeting_x@thread.v2",
        "joinUrl": "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0",
        "organizer": { "address": "ost-test1@scnetsolutions.com", "mri": "8:orgid:11111111-1111-4111-8111-111111111111" },
        "attendees": [
            { "address": "ost-test2@scnetsolutions.com", "mri": "8:orgid:22222222-2222-4222-8222-222222222222" },
            { "mri": "8:live:.cid.abc123", "name": "Someone" },
            { "mri": "28:a-bot" }
        ],
        "participants": { "attendees": [{ "upn": "ost-test3@scnetsolutions.com",
            "identity": { "user": { "id": "33333333-3333-4333-8333-333333333333" } } }] }
    });
    assert_eq!(
        person_ids(&body),
        [
            "33333333-3333-4333-8333-333333333333",
            "8:live:.cid.abc123",
            "8:orgid:11111111-1111-4111-8111-111111111111",
            "8:orgid:22222222-2222-4222-8222-222222222222",
        ]
    );
}

#[test]
fn a_person_named_by_a_non_test_mri_is_refused() {
    let me_id = "11111111-1111-4111-8111-111111111111";
    let me = crate::identity::AccountIdentity::work(
        me_id,
        None,
        None,
        Some("ost-test1@scnetsolutions.com".into()),
    );
    let found: std::collections::HashMap<String, String> = [
        (
            "22222222-2222-4222-8222-222222222222",
            "ost-test2@scnetsolutions.com",
        ),
        (
            "44444444-4444-4444-8444-444444444444",
            "someone@example.com",
        ),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    let decide_ids = |ids: &[&str], me: Option<&crate::identity::AccountIdentity>| {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        decide("x", &Value::Null, Ok(&id_people_from(&ids, me, &found)))
    };
    // You (from your sign-in) and a test account the directory names: allowed.
    assert!(
        decide_ids(
            &[
                &format!("8:orgid:{me_id}"),
                "8:orgid:22222222-2222-4222-8222-222222222222"
            ],
            Some(&me)
        )
        .is_ok()
    );
    assert!(decide_ids(&["22222222-2222-4222-8222-222222222222"], Some(&me)).is_ok());
    // Someone else by MRI or directory id, someone the directory doesn't
    // name, someone's personal MRI: refused.
    for ids in [
        &["8:orgid:44444444-4444-4444-8444-444444444444"][..],
        &["44444444-4444-4444-8444-444444444444"],
        &["8:orgid:55555555-5555-4555-8555-555555555555"],
        &["8:live:.cid.abc123"],
        &["8:teamsvisitor:abc"],
    ] {
        let e = decide_ids(ids, Some(&me)).unwrap_err().to_string();
        assert!(e.contains("aren't OST test accounts"), "{ids:?}: {e}");
    }
    // Your own MRI when your sign-in isn't a test account's: refused.
    let real = crate::identity::AccountIdentity::work(
        me_id,
        None,
        None,
        Some("someone@example.com".into()),
    );
    assert!(decide_ids(&[&format!("8:orgid:{me_id}")], Some(&real)).is_err());
    assert_eq!(
        id_person(&format!("8:orgid:{}", me_id.to_uppercase()), Some(&me)),
        IdPerson::Me("ost-test1@scnetsolutions.com".into())
    );
}

#[test]
fn the_decision_wants_everyone_to_be_a_test_account() {
    let tests =
        json!({ "attendees": [{ "emailAddress": { "address": "ost-test5@scnetsolutions.com" } }] });
    let real = json!({ "organizer": { "emailAddress": { "address": "ost-test6@scnetsolutions.com" } },
        "attendees": [{ "emailAddress": { "address": "someone@example.com" } }] });
    assert!(decide("x", &tests, Ok(&json!([]))).is_ok());
    assert!(decide("x", &tests, Ok(&tests)).is_ok());
    // Someone in the body, someone already on the event (an update that
    // removes them, a cancellation, an answer), or people unread: refused.
    assert!(decide("x", &real, Ok(&json!([]))).is_err());
    assert!(decide("x", &tests, Ok(&real)).is_err());
    let e = decide("x", &tests, Err("403".into()))
        .unwrap_err()
        .to_string();
    assert!(e.contains("couldn't be read"), "{e}");
}

#[tokio::test]
async fn an_unknown_change_naming_anyone_is_refused_in_a_harness_run() {
    let u = url("https://outlook.office.com/owa/service.svc?action=MadeUpAction&app=Calendar");
    let names = serde_json::to_vec(
        &json!({ "Body": { "Recipients": [{ "address": "someone@example.com" }] } }),
    )
    .unwrap();
    let tests_only = serde_json::to_vec(
        &json!({ "Body": { "Recipients": [{ "address": "ost-test2@scnetsolutions.com" }] } }),
    )
    .unwrap();
    harness_run_in_tests(true);
    let e = check(&Method::POST, &u, &none(), Some(&names))
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("aren't OST test accounts"), "{e}");
    assert!(
        check(&Method::POST, &u, &none(), Some(&tests_only))
            .await
            .is_ok()
    );
    // A normal run: untouched.
    harness_run_in_tests(false);
    assert!(
        check(&Method::POST, &u, &none(), Some(&names))
            .await
            .is_ok()
    );
}

#[test]
fn every_calendar_request_goes_through_the_choke_point() {
    // (A new request in the calendar code that used reqwest's own send
    // would skip the check: none may. send_read is the check's own GET,
    // refused for anything else.)
    for (name, src) in [
        ("calendar.rs", include_str!("calendar.rs")),
        ("event_form.rs", include_str!("event_form.rs")),
        ("channel_meetings.rs", include_str!("channel_meetings.rs")),
    ] {
        assert!(!src.contains(".send()"), "{name} sends without the check");
        assert!(
            !src.contains(".send_timed()"),
            "{name} sends without the check"
        );
    }
    // The client's Graph writes (POST, PATCH, DELETE, PUT, beta) all do.
    let client = include_str!("client.rs");
    assert_eq!(client.matches(".send_timed_guarded()").count(), 8);
}

#[test]
fn only_calendar_requests_are_checked() {
    // Graph's chat posts, reactions, presence, files and Teams meetings, and
    // the middle tier's chats: never a calendar change, harness run or not.
    let g = "https://graph.microsoft.com/v1.0";
    let mt = "https://teams.microsoft.com/api/mt/amer/v2.0";
    for (m, u) in [
        (Method::POST, format!("{g}/chats/19:a@thread.v2/messages")),
        (Method::POST, format!("{g}/chats/19:a@thread.v2/messages/1/setReaction")),
        (Method::POST, format!("{g}/me/presence/setPresence")),
        (Method::PUT, format!("{g}/me/drive/root:/a.txt:/content")),
        (Method::POST, format!("{g}/me/onlineMeetings")),
        (Method::POST, format!("{g}/teams/t-1/channels/19:c@thread.tacv2/messages")),
        (Method::POST, format!("{mt}/users/me/chats")),
        (Method::POST, "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/19:a@thread.v2/messages".to_string()),
    ] {
        assert_eq!(classify(&m, &url(&u), &none(), &Value::Null), None, "{m} {u}");
    }
}

#[tokio::test]
async fn a_harness_runs_chat_writes_pass_whoever_they_name() {
    // (A test group chat's post, as the coverage agent's flows and #662's
    // test chat send it: the chat's safety is its own choice of chat.)
    harness_run_in_tests(true);
    let post = serde_json::to_vec(&json!({ "body": { "content": "hi" },
        "mentions": [{ "mentioned": { "user": { "userPrincipalName": "someone@example.com" } } }] })).unwrap();
    let u = url("https://graph.microsoft.com/v1.0/chats/19:test@thread.v2/messages");
    assert!(check(&Method::POST, &u, &none(), Some(&post)).await.is_ok());
    let members =
        serde_json::to_vec(&json!({ "members": [{ "email": "ost-test2@scnetsolutions.com" }] }))
            .unwrap();
    let mt = url("https://teams.microsoft.com/api/mt/amer/v2.0/users/me/chats");
    assert!(
        check(&Method::POST, &mt, &none(), Some(&members))
            .await
            .is_ok()
    );
    harness_run_in_tests(false);
}

#[tokio::test]
async fn a_teams_meetings_participants_are_checked() {
    let g = "https://graph.microsoft.com/v1.0";
    let with = |attendees: Value| {
        json!({ "subject": "s", "participants": {
        "organizer": { "upn": "ost-test1@scnetsolutions.com", "identity": { "user": { "id": "o-1" } } },
        "attendees": attendees } })
    };
    let real =
        with(json!([{ "upn": "someone@example.com", "identity": { "user": { "id": "u-1" } } }]));
    let tests = with(
        json!([{ "upn": "ost-test2@scnetsolutions.com", "identity": { "user": { "id": "u-2" } } }]),
    );
    let id_only = with(json!([{ "identity": { "user": { "id": "u-3" } } }]));
    let post = url(&format!("{g}/me/onlineMeetings"));
    let patch = url(&format!("{g}/me/onlineMeetings/m-1"));
    assert_eq!(
        classify(&Method::POST, &post, &none(), &real),
        Some(Target::Nothing)
    );
    assert_eq!(
        classify(&Method::PATCH, &patch, &none(), &tests),
        Some(Target::Nothing)
    );
    assert_eq!(
        classify(&Method::POST, &post, &none(), &json!({ "subject": "s" })),
        None
    );
    harness_run_in_tests(true);
    for (body, refused) in [(&real, true), (&id_only, true), (&tests, false)] {
        let b = serde_json::to_vec(body).unwrap();
        assert_eq!(
            check(&Method::POST, &post, &none(), Some(&b))
                .await
                .is_err(),
            refused,
            "{body}"
        );
        assert_eq!(
            check(&Method::PATCH, &patch, &none(), Some(&b))
                .await
                .is_err(),
            refused,
            "{body}"
        );
    }
    harness_run_in_tests(false);
    let b = serde_json::to_vec(&real).unwrap();
    assert!(check(&Method::POST, &post, &none(), Some(&b)).await.is_ok());
}

#[test]
fn a_team_calendars_event_and_the_personal_middle_tier_are_found() {
    let g = "https://graph.microsoft.com/v1.0";
    let c = |m: Method, u: &str| classify(&m, &url(u), &none(), &Value::Null);
    // A channel meeting's event: the team's members and the event's own
    // people (an attendee who isn't a member).
    assert_eq!(
        c(
            Method::POST,
            &format!("{g}/groups/g-1/events/AAMkG/forward")
        ),
        Some(Target::Group("g-1".into(), Some("AAMkG".into())))
    );
    let ical = "040000008200e00074c5b7101a82e00800000000";
    assert_eq!(
        c(
            Method::PUT,
            &format!(
                "https://teams.microsoft.com/api/mt/amer/v2.0/groups/smtp:team@example.com/calendars/events/{ical}/cancel"
            )
        ),
        Some(Target::GroupMail(
            "team@example.com".into(),
            Some(ical.into())
        ))
    );
    // A personal account's middle tier (teams.live.com).
    assert_eq!(
        c(
            Method::PUT,
            "https://teams.live.com/api/mt/v2.0/me/calendars/events/AAMkPersonal"
        ),
        Some(Target::Event("AAMkPersonal".into()))
    );
    assert_eq!(
        c(
            Method::POST,
            "https://teams.live.com/api/mt/v2.0/me/calendars/events"
        ),
        Some(Target::Nothing)
    );
}

#[tokio::test]
async fn send_read_is_for_reads_only() {
    let c = reqwest::Client::new();
    let e = c
        .post("http://127.0.0.1:9/x")
        .send_read()
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("Not a read"), "{e}");
}

#[test]
fn a_calendar_groups_id_is_no_event_and_gateway_queries_are_reads() {
    let svc =
        url("https://outlook.office.com/owa/service.svc?action=RenameCalendarGroup&app=Calendar");
    let rename = json!({ "groupId": { "__type": "ItemId:#Exchange", "Id": "AAMkGroup", "ChangeKey": "k" }, "newGroupName": "n" });
    assert_eq!(
        classify(&Method::POST, &svc, &none(), &rename),
        Some(Target::Nothing)
    );
    let gw = url("https://outlook.office.com/outlookgatewayb2/graphql");
    let reads = json!([{ "operationName": "GetScheduleWithLocationFWH", "query": "query GetScheduleWithLocationFWH($x: X) { a }",
        "variables": { "schedules": ["someone@example.com"] } }]);
    assert_eq!(classify(&Method::POST, &gw, &none(), &reads), None);
    let change = json!([{ "operationName": "UpdateFlexibleWorkingHours", "query": "mutation UpdateFlexibleWorkingHours { a }" }]);
    assert_eq!(
        classify(&Method::POST, &gw, &none(), &change),
        Some(Target::Nothing)
    );
}

#[test]
fn a_person_known_only_by_an_id_that_resolves_to_a_test_account_is_allowed() {
    // (Codex on #776: an ID-only attendee resolved to a test account was still counted as not one,
    // by the body's own scan; the signed-in test account's own MRI too.)
    let me_id = "11111111-1111-4111-8111-111111111111";
    let me = crate::identity::AccountIdentity::work(
        me_id,
        None,
        None,
        Some("ost-test1@scnetsolutions.com".into()),
    );
    let found: std::collections::HashMap<String, String> = [
        (
            "22222222-2222-4222-8222-222222222222",
            "ost-test2@scnetsolutions.com",
        ),
        (
            "44444444-4444-4444-8444-444444444444",
            "someone@example.com",
        ),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    let body = json!({
        "organizer": { "mri": format!("8:orgid:{me_id}") },
        "attendees": [{ "mri": "8:orgid:22222222-2222-4222-8222-222222222222" }],
        "participants": { "attendees": [{ "identity": { "user": { "id": "22222222-2222-4222-8222-222222222222" } } }] }
    });
    let ids = person_ids(&body);
    let cleared = cleared_ids(&ids, Some(&me), &found);
    let people = id_people_from(&ids, Some(&me), &found);
    assert!(decide_cleared("x", &body, Ok(&people), &cleared).is_ok());
    // Without the lookups (nothing cleared): refused, as before.
    assert!(decide("x", &body, Ok(&people)).is_err());
    // Someone the directory names as not a test account stays refused, and so does an explicit
    // non-test address beside cleared ids.
    let real = json!({ "attendees": [{ "mri": "8:orgid:44444444-4444-4444-8444-444444444444" }] });
    let rids = person_ids(&real);
    let r = decide_cleared(
        "x",
        &real,
        Ok(&id_people_from(&rids, Some(&me), &found)),
        &cleared_ids(&rids, Some(&me), &found),
    );
    assert!(r.is_err());
    let mixed = json!({ "attendees": [{ "mri": "8:orgid:22222222-2222-4222-8222-222222222222" },
        { "address": "someone@example.com" }] });
    let mids = person_ids(&mixed);
    assert!(
        decide_cleared(
            "x",
            &mixed,
            Ok(&id_people_from(&mids, Some(&me), &found)),
            &cleared_ids(&mids, Some(&me), &found)
        )
        .is_err()
    );
}

// ── A hosted page's question (TASK-0844) ──────────────────────────────────

/// HMAC-SHA-256 as RFC 2104 writes it, from SHA-256 alone: a check on
/// [`page_answer_sig`] that doesn't share its code.
fn rfc2104_hmac_sha256(key: &[u8], msg: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let pad = |b: u8| k.iter().map(|x| x ^ b).collect::<Vec<u8>>();
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(msg)
        .finalize();
    let outer = Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize();
    outer.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn the_page_guards_answers_are_signed_for_their_question_verdict_and_request() {
    // This run's key (no key is written down here): long, and the same
    // each time it's asked for.
    let key = page_key();
    assert!(key.len() >= 64);
    assert_eq!(page_key(), key);
    let id = "0123456789abcdef0123456789abcdef";
    // (A body with a character JavaScript counts as two units.)
    let r = PageRequest {
        method: "PATCH".into(),
        url: "https://graph.microsoft.com/v1.0/me/events/AAMk1".into(),
        action: String::new(),
        post_data: String::new(),
        body: "{\"subject\":\"x \u{1F600}\"}".into(),
    };
    for (ok, word) in [(true, "ok"), (false, "no")] {
        let text = format!(
            "ost-harness-check|{id}|{word}|5:PATCH|48:https://graph.microsoft.com/v1.0/me/events/AAMk1|0:|0:|18:{}",
            r.body
        );
        assert_eq!(page_answer_text(id, ok, &r), text);
        assert_eq!(
            page_answer_sig(key, id, ok, &r),
            rfc2104_hmac_sha256(key.as_bytes(), text.as_bytes())
        );
    }
    assert_ne!(
        page_answer_sig(key, id, true, &r),
        page_answer_sig(key, id, false, &r)
    );
    assert_ne!(
        page_answer_sig(key, "ffffffffffffffffffffffffffffffff", true, &r),
        page_answer_sig(key, id, true, &r)
    );
    // Another request under the same id and verdict: another signature.
    let other = PageRequest {
        url: "https://graph.microsoft.com/v1.0/me/events/AAMk2".into(),
        ..r.clone()
    };
    assert_ne!(
        page_answer_sig(key, id, true, &other),
        page_answer_sig(key, id, true, &r)
    );
}

#[test]
fn a_question_id_is_answered_once_and_only_in_a_harness_run() {
    let fresh = || format!("{}", uuid::Uuid::new_v4().simple());
    // Outside a harness run: a no, and nothing kept (the same id is still
    // new in a run).
    harness_run_in_tests(false);
    let id = fresh();
    assert!(!page_question_first(&id));
    harness_run_in_tests(true);
    assert!(page_question_first(&id));
    assert!(!page_question_first(&id));
    assert!(page_question_first(&fresh()));
    // Past the cap, every new id is a no.
    for _ in 0..PAGE_QUESTIONS_MAX {
        if !page_question_first(&fresh()) {
            break;
        }
    }
    assert!(!page_question_first(&fresh()));
}

#[test]
fn a_pages_question_is_read_as_a_change_request_only() {
    let q = |method: &str, url: &str, action: &str, post: &str| PageRequest {
        method: method.into(),
        url: url.into(),
        action: action.into(),
        post_data: post.into(),
        body: String::new(),
    };
    let (m, u, h) = page_request(&q(
        "post",
        "https://outlook.office.com/owa/service.svc?action=UpdateCalendarEvent",
        "UpdateCalendarEvent",
        "%7B%7D",
    ))
    .unwrap();
    assert_eq!(m, Method::POST);
    assert_eq!(u.host_str(), Some("outlook.office.com"));
    assert_eq!(h.get("action").unwrap(), "UpdateCalendarEvent");
    assert_eq!(h.get("x-owa-urlpostdata").unwrap(), "%7B%7D");
    for method in ["PUT", "PATCH", "DELETE"] {
        assert!(
            page_request(&q(
                method,
                "https://graph.microsoft.com/v1.0/me/events/A",
                "",
                ""
            ))
            .is_some()
        );
    }
    // A read, an address that isn't https, a header that can't be one: none.
    assert!(
        page_request(&q(
            "GET",
            "https://graph.microsoft.com/v1.0/me/events/A",
            "",
            ""
        ))
        .is_none()
    );
    assert!(
        page_request(&q(
            "POST",
            "http://graph.microsoft.com/v1.0/me/events",
            "",
            ""
        ))
        .is_none()
    );
    assert!(page_request(&q("POST", "not an address", "", "")).is_none());
    assert!(
        page_request(&q(
            "POST",
            "https://outlook.office.com/owa/service.svc",
            "a\nb",
            ""
        ))
        .is_none()
    );
}

#[tokio::test]
async fn a_pages_change_is_held_to_the_rule_in_a_harness_run_only() {
    let page = |method: &str, url: &str, body: serde_json::Value| PageRequest {
        method: method.into(),
        url: url.into(),
        body: body.to_string(),
        ..Default::default()
    };
    let tests =
        json!({ "attendees": [{ "emailAddress": { "address": "ost-test5@scnetsolutions.com" } }] });
    let real = json!({ "attendees": [{ "emailAddress": { "address": "someone@example.com" } }] });
    let new = page(
        "POST",
        "https://graph.microsoft.com/v1.0/me/events",
        tests.clone(),
    );
    // Not a harness run: never a yes (no guard is there to ask).
    harness_run_in_tests(false);
    assert!(check_page(&new).await.is_err());
    harness_run_in_tests(true);
    // A new event: no, even naming only test accounts (the page asks only
    // about an existing event, and a yes needs that event's people read).
    let e = check_page(&new).await.unwrap_err().to_string();
    assert!(e.contains("names no event"), "{e}");
    // An existing event whose body names someone else: no (here its
    // people can't be read either, without a sign-in).
    let e = check_page(&page(
        "PATCH",
        "https://graph.microsoft.com/v1.0/me/events/AAMk1",
        real,
    ))
    .await
    .unwrap_err()
    .to_string();
    assert!(e.starts_with("Refused in a test run"), "{e}");
    // An existing event: its people are read; here they can't be (no
    // sign-in), so no.
    let e = check_page(&page(
        "PATCH",
        "https://graph.microsoft.com/v1.0/me/events/AAMk1",
        tests,
    ))
    .await
    .unwrap_err()
    .to_string();
    assert!(e.contains("couldn't be read"), "{e}");
    // A read: no.
    assert!(
        check_page(&page(
            "GET",
            "https://graph.microsoft.com/v1.0/me/events/AAMk1",
            json!(null)
        ))
        .await
        .is_err()
    );
    harness_run_in_tests(false);
}

/// A page's change named in two places, x-owa-urlpostdata and a body, is a
/// no before anything is read: OST reads the header's JSON only, so a body
/// naming another event would go unread (the coordinator's review of #926).
/// One or the other alone is held to the rule as before.
#[tokio::test]
async fn a_pages_change_named_in_both_postdata_and_body_is_refused_before_anything_is_read() {
    let svc = "https://outlook.office.com/owa/service.svc?action=UpdateItem";
    let item = |id: &str| {
        json!({ "Body": { "ItemChanges": [{ "ItemId": { "__type": "ItemId:#Exchange", "Id": id } }] } })
            .to_string()
    };
    let encoded = |s: &str| s.bytes().map(|b| format!("%{b:02X}")).collect::<String>();
    let page = |post_data: String, body: String| PageRequest {
        method: "POST".into(),
        url: svc.into(),
        action: "UpdateItem".into(),
        post_data,
        body,
    };
    harness_run_in_tests(true);
    let e = check_page(&page(encoded(&item("AAkA")), item("AAkB")))
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("names its change in two places"), "{e}");
    // One place alone: the event is placed and its people read; here they
    // can't be (no sign-in), so no, but for that reason.
    for (post_data, body) in [
        (encoded(&item("AAkA")), String::new()),
        (encoded(&item("AAkA")), " \n".into()),
        (String::new(), item("AAkB")),
    ] {
        let e = check_page(&page(post_data, body))
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("couldn't be read"), "{e}");
    }
    harness_run_in_tests(false);
}

/// A page's question gets a yes only for an event the classifier places:
/// an id form or host it doesn't know (outlook.live.com), or a change
/// naming no event, is a no before anything is read (TASK-0844, Codex P1
/// on #926: such a change was held to the body's people only).
#[test]
fn a_pages_change_must_name_an_event_ost_can_read() {
    let url = |u: &str| reqwest::Url::parse(u).unwrap();
    let none = HeaderMap::new();
    let mut owa = HeaderMap::new();
    owa.insert("action", "UpdateItem".parse().unwrap());
    let item = json!({ "Body": { "ItemChanges": [{ "ItemId": { "__type": "ItemId:#Exchange", "Id": "AAkX" } }] } });
    let empty = json!({ "Body": { "ItemChanges": [] } });
    let placed = |m: &Method, u: &str, h: &HeaderMap, b: &serde_json::Value| {
        page_target(m, &url(u), h, b).ok()
    };
    // outlook.live.com: a host the classifier doesn't place, with an
    // ItemId, a Graph id or a middle-tier id: no.
    for u in [
        "https://outlook.live.com/owa/service.svc?action=UpdateItem",
        "https://outlook.live.com/calendar/api/v2.0/me/events/AAMk1",
        "https://outlook.live.com/mt/calendars/default/events/AAMk1",
    ] {
        assert_eq!(placed(&Method::POST, u, &owa, &item), None, "{u}");
        assert_eq!(placed(&Method::PATCH, u, &none, &json!({})), None, "{u}");
    }
    // Outlook's ItemId: placed with one, no without.
    let svc = "https://outlook.office.com/owa/service.svc?action=UpdateItem";
    assert_eq!(
        placed(&Method::POST, svc, &owa, &item),
        Some(Target::Event("AAkX".into()))
    );
    assert_eq!(placed(&Method::POST, svc, &owa, &empty), None);
    // A batch reaching two events: no (only one would be read); the same
    // event twice is still that event.
    let change = |id: &str| json!({ "ItemId": { "__type": "ItemId:#Exchange", "Id": id } });
    let two = json!({ "Body": { "ItemChanges": [change("AAkX"), change("AAkY")] } });
    let twice = json!({ "Body": { "ItemChanges": [change("AAkX"), change("AAkX")] } });
    assert_eq!(placed(&Method::POST, svc, &owa, &two), None);
    assert_eq!(
        placed(&Method::POST, svc, &owa, &twice),
        Some(Target::Event("AAkX".into()))
    );
    // Graph's id: placed with one, no for the collection (a new event).
    assert_eq!(
        placed(
            &Method::PATCH,
            "https://graph.microsoft.com/v1.0/me/events/AAMk1",
            &none,
            &json!({})
        ),
        Some(Target::Event("AAMk1".into()))
    );
    assert_eq!(
        placed(
            &Method::POST,
            "https://graph.microsoft.com/v1.0/me/events",
            &none,
            &json!({})
        ),
        None
    );
    // The middle tier's id: placed with one, no without.
    assert_eq!(
        placed(
            &Method::PUT,
            "https://teams.microsoft.com/api/mt/part/amer-02/v2.0/me/calendars/default/events/AAMk1",
            &none,
            &json!({})
        ),
        Some(Target::Event("AAMk1".into()))
    );
    assert_eq!(
        placed(
            &Method::POST,
            "https://teams.microsoft.com/api/mt/part/amer-02/v2.0/me/calendars/default/events",
            &none,
            &json!({})
        ),
        None
    );
    // A read or a request that isn't a calendar's: no.
    assert_eq!(
        placed(
            &Method::GET,
            "https://graph.microsoft.com/v1.0/me/events/AAMk1",
            &none,
            &json!({})
        ),
        None
    );
    assert_eq!(
        placed(
            &Method::POST,
            "https://graph.microsoft.com/v1.0/me/chats",
            &none,
            &json!({})
        ),
        None
    );
}

/// An event's people read back empty name no one, so they clear nothing.
#[test]
fn an_empty_read_of_an_events_people_names_no_one() {
    assert!(!people_named(&json!([])));
    assert!(!people_named(&json!([[], []])));
    assert!(!people_named(&json!([""])));
    assert!(!people_named(&json!(null)));
    assert!(people_named(&json!(["ost-test1@scnetsolutions.com"])));
    assert!(people_named(
        &json!([[], [{ "address": "ost-test1@scnetsolutions.com" }]])
    ));
}
