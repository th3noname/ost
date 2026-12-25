// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The calendar pane's groups, the work plan and the weather against the
//! local test server ([`crate::test_support::MockServer`]): what Outlook
//! on the web, its REST API and its GraphQL gateway are sent, and how
//! their answers (and refusals) are read.

use super::*;
use crate::test_support::{self as ts, MockServer, Reply, Request};
use serde_json::{Value, json};

const OWA: &str = "https://outlook.office.com/owa/service.svc?action=";
const REST: &str = "https://outlook.office.com/api/v2.0/me/";
const GATEWAY: &str = "https://outlook.office.com/outlookgatewayb2/graphql";
const WEATHER: &str = "https://outlook.office.com/ows/beta/WeatherService/forecast";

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

fn posts(server: &MockServer, prefix: &str) -> Vec<Request> {
    server
        .requests_to(prefix)
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect()
}

#[tokio::test]
async fn calendar_groups_are_made_renamed_and_deleted_in_outlook() {
    let server = MockServer::start();
    let _client = web(&server);
    for a in [
        "CreateCalendarGroup",
        "RenameCalendarGroup",
        "DeleteCalendarGroup",
    ] {
        server.json(
            "POST",
            &format!("{OWA}{a}"),
            200,
            json!({"WasSuccessful": true, "Action": a}),
        );
    }
    let v = calendar_group_action("createGroup", &json!({"name": " Projects "}))
        .await
        .unwrap();
    assert_eq!(v["Action"], "CreateCalendarGroup");
    let r = &posts(&server, &format!("{OWA}CreateCalendarGroup"))[0];
    assert_eq!(owa_json(r), json!({"newGroupName": "Projects"}));

    calendar_group_action(
        "renameGroup",
        &json!({"name": "Work", "id": "AAMk+g/1=", "changeKey": "CK-1_x"}),
    )
    .await
    .unwrap();
    let r = &posts(&server, &format!("{OWA}RenameCalendarGroup"))[0];
    assert_eq!(
        owa_json(r),
        json!({"groupId": {"__type": "ItemId:#Exchange", "Id": "AAMk+g/1=", "ChangeKey": "CK-1_x"}, "newGroupName": "Work"})
    );

    calendar_group_action("deleteGroup", &json!({"id": "AAMk+g/1="}))
        .await
        .unwrap();
    let r = &posts(&server, &format!("{OWA}DeleteCalendarGroup"))[0];
    assert_eq!(owa_json(r), json!({"groupId": "AAMk+g/1="}));

    // What isn't a group, or a name, never reaches Outlook.
    for (op, a, want) in [
        ("createGroup", json!({"name": "  "}), "needs a name"),
        (
            "renameGroup",
            json!({"name": "x".repeat(256), "id": "A", "changeKey": "B"}),
            "needs a name",
        ),
        (
            "renameGroup",
            json!({"name": "Work", "id": "A", "changeKey": ""}),
            "Not a group",
        ),
        (
            "renameGroup",
            json!({"name": "Work", "id": "A B", "changeKey": "C"}),
            "Not a group",
        ),
        ("deleteGroup", json!({"id": "../x"}), "Not a group"),
        ("deleteGroup", json!({"id": "a".repeat(400)}), "Not a group"),
        ("moveGroup", json!({}), "Not a group"),
        ("frobGroup", json!({}), "Not a group action: frobGroup"),
    ] {
        let err = calendar_group_action(op, &a).await.unwrap_err();
        assert!(err.to_string().contains(want), "{op}: {err}");
    }
    assert_eq!(server.requests_to(OWA).len(), 3);

    // Outlook's refusal.
    server.json(
        "POST",
        &format!("{OWA}DeleteCalendarGroup"),
        200,
        json!({"WasSuccessful": false, "ErrorCode": 7}),
    );
    let err = calendar_group_action("deleteGroup", &json!({"id": "AAMk"}))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("Outlook refused it (7)"), "{err}");
}

