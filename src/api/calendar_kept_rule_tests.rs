// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A series read from elsewhere whose count (Repeat every) or Until is
//! changed in OST's Set recurrence dialog or the time panel (TASK-1065): its own rule stays (relative
//! monthly and yearly with their index, the first day of the week), only the
//! interval or the range changes; a numbered range stays numbered until
//! Until is set or removed. A new unit or weekday is a new rule, the
//! form's. On your calendar (Outlook's UpdateCalendarEvent), a team's and a
//! personal account's (the middle tier).

use super::*;
use serde_json::json;

/// "The first Monday of every month, 12 times" as Graph reads it, from
/// Monday January 4, 2027.
fn first_monday_12_times() -> serde_json::Value {
    json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday"], "index": "first",
                    "firstDayOfWeek": "sunday", "month": 0, "dayOfMonth": 0},
        "range": {"type": "numbered", "startDate": "2027-01-04", "endDate": "0001-01-01",
                  "numberOfOccurrences": 12, "recurrenceTimeZone": "Pacific Standard Time"}
    })
}

/// Graph's series master with this repeat; the first event Monday January
/// 4, 2027, 10:00 Pacific.
fn master(recurrence: serde_json::Value) -> serde_json::Value {
    json!({
        "subject": "Plan", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
        "start": {"dateTime": "2027-01-04T18:00:00.0000000", "timeZone": "UTC"},
        "end": {"dateTime": "2027-01-04T18:30:00.0000000", "timeZone": "UTC"},
        "location": {"displayName": ""},
        "attendees": [],
        "recurrence": recurrence
    })
}

/// The repeat as MeetingForm.qml leaves it (the form reads the first
/// Monday as "every month on day 4"): every `interval` months, until `end`.
fn form_repeat(interval: u64, end: Option<&str>) -> serde_json::Value {
    json!({"pattern": {"patternType": 3, "monthly": {"interval": interval, "dayOfMonth": 4}},
           "range": {"startDate": "2027-01-04T00:00:00-08:00", "endDate": end}})
}

/// What MeetingForm marked (MeetingForm's `read`, `rangeSet`,
/// `intervalSet`): the rule as read, Until set or removed, the count changed.
#[derive(Clone, Copy)]
struct Marks {
    kept: bool,
    range_set: bool,
    interval_set: bool,
}
/// A new unit or weekday: the rule is the form's.
const NEW_RULE: Marks = Marks {
    kept: false,
    range_set: false,
    interval_set: false,
};
/// Only the count changed.
const COUNT: Marks = Marks {
    kept: true,
    range_set: false,
    interval_set: true,
};
/// Only Until set or removed.
const UNTIL: Marks = Marks {
    kept: true,
    range_set: true,
    interval_set: false,
};
/// The rule as read, neither changed (only its dates moved).
const AS_READ: Marks = Marks {
    kept: true,
    range_set: false,
    interval_set: false,
};

/// The form for the whole series, its times as they were, its repeat
/// changed as `m` marks it.
fn edited(recurrence: serde_json::Value, m: Marks) -> MeetingForm {
    MeetingForm {
        subject: "Plan".into(),
        start: "2027-01-04T10:00:00-08:00".into(),
        end: "2027-01-04T10:30:00-08:00".into(),
        show_as: "Busy".into(),
        recurrence: Some(recurrence),
        recurrence_changed: true,
        recurrence_kept: m.kept,
        recurrence_range_set: m.range_set,
        recurrence_interval_set: m.interval_set,
        scope: "series".into(),
        ..Default::default()
    }
}

