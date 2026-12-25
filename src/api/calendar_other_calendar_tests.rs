// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A new event in another of your calendars (the form's calendar picker),
//! against the local test server.

use super::*;
use crate::test_support::{self as ts, MockServer};
use serde_json::json;

const GRAPH: &str = "https://graph.microsoft.com/v1.0";

#[tokio::test]
async fn an_event_in_another_calendar_goes_to_graph() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/calendars/"),
        201,
        json!({"id": "EV1", "subject": "Plan"}),
    );
    let form = MeetingForm {
        subject: "Plan".into(),
        start: "2026-12-01T10:00:00-05:00".into(),
        end: "2026-12-01T10:30:00-05:00".into(),
        time_zone: "EasternSt".into(),
        calendar_id: "AAMk-cal_2".into(),
        ..Default::default()
    };
    let me = Me {
        name: "Test User".into(),
        mail: "test.user@example.test".into(),
        mri: format!("8:orgid:{}", ts::ME_OID),
    };
    let v = schedule(&client, &form, &me).await.unwrap();
    assert_eq!(v["id"], "EV1");
    let sent: Vec<_> = server
        .requests_to(&format!("{GRAPH}/me/calendars/"))
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].url.contains("/events"), "{}", sent[0].url);
    assert_eq!(sent[0].json()["subject"], "Plan");
    // Not the middle tier.
    assert!(
        server
            .requests_to("https://teams.microsoft.com/api/mt/")
            .iter()
            .all(|r| r.method != "POST")
    );
}

/// The form a new event on another calendar sends (MeetingForm.qml through
/// CalendarView.qml: local times with their offset, the repeat's range as
/// local midnights).
fn other_calendar_form(
    start: &str,
    end: &str,
    recurrence: Option<serde_json::Value>,
) -> MeetingForm {
    MeetingForm {
        calendar_id: "AAMk-cal_2".into(),
        subject: "Plan".into(),
        start: start.into(),
        end: end.into(),
        recurrence,
        ..Default::default()
    }
}

fn weekly(days: &[u64], start_date: &str, end_date: Option<&str>) -> serde_json::Value {
    let mut range = json!({"startDate": start_date});
    if let Some(e) = end_date {
        range["endDate"] = json!(e);
    }
    json!({"pattern": {"patternType": 2, "weekly": {"interval": 1, "daysOfTheWeek": days}}, "range": range})
}

/// When `wall` (a local time) on `day` falls, in UTC, in the zone Graph
/// was sent: what a series in that zone holds an occurrence of it to.
fn occurrence_utc(body: &serde_json::Value, day: &str, wall: &str) -> String {
    let zone = body["start"]["timeZone"].as_str().unwrap();
    let tz = super::super::events_tz::zone_named(zone).unwrap();
    let dt = crate::clock::parse_naive(&format!("{day}T{wall}"), "%Y-%m-%dT%H:%M:%S").unwrap();
    crate::clock::format(
        &crate::clock::single(&tz, dt)
            .unwrap()
            .timestamp()
            .to_zoned_datetime(jiff::tz::TimeZone::UTC),
        "%Y-%m-%dT%H:%M",
    )
}

#[test]
fn a_wednesday_evening_weekly_in_pacific_repeats_on_wednesdays_at_its_time() {
    // 17:00 Pacific is 01:00 UTC on Thursday: sent in UTC, Graph read
    // "wednesday" in UTC and the series fell on Tuesday evenings.
    let form = other_calendar_form(
        "2026-12-23T17:00:00-08:00",
        "2026-12-23T17:30:00-08:00",
        Some(weekly(
            &[3],
            "2026-12-23T00:00:00-08:00",
            Some("2027-03-31T00:00:00-07:00"),
        )),
    );
    let b = graph_event_from_form(&form, "PacificSt").unwrap();
    assert_eq!(
        (&b["start"], &b["end"]),
        (
            &json!({"dateTime": "2026-12-23T17:00:00", "timeZone": "Pacific Standard Time"}),
            &json!({"dateTime": "2026-12-23T17:30:00", "timeZone": "Pacific Standard Time"})
        )
    );
    assert_eq!(
        b["recurrence"]["pattern"]["daysOfWeek"],
        json!(["wednesday"])
    );
    // The range's dates are the event's own, in its zone: its start date
    // is the first meeting's, as Graph requires; its end date the last
    // day the form allows.
    assert_eq!(
        b["recurrence"]["range"],
        json!({"type": "endDate", "startDate": "2026-12-23", "endDate": "2027-03-31",
            "recurrenceTimeZone": "Pacific Standard Time"})
    );
    // After the March change the meeting is still at 17:00 Pacific: 00:00
    // UTC instead of the winter's 01:00.
    assert_eq!(
        occurrence_utc(&b, "2027-03-17", "17:00:00"),
        "2027-03-18T00:00"
    );
    assert_eq!(
        occurrence_utc(&b, "2027-03-10", "17:00:00"),
        "2027-03-11T01:00"
    );
}

