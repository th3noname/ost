// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A new event through Teams' middle tier (your default calendar, a
//! channel's) without the form's zone: it goes in the system's zone, by
//! its Teams key, and a repeating or all-day one is refused when that
//! zone has no name, never sent in UTC (TASK-1004).

use super::*;
use serde_json::json;

fn me() -> Me {
    Me {
        name: "OST Test 1".into(),
        mail: "t1@example.test".into(),
        mri: "8:orgid:1".into(),
    }
}

fn zone(name: &str) -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get(name).unwrap()
}

/// The form without its zone (the availability read that names it
/// failed), as CalendarView.qml sends it: the system's local times.
fn form(start: &str, end: &str, recurrence: Option<serde_json::Value>) -> MeetingForm {
    MeetingForm {
        subject: "Plan".into(),
        start: start.into(),
        end: end.into(),
        recurrence,
        ..Default::default()
    }
}

fn weekly(days: &[u64], start_date: &str) -> serde_json::Value {
    json!({"pattern": {"patternType": 2, "weekly": {"interval": 1, "daysOfTheWeek": days}},
        "range": {"startDate": start_date}})
}

#[test]
fn a_wednesday_evening_weekly_without_the_forms_zone_goes_in_the_systems() {
    let f = form(
        "2026-12-23T17:00:00-08:00",
        "2026-12-23T17:30:00-08:00",
        Some(weekly(&[3], "2026-12-23T00:00:00-08:00")),
    );
    let e = mt_event_in(&f, &me(), None, &zone("America/Los_Angeles")).unwrap();
    assert_eq!(e["eventTimeZone"], "PacificSt");
    assert_eq!(
        (&e["startTime"], &e["endTime"], &e["utcOffset"]),
        (
            &json!("2026-12-23T17:00:00-08:00"),
            &json!("2026-12-23T17:30:00-08:00"),
            &json!(-480)
        )
    );
    assert_eq!(e["eventType"], "RecurringMaster");
    assert_eq!(
        e["eventRecurrencePattern"]["weekly"]["daysOfTheWeek"],
        json!([3])
    );
}

#[test]
fn an_early_morning_in_tokyo_and_a_form_at_another_offset_go_as_tokyos_wall_clock() {
    let tokyo = zone("Asia/Tokyo");
    let f = form(
        "2026-12-23T07:30:00+09:00",
        "2026-12-23T08:00:00+09:00",
        Some(weekly(&[3], "2026-12-23T00:00:00+09:00")),
    );
    let e = mt_event_in(&f, &me(), None, &tokyo).unwrap();
    assert_eq!(e["eventTimeZone"], "TokyoSt");
    assert_eq!(e["startTime"], "2026-12-23T07:30:00+09:00");
    assert_eq!(e["utcOffset"], 540);
    // The same moment written at another offset: Tokyo's wall clock.
    let f = form(
        "2026-12-22T22:30:00Z",
        "2026-12-22T23:00:00Z",
        Some(weekly(&[3], "2026-12-23T00:00:00+09:00")),
    );
    let e = mt_event_in(&f, &me(), None, &tokyo).unwrap();
    assert_eq!(e["startTime"], "2026-12-23T07:30:00+09:00");
    // A single timed event goes in UTC, as v0.6.2 sent it (Codex on #882:
    // in the repeated hour of a clock change, wall times lose its order).
    let f = form("2026-12-22T22:30:00Z", "2026-12-22T23:00:00Z", None);
    let e = mt_event_in(&f, &me(), None, &tokyo).unwrap();
    assert_eq!(
        (
            &e["eventTimeZone"],
            &e["startTime"],
            &e["endTime"],
            &e["utcOffset"]
        ),
        (
            &json!("UTC"),
            &json!("2026-12-22T22:30:00+00:00"),
            &json!("2026-12-22T23:00:00+00:00"),
            &json!(0)
        )
    );
}

#[test]
fn a_daily_repeat_goes_in_a_zone_that_keeps_its_time_across_the_march_and_november_changes() {
    let pacific = zone("America/Los_Angeles");
    let daily = |start: &str, end: &str| {
        form(
            start,
            end,
            Some(
                json!({"pattern": {"patternType": 1, "daily": {"interval": 1}},
                "range": {"startDate": start, "endDate": end}}),
            ),
        )
    };
    for (start, end, offset) in [
        (
            "2026-03-02T09:00:00-08:00",
            "2026-03-13T00:00:00-07:00",
            -480,
        ),
        (
            "2026-10-26T09:00:00-07:00",
            "2026-11-06T00:00:00-08:00",
            -420,
        ),
    ] {
        let e = mt_event_in(&daily(start, end), &me(), None, &pacific).unwrap();
        assert_eq!(e["eventTimeZone"], "PacificSt", "{start}");
        assert_eq!(e["startTime"], start);
        assert_eq!(e["utcOffset"], offset, "{start}");
    }
    // The zone named keeps 09:00 on both sides of each change.
    let named = super::super::events_tz::zone_for_key("PacificSt").unwrap();
    let at = |d: &str| {
        crate::clock::single(
            &named,
            crate::clock::parse_naive(&format!("{d}T09:00:00"), "%Y-%m-%dT%H:%M:%S").unwrap(),
        )
        .unwrap()
        .offset()
        .seconds()
            / 3600
    };
    assert_eq!(
        (
            at("2026-03-06"),
            at("2026-03-09"),
            at("2026-10-30"),
            at("2026-11-02")
        ),
        (-8, -7, -7, -8)
    );
}