/// The Recurrence update Outlook's UpdateCalendarEvent carries.
fn sent_recurrence(r: &serde_json::Value) -> serde_json::Value {
    r["Body"]["ItemChange"]["Updates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["Path"]["FieldURI"] == "Recurrence")
        .map(|u| u["Item"]["Recurrence"].clone())
        .unwrap_or_default()
}

fn ews(form: &MeetingForm) -> serde_json::Value {
    let m = master(first_monday_12_times());
    sent_recurrence(&update_event_request("M/1=", &m, form, "Pacific Standard Time").unwrap())
}

#[test]
fn a_changed_count_keeps_the_first_monday_12_times_on_your_calendar() {
    // 1 to 2: the first Monday of every second month, still 12 times.
    let r = ews(&edited(form_repeat(2, None), COUNT));
    assert_eq!(
        r,
        json!({
            "__type": "RecurrenceType:#Exchange",
            "RecurrencePattern": {"__type": "RelativeMonthlyRecurrence:#Exchange", "__typename": "RelativeMonthlyRecurrence",
                                  "DaysOfWeek": "Monday", "DayOfWeekIndex": "First", "Interval": 2},
            "RecurrenceRange": {"__type": "NumberedRecurrence:#Exchange", "__typename": "NumberedRecurrence",
                                "NumberOfOccurrences": 12, "StartDate": "2027-01-04"}
        })
    );
    // Until set: the first Monday still, now until June 30 (no count).
    let r = ews(&edited(
        form_repeat(1, Some("2027-06-30T00:00:00-07:00")),
        UNTIL,
    ));
    assert_eq!(
        r["RecurrencePattern"],
        json!({"__type": "RelativeMonthlyRecurrence:#Exchange", "__typename": "RelativeMonthlyRecurrence",
               "DaysOfWeek": "Monday", "DayOfWeekIndex": "First", "Interval": 1})
    );
    assert_eq!(
        r["RecurrenceRange"],
        json!({"__type": "EndDateRecurrence:#Exchange", "__typename": "EndDateRecurrence",
               "EndDate": "2027-06-30", "StartDate": "2027-01-04"})
    );
    // The form's count unchanged (its reading of the rule may differ): the
    // rule's own count stays.
    let r = ews(&edited(form_repeat(3, None), AS_READ));
    assert_eq!(r["RecurrencePattern"]["Interval"], 1);
    assert_eq!(r["RecurrenceRange"]["NumberOfOccurrences"], 12);
    // A new unit (MeetingForm drops `read`): the form's rule, as asked.
    let r = ews(&edited(form_repeat(2, None), NEW_RULE));
    assert_eq!(
        r["RecurrencePattern"]["__typename"],
        "AbsoluteMonthlyRecurrence"
    );
    assert_eq!(r["RecurrenceRange"]["__typename"], "NoEndRecurrence");
}

#[test]
fn until_removed_from_an_end_dated_rule_ends_never_on_your_calendar() {
    let mut rec = first_monday_12_times();
    rec["range"] = json!({"type": "endDate", "startDate": "2027-01-04", "endDate": "2027-12-31",
                          "recurrenceTimeZone": "Pacific Standard Time"});
    let m = master(rec);
    let form = edited(form_repeat(1, None), UNTIL);
    let r =
        sent_recurrence(&update_event_request("M/1=", &m, &form, "Pacific Standard Time").unwrap());
    assert_eq!(
        r["RecurrencePattern"]["__typename"],
        "RelativeMonthlyRecurrence"
    );
    assert_eq!(
        r["RecurrenceRange"],
        json!({"__type": "NoEndRecurrence:#Exchange", "__typename": "NoEndRecurrence", "StartDate": "2027-01-04"})
    );
    // Not set or removed (only the count): its end date stays.
    let form = edited(form_repeat(3, Some("2027-12-31T00:00:00-08:00")), COUNT);
    let r =
        sent_recurrence(&update_event_request("M/1=", &m, &form, "Pacific Standard Time").unwrap());
    assert_eq!(r["RecurrencePattern"]["Interval"], 3);
    assert_eq!(r["RecurrenceRange"]["EndDate"], "2027-12-31");
}

#[test]
fn a_yearly_rule_with_a_new_count_is_refused_on_your_calendar() {
    // Outlook's yearly repeats have no count: every other year can't be
    // sent as read, so nothing is sent.
    let m = master(json!({
        "pattern": {"type": "relativeYearly", "interval": 1, "daysOfWeek": ["thursday"], "index": "fourth", "month": 11},
        "range": {"type": "noEnd", "startDate": "2027-01-04"}
    }));
    let form = edited(
        json!({"pattern": {"patternType": 5, "yearly": {"interval": 2, "month": 1, "dayOfMonth": 4}},
               "range": {"startDate": "2027-01-04T00:00:00-08:00", "endDate": null}}),
        COUNT,
    );
    let e = update_event_request("M/1=", &m, &form, "Pacific Standard Time")
        .expect_err("sent")
        .to_string();
    assert_eq!(e, KEPT_REPEAT_REFUSED);
}

/// A team event's series (the middle tier's shapes) with this repeat, and
/// the changes the form makes of it.
fn team_series(
    range: serde_json::Value,
    interval: u64,
    end: Option<&str>,
) -> (serde_json::Value, serde_json::Value) {
    let ev = json!({"subject": "Plan", "location": "Microsoft Teams Meeting", "attendees": [],
                    "eventType": "RecurringMaster",
                    "eventRecurrencePattern": {"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First"},
                    "eventRecurrenceRange": range});
    let f = form_repeat(interval, end);
    let changes = json!({
        "subject": "Plan", "startTime": "2027-01-04T10:00:00-08:00", "endTime": "2027-01-04T10:30:00-08:00",
        "eventRecurrencePattern": f["pattern"], "eventRecurrenceRange": f["range"], "attendees": [],
    });
    (ev, changes)
}

#[test]
fn a_team_series_keeps_its_rule_for_a_new_count_or_until() {
    let numbered = json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 12});
    let form = |m: Marks| MeetingForm {
        online: true,
        recurrence_changed: true,
        recurrence_kept: m.kept,
        recurrence_range_set: m.range_set,
        recurrence_interval_set: m.interval_set,
        ..Default::default()
    };
    // The count: the first Monday every second month, 12 times.
    let (mut ev, changes) = team_series(numbered.clone(), 2, None);
    team_event_changes(&mut ev, &changes, &form(COUNT), "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        json!({"type": "RelativeMonthly", "interval": 2, "daysOfWeek": ["Monday"], "index": "First"})
    );
    assert_eq!(ev["eventRecurrenceRange"], numbered);
    // Until set: the rule as read, the form's range.
    let (mut ev, changes) = team_series(numbered.clone(), 1, Some("2027-06-30T00:00:00-07:00"));
    team_event_changes(&mut ev, &changes, &form(UNTIL), "team@example.test").unwrap();
    assert_eq!(ev["eventRecurrencePattern"]["type"], "RelativeMonthly");
    assert_eq!(ev["eventRecurrencePattern"]["index"], "First");
    assert_eq!(ev["eventRecurrenceRange"], changes["eventRecurrenceRange"]);
    // The count unchanged in the form: the rule's own.
    let (mut ev, changes) = team_series(numbered.clone(), 3, None);
    team_event_changes(&mut ev, &changes, &form(AS_READ), "team@example.test").unwrap();
    assert_eq!(ev["eventRecurrencePattern"]["interval"], 1);
    // A new unit or weekday: the form's.
    let (mut ev, changes) = team_series(numbered, 2, None);
    team_event_changes(&mut ev, &changes, &form(NEW_RULE), "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        changes["eventRecurrencePattern"]
    );
}

