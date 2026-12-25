// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A repeat's own start date and a form without a zone (Codex on #882):
//! on another calendar, the first meeting on the Custom repeat's Start and
//! the weekdays the form picked where its times are; on your own calendar
//! (the middle tier), the form as 0.6.2 sent it.

use super::*;
use crate::test_support::{self as ts, MockServer, Reply};
use jiff::tz::TimeZone;
use serde_json::json;

const GRAPH: &str = "https://graph.microsoft.com/v1.0";

fn pacific() -> TimeZone {
    TimeZone::get("America/Los_Angeles").unwrap()
}

/// The form for a new event on another calendar (MeetingForm.qml through
/// CalendarView.qml: local times with their offset, the repeat's range as
/// local midnights), in `zone` (the availability read's name, or none).
fn form(start: &str, end: &str, recurrence: serde_json::Value, zone: &str) -> MeetingForm {
    MeetingForm {
        calendar_id: "AAMk-cal_2".into(),
        subject: "Plan".into(),
        start: start.into(),
        end: end.into(),
        recurrence: Some(recurrence),
        time_zone: zone.into(),
        ..Default::default()
    }
}

fn range(from: &str, until: Option<&str>) -> serde_json::Value {
    let mut r = json!({"startDate": from});
    if let Some(u) = until {
        r["endDate"] = json!(u);
    }
    r
}

fn daily(interval: u64, from: &str, until: Option<&str>) -> serde_json::Value {
    json!({"pattern": {"patternType": 1, "daily": {"interval": interval}}, "range": range(from, until)})
}

fn weekly(interval: u64, days: &[u64], from: &str, until: Option<&str>) -> serde_json::Value {
    json!({"pattern": {"patternType": 2, "weekly": {"interval": interval, "daysOfTheWeek": days}},
        "range": range(from, until)})
}

fn me() -> Me {
    Me {
        name: "Test User".into(),
        mail: "test.user@example.test".into(),
        mri: "8:orgid:1".into(),
    }
}

/// The form as it goes to another calendar: moved to its repeat's start
/// (in Pacific, the system's zone here), then Graph's body.
fn sent(f: &MeetingForm) -> (MeetingForm, serde_json::Value) {
    let moved = on_range_start(f, &pacific()).unwrap().into_owned();
    let graph = graph_event_from_form(&moved, "PacificSt").unwrap();
    (moved, graph)
}

#[test]
fn a_daily_repeat_from_a_later_day_has_its_first_meeting_there() {
    // An event on Wednesday December 23, repeating daily from December 30.
    let f = form(
        "2026-12-23T10:00:00-08:00",
        "2026-12-23T10:30:00-08:00",
        daily(1, "2026-12-30T00:00:00-08:00", None),
        "PacificSt",
    );
    let (moved, graph) = sent(&f);
    assert_eq!(
        (moved.start.as_str(), moved.end.as_str()),
        ("2026-12-30T10:00:00-08:00", "2026-12-30T10:30:00-08:00")
    );
    assert_eq!(
        (&graph["start"], &graph["end"]),
        (
            &json!({"dateTime": "2026-12-30T10:00:00", "timeZone": "Pacific Standard Time"}),
            &json!({"dateTime": "2026-12-30T10:30:00", "timeZone": "Pacific Standard Time"})
        )
    );
    assert_eq!(
        graph["recurrence"],
        json!({"pattern": {"type": "daily", "interval": 1},
            "range": {"type": "noEnd", "startDate": "2026-12-30",
                "recurrenceTimeZone": "Pacific Standard Time"}})
    );
    // Every other day, until January 9: interval and last day as picked.
    let f = form(
        "2026-12-23T10:00:00-08:00",
        "2026-12-23T10:30:00-08:00",
        daily(
            2,
            "2026-12-30T00:00:00-08:00",
            Some("2027-01-09T00:00:00-08:00"),
        ),
        "PacificSt",
    );
    let (_, graph) = sent(&f);
    assert_eq!(
        graph["recurrence"],
        json!({"pattern": {"type": "daily", "interval": 2},
            "range": {"type": "endDate", "startDate": "2026-12-30", "endDate": "2027-01-09",
                "recurrenceTimeZone": "Pacific Standard Time"}})
    );
}

