// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Calendar domain (docs/desktop-backend.md): the calendar's events
//! (the main view's range and calendar windows of their own), its actions
//! (respond, schedule, update, cancel, availability), live meetings and
//! their rosters, and meetings' attendance reports. QML: `calendarBackend`
//! (Main.qml).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// Calendar events for the shown range, as JSON.
        #[qproperty(QString, calendar_json)]
        /// Calendar events of the calendars in windows of their own (the
        /// app bar's Open in new window on Calendar), by window key:
        /// {key: [events]}. Each keeps its own range, apart from the main
        /// window's calendar_json (TASK-0414).
        #[qproperty(QString, calendar_windows_json)]
        /// While calendar_action_done is being delivered: the calendar that
        /// asked for that action (its args' "_from", e.g. a Calendar
        /// window's key), "" for the main window's calendar (TASK-0414).
        #[qproperty(QString, calendar_action_from)]
        /// Scheduled meetings that started (Teams' live meeting join bar):
        /// [{threadId, callId, subject, joinUrl, start, end}].
        #[qproperty(QString, live_meetings_json)]
        /// Who is in each live meeting's call while the Live meetings
        /// dialog shows them: {threadId: [{id, name}]}.
        #[qproperty(QString, live_meeting_rosters_json)]
        /// Teams' Attendance view: {key, reports: [{callId, startTimeUtc,
        /// endTimeUtc, attendeeCount}], callId, report: {summary,
        /// participants}, loading, error}.
        #[qproperty(QString, attendance_json)]
        type CalendarBackend = super::CalendarRust;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// Watch the calls of these live meetings ([{threadId, callId}];
        /// [] stops), as Teams' Live meetings dialog does, for their people.
        #[qinvokable]
        fn watch_live_meetings(self: Pin<&mut CalendarBackend>, meetings_json: &QString);
        /// Teams' Attendance view: the meeting's reports (history) and one
        /// report into attendance_json (`call_id` empty: the newest).
        /// `message` is a channel meeting's post id, else empty.
        #[qinvokable]
        fn load_attendance(
            self: Pin<&mut CalendarBackend>,
            thread: &QString,
            organizer: &QString,
            message: &QString,
            call_id: &QString,
        );
        /// Teams' Download in the Attendance view: save the report file
        /// (the service's name) to Downloads.
        #[qinvokable]
        fn download_attendance_report(
            self: Pin<&mut CalendarBackend>,
            thread: &QString,
            organizer: &QString,
            call_id: &QString,
        );
        /// Load calendar events between two UTC instants (ISO 8601).
        #[qinvokable]
        fn load_calendar(self: Pin<&mut CalendarBackend>, start_utc: &QString, end_utc: &QString);
        /// Load a calendar window's events between two UTC instants into
        /// calendar_windows_json under `key`; it stays the window's range
        /// (refreshed after scheduling) until close_calendar_window.
        #[qinvokable]
        fn load_calendar_window(
            self: Pin<&mut CalendarBackend>,
            key: &QString,
            start_utc: &QString,
            end_utc: &QString,
        );
        /// A calendar window closed: its range and events go.
        #[qinvokable]
        fn close_calendar_window(self: Pin<&mut CalendarBackend>, key: &QString);
        /// The event form's words for a series' kept repeat (TASK-1065):
        /// {read, recurrence, marks: [interval set, range set, start set],
        /// start} to Teams' sentence for the rule a save sends ("" for none).
        #[qinvokable]
        fn kept_repeat_text(self: &CalendarBackend, args_json: &QString) -> QString;
        /// The calendar's actions, as Teams' calendar does them (src/api/calendar.rs):
        /// "detail" {id}, "respond" {id, response, send, note}, "schedule"
        /// {form}, "update" {id, form}, "cancel" {event, teamId, note, scope},
        /// "availability" {people: [[mail, name]], start, end}. The answer
        /// comes back in calendar_action_done.
        #[qinvokable]
        fn calendar_action(self: Pin<&mut CalendarBackend>, op: &QString, args_json: &QString);
        /// A calendar_action finished: its op, its result (JSON) and an error.
        #[qsignal]
        fn calendar_action_done(
            self: Pin<&mut CalendarBackend>,
            op: QString,
            result: QString,
            error: QString,
        );
    }

    impl cxx_qt::Threading for CalendarBackend {}
    impl cxx_qt::Constructor<()> for CalendarBackend {}
}

use super::*;

domain::domain_slot!(CALENDAR, qobject::CalendarBackend);

/// The main calendar's events (calendar_json), for code outside the domain
/// on the Qt thread; "" when there's no Calendar object.
pub(crate) fn events_json() -> String {
    CALENDAR
        .with(|c| c.calendar_json().to_string())
        .unwrap_or_default()
}

/// The started meetings shown in the join bar (live_meetings_json).
pub(crate) fn live_meetings_json() -> String {
    CALENDAR
        .with(|c| c.live_meetings_json().to_string())
        .unwrap_or_default()
}

/// The clock in ms, for how long a made event has waited (TASK-0768).
fn now_ms() -> u64 {
    u64::try_from(teams_cli::clock::now_ms()).unwrap_or_default()
}

/// Load the shown calendars again (after a change made elsewhere).
pub(crate) fn refresh() {
    CALENDAR.with(|c| c.refresh_calendar());
}

/// An event deleted outside the calendar's own actions (an appointment's
/// Delete goes through the backend's deleteEvent): a made event still
/// waiting for a read is forgotten too, so the next read can't bring it
/// back (TASK-0768).
pub(crate) fn forget_created(id: &str) {
    let args = serde_json::json!({ "id": id });
    CALENDAR.with(|mut c| {
        let keep = calendar_logic::forget_pending(&c.rust().pending_created, &args);
        if keep != c.rust().pending_created {
            c.as_mut().rust_mut().pending_created = keep;
            c.as_mut().show_pending();
        }
    });
}

#[derive(Default)]
pub struct CalendarRust {
    calendar_json: QString,
    calendar_windows_json: QString,
    calendar_action_from: QString,
    live_meetings_json: QString,
    live_meeting_rosters_json: QString,
    attendance_json: QString,
    /// The calendar range last shown (UTC start, end), for refreshing.
    calendar_range: Option<(String, String)>,
    /// Events you just made, shown until a read has them (TASK-0768), and
    /// the last read of the range on view, which only a read changes.
    pending_created: Vec<calendar_logic::Pending>,
    last_read: Option<serde_json::Value>,
    /// The calendar windows' ranges by window key, and their events.
    calendar_window_ranges: HashMap<String, (String, String)>,
    calendar_window_events: HashMap<String, serde_json::Value>,
}