#[test]
fn a_personal_series_keeps_its_rule_for_a_new_count_or_until() {
    let pattern = json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First"});
    let range = json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 12});
    let cur = json!({
        "subject": "Plan", "objectId": "AQMk1", "eventType": "RecurringMaster",
        "startTime": "2027-01-04T10:00:00-08:00", "endTime": "2027-01-04T10:30:00-08:00",
        "eventRecurrencePattern": pattern, "eventRecurrenceRange": range,
        "attendees": [{"type": "Organizer", "name": "OST Personal 1"}]
    });
    let me = Me {
        name: "OST Personal 1".into(),
        mail: "p1@outlook.com".into(),
        mri: "8:live:.cid.1".into(),
    };
    // The count: every second month, still the first Monday, 12 times.
    let b = personal_update_body(&edited(form_repeat(2, None), COUNT), &me, &cur).unwrap();
    let e = &b["updatedCalendarEvent"];
    assert_eq!(e["eventType"], "RecurringMaster");
    assert_eq!(
        e["eventRecurrencePattern"],
        json!({"type": "RelativeMonthly", "interval": 2, "daysOfWeek": ["Monday"], "index": "First"})
    );
    assert_eq!(e["eventRecurrenceRange"], range);
    // The count unchanged in the form: the rule's own.
    let b = personal_update_body(&edited(form_repeat(3, None), AS_READ), &me, &cur).unwrap();
    assert_eq!(b["updatedCalendarEvent"]["eventRecurrencePattern"], pattern);
    // Until set: the first Monday until June 30, from the form.
    let f = form_repeat(1, Some("2027-06-30T00:00:00-07:00"));
    let b = personal_update_body(&edited(f.clone(), UNTIL), &me, &cur).unwrap();
    let e = &b["updatedCalendarEvent"];
    assert_eq!(e["eventRecurrencePattern"], pattern);
    assert_eq!(e["eventRecurrenceRange"], f["range"]);
    // A new unit or weekday: the form's.
    let b = personal_update_body(&edited(form_repeat(2, None), NEW_RULE), &me, &cur).unwrap();
    assert_eq!(
        b["updatedCalendarEvent"]["eventRecurrencePattern"],
        form_repeat(2, None)["pattern"]
    );
}