#[tokio::test]
async fn groups_and_calendars_move_by_outlooks_reorder() {
    let server = MockServer::start();
    let _client = web(&server);
    server.json(
        "POST",
        &format!("{REST}calendarGroups/"),
        200,
        json!({"DisplayOrder": "05"}),
    );
    server.json(
        "POST",
        &format!("{REST}calendars/"),
        200,
        json!({"DisplayOrder": "06"}),
    );
    let v = calendar_group_action(
        "moveGroup",
        &json!({"id": "AAMk+g/1=", "prev": "0A", "next": "0f"}),
    )
    .await
    .unwrap();
    assert_eq!(v["DisplayOrder"], "05");
    let r = &posts(&server, &format!("{REST}calendarGroups/"))[0];
    // Its REST id: the EWS id in URL-safe base64.
    assert_eq!(r.path(), "/api/v2.0/me/calendarGroups/AAMk_g-1=/reorder");
    assert_eq!(
        r.json(),
        json!({"PreviousDisplayOrder": "0A", "NextDisplayOrder": "0f"})
    );
    assert_eq!(
        r.header("x-anchormailbox").unwrap(),
        format!("OID:{}@{}", ts::ME_OID, ts::TENANT)
    );
    assert!(r.header("prefer").unwrap().contains("ReorderCalendars"));
    assert_eq!(r.header("user-agent"), Some(OWA_USER_AGENT));

    // Orders that aren't Outlook's hex are left out (the top, or the end).
    calendar_group_action(
        "moveCalendar",
        &json!({"id": "Cal1", "prev": "zz", "next": null}),
    )
    .await
    .unwrap();
    let r = &posts(&server, &format!("{REST}calendars/"))[0];
    assert_eq!(r.path(), "/api/v2.0/me/calendars/Cal1/reorder");
    assert_eq!(r.json(), json!({}));

    // Outlook's failure, said.
    server.on("POST", &format!("{REST}calendars/Bad"), |_| {
        Reply::text(409, "conflict")
    });
    let err = calendar_group_action("moveCalendar", &json!({"id": "Bad"}))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("Outlook said 409"), "{err}");
    assert!(err.to_string().contains("conflict"), "{err}");
}

#[tokio::test]
async fn arrange_by_name_moves_one_calendar_at_a_time() {
    let server = MockServer::start();
    let _client = web(&server);
    // Beta is first and Alpha second: Alpha moves before Beta, and Outlook
    // gives it order 00, after which the names are in order.
    server.json(
        "POST",
        &format!("{REST}calendars/B/reorder"),
        200,
        json!({"DisplayOrder": "00"}),
    );
    let calendars = json!({"calendars": [
        {"entry_id": "A", "order": "01", "name": "Beta"},
        {"entry_id": "B", "order": "02", "name": "alpha"},
        // Not an entry Outlook can move: left as it is.
        {"entry_id": "C D", "order": "03", "name": "Aardvark"},
        {"entry_id": "E", "order": "", "name": "Aaa"},
    ]});
    let v = calendar_group_action("arrangeGroup", &calendars)
        .await
        .unwrap();
    assert_eq!(v, json!({"moved": 1}));
    let sent = posts(&server, REST);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].json(), json!({"NextDisplayOrder": "01"}));

    // Already in order: nothing moves.
    let v = calendar_group_action(
        "arrangeGroup",
        &json!({"calendars": [{"entry_id": "A", "order": "01", "name": "a"}]}),
    )
    .await
    .unwrap();
    assert_eq!(v, json!({"moved": 0}));

    // An answer without its new place stops it.
    server.json(
        "POST",
        &format!("{REST}calendars/Y/reorder"),
        200,
        json!({}),
    );
    let two = |second: &str| {
        json!({"calendars": [
            {"entry_id": "X", "order": "01", "name": "b"},
            {"entry_id": second, "order": "02", "name": "a"},
        ]})
    };
    let err = calendar_group_action("arrangeGroup", &two("Y"))
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("didn't say where it went"),
        "{err}"
    );

    // Outlook putting it back where it was every time: it gives up.
    server.json(
        "POST",
        &format!("{REST}calendars/Z/reorder"),
        200,
        json!({"DisplayOrder": "03"}),
    );
    let err = calendar_group_action("arrangeGroup", &two("Z"))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("didn't settle"), "{err}");
    assert_eq!(server.requests_to(&format!("{REST}calendars/Z/")).len(), 2);
}

