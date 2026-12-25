// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Calendar domain's decisions, apart from its Qt glue
//! (backend_calendar.rs), so they're unit-tested.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::tr;

/// Take a calendar action's `_from` (the calendar that asked: a Calendar
/// window's key, none for the main window's) out of its args.
pub(crate) fn take_from(args: &mut Value) -> String {
    args.as_object_mut()
        .and_then(|o| o.remove("_from"))
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The status line's text while a calendar action runs; "" for an action
/// that shows none.
pub(crate) fn busy_text(op: &str) -> String {
    match op {
        "respond" => tr("Sending your response…"),
        "addToMyCalendar" => tr("Adding to your calendar…"),
        "schedule" => tr("Scheduling..."),
        "update" => tr("Sending update…"),
        "cancel" => tr("Cancelling…"),
        "forward" => tr("Forwarding…"),
        "propose" => tr("Sending your proposal…"),
        _ => String::new(),
    }
}

/// Whether a finished action changes events: its outcome goes to the
/// status line, and a success loads the shown calendars again.
pub(crate) fn changes_events(op: &str) -> bool {
    [
        "respond",
        "addToMyCalendar",
        "schedule",
        "update",
        "cancel",
        "forward",
        "propose",
        "charm",
        "patchEvent",
        "emailReminders",
        "newCategory",
        "personalRemove",
    ]
    .contains(&op)
}

/// The events just made, with a successful change to one of them applied
/// to its copy, so the copy shows the change until a read has the event
/// (Codex, #490): patchEvent's `patch` (moved times, show as, categories,
/// privacy, response requests) and an update's form (title, place, times).
/// Other events, and other actions, leave the list as it was.
pub(crate) fn patch_pending(pending: &[Pending], op: &str, args: &Value) -> Vec<Pending> {
    let id = args["id"].as_str().unwrap_or_default();
    // A time as the calendar keeps it, `YYYY-MM-DDTHH:MM:SSZ`.
    let utc = |t: &str| teams_cli::clock::parse_instant(t).map(teams_cli::clock::iso_secs);
    pending
        .iter()
        .map(|p| {
            let mut p = p.clone();
            if id.is_empty() || p.event["id"].as_str() != Some(id) {
                return p;
            }
            let e = &mut p.event;
            match op {
                "patchEvent" => {
                    let patch = &args["patch"];
                    for (k, f) in [("start", "start_utc"), ("end", "end_utc")] {
                        let t = patch[k]["dateTime"].as_str().unwrap_or_default();
                        if patch[k]["timeZone"].as_str() == Some("UTC")
                            && let Some(t) = utc(&format!("{}Z", t.split('.').next().unwrap_or(t)))
                        {
                            e[f] = json!(t);
                        }
                    }
                    for (k, f) in [
                        ("showAs", "show_as"),
                        ("categories", "categories"),
                        ("sensitivity", "sensitivity"),
                        ("responseRequested", "response_requested"),
                    ] {
                        if let Some(v) = patch.get(k) {
                            e[f] = v.clone();
                        }
                    }
                }
                "update" => {
                    let form = &args["form"];
                    for (k, f) in [("subject", "subject"), ("location", "location")] {
                        if let Some(v) = form[k].as_str() {
                            e[f] = json!(v);
                        }
                    }
                    for (k, f) in [("start", "start_utc"), ("end", "end_utc")] {
                        if let Some(t) = form[k].as_str().and_then(utc) {
                            e[f] = json!(t);
                        }
                    }
                }
                _ => {}
            }
            p
        })
        .collect()
}

/// Whether a finished action takes its event out of the calendar (a
/// cancel, a personal account's Remove from calendar): only these end a
/// made event's wait. After the others (an update, a category, privacy,
/// show as…) its copy stays until a read has the event.
pub(crate) fn removes_event(op: &str) -> bool {
    ["cancel", "personalRemove"].contains(&op)
}

/// Whether a calendar window's failed read leaves what it shows as it is:
/// it has its events already (a refresh of the same range failed), so its
/// meetings stay rather than give way to an error; a window with nothing
/// yet, or an error, takes the new error (what waits on it says so).
pub(crate) fn keeps_events_on_failure(shown: Option<&Value>) -> bool {
    shown.is_some_and(Value::is_array)
}

/// calendar_windows_json from each window's events: {key: [events]}, with
/// the events just made that a window's read doesn't have yet (shown only:
/// a window's copy is no read, so it ends no wait). A window whose read
/// failed keeps its {error} as it is, so what waits on it (Activity's
/// meeting lookup) says so and offers Try again, rather than taking it for
/// an empty week.
pub(crate) fn windows_json(
    events: &HashMap<String, Value>,
    pending: &[Pending],
    now_ms: u64,
) -> String {
    let all: serde_json::Map<String, Value> = events
        .iter()
        .map(|(k, v)| {
            let shown = if v.is_array() {
                merge_pending(v, pending, now_ms).0
            } else {
                v.clone()
            };
            (k.clone(), shown)
        })
        .collect();
    Value::Object(all).to_string()
}

/// The live meetings to watch, from QML's [{threadId, callId}]: (thread,
/// call); entries without a thread are left out, bad JSON watches none.
pub(crate) fn wanted_meetings(json: &str) -> Vec<(String, String)> {
    serde_json::from_str::<Vec<Value>>(json)
        .unwrap_or_default()
        .iter()
        .filter_map(|m| {
            Some((
                m["threadId"].as_str()?.to_string(),
                m["callId"].as_str().unwrap_or_default().to_string(),
            ))
        })
        .collect()
}

/// attendance_json while a report loads: another meeting's (`key`) state
/// starts over; the same meeting keeps its history.
pub(crate) fn attendance_loading(previous: &str, key: &str, call: &str) -> Value {
    let mut state: Value = serde_json::from_str(previous).unwrap_or(json!({}));
    if state["key"] != json!(key) {
        state = json!({ "key": key, "reports": [] });
    }
    state["loading"] = json!(true);
    state["error"] = json!("");
    state["callId"] = json!(call);
    state
}

/// The report to show: `call` names it by its callId or a chat's
/// call-ended ngcCallId; none named, the newest (the first).
pub(crate) fn report_call_id(reports: &[Value], call: &str) -> String {
    if call.is_empty() {
        return reports
            .first()
            .and_then(|r| r["callId"].as_str())
            .unwrap_or_default()
            .to_string();
    }
    reports
        .iter()
        .find(|r| r["callId"].as_str() == Some(call) || r["ngcCallId"].as_str() == Some(call))
        .and_then(|r| r["callId"].as_str())
        .unwrap_or(call)
        .to_string()
}

/// attendance_json once a load for `key` finished; None when another
/// meeting's view has replaced it since.
pub(crate) fn attendance_done(
    previous: &str,
    key: &str,
    result: Result<(Vec<Value>, String, Value), String>,
) -> Option<Value> {
    let mut state: Value = serde_json::from_str(previous).unwrap_or(json!({}));
    if state["key"] != json!(key) {
        return None;
    }
    state["loading"] = json!(false);
    match result {
        Ok((reports, call, report)) => {
            state["reports"] = json!(reports);
            state["callId"] = json!(call);
            state["report"] = report;
        }
        Err(e) => state["error"] = json!(e),
    }
    Some(state)
}

/// An event you just made, kept on show until a read of the calendar has
/// it (TASK-0768): the event as the calendar shows it, and when it was made
/// (ms).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pending {
    pub event: Value,
    pub made_ms: u64,
}