/// Teams 26334's own edits of the same kind (TASK-1015's slot cov1015,
/// 2026-12-24, testpc2, OST Test 2): a series made through Graph, its
/// Repeat every changed from 1 to 2 and saved through Edit series. Teams'
/// UpdateCalendarEvent carried exactly these Recurrence values; OST, given
/// the same series and the same change, sends the same.
#[test]
fn a_new_count_sends_what_teams_sent_for_the_fourth_thursday_and_weekly_x10() {
    let at = |start: &str| {
        json!({
            "subject": "Plan", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
            "start": {"dateTime": format!("{start}T19:00:00.0000000"), "timeZone": "UTC"},
            "end": {"dateTime": format!("{start}T19:30:00.0000000"), "timeZone": "UTC"},
            "location": {"displayName": ""}, "attendees": []
        })
    };
    let form = |pattern: serde_json::Value| MeetingForm {
        subject: "Plan".into(),
        start: "2026-12-24T11:00:00-08:00".into(),
        end: "2026-12-24T11:30:00-08:00".into(),
        show_as: "Busy".into(),
        recurrence: Some(json!({"pattern": pattern,
            "range": {"startDate": "2026-12-24T00:00:00-08:00", "endDate": null}})),
        recurrence_changed: true,
        recurrence_kept: true,
        recurrence_interval_set: true,
        scope: "series".into(),
        ..Default::default()
    };
    // Leg R: the fourth Thursday of every month, 12 times (OST reads it as
    // "every month on day 24, no end").
    let mut m = at("2026-12-24");
    m["recurrence"] = json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "month": 0, "dayOfMonth": 0,
                    "daysOfWeek": ["thursday"], "firstDayOfWeek": "sunday", "index": "fourth"},
        "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01",
                  "recurrenceTimeZone": "Pacific Standard Time", "numberOfOccurrences": 12}
    });
    let f = form(json!({"patternType": 3, "monthly": {"interval": 2, "dayOfMonth": 24}}));
    let r =
        sent_recurrence(&update_event_request("M/1=", &m, &f, "Pacific Standard Time").unwrap());
    assert_eq!(
        r["RecurrencePattern"],
        json!({"__type": "RelativeMonthlyRecurrence:#Exchange", "__typename": "RelativeMonthlyRecurrence",
               "DayOfWeekIndex": "Fourth", "DaysOfWeek": "Thursday", "Interval": 2})
    );
    assert_eq!(
        r["RecurrenceRange"],
        json!({"__type": "NumberedRecurrence:#Exchange", "__typename": "NumberedRecurrence",
               "NumberOfOccurrences": 12, "StartDate": "2026-12-24"})
    );
    // Leg N: every Thursday, 10 times.
    m["recurrence"] = json!({
        "pattern": {"type": "weekly", "interval": 1, "month": 0, "dayOfMonth": 0,
                    "daysOfWeek": ["thursday"], "firstDayOfWeek": "sunday", "index": "first"},
        "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01",
                  "recurrenceTimeZone": "Pacific Standard Time", "numberOfOccurrences": 10}
    });
    let f = form(json!({"patternType": 2, "weekly": {"interval": 2, "daysOfTheWeek": [4]}}));
    let r =
        sent_recurrence(&update_event_request("M/1=", &m, &f, "Pacific Standard Time").unwrap());
    assert_eq!(
        r["RecurrencePattern"],
        json!({"__type": "WeeklyRecurrence:#Exchange", "__typename": "WeeklyRecurrence",
               "DaysOfWeek": "Thursday", "FirstDayOfWeek": "Sunday", "Interval": 2})
    );
    assert_eq!(
        r["RecurrenceRange"],
        json!({"__type": "NumberedRecurrence:#Exchange", "__typename": "NumberedRecurrence",
               "NumberOfOccurrences": 10, "StartDate": "2026-12-24"})
    );
}

/// The middle tier's pattern may hold its count at the top (`{type,
/// interval}`) or inside its part (`{patternType: 4, relativeMonthly:
/// {interval}}`, as OST itself writes one): a new count goes where the read
/// one is, and a pattern with no count of its own is refused, never sent
/// with the new count lost.
#[test]
fn a_new_count_goes_where_the_middle_tiers_pattern_keeps_its_own() {
    let range = json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 12});
    let form = MeetingForm {
        online: true,
        recurrence_changed: true,
        recurrence_kept: true,
        recurrence_interval_set: true,
        ..Default::default()
    };
    let changes = |interval: u64| {
        let f = form_repeat(interval, None);
        json!({
            "subject": "Plan", "startTime": "2027-01-04T10:00:00-08:00", "endTime": "2027-01-04T10:30:00-08:00",
            "eventRecurrencePattern": f["pattern"], "eventRecurrenceRange": f["range"], "attendees": [],
        })
    };
    let series = |pattern: serde_json::Value| {
        json!({"subject": "Plan", "location": "Microsoft Teams Meeting", "attendees": [],
               "eventType": "RecurringMaster", "eventRecurrencePattern": pattern,
               "eventRecurrenceRange": range})
    };
    // Nested.
    let mut ev = series(
        json!({"patternType": 4, "relativeMonthly": {"interval": 1, "daysOfTheWeek": [1], "weekOfMonth": 1}}),
    );
    team_event_changes(&mut ev, &changes(2), &form, "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        json!({"patternType": 4, "relativeMonthly": {"interval": 2, "daysOfTheWeek": [1], "weekOfMonth": 1}})
    );
    assert_eq!(ev["eventRecurrenceRange"], range);
    // At the top.
    let mut ev = series(
        json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First"}),
    );
    team_event_changes(&mut ev, &changes(3), &form, "team@example.test").unwrap();
    assert_eq!(ev["eventRecurrencePattern"]["interval"], 3);
    // Nowhere: refused, nothing changed.
    let mut ev =
        series(json!({"type": "RelativeMonthly", "daysOfWeek": ["Monday"], "index": "First"}));
    let e = team_event_changes(&mut ev, &changes(2), &form, "team@example.test").unwrap_err();
    assert_eq!(e.to_string(), KEPT_REPEAT_REFUSED);
}