#[tokio::test]
async fn the_work_plan_is_read_and_set_through_outlooks_gateway() {
    let server = MockServer::start();
    let _client = web(&server);
    server.json(
        "POST",
        GATEWAY,
        200,
        json!([{"data": {"flexibleWorkingHoursView": {"segments": [{
            "id": "seg1", "workLocationType": "Office",
            "start": {"dateTime": "2026-12-10T09:00:00", "timeZone": {"name": "Pacific Standard Time"}},
            "end": {"dateTime": "2026-12-10T17:00:00"},
            "occurrenceDetails": {"seriesId": "s1", "seriesMasterId": "m1"},
            "workLocationDetails": {"displayName": "Building 4"},
        }]}}}]),
    );
    let plan = work_plan("me@example.test", "2026-12-10", "2026-12-11")
        .await
        .unwrap();
    assert_eq!(
        plan,
        json!([{"id": "seg1", "type": "Office", "start": "2026-12-10T09:00:00",
            "end": "2026-12-10T17:00:00", "timeZone": "Pacific Standard Time",
            "seriesId": "s1", "seriesMasterId": "m1", "place": "Building 4"}])
    );
    let r = &posts(&server, GATEWAY)[0];
    let body = r.json();
    assert_eq!(body[0]["operationName"], "WorkingHours");
    assert_eq!(
        body[0]["variables"]["request"],
        json!({"mailboxId": "me@example.test", "startView": "2026-12-10", "endView": "2026-12-11"})
    );
    assert_eq!(r.header("x-req-source"), Some("Calendar"));

    // A day set to Remote: its segment with the new type, in its zone.
    server.json("POST", GATEWAY, 200, json!([{"data": {}}]));
    set_work_location("me@example.test", &plan[0], "Remote")
        .await
        .unwrap();
    let sent = posts(&server, GATEWAY);
    let seg = &sent[1].json()[0]["variables"]["input"]["updateDetails"]["segment"];
    assert_eq!(seg["id"], "seg1");
    assert_eq!(seg["workLocationType"], "Remote");
    assert_eq!(seg["start"]["timeZone"]["name"], "Pacific Standard Time");
    assert_eq!(seg["occurrenceDetails"]["seriesMasterId"], "m1");
    // A segment without a zone is UTC's.
    set_work_location("me@example.test", &json!({"id": "s2"}), "Office")
        .await
        .unwrap();
    let sent = posts(&server, GATEWAY);
    assert_eq!(
        sent[2].json()[0]["variables"]["input"]["updateDetails"]["segment"]["end"]["timeZone"]["name"],
        "UTC"
    );
    // Not a work location: nothing is sent.
    assert!(
        set_work_location("me@example.test", &plan[0], "Moon")
            .await
            .is_err()
    );
    assert_eq!(posts(&server, GATEWAY).len(), 3);
    // The gateway's error, said; Out of office too.
    server.json(
        "POST",
        GATEWAY,
        200,
        json!([{"errors": [{"message": "Segment not found"}]}]),
    );
    let err = set_work_location("me@example.test", &plan[0], "Office")
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("Work location: Segment not found"),
        "{err}"
    );
    let err = set_time_off(
        "me@example.test",
        "2026-12-24T00:00:00Z",
        "2026-12-26T00:00:00Z",
        "UTC",
        "Holiday",
    )
    .await
    .unwrap_err();
    assert!(
        err.to_string().contains("Out of office: Segment not found"),
        "{err}"
    );
    server.json("POST", GATEWAY, 200, json!([{"data": {}}]));
    set_time_off(
        "me@example.test",
        "2026-12-24T00:00:00Z",
        "2026-12-26T00:00:00Z",
        "UTC",
        " Holiday ",
    )
    .await
    .unwrap();
    let last = posts(&server, GATEWAY).pop().unwrap().json();
    let seg = &last[0]["variables"]["input"]["updateDetails"]["segment"];
    assert_eq!(
        (seg["workLocationType"].as_str(), seg["subject"].as_str()),
        (Some("TimeOff"), Some("Holiday"))
    );
    assert_eq!(seg["isAllDay"], true);
    // The gateway refusing: its status said.
    server.on("POST", GATEWAY, |_| Reply::text(503, "busy"));
    let err = work_plan("me@example.test", "a", "b").await.unwrap_err();
    assert!(err.to_string().contains("503"), "{err}");
}

#[tokio::test]
async fn whos_in_the_office_is_your_collaborators_with_an_office_day() {
    let server = MockServer::start();
    let _client = web(&server);
    server.on("POST", GATEWAY, |r| {
        let body = r.text();
        if body.contains("GetCollaborators") {
            Reply::json(
                200,
                json!({"data": {"listCollaborators": {"collaborators": [
                    {"primarySmtpAddress": "ann@example.test"},
                    {"primarySmtpAddress": "bob@example.test"},
                    {"primarySmtpAddress": "not-an-address"},
                ]}}}),
            )
        } else {
            Reply::json(
                200,
                json!([{"data": {"getSchedule": {"schedules": [
                    {"scheduleId": "ann@example.test", "flexibleWorkingHours": [{"workLocationType": "Office"}]},
                    {"scheduleId": "bob@example.test", "flexibleWorkingHours": [{"workLocationType": "Remote"}]},
                ]}}}]),
            )
        }
    });
    let people = office_colleagues(
        "me@example.test",
        "me@example.test",
        "2026-12-10T00:00:00",
        "2026-12-11T00:00:00",
        "UTC",
    )
    .await
    .unwrap();
    assert_eq!(people, vec!["ann@example.test"]);
    let sent = posts(&server, GATEWAY);
    assert_eq!(sent.len(), 2);
    let first = sent[0].json();
    // Places names your mailbox by its object id.
    assert_eq!(
        first["variables"]["input"]["mailboxId"],
        format!("OID:{}@{}", ts::ME_OID, ts::TENANT)
    );
    assert_eq!(
        first["variables"]["input"]["groupsToInclude"],
        json!(["Suggested"])
    );
    let second = sent[1].json();
    assert_eq!(second[0]["operationName"], "GetScheduleWithLocationFWH");
    assert_eq!(
        second[0]["variables"]["input"]["schedules"],
        json!(["ann@example.test", "bob@example.test"])
    );
    assert_eq!(second[0]["variables"]["input"]["viewType"], "WorkPlansOnly");

    // No collaborators: nobody, and no schedule asked for.
    server.json(
        "POST",
        GATEWAY,
        200,
        json!({"data": {"listCollaborators": {"collaborators": []}}}),
    );
    let people = office_colleagues("me@example.test", "me@example.test", "a", "b", "UTC")
        .await
        .unwrap();
    assert!(people.is_empty());
    assert_eq!(posts(&server, GATEWAY).len(), 3);
}

