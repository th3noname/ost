// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A series read from elsewhere (Outlook, Graph, the middle tier) whose
//! Start date alone is moved in the form (TASK-1015): its pattern (relative
//! monthly and yearly with their index, the first day of the week) and its
//! range's kind and count go out as they were read; only the range's start
//! is the form's. The form reads a relative or numbered repeat lossily
//! (fromGraph: "on day N", no count), so what it shows must not be what
//! gets saved. Fixtures as in calendar_later_range_tests.rs.

use super::*;
use serde_json::json;

/// The form as MeetingForm.qml sends it for that series with only its Start
/// date moved a week later: its times on the new day, and its repeat as the
/// form reads it (an absolute monthly or yearly on that day, no count),
/// changed, and marked as only moved.
fn moved(start: &str, end: &str, recurrence: serde_json::Value, only_moved: bool) -> MeetingForm {
    MeetingForm {
        subject: "Plan".into(),
        start: start.into(),
        end: end.into(),
        show_as: "Busy".into(),
        recurrence: Some(recurrence),
        recurrence_changed: true,
        recurrence_kept: only_moved,
        scope: "series".into(),
        ..Default::default()
    }
}

/// Graph's series master (times in UTC) with this repeat; the first event
/// Monday January 4, 2027, 10:00 Pacific.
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

#[test]
fn the_first_monday_12_times_stays_so_when_its_start_date_moves_on_your_calendar() {
    let m = master(json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday"], "index": "first",
                    "firstDayOfWeek": "sunday", "month": 0, "dayOfMonth": 0},
        "range": {"type": "numbered", "startDate": "2027-01-04", "endDate": "0001-01-01",
                  "numberOfOccurrences": 12, "recurrenceTimeZone": "Pacific Standard Time"}
    }));
    // (The form reads it as "every month on day 11" from its new start.)
    let read = json!({"pattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 11}},
                      "range": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": null}});
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read.clone(),
        true,
    );
    let r = update_event_request("M/1=", &m, &form, "Pacific Standard Time").unwrap();
    assert_eq!(
        sent_recurrence(&r),
        json!({
            "__type": "RecurrenceType:#Exchange",
            "RecurrencePattern": {"__type": "RelativeMonthlyRecurrence:#Exchange", "__typename": "RelativeMonthlyRecurrence",
                                  "DaysOfWeek": "Monday", "DayOfWeekIndex": "First", "Interval": 1},
            "RecurrenceRange": {"__type": "NumberedRecurrence:#Exchange", "__typename": "NumberedRecurrence",
                                "NumberOfOccurrences": 12, "StartDate": "2027-01-11"}
        })
    );
    // The repeat changed in the form itself (not only moved): the form's.
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read,
        false,
    );
    let r = update_event_request("M/1=", &m, &form, "Pacific Standard Time").unwrap();
    assert_eq!(
        sent_recurrence(&r)["RecurrencePattern"]["__typename"],
        "AbsoluteMonthlyRecurrence"
    );
    assert_eq!(
        sent_recurrence(&r)["RecurrenceRange"]["__typename"],
        "NoEndRecurrence"
    );
}