/// An end removed from a numbered series through the middle tier (a team's
/// and a personal account's): the range ends never, with no count left, and
/// the pattern stays as read.
#[test]
fn an_end_removed_from_a_numbered_middle_tier_series_ends_never() {
    let pattern = json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First"});
    let numbered = json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 12});
    let f = form_repeat(1, None);
    // A team's.
    let (mut ev, changes) = team_series(numbered.clone(), 1, None);
    let form = MeetingForm {
        online: true,
        recurrence_changed: true,
        recurrence_kept: true,
        recurrence_range_set: true,
        ..Default::default()
    };
    team_event_changes(&mut ev, &changes, &form, "team@example.test").unwrap();
    assert_eq!(ev["eventRecurrencePattern"], pattern);
    assert_eq!(ev["eventRecurrenceRange"], f["range"]);
    assert!(
        ev["eventRecurrenceRange"]
            .get("numberOfOccurrences")
            .is_none()
    );
    // A personal account's.
    let cur = json!({
        "subject": "Plan", "objectId": "AQMk1", "eventType": "RecurringMaster",
        "startTime": "2027-01-04T10:00:00-08:00", "endTime": "2027-01-04T10:30:00-08:00",
        "eventRecurrencePattern": pattern, "eventRecurrenceRange": numbered,
        "attendees": [{"type": "Organizer", "name": "OST Personal 1"}]
    });
    let me = Me {
        name: "OST Personal 1".into(),
        mail: "p1@outlook.com".into(),
        mri: "8:live:.cid.1".into(),
    };
    let b = personal_update_body(&edited(f.clone(), UNTIL), &me, &cur).unwrap();
    let e = &b["updatedCalendarEvent"];
    assert_eq!(e["eventRecurrencePattern"], pattern);
    assert_eq!(e["eventRecurrenceRange"], f["range"]);
    assert!(
        e["eventRecurrenceRange"]
            .get("numberOfOccurrences")
            .is_none()
    );
}