#[test]
fn an_early_morning_in_tokyo_keeps_its_day() {
    // 07:30 in Tokyo is 22:30 UTC the day before.
    let form = other_calendar_form(
        "2026-12-23T07:30:00+09:00",
        "2026-12-23T08:00:00+09:00",
        Some(weekly(&[3, 5], "2026-12-23T00:00:00+09:00", None)),
    );
    let b = graph_event_from_form(&form, "Asia/Tokyo").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-23T07:30:00", "timeZone": "Tokyo Standard Time"})
    );
    assert_eq!(
        b["recurrence"]["pattern"]["daysOfWeek"],
        json!(["wednesday", "friday"])
    );
    assert_eq!(
        b["recurrence"]["range"],
        json!({"type": "noEnd", "startDate": "2026-12-23", "recurrenceTimeZone": "Tokyo Standard Time"})
    );
}

#[test]
fn a_daily_repeat_keeps_its_time_of_day_across_the_march_and_november_changes() {
    let daily = |start: &str, end: &str, from: &str, until: &str| {
        other_calendar_form(
            start,
            end,
            Some(
                json!({"pattern": {"patternType": 1, "daily": {"interval": 1}},
                "range": {"startDate": from, "endDate": until}}),
            ),
        )
    };
    // Starting in winter time, ending in summer time (March 8, 2026).
    let b = graph_event_from_form(
        &daily(
            "2026-03-02T09:00:00-08:00",
            "2026-03-02T09:30:00-08:00",
            "2026-03-02T00:00:00-08:00",
            "2026-03-13T00:00:00-07:00",
        ),
        "Pacific Standard Time",
    )
    .unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-03-02T09:00:00", "timeZone": "Pacific Standard Time"})
    );
    assert_eq!(
        b["recurrence"],
        json!({"pattern": {"type": "daily", "interval": 1},
            "range": {"type": "endDate", "startDate": "2026-03-02", "endDate": "2026-03-13",
                "recurrenceTimeZone": "Pacific Standard Time"}})
    );
    assert_eq!(
        occurrence_utc(&b, "2026-03-06", "09:00:00"),
        "2026-03-06T17:00"
    );
    assert_eq!(
        occurrence_utc(&b, "2026-03-09", "09:00:00"),
        "2026-03-09T16:00"
    );
    // Starting in summer time, ending in winter time (November 1, 2026).
    let b = graph_event_from_form(
        &daily(
            "2026-10-26T09:00:00-07:00",
            "2026-10-26T09:30:00-07:00",
            "2026-10-26T00:00:00-07:00",
            "2026-11-06T00:00:00-08:00",
        ),
        "PacificSt",
    )
    .unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-10-26T09:00:00", "timeZone": "Pacific Standard Time"})
    );
    assert_eq!(b["recurrence"]["range"]["endDate"], "2026-11-06");
    assert_eq!(
        occurrence_utc(&b, "2026-10-30", "09:00:00"),
        "2026-10-30T16:00"
    );
    assert_eq!(
        occurrence_utc(&b, "2026-11-02", "09:00:00"),
        "2026-11-02T17:00"
    );
}

#[test]
fn an_all_day_event_is_midnight_to_midnight_of_its_days_in_its_zone() {
    let mut form = other_calendar_form(
        "2026-12-24T00:00:00-08:00",
        "2026-12-25T00:00:00-08:00",
        None,
    );
    form.all_day = true;
    let b = graph_event_from_form(&form, "PacificSt").unwrap();
    assert_eq!(
        (&b["start"], &b["end"], &b["isAllDay"]),
        (
            &json!({"dateTime": "2026-12-24T00:00:00", "timeZone": "Pacific Standard Time"}),
            &json!({"dateTime": "2026-12-25T00:00:00", "timeZone": "Pacific Standard Time"}),
            &json!(true)
        )
    );
    // East of UTC too: the form's own days, not the days before them.
    let mut form = other_calendar_form(
        "2026-12-24T00:00:00+09:00",
        "2026-12-25T00:00:00+09:00",
        None,
    );
    form.all_day = true;
    let b = graph_event_from_form(&form, "TokyoSt").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-24T00:00:00", "timeZone": "Tokyo Standard Time"})
    );
    // A day that isn't one is refused.
    form.start = "soon".into();
    assert!(graph_event_from_form(&form, "TokyoSt").is_err());
}

