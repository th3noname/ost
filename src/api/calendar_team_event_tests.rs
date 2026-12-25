// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A team event's changes as the middle tier takes them, and all-day dates.

use super::*;
use serde_json::json;

#[test]
fn a_team_events_body_repeat_and_place_change_as_the_form_says() {
    let mut ev = json!({
        "subject": "Old", "location": "Microsoft Teams Meeting",
        "bodyContent": "old body",
        "eventRecurrencePattern": {"type": "weekly"},
        "attendees": [],
    });
    let changes = json!({
        "subject": "New", "startTime": "2026-12-11T10:00:00",
        "bodyContent": "new body",
        "eventRecurrencePattern": {"type": "daily"},
        "eventRecurrenceRange": {"type": "noEnd"},
        "attendees": [],
    });
    let form = MeetingForm {
        body_changed: true,
        recurrence_changed: true,
        location: "Room 4".into(),
        online: false,
        ..Default::default()
    };
    team_event_changes(&mut ev, &changes, &form, "team@example.test").unwrap();
    assert_eq!(ev["subject"], "New");
    assert_eq!(ev["startTime"], "2026-12-11T10:00:00");
    assert_eq!(ev["bodyContent"], "new body");
    assert_eq!(ev["eventRecurrencePattern"]["type"], "daily");
    assert_eq!(ev["eventRecurrenceRange"]["type"], "noEnd");
    assert_eq!(ev["location"], "Room 4");
    assert_eq!(
        ev["meetingLocations"],
        json!([{"locationType": "Default", "displayName": "Room 4"}])
    );

    // The place emptied, not online: no place at all; body and repeat as
    // loaded when the form didn't change them.
    let mut ev2 = ev.clone();
    let form2 = MeetingForm {
        location: String::new(),
        online: false,
        ..Default::default()
    };
    team_event_changes(
        &mut ev2,
        &json!({"bodyContent": "x", "attendees": []}),
        &form2,
        "team@example.test",
    )
    .unwrap();
    assert_eq!(ev2["location"], "");
    assert_eq!(ev2["meetingLocations"], json!([]));
    assert_eq!(ev2["bodyContent"], "new body");
    assert_eq!(ev2["eventRecurrencePattern"]["type"], "daily");
}

#[test]
fn an_all_day_date_is_a_floating_midnight() {
    assert_eq!(
        all_day_date("2026-11-27T00:00:00+00:00"),
        "2026-11-27T00:00:00"
    );
    // Not a time Graph's parser takes: the date part as written.
    assert_eq!(
        all_day_date("2026-11-27T00:00:00.0000000"),
        "2026-11-27T00:00:00"
    );
    assert_eq!(all_day_date("2026-11-27T00:00:00Z"), "2026-11-27T00:00:00");
    // A midnight elsewhere sent in UTC: the day it is here (one of the
    // two around it), at midnight.
    let d = all_day_date("2026-11-27T08:00:00Z");
    assert!(
        d == "2026-11-27T00:00:00" || d == "2026-11-26T00:00:00" || d == "2026-11-28T00:00:00",
        "{d}"
    );
}