#[test]
fn a_weekly_repeat_starting_on_a_friday_starts_that_friday_on_its_own_weekdays() {
    // Wednesdays at 17:00, the repeat's Start set to Friday December 25:
    // Graph's first meeting is the Wednesday after (startDate is where the
    // pattern starts; the event's day must be it).
    let f = form(
        "2026-12-23T17:00:00-08:00",
        "2026-12-23T17:30:00-08:00",
        weekly(
            1,
            &[3],
            "2026-12-25T00:00:00-08:00",
            Some("2027-01-27T00:00:00-08:00"),
        ),
        "PacificSt",
    );
    let (moved, graph) = sent(&f);
    assert_eq!(moved.start, "2026-12-25T17:00:00-08:00");
    assert_eq!(
        graph["start"],
        json!({"dateTime": "2026-12-25T17:00:00", "timeZone": "Pacific Standard Time"})
    );
    assert_eq!(
        graph["recurrence"],
        json!({"pattern": {"type": "weekly", "interval": 1, "daysOfWeek": ["wednesday"]},
            "range": {"type": "endDate", "startDate": "2026-12-25", "endDate": "2027-01-27",
                "recurrenceTimeZone": "Pacific Standard Time"}})
    );
    // Every other week on Mondays and Wednesdays, no end.
    let f = form(
        "2026-12-23T17:00:00-08:00",
        "2026-12-23T17:30:00-08:00",
        weekly(2, &[1, 3], "2026-12-25T00:00:00-08:00", None),
        "PacificSt",
    );
    let (_, graph) = sent(&f);
    assert_eq!(
        graph["recurrence"],
        json!({"pattern": {"type": "weekly", "interval": 2, "daysOfWeek": ["monday", "wednesday"]},
            "range": {"type": "noEnd", "startDate": "2026-12-25",
                "recurrenceTimeZone": "Pacific Standard Time"}})
    );
}

#[test]
fn an_all_day_repeat_from_a_later_day_is_midnight_to_midnight_of_that_day() {
    let mut f = form(
        "2026-12-23T00:00:00-08:00",
        "2026-12-24T00:00:00-08:00",
        daily(
            1,
            "2026-12-28T00:00:00-08:00",
            Some("2027-01-08T00:00:00-08:00"),
        ),
        "PacificSt",
    );
    f.all_day = true;
    let (moved, graph) = sent(&f);
    assert_eq!(
        (moved.start.as_str(), moved.end.as_str()),
        ("2026-12-28T00:00:00-08:00", "2026-12-29T00:00:00-08:00")
    );
    assert_eq!(
        (&graph["start"]["dateTime"], &graph["end"]["dateTime"]),
        (&json!("2026-12-28T00:00:00"), &json!("2026-12-29T00:00:00"))
    );
    assert_eq!(
        graph["recurrence"]["range"],
        json!({"type": "endDate", "startDate": "2026-12-28", "endDate": "2027-01-08",
            "recurrenceTimeZone": "Pacific Standard Time"})
    );
    // Moved onto the March change (March 14, 2027, a 23-hour day): still
    // that day's midnight to the next.
    let mut f = form(
        "2027-03-02T00:00:00-08:00",
        "2027-03-03T00:00:00-08:00",
        daily(1, "2027-03-14T00:00:00-08:00", None),
        "PacificSt",
    );
    f.all_day = true;
    let (moved, graph) = sent(&f);
    assert_eq!(
        (moved.start.as_str(), moved.end.as_str()),
        ("2027-03-14T00:00:00-08:00", "2027-03-15T00:00:00-07:00")
    );
    assert_eq!(
        (&graph["start"]["dateTime"], &graph["end"]["dateTime"]),
        (&json!("2027-03-14T00:00:00"), &json!("2027-03-15T00:00:00"))
    );
}