/// A series by date whose start moves in Set recurrence takes the new
/// start's day, as the form shows it ("on day 26"), with its range's kind
/// and count as read; for this and all following events (the start is the
/// event's day, not a new rule's) "day 31" stays day 31.
#[test]
fn a_series_by_date_takes_its_new_starts_day_and_keeps_its_count() {
    let monthly = |day: u64| {
        json!({
            "pattern": {"type": "absoluteMonthly", "interval": 1, "month": 0, "dayOfMonth": day,
                        "firstDayOfWeek": "sunday", "index": "first"},
            "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01",
                      "recurrenceTimeZone": "Pacific Standard Time", "numberOfOccurrences": 12}
        })
    };
    let form =
        |pattern: serde_json::Value, start: &str, m: (bool, bool), scope: &str| MeetingForm {
            subject: "Plan".into(),
            start: "2027-01-04T10:00:00-08:00".into(),
            end: "2027-01-04T10:30:00-08:00".into(),
            show_as: "Busy".into(),
            recurrence: Some(json!({"pattern": pattern, "range": {"startDate": start}})),
            recurrence_changed: true,
            recurrence_kept: true,
            recurrence_interval_set: m.0,
            recurrence_start_set: m.1,
            scope: scope.into(),
            ..Default::default()
        };
    // Every month on day 24, 12 times; Start 12/24 -> 12/26.
    let f = form(
        json!({"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 26}}),
        "2026-12-26T00:00:00-08:00",
        (false, true),
        "series",
    );
    let r = sent_recurrence(
        &update_event_request("M/1=", &master(monthly(24)), &f, "Pacific Standard Time").unwrap(),
    );
    assert_eq!(
        r["RecurrencePattern"]["__typename"],
        "AbsoluteMonthlyRecurrence"
    );
    assert_eq!(r["RecurrencePattern"]["DayOfMonth"], 26);
    assert_eq!(r["RecurrencePattern"]["Interval"], 1);
    assert_eq!(
        r["RecurrenceRange"],
        json!({"__type": "NumberedRecurrence:#Exchange", "__typename": "NumberedRecurrence",
               "NumberOfOccurrences": 12, "StartDate": "2026-12-26"})
    );
    // Day 31, this and following from an occurrence on the 30th, every 2
    // months: day 31 (the form's pattern says 30, from the event's day).
    let f = form(
        json!({"patternType": 3, "monthly": {"interval": 2, "dayOfMonth": 30}}),
        "2027-04-30T00:00:00-07:00",
        (true, false),
        "following",
    );
    let r = sent_recurrence(
        &update_event_request("M/1=", &master(monthly(31)), &f, "Pacific Standard Time").unwrap(),
    );
    assert_eq!(r["RecurrencePattern"]["DayOfMonth"], 31);
    assert_eq!(r["RecurrencePattern"]["Interval"], 2);
    // Every year on December 24; Start -> January 5: January 5.
    let yearly = json!({
        "pattern": {"type": "absoluteYearly", "interval": 1, "month": 12, "dayOfMonth": 24,
                    "firstDayOfWeek": "sunday", "index": "first"},
        "range": {"type": "noEnd", "startDate": "2026-12-24", "endDate": "0001-01-01",
                  "recurrenceTimeZone": "Pacific Standard Time", "numberOfOccurrences": 0}
    });
    let f = form(
        json!({"patternType": 5, "yearly": {"interval": 1, "month": 1, "dayOfMonth": 5}}),
        "2027-01-05T00:00:00-08:00",
        (false, true),
        "series",
    );
    let r = sent_recurrence(
        &update_event_request("M/1=", &master(yearly), &f, "Pacific Standard Time").unwrap(),
    );
    assert_eq!(
        r["RecurrencePattern"],
        json!({"__type": "AbsoluteYearlyRecurrence:#Exchange", "__typename": "AbsoluteYearlyRecurrence",
               "DayOfMonth": 5, "Month": "January"})
    );
    // A relative series takes the new start's weekday and place, as Teams'
    // panel does (cal59: "every last Thursday" for December 31); its count
    // as read. Monday January 11, 2027: the second Monday.
    let f = form(
        json!({"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 11}}),
        "2027-01-11T00:00:00-08:00",
        (false, true),
        "series",
    );
    let r = sent_recurrence(
        &update_event_request(
            "M/1=",
            &master(first_monday_12_times()),
            &f,
            "Pacific Standard Time",
        )
        .unwrap(),
    );
    assert_eq!(
        r["RecurrencePattern"],
        json!({"__type": "RelativeMonthlyRecurrence:#Exchange", "__typename": "RelativeMonthlyRecurrence",
               "DaysOfWeek": "Monday", "DayOfWeekIndex": "Second", "Interval": 1})
    );
    assert_eq!(r["RecurrenceRange"]["NumberOfOccurrences"], 12);
    // Teams' own moves of a fourth Thursday series, measured 2026-12-24
    // (calrel2, Teams desktop): Friday December 18 the third Friday,
    // Thursday December 31 (a fifth week) the last Thursday, Thursday
    // January 28, 2027, the fourth and last, the Fourth; the panel's text
    // for January 14 the second Thursday. February 28, 2027 (a 28-day
    // February): the fourth Sunday, the last too.
    let fourth = json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["thursday"], "index": "fourth",
                    "firstDayOfWeek": "sunday", "month": 0, "dayOfMonth": 0},
        "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01",
                  "numberOfOccurrences": 12, "recurrenceTimeZone": "Pacific Standard Time"}
    });
    for (start, day, place) in [
        ("2026-12-18", "Friday", "Third"),
        ("2026-12-31", "Thursday", "Last"),
        ("2027-01-14", "Thursday", "Second"),
        ("2027-01-28", "Thursday", "Fourth"),
        ("2027-02-28", "Sunday", "Fourth"),
    ] {
        let f = form(
            json!({"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 1}}),
            &format!("{start}T00:00:00-08:00"),
            (false, true),
            "series",
        );
        let r = sent_recurrence(
            &update_event_request("M/1=", &master(fourth.clone()), &f, "Pacific Standard Time")
                .unwrap(),
        );
        assert_eq!(r["RecurrencePattern"]["DaysOfWeek"], day, "{start}");
        assert_eq!(r["RecurrencePattern"]["DayOfWeekIndex"], place, "{start}");
        assert_eq!(r["RecurrenceRange"]["NumberOfOccurrences"], 12, "{start}");
    }
}

/// The same through the middle tier: the form's day (and month) where the
/// pattern holds its own, the count as read; a by-date pattern that holds
/// no day is refused; a relative one is left as read.
#[test]
fn a_middle_tier_series_by_date_takes_its_new_starts_day() {
    let numbered = json!({"type": "Numbered", "startDate": "2026-12-24T00:00:00-08:00", "numberOfOccurrences": 12});
    let form = MeetingForm {
        online: true,
        recurrence_changed: true,
        recurrence_kept: true,
        recurrence_start_set: true,
        ..Default::default()
    };
    let changes = |pattern: serde_json::Value| {
        json!({
            "subject": "Plan", "startTime": "2026-12-26T10:00:00-08:00", "endTime": "2026-12-26T10:30:00-08:00",
            "eventRecurrencePattern": pattern,
            "eventRecurrenceRange": {"startDate": "2026-12-26T00:00:00-08:00"}, "attendees": [],
        })
    };
    let series = |pattern: serde_json::Value| {
        json!({"subject": "Plan", "location": "Microsoft Teams Meeting", "attendees": [],
               "eventType": "RecurringMaster", "eventRecurrencePattern": pattern,
               "eventRecurrenceRange": numbered})
    };
    let to26 = json!({"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 26}});
    // Nested.
    let mut ev =
        series(json!({"patternType": 3, "absoluteMonthly": {"interval": 1, "dayOfMonth": 24}}));
    team_event_changes(&mut ev, &changes(to26.clone()), &form, "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        json!({"patternType": 3, "absoluteMonthly": {"interval": 1, "dayOfMonth": 26}})
    );
    assert_eq!(ev["eventRecurrenceRange"]["numberOfOccurrences"], 12);
    assert_eq!(
        ev["eventRecurrenceRange"]["startDate"],
        "2026-12-26T00:00:00-08:00"
    );
    // At the top, yearly: December 24 -> January 5.
    let mut ev =
        series(json!({"type": "AbsoluteYearly", "interval": 1, "month": 12, "dayOfMonth": 24}));
    let to_jan5 = json!({"patternType": 5, "yearly": {"interval": 1, "month": 1, "dayOfMonth": 5}});
    team_event_changes(&mut ev, &changes(to_jan5), &form, "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        json!({"type": "AbsoluteYearly", "interval": 1, "month": 1, "dayOfMonth": 5})
    );
    // By date, no day held: refused.
    let mut ev = series(json!({"type": "AbsoluteMonthly", "interval": 1}));
    let e = team_event_changes(&mut ev, &changes(to26.clone()), &form, "team@example.test")
        .unwrap_err();
    assert_eq!(e.to_string(), KEPT_REPEAT_REFUSED);
    // Relative: the new start's weekday and place (Saturday December 26,
    // 2026: the fourth Saturday, the last too, which Teams sends as the
    // Fourth), where the pattern holds them as Graph names them; a shape
    // that doesn't is refused.
    let relative = json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First", "dayOfMonth": 0});
    let mut ev = series(relative);
    team_event_changes(&mut ev, &changes(to26.clone()), &form, "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Saturday"], "index": "Fourth", "dayOfMonth": 0})
    );
    // Read in lower case, written in lower case.
    let mut ev = series(
        json!({"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday"], "index": "first", "dayOfMonth": 0}),
    );
    team_event_changes(&mut ev, &changes(to26.clone()), &form, "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        json!({"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["saturday"], "index": "fourth", "dayOfMonth": 0})
    );
    let mut ev = series(
        json!({"patternType": 4, "relativeMonthly": {"interval": 1, "daysOfTheWeek": [1], "weekOfMonth": 1}}),
    );
    let e = team_event_changes(&mut ev, &changes(to26), &form, "team@example.test").unwrap_err();
    assert_eq!(e.to_string(), KEPT_REPEAT_REFUSED);
}