#[test]
fn a_relative_yearly_series_stays_so_when_its_start_date_moves_on_your_calendar() {
    // The fourth Thursday of November, every year until 2030.
    let m = master(json!({
        "pattern": {"type": "relativeYearly", "interval": 1, "daysOfWeek": ["thursday"], "index": "fourth",
                    "month": 11, "firstDayOfWeek": "sunday"},
        "range": {"type": "endDate", "startDate": "2027-01-04", "endDate": "2030-12-31",
                  "recurrenceTimeZone": "Pacific Standard Time"}
    }));
    let read = json!({"pattern": {"patternType": 5, "yearly": {"interval": 1, "month": 1, "dayOfMonth": 11}},
                      "range": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": "2030-12-31T00:00:00-08:00"}});
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read,
        true,
    );
    let r = update_event_request("M/2=", &m, &form, "Pacific Standard Time").unwrap();
    assert_eq!(
        sent_recurrence(&r),
        json!({
            "__type": "RecurrenceType:#Exchange",
            "RecurrencePattern": {"__type": "RelativeYearlyRecurrence:#Exchange", "__typename": "RelativeYearlyRecurrence",
                                  "DaysOfWeek": "Thursday", "DayOfWeekIndex": "Fourth", "Month": "November"},
            "RecurrenceRange": {"__type": "EndDateRecurrence:#Exchange", "__typename": "EndDateRecurrence",
                                "EndDate": "2030-12-31", "StartDate": "2027-01-11"}
        })
    );
}

#[test]
fn a_numbered_weekly_series_keeps_its_count_and_first_day_when_its_start_date_moves_on_your_calendar()
 {
    // Every other Tuesday and Thursday, weeks from Monday, 8 times.
    let m = master(json!({
        "pattern": {"type": "weekly", "interval": 2, "daysOfWeek": ["tuesday", "thursday"], "firstDayOfWeek": "monday"},
        "range": {"type": "numbered", "startDate": "2027-01-04", "numberOfOccurrences": 8,
                  "recurrenceTimeZone": "Pacific Standard Time"}
    }));
    let read = json!({"pattern": {"patternType": 2, "weekly": {"interval": 2, "daysOfTheWeek": [2, 4]}},
                      "range": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": null}});
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read,
        true,
    );
    let r = update_event_request("M/3=", &m, &form, "Pacific Standard Time").unwrap();
    assert_eq!(
        sent_recurrence(&r),
        json!({
            "__type": "RecurrenceType:#Exchange",
            "RecurrencePattern": {"__type": "WeeklyRecurrence:#Exchange", "__typename": "WeeklyRecurrence",
                                  "DaysOfWeek": "Tuesday Thursday", "FirstDayOfWeek": "Monday", "Interval": 2},
            "RecurrenceRange": {"__type": "NumberedRecurrence:#Exchange", "__typename": "NumberedRecurrence",
                                "NumberOfOccurrences": 8, "StartDate": "2027-01-11"}
        })
    );
}

/// A team event (a channel meeting's series) as the middle tier loaded it,
/// with this repeat, and the changes the form makes of it.
fn team_series(
    pattern: serde_json::Value,
    range: serde_json::Value,
) -> (serde_json::Value, serde_json::Value) {
    let ev = json!({"subject": "Plan", "location": "Microsoft Teams Meeting", "attendees": [],
                    "eventType": "RecurringMaster",
                    "eventRecurrencePattern": pattern, "eventRecurrenceRange": range});
    let changes = json!({
        "subject": "Plan", "startTime": "2027-01-11T10:00:00-08:00", "endTime": "2027-01-11T10:30:00-08:00",
        "eventRecurrencePattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 11}},
        "eventRecurrenceRange": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": "2027-12-31T00:00:00-08:00"},
        "attendees": [],
    });
    (ev, changes)
}

#[test]
fn a_team_series_keeps_its_relative_numbered_and_yearly_rules_when_its_start_date_moves() {
    let form = MeetingForm {
        location: String::new(),
        online: true,
        recurrence_changed: true,
        recurrence_kept: true,
        ..Default::default()
    };
    // The first Monday, 12 times; the fourth Thursday of November until 2030;
    // every other Tuesday and Thursday from Monday, 8 times.
    for (pattern, range, end) in [
        (
            json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First"}),
            json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 12}),
            None,
        ),
        (
            json!({"type": "RelativeYearly", "interval": 1, "daysOfWeek": ["Thursday"], "index": "Fourth", "month": 11}),
            json!({"type": "EndDate", "startDate": "2027-01-04T00:00:00-08:00", "endDate": "2030-12-31T00:00:00-08:00"}),
            Some("2027-12-31T00:00:00-08:00"),
        ),
        (
            json!({"type": "Weekly", "interval": 2, "daysOfWeek": ["Tuesday", "Thursday"], "firstDayOfWeek": "Monday"}),
            json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 8}),
            None,
        ),
    ] {
        let (mut ev, changes) = team_series(pattern.clone(), range.clone());
        team_event_changes(&mut ev, &changes, &form, "team@example.test").unwrap();
        assert_eq!(ev["eventRecurrencePattern"], pattern);
        let mut want = range.clone();
        want["startDate"] = json!("2027-01-11T00:00:00-08:00");
        // (An end date the form moved is the form's.)
        if let Some(e) = end {
            want["endDate"] = json!(e);
        }
        assert_eq!(ev["eventRecurrenceRange"], want);
    }
    // Changed in the form itself: the form's repeat.
    let (mut ev, changes) = team_series(
        json!({"type": "RelativeMonthly", "interval": 1, "daysOfWeek": ["Monday"], "index": "First"}),
        json!({"type": "Numbered", "startDate": "2027-01-04T00:00:00-08:00", "numberOfOccurrences": 12}),
    );
    let edited = MeetingForm {
        recurrence_kept: false,
        ..form
    };
    team_event_changes(&mut ev, &changes, &edited, "team@example.test").unwrap();
    assert_eq!(
        ev["eventRecurrencePattern"],
        changes["eventRecurrencePattern"]
    );
    assert_eq!(ev["eventRecurrenceRange"], changes["eventRecurrenceRange"]);
}