#[test]
fn a_first_meeting_moved_across_the_march_change_keeps_its_time_of_day() {
    // 09:00 Pacific in winter time, the repeat starting after March 14.
    let f = form(
        "2027-03-02T09:00:00-08:00",
        "2027-03-02T09:30:00-08:00",
        daily(1, "2027-03-16T00:00:00-07:00", None),
        "PacificSt",
    );
    let (moved, graph) = sent(&f);
    assert_eq!(
        (moved.start.as_str(), moved.end.as_str()),
        ("2027-03-16T09:00:00-07:00", "2027-03-16T09:30:00-07:00")
    );
    assert_eq!(
        graph["start"],
        json!({"dateTime": "2027-03-16T09:00:00", "timeZone": "Pacific Standard Time"})
    );
    assert_eq!(graph["recurrence"]["range"]["startDate"], "2027-03-16");
    // 02:30 doesn't happen on March 14: the time after the skipped hour,
    // and the meeting keeps its half hour.
    let f = form(
        "2027-03-07T02:30:00-08:00",
        "2027-03-07T03:00:00-08:00",
        daily(1, "2027-03-14T00:00:00-08:00", None),
        "PacificSt",
    );
    let (moved, _) = sent(&f);
    assert_eq!(
        (moved.start.as_str(), moved.end.as_str()),
        ("2027-03-14T03:30:00-07:00", "2027-03-14T04:00:00-07:00")
    );
}

#[test]
fn a_start_date_before_the_event_keeps_its_day_and_an_end_before_it_is_refused() {
    // The repeat's Start before the event's day: the event's day, as the
    // form shows it, and Graph's startDate is that day.
    let f = form(
        "2026-12-23T10:00:00-08:00",
        "2026-12-23T10:30:00-08:00",
        daily(1, "2026-12-20T00:00:00-08:00", None),
        "PacificSt",
    );
    assert!(matches!(
        on_range_start(&f, &pacific()).unwrap(),
        std::borrow::Cow::Borrowed(_)
    ));
    let (_, graph) = sent(&f);
    assert_eq!(
        (
            &graph["start"]["dateTime"],
            &graph["recurrence"]["range"]["startDate"]
        ),
        (&json!("2026-12-23T10:00:00"), &json!("2026-12-23"))
    );
    // Its last day on the event's day: one meeting, sent.
    let f = form(
        "2026-12-23T10:00:00-08:00",
        "2026-12-23T10:30:00-08:00",
        daily(
            1,
            "2026-12-20T00:00:00-08:00",
            Some("2026-12-23T00:00:00-08:00"),
        ),
        "PacificSt",
    );
    assert!(on_range_start(&f, &pacific()).is_ok());
    // Ending before the first meeting: refused (another calendar's path).
    let f = form(
        "2026-12-23T10:00:00-08:00",
        "2026-12-23T10:30:00-08:00",
        daily(
            1,
            "2026-12-01T00:00:00-08:00",
            Some("2026-12-10T00:00:00-08:00"),
        ),
        "PacificSt",
    );
    let e = on_range_start(&f, &pacific()).unwrap_err();
    assert_eq!(e.to_string(), "The repeat ends before its first meeting");
}

#[test]
fn a_form_without_a_zone_goes_in_the_systems_where_its_weekdays_are() {
    let utc = TimeZone::UTC;
    // Codex's case: Wednesdays at 07:00 on a UTC system (a Pacific mailbox
    // made it Tuesday 23:00 Pacific on Wednesdays, so Thursdays).
    let f = form(
        "2026-12-23T07:00:00+00:00",
        "2026-12-23T07:30:00+00:00",
        weekly(1, &[3], "2026-12-23T00:00:00+00:00", None),
        "",
    );
    assert_eq!(other_calendar_zone(&f, &utc), "UTC");
    let b = graph_event_from_form(&f, &other_calendar_zone(&f, &utc)).unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-23T07:00:00", "timeZone": "UTC"})
    );
    assert_eq!(
        b["recurrence"]["pattern"]["daysOfWeek"],
        json!(["wednesday"])
    );
    // A Pacific system: its zone. The form's own zone, when it has one.
    assert_eq!(other_calendar_zone(&f, &pacific()), "America/Los_Angeles");
    let mut named = f.clone();
    named.time_zone = "EasternSt".into();
    assert_eq!(other_calendar_zone(&named, &utc), "EasternSt");
    // An all-day event without a zone: the system's too; a single timed
    // event none (it goes in UTC).
    let mut all_day = f.clone();
    all_day.recurrence = None;
    all_day.all_day = true;
    assert_eq!(
        other_calendar_zone(&all_day, &pacific()),
        "America/Los_Angeles"
    );
    let mut single = f.clone();
    single.recurrence = None;
    assert_eq!(other_calendar_zone(&single, &pacific()), "");
}