/// The form's words for a series' kept repeat (TASK-1065): Teams' sentence
/// (meeting_info's recurrence_text) for the rule the save sends, from the
/// same inputs, never the form's lossy reading ("on day 4"); where the save
/// refuses, the rule as read.
#[test]
fn the_form_says_the_rule_its_save_sends() {
    let pst = jiff::tz::TimeZone::fixed(jiff::tz::offset(-8));
    let start: jiff::Timestamp = "2027-01-04T18:00:00Z".parse().unwrap();
    let words = |read: &serde_json::Value, form: serde_json::Value, marks: [bool; 3]| {
        kept_repeat_text(read, &form, marks, start, &pst).unwrap()
    };
    let said = |pattern: serde_json::Value, range: serde_json::Value| {
        crate::calling::meeting_info::recurrence_text(
            &json!({"pattern": pattern, "range": range}),
            start,
            &pst,
        )
        .unwrap()
    };
    let numbered = json!({"type": "numbered"});
    // Relative (the first Monday, 12 times): a new count, Until, a new start.
    let rel = first_monday_12_times();
    let first_monday = |n: u64| json!({"type": "relativeMonthly", "interval": n, "daysOfWeek": ["monday"], "index": "first"});
    let t = words(&rel, form_repeat(2, None), [true, false, false]);
    assert_eq!(t, said(first_monday(2), numbered.clone()));
    assert!(!t.contains("day 4"), "{t}");
    assert_eq!(
        words(
            &rel,
            form_repeat(1, Some("2027-06-07T00:00:00-07:00")),
            [false, true, false]
        ),
        said(
            first_monday(1),
            json!({"type": "endDate", "endDate": "2027-06-07"})
        )
    );
    let mut later = form_repeat(1, None);
    later["range"]["startDate"] = json!("2027-01-11T00:00:00-08:00");
    later["pattern"]["monthly"]["dayOfMonth"] = json!(11);
    // (A new start moves a relative rule with it: January 11 is the second
    // Monday.)
    assert_eq!(
        words(&rel, later, [false, false, true]),
        said(
            json!({"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday"], "index": "second"}),
            numbered.clone()
        )
    );
    // A fourth Thursday series moved where Teams moved it (2026-12-24): the
    // form says what the save sends, the Fourth for a fourth and last day.
    let fourth_thursday = json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["thursday"], "index": "fourth",
                    "firstDayOfWeek": "sunday", "month": 0, "dayOfMonth": 0},
        "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01", "numberOfOccurrences": 12}
    });
    for (from, day, place) in [
        ("2026-12-18T00:00:00-08:00", "friday", "third"),
        ("2026-12-31T00:00:00-08:00", "thursday", "last"),
        ("2027-01-14T00:00:00-08:00", "thursday", "second"),
        ("2027-01-28T00:00:00-08:00", "thursday", "fourth"),
        ("2027-02-28T00:00:00-08:00", "sunday", "fourth"),
    ] {
        let mut moved = form_repeat(1, None);
        moved["range"]["startDate"] = json!(from);
        assert_eq!(
            words(&fourth_thursday, moved, [false, false, true]),
            said(
                json!({"type": "relativeMonthly", "interval": 1, "daysOfWeek": [day], "index": place}),
                numbered.clone()
            ),
            "{from}"
        );
    }
    // By date (day 24, 12 times): a new count, Until, a new start (the 26th).
    let day24 = json!({
        "pattern": {"type": "absoluteMonthly", "interval": 1, "dayOfMonth": 24, "firstDayOfWeek": "sunday",
                    "index": "first", "month": 0, "daysOfWeek": []},
        "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01", "numberOfOccurrences": 12}
    });
    let by_date = |n: u64, day: u64, from: &str, end: Option<&str>| {
        json!({"pattern": {"patternType": 3, "monthly": {"interval": n, "dayOfMonth": day}},
               "range": {"startDate": from, "endDate": end}})
    };
    let on =
        |n: u64, day: u64| json!({"type": "absoluteMonthly", "interval": n, "dayOfMonth": day});
    assert_eq!(
        words(
            &day24,
            by_date(2, 24, "2026-12-24T00:00:00-08:00", None),
            [true, false, false]
        ),
        said(on(2, 24), numbered.clone())
    );
    assert_eq!(
        words(
            &day24,
            by_date(
                1,
                24,
                "2026-12-24T00:00:00-08:00",
                Some("2027-03-24T00:00:00-07:00")
            ),
            [false, true, false]
        ),
        said(
            on(1, 24),
            json!({"type": "endDate", "endDate": "2027-03-24"})
        )
    );
    assert_eq!(
        words(
            &day24,
            by_date(1, 26, "2026-12-26T00:00:00-08:00", None),
            [false, false, true]
        ),
        said(on(1, 26), numbered.clone())
    );
    // Refused (yearly every 2 years can't be sent as read): the rule as read,
    // not the form's.
    let yearly = json!({"pattern": {"type": "absoluteYearly", "interval": 1, "dayOfMonth": 24, "month": 12},
                        "range": {"type": "noEnd", "startDate": "2026-12-24"}});
    let every_2_years = json!({"pattern": {"patternType": 5, "yearly": {"interval": 2, "month": 12, "dayOfMonth": 24}},
                               "range": {"startDate": "2026-12-24T00:00:00-08:00", "endDate": null}});
    assert_eq!(
        words(&yearly, every_2_years, [true, false, false]),
        said(
            json!({"type": "absoluteYearly", "interval": 1, "dayOfMonth": 24, "month": 12}),
            json!({"type": "noEnd"})
        )
    );
}