#[test]
fn a_personal_series_keeps_its_relative_numbered_rule_when_its_start_date_moves() {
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
    let read = json!({"pattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 11}},
                      "range": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": null}});
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read.clone(),
        true,
    );
    let b = personal_update_body(&form, &me, &cur).unwrap();
    let e = &b["updatedCalendarEvent"];
    assert_eq!(e["eventType"], "RecurringMaster");
    assert_eq!(e["eventRecurrencePattern"], pattern);
    let mut want = range.clone();
    want["startDate"] = json!("2027-01-11T00:00:00-08:00");
    assert_eq!(e["eventRecurrenceRange"], want);
    // Changed in the form itself: the form's.
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read.clone(),
        false,
    );
    let b = personal_update_body(&form, &me, &cur).unwrap();
    assert_eq!(
        b["updatedCalendarEvent"]["eventRecurrencePattern"],
        read["pattern"]
    );
}

/// The repeat kept but not one the update can send as read: refused, with
/// nothing sent, rather than the form's lossy reading.
fn refused(r: Result<serde_json::Value>) {
    let e = r.expect_err("sent").to_string();
    assert_eq!(e, KEPT_REPEAT_REFUSED);
}

#[test]
fn a_kept_repeat_that_cant_be_sent_as_read_is_refused_on_your_calendar() {
    let read = json!({"pattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 11}},
                      "range": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": null}});
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read,
        true,
    );
    // The first Monday and Wednesday: no one relative day Outlook can name.
    let m = master(json!({
        "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday", "wednesday"], "index": "first"},
        "range": {"type": "numbered", "startDate": "2027-01-04", "numberOfOccurrences": 12}
    }));
    refused(update_event_request(
        "M/1=",
        &m,
        &form,
        "Pacific Standard Time",
    ));
    // An absolute monthly without its day, and no repeat read at all.
    let m = master(
        json!({"pattern": {"type": "absoluteMonthly", "interval": 1},
                          "range": {"type": "noEnd", "startDate": "2027-01-04"}}),
    );
    refused(update_event_request(
        "M/1=",
        &m,
        &form,
        "Pacific Standard Time",
    ));
    let mut m = master(json!(null));
    m.as_object_mut().unwrap().remove("recurrence");
    refused(update_event_request(
        "M/1=",
        &m,
        &form,
        "Pacific Standard Time",
    ));
}