#[test]
fn a_zone_where_the_first_meeting_is_another_day_moves_the_weekdays_and_last_day_too() {
    // The form's times on a UTC system, the event in the mailbox's Pacific
    // zone: Wednesday 07:00 UTC is Tuesday 23:00 there, so Sundays and
    // Wednesdays are Saturdays and Tuesdays, and the last day the 26th.
    let f = form(
        "2026-12-23T07:00:00+00:00",
        "2026-12-23T07:30:00+00:00",
        weekly(
            1,
            &[0, 3],
            "2026-12-23T00:00:00+00:00",
            Some("2027-01-27T00:00:00+00:00"),
        ),
        "PacificSt",
    );
    let b = graph_event_from_form(&f, "PacificSt").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-22T23:00:00", "timeZone": "Pacific Standard Time"})
    );
    assert_eq!(
        b["recurrence"],
        json!({"pattern": {"type": "weekly", "interval": 1, "daysOfWeek": ["saturday", "tuesday"]},
            "range": {"type": "endDate", "startDate": "2026-12-22", "endDate": "2027-01-26",
                "recurrenceTimeZone": "Pacific Standard Time"}})
    );
    // And the day after: Wednesday 20:00 UTC is Thursday 05:00 in Tokyo.
    let f = form(
        "2026-12-23T20:00:00+00:00",
        "2026-12-23T20:30:00+00:00",
        weekly(1, &[3, 6], "2026-12-23T00:00:00+00:00", None),
        "Asia/Tokyo",
    );
    let b = graph_event_from_form(&f, "Asia/Tokyo").unwrap();
    assert_eq!(
        b["start"],
        json!({"dateTime": "2026-12-24T05:00:00", "timeZone": "Tokyo Standard Time"})
    );
    assert_eq!(
        b["recurrence"]["pattern"]["daysOfWeek"],
        json!(["thursday", "sunday"])
    );
    assert_eq!(b["recurrence"]["range"]["startDate"], "2026-12-24");
}

#[tokio::test]
async fn schedule_moves_the_first_meeting_and_takes_the_systems_zone_without_the_mailbox() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/me/calendars/"),
        201,
        json!({"id": "EV1", "subject": "Plan"}),
    );
    // The form as the system's zone writes it: 10:00 on December 23, daily
    // from December 30, no zone from the availability read.
    let local = crate::clock::local_zone();
    let at = |d: jiff::civil::Date, h: i8, m: i8| {
        let ts = local
            .to_ambiguous_timestamp(d.at(h, m, 0, 0))
            .compatible()
            .unwrap();
        crate::clock::rfc3339_in(&ts.to_zoned_datetime(local.clone()))
    };
    let (d23, d30) = (
        jiff::civil::date(2026, 12, 23),
        jiff::civil::date(2026, 12, 30),
    );
    let f = form(
        &at(d23, 10, 0),
        &at(d23, 10, 30),
        daily(1, &at(d30, 0, 0), None),
        "",
    );
    let made = schedule(&client, &f, &me()).await;
    let posts: Vec<_> = server
        .requests_to(&format!("{GRAPH}/me/calendars/"))
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    let named = local
        .iana_name()
        .and_then(super::super::events_tz::windows_id);
    match named {
        Some(windows) => {
            made.unwrap();
            let b = posts[0].json();
            assert_eq!(
                b["start"],
                json!({"dateTime": "2026-12-30T10:00:00", "timeZone": windows})
            );
            assert_eq!(b["recurrence"]["range"]["startDate"], "2026-12-30");
        }
        // (A system zone Outlook can't name: refused, nothing made.)
        None => {
            let e = made.unwrap_err();
            assert!(e.to_string().contains("Outlook has no time zone"), "{e}");
            assert!(posts.is_empty());
        }
    }
    assert!(
        server
            .requests_to(&format!("{GRAPH}/me/mailboxSettings"))
            .is_empty()
    );
}