impl Drop for CalendarRust {
    fn drop(&mut self) {
        CALENDAR.unregister();
    }
}

impl cxx_qt::Constructor<()> for qobject::CalendarBackend {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> CalendarRust {
        CalendarRust::default()
    }

    fn initialize(self: Pin<&mut Self>, _: ()) {
        watch_calendar_pushes(self.qt_thread());
        CALENDAR.register(self);
    }
}

/// How long a burst of calendar pushes is gathered before one reload (an
/// update and its series' occurrences come within a few hundred ms).
const PUSH_SETTLE: std::time::Duration = std::time::Duration::from_millis(300);

/// Live sync, as Teams' calendar: a change made anywhere (Outlook, another
/// device, an invitation or its cancellation) reaches the Trouter socket as
/// a `tpsUpdate/calendar` push, and the ranges shown load again, so the
/// open calendar follows without a range change (measured 2026-12-09:
/// Teams showed a Graph-created event 2.4 s after it was saved; the push
/// comes about 1.5 s after).
fn watch_calendar_pushes(qt: cxx_qt::CxxQtThread<qobject::CalendarBackend>) {
    let mut events = teams_cli::event_hub::subscribe();
    runtime().spawn(async move {
        use teams_cli::event_hub::EventKind;
        use tokio::sync::broadcast::error::RecvError;
        loop {
            match events.recv().await {
                Ok(ev) if ev.kind == EventKind::Calendar => {
                    // Gather the burst, then reload once.
                    let until = tokio::time::Instant::now() + PUSH_SETTLE;
                    while let Ok(Ok(_)) = tokio::time::timeout_at(until, events.recv()).await {}
                    tracing::info!("calendar changed elsewhere: reloading the ranges shown");
                    // (Also told to the calendars, as an action done: the
                    // other calendars they show are read again too, which
                    // refresh_calendar's own calendar may not change.)
                    let queued = qt.queue(|mut this| {
                        this.as_mut().refresh_calendar();
                        this.as_mut().calendar_action_done(
                            QString::from("pushed"),
                            QString::from("{}"),
                            QString::default(),
                        );
                    });
                    if queued.is_err() {
                        return;
                    }
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}

impl qobject::CalendarBackend {
    pub fn watch_live_meetings(self: Pin<&mut Self>, meetings_json: &QString) {
        let wanted = calendar_logic::wanted_meetings(&meetings_json.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut map = watched_meetings().lock().await;
            // Leave the calls no longer shown.
            let gone: Vec<String> = map
                .keys()
                .filter(|t| !wanted.iter().any(|(w, _)| w == *t))
                .cloned()
                .collect();
            for t in gone {
                if let Some(sub) = map.remove(&t) {
                    sub.leave().await;
                }
            }
            if let Ok(client) = TeamsClient::new().await {
                for (thread, call_id) in &wanted {
                    if map.contains_key(thread) {
                        continue;
                    }
                    // The call's conversation, from the meeting chat's
                    // liveness entry (as the chat header's live roster).
                    let live = match api::thread_live_call(&client, thread).await {
                        Ok(Some(l)) => l,
                        Ok(None) => continue,
                        Err(e) => {
                            tracing::warn!("live meeting call: {}", short_error(&e));
                            continue;
                        }
                    };
                    let id = if live.call_id.is_empty() {
                        call_id.clone()
                    } else {
                        live.call_id.clone()
                    };
                    match teams_cli::calling::live_roster::LiveRoster::subscribe_tagged(
                        thread,
                        &live.conversation_url,
                        &id,
                    )
                    .await
                    {
                        Ok(sub) => {
                            tracing::info!(
                                people = sub.roster.len(),
                                "watching a live meeting's call"
                            );
                            map.insert(thread.clone(), sub);
                        }
                        Err(e) => tracing::warn!("live meeting roster: {}", short_error(&e)),
                    }
                }
            }
            let out = meeting_rosters_json(&map);
            let _ = qt.queue(move |mut this| {
                let shown = QString::from(meeting_rosters_shown(&out).as_str());
                // identity_mask: meeting_rosters_shown masks them
                this.as_mut().set_live_meeting_rosters_json(shown);
            });
        });
    }

    pub fn load_attendance(
        mut self: Pin<&mut Self>,
        thread: &QString,
        organizer: &QString,
        message: &QString,
        call_id: &QString,
    ) {
        let (thread, organizer, message, call) = (
            thread.to_string(),
            organizer.to_string(),
            message.to_string(),
            call_id.to_string(),
        );
        let key = format!("{thread}|{message}");
        // Keep the history while another report loads.
        let state = calendar_logic::attendance_loading(
            &self.rust().attendance_json.to_string(),
            &key,
            &call,
        );
        self.as_mut()
            .set_attendance_json(QString::from(state.to_string().as_str()));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let message = (!message.is_empty()).then_some(message);
            let result = async {
                let client = TeamsClient::new().await?;
                let reports =
                    api::attendance::history(&client, &thread, &organizer, message.as_deref())
                        .await?;
                // A chat's call-ended message names the call by its
                // ngcCallId; the reports go by their own callId.
                let call = calendar_logic::report_call_id(&reports, &call);
                let report = if call.is_empty() {
                    serde_json::Value::Null
                } else {
                    api::attendance::report(&client, &thread, &call, &organizer, message.as_deref())
                        .await?
                };
                anyhow::Ok((reports, call, report))
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let result = result.map_err(|e| {
                    tracing::warn!("attendance: {}", short_error(&e));
                    short_error(&e)
                });
                let Some(state) = calendar_logic::attendance_done(
                    &this.rust().attendance_json.to_string(),
                    &key,
                    result,
                ) else {
                    return;
                };
                this.as_mut()
                    .set_attendance_json(QString::from(state.to_string().as_str()));
            });
        });
    }

    pub fn download_attendance_report(
        self: Pin<&mut Self>,
        thread: &QString,
        organizer: &QString,
        call_id: &QString,
    ) {
        let Some(dir) = download_dir() else { return };
        let (thread, organizer, call) = (
            thread.to_string(),
            organizer.to_string(),
            call_id.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let (name, bytes) =
                    api::attendance::file(&client, &thread, &call, &organizer).await?;
                let name = name.unwrap_or_else(|| "Attendance report.csv".to_string());
                api::files::save_unique(&dir, &name, &bytes)
            }
            .await;
            let msg = match result {
                Ok(_) => {
                    tracing::info!("attendance report saved");
                    file_downloaded(true)
                }
                Err(e) => {
                    tracing::warn!("attendance report: {}", short_error(&e));
                    teams_cli::i18n::tr_id("The file didn't download.", "calling:k7tmqi8qv")
                }
            };
            let _ = qt.queue(move |_| set_status(&msg));
        });
    }

    /// A new event shown at once, as Teams shows it (TASK-0768): what the
    /// create call answered goes into the calendar until a read has it (a
    /// minute at most). (With no range on view yet, the view's first read
    /// takes it.) False when the answer has no event to show (a range read
    /// is then the caller's).
    pub(super) fn show_created(
        mut self: Pin<&mut Self>,
        answer: &str,
        form: &serde_json::Value,
    ) -> bool {
        let answer: serde_json::Value = serde_json::from_str(answer).unwrap_or_default();
        let form: api::calendar::MeetingForm =
            serde_json::from_value(form.clone()).unwrap_or_default();
        let Some(event) = api::calendar::created_event(&answer, &form) else {
            return false;
        };
        let now = now_ms();
        self.as_mut()
            .rust_mut()
            .pending_created
            .push(calendar_logic::Pending {
                event: serde_json::to_value(&event).unwrap_or_default(),
                made_ms: now,
            });
        self.as_mut().show_pending();
        // The calendar's live sync (TASK-0636) reads the range again when
        // the server says the calendar changed; only if no read has the
        // event 30 s on, one more read.
        let qt = self.qt_thread();
        runtime().spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            let _ = qt.queue(|mut this| {
                if !this.rust().pending_created.is_empty() {
                    this.as_mut().refresh_calendar();
                }
            });
        });
        true
    }

    /// The last read with the events still waiting for one (not what the
    /// calendar shows, which holds them already: a second create mustn't
    /// take the first's copy for a read of it).
    fn show_pending(mut self: Pin<&mut Self>) {
        let read = self.rust().last_read.clone().unwrap_or_else(|| json!([]));
        let (shown, _) =
            calendar_logic::merge_pending(&read, &self.rust().pending_created, now_ms());
        self.as_mut().keep_waiting();
        self.as_mut()
            .set_calendar_json(QString::from(shown.to_string().as_str()));
        // (Detached calendar windows show it too.)
        if !self.rust().calendar_window_events.is_empty() {
            self.as_mut().publish_calendar_windows();
        }
    }

    /// The events just made that some view's read (the main calendar's or a
    /// Calendar window's) doesn't have yet: each view's reads are its own,
    /// so one view's read ends no other's wait (a minute at most).
    fn keep_waiting(mut self: Pin<&mut Self>) {
        let keep = {
            let r = self.rust();
            let main = r.last_read.clone().unwrap_or_else(|| json!([]));
            let reads: Vec<&serde_json::Value> = std::iter::once(&main)
                .chain(r.calendar_window_events.values())
                .collect();
            calendar_logic::still_waiting(&r.pending_created, &reads, now_ms())
        };
        self.as_mut().rust_mut().pending_created = keep;
    }

    /// Reload the calendar range last shown (after scheduling something),
    /// and each calendar window's.
    pub(super) fn refresh_calendar(mut self: Pin<&mut Self>) {
        if let Some((a, b)) = self.rust().calendar_range.clone() {
            self.as_mut()
                .load_calendar(&QString::from(a.as_str()), &QString::from(b.as_str()));
        }
        let windows: Vec<(String, (String, String))> = self
            .rust()
            .calendar_window_ranges
            .iter()
            .map(|(k, r)| (k.clone(), r.clone()))
            .collect();
        for (key, (a, b)) in windows {
            self.as_mut().load_calendar_window(
                &QString::from(key.as_str()),
                &QString::from(a.as_str()),
                &QString::from(b.as_str()),
            );
        }
    }

    pub fn load_calendar_window(
        mut self: Pin<&mut Self>,
        key: &QString,
        start_utc: &QString,
        end_utc: &QString,
    ) {
        let (key, start, end) = (key.to_string(), start_utc.to_string(), end_utc.to_string());
        if key.is_empty() {
            return;
        }
        let range = (start.clone(), end.clone());
        self.as_mut()
            .rust_mut()
            .calendar_window_ranges
            .insert(key.clone(), range.clone());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::calendar::calendar_view(&client, &start, &end).await
            }
            .await;
            match result {
                Ok(events) => {
                    tracing::info!(events = events.len(), %start, %end, "calendar window loaded");
                    let events = serde_json::to_value(&events).unwrap_or_default();
                    let _ = qt.queue(move |mut this| {
                        // A range shown since in that window wins, and a
                        // closed window takes nothing.
                        if this.rust().calendar_window_ranges.get(&key) != Some(&range) {
                            return;
                        }
                        this.as_mut()
                            .rust_mut()
                            .calendar_window_events
                            .insert(key, events);
                        this.as_mut().keep_waiting();
                        this.as_mut().publish_calendar_windows();
                    });
                }
                Err(e) => {
                    tracing::warn!("calendar window failed: {}", short_error(&e));
                    // (Its answer all the same, {error}, so what waits on
                    // it (Activity's meeting lookup) can say so; a window
                    // that has its events already keeps them through a
                    // failed refresh: the next one brings them up to date.)
                    let error = short_error(&e);
                    let _ = qt.queue(move |mut this| {
                        if this.rust().calendar_window_ranges.get(&key) != Some(&range) {
                            return;
                        }
                        if calendar_logic::keeps_events_on_failure(
                            this.rust().calendar_window_events.get(&key),
                        ) {
                            return;
                        }
                        this.as_mut()
                            .rust_mut()
                            .calendar_window_events
                            .insert(key, json!({ "error": error }));
                        this.as_mut().publish_calendar_windows();
                    });
                }
            }
        });
    }

    pub fn kept_repeat_text(&self, args_json: &QString) -> QString {
        QString::from(calendar_logic::kept_repeat_text(
            &args_json.to_string(),
            &teams_cli::clock::local_zone(),
        ))
    }

    pub fn close_calendar_window(mut self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.as_mut().rust_mut().calendar_window_ranges.remove(&key);
        if self
            .as_mut()
            .rust_mut()
            .calendar_window_events
            .remove(&key)
            .is_some()
        {
            self.as_mut().publish_calendar_windows();
        }
    }

    pub(super) fn publish_calendar_windows(mut self: Pin<&mut Self>) {
        let text = calendar_logic::windows_json(
            &self.rust().calendar_window_events,
            &self.rust().pending_created,
            now_ms(),
        );
        self.as_mut()
            .set_calendar_windows_json(QString::from(text.as_str()));
    }

    pub fn load_calendar(mut self: Pin<&mut Self>, start_utc: &QString, end_utc: &QString) {
        let (start, end) = (start_utc.to_string(), end_utc.to_string());
        self.as_mut().rust_mut().calendar_range = Some((start.clone(), end.clone()));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::calendar::calendar_view(&client, &start, &end).await
            }
            .await;
            match result {
                Ok(events) => {
                    tracing::info!(events = events.len(), %start, %end, "calendar loaded");
                    let text = serde_json::to_string(&events).unwrap_or_else(|_| "[]".into());
                    let range = (start.clone(), end.clone());
                    let _ = qt.queue(move |mut this| {
                        // A range shown since (switching views) wins over this one.
                        if this.rust().calendar_range.as_ref() != Some(&range) {
                            return;
                        }
                        // (With the events you just made that it doesn't
                        // have yet, TASK-0768.)
                        let read: serde_json::Value =
                            serde_json::from_str(&text).unwrap_or_else(|_| json!([]));
                        this.as_mut().rust_mut().last_read = Some(read.clone());
                        let (shown, _) = calendar_logic::merge_pending(
                            &read,
                            &this.rust().pending_created,
                            now_ms(),
                        );
                        this.as_mut().keep_waiting();
                        this.as_mut()
                            .set_calendar_json(QString::from(shown.to_string().as_str()))
                    });
                }
                Err(e) => tracing::warn!("calendar failed: {}", short_error(&e)),
            }
        });
    }

    pub fn calendar_action(self: Pin<&mut Self>, op: &QString, args_json: &QString) {
        let op = op.to_string();
        let mut args: serde_json::Value =
            serde_json::from_str(&args_json.to_string()).unwrap_or(json!({}));
        // Which calendar asked (a Calendar window's key; none for the main
        // window's): taken out of the args, named again with the answer.
        let from = calendar_logic::take_from(&mut args);
        let me = with_core(|b| api::calendar::Me {
            name: b.rust().user_name.to_string(),
            mail: b.rust().user_mail.to_string(),
            mri: b.rust().my_mri.clone().unwrap_or_default(),
        })
        .unwrap_or_default();
        let busy = calendar_logic::busy_text(&op);
        if !busy.is_empty() {
            set_status(&busy);
        }
        let qt = self.qt_thread();
        let op2 = op.clone();
        // (For what the calendar shows after it: a new event's form, and
        // the event a change names, TASK-0768.)
        let made_form = args["form"].clone();
        let change_args = args.clone();
        runtime().spawn(async move {
            let s = |k: &str| args[k].as_str().unwrap_or_default().to_string();
            let result: anyhow::Result<serde_json::Value> = async {
                let client = TeamsClient::new().await?;
                match op.as_str() {
                    "detail" => api::calendar::event_detail(&client, &s("calendar"), &s("id")).await,
                    // A channel meeting: is it in your calendar? {ical, start, end}.
                    // A team calendar's meeting into yours: {group, id}.
                    "addToMyCalendar" => api::channel_meetings::add_to_my_calendar(&client, &s("group"), &s("id")).await.map(|_| json!({ "id": s("id") })),
                    // Outlook's event form: what it reads of the event
                    // beyond Graph, its time suggestions, and what it saves
                    // at once (email reminders, a new category,
                    // attachments).
                    // The test harness's checks of Outlook's start-up
                    // (TASK-0809): its language and time zone post on its
                    // own, and the mailbox's settings. Test builds only.
                    #[cfg(feature = "test-harness")]
                    "outlookLanguage" => api::calendar::save_outlook_language_and_time_zone().await,
                    #[cfg(feature = "test-harness")]
                    "mailboxSettings" => api::calendar::mailbox_settings_for_test(&client).await,
                    "outlookEvent" => {
                        let mut v = api::event_form::outlook_event(&s("id")).await?;
                        v["id"] = s("id").into();
                        Ok(v)
                    }
                    "findTimes" => {
                        let mut v = api::event_form::find_meeting_times(&args).await?;
                        v["key"] = args["key"].clone();
                        Ok(v)
                    }
                    "emailReminders" => {
                        let list = args["reminders"].as_array().cloned().unwrap_or_default();
                        let field = api::event_form::set_field("InboxReminders", api::event_form::inbox_reminders(&list));
                        api::event_form::save_now(&s("id"), vec![field]).await?;
                        Ok(json!({}))
                    }
                    "newCategory" => {
                        api::event_form::add_master_category(&s("name"), args["color"].as_i64().unwrap_or(-1)).await?;
                        let cats = args["categories"].clone();
                        api::event_form::save_now(&s("id"), vec![api::event_form::set_field("Categories", cats)]).await?;
                        Ok(json!({ "name": s("name") }))
                    }
                    "attachFile" => {
                        let path = s("path");
                        // (QML hands a local path, decoded.)
                        let path = crate::link_gate::file_url_to_path(&path);
                        api::event_form::attach_file(&s("id"), &path).await
                    }
                    "deleteAttachment" => {
                        api::event_form::delete_attachment(&s("id"), &s("attachmentId")).await?;
                        Ok(json!({ "attachmentId": s("attachmentId") }))
                    }
                    // A personal account's New meeting ▸ Meeting options
                    // (Teams for personal use): the meeting is made when
                    // they first open (`meeting`, the scheduling service's
                    // answer, comes back for Save to book), then its options
                    // are read or saved by its ID.
                    "personalMeetingOptions" | "setPersonalMeetingOptions" => {
                        let meeting = match args.get("meeting").filter(|m| m.is_object()) {
                            Some(m) => m.clone(),
                            None => api::calendar::personal_meeting_create(&client).await?,
                        };
                        let link = meeting.pointer("/links/join").and_then(|j| j.as_str()).unwrap_or_default();
                        let id = api::meeting_options::personal_meeting_id(link)
                            .ok_or_else(|| anyhow::anyhow!("Not a personal meeting"))?;
                        let o = if op == "setPersonalMeetingOptions" {
                            let changes: Vec<(String, serde_json::Value)> = args["changes"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
                            let c: Vec<(&str, serde_json::Value)> = changes.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
                            api::meeting_options::personal_set(&client, &id, &c).await?
                        } else {
                            api::meeting_options::personal_get(&client, &id).await?
                        };
                        // (`draft`: the form's, so a later draft ignores this answer.)
                        Ok(json!({ "meeting": meeting, "options": o.options, "translations": o.translations, "draft": args["draft"] }))
                    }
                    // The Teams meeting row's Options (the meeting's
                    // options dialog) and Facilitator's Turn on, for the
                    // event's meeting (its join link).
                    "eventOptions" | "setEventOptions" | "eventFacilitator" => {
                        let link = outgoing::MeetingLink::parse(&s("joinUrl"))
                            .filter(|l| l.tenant_id.is_some() && l.organizer_id.is_some())
                            .ok_or_else(|| anyhow::anyhow!("Not a Teams meeting"))?;
                        let (tenant, organizer) = (link.tenant_id.clone().unwrap_or_default(), link.organizer_id.clone().unwrap_or_default());
                        if op == "eventFacilitator" {
                            let on = api::meeting_options::set_facilitator(&client, &tenant, &organizer, &link.thread_id, &link.message_id, args["on"].as_bool().unwrap_or(true)).await?;
                            return Ok(json!({ "facilitator": on, "joinUrl": s("joinUrl") }));
                        }
                        let o = if op == "setEventOptions" {
                            let changes: Vec<(String, serde_json::Value)> = args["changes"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
                            let c: Vec<(&str, serde_json::Value)> = changes.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
                            api::meeting_options::set(&client, &tenant, &organizer, &link.thread_id, &link.message_id, &c).await?
                        } else {
                            api::meeting_options::get(&client, &tenant, &organizer, &link.thread_id, &link.message_id).await?
                        };
                        let (people, organizer_person) = picker_people(&o, &tenant, &organizer).await;
                        let facilitator = o.options.iter().find(|x| x["name"] == "IsGroupCopilotEnabled").and_then(|x| x["currentValue"].as_bool());
                        Ok(json!({
                            "options": o.options, "invitees": o.invitees, "people": people, "organizer": organizer_person,
                            "tenantId": tenant, "translations": o.translations, "facilitator": facilitator, "joinUrl": s("joinUrl"),
                        }))
                    }
                    // Attach ▸ OneDrive (Share link) and Upload and share:
                    // the file's link for the body.
                    "shareLink" => {
                        let url = api::event_form::share_link(&client, &s("driveId"), &s("itemId")).await?;
                        Ok(json!({ "url": url, "name": s("name"), "icon": api::event_form::file_type_icon(&s("name")) }))
                    }
                    "uploadShare" => {
                        let path = s("path");
                        let mut v = api::event_form::upload_and_share(&client, &crate::link_gate::file_url_to_path(&path), &s("folderId")).await?;
                        v["icon"] = api::event_form::file_type_icon(v["name"].as_str().unwrap_or_default()).into();
                        Ok(v)
                    }
                    // "Upload to" ▸ Change location: a folder's folders, and
                    // Create new folder.
                    "driveFolders" => api::event_form::drive_folders(&client, &s("folderId")).await,
                    "createFolder" => api::event_form::create_drive_folder(&client, &s("parentId"), &s("name")).await,
                    // The body's Editor button: Microsoft Editor Settings,
                    // kept in your Outlook options as Outlook keeps them.
                    "editorOptions" => api::event_form::editor_options().await,
                    "setEditorOptions" => api::event_form::set_editor_options(&args["options"]).await,
                    // The Graphics pane's Stock images and Stickers, and a
                    // picked one's local copy.
                    "graphics" => {
                        let mut v = api::event_form::graphics(&s("pivot"), &s("search"), args["top"].as_u64().unwrap_or(30) as u32, &s("category")).await?;
                        v["key"] = args["key"].clone();
                        Ok(v)
                    }
                    "graphicsThemes" => api::event_form::graphics_themes(&s("kind")).await,
                    "graphicsFile" => {
                        let path = api::event_form::graphics_file(&s("url")).await?;
                        let sticker = args["sticker"].as_bool().unwrap_or(false);
                        let (data, width, height) = tokio::task::spawn_blocking({
                            let path = path.clone();
                            move || graphics_data_uri(&path, sticker)
                        })
                        .await??;
                        Ok(json!({ "path": path.display().to_string(), "url": s("url"), "alt": s("alt"), "dataUri": data, "width": width, "height": height, "sticker": sticker }))
                    }
                    // An attachment's Preview (opened) and Download (saved
                    // in Downloads).
                    "attachmentFile" => {
                        let download = args["download"].as_bool().unwrap_or(false);
                        // Preview opens it in the desktop's app for it only
                        // under chat files' rules (Office files) or for a
                        // viewer's kind (PDF, pictures, text); anything else
                        // (a program, a script, a page) is only downloaded.
                        if !download && !crate::link_gate::previewable_locally(&s("name")) {
                            anyhow::bail!(tr("This file can't be previewed. Download it to open it."));
                        }
                        let bytes = api::event_form::attachment_bytes(&client, &s("id"), &s("attachmentId")).await?;
                        let dir = if download {
                            download_dir().ok_or_else(|| anyhow::anyhow!("No Downloads folder"))?
                        } else {
                            // Opened in its app: kept in OST's cache, one of the
                            // folders open_local_path opens.
                            // (This profile's own folder, gone at sign-out:
                            // TASK-0996.)
                            teams_cli::private_fs::account_dir("attachments")?
                        };
                        let path = teams_cli::api::files::save_unique(&dir, &s("name"), &bytes)?;
                        // (Opened in its app: what OST wrote is recorded, so
                        // one saved there since is kept at sign-out:
                        // TASK-0998.)
                        if !download && let Some(n) = path.file_name().and_then(|n| n.to_str()) {
                            teams_cli::api::drive::record_copy(&dir, n);
                        }
                        Ok(json!({ "path": path.display().to_string(), "download": download }))
                    }
                    // Tracking's Download as CSV (Outlook's event form): the
                    // rows as a CSV file in Downloads.
                    "saveCsv" => {
                        let rows: Vec<Vec<String>> = serde_json::from_value(args["rows"].clone()).unwrap_or_default();
                        let csv = rows
                            .iter()
                            .map(|r| r.iter().map(|c| format!("\"{}\"", c.replace('"', "\"\""))).collect::<Vec<_>>().join(","))
                            .collect::<Vec<_>>()
                            .join("\r\n");
                        let dir = download_dir().ok_or_else(|| anyhow::anyhow!("No Downloads folder"))?;
                        let path = teams_cli::api::files::save_unique(&dir, &s("name"), csv.as_bytes())?;
                        Ok(json!({ "path": path.display().to_string() }))
                    }
                    // Teams' calendar settings: Time scale, the day count,
                    // the Filter menu, Saved views, categories.
                    "prefs" => api::calendar::calendar_prefs(&client).await,
                    // The day headers' work plan (TASK-0643): the range's
                    // segments, and one day's location.
                    "workPlan" => Ok(json!({ "segments": api::calendar::work_plan(&me.mail, &s("start"), &s("end")).await?, "start": s("start") })),
                    // The work plan's Set out of office (a TimeOff day).
                    "setTimeOff" => {
                        api::calendar::set_time_off(&me.mail, &s("start"), &s("end"), &s("zone"), &s("subject")).await?;
                        Ok(json!({ "start": s("rangeStart") }))
                    }
                    // The work plan card's colleagues planned in the office,
                    // with their names and ids for the avatars.
                    // (Today: who's in the office now, by their presence;
                    // other days: their plans.)
                    "officeColleagues" => {
                        if args["today"].as_bool() == Some(true) {
                            let people = api::calendar::office_colleagues_now(&client, &me.mail, &s("start"), &s("zone")).await?;
                            return Ok(json!({ "people": people, "start": s("start") }));
                        }
                        let addrs = api::calendar::office_colleagues(&me.mail, &me.mail, &s("start"), &s("end"), &s("zone")).await?;
                        Ok(json!({ "people": api::calendar::colleague_people(&client, &addrs).await, "start": s("start") }))
                    }
                    // Your recurring plan: whether the day button sets one
                    // up first ("Which days do you usually go to the
                    // office?"), and its days for "Add more locations".
                    "recurringPlan" => {
                        let days = api::calendar::recurring_work_plan(&me.mail).await?;
                        Ok(json!({ "setup": api::calendar::plan_needs_setup(&days), "days": days }))
                    }
                    // The set-up's Set plan / Confirm: each day Office or
                    // Remote ({kinds: {Monday: "Office", …}}).
                    "setRecurringPlan" => {
                        let days = api::calendar::recurring_work_plan(&me.mail).await?;
                        api::calendar::set_recurring_plan(&me.mail, &days, &args["kinds"]).await?;
                        Ok(json!({ "start": s("rangeStart") }))
                    }
                    "setWorkLocation" => {
                        api::calendar::set_work_location(&me.mail, &args["segment"], &s("type")).await?;
                        Ok(json!({ "start": s("start") }))
                    }
                    // The day headers' weather (Calendar settings ▸ Weather).
                    "weather" => Ok(json!({ "weather": api::calendar::weather(&args["weather"]).await? })),
                    // Your other calendars (the pane's My calendars and
                    // Groups) and their events, for Split view.
                    "calendars" => {
                        let (calendars, groups) = api::calendar::calendars_and_groups(&client).await?;
                        Ok(json!({ "calendars": calendars, "groups": groups }))
                    }
                    // A calendar group's More options (the pane).
                    "createGroup" | "renameGroup" | "deleteGroup" | "moveGroup" | "arrangeGroup" => {
                        api::calendar::calendar_group_action(op.as_str(), &args).await
                    }
                    // The mini month's chevron: one or two months (roaming).
                    "setMiniMonths" => {
                        api::calendar::set_mini_month_count(args["count"].as_u64().unwrap_or(1).min(2) as u8).await?;
                        Ok(json!({}))
                    }
                    // The tile's menu: Charm, Show as, Categorize, Private.
                    "charm" => {
                        api::calendar::set_charm(&s("id"), args["charm"].as_i64().unwrap_or(0)).await?;
                        Ok(json!({}))
                    }
                    "patchEvent" => {
                        api::calendar::patch_event(&client, &s("id"), &args["patch"]).await?;
                        Ok(json!({}))
                    }
                    "calendarEvents" => {
                        let mut all = Vec::new();
                        for c in args["calendars"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
                            match api::calendar::calendar_view_of(&client, c, &s("start"), &s("end")).await {
                                Ok(mut e) => all.append(&mut e),
                                Err(e) => tracing::warn!("calendar view: {}", short_error(&e)),
                            }
                        }
                        Ok(json!({ "events": all, "start": s("start") }))
                    }
                    "setFilters" => {
                        api::calendar::set_calendar_filters(&args["filters"]).await?;
                        Ok(json!({}))
                    }
                    "setSurface" => {
                        api::calendar::set_surface_options(&args).await?;
                        Ok(json!({}))
                    }
                    "saveView" => Ok(json!({ "view": api::calendar::save_calendar_view(&args["view"]).await? })),
                    "deleteView" => {
                        api::calendar::delete_calendar_view(&s("id")).await?;
                        Ok(json!({ "id": s("id") }))
                    }
                    // Tentative / Decline and propose new time.
                    "propose" => {
                        let target: api::calendar::RsvpTarget = serde_json::from_value(args["event"].clone()).unwrap_or_default();
                        api::calendar::propose_new_time(&client, &target, &s("response"), &s("start"), &s("end"), args["send"].as_bool().unwrap_or(true), &s("note")).await?;
                        Ok(json!({}))
                    }
                    // "start": Start meeting (joined now) rather than Get a
                    // link to share; the answer says which.
                    "meetNow" => {
                        let start = args["start"].as_bool().unwrap_or(true);
                        let link = api::calendar::meet_now(&client, &s("subject")).await?;
                        update_instant_meeting(link.clone(), s("subject"), start);
                        Ok(json!({ "joinUrl": link, "subject": s("subject"), "start": start }))
                    }
                    // Start meeting after Get a link to share: that meeting,
                    // not a new one (Teams' useStartInstantMeetingFromLink,
                    // TASK-0976). Its chat gets its start time, as a Meet now
                    // started at once does.
                    "meetNowStart" => {
                        let link = s("joinUrl");
                        if api::calendar::meeting_thread_of(&link).is_none() {
                            anyhow::bail!("Not a meeting link");
                        }
                        update_instant_meeting(link.clone(), s("subject"), true);
                        Ok(json!({ "joinUrl": link, "subject": s("subject"), "start": true }))
                    }
                    // Meet ▸ Create a meeting link (Teams for personal use):
                    // a Meet now to share, its chat named.
                    "meetLink" => {
                        let link = api::calendar::meet_now(&client, &s("subject")).await?;
                        update_instant_meeting(link.clone(), s("subject"), false);
                        Ok(json!({ "joinUrl": link, "subject": s("subject") }))
                    }
                    // Meet ▸ Meeting links (Teams for personal use): your
                    // Meet now chats with their links.
                    "meetingLinks" => {
                        let threads: Vec<String> = args["threads"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|t| t.as_str().map(str::to_string))
                            .collect();
                        let links = api::calendar::meeting_links(&client, &threads).await?;
                        Ok(json!({ "links": links }))
                    }
                    // Cast's meetings step: your Teams meetings from an hour
                    // ago to an hour ahead (Teams' cast wizard).
                    "castMeetings" => {
                        let now = jiff::Timestamp::now();
                        let from = teams_cli::clock::iso_secs(now - jiff::SignedDuration::from_mins(60));
                        let to = teams_cli::clock::iso_secs(now + jiff::SignedDuration::from_mins(60));
                        let events = api::calendar::calendar_view(&client, &from, &to).await?;
                        let list: Vec<serde_json::Value> = api::calendar::cast_meetings(&events, now)
                            .into_iter()
                            .map(|e| json!({ "subject": e.subject, "start": e.start_utc, "end": e.end_utc, "allDay": e.is_all_day, "joinUrl": e.join_url }))
                            .collect();
                        Ok(json!({ "meetings": list }))
                    }
                    // Cast's "Just cast": an instant meeting (Teams'
                    // createAndGetInstantMeetingEventJoinInfo, a Meet now).
                    "castMeetNow" => {
                        let link = api::calendar::meet_now(&client, &s("subject")).await?;
                        update_instant_meeting(link.clone(), s("subject"), true);
                        Ok(json!({ "joinUrl": link, "subject": s("subject") }))
                    }
                    // As Teams: the calling service finds the meeting from
                    // its ID and passcode (meetingData); then its join link.
                    "joinById" => {
                        let (link, subject) = teams_cli::calling::outgoing::resolve_meeting_id(&s("meetingId"), &s("passcode"))
                            .await
                            .map_err(|e| {
                                tracing::warn!("join with an ID: {e:#}");
                                anyhow::anyhow!("We couldn't find a meeting with that ID and passcode.")
                            })?;
                        // The lobby holds us, so no thread yet: joined by
                        // the meeting's ID (its short link), as Teams does.
                        if link.thread_id.is_empty() {
                            let url = link.meeting_data.as_ref().and_then(|d| d["meetingUrl"].as_str()).unwrap_or_default().to_string();
                            return Ok(json!({ "joinUrl": url, "subject": if subject.is_empty() { "Meeting".to_string() } else { subject } }));
                        }
                        let enc = |t: &str| t.replace(':', "%3a").replace('@', "%40");
                        let ctx = match (&link.tenant_id, &link.organizer_id) {
                            (Some(t), Some(o)) => format!("?context=%7b%22Tid%22%3a%22{t}%22%2c%22Oid%22%3a%22{o}%22%7d"),
                            _ => String::new(),
                        };
                        Ok(json!({ "joinUrl": format!("https://teams.microsoft.com/l/meetup-join/{}/0{ctx}", enc(&link.thread_id)), "subject": if subject.is_empty() { "Meeting".to_string() } else { subject } }))
                    }
                    "respond" => {
                        // {event: {id, ical_uid, event_type, start_utc}, series}: a
                        // series answer is about its series (id, iCalUId, start).
                        let mut target: api::calendar::RsvpTarget = serde_json::from_value(args["event"].clone()).unwrap_or_default();
                        if target.id.is_empty() {
                            target.id = s("id");
                        }
                        if args["series"].as_bool() == Some(true)
                            && let Some(master) = args["event"]["series_master_id"].as_str().filter(|m| !m.is_empty()) {
                                target.id = master.to_string();
                                target.event_type = "seriesMaster".into();
                                if let Ok(r) = client.graph_get(&format!("/me/events/{master}?$select=iCalUId,start")).await {
                                    let v: serde_json::Value = r.json().await.unwrap_or_default();
                                    target.ical_uid = v["iCalUId"].as_str().unwrap_or_default().to_string();
                                    if let Some(t) = v.pointer("/start/dateTime").and_then(|t| t.as_str()) {
                                        target.start_utc = format!("{}Z", t.split('.').next().unwrap_or(t));
                                    }
                                }
                            }
                        api::calendar::respond(&client, &target, &s("response"), args["send"].as_bool().unwrap_or(true), &s("note")).await?;
                        Ok(json!({}))
                    }
                    "schedule" => {
                        let form: api::calendar::MeetingForm = serde_json::from_value(args["form"].clone())?;
                        // (The Options pane's picks, set once it's made: TASK-1091.)
                        let picked: Vec<(String, serde_json::Value)> = args["options"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
                        let picked: Vec<(&str, serde_json::Value)> = picked.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
                        let mut made = api::calendar::schedule_with_options(&client, &form, &me, &picked).await?;
                        // (A work account's reads name events by Graph's
                        // immutable id: the copy shown at once takes it too,
                        // so opening or cancelling it works before a read.
                        // Teams 26334 also reads the new item after its
                        // create.)
                        if !client.is_personal() && form.channel.is_none() && form.calendar_id.is_empty() {
                            api::calendar::with_immutable_id(&client, &mut made).await;
                        }
                        Ok(made)
                    }
                    "update" => {
                        let form: api::calendar::MeetingForm = serde_json::from_value(args["form"].clone())?;
                        // Your own events, Teams meetings too, go through
                        // Outlook, as Teams' event page sends them (captured
                        // 2026-11-23); a channel meeting through the middle
                        // tier.
                        // (A channel meeting goes to its team's calendar, as
                        // Teams' form sends a team event's update.)
                        match &form.channel {
                            None => api::calendar::send_event_update(&client, &s("id"), &form).await?,
                            Some(c) if !s("icalUid").is_empty() => {
                                let mut team_event = api::calendar::TeamEventRef {
                                    team_id: c.team_id.clone(),
                                    ical_uid: s("icalUid"),
                                    start_utc: s("startUtc"),
                                    event_type: s("eventType"),
                                };
                                // (Teams' team events edit one event or the series.)
                                anyhow::ensure!(form.scope != "following", "A channel meeting's series is edited as a whole or one event at a time");
                                // Edit series: the series master (its iCalUId and start; in its
                                // team's calendar for a page read from there).
                                if form.scope == "series"
                                    && let Some(master) = args["seriesMasterId"].as_str().filter(|m| !m.is_empty() && !m.contains(['/', '?', '#']))
                                {
                                    let v: serde_json::Value = client.graph_get(&format!("{}?$select=iCalUId,start", api::calendar::event_path_in(&s("calendar"), master)?)).await?.json().await?;
                                    team_event.ical_uid = v["iCalUId"].as_str().unwrap_or_default().to_string();
                                    team_event.start_utc = v.pointer("/start/dateTime").and_then(|t| t.as_str()).map(|t| format!("{}Z", t.split('.').next().unwrap_or(t))).unwrap_or_default();
                                    team_event.event_type = "seriesMaster".into();
                                }
                                api::calendar::update_team_meeting(&client, &team_event, &form, &me).await?
                            }
                            Some(_) => api::calendar::update_meeting(&client, &s("id"), &form, &me, &s("joinUrl"), &s("eventType")).await?,
                        }
                        Ok(json!({}))
                    }
                    // A channel meeting's Forward: {team (its team's
                    // calendar's event, else yours), id, people, note}.
                    "forward" => {
                        let people: Vec<api::calendar::ForwardTo> = serde_json::from_value(args["people"].clone()).unwrap_or_default();
                        api::calendar::forward_meeting(&client, &s("team"), &s("id"), &people, &s("note")).await?;
                        Ok(json!({ "id": s("id") }))
                    }
                    "cancel" => {
                        api::calendar::cancel_meeting(&client, &args["event"], &s("teamId"), &s("note"), &s("scope")).await?;
                        Ok(json!({}))
                    }
                    // A meeting's added tabs, as Teams' meeting page lists them: a
                    // channel meeting's ({home: "<channel>;messageid=<post>"}) its
                    // post's tab properties, another meeting's ({home: its chat,
                    // "19:meeting_…@thread.v2"}) its chat's.
                    "meetingTabs" => {
                        let home = s("home");
                        let chat = home.starts_with("19:meeting_")
                            && home.ends_with("@thread.v2")
                            && !home.contains([';', '/', '?', '#']);
                        anyhow::ensure!(api::tab_add::meeting_post(&home).is_some() || chat, "Not a meeting");
                        let tabs = api::tab_add::chat_tabs(&client, &home).await?;
                        Ok(json!({ "home": home, "tabs": tabs }))
                    }
                    // A personal account's Remove from calendar (an
                    // invitee's cancelled meeting): from the event page by
                    // its iCalUID, from the card by its objectId (Teams
                    // free's, {card}).
                    "personalRemove" => {
                        let card = args["card"].as_bool() == Some(true);
                        api::calendar::personal_remove_from_calendar(&client, &s(if card { "id" } else { "icalUid" })).await?;
                        Ok(json!({ "id": s("id"), "card": card }))
                    }
                    "availability" => {
                        let people: Vec<(String, String)> = args["people"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|p| Some((p[0].as_str()?.to_string(), p[1].as_str().unwrap_or_default().to_string())))
                            .collect();
                        let (map, tz) = api::calendar::availability(&client, &me, &people, &s("start"), &s("end")).await?;
                        Ok(json!({ "freeBusy": map, "timeZone": tz }))
                    }
                    other => anyhow::bail!("Unknown calendar action {other}"),
                }
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let (text, error) = match result {
                    Ok(v) => (v.to_string(), String::new()),
                    Err(e) => {
                        tracing::warn!(op = %op2, "calendar action failed: {}", short_error(&e));
                        (String::new(), short_error(&e))
                    }
                };
                if calendar_logic::changes_events(&op2) {
                    set_status(&error);
                    if error.is_empty() {
                        // (Teams 26334 reads only the new item after its
                        // create, not the range: shown from the answer, the
                        // range comes with live sync or the fallback read.)
                        let shown = op2 == "schedule" && this.as_mut().show_created(&text, &made_form);
                        if op2 != "schedule" && !this.rust().pending_created.is_empty() {
                            // (A cancel or a removal of an event just made
                            // ends its wait: a read without it mustn't bring
                            // it back. Other changes show on its copy.)
                            let keep = if calendar_logic::removes_event(&op2) {
                                calendar_logic::forget_pending(&this.rust().pending_created, &change_args)
                            } else {
                                calendar_logic::patch_pending(&this.rust().pending_created, &op2, &change_args)
                            };
                            if keep != this.rust().pending_created {
                                this.as_mut().rust_mut().pending_created = keep;
                                this.as_mut().show_pending();
                            }
                        }
                        if !shown {
                            this.as_mut().refresh_calendar();
                        }
                    }
                }
                // Teams for personal use's toast after the event page's
                // Remove from calendar (the card's has none).
                if op2 == "personalRemove" && error.is_empty() && !text.contains("\"card\":true") {
                    with_core(|b| b.toast(&tr("Event was successfully removed"), "success"));
                }
                tracing::info!(op = %op2, ok = error.is_empty(), "calendar action");
                this.as_mut()
                    .set_calendar_action_from(QString::from(from.as_str()));
                this.as_mut().calendar_action_done(QString::from(op2.as_str()), QString::from(text.as_str()), QString::from(error.as_str()));
                this.as_mut().set_calendar_action_from(QString::default());
            });
        });
    }
}