#[tokio::test]
async fn the_weather_is_outlooks_forecast_for_the_first_place() {
    let server = MockServer::start();
    let _client = web(&server);
    // No place set: no weather, and nothing asked.
    assert_eq!(
        weather(&json!({"enabled": true, "unit": 1})).await.unwrap(),
        Value::Null
    );
    assert!(server.requests_to(WEATHER).is_empty());
    // Where Teams wouldn't offer it (TASK-0799): nothing asked, no place sent.
    let seattle =
        json!([{"Name": "Seattle", "LocationId": "loc1", "Latitude": "47.6", "Longitude": -122.3}]);
    for off in [
        json!({"enabled": false, "unit": 1, "locations": seattle}),
        json!({"unit": 1, "locations": seattle}),
    ] {
        assert_eq!(weather(&off).await.unwrap(), Value::Null, "{off}");
    }
    assert!(server.requests_to(WEATHER).is_empty());
    // Enabled by the view, but this run's gate shut or not read yet (a
    // device's copy of the week from an earlier run): nothing asked either.
    let open = WeatherGate {
        flight: Some(true),
        privacy: true,
        roaming: false,
        connected: true,
    };
    let on = json!({"enabled": true, "unit": 1, "locations": seattle});
    for gate in [
        None,
        Some(WeatherGate {
            connected: false,
            ..open
        }),
    ] {
        test_boot::GATE.with(|g| g.set(gate));
        assert_eq!(weather(&on).await.unwrap(), Value::Null, "{gate:?}");
    }
    assert!(server.requests_to(WEATHER).is_empty());
    test_boot::GATE.with(|g| g.set(Some(open)));

    server.json(
        "POST",
        WEATHER,
        200,
        json!({"WeatherLocations": [{
            "Id": {"Name": "Seattle"},
            "Conditions": {"temp": 7, "cap": "Rain", "icon": 3},
            "MultidayForecast": {"days": [
                {"valid": "2026-12-10T00:00:00", "tempHi": 9, "tempLo": 4, "cap": "Rain", "icon": 3, "precip": 80},
            ]},
        }]}),
    );
    let w = weather(&json!({"enabled": true, "unit": 1, "locations": [
        {"Name": "Seattle", "LocationId": "loc1", "Latitude": "47.6", "Longitude": -122.3},
        {"Name": "Elsewhere"},
    ]}))
    .await
    .unwrap();
    assert_eq!(w["unit"], "C");
    assert_eq!(w["place"], "Seattle");
    assert_eq!(w["now"], json!({"temp": 7, "cap": "Rain", "icon": 3}));
    assert_eq!(w["days"][0]["date"], "2026-12-10");
    assert_eq!(w["days"][0]["precip"], 80);
    let r = &posts(&server, WEATHER)[0];
    let b = r.json();
    assert_eq!(b["units"], "C");
    assert_eq!(b["days"], 5);
    assert_eq!(b["ids"][0]["Latitude"], 47.6);
    assert_eq!(b["ids"][0]["Longitude"], -122.3);
    assert_eq!(b["ids"][0]["EntityId"], "loc1");

    // Fahrenheit otherwise; a place without coordinates is at 0, 0.
    let w = weather(&json!({"enabled": true, "unit": 2, "locations": [{"Name": "Nowhere"}]}))
        .await
        .unwrap();
    assert_eq!(w["unit"], "F");
    let b = posts(&server, WEATHER)[1].json();
    assert_eq!(
        (b["units"].as_str(), b["ids"][0]["Latitude"].as_f64()),
        (Some("F"), Some(0.0))
    );
}