/// v0.6.2's middle-tier event for your own calendar, without its two
/// random ids (TransactionId, clientOptimisticEventId): the same body
/// asserted on v0.6.2 (02d1d0173) by this test's copy there.
fn v062_own_calendar_event(start: &str, end: &str, range: serde_json::Value) -> serde_json::Value {
    let mri = format!("8:orgid:{}", ts::ME_OID);
    json!({"calendarEvent": {
        "attendees": [{"address": "test.user@example.test", "mri": mri, "name": "Test User",
            "role": "Admin", "type": "Organizer"}],
        "bodyContent": "", "doNotForward": false, "emptyBodyPlaceholder": "Scheduled a meeting",
        "endTime": end,
        "eventRecurrencePattern": {"patternType": 1, "daily": {"interval": 1}},
        "eventRecurrenceRange": range,
        "eventTimeZone": "PacificSt", "eventType": "RecurringMaster",
        "isAllDayEvent": false, "isAppointment": true, "isOrganizer": true, "isPrivate": false,
        "isReminderSet": true, "isResponseRequested": true,
        "joinMeetingLabel": "Join Microsoft Teams Online Meeting", "location": "",
        "meetingTemplateId": "default", "organizerAddress": "test.user@example.test",
        "organizerName": "Test User", "primarySpokenLanguage": "en-us",
        "reminderMinutesBeforeStart": 15, "sensitivityLabelId": "", "showAs": "Busy",
        "skypeTeamsData": json!({"uid": mri, "type": 0, "private": true}).to_string(),
        "startTime": start, "subject": "Plan", "utcOffset": -480,
    }})
}

#[tokio::test]
async fn your_own_calendar_with_a_later_start_goes_as_v0_6_2_sent_it() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    const MT: &str = "https://teams.microsoft.com/api/mt/amer";
    server.on("POST", &format!("{MT}/v2.0/"), |r| {
        Reply::json(200, json!({"value": {"objectId": "OBJ", "echo": r.json()}}))
    });
    let me = Me {
        name: "Test User".into(),
        mail: "test.user@example.test".into(),
        mri: format!("8:orgid:{}", ts::ME_OID),
    };
    let own = |range: serde_json::Value| MeetingForm {
        subject: "Plan".into(),
        start: "2026-12-23T10:00:00-08:00".into(),
        end: "2026-12-23T10:30:00-08:00".into(),
        time_zone: "PacificSt".into(),
        recurrence: Some(
            json!({"pattern": {"patternType": 1, "daily": {"interval": 1}}, "range": range}),
        ),
        ..Default::default()
    };
    let sent = |server: &MockServer| -> Vec<serde_json::Value> {
        server
            .requests_to(&format!("{MT}/v2.0/me/calendars/default/events"))
            .into_iter()
            .map(|r| {
                let mut b = r.json();
                let ev = b["calendarEvent"].as_object_mut().unwrap();
                for random in ["TransactionId", "clientOptimisticEventId"] {
                    ev.remove(random).unwrap_or_else(|| panic!("{random}"));
                }
                b
            })
            .collect()
    };
    // Daily from December 30 for an event on December 23: the event's own
    // day, the form's range.
    let later = json!({"startDate": "2026-12-30T00:00:00-08:00"});
    schedule(&client, &own(later.clone()), &me).await.unwrap();
    assert_eq!(
        sent(&server),
        vec![v062_own_calendar_event(
            "2026-12-23T10:00:00-08:00",
            "2026-12-23T10:30:00-08:00",
            later
        )]
    );
    // A range ending before the event's day: sent, not refused.
    let ended =
        json!({"startDate": "2026-12-01T00:00:00-08:00", "endDate": "2026-12-10T00:00:00-08:00"});
    schedule(&client, &own(ended.clone()), &me).await.unwrap();
    assert_eq!(
        sent(&server)[1],
        v062_own_calendar_event(
            "2026-12-23T10:00:00-08:00",
            "2026-12-23T10:30:00-08:00",
            ended
        )
    );
}