#[test]
fn an_all_day_event_in_a_half_hour_zone_keeps_its_day() {
    let mut f = form(
        "2026-12-24T00:00:00+05:30",
        "2026-12-25T00:00:00+05:30",
        None,
    );
    f.all_day = true;
    let e = mt_event_in(&f, &me(), None, &zone("Asia/Kolkata")).unwrap();
    assert_eq!(e["eventTimeZone"], "IndianSt");
    assert_eq!(e["isAllDayEvent"], true);
    assert_eq!(
        (&e["startTime"], &e["endTime"], &e["utcOffset"]),
        (
            &json!("2026-12-24T00:00:00+05:30"),
            &json!("2026-12-25T00:00:00+05:30"),
            &json!(330)
        )
    );
}

#[test]
fn a_repeat_or_all_day_event_with_no_nameable_zone_is_refused_a_single_one_goes_in_utc() {
    // UTC in winter, UTC+2 in summer: no zone of Teams' list keeps it.
    let troll = zone("Antarctica/Troll");
    let f = form(
        "2026-12-23T17:00:00Z",
        "2026-12-23T17:30:00Z",
        Some(weekly(&[3], "2026-12-23T00:00:00Z")),
    );
    let e = mt_event_in(&f, &me(), None, &troll).unwrap_err();
    assert_eq!(
        e.to_string(),
        "Outlook has no time zone for \"Antarctica/Troll\""
    );
    let mut all_day = form("2026-12-24T00:00:00Z", "2026-12-25T00:00:00Z", None);
    all_day.all_day = true;
    assert!(mt_event_in(&all_day, &me(), None, &troll).is_err());
    // A single timed event is the same moment either way: UTC instants.
    let single = form(
        "2026-12-23T19:00:00+02:00",
        "2026-12-23T19:30:00+02:00",
        None,
    );
    let e = mt_event_in(&single, &me(), None, &troll).unwrap();
    assert_eq!(
        (&e["eventTimeZone"], &e["startTime"], &e["utcOffset"]),
        (
            &json!("UTC"),
            &json!("2026-12-23T17:00:00+00:00"),
            &json!(0)
        )
    );
    // A system on UTC: UTC, a repeat too.
    let e = mt_event_in(&f, &me(), None, &jiff::tz::TimeZone::UTC).unwrap();
    assert_eq!(
        (&e["eventTimeZone"], &e["startTime"]),
        (&json!("UTC"), &json!("2026-12-23T17:00:00+00:00"))
    );
}

#[test]
fn the_forms_own_zone_comes_before_the_systems() {
    let mut f = form(
        "2026-12-23T17:00:00-05:00",
        "2026-12-23T17:30:00-05:00",
        Some(weekly(&[3], "2026-12-23T00:00:00-05:00")),
    );
    f.time_zone = "EasternSt".into();
    let e = mt_event_in(&f, &me(), None, &zone("Asia/Tokyo")).unwrap();
    assert_eq!(
        (&e["eventTimeZone"], &e["startTime"], &e["utcOffset"]),
        (
            &json!("EasternSt"),
            &json!("2026-12-23T17:00:00-05:00"),
            &json!(-300)
        )
    );
}

/// British Columbia from November 2026 (tzdata 2026d, the zone built so the
/// test doesn't depend on the box's): a weekly meeting without the form's
/// zone goes in a zone that keeps UTC-7 all year, not refused and never
/// Pacific Time, which moves it an hour in March (TASK-1011). Red drill:
/// before, its key was PacificSt, which doesn't keep its time, so it was
/// refused.
#[test]
fn a_weekly_in_british_columbia_goes_in_a_zone_that_keeps_its_time() {
    let van = super::super::events_tz::bc_ab_zone("America/Vancouver", false);
    let f = form(
        "2027-01-13T17:00:00-07:00",
        "2027-01-13T17:30:00-07:00",
        Some(weekly(&[3], "2027-01-13T00:00:00-07:00")),
    );
    let e = mt_event_in(&f, &me(), None, &van).unwrap();
    let key = e["eventTimeZone"].as_str().unwrap();
    assert_ne!(key, "PacificSt");
    let tz = super::super::events_tz::zone_for_key(key).unwrap();
    for s in [1_800_014_400, 1_815_652_800] {
        assert_eq!(
            tz.to_offset(jiff::Timestamp::from_second(s).unwrap())
                .seconds(),
            -7 * 3600,
            "{key}"
        );
    }
    assert_eq!(e["utcOffset"], -420);
    assert_eq!(e["startTime"], "2027-01-13T17:00:00-07:00");
}