/// A "last Thursday" series whose start isn't changed stays the last
/// Thursday, whatever its start's day (December 24, 2026, also the fourth):
/// only a new start takes the start's place (TASK-1065).
#[test]
fn a_last_weekday_series_stays_last_while_its_start_stays() {
    let last = json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["thursday"], "index": "last",
                    "firstDayOfWeek": "sunday", "month": 0, "dayOfMonth": 0},
        "range": {"type": "numbered", "startDate": "2026-12-24", "endDate": "0001-01-01",
                  "numberOfOccurrences": 12, "recurrenceTimeZone": "Pacific Standard Time"}
    });
    let form = MeetingForm {
        subject: "Plan".into(),
        start: "2026-12-24T10:00:00-08:00".into(),
        end: "2026-12-24T10:30:00-08:00".into(),
        show_as: "Busy".into(),
        recurrence: Some(json!({
            "pattern": {"patternType": 3, "monthly": {"interval": 2, "dayOfMonth": 24}},
            "range": {"startDate": "2026-12-24T00:00:00-08:00"}
        })),
        recurrence_changed: true,
        recurrence_kept: true,
        recurrence_interval_set: true,
        scope: "series".into(),
        ..Default::default()
    };
    let r = sent_recurrence(
        &update_event_request(
            "M/1=",
            &master(last.clone()),
            &form,
            "Pacific Standard Time",
        )
        .unwrap(),
    );
    assert_eq!(r["RecurrencePattern"]["DaysOfWeek"], "Thursday");
    assert_eq!(r["RecurrencePattern"]["DayOfWeekIndex"], "Last");
    assert_eq!(r["RecurrencePattern"]["Interval"], 2);
    let pst = jiff::tz::TimeZone::fixed(jiff::tz::offset(-8));
    let start: jiff::Timestamp = "2026-12-24T18:00:00Z".parse().unwrap();
    let said =
        |r: &serde_json::Value| crate::calling::meeting_info::recurrence_text(r, start, &pst);
    assert_eq!(
        kept_repeat_text(
            &last,
            form.recurrence.as_ref().unwrap(),
            [true, false, false],
            start,
            &pst
        ),
        said(&json!({
            "pattern": {"type": "relativeMonthly", "interval": 2, "daysOfWeek": ["thursday"], "index": "last"},
            "range": {"type": "numbered"}
        }))
    );
}