#[test]
fn a_kept_repeat_without_one_loaded_is_refused_for_a_team_event_and_for_personal_use() {
    let form = MeetingForm {
        online: true,
        recurrence_changed: true,
        recurrence_kept: true,
        ..Default::default()
    };
    let (mut ev, changes) = team_series(json!(null), json!(null));
    ev.as_object_mut().unwrap().remove("eventRecurrencePattern");
    let e = team_event_changes(&mut ev, &changes, &form, "team@example.test").unwrap_err();
    assert_eq!(e.to_string(), KEPT_REPEAT_REFUSED);
    let me = Me {
        name: "OST Personal 1".into(),
        mail: "p1@outlook.com".into(),
        mri: "8:live:.cid.1".into(),
    };
    let cur = json!({"subject": "Plan", "objectId": "AQMk1", "eventType": "RecurringMaster",
                     "startTime": "2027-01-04T10:00:00-08:00", "endTime": "2027-01-04T10:30:00-08:00",
                     "attendees": [{"type": "Organizer", "name": "OST Personal 1"}]});
    let read = json!({"pattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 11}},
                      "range": {"startDate": "2027-01-11T00:00:00-08:00", "endDate": null}});
    let form = moved(
        "2027-01-11T10:00:00-08:00",
        "2027-01-11T10:30:00-08:00",
        read,
        true,
    );
    refused(personal_update_body(&form, &me, &cur));
}

#[test]
fn this_and_following_keeps_the_series_own_rule_when_its_start_date_moves() {
    // The occurrence of Monday February 1 (the second of "the first Monday,
    // 12 times"), with its master's recurrence as send_event_update adds it
    // (Graph gives an occurrence none).
    let occ = json!({
        "subject": "Plan", "isAllDay": false, "showAs": "busy", "type": "occurrence", "seriesMasterId": "M",
        "start": {"dateTime": "2027-02-01T18:00:00.0000000", "timeZone": "UTC"},
        "end": {"dateTime": "2027-02-01T18:30:00.0000000", "timeZone": "UTC"},
        "location": {"displayName": ""}, "attendees": [],
        "recurrence": {
            "pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["monday"], "index": "first"},
            "range": {"type": "numbered", "startDate": "2027-01-04", "numberOfOccurrences": 12}
        }
    });
    // Only its title, this and following: no Recurrence at all.
    let mut title = moved(
        "2027-02-01T10:00:00-08:00",
        "2027-02-01T10:30:00-08:00",
        json!(null),
        false,
    );
    title.subject = "Plan B".into();
    title.recurrence_changed = false;
    title.scope = "following".into();
    let r = update_event_request("O/1=", &occ, &title, "Pacific Standard Time").unwrap();
    assert_eq!(r["Body"]["EventScope"], 2);
    assert_eq!(sent_recurrence(&r), json!(null));
    // Its Start date moved a week later (the form's "every month on day 8"
    // from the new day): the first Monday stays, from the occurrence's day.
    // (The count is the series' 12 as read: whether Outlook wants the ones
    // left is open until measured.)
    let read = json!({"pattern": {"patternType": 3, "monthly": {"interval": 1, "dayOfMonth": 8}},
                      "range": {"startDate": "2027-02-08T00:00:00-08:00", "endDate": null}});
    let mut form = moved(
        "2027-02-08T10:00:00-08:00",
        "2027-02-08T10:30:00-08:00",
        read,
        true,
    );
    form.scope = "following".into();
    let r = update_event_request("O/1=", &occ, &form, "Pacific Standard Time").unwrap();
    let rec = sent_recurrence(&r);
    assert_eq!(
        rec["RecurrencePattern"]["__typename"],
        "RelativeMonthlyRecurrence"
    );
    assert_eq!(rec["RecurrencePattern"]["DaysOfWeek"], "Monday");
    assert_eq!(rec["RecurrencePattern"]["DayOfWeekIndex"], "First");
    assert_eq!(rec["RecurrenceRange"]["__typename"], "NumberedRecurrence");
    assert_eq!(rec["RecurrenceRange"]["NumberOfOccurrences"], 12);
    assert_eq!(rec["RecurrenceRange"]["StartDate"], "2027-02-08");
    // Without its master's rule (not read): refused, not the form's.
    let mut bare = occ.clone();
    bare.as_object_mut().unwrap().remove("recurrence");
    refused(update_event_request(
        "O/1=",
        &bare,
        &form,
        "Pacific Standard Time",
    ));
}