#[test]
fn a_half_hour_zone_keeps_its_half_hour_and_its_day() {
    // 04:00 in India is 22:30 UTC the day before.
    let form = other_calendar_form(
        "2026-12-23T04:00:00+05:30",
        "2026-12-23T04:45:00+05:30",
        Some(weekly(
            &[3],
            "2026-12-23T00:00:00+05:30",
            Some("2027-01-27T00:00:00+05:30"),
        )),
    );
    for zone in ["Asia/Kolkata", "IndianSt", "India Standard Time"] {
        let b = graph_event_from_form(&form, zone).unwrap();
        assert_eq!(
            (&b["start"], &b["end"]),
            (
                &json!({"dateTime": "2026-12-23T04:00:00", "timeZone": "India Standard Time"}),
                &json!({"dateTime": "2026-12-23T04:45:00", "timeZone": "India Standard Time"})
            ),
            "{zone}"
        );
        assert_eq!(
            b["recurrence"]["range"]["startDate"], "2026-12-23",
            "{zone}"
        );
        assert_eq!(b["recurrence"]["range"]["endDate"], "2027-01-27", "{zone}");
    }
}

#[test]
fn a_series_goes_in_the_zone_windows_means_by_its_id() {
    // Teams' list maps "Mountain Standard Time (Mexico)" to Chihuahua
    // (UTC-6 since 2022), Windows to Mazatlan (UTC-7): a series in
    // Chihuahua goes by an id Windows reads as UTC-6, and one named by
    // that id goes at Mazatlan's time (Codex on #882).
    let form = |offset: &str| {
        other_calendar_form(
            &format!("2026-12-23T17:00:00{offset}"),
            &format!("2026-12-23T17:30:00{offset}"),
            Some(weekly(&[3], &format!("2026-12-23T00:00:00{offset}"), None)),
        )
    };
    for zone in ["America/Chihuahua", "MountainStMexico"] {
        let b = graph_event_from_form(&form("-06:00"), zone).unwrap();
        assert_eq!(
            (&b["start"], &b["recurrence"]["range"]["recurrenceTimeZone"]),
            (
                &json!({"dateTime": "2026-12-23T17:00:00", "timeZone": "Central Standard Time (Mexico)"}),
                &json!("Central Standard Time (Mexico)")
            ),
            "{zone}"
        );
    }
    let b = graph_event_from_form(&form("-07:00"), "Mountain Standard Time (Mexico)").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-23T17:00:00", "timeZone": "Mountain Standard Time (Mexico)"})
    );
    // Kamchatka's and Mid-Atlantic's ids are no longer Windows': ones that
    // keep the same time.
    let b = graph_event_from_form(&form("+12:00"), "KamchatkaSt").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-23T17:00:00", "timeZone": "Russia Time Zone 11"})
    );
    let b = graph_event_from_form(&form("-02:00"), "MidAtlanticSt").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-23T17:00:00", "timeZone": "UTC-02"})
    );
}

#[test]
fn a_repeat_or_all_day_event_in_a_zone_outlook_cant_name_is_refused_never_sent_as_utc() {
    let weekly_form = other_calendar_form(
        "2026-12-23T17:00:00-08:00",
        "2026-12-23T17:30:00-08:00",
        Some(weekly(&[3], "2026-12-23T00:00:00-08:00", None)),
    );
    let mut all_day = other_calendar_form(
        "2026-12-24T00:00:00-08:00",
        "2026-12-25T00:00:00-08:00",
        None,
    );
    all_day.all_day = true;
    for form in [&weekly_form, &all_day] {
        for zone in ["", "Mars/Olympus", "Nowhere Standard Time"] {
            let e = graph_event_from_form(form, zone).unwrap_err();
            assert_eq!(
                e.to_string(),
                format!("Outlook has no time zone for {zone:?}")
            );
        }
    }
    // A time that isn't one is refused too.
    let form = other_calendar_form("soon", "2026-12-23T17:30:00-08:00", None);
    assert!(graph_event_from_form(&form, "PacificSt").is_err());
    let mut form = weekly_form.clone();
    form.start = "soon".into();
    assert!(graph_event_from_form(&form, "PacificSt").is_err());
}

