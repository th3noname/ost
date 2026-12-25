// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The three events the live after-check made (cal52, 2026-12-23 00:10
//! UTC, as test2 in America/Los_Angeles, on 7bcaee502's build; it passed),
//! pinned to the exact JSON that build sends, so a later change that
//! alters them shows here and needs a live check again (TASK-1004): a weekly series and an all-day event on
//! another calendar (Graph), and the weekly series on the default calendar
//! (the middle tier). The forms are CalendarView.qml's `out`.

use super::*;
use serde_json::json;

/// CalendarView.qml's form for the weekly series: Wednesdays 17:00-17:30
/// Pacific from 2026-12-23, until 2027-03-31 (its range dates are local
/// midnights), the zone from the availability read.
fn weekly(zone: &str, calendar: &str) -> MeetingForm {
    serde_json::from_value(json!({
        "calendarId": calendar, "subject": "OST TEST cal52 tz weekly",
        "start": "2026-12-23T17:00:00-08:00", "end": "2026-12-23T17:30:00-08:00", "allDay": false,
        "attendees": [], "location": "", "bodyHtml": "", "online": true, "channel": null,
        "showAs": "Busy", "editingId": "", "sendPersonalInvites": false, "timeZone": zone,
        "templateId": "", "guests": [], "bodyChanged": false, "recurrenceChanged": false,
        "targetAudience": 0, "scope": "", "outlook": {}, "schedulingEvent": null,
        "categories": [], "reminder": 15, "isPrivate": false,
        "recurrence": {"pattern": {"patternType": 2, "weekly": {"interval": 1, "daysOfTheWeek": [3]}},
            "range": {"startDate": "2026-12-23T00:00:00-08:00", "endDate": "2027-03-31T00:00:00-07:00"}},
    }))
    .unwrap()
}

/// The all-day event on Thursday 2026-12-24.
fn all_day(zone: &str) -> MeetingForm {
    serde_json::from_value(json!({
        "calendarId": "CAL2", "subject": "OST TEST cal52 tz all day",
        "start": "2026-12-24T00:00:00-08:00", "end": "2026-12-25T00:00:00-08:00", "allDay": true,
        "attendees": [], "location": "", "bodyHtml": "", "online": true, "channel": null,
        "showAs": "Busy", "editingId": "", "sendPersonalInvites": false, "timeZone": zone,
        "templateId": "", "guests": [], "bodyChanged": false, "recurrenceChanged": false,
        "targetAudience": 0, "scope": "", "outlook": {}, "schedulingEvent": null,
        "categories": [], "reminder": 15, "isPrivate": false,
    }))
    .unwrap()
}

fn me() -> Me {
    Me {
        name: "OST Test 2".into(),
        mail: "t2@example.test".into(),
        mri: "8:orgid:2".into(),
    }
}

/// 7bcaee502's JSON for each (its run on a box, 2026-12-23): Graph's body
/// for the two on another calendar, and the middle tier's event without
/// its two random ids (TransactionId, clientOptimisticEventId).
fn pinned(which: &str) -> serde_json::Value {
    let all: serde_json::Value = serde_json::from_str(PINNED).unwrap();
    all[which].clone()
}

const PINNED: &str = r##"{"allday": {"attendees": [], "body": {"content": "", "contentType": "html"}, "end": {"dateTime": "2026-12-25T00:00:00", "timeZone": "Pacific Standard Time"}, "isAllDay": true, "isOnlineMeeting": true, "isReminderOn": true, "onlineMeetingProvider": "teamsForBusiness", "reminderMinutesBeforeStart": 15, "showAs": "busy", "start": {"dateTime": "2026-12-24T00:00:00", "timeZone": "Pacific Standard Time"}, "subject": "OST TEST cal52 tz all day"}, "mt": {"attendees": [{"address": "t2@example.test", "mri": "8:orgid:2", "name": "OST Test 2", "role": "Admin", "type": "Organizer"}], "bodyContent": "", "doNotForward": false, "emptyBodyPlaceholder": "Scheduled a meeting", "endTime": "2026-12-23T17:30:00-08:00", "eventRecurrencePattern": {"patternType": 2, "weekly": {"daysOfTheWeek": [3], "interval": 1}}, "eventRecurrenceRange": {"endDate": "2027-03-31T00:00:00-07:00", "startDate": "2026-12-23T00:00:00-08:00"}, "eventTimeZone": "PacificSt", "eventType": "RecurringMaster", "isAllDayEvent": false, "isAppointment": true, "isOrganizer": true, "isPrivate": false, "isReminderSet": true, "isResponseRequested": true, "joinMeetingLabel": "Join Microsoft Teams Online Meeting", "location": "", "meetingTemplateId": "default", "organizerAddress": "t2@example.test", "organizerName": "OST Test 2", "primarySpokenLanguage": "en-us", "reminderMinutesBeforeStart": 15, "sensitivityLabelId": "", "showAs": "Busy", "skypeTeamsData": "{\"private\":true,\"type\":0,\"uid\":\"8:orgid:2\"}", "startTime": "2026-12-23T17:00:00-08:00", "subject": "OST TEST cal52 tz weekly", "utcOffset": -480}, "weekly": {"attendees": [], "body": {"content": "", "contentType": "html"}, "end": {"dateTime": "2026-12-23T17:30:00", "timeZone": "Pacific Standard Time"}, "isAllDay": false, "isOnlineMeeting": true, "isReminderOn": true, "onlineMeetingProvider": "teamsForBusiness", "recurrence": {"pattern": {"daysOfWeek": ["wednesday"], "interval": 1, "type": "weekly"}, "range": {"endDate": "2027-03-31", "recurrenceTimeZone": "Pacific Standard Time", "startDate": "2026-12-23", "type": "endDate"}}, "reminderMinutesBeforeStart": 15, "showAs": "busy", "start": {"dateTime": "2026-12-23T17:00:00", "timeZone": "Pacific Standard Time"}, "subject": "OST TEST cal52 tz weekly"}}"##;

#[test]
fn cal52s_three_events_go_as_the_live_check_saw_them() {
    let pacific = jiff::tz::TimeZone::get("America/Los_Angeles").unwrap();
    // (The form's zone as the availability read names it, and as Windows
    // and IANA do: the same event.)
    for zone in ["PacificSt", "Pacific Standard Time", "America/Los_Angeles"] {
        let weekly_body = graph_event_from_form(&weekly(zone, "CAL2"), zone).unwrap();
        assert_eq!(weekly_body, pinned("weekly"), "{zone}");
        let all_day_body = graph_event_from_form(&all_day(zone), zone).unwrap();
        assert_eq!(all_day_body, pinned("allday"), "{zone}");
    }
    // The default calendar's: the form's zone, and none (the system's).
    for zone in ["PacificSt", ""] {
        let mut e = mt_event_in(&weekly(zone, ""), &me(), None, &pacific).unwrap();
        let obj = e.as_object_mut().unwrap();
        for random in ["TransactionId", "clientOptimisticEventId"] {
            let id = obj.remove(random).unwrap_or_else(|| panic!("{random}"));
            assert!(id.as_str().is_some_and(|s| !s.is_empty()), "{random}");
        }
        assert_eq!(e, pinned("mt"), "{zone:?}");
    }
}