/// How long a made event waits for a read to have it: past that, reads
/// alone say what the calendar holds.
pub(crate) const PENDING_MS: u64 = 60_000;

/// Whether `read` (an event of a read) is `made`: the same iCalUId (the
/// middle tier's create and Graph's read name it alike) or the same id.
fn same_event(read: &Value, made: &Value) -> bool {
    let key = |e: &Value, k: &str| {
        e.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let (a, b) = (key(read, "ical_uid"), key(made, "ical_uid"));
    if !a.is_empty() && !b.is_empty() {
        return a == b;
    }
    let (a, b) = (key(read, "id"), key(made, "id"));
    !a.is_empty() && a == b
}

/// A read of the calendar (a JSON array of events) with the events just
/// made that it doesn't have yet, and those still waiting (a read that has
/// one ends its wait, and so does a minute).
pub(crate) fn merge_pending(
    read: &Value,
    pending: &[Pending],
    now_ms: u64,
) -> (Value, Vec<Pending>) {
    let mut events = read.as_array().cloned().unwrap_or_default();
    let mut keep = Vec::new();
    for p in pending {
        if now_ms.saturating_sub(p.made_ms) > PENDING_MS
            || events.iter().any(|e| same_event(e, &p.event))
        {
            continue;
        }
        events.push(p.event.clone());
        keep.push(p.clone());
    }
    (Value::Array(events), keep)
}

/// The events just made still waiting: each until every view's read
/// (`reads`: the main calendar's and each Calendar window's) has it, a
/// minute at most.
pub(crate) fn still_waiting(pending: &[Pending], reads: &[&Value], now_ms: u64) -> Vec<Pending> {
    pending
        .iter()
        .filter(|p| {
            now_ms.saturating_sub(p.made_ms) <= PENDING_MS
                && reads.iter().any(|r| {
                    !r.as_array()
                        .is_some_and(|a| a.iter().any(|e| same_event(e, &p.event)))
                })
        })
        .cloned()
        .collect()
}

/// The events just made that a change (a cancel, an update, an answer…)
/// doesn't name, so a read without one it cancelled can't bring it back:
/// the change's args name its event by id or iCalUId (`id`, `icalUid`,
/// `event.id`, `event.ical_uid`).
pub(crate) fn forget_pending(pending: &[Pending], args: &Value) -> Vec<Pending> {
    let named: Vec<&str> = ["/id", "/icalUid", "/event/id", "/event/ical_uid"]
        .iter()
        .filter_map(|p| args.pointer(p).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
        .collect();
    pending
        .iter()
        .filter(|p| {
            !["id", "ical_uid"].iter().any(|k| {
                p.event
                    .get(*k)
                    .and_then(Value::as_str)
                    .is_some_and(|v| named.contains(&v))
            })
        })
        .cloned()
        .collect()
}

/// The event form's words for a series' kept repeat (TASK-1065): its
/// arguments as JSON ({read: Graph's recurrence, recurrence: the form's
/// {pattern, range} as a save sends it, marks: [interval set, range set,
/// start set], start: the event's start, ISO 8601}), "" for none.
pub fn kept_repeat_text(args_json: &str, tz: &jiff::tz::TimeZone) -> String {
    let a: Value = serde_json::from_str(args_json).unwrap_or_default();
    let mark = |i: usize| a["marks"][i].as_bool().unwrap_or(false);
    let start = a["start"]
        .as_str()
        .and_then(|s| s.parse::<jiff::Timestamp>().ok());
    match start {
        Some(start) => teams_cli::api::calendar::kept_repeat_text(
            &a["read"],
            &a["recurrence"],
            [mark(0), mark(1), mark(2)],
            start,
            tz,
        )
        .unwrap_or_default(),
        None => String::new(),
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    // TASK-1065: the form's words for a kept repeat come back through the
    // invokable's JSON; none without a start.
    #[test]
    fn a_kept_repeat_has_teams_words() {
        let pst = jiff::tz::TimeZone::fixed(jiff::tz::offset(-8));
        let args = json!({
            "read": {"pattern": {"type": "relativeMonthly", "interval": 1, "daysOfWeek": ["thursday"], "index": "fourth"},
                     "range": {"type": "numbered", "startDate": "2026-12-24", "numberOfOccurrences": 12}},
            "recurrence": {"pattern": {"patternType": 3, "monthly": {"interval": 2, "dayOfMonth": 24}},
                           "range": {"startDate": "2026-12-24T00:00:00-08:00"}},
            "marks": [true, false, false],
            "start": "2026-12-24T19:00:00.000Z"
        });
        let t = kept_repeat_text(&args.to_string(), &pst);
        assert!(
            t.contains("Fourth") && t.contains("Thursday") && t.contains("11:00 AM"),
            "{t}"
        );
        assert!(!t.contains("day 24"), "{t}");
        let mut none = args.clone();
        none["start"] = json!("");
        assert_eq!(kept_repeat_text(&none.to_string(), &pst), "");
    }

    #[test]
    fn a_change_to_a_made_event_ends_its_wait() {
        let made = Pending {
            event: json!({ "id": "AAMkMT1", "ical_uid": "040000-1" }),
            made_ms: 0,
        };
        let other = Pending {
            event: json!({ "id": "AAMkMT2", "ical_uid": "040000-2" }),
            made_ms: 0,
        };
        let both = vec![made.clone(), other.clone()];
        // Cancelled by its id, or by its iCalUId: only the other one waits on.
        assert_eq!(
            forget_pending(&both, &json!({ "event": { "id": "AAMkMT1" } })),
            vec![other.clone()]
        );
        assert_eq!(
            forget_pending(&both, &json!({ "icalUid": "040000-1" })),
            vec![other.clone()]
        );
        // A change to something else leaves both.
        assert_eq!(forget_pending(&both, &json!({ "id": "g9" })), both);
        assert_eq!(forget_pending(&both, &json!({})), both);
    }

    #[test]
    fn a_made_event_shows_until_a_read_has_it() {
        let made = Pending {
            event: json!({ "id": "AAMkMT1", "ical_uid": "040000-1", "subject": "New" }),
            made_ms: 1_000,
        };
        // A read without it yet: shown, and still waiting.
        let read = json!([{ "id": "g1", "ical_uid": "040000-0", "subject": "Old" }]);
        let (shown, keep) = merge_pending(&read, std::slice::from_ref(&made), 5_000);
        assert_eq!(shown.as_array().unwrap().len(), 2);
        assert_eq!(shown[1]["subject"], "New");
        assert_eq!(keep, vec![made.clone()]);
        // A read with it (Graph's id, the same iCalUId): the read's copy only.
        let read = json!([{ "id": "AAMkGraph", "ical_uid": "040000-1", "subject": "New" }]);
        let (shown, keep) = merge_pending(&read, std::slice::from_ref(&made), 9_000);
        assert_eq!(shown, read);
        assert!(keep.is_empty());
    }

    #[test]
    fn a_change_to_a_made_event_shows_on_its_copy() {
        let made = Pending {
            event: json!({ "id": "AAkALg1", "subject": "New", "start_utc": "2026-12-16T20:00:00Z",
                "end_utc": "2026-12-16T20:30:00Z", "show_as": "busy", "categories": [], "sensitivity": "normal" }),
            made_ms: 1_000,
        };
        let other = Pending {
            event: json!({ "id": "AAkALg2", "subject": "Other" }),
            made_ms: 1_000,
        };
        let both = vec![made.clone(), other.clone()];
        // Moved, as the calendar's drag sends it (UTC, no Z).
        let moved = patch_pending(
            &both,
            "patchEvent",
            &json!({ "id": "AAkALg1", "patch": {
            "start": { "dateTime": "2026-12-16T21:00:00", "timeZone": "UTC" },
            "end": { "dateTime": "2026-12-16T21:30:00.000", "timeZone": "UTC" } } }),
        );
        assert_eq!(moved[0].event["start_utc"], "2026-12-16T21:00:00Z");
        assert_eq!(moved[0].event["end_utc"], "2026-12-16T21:30:00Z");
        assert_eq!(moved[0].made_ms, 1_000);
        assert_eq!(moved[1], other);
        // Show as, categories and privacy.
        let shown = patch_pending(
            &both,
            "patchEvent",
            &json!({ "id": "AAkALg1", "patch": {
            "showAs": "tentative", "categories": ["Red category"], "sensitivity": "private" } }),
        );
        assert_eq!(shown[0].event["show_as"], "tentative");
        assert_eq!(shown[0].event["categories"], json!(["Red category"]));
        assert_eq!(shown[0].event["sensitivity"], "private");
        // An update's form: title, place and times (with their offset).
        let updated = patch_pending(
            &both,
            "update",
            &json!({ "id": "AAkALg1", "form": {
            "subject": "Renamed", "location": "Room 12",
            "start": "2026-12-17T10:00:00-08:00", "end": "2026-12-17T10:30:00-08:00" } }),
        );
        assert_eq!(updated[0].event["subject"], "Renamed");
        assert_eq!(updated[0].event["location"], "Room 12");
        assert_eq!(updated[0].event["start_utc"], "2026-12-17T18:00:00Z");
        assert_eq!(updated[0].event["end_utc"], "2026-12-17T18:30:00Z");
        // Another event's change, or another action, changes nothing.
        assert_eq!(
            patch_pending(
                &both,
                "patchEvent",
                &json!({ "id": "g9", "patch": { "showAs": "free" } })
            ),
            both
        );
        assert_eq!(
            patch_pending(&both, "charm", &json!({ "id": "AAkALg1", "charm": "x" })),
            both
        );
    }

    #[test]
    fn only_a_cancel_or_a_remove_ends_a_made_events_wait() {
        assert!(removes_event("cancel") && removes_event("personalRemove"));
        for op in [
            "patchEvent",
            "update",
            "charm",
            "newCategory",
            "schedule",
            "respond",
        ] {
            assert!(!removes_event(op), "{op}");
        }
    }

    #[test]
    fn a_made_event_waits_until_every_views_read_has_it() {
        let made = Pending {
            event: json!({ "id": "AAMkMT1", "ical_uid": "040000-1" }),
            made_ms: 1_000,
        };
        let with = json!([{ "id": "AAMkGraph", "ical_uid": "040000-1" }]);
        let without = json!([{ "id": "g1", "ical_uid": "040000-0" }]);
        let pending = std::slice::from_ref(&made);
        // The main calendar's read has it, a window's doesn't yet: it waits.
        assert_eq!(
            still_waiting(pending, &[&with, &without], 5_000),
            vec![made.clone()]
        );
        // Every view's read has it: done.
        assert!(still_waiting(pending, &[&with, &with], 5_000).is_empty());
        // No view has it, past a minute: done too.
        assert!(still_waiting(pending, &[&without], 1_000 + PENDING_MS + 1).is_empty());
        // The main calendar alone (no windows), as before.
        assert_eq!(
            still_waiting(pending, &[&without], 5_000),
            vec![made.clone()]
        );
        assert!(still_waiting(pending, &[&with], 5_000).is_empty());
    }

    #[test]
    fn a_made_event_waits_a_minute_at_most_and_matches_by_id_without_a_uid() {
        let made = Pending {
            event: json!({ "id": "AQMk2", "subject": "New" }),
            made_ms: 0,
        };
        let (shown, keep) = merge_pending(&json!([]), std::slice::from_ref(&made), PENDING_MS + 1);
        assert_eq!(shown, json!([]));
        assert!(keep.is_empty());
        let (shown, keep) = merge_pending(&json!([{ "id": "AQMk2" }]), &[made], 10);
        assert_eq!(shown.as_array().unwrap().len(), 1);
        assert!(keep.is_empty());
    }

    #[test]
    fn from_is_taken_out_of_the_args() {
        let mut a = json!({ "_from": "win1", "id": "e" });
        assert_eq!(take_from(&mut a), "win1");
        assert_eq!(a, json!({ "id": "e" }));
        let mut b = json!({ "id": "e" });
        assert_eq!(take_from(&mut b), "");
        let mut c = json!({ "_from": 3 });
        assert_eq!(take_from(&mut c), "");
        assert_eq!(c, json!({}));
        let mut d = json!([1]);
        assert_eq!(take_from(&mut d), "");
    }

    #[test]
    fn busy_text_only_for_changes_sent() {
        // (No catalogue loaded in tests: the English.)
        assert_eq!(busy_text("respond"), "Sending your response…");
        assert_eq!(busy_text("schedule"), "Scheduling...");
        for op in ["addToMyCalendar", "update", "cancel", "forward", "propose"] {
            assert!(!busy_text(op).is_empty(), "{op}");
        }
        for op in ["detail", "availability", "findTimes", ""] {
            assert_eq!(busy_text(op), "", "{op}");
        }
        // Every action with a busy text reports its outcome too.
        for op in [
            "respond",
            "addToMyCalendar",
            "schedule",
            "update",
            "cancel",
            "forward",
            "propose",
        ] {
            assert!(changes_events(op), "{op}");
        }
    }

    #[test]
    fn reads_change_no_events() {
        for op in [
            "charm",
            "patchEvent",
            "emailReminders",
            "newCategory",
            "personalRemove",
        ] {
            assert!(changes_events(op), "{op}");
        }
        for op in [
            "detail",
            "outlookEvent",
            "findTimes",
            "availability",
            "castMeetNow",
            "",
        ] {
            assert!(!changes_events(op), "{op}");
        }
    }

    #[test]
    fn windows_json_by_key() {
        let mut m = HashMap::new();
        assert_eq!(windows_json(&m, &[], 0), "{}");
        m.insert("a".to_string(), json!([{ "subject": "x" }]));
        m.insert("b".to_string(), json!([]));
        let v: Value = serde_json::from_str(&windows_json(&m, &[], 0)).unwrap();
        assert_eq!(v, json!({ "a": [{ "subject": "x" }], "b": [] }));
        // A failed read stays an error (not an empty week), with events
        // just made or not.
        m.insert("c".to_string(), json!({ "error": "HTTP 503" }));
        let made = Pending {
            event: json!({ "id": "AAMkMT9", "subject": "New" }),
            made_ms: 0,
        };
        let v: Value =
            serde_json::from_str(&windows_json(&m, std::slice::from_ref(&made), 1)).unwrap();
        assert_eq!(v["c"], json!({ "error": "HTTP 503" }));
    }

    // A window with its events keeps them through a failed refresh; one with
    // none yet, or an error, takes the error.
    #[test]
    fn a_failed_refresh_keeps_a_windows_events() {
        assert!(keeps_events_on_failure(Some(&json!([{ "subject": "x" }]))));
        assert!(keeps_events_on_failure(Some(&json!([]))));
        assert!(!keeps_events_on_failure(None));
        assert!(!keeps_events_on_failure(Some(
            &json!({ "error": "HTTP 503" })
        )));
    }

    #[test]
    fn a_calendar_window_shows_a_made_event_until_its_read_has_it() {
        let made = Pending {
            event: json!({ "id": "AAMkMT1", "ical_uid": "040000-1", "subject": "New" }),
            made_ms: 1_000,
        };
        let mut m = HashMap::new();
        m.insert(
            "w".to_string(),
            json!([{ "id": "g1", "ical_uid": "040000-0" }]),
        );
        let v: Value =
            serde_json::from_str(&windows_json(&m, std::slice::from_ref(&made), 5_000)).unwrap();
        assert_eq!(v["w"].as_array().unwrap().len(), 2);
        assert_eq!(v["w"][1]["subject"], "New");
        // Shown only: the window's read is what it was.
        assert_eq!(m["w"].as_array().unwrap().len(), 1);
        // A window read with it (Graph's id, the same iCalUId): its copy only.
        let read = json!([{ "id": "AAMkGraph", "ical_uid": "040000-1" }]);
        m.insert("w".to_string(), read.clone());
        let v: Value =
            serde_json::from_str(&windows_json(&m, std::slice::from_ref(&made), 9_000)).unwrap();
        assert_eq!(v["w"], read);
    }

    #[test]
    fn wanted_meetings_need_a_thread() {
        let w = wanted_meetings(
            r#"[{"threadId":"t1","callId":"c1"},{"threadId":"t2"},{"callId":"c3"},{"threadId":5}]"#,
        );
        assert_eq!(
            w,
            vec![("t1".into(), "c1".into()), ("t2".into(), String::new())]
        );
        assert!(wanted_meetings("not json").is_empty());
        assert!(wanted_meetings("[]").is_empty());
    }

    #[test]
    fn attendance_loading_keeps_the_same_meetings_history() {
        let prev = json!({ "key": "t|", "reports": [{ "callId": "a" }], "report": { "x": 1 } })
            .to_string();
        let s = attendance_loading(&prev, "t|", "b");
        assert_eq!(s["reports"], json!([{ "callId": "a" }]));
        assert_eq!(s["loading"], json!(true));
        assert_eq!(s["error"], json!(""));
        assert_eq!(s["callId"], json!("b"));
        let other = attendance_loading(&prev, "u|m", "");
        assert_eq!(
            other,
            json!({ "key": "u|m", "reports": [], "loading": true, "error": "", "callId": "" })
        );
        assert_eq!(attendance_loading("", "k", "")["key"], json!("k"));
    }

    #[test]
    fn report_call_id_by_call_or_ngc_id() {
        let reports = vec![
            json!({ "callId": "new", "ngcCallId": "ngc-new" }),
            json!({ "callId": "old", "ngcCallId": "ngc-old" }),
        ];
        assert_eq!(report_call_id(&reports, ""), "new");
        assert_eq!(report_call_id(&reports, "old"), "old");
        assert_eq!(report_call_id(&reports, "ngc-old"), "old");
        assert_eq!(report_call_id(&reports, "unknown"), "unknown");
        assert_eq!(report_call_id(&[], ""), "");
    }

    #[test]
    fn attendance_done_only_for_the_shown_meeting() {
        let loading = attendance_loading("", "t|", "").to_string();
        let ok = attendance_done(
            &loading,
            "t|",
            Ok((
                vec![json!({ "callId": "c" })],
                "c".into(),
                json!({ "summary": 1 }),
            )),
        )
        .unwrap();
        assert_eq!(ok["loading"], json!(false));
        assert_eq!(ok["callId"], json!("c"));
        assert_eq!(ok["report"], json!({ "summary": 1 }));
        let failed = attendance_done(&loading, "t|", Err("Forbidden".into())).unwrap();
        assert_eq!(failed["error"], json!("Forbidden"));
        assert_eq!(failed["loading"], json!(false));
        assert!(attendance_done(&loading, "other|", Err("x".into())).is_none());
    }
}