/// What v0.6.2 sent Graph for a single timed event (its
/// graph_event_from_form, run on 02d1d0173 on a box): this build sends the
/// same bytes, whatever the zone, known or not (TASK-1004; Codex on #882
/// found a single event in the repeated hour sent as local times lost its
/// order).
#[test]
fn a_single_timed_event_goes_byte_for_byte_as_v0_6_2_sent_it() {
    for (start, end, v0_6_2) in [
        // The repeated hour of November 7, 2027 in Pacific: 01:30 PDT to
        // 01:00 PST, half an hour later.
        (
            "2027-11-07T01:30:00-07:00",
            "2027-11-07T01:00:00-08:00",
            r#"{"attendees":[],"body":{"content":"","contentType":"html"},"end":{"dateTime":"2027-11-07T09:00:00","timeZone":"UTC"},"isAllDay":false,"start":{"dateTime":"2027-11-07T08:30:00","timeZone":"UTC"},"subject":"Plan"}"#,
        ),
        // A plain day.
        (
            "2026-12-23T17:00:00-08:00",
            "2026-12-23T17:30:00-08:00",
            r#"{"attendees":[],"body":{"content":"","contentType":"html"},"end":{"dateTime":"2026-12-24T01:30:00","timeZone":"UTC"},"isAllDay":false,"start":{"dateTime":"2026-12-24T01:00:00","timeZone":"UTC"},"subject":"Plan"}"#,
        ),
    ] {
        // (A zone with a Windows id, its IANA name, one without, none.)
        for zone in ["PacificSt", "America/Los_Angeles", "Mars/Olympus", ""] {
            let b = graph_event_from_form(&other_calendar_form(start, end, None), zone).unwrap();
            assert_eq!(
                serde_json::to_string(&b).unwrap(),
                v0_6_2,
                "{start} {zone:?}"
            );
        }
    }
}

#[tokio::test]
async fn an_event_in_another_calendar_goes_in_the_forms_zone_and_an_unknown_zone_sends_nothing() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/calendars/"),
        201,
        json!({"id": "EV1", "subject": "Plan"}),
    );
    let me = Me {
        name: "Test User".into(),
        mail: "test.user@example.test".into(),
        mri: format!("8:orgid:{}", ts::ME_OID),
    };
    // (A weekly series: a single timed event goes in UTC, below.)
    let mut form = other_calendar_form(
        "2026-12-01T18:00:00-05:00",
        "2026-12-01T18:30:00-05:00",
        Some(weekly(&[2], "2026-12-01T00:00:00-05:00", None)),
    );
    form.time_zone = "EasternSt".into();
    schedule(&client, &form, &me).await.unwrap();
    let posts = |s: &MockServer| -> Vec<_> {
        s.requests_to(&format!("{GRAPH}/me/calendars/"))
            .into_iter()
            .filter(|r| r.method == "POST")
            .collect()
    };
    let sent = posts(&server);
    assert_eq!(
        sent[0].json()["start"],
        json!({"dateTime": "2026-12-01T18:00:00", "timeZone": "Eastern Standard Time"})
    );
    // A zone Outlook can't name: an error, and nothing made.
    form.time_zone = "Mars/Olympus".into();
    let e = schedule(&client, &form, &me).await.unwrap_err();
    assert!(e.to_string().contains("Outlook has no time zone"), "{e}");
    assert_eq!(posts(&server).len(), 1);
    // A single timed event there goes in UTC, as it always has, and
    // without asking the mailbox for its zone.
    form.recurrence = None;
    form.time_zone.clear();
    schedule(&client, &form, &me).await.unwrap();
    let sent = posts(&server);
    assert_eq!(
        (sent.len(), &sent[1].json()["start"]),
        (
            2,
            &json!({"dateTime": "2026-12-01T23:00:00", "timeZone": "UTC"})
        )
    );
    assert!(
        server
            .requests_to(&format!("{GRAPH}/me/mailboxSettings"))
            .is_empty()
    );
}
