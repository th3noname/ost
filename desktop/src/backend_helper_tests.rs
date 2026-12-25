// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Tests of backend.rs' free helpers (outside the Backend QObject): the
//! JSON shaped for QML, settings readers, keys and text helpers. None of
//! them needs Qt's event loop or a signed-in account.

use super::*;
use serde_json::json;

/// Each of Teams' notification sounds maps to its file; anything else is
/// Teams' default sound.
#[test]
fn notification_sounds_are_teams_files() {
    for (kind, file) in [
        ("Vibe", "a2_teams_basic_notification_r4_vibe"),
        ("Nudge", "a3_teams_basic_notification_r4_nudge"),
        ("Tap", "a4_teams_basic_notification_r4_tap"),
        ("Flick", "a5_teams_basic_notification_r4_flick"),
        ("Pluck", "a6_teams_basic_notification_r4_pluck"),
        ("Summon", "a7_teams_basic_notification_r4_summon"),
        ("Ping", "a8_teams_basic_notification_r4_ping"),
        ("Prioritize", "b2_teams_urgent_notification_r4_prioritize"),
        ("Escalate", "b3_teams_urgent_notification_r4_escalate"),
        ("Alarm", "b4_teams_urgent_notification_r4_alarm"),
    ] {
        assert_eq!(teams_sound_file(kind), file, "{kind}");
    }
    for other in ["Default", "DefaultUrgent", "", "vibe"] {
        assert_eq!(
            teams_sound_file(other),
            "00_teams_basic_notification_r4_default"
        );
    }
}

/// Nothing saved: Teams' defaults (banners, previews and sounds on, five
/// seconds, the default sounds; Meet now off).
#[test]
fn notification_prefs_default_to_teams() {
    let p = notify_prefs("", &serde_json::Map::new());
    assert_eq!(
        p,
        NotifyPrefs {
            mute_all: false,
            allow_urgent_when_muted: false,
            chat_banners: true,
            personal_mention_banners: true,
            previews: true,
            during_calls: true,
            sound: true,
            sound_when_busy: true,
            meet_now: false,
            reminder_banners: true,
            meeting_start: true,
            join_bar: true,
            seconds: 5,
            flash: true,
            sound_file: "00_teams_basic_notification_r4_default".into(),
            urgent_sound_file: "00_teams_basic_notification_r4_default".into(),
            urgent_sounds: true,
            call_sounds: true,
        }
    );
}

/// The synced settings ("On"/"Off" strings and booleans) and this
/// device's own (strings) each turn their preference.
#[test]
fn notification_prefs_follow_synced_and_device_settings() {
    let synced = json!({"props": {"userPersonalSettings": {
        "toastSettings": {
            "muteGenericNotifications": "On",
            "Chat": false,
            "Mention_Person": true,
            "MentionInChat_Person_v2": false,
            "ShowPreviewInToasts": "Off",
            "MuteNotificationsDuringMeetings": "On",
            "PlayNotificationSoundsWhenBusyOrInMeetings": "Off",
            "HuddleStartedNotification": true,
            "Reminder": false,
            "MeetingWentLiveNotification": "Off",
            "liveMeetingStatusBanner": false,
            "alertSoundType": "Ping",
            "alertUrgentSoundType": "Alarm",
            "PlayNotificationSoundsForUrgentAndPriority": "Off",
        },
        "soundsSettings": {"alertSound": "Off", "incomingCallsAndMeetingStartSound": "Off"},
    }}});
    let mut local = serde_json::Map::new();
    local.insert("allowUrgentWhenMuted".into(), json!("true"));
    local.insert("toastSeconds".into(), json!("10"));
    local.insert("flashTaskbar".into(), json!("false"));
    let p = notify_prefs(&synced.to_string(), &local);
    assert!(p.mute_all && p.allow_urgent_when_muted && p.meet_now);
    assert!(!p.chat_banners && !p.personal_mention_banners && !p.previews);
    assert!(!p.during_calls && !p.sound && !p.sound_when_busy);
    assert!(!p.reminder_banners && !p.meeting_start && !p.join_bar);
    assert!(!p.flash && !p.urgent_sounds && !p.call_sounds);
    assert_eq!(p.seconds, 10);
    assert_eq!(p.sound_file, "a8_teams_basic_notification_r4_ping");
    assert_eq!(p.urgent_sound_file, "b4_teams_urgent_notification_r4_alarm");

    // A boolean meeting-start switch wins over the string form; a bad
    // seconds value keeps five.
    let synced = json!({"props": {"userPersonalSettings": {"toastSettings": {
        "MeetingWentLiveNotification": true, "liveMeetingStatusBanner": "Off",
    }}}});
    let mut local = serde_json::Map::new();
    local.insert("toastSeconds".into(), json!("soon"));
    let p = notify_prefs(&synced.to_string(), &local);
    assert!(p.meeting_start && !p.join_bar);
    assert_eq!(p.seconds, 5);
}

/// A call's invitee from the People picker (TASK-0347): a person by object
/// id, a number (`4:`) as itself; Teams asks only an E.164 number's Teams
/// identity.
#[test]
fn a_number_invited_into_a_call_is_a_chat_target_as_teams() {
    assert_eq!(
        invitee_target("8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"),
        Some(json!({ "kind": "person", "oid": "9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5" }))
    );
    assert_eq!(
        invitee_target("4:+18055550100"),
        Some(json!({ "kind": "phone", "mri": "4:+18055550100" }))
    );
    assert_eq!(invitee_target("4:"), None);
    assert_eq!(invitee_target("28:bot"), None);
    assert!(is_phone_invitee("4:8055550100;ext=5"));
    assert!(!is_phone_invitee("8:orgid:x"));
    assert!(is_e164("+18055550100"));
    assert!(!is_e164("8055550100;ext=5"));
    assert!(!is_e164("+"));
    assert!(!is_e164("5646.363"));
    // What Teams' picker makes of text that isn't a number rings nobody
    // (TASK-0568).
    assert!(!is_phone_invitee("4:5646.363"));
    assert!(!is_phone_invitee("4:2@2.266"));
    assert_eq!(invitee_target("4:5646.363"), None);
}

/// A dialed number rings its Teams user, a work account only, and never
/// you or the 1:1 call's other person (TASK-0568).
#[test]
fn a_dialed_number_rings_its_work_user_but_not_you_or_the_peer() {
    let me = "8:orgid:aaaaaaaa-0000-4000-8000-000000000001";
    let peer = "8:orgid:bbbbbbbb-0000-4000-8000-000000000002";
    let other = "8:orgid:cccccccc-0000-4000-8000-000000000003";
    let n = "4:+18055550100";
    assert_eq!(dialed_number_invitee(n, None, me, peer).as_deref(), Some(n));
    assert_eq!(
        dialed_number_invitee(n, Some(other.into()), me, peer).as_deref(),
        Some(other)
    );
    assert_eq!(dialed_number_invitee(n, Some(me.into()), me, peer), None);
    assert_eq!(
        dialed_number_invitee(n, Some(peer.replace("bbbb", "BBBB")), me, peer),
        None
    );
    // No peer known (a group call): only you are left out.
    assert_eq!(
        dialed_number_invitee(n, Some(other.into()), me, "").as_deref(),
        Some(other)
    );
    // Anything but a work account: the number itself.
    assert_eq!(
        dialed_number_invitee(n, Some("8:live:.cid.1".into()), me, peer).as_deref(),
        Some(n)
    );
}

/// The @ picker gets each bot's configuration, so a configurable bot's
/// menu offers Teams' Settings (TASK-0436).
#[test]
fn the_mention_picker_gets_a_bots_configuration() {
    let b = api::store_content::MentionBot {
        app_id: "a".into(),
        bot_id: "b".into(),
        name: "Standup".into(),
        description: String::new(),
        icon: String::new(),
        state: "Installed".into(),
        commands: vec![],
        configuration: Some(json!({ "fetchTask": true })),
    };
    let v = mention_bot_json(&b);
    assert_eq!(v["configuration"], json!({ "fetchTask": true }));
    assert_eq!(v["botId"], "b");
    let none = api::store_content::MentionBot {
        configuration: None,
        ..b
    };
    assert!(mention_bot_json(&none)["configuration"].is_null());
}

/// A 1:1 call placed from its chat has no peer id: the invitation's chat
/// is found with the chat's other person.
#[test]
fn a_one_to_one_calls_peer_comes_from_its_chat_when_it_has_no_id() {
    let me = "4287e791-1b98-4963-8b94-281c50472683";
    let chat = "19:4287e791-1b98-4963-8b94-281c50472683_9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5@unq.gbl.spaces";
    assert_eq!(
        one_to_one_peer("", &["", chat], me),
        "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"
    );
    assert_eq!(
        one_to_one_peer("8:orgid:x", &[chat], me),
        "8:orgid:x",
        "a known peer stays"
    );
    assert_eq!(one_to_one_peer("", &["", "19:g@thread.v2"], me), "");
}

/// Only group chats (`@thread.v2`) of the chat list, in order.
#[test]
fn group_chat_ids_are_the_thread_v2_chats() {
    let chats = json!([
        {"id": "19:a@thread.v2"},
        {"id": "19:b@unq.gbl.spaces"},
        {"id": "19:c@thread.tacv2"},
        {"name": "no id"},
        {"id": 5},
        {"id": "19:d@thread.v2"},
    ]);
    assert_eq!(
        group_chat_ids(&chats.to_string()),
        ["19:a@thread.v2", "19:d@thread.v2"]
    );
    assert!(group_chat_ids("not json").is_empty());
    assert!(group_chat_ids("{}").is_empty());
}

#[test]
fn stream_json_names_the_player_and_its_address() {
    let v: serde_json::Value =
        serde_json::from_str(&stream_json(true, "https://127.0.0.1:1/x.m3u8", "hls")).unwrap();
    assert_eq!(
        v,
        json!({"lobby": true, "url": "https://127.0.0.1:1/x.m3u8", "player": "hls"})
    );
}

/// A plain meeting shows nothing of an event (but Q&A when it's on); a
/// town hall or green room gets its facts with the phase and the action
/// in progress.
#[test]
fn event_json_only_for_events() {
    use teams_cli::calling::live_event::LiveEvent;
    assert_eq!(event_json(&LiveEvent::default(), "", ""), "");
    let qna = LiveEvent {
        qna: true,
        ..Default::default()
    };
    assert_eq!(event_json(&qna, "start", "x"), r#"{"qna":true}"#);
    let no_rooms = LiveEvent {
        breakout_rooms_blocked: true,
        ..Default::default()
    };
    assert_eq!(
        event_json(&no_rooms, "", ""),
        r#"{"breakoutRoomsBlocked":true}"#
    );

    let town_hall = LiveEvent {
        town_hall: true,
        streaming: true,
        staging: true,
        phase: "live".into(),
        attendee_view: "AdvancedHostMode".into(),
        conversation_start: "2026-12-09T10:00:00Z".into(),
        ..Default::default()
    };
    let v: serde_json::Value = serde_json::from_str(&event_json(&town_hall, "end", "")).unwrap();
    assert_eq!(v["townHall"], true);
    // The call timer's start, under the key the call window reads.
    assert_eq!(v["conversationStartTime"], "2026-12-09T10:00:00Z");
    assert_eq!(v["eventPhase"], "active");
    assert_eq!(v["managed"], true);
    assert_eq!(v["preview"], true);
    assert_eq!(v["busy"], "end");
    assert_eq!(v["failed"], "");

    // A green room without an event: prelive until it's live.
    let green = LiveEvent {
        staging: true,
        attendee_view: "Default".into(),
        ..Default::default()
    };
    let v: serde_json::Value = serde_json::from_str(&event_json(&green, "", "start")).unwrap();
    assert_eq!(v["eventPhase"], "prelive");
    assert_eq!(v["managed"], false);
    assert_eq!(v["preview"], false);
    assert_eq!(v["failed"], "start");
}

/// The premium marks are kept as one JSON string in the settings; a
/// missing or broken one is no marks.
#[test]
fn premium_marks_read_from_their_setting() {
    let mut map = serde_json::Map::new();
    assert!(premium_marks_all(&map).is_empty());
    map.insert(PREMIUM_MARKS.into(), json!("not json"));
    assert!(premium_marks_all(&map).is_empty());
    map.insert(PREMIUM_MARKS.into(), json!({"u": {}}));
    assert!(
        premium_marks_all(&map).is_empty(),
        "an object isn't the string form"
    );
    map.insert(
        PREMIUM_MARKS.into(),
        json!(json!({"u1": {"trialEndDate": "2026-01-01"}}).to_string()),
    );
    let all = premium_marks_all(&map);
    assert_eq!(all["u1"]["trialEndDate"], "2026-01-01");
}

/// An error's first line (with its causes), at most 200 characters.
#[test]
fn short_errors_are_one_line() {
    let e = anyhow::anyhow!("root cause").context("Couldn't load");
    assert_eq!(short_error(&e), "Couldn't load: root cause");
    let e = anyhow::anyhow!("first line\nsecond line");
    assert_eq!(short_error(&e), "first line");
    let e = anyhow::anyhow!("é".repeat(300));
    assert_eq!(short_error(&e).chars().count(), 200);
    assert_eq!(short_error(&anyhow::anyhow!("")), "");
}

/// Issue #671: a chat open refused by the chat-service gate, as chat_get
/// wraps it. The status bar shows the cause, not 200 characters of URL, and
/// the pane asks again as the gate opens (or after a backoff for a network
/// error).
#[test]
fn a_failed_chat_load_shows_its_cause_and_retries_when_it_can() {
    use std::time::Duration;
    use teams_cli::api::client::HttpError;
    let url = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/19%3A6d498bd5-0ea3-48c9-8c67-071cff52b49f_b4f409f5-e27b-4061-9648-49d387757906%40unq.gbl.spaces/messages?view=msnp24Equivalent|supportsMessageProperties&pageSize=200&startTime=1";
    let refused = |wait: u64| {
        anyhow::Error::new(HttpError {
            status: 429,
            url: url.into(),
            body: format!("throttled: the chat service asked to wait {wait} s more"),
            retry_after: Some(Duration::from_secs(wait)),
        })
        .context(format!("Chat GET {url} failed"))
    };
    let shown = short_error(&refused(175));
    // The cause in words: no URL, no id (Randy's banner showed the URL and
    // was cut before the cause).
    assert_eq!(
        shown,
        "The service is busy (too many requests) and asked to wait 2 min 55 s"
    );
    for leak in [
        "http",
        "conversations",
        "19:",
        "19%3A",
        "6d498bd5",
        "b4f409f5",
    ] {
        assert!(!shown.contains(leak), "{leak} in {shown}");
    }
    // As the gate opens, a second more and a spread of up to one more;
    // never past its longest hold.
    let within = |w: Option<Duration>, lo: u64| {
        w.is_some_and(|w| w >= Duration::from_secs(lo) && w < Duration::from_secs(lo + 1))
    };
    assert!(within(chat::messages_retry_wait(&refused(175), 1), 145));
    assert!(within(chat::messages_retry_wait(&refused(20), 1), 21));
    // A network error: 5, 15, 30, then every 60 s.
    let net = anyhow::anyhow!("connection reset").context(format!("Chat GET {url} failed"));
    let waits: Vec<u64> = (1..=5)
        .map(|n| chat::messages_retry_wait(&net, n).map_or(0, |w| w.as_secs()))
        .collect();
    assert_eq!(waits, [5, 15, 30, 60, 60]);
}

/// TASK-0849 (Randy's 0.6.0 log, 2026-12-16): a push read the whole chat
/// list unless every chat it named was settled by a whole new message, so
/// each read receipt, and each chat opened and marked read (pushed back as
/// a conversation update), read the list again. Now: a read receipt or your
/// own read's echo reads nothing; a row's facts (a rename, members, a hide
/// elsewhere, an edit) read it later (at most once every 30 s); what the
/// row shows at once (a new chat, a new message not carried whole, from
/// anyone, a call) soon, as does a channel's change.
#[test]
fn only_what_a_push_cant_settle_reads_the_chat_list() {
    use chat::ListRead;
    use std::collections::HashSet;
    use teams_cli::event_hub::ListChange;
    let set = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<HashSet<String>>();
    let one = |id: &str, c: ListChange| vec![(id.to_string(), c)];
    let known = set(&["19:a_b@unq.gbl.spaces", "19:group@thread.v2"]);
    let none = HashSet::new();
    let read =
        |changes: &[(String, ListChange)], applied: &HashSet<String>, echoes: &HashSet<String>| {
            chat::push_list_read(changes, applied, &known, echoes)
        };
    // Someone's read receipt.
    assert_eq!(
        read(
            &one("19:group@thread.v2", ListChange::Horizon),
            &none,
            &none
        ),
        ListRead::None
    );
    // Your own read, pushed back.
    let mine = set(&["19:a_b@unq.gbl.spaces"]);
    assert_eq!(
        read(
            &one("19:a_b@unq.gbl.spaces", ListChange::Conversation),
            &none,
            &mine
        ),
        ListRead::None
    );
    // Another client's change of a listed chat (a hide, a mute): later.
    assert_eq!(
        read(
            &one("19:a_b@unq.gbl.spaces", ListChange::Conversation),
            &none,
            &none
        ),
        ListRead::Later
    );
    // A rename, members, an edit: later.
    assert_eq!(
        read(&one("19:group@thread.v2", ListChange::Thread), &none, &none),
        ListRead::Later
    );
    // Activity, Mentions, reminders alone: their own reads.
    let streams = vec![
        ("48:notifications".to_string(), ListChange::Message),
        ("48:mentions".to_string(), ListChange::Message),
    ];
    assert_eq!(read(&streams, &none, &none), ListRead::None);
    // A whole new message the row was updated from.
    let applied = set(&["19:group@thread.v2"]);
    assert_eq!(
        read(
            &one("19:group@thread.v2", ListChange::Message),
            &applied,
            &none
        ),
        ListRead::None
    );
    // A new message not carried whole (a file, a card, a call; yours too).
    assert_eq!(
        read(
            &one("19:group@thread.v2", ListChange::Message),
            &none,
            &none
        ),
        ListRead::Soon
    );
    // A chat the list doesn't have yet.
    assert_eq!(
        read(
            &one("19:new_one@unq.gbl.spaces", ListChange::Message),
            &none,
            &none
        ),
        ListRead::Soon
    );
    // Your notes have a row: a new note reads the list (Codex on #694).
    assert_eq!(
        read(&one("48:notes", ListChange::Message), &none, &none),
        ListRead::Soon
    );
    // A channel's change, as before.
    assert_eq!(
        read(
            &one("19:general@thread.tacv2", ListChange::Conversation),
            &none,
            &none
        ),
        ListRead::Soon
    );
    // The strongest wins.
    let both = vec![
        ("19:group@thread.v2".to_string(), ListChange::Horizon),
        ("19:a_b@unq.gbl.spaces".to_string(), ListChange::Thread),
    ];
    assert_eq!(read(&both, &none, &none), ListRead::Later);
}

/// TASK-0849: the reads a sequence of pushes asking for the chat list costs
/// (`asks`: (ms, soon)), stepping the plan as reload_chats_soon does every
/// 100 ms; a read takes 1.5 s.
fn list_reads_for(asks: &[(u64, bool)], last_read: Option<u64>, until: u64) -> Vec<u64> {
    let mut plan = chat::ListReadPlan::default();
    if let Some(r) = last_read {
        plan.read_started(r);
    }
    let mut reads = Vec::new();
    let mut next = 0;
    let mut t = asks.first().map_or(0, |a| a.0);
    while t <= until {
        while next < asks.len() && asks[next].0 <= t {
            plan.ask(asks[next].0, asks[next].1);
            next += 1;
        }
        if plan.start_at().is_some_and(|at| at <= t) {
            plan.settled();
            plan.read_started(t);
            reads.push(t);
        }
        t += 100;
    }
    reads
}

/// The Trouter reconnect's resync (the 1 h reconnect in Randy's log before
/// trip 6): a burst of pushes of every kind just after it reads the list
/// once, not once per push.
#[test]
fn a_reconnect_resync_burst_reads_the_chat_list_once() {
    let start = 10 * 60_000;
    // 30 pushes in 3 s: row facts, with a new message not carried whole
    // among them.
    let asks: Vec<(u64, bool)> = (0..30).map(|i| (start + i * 100, i % 7 == 3)).collect();
    let reads = list_reads_for(&asks, Some(start - 5 * 60_000), start + 120_000);
    assert_eq!(reads.len(), 1, "{reads:?}");
    // As the burst settles: 2 s after its last push.
    assert_eq!(reads[0], start + 2_900 + chat::LIST_READ_QUIET_MS);
}

/// TASK-0707 on TASK-0849's plan: a Trouter message loss's resync hands each
/// chat made while away to the push handling as its first page's pushes
/// (`as_new_message_push`: its AddMember, its topic): however many chats,
/// the burst costs the chat list one read, as the reconnect's resync does,
/// so the resync never undoes the 0.6.1 throttle fix (issue #671).
#[test]
fn a_message_loss_resync_burst_reads_the_chat_list_once() {
    use std::collections::HashSet;
    use teams_cli::event_hub::ChatPush;
    let me = "8:orgid:11111111-2222-3333-4444-555555555555";
    let them = "8:orgid:55555555-0000-4000-8000-000000000002";
    let chats: Vec<String> = (0..6).map(|i| format!("19:made{i}@thread.v2")).collect();
    let page = |id: &str, n: u64| {
        let base = 1_797_300_000_000 + n * 1_000;
        vec![
            json!({"id": (base + 1).to_string(), "messagetype": "ThreadActivity/TopicUpdate",
                   "content": format!("<topicupdate><initiator>{them}</initiator><value>Made {n}</value></topicupdate>"),
                   "conversationid": id, "originalarrivaltime": "2026-12-16T09:00:01.000Z"}),
            json!({"id": base.to_string(), "messagetype": "ThreadActivity/AddMember",
                   "content": format!("<addmember><initiator>{them}</initiator><target>{me}</target></addmember>"),
                   "conversationid": id, "originalarrivaltime": "2026-12-16T09:00:00.000Z"}),
        ]
    };
    // Listed at the start already (the start's list read names them) or
    // not yet: the same.
    for known in [
        chats.iter().cloned().collect::<HashSet<String>>(),
        HashSet::new(),
    ] {
        let start = 10 * 60_000;
        let mut asks = Vec::new();
        let mut t = start;
        for (n, id) in chats.iter().enumerate() {
            // (Oldest first, as resync_lost_chats publishes them.)
            for m in page(id, n as u64).iter().rev() {
                let push = api::messages::as_new_message_push(id, m, teams_cli::auth::session());
                let changes = ChatPush::parse(&push).list_changes();
                let read = chat::push_list_read(&changes, &HashSet::new(), &known, &HashSet::new());
                assert_ne!(read, chat::ListRead::None, "{push}");
                asks.push((t, read == chat::ListRead::Soon));
                t += 15;
            }
        }
        let reads = list_reads_for(&asks, Some(start - 5 * 60_000), start + 120_000);
        assert_eq!(reads.len(), 1, "{reads:?}");
    }
}

/// Several pushes a second in a busy chat (what a row shows at once) read
/// the list once or twice, not once each; a row's facts at most once every
/// 30 s; a steady stream never more than once every 10 s.
#[test]
fn bursts_of_pushes_read_the_chat_list_once_or_twice() {
    // 20 soon pushes in 5 s: one read, 2 s after the last.
    let busy: Vec<(u64, bool)> = (0..20).map(|i| (i * 250, true)).collect();
    let reads = list_reads_for(&busy, None, 60_000);
    assert_eq!(reads.len(), 1, "{reads:?}");
    // (Stepped every 100 ms: the first step at or after 2 s past the last.)
    assert!((6_750..6_850).contains(&reads[0]), "{reads:?}");
    // Trip 5's shape: 40 pushes in 2.5 min, row facts only: a read, then one
    // every 30 s at most (it read the whole list 7 times then).
    let trip5: Vec<(u64, bool)> = (0..40).map(|i| (i * 3_750, false)).collect();
    let reads = list_reads_for(&trip5, None, 200_000);
    assert!(reads.len() <= 6, "{reads:?}");
    assert!(
        reads
            .windows(2)
            .all(|w| w[1] - w[0] >= chat::LIST_READ_GAP_LATER_MS),
        "{reads:?}"
    );
    // A steady stream of soon pushes: never closer than 10 s.
    let stream: Vec<(u64, bool)> = (0..300).map(|i| (i * 500, true)).collect();
    let reads = list_reads_for(&stream, None, 160_000);
    assert!(
        reads
            .windows(2)
            .all(|w| w[1] - w[0] >= chat::LIST_READ_GAP_SOON_MS),
        "{reads:?}"
    );
    assert!(reads.len() <= 16, "{reads:?}");
}

/// TASK-0849: your own read's echo is the conversation update that comes
/// back with the read horizon your read wrote, once (Codex on #694: another
/// client's hide or mute after it must still read the list).
#[test]
fn your_own_read_is_known_by_its_echo() {
    let chat = "19:echo-test@thread.v2";
    assert!(!chat::take_own_read_echo(
        chat,
        Some("1797341555350;1797341556000;9")
    ));
    chat::note_own_read(chat, Some("1797341555350"));
    // Another client's change first (its horizon isn't yours): not the echo.
    assert!(!chat::take_own_read_echo(
        chat,
        Some("1797341000000;1797341001000;3")
    ));
    assert!(!chat::take_own_read_echo(chat, None));
    // Your read's echo: once.
    assert!(chat::take_own_read_echo(
        chat,
        Some("1797341555350;1797341556000;9")
    ));
    assert!(!chat::take_own_read_echo(
        chat,
        Some("1797341555350;1797341556000;9")
    ));
    // Mark as read or unread: the next update, once.
    chat::note_own_read("19:echo-mark-test@thread.v2", None);
    assert!(chat::take_own_read_echo(
        "19:echo-mark-test@thread.v2",
        None
    ));
    assert!(!chat::take_own_read_echo(
        "19:echo-mark-test@thread.v2",
        None
    ));
    assert!(!chat::take_own_read_echo(
        "19:other-echo-test@thread.v2",
        None
    ));
}

/// A read receipt, or your own read's echo, arriving while a chat's unread
/// state is read back (another client marked it unread) leaves that
/// read-back standing; another client's change doesn't (Codex on #694).
#[test]
fn a_read_receipt_leaves_a_read_back_under_way_standing() {
    use std::collections::{HashMap, HashSet};
    use teams_cli::event_hub::ListChange;
    let chat = "19:readback-test@thread.v2".to_string();
    let echoed = "19:readback-echo-test@thread.v2".to_string();
    let mut unread = UnreadChats::default();
    // Another client's Mark as unread: its state is read back.
    let marks = unread.marks(vec![chat.clone(), echoed.clone()]);
    // Meanwhile someone's read receipt, and your own read's echo.
    let echoes = HashSet::from([echoed.clone()]);
    let quiet = chat::quiet_pushes(
        &[
            (chat.clone(), ListChange::Horizon),
            (echoed.clone(), ListChange::Conversation),
        ],
        &echoes,
    );
    assert_eq!(quiet, HashSet::from([chat.clone(), echoed.clone()]));
    unread.pushed(&chat, &quiet);
    unread.pushed(&echoed, &quiet);
    // The read-back holds: the chat shows unread.
    let states = HashMap::from([(chat.clone(), true)]);
    assert!(unread.apply_read_back(marks, &states, ""));
    assert!(unread.contains(&chat));
    // Another client's read (not your echo) while one goes out: stale.
    let marks = unread.marks(vec![chat.clone()]);
    let quiet = chat::quiet_pushes(&[(chat.clone(), ListChange::Conversation)], &HashSet::new());
    assert!(quiet.is_empty());
    unread.pushed(&chat, &quiet);
    let states = HashMap::from([(chat.clone(), false)]);
    assert!(!unread.apply_read_back(marks, &states, ""));
    assert!(unread.contains(&chat));
}

/// Activity's feed is read once at a time: the feed pushes that come while
/// a read waits out a throttle (or runs) are read once more after it, not
/// once each (Codex on #694).
#[test]
fn feed_pushes_during_a_hold_read_activity_once_then_once_more() {
    let reads = chat::OneAtATime::new();
    // The first push reads; ten more while it waits at the closed gate don't.
    assert!(reads.start());
    for _ in 0..10 {
        assert!(!reads.start());
    }
    // It ends: one more read, for those ten.
    assert!(reads.finish());
    assert!(reads.start());
    // Nothing came during that one: none after it.
    assert!(!reads.finish());
    assert!(reads.start());
    assert!(!reads.finish());
}

/// A refresh asked for just as the one running ends is never lost: some
/// run starts after every call (Codex on #694: with two flags, a call that
/// saw the run going and a run that ended before the call asked for more
/// both did nothing). Four threads ask 20,000 times in all; each run reads
/// how many calls there have been, and the last run read them all.
#[test]
fn a_refresh_asked_for_as_one_ends_is_not_lost() {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    let reads = Arc::new(chat::OneAtATime::new());
    let asked = Arc::new(AtomicUsize::new(0));
    let seen = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let (reads, asked, seen) = (reads.clone(), asked.clone(), seen.clone());
            std::thread::spawn(move || {
                for _ in 0..5_000 {
                    asked.fetch_add(1, Ordering::SeqCst);
                    // A call runs, or asks the running one for one more,
                    // which runs as a call of its own (load_activity's).
                    let mut runs = reads.start();
                    while runs {
                        seen.fetch_max(asked.load(Ordering::SeqCst), Ordering::SeqCst);
                        runs = reads.finish() && reads.start();
                    }
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(seen.load(Ordering::SeqCst), 20_000);
}

/// Held by the tests that move the process-wide profile card generation,
/// so one test's request doesn't make another's answer stale.
pub(super) static PROFILE_CARD_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The profile card answer is tagged with whom it is for, an error or a
/// non-object answer keeps the id, and a stale answer is dropped.
#[test]
fn profile_card_answers_are_for_the_newest_request() {
    let _turn = PROFILE_CARD_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let g = PROFILE_CARD_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    assert_eq!(
        profile_card_answer(Ok(json!({"name": "A"})), "oid-a", "8:orgid:a", g),
        Some(json!({"name": "A", "for": "8:orgid:a"}))
    );
    assert_eq!(
        profile_card_answer(Ok(json!(null)), "oid-a", "8:orgid:a", g),
        Some(json!({"id": "oid-a", "for": "8:orgid:a"}))
    );
    assert_eq!(
        profile_card_answer(Err("Not found".into()), "oid-b", "8:orgid:b", g),
        Some(json!({"id": "oid-b", "error": "Not found", "for": "8:orgid:b"}))
    );
    assert_eq!(
        profile_card_answer(Ok(json!({"name": "A"})), "oid-a", "a", g - 1),
        None
    );
}

/// A personal account's privacy switches change what's shown at once;
/// unknown names change nothing.
#[test]
fn personal_settings_are_shown_before_saving() {
    let mut p = json!({
        "me": {"searchableByProfile": false, "emails": [
            {"address": "a@x.com", "searchable": false, "visible": false},
            {"address": "b@x.com", "searchable": false, "visible": true},
        ]},
        "analyzeContent": false,
        "insider": true,
        "contactSyncs": [{"id": "g1", "synced": false}, {"id": "g2", "synced": true}],
        "blocked": [{"mri": "8:live:a"}, {"mri": "8:live:b"}],
    });
    personal_setting_shown(&mut p, "nameSearchable", &json!({"on": true}));
    personal_setting_shown(
        &mut p,
        "emailSearchable",
        &json!({"on": true, "address": "a@x.com"}),
    );
    personal_setting_shown(
        &mut p,
        "emailVisible",
        &json!({"on": false, "address": "b@x.com"}),
    );
    personal_setting_shown(&mut p, "analyzeContent", &json!({"on": true}));
    personal_setting_shown(&mut p, "insider", &json!({}));
    personal_setting_shown(&mut p, "contactSync", &json!({"on": true, "id": "g1"}));
    personal_setting_shown(&mut p, "unblock", &json!({"mri": "8:live:a"}));
    let before = p.clone();
    personal_setting_shown(&mut p, "somethingElse", &json!({"on": true}));
    assert_eq!(p, before);
    assert_eq!(
        p,
        json!({
            "me": {"searchableByProfile": true, "emails": [
                {"address": "a@x.com", "searchable": true, "visible": false},
                {"address": "b@x.com", "searchable": false, "visible": false},
            ]},
            "analyzeContent": true,
            "insider": false,
            "contactSyncs": [{"id": "g1", "synced": true}, {"id": "g2", "synced": true}],
            "blocked": [{"mri": "8:live:b"}],
        })
    );
    // No list to change: nothing breaks and no list is made (the lookups
    // leave only nulls behind).
    let mut empty = json!({});
    personal_setting_shown(
        &mut empty,
        "emailVisible",
        &json!({"on": true, "address": "a"}),
    );
    personal_setting_shown(&mut empty, "contactSync", &json!({"on": true, "id": "g"}));
    personal_setting_shown(&mut empty, "unblock", &json!({"mri": "m"}));
    assert_eq!(
        empty,
        json!({"me": {"emails": null}, "contactSyncs": null, "blocked": null})
    );
}

/// A ringtone is a name for your own calls, or a typed choice with
/// Teams' defaults.
#[test]
fn ringtone_choices() {
    assert_eq!(
        ringtone_choice(&json!("Bubbles")),
        ("Regular".to_string(), "Bubbles".to_string())
    );
    assert_eq!(
        ringtone_choice(&json!({"type": "Delegate", "name": "Chime"})),
        ("Delegate".to_string(), "Chime".to_string())
    );
    assert_eq!(
        ringtone_choice(&json!({})),
        ("Regular".to_string(), "Ring".to_string())
    );
}

/// Each forwarding op reaches its api::call_forwarding rule with the
/// change's target and Teams' defaults (Voicemail, 20 seconds).
#[test]
fn forwarding_changes_reach_their_rule() {
    use teams_cli::api::call_forwarding as cf;
    let cur = json!({"callForwardingSettings": {"isEnabled": false}});
    let t = |v: serde_json::Value| forwarding_change(&cur, &v, true);
    assert_eq!(
        t(json!({"op": "forwardAll", "targetType": "SingleTarget", "target": "+15550100"})),
        cf::forward_all(&cur, "SingleTarget", true, Some("+15550100"))
    );
    assert_eq!(
        t(json!({"op": "forwardAll", "target": ""})),
        cf::forward_all(&cur, "Voicemail", true, None)
    );
    assert_eq!(
        t(json!({"op": "forwardAllOff"})),
        cf::forward_all_off(&cur, true)
    );
    assert_eq!(
        t(json!({"op": "alsoRing", "targetType": "Group"})),
        cf::also_ring(&cur, Some("Group"), true, None)
    );
    assert_eq!(
        t(json!({"op": "unanswered", "targetType": "Voicemail"})),
        cf::unanswered(&cur, Some("Voicemail"), true, None)
    );
    assert_eq!(
        t(json!({"op": "unansweredDelay", "seconds": 30})),
        cf::unanswered_delay(&cur, 30)
    );
    assert_eq!(
        t(json!({"op": "unansweredDelay"})),
        cf::unanswered_delay(&cur, 20)
    );
    assert_eq!(
        t(json!({"op": "alsoRingDelay", "seconds": 10})),
        cf::also_ring_delay(&cur, 10)
    );
    assert_eq!(t(json!({"op": "nonsense"})), cf::normalized(&cur));
    assert_eq!(t(json!({})), cf::normalized(&cur));
}

/// Call group edits reach their rule; an unknown op changes nothing.
#[test]
fn call_group_changes_reach_their_rule() {
    use teams_cli::api::call_forwarding as cf;
    let cur = json!({"callGroupSettings": {"members": [], "order": "simultaneous"}});
    assert_eq!(
        call_group_change(&cur, &json!({"op": "add", "member": "8:orgid:a"})),
        cf::call_group_add(&cur, "8:orgid:a")
    );
    assert_eq!(
        call_group_change(&cur, &json!({"op": "remove", "member": "8:orgid:a"})),
        Some(cf::call_group_remove(&cur, "8:orgid:a"))
    );
    assert_eq!(
        call_group_change(&cur, &json!({"op": "order", "order": "inOrder"})),
        Some(cf::call_group_order(&cur, "inOrder"))
    );
    assert_eq!(
        call_group_change(&cur, &json!({"op": "order"})),
        Some(cf::call_group_order(&cur, "simultaneous"))
    );
    assert_eq!(
        call_group_change(&cur, &json!({"op": "move", "member": "8:orgid:a", "to": 2})),
        Some(cf::call_group_move(&cur, "8:orgid:a", 2))
    );
    assert_eq!(call_group_change(&cur, &json!({"op": "x"})), None);
}

/// Manage delegates: add (once), remove, a permission and the warning
/// tone, shown in the delegationSettings shape.
#[test]
fn delegation_changes_are_shown_at_once() {
    let d = delegation_change(&json!(null), &json!({"op": "add", "mri": "8:orgid:a"}));
    let list = d["userDelegates"]["delegates"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["userMri"], "8:orgid:a");
    assert_eq!(list[0]["allowedActions"]["makeCalls"], true);
    assert_eq!(list[0]["allowedActions"]["joinActiveCalls"], false);

    // Adding the same delegate again keeps one.
    let d = delegation_change(&d, &json!({"op": "add", "mri": "8:orgid:a"}));
    assert_eq!(d["userDelegates"]["delegates"].as_array().unwrap().len(), 1);
    let d = delegation_change(&d, &json!({"op": "add", "mri": "8:orgid:b"}));
    assert_eq!(d["userDelegates"]["delegates"].as_array().unwrap().len(), 2);

    let d = delegation_change(
        &d,
        &json!({"op": "action", "mri": "8:orgid:b", "action": "joinActiveCalls", "on": true}),
    );
    let list = d["userDelegates"]["delegates"].as_array().unwrap();
    assert_eq!(list[1]["allowedActions"]["joinActiveCalls"], true);
    assert_eq!(list[0]["allowedActions"]["joinActiveCalls"], false);

    let d = delegation_change(&d, &json!({"op": "tone", "on": true}));
    assert_eq!(d["playWarningTone"], true);

    let d = delegation_change(&d, &json!({"op": "remove", "mri": "8:orgid:a"}));
    let list = d["userDelegates"]["delegates"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["userMri"], "8:orgid:b");

    let same = delegation_change(&d, &json!({"op": "unknown"}));
    assert_eq!(same, d);
}

/// Editor's critique options and autocorrect languages are kept as JSON
/// strings; without them: no overrides, and your first language.
#[test]
fn editor_options_read_from_settings() {
    let mut map = serde_json::Map::new();
    let languages = ["en-US".to_string(), "de-DE".to_string()];
    assert_eq!(editor_critique_values(&map), json!({}));
    assert_eq!(editor_autocorrect_languages(&map, &languages), ["en-US"]);
    assert!(editor_autocorrect_languages(&map, &[]).is_empty());

    map.insert(
        "editorCritiques".into(),
        json!(json!({"en-US": {"Grammar": "0"}}).to_string()),
    );
    map.insert("editorAutoCorrect".into(), json!(r#"["de-DE"]"#));
    assert_eq!(
        editor_critique_values(&map),
        json!({"en-US": {"Grammar": "0"}})
    );
    assert_eq!(editor_autocorrect_languages(&map, &languages), ["de-DE"]);

    map.insert("editorCritiques".into(), json!("{broken"));
    map.insert("editorAutoCorrect".into(), json!(5));
    assert_eq!(editor_critique_values(&map), json!({}));
    assert_eq!(editor_autocorrect_languages(&map, &languages), ["en-US"]);
}

/// Regional formats: following the OS unless "false", your formats, and
/// the app language (the locale's when unset).
#[test]
fn regional_choice_reads_the_settings() {
    let mut map = serde_json::Map::new();
    let c = regional_choice(&map);
    assert!(c.follow_os);
    assert_eq!(c.app_language, app_locale().to_lowercase());
    assert_eq!(c.date_format, "");
    map.insert("regionalFollowOs".into(), json!("false"));
    map.insert("appLanguage".into(), json!("de-de"));
    map.insert("regionalDateFormat".into(), json!("dd.MM.yyyy"));
    map.insert("regionalTimeFormat".into(), json!("HH:mm"));
    let c = regional_choice(&map);
    assert!(!c.follow_os);
    assert_eq!(c.app_language, "de-de");
    assert_eq!(c.date_format, "dd.MM.yyyy");
    assert_eq!(c.time_format, "HH:mm");
}

/// Translation settings: a chosen target is also the one known language
/// unless a known list is saved; the mode is parsed.
#[test]
fn translation_settings_read_from_settings() {
    let mut map = serde_json::Map::new();
    assert_eq!(
        translation_settings_in(&map),
        api::translation::default_settings(&app_locale())
    );
    map.insert("translationTarget".into(), json!("fr"));
    let s = translation_settings_in(&map);
    assert_eq!(s.target, "fr");
    assert_eq!(s.known, ["fr"]);
    map.insert("translationKnown".into(), json!(r#"["fr","de"]"#));
    map.insert("translationMode".into(), json!("ALWAYS_TRANSLATE"));
    let s = translation_settings_in(&map);
    assert_eq!(s.known, ["fr", "de"]);
    assert_eq!(s.mode, api::translation::Mode::Always);
}

/// Chats are told from channels and posts: 19:…@… without a message id
/// that isn't a channel, and your notes.
#[test]
fn chat_ids_are_told_from_channels() {
    assert!(is_chat_id("48:notes"));
    assert!(is_chat_id("19:a_b@unq.gbl.spaces"));
    assert!(is_chat_id("19:g@thread.v2"));
    assert!(!is_chat_id("19:c@thread.tacv2"));
    assert!(!is_chat_id("19:g@thread.v2;messageid=1"));
    assert!(!is_chat_id("19:nothing"));
    assert!(!is_chat_id("8:orgid:a@x"));
    assert!(!is_chat_id(""));
}

/// A window's key names its conversation and channel.
#[test]
fn window_keys_name_their_conversation_and_channel() {
    assert_eq!(window_conversation("win:19:a@thread.v2"), "19:a@thread.v2");
    assert_eq!(window_conversation("19:a@thread.v2"), "19:a@thread.v2");
    assert_eq!(
        window_channel("win:19:c@thread.tacv2;messageid=5"),
        "19:c@thread.tacv2"
    );
    assert_eq!(
        window_channel("19:c@thread.tacv2;messageid=5"),
        "19:c@thread.tacv2"
    );
    assert_eq!(window_channel(""), "");
}

/// One of OST's own call events is recognised by its path; its source ids
/// (only numbers) are read.
#[test]
fn call_event_source_ids_by_path() {
    let json = json!({"callAgentPath": "call/video/", "body": {"sourceIds": [1, "x", 3]}});
    assert_eq!(
        call_event_source_ids(&json.to_string(), "call/video/"),
        Some(vec![1, 3])
    );
    assert_eq!(
        call_event_source_ids(&json.to_string(), "call/other/"),
        None
    );
    let none = json!({"callAgentPath": "call/video/", "body": {}});
    assert_eq!(
        call_event_source_ids(&none.to_string(), "call/video/"),
        Some(vec![])
    );
    assert_eq!(call_event_source_ids("nope", "call/video/"), None);
}

/// A picture's address is swapped in the message's HTML, its edit HTML,
/// each flow part and the edit media, and nowhere else.
#[test]
fn swap_src_changes_every_copy_of_a_picture() {
    let mut m = api::messages::MessageView {
        html: r#"<img src="https://a/1"> https://a/1"#.into(),
        edit_html: r#"<img src="https://a/1">"#.into(),
        flow: vec![api::messages::FlowPart {
            html: r#"<p><img src="https://a/1"></p>"#.into(),
            ..Default::default()
        }],
        edit_media: vec![
            api::messages::ComposeMedia {
                src: "https://a/1".into(),
                ..Default::default()
            },
            api::messages::ComposeMedia {
                src: "https://a/2".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    swap_src(&mut m, "https://a/1", "file:///c/1");
    assert_eq!(m.html, r#"<img src="file:///c/1"> https://a/1"#);
    assert_eq!(m.edit_html, r#"<img src="file:///c/1">"#);
    assert_eq!(m.flow[0].html, r#"<p><img src="file:///c/1"></p>"#);
    assert_eq!(m.edit_media[0].src, "file:///c/1");
    assert_eq!(m.edit_media[1].src, "https://a/2");
}

/// Only an `<img>`'s own src is swapped: a sender's words reading
/// `src="ost-emoticon:smile"`, or another attribute ending in `src`, keep
/// what they said (TASK-0582).
#[test]
fn swap_src_changes_only_a_pictures_own_src() {
    let html = concat!(
        r#"<p>src="ost-emoticon:smile" &lt;img src="ost-emoticon:smile"&gt;</p>"#,
        r#"<img data-src="ost-emoticon:smile" src="ost-emoticon:wink" alt="src=&quot;ost-emoticon:smile&quot;">"#,
        r#"<img alt="x" src="ost-emoticon:smile">"#
    );
    assert_eq!(
        swap_img_src(html, "ost-emoticon:smile", "file:///c/s\"1.png"),
        concat!(
            r#"<p>src="ost-emoticon:smile" &lt;img src="ost-emoticon:smile"&gt;</p>"#,
            r#"<img data-src="ost-emoticon:smile" src="ost-emoticon:wink" alt="src=&quot;ost-emoticon:smile&quot;">"#,
            r#"<img alt="x" src="file:///c/s&quot;1.png">"#
        )
    );
}

/// With connected experiences allowed (no policy here), a draft's GIF
/// stand-ins get their kept address back; real GIFs stay.
#[test]
fn giphy_stand_ins_come_back_when_allowed() {
    assert!(teams_cli::policy::current().connected_experiences_allowed());
    let blocked = format!("{}0", api::messages::BLOCKED_GIF_SRC);
    let html = format!(r#"<p>hi</p><img src="{blocked}">"#);
    let media = vec![
        json!({"kind": "gif", "src": blocked, "url": "https://media.giphy.com/a.gif?x=1&y=2"}),
        json!({"kind": "gif", "src": "https://media.giphy.com/b.gif", "url": "https://media.giphy.com/b.gif"}),
        json!({"kind": "emoji", "src": "x"}),
        json!({"kind": "gif", "src": format!("{}1", api::messages::BLOCKED_GIF_SRC), "url": "ftp:insecure"}),
    ];
    let (html, media) = without_giphy(&html, &media);
    assert_eq!(
        html,
        r#"<p>hi</p><img src="https://media.giphy.com/a.gif?x=1&amp;y=2">"#
    );
    assert_eq!(media[0]["src"], "https://media.giphy.com/a.gif?x=1&y=2");
    assert_eq!(media[1]["src"], "https://media.giphy.com/b.gif");
    assert_eq!(media[2]["src"], "x");
    // Not an https address: it stays a stand-in.
    assert_eq!(
        media[3]["src"],
        format!("{}1", api::messages::BLOCKED_GIF_SRC)
    );
}

/// A draft's GIFs go and come back only as an `<img>`'s own `src`: not the
/// same text in a link, the words or `data-src`; and only from Giphy's
/// media hosts as Qt reads them, escaped as an attribute value (release
/// candidate 3 M-13).
#[test]
fn draft_gif_stand_ins_touch_only_image_sources() {
    let url = "https://media.giphy.com/media/x/giphy.gif?a=1&b=2";
    let esc = url.replace('&', "&amp;");
    let html = format!(
        r#"<p>see {esc} <a href="{esc}">{esc}</a><img data-src="{esc}" src="{esc}" width="10"></p>"#
    );
    let media = vec![json!({"kind": "gif", "src": url, "url": url})];
    let (masked, m) = gif_stand_ins(&html, &media, false);
    let blocked = format!("{}0", api::messages::BLOCKED_GIF_SRC);
    assert!(
        masked.contains(&format!(
            r#"<img data-src="{esc}" src="{blocked}" width="10">"#
        )),
        "{masked}"
    );
    assert_eq!(masked.matches(esc.as_str()).count(), 4, "{masked}");
    assert_eq!(m[0]["src"], blocked);
    let (back, m) = gif_stand_ins(&masked, &m, true);
    assert_eq!(back, html);
    assert_eq!(m[0]["src"], url);
    // A kept address that isn't a Giphy picture as Qt reads it, or that
    // would break out of the attribute, stays a stand-in.
    for bad in [
        r"https://media.giphy.com\@evil.example/a.gif",
        "https://evil.example/a.gif",
        "https://media.giphy.com:8443/a.gif",
        "https://x@media.giphy.com/a.gif",
    ] {
        let kept = vec![json!({"kind": "gif", "src": blocked, "url": bad})];
        let (h, m) = gif_stand_ins(&masked, &kept, true);
        assert_eq!(h, masked, "{bad}");
        assert_eq!(m[0]["src"], blocked, "{bad}");
    }
    let quote =
        vec![json!({"kind": "gif", "src": blocked, "url": "https://media.giphy.com/a.gif?q=\"x"})];
    let (h, _) = gif_stand_ins(&format!(r#"<img src="{blocked}">"#), &quote, true);
    assert!(!h.contains("\"x"), "{h}");
}

/// Presences are refreshed in any case of the MRI; only a change gives a
/// new map.
#[test]
fn presences_refresh_only_on_change() {
    let people = json!({"8:orgid:A": "Available", "8:orgid:b": "Away"}).to_string();
    let changed = refreshed_presences(
        &people,
        [("8:orgid:a", "Busy"), ("8:orgid:zzz", "Offline")].into_iter(),
    )
    .expect("a change");
    let v: serde_json::Value = serde_json::from_str(&changed).unwrap();
    assert_eq!(v, json!({"8:orgid:A": "Busy", "8:orgid:b": "Away"}));
    assert_eq!(
        refreshed_presences(&people, [("8:orgid:B", "Away")].into_iter()),
        None
    );
    assert_eq!(refreshed_presences("[]", std::iter::empty()), None);
}

/// TASK-1020: a clip's message is the clip's card, then the box's text as
/// it goes without a clip: its inline code, quote and code block, its
/// mention and custom emoji, and a picture in its place.
#[test]
fn a_clips_message_keeps_the_texts_formats() {
    use teams_cli::api::messages::{ComposeMedia, compose_media_html, teams_html_with_media};
    let url = "https://us-api.asm.skype.com/v1/objects/0-wus-d1-clip/views/video";
    let clip =
        json!({ "id": "0-wus-d1-clip", "url": url, "duration": 4.0, "width": 640, "height": 360 });
    let party = ComposeMedia {
        kind: "custom".into(),
        src: "https://e/custom/party.png".into(),
        id: "party;doc-1".into(),
        title: "party".into(),
        url: "https://e/custom/party/views/imgt2_anim".into(),
        ..Default::default()
    };
    let pic = ComposeMedia {
        kind: "pasted".into(),
        src: "file:///tmp/ost1020-pic.png".into(),
        id: "0-wus-d1-pic".into(),
        url: "https://us-api.asm.skype.com/v1/objects/0-wus-d1-pic/views/imgo".into(),
        width: 64,
        height: 48,
        ..Default::default()
    };
    let text = |at: &str| {
        format!(
            "<p>run <code>cargo test</code> with <a href=\"mention:8:orgid:ann#p1\">Ann</a>&nbsp;<img src=\"https://e/custom/party.png\" width=\"20\" height=\"20\">{at} now</p>\
             <blockquote><p>quoted line</p></blockquote>\
             <p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">&nbsp;</p><pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>fn main() {{\n    let x = 1;\n}}</code></pre>"
        )
    };
    let (alone, alone_mentions) = teams_html_with_media(&text(""), std::slice::from_ref(&party));
    // With a clip alone, and with a clip and a picture.
    let (html, mentions, id) =
        super::chat::clip_send_html(&clip, &text(""), std::slice::from_ref(&party))
            .expect("a clip message");
    assert_eq!(id, "0-wus-d1-clip");
    // (The card first: its id is new each time.)
    let video = format!("<video src=\"{url}\"");
    assert!(
        html.find(&video)
            .is_some_and(|v| v < html.len() - alone.len()),
        "{html}"
    );
    assert!(html.ends_with(&alone), "{html}");
    assert_eq!(mentions, alone_mentions);
    for part in [
        "<code>cargo test</code>",
        "<blockquote><p>quoted line</p></blockquote>",
        "<pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>fn main() {\n    let x = 1;\n}</code></pre>",
        "itemtype=\"http://schema.skype.com/Mention\"",
        "itemtype=\"http://schema.skype.com/CustomEmoji\"",
    ] {
        assert!(html.contains(part), "{part} in {html}");
    }
    let at = "<img src=\"file:///tmp/ost1020-pic.png\" width=\"64\" height=\"48\">";
    let (html, _, _) =
        super::chat::clip_send_html(&clip, &text(at), &[party, pic.clone()]).unwrap();
    let shown = compose_media_html(&pic);
    assert!(
        html.ends_with(&alone.replacen(" now", &format!("{shown} now"), 1)),
        "{html}"
    );
    assert!(shown.contains("width=\"64\" height=\"48\""), "{shown}");
}

/// A recorded clip's message: only for a media store clip with a safe id,
/// sized from the clip (Teams' defaults otherwise).
#[test]
fn clip_messages_need_a_media_store_clip() {
    let url = "https://us-api.asm.skype.com/v1/objects/0-wus-d1-abc/views/video";
    let (html, id) = clip_message_html(&json!({
        "id": "0-wus-d1-abc", "url": url, "duration": 12.5, "width": 640, "height": 360,
    }))
    .expect("a clip message");
    assert_eq!(id, "0-wus-d1-abc");
    assert!(
        html.contains(
            r#"<video src="https://us-api.asm.skype.com/v1/objects/0-wus-d1-abc/views/video""#
        ),
        "{html}"
    );
    assert!(html.contains(r#"width="640" height="360""#), "{html}");
    // Without a size: Teams' 1280×720.
    let (html, _) = clip_message_html(&json!({"id": "abc", "url": url})).unwrap();
    assert!(html.contains(r#"width="1280" height="720""#), "{html}");

    for bad in [
        json!({"id": "", "url": url}),
        json!({"id": "a/b", "url": url}),
        json!({"id": "x\"y", "url": url}),
        json!({"id": "abc", "url": "https://example.com/v1/objects/abc"}),
        json!({"id": "abc", "url": "https://us-api.asm.skype.com/other/abc"}),
        json!({"id": "abc"}),
    ] {
        assert_eq!(clip_message_html(&bad), None, "{bad}");
    }
}

/// "1 file was downloaded." in either namespace without a catalogue.
#[test]
fn file_downloaded_counts_one_file() {
    assert_eq!(file_downloaded(true), "1 file was downloaded.");
    assert_eq!(file_downloaded(false), "1 file was downloaded.");
}

/// Screen sharing's kinds by name.
#[test]
fn share_sources_by_name() {
    use teams_cli::calling::screencast::Source;
    assert_eq!(share_source_name(Source::Screen), "screen");
    assert_eq!(share_source_name(Source::Window), "window");
    assert_eq!(share_source_name(Source::Any), "any");
}

/// The pages' harness guard is there in a harness run only: a normal run
/// gets no script (TASK-0841).
#[test]
fn the_pages_harness_guard_is_for_harness_runs_only() {
    assert_eq!(harness_guard_source(false, &[], "k"), "");
    let s = harness_guard_source(
        true,
        &["ost.personal.x@outlook.example".to_string()],
        "k\"1",
    );
    assert!(s.contains("OST harness: refused"), "{s}");
    // (The extra test accounts in place of the placeholder.)
    assert!(!s.contains("__OST_HARNESS_ACCOUNTS__"));
    assert!(
        s.contains(r#"const EXTRA = ["ost.personal.x@outlook.example"];"#),
        "{s}"
    );
    // (The key its host's answers are signed with, quoted: TASK-0844.)
    assert!(!s.contains("__OST_HARNESS_KEY__"));
    assert!(s.contains(r#"const KEY = "k\"1";"#), "{s}");
}

/// The page guard's question reaches OST in a test-harness build only
/// (TASK-0844): the backend's "harnessCheck" request is compiled into
/// that build alone, so in a release build the name is unknown, as any
/// other; and WebApp tells the host to relay it only when OST says the
/// guard is on.
#[test]
fn the_page_guards_question_is_known_to_test_harness_builds_only() {
    let host = include_str!("backend_app_host.rs");
    let arm = host
        .find("\"harnessCheck\" => {")
        .expect("the harnessCheck request");
    let before: Vec<&str> = host[..arm].lines().rev().take(3).collect();
    assert!(
        before
            .iter()
            .any(|l| l.trim() == "#[cfg(feature = \"test-harness\")]"),
        "{before:?}"
    );
    assert_eq!(host.matches("\"harnessCheck\" =>").count(), 1);
    assert!(host.contains(
        "cfg!(feature = \"test-harness\") && teams_cli::api::harness_guard::harness_run()"
    ));
    let web_app = include_str!("../qml/WebApp.qml");
    assert!(web_app.contains("harnessGuard: Backends.appHost.harnessGuardOn()"));
}

/// The media gate script carries its key, quoted, in place of the
/// placeholder; the allow script calls it with the same key.
#[test]
fn media_gate_scripts_carry_the_key() {
    let gate = media_gate_source("k\"1");
    assert!(!gate.contains("\"__OST_MEDIA_KEY__\""));
    assert!(gate.contains(r#""k\"1""#));
    assert_eq!(
        media_allow_source("abc", &json!({ "domains": ["a.example"] })),
        r#"typeof window.__ostMediaAllow === "function" && window.__ostMediaAllow("abc", {"domains":["a.example"]});"#
    );
}

/// The media gate opens only on the pages the permission handler would
/// let have the camera: the app's valid domains, and Microsoft's services
/// for Microsoft's own apps only.
#[test]
fn media_origin_rules_follow_the_apps_facts() {
    let mut f = teams_cli::api::app_host::AppFacts {
        valid_domains: vec!["app.contoso.com".into(), "*.contoso.net".into()],
        ..Default::default()
    };
    assert_eq!(
        media_origin_rules(&f),
        json!({ "domains": ["app.contoso.com", "*.contoso.net"] })
    );
    f.microsoft_owned = true;
    let r = media_origin_rules(&f);
    let ms = &r["microsoft"];
    assert_eq!(ms["tld"], "microsoft");
    assert!(
        ms["domains"]
            .as_array()
            .unwrap()
            .contains(&json!("sharepoint.com"))
    );
    assert!(
        ms["hosts"]
            .as_array()
            .unwrap()
            .contains(&json!("graph.microsoft.com"))
    );
}

/// The engine runtime has 4 to 8 workers.
#[test]
fn engine_workers_are_bounded() {
    let n = engine_workers();
    assert!((4..=8).contains(&n), "{n}");
}

/// The post composer's fields: strings, sizes, Threads, and only channels
/// (`@thread.tacv2`, or a legacy `@thread.skype` one for the teams list to
/// settle) to cross-post to.
#[test]
fn next_post_reads_the_composer() {
    let p = NextPost::from_json(
        &json!({
            "subject": "Q3", "title": "Big news", "theme": "blue",
            "image": "/tmp/b.png", "imageWidth": 1200, "imageHeight": 300,
            "threads": true, "replyPermission": "AuthorAndOwners",
            "crossPost": ["19:a@thread.tacv2", "19:chat@thread.v2", 5, "19:b@thread.tacv2", "19:l@thread.skype"],
        })
        .to_string(),
    )
    .expect("a post");
    assert_eq!(
        (p.subject.as_str(), p.title.as_str(), p.theme.as_str()),
        ("Q3", "Big news", "blue")
    );
    assert_eq!(
        (p.image.as_str(), p.image_w, p.image_h),
        ("/tmp/b.png", 1200, 300)
    );
    assert!(p.threads);
    assert_eq!(p.reply_permission, "AuthorAndOwners");
    assert_eq!(
        p.cross_post,
        [
            "19:a@thread.tacv2",
            "19:b@thread.tacv2",
            "19:l@thread.skype"
        ]
    );

    let empty = NextPost::from_json("{}").unwrap();
    assert_eq!(empty.subject, "");
    assert_eq!((empty.image_w, empty.image_h), (0, 0));
    assert!(!empty.threads && empty.cross_post.is_empty());
    assert!(NextPost::from_json("nope").is_none());
}

/// A failed app load waits a minute before the next try.
#[test]
fn app_loads_back_off_after_a_failure() {
    let b = AppLoadBackoff::new();
    assert!(b.may_retry());
    b.note_failure();
    assert!(!b.may_retry());
    *b.0.lock().unwrap() =
        Some(std::time::Instant::now() - AppLoadBackoff::WAIT - std::time::Duration::from_secs(1));
    assert!(b.may_retry());
}

/// A shown translation replaces the message's text (Done) or marks it
/// failed; a hidden one (See original) leaves it; your own messages get no
/// suggestion.
#[test]
fn shown_translations_replace_the_text() {
    let chat = "19:translations-test@thread.v2";
    let msg = |id: &str| api::messages::MessageView {
        id: id.into(),
        html: "<p>Hallo</p>".into(),
        text: "Hallo".into(),
        mine: true,
        ..Default::default()
    };
    let done = api::msgactions::Translation {
        status: "Done".into(),
        content: "<p>Hello <b>there</b></p>".into(),
        detected_language: "de".into(),
    };
    let failed = api::msgactions::Translation {
        status: "UnknownError".into(),
        content: String::new(),
        detected_language: String::new(),
    };
    {
        let mut t = translations().lock().unwrap();
        t.insert((chat.into(), "1".into()), (done.clone(), true));
        t.insert((chat.into(), "2".into()), (failed, true));
        t.insert((chat.into(), "3".into()), (done, false));
    }
    let mut timeline = vec![msg("1"), msg("2"), msg("3"), msg("4")];
    apply_translations(chat, &mut timeline);
    assert!(timeline[0].translated);
    assert_eq!(timeline[0].translated_from, "de");
    assert_eq!(timeline[0].text, "Hello there");
    assert!(timeline[0].html.contains("Hello"), "{}", timeline[0].html);
    assert!(!timeline[1].translated && timeline[1].translation_failed);
    for m in &timeline[2..] {
        assert!(!m.translated && !m.translation_failed);
        assert_eq!(m.text, "Hallo");
        assert_eq!(m.suggest_translation, "");
    }
}

/// A transfer's new call and a replacement take over the mute of the
/// call they replace (the answered one first), and start unmuted only
/// when that call was unmuted or there was none.
#[test]
fn a_call_taking_over_keeps_the_mute() {
    assert!(carried_mute(Some(true), None));
    assert!(carried_mute(None, Some(true)));
    assert!(carried_mute(Some(true), Some(false)));
    assert!(!carried_mute(Some(false), Some(true)));
    assert!(!carried_mute(Some(false), None));
    assert!(!carried_mute(None, None));
}

#[test]
fn office_files_by_extension() {
    assert!(is_office_file("Plan.DOCX"));
    assert!(is_office_file("a.b.xlsx"));
    assert!(is_office_file("deck.pptx"));
    assert!(!is_office_file("notes.txt"));
    assert!(!is_office_file("docx"));
    assert!(!is_office_file(""));
}

/// Open in desktop app hands the desktop's app only Office files.
#[test]
fn open_in_desktop_app_takes_office_files_only() {
    assert!(desktop_office_file("Plan.docx"));
    assert!(desktop_office_file("Budget.XLSX"));
    for name in [
        "payload.desktop",
        "run.sh",
        "page.html",
        "app.AppImage",
        "notes.pdf",
        ".docx",
        "docx",
    ] {
        assert!(!desktop_office_file(name), "{name}");
    }
}

/// The device counts as low-end by its processors and memory, as
/// is_low_end decides.
#[test]
fn low_end_by_this_machines_resources() {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mem_kb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|m| {
            m.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .unwrap_or(u64::MAX);
    assert_eq!(low_end_device(), is_low_end(cores, mem_kb));
}

/// A time zone name always comes back ($TZ's without its colon, the
/// zoneinfo link's, or UTC).
#[test]
fn the_system_time_zone_is_named() {
    let tz = system_time_zone();
    assert!(!tz.is_empty());
    assert!(!tz.starts_with(':'));
    assert!(!tz.contains("zoneinfo/"), "{tz}");
}

/// Qt's translator asks with C strings: null ones and strings with no
/// translation (no catalogue here) give 0, and Qt keeps its English.
#[test]
fn the_translator_hook_answers_nothing_without_a_catalogue() {
    let mut buf = [0u8; 16];
    let out: *mut core::ffi::c_char = buf.as_mut_ptr().cast();
    // SAFETY: NUL-terminated literals and a buffer of the length given;
    // the null pointers are what's tested.
    unsafe {
        assert_eq!(
            ost_i18n_lookup(std::ptr::null(), c"".as_ptr(), -1, out, 16),
            0
        );
        assert_eq!(
            ost_i18n_lookup(c"Chat".as_ptr(), std::ptr::null(), -1, out, 16),
            0
        );
        assert_eq!(
            ost_i18n_lookup(c"Chat".as_ptr(), c"".as_ptr(), 2, out, 16),
            0
        );
        // Not UTF-8.
        assert_eq!(
            ost_i18n_lookup(c"\xff".as_ptr(), c"".as_ptr(), -1, std::ptr::null_mut(), 0),
            0
        );
    }
    assert_eq!(buf, [0u8; 16]);
}

/// A Teams link before the window exists waits for it (the newest one).
#[test]
fn a_teams_link_waits_for_the_window() {
    request_open_link("msteams:/l/chat/0/0?users=a".into());
    request_open_link("https://teams.microsoft.com/l/meetup-join/x".into());
    assert_eq!(
        TEAMS_LINK.lock().unwrap().as_deref(),
        Some("https://teams.microsoft.com/l/meetup-join/x")
    );
    *TEAMS_LINK.lock().unwrap() = None;
    // No window: the other requests do nothing.
    request_activate();
    request_open_chat("19:a@thread.v2".into(), "A".into());
    assert!(TEAMS_LINK.lock().unwrap().is_none());
}

/// A finished download gets the name picked for it; if it can't be
/// moved, or nothing was picked, it stays where it was saved.
#[test]
fn downloads_are_placed_where_picked() {
    let dir = std::env::temp_dir().join(format!("ost-place-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("report.pdf");
    std::fs::write(&saved, b"pdf").unwrap();
    assert_eq!(place_download(saved.clone(), None), saved);
    assert_eq!(place_download(saved.clone(), Some(&saved)), saved);
    let picked = dir.join("Q3 report.pdf");
    assert_eq!(place_download(saved.clone(), Some(&picked)), picked);
    assert_eq!(std::fs::read(&picked).unwrap(), b"pdf");
    assert!(!saved.exists());
    // A target in a folder that isn't there: kept as saved.
    let nowhere = dir.join("missing").join("x.pdf");
    assert_eq!(place_download(picked.clone(), Some(&nowhere)), picked);
    assert!(picked.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Cache paths take only safe ids and qualities.
#[test]
fn cache_paths_refuse_unsafe_names() {
    let p = clip_cache_path("0-wus-d1-abc", "").unwrap();
    assert!(
        p.ends_with("ost/videos/0-wus-d1-abc.mp4"),
        "{}",
        p.display()
    );
    let p = clip_cache_path("abc", "720p_hd").unwrap();
    assert!(p.ends_with("ost/videos/abc-720p_hd.mp4"), "{}", p.display());
    for (id, q) in [
        ("", ""),
        ("../x", ""),
        ("a b", ""),
        ("abc", "../x"),
        ("abc", "a-b"),
    ] {
        assert!(clip_cache_path(id, q).is_err(), "{id} {q}");
    }
    let e = custom_emoji_path("1-ab2").unwrap();
    assert!(e.ends_with("ost/custom-emoji/1-ab2"), "{}", e.display());
    assert_eq!(custom_emoji_path(""), None);
    assert_eq!(custom_emoji_path("../x"), None);
    assert_eq!(custom_emoji_cached("../x"), None);
}

/// The report's details file is the reporter's alone, written over.
#[test]
fn feedback_details_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("ost-feedback-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    save_feedback_details(&dir, "first").unwrap();
    save_feedback_details(&dir, "details").unwrap();
    let file = dir.join(teams_cli::feedback::DETAILS_FILE);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "details");
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(save_feedback_details(&dir.join("missing"), "x").is_err());
    // A symlink in the file's place is not written through.
    let linked = dir.join("linked");
    std::fs::create_dir_all(&linked).unwrap();
    let target = dir.join("elsewhere.txt");
    std::fs::write(&target, "untouched").unwrap();
    std::os::unix::fs::symlink(&target, linked.join(teams_cli::feedback::DETAILS_FILE)).unwrap();
    assert!(save_feedback_details(&linked, "x").is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "untouched");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The web profile and its folders are this profile's own; OST's cache
/// folders are under its cache.
#[test]
fn web_storage_is_per_profile() {
    let name = web_storage_name();
    match teams_cli::config::profile() {
        Some(p) => assert_eq!(name, format!("ost-apps-{p}")),
        None => assert_eq!(name, "ost-apps"),
    }
    for d in web_storage_dirs() {
        assert!(d.to_string_lossy().contains(&name), "{}", d.display());
    }
    assert!(ost_cache_dir().ends_with("ost"));
    // (This profile's own folder: TASK-0996.)
    let base = feedback_base().unwrap();
    assert!(base.ends_with("feedback"));
    assert!(base.to_string_lossy().contains("/ost/accounts/"));
    // Only a report folder made there counts as one (C: never the working
    // folder, never a path out of it).
    assert!(is_feedback_dir(&base.join("2026-12-22 10-00-00")));
    assert!(!is_feedback_dir(&base));
    assert!(!is_feedback_dir(&base.join("..")));
    assert!(!is_feedback_dir(&base.join("a/b")));
    assert!(!is_feedback_dir(std::path::Path::new("")));
    assert!(!is_feedback_dir(std::path::Path::new("/tmp/x")));
    assert_eq!(local_open_roots()[0], ost_cache_dir());
    assert!(cache_base().ends_with("ost"));
}

/// A state file is per profile.
#[test]
fn state_files_are_per_profile() {
    let dir = std::path::Path::new("/state");
    assert_eq!(
        profile_state_path(dir, "drafts", None),
        dir.join("drafts.json")
    );
    assert_eq!(
        profile_state_path(dir, "drafts", Some("test2")),
        dir.join("drafts-test2.json")
    );
}

/// A file QML names is taken from OST's own folder only as the file
/// system resolves it: `..` and links out of the folder don't pass.
#[cfg(unix)]
#[test]
fn files_inside_a_folder_are_resolved_not_read_as_text() {
    let root = std::env::temp_dir().join(format!("ost-file-inside-{}", std::process::id()));
    let (dir, outside) = (root.join("ost/recordings"), root.join("secret.txt"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&outside, b"s").unwrap();
    std::fs::write(dir.join("clip.mp4"), b"v").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("link.mp4")).unwrap();
    let inside = |p: &std::path::Path| file_inside(&p.display().to_string(), Some(dir.clone()));
    let real = std::fs::canonicalize(dir.join("clip.mp4")).unwrap();
    assert_eq!(inside(&dir.join("clip.mp4")), Some(real.clone()));
    assert_eq!(
        file_inside(
            &format!("file://{}", dir.join("clip.mp4").display()),
            Some(dir.clone())
        ),
        Some(real)
    );
    // Out by `..` (lexically still "under" the folder), or by a link.
    assert_eq!(inside(&dir.join("../../secret.txt")), None);
    assert_eq!(inside(&dir.join("link.mp4")), None);
    // Another folder that happens to end in ost/recordings.
    let other = root.join("x/ost/recordings");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("clip.mp4"), b"v").unwrap();
    assert_eq!(inside(&other.join("clip.mp4")), None);
    // The folder itself, a missing file, relative paths, no folder.
    assert_eq!(inside(&dir), None);
    assert_eq!(inside(&dir.join("none.mp4")), None);
    assert_eq!(file_inside("clip.mp4", Some(dir.clone())), None);
    assert_eq!(
        file_inside(&dir.join("clip.mp4").display().to_string(), None),
        None
    );
    std::fs::remove_dir_all(&root).unwrap();
}

/// A folder upload takes the folder's own files and folders, not what
/// its symbolic links point to; and it has a depth limit.
#[cfg(unix)]
#[test]
fn folder_uploads_skip_links() {
    let root = std::env::temp_dir().join(format!("ost-upload-tree-{}", std::process::id()));
    let (dir, outside) = (root.join("pick"), root.join("outside"));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(dir.join("a.txt"), b"a").unwrap();
    std::fs::write(outside.join("secret.txt"), b"s").unwrap();
    std::os::unix::fs::symlink(outside.join("secret.txt"), dir.join("link.txt")).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("linked-folder")).unwrap();
    // A link back to the folder itself (a loop).
    std::os::unix::fs::symlink(&dir, dir.join("sub").join("loop")).unwrap();
    assert_eq!(
        upload_entries(&dir).unwrap(),
        [(dir.join("a.txt"), false), (dir.join("sub"), true)]
    );
    assert!(upload_entries(&dir.join("sub")).unwrap().is_empty());
    std::fs::remove_dir_all(&root).unwrap();
}

/// App catalog icons reach QML only as https addresses.
#[test]
fn catalog_icons_are_https_or_none() {
    let cdn = "https://statics.teams.cdn.office.net/app/icon.png";
    assert_eq!(https_icon(cdn), cdn);
    assert_eq!(
        https_icon("HTTPS://x.example/i.png"),
        "HTTPS://x.example/i.png"
    );
    for bad in [
        "file:///home/user/.ssh/id_rsa",
        "http://x.example/i.png",
        "qrc:/icons/app.svg",
        "data:image/svg+xml,<svg/>",
        "image://provider/x",
        "https:",
        "",
    ] {
        assert_eq!(https_icon(bad), "", "{bad}");
    }
}

/// Signing out removes the first account's state files (outbox, drafts,
/// answered requests) as removing an added profile does, and only its
/// own: another profile's stay.
#[test]
fn sign_out_removes_only_this_profiles_state_files() {
    let dir = std::env::temp_dir().join(format!("ost-state-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let names = [
        "outbox.json",
        "drafts.json",
        "chat-requests.json",
        "outbox-test2.json",
        "drafts-test2.json",
        "chat-requests-test2.json",
        "desktop.json",
    ];
    for n in names {
        std::fs::write(dir.join(n), b"[]").unwrap();
    }
    remove_state_files_in(&dir, None);
    let mut left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            "chat-requests-test2.json",
            "desktop.json",
            "drafts-test2.json",
            "outbox-test2.json"
        ]
    );
    // Missing files are fine (a second sign-out, or nothing kept yet).
    remove_state_files_in(&dir, None);
    remove_state_files_in(&dir, Some("test2"));
    let left = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(left, 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Codex on #870 (security): signing out with a chat open whose box has a
/// quote, delivery option or schedule set. Sign-out removes drafts.json,
/// then the window leaves the chat, and the box keeps its options in the
/// chat's draft (keep_draft_options) and saves its text (store_draft):
/// neither may find the signed-out account's drafts, nor write drafts.json
/// again, which the next account to sign in here would be shown. Once
/// someone signs in, drafts are written again.
#[test]
fn signing_out_with_a_draft_open_doesnt_write_drafts_again() {
    let dir = std::env::temp_dir().join(format!("ost-drafts-sealed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("drafts.json");
    let chat = "19:sealed-a-0978@thread.v2";
    let draft = |text: &str| Draft {
        text: text.into(),
        time: 7,
        ..Default::default()
    };
    let mut drafts = Some(HashMap::from([(
        chat.to_string(),
        draft("A's unsent text"),
    )]));
    save_drafts_at(&path, drafts.as_ref().unwrap()).unwrap();
    assert!(path.exists());
    // Sign-out: the state files go (forget_signed_out_account_state), then
    // the drafts in memory, before the window leaves its chat.
    std::fs::remove_file(&path).unwrap();
    seal_drafts(&mut drafts);
    // The window leaves its chat: the box's options find no draft to keep
    // them in, and its text saved, as store_draft does, isn't written.
    let all = drafts.as_mut().unwrap();
    assert!(all.get_mut(chat).is_none());
    let options =
        json!({ "quote": null, "importance": "urgent", "scheduleAt": 1_900_000_000_000_i64 });
    assert!(
        !all.get_mut(chat)
            .is_some_and(|d| chat::keep_options_in_draft(d, &options))
    );
    all.insert(chat.to_string(), draft("A's unsent text"));
    save_drafts_at(&path, all).unwrap();
    assert!(!path.exists(), "drafts.json written again after sign-out");
    // Signed in again: read again from that account's file, and written.
    unseal_drafts(&mut drafts);
    assert!(drafts.is_none());
    save_drafts_at(
        &path,
        &HashMap::from([(chat.to_string(), draft("B's own"))]),
    )
    .unwrap();
    assert!(path.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 0.6.1: a sign-in as another account than the one this profile kept
/// sends, drafts and answered requests for removes them (A's draft is never
/// roamed, nor A's queue sent, as B); the same account signing in again,
/// its id in another case or form, keeps every one.
#[test]
fn another_accounts_kept_state_goes_at_sign_in_and_the_same_accounts_stays() {
    use teams_cli::identity::AccountIdentity;
    let dir = std::env::temp_dir().join(format!("ost-account-switch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let a_oid = "0a0a0a0a-0000-4000-8000-00000000000a";
    let b_oid = "0b0b0b0b-0000-4000-8000-00000000000b";
    let a = AccountIdentity::work(a_oid, Some("t".into()), None, None);
    let b = AccountIdentity::work(b_oid, Some("t".into()), None, None);
    let keep = |dir: &std::path::Path| {
        for n in ["outbox.json", "drafts.json", "chat-requests.json"] {
            std::fs::write(
                dir.join(n),
                b"{\"19:x@thread.v2\":{\"text\":\"A's\",\"time\":1}}",
            )
            .unwrap();
        }
    };
    let kept = |dir: &std::path::Path| {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    let marker = |dir: &std::path::Path| std::fs::read_to_string(dir.join("account.json")).unwrap();
    let all = [
        "account.json",
        "chat-requests.json",
        "drafts.json",
        "outbox.json",
    ];
    // A signed in (state from before 0.6.1: no account recorded, A's queue).
    keep(&dir);
    assert!(!forget_another_accounts_files_in(
        &dir,
        None,
        &a,
        &[format!("8:orgid:{a_oid}")]
    ));
    assert_eq!(kept(&dir), all);
    assert!(marker(&dir).contains(&a.mri));
    // A again, its session ended: kept, whatever the case.
    let a_upper = AccountIdentity::work(&a_oid.to_uppercase(), Some("t".into()), None, None);
    assert!(!forget_another_accounts_files_in(&dir, None, &a_upper, &[]));
    assert_eq!(kept(&dir), all);
    // B signs in: A's go; B is recorded.
    assert!(forget_another_accounts_files_in(&dir, None, &b, &[]));
    assert_eq!(kept(&dir), ["account.json"]);
    assert!(marker(&dir).contains(&b.mri));
    // No account recorded: told by the queue's senders (A's, bare id).
    std::fs::remove_file(dir.join("account.json")).unwrap();
    keep(&dir);
    assert!(forget_another_accounts_files_in(
        &dir,
        None,
        &b,
        &[a_oid.to_string()]
    ));
    assert_eq!(kept(&dir), ["account.json"]);
    // No account and nothing queued (a first start): nothing goes.
    std::fs::remove_file(dir.join("account.json")).unwrap();
    keep(&dir);
    assert!(!forget_another_accounts_files_in(&dir, None, &b, &[]));
    assert_eq!(kept(&dir), all);
    // The identity not known yet (no object ID: an early start, a renewal
    // under way): nothing goes, nothing is recorded, B is told later.
    let unknown = AccountIdentity {
        object_id: String::new(),
        ..b.clone()
    };
    assert!(!forget_another_accounts_files_in(&dir, None, &unknown, &[]));
    assert!(marker(&dir).contains(b_oid), "the record stands");
    std::fs::remove_file(dir.join("account.json")).unwrap();
    assert!(!forget_another_accounts_files_in(
        &dir,
        None,
        &unknown,
        &[format!("8:orgid:{a_oid}")]
    ));
    assert_eq!(
        kept(&dir),
        ["chat-requests.json", "drafts.json", "outbox.json"],
        "kept, unrecorded"
    );
    // A personal account: its queue under its Skype ID while this sign-in
    // knows only its cid form can't be told: kept, unrecorded. Its cid
    // form, or a record of its object ID, is sure: kept and recorded.
    let personal = |mri: &str| AccountIdentity {
        kind: teams_cli::identity::AccountKind::Personal,
        mri: mri.into(),
        object_id: "00000000-0000-0000-0ca2-738c364862c6".into(),
        tenant_id: None,
        display_name: None,
        upn: None,
    };
    let early = personal("8:live:.cid.ca2738c364862c6");
    assert!(!forget_another_accounts_files_in(
        &dir,
        None,
        &early,
        &["8:live:someone_1".into()]
    ));
    assert!(!dir.join("account.json").exists());
    assert!(!forget_another_accounts_files_in(
        &dir,
        None,
        &early,
        &["8:live:.cid.ca2738c364862c6".into()]
    ));
    assert!(marker(&dir).contains("0ca2-738c364862c6"));
    let known = personal("8:live:someone_1");
    assert!(!forget_another_accounts_files_in(
        &dir,
        None,
        &known,
        &["8:live:someone_1".into()]
    ));
    assert_eq!(kept(&dir), all);
    // Another personal account (its own object ID) signing in here: goes.
    let other = AccountIdentity {
        object_id: "00000000-0000-0000-0111-111111111111".into(),
        ..personal("8:live:someone_else")
    };
    assert!(forget_another_accounts_files_in(&dir, None, &other, &[]));
    assert_eq!(kept(&dir), ["account.json"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Embedded apps' permissions: with no policy, every app keeps its saved
/// setting; Teams' core apps are told apart once their definitions said.
#[test]
fn app_permissions_without_a_policy() {
    assert!(web_permission_allowed_by_policy("any-app", "media"));
    assert!(web_permission_allowed_by_policy("any-app", "notifications"));
    assert!(!known_core_app("Core-App-Test"));
    CORE_APPS
        .lock()
        .unwrap()
        .insert("core-app-test".into(), true);
    assert!(known_core_app("Core-App-Test"));
    assert!(!setting_locked("theme"));
}

/// call_interpreter_json: the meeting's Interpreter state, our group's
/// language, how many listen in a group, your saved choices and Teams'
/// languages.
#[test]
fn interpreter_state_for_the_call_window() {
    let (language, voice, balance) = interpreter_prefs();
    {
        let mut i = interp().lock().unwrap();
        i.available = true;
        i.meeting.enabled = true;
        i.meeting.groups = vec![
            ("g1".into(), "French".into()),
            ("g2".into(), "German".into()),
        ];
        i.my_group = Some("g2".into());
        i.sources = vec![7];
        i.members.insert("a".into(), true);
        i.members.insert("b".into(), false);
        i.members.insert("c".into(), true);
        i.error = "x".into();
    }
    let v: serde_json::Value = serde_json::from_str(&interpreter_json()).unwrap();
    *interp().lock().unwrap() = Interp::default();
    assert_eq!(v["available"], true);
    assert_eq!(v["on"], true);
    assert_eq!(v["forAll"], false);
    assert_eq!(
        v["groups"],
        json!([{"id": "g1", "label": "French"}, {"id": "g2", "label": "German"}])
    );
    assert_eq!(v["myGroup"], "g2");
    assert_eq!(v["myLanguage"], "German");
    assert_eq!(v["interpreter"], json!([7]));
    assert_eq!(v["listeners"], 2);
    assert_eq!(v["error"], "x");
    assert_eq!(v["language"], language.as_str());
    assert_eq!(v["voice"], voice.as_str());
    assert!((v["balance"].as_f64().unwrap() - f64::from(balance)).abs() < 1e-6);
    let langs = v["languages"].as_array().unwrap();
    assert_eq!(
        langs.len(),
        teams_cli::calling::ai_interpreter::LANGUAGES.len()
    );
    assert!(
        langs
            .iter()
            .all(|l| l["code"].is_string() && l["name"].is_string())
    );
}

/// Set status drops repeats as Teams does, but a request that failed is
/// forgotten, so choosing the same status again sends it.
#[test]
fn a_failed_status_can_be_set_again() {
    let at = std::time::Instant::now();
    let req = |pending: bool| StatusRequest {
        status: "DoNotDisturb".into(),
        choice: "Today|".into(),
        at,
        pending,
    };
    let after = |secs: u64| at + std::time::Duration::from_secs(secs);
    let dropped = |r: Option<&StatusRequest>, status: &str, secs: u64| {
        status_request_dropped(r, status, "Today|", after(secs))
    };
    // In flight: the same, or anything within 10 s, is dropped.
    assert!(dropped(Some(&req(true)), "DoNotDisturb", 0));
    assert!(dropped(Some(&req(true)), "Away", 5));
    assert!(!dropped(Some(&req(true)), "Away", 11));
    // Set: the same within 300 s is dropped, another status isn't.
    assert!(dropped(Some(&req(false)), "DoNotDisturb", 100));
    assert!(!dropped(Some(&req(false)), "Busy", 1));
    assert!(!dropped(Some(&req(false)), "DoNotDisturb", 301));
    // Failed (forgotten): sent again at once.
    assert!(!dropped(None, "DoNotDisturb", 0));
}

#[test]
fn a_busy_camera_shows_from_its_fifth_failed_start_in_the_call() {
    // A generation no other test uses.
    let g = u64::MAX - 7;
    for _ in 0..4 {
        assert!(!note_camera_start(g, true));
    }
    assert!(note_camera_start(g, true));
    // A start that works clears it; another call starts over.
    assert!(!note_camera_start(g, false));
    assert!(!note_camera_start(g, true));
    for _ in 0..4 {
        note_camera_start(g - 1, true);
    }
    assert!(note_camera_start(g - 1, true));
    assert!(!note_camera_start(g, true));
}

// backend.rs' network helpers against the engine's test server.
#[path = "backend_net_tests.rs"]
mod net_tests;

/// An urgent message's repeats are scheduled once (TASK-0811), every 2
/// minutes, 10 more times: Teams' "Recipients notified every 2 min for 20
/// min".
#[test]
fn urgent_repeats_are_claimed_once_for_twenty_minutes() {
    assert!(chat::claim_urgent_repeats("19:urgent-test@thread.v2:1"));
    assert!(!chat::claim_urgent_repeats("19:urgent-test@thread.v2:1"));
    assert!(chat::claim_urgent_repeats("19:urgent-test@thread.v2:2"));
    assert_eq!(chat::URGENT_REPEAT_EVERY.as_secs(), 120);
    assert_eq!(
        chat::URGENT_REPEAT_EVERY.as_secs() * u64::from(chat::URGENT_REPEATS),
        20 * 60
    );
}

#[test]
fn urgent_reminders_stop_when_the_message_is_withdrawn() {
    // Deleted by its sender, or edited so it's no longer urgent.
    assert!(chat::urgent_withdrawn(true, "urgent"));
    assert!(chat::urgent_withdrawn(false, "high"));
    assert!(chat::urgent_withdrawn(false, ""));
    assert!(!chat::urgent_withdrawn(false, "urgent"));
}

#[test]
fn urgent_reminders_stop_when_that_message_is_read_or_seen() {
    // Read on any device: the read position reached the message.
    assert!(chat::urgent_message_read(
        Some(1_700_000_000_500),
        "1700000000500"
    ));
    assert!(chat::urgent_message_read(
        Some(1_700_000_000_900),
        "1700000000500"
    ));
    assert!(!chat::urgent_message_read(
        Some(1_700_000_000_499),
        "1700000000500"
    ));
    assert!(!chat::urgent_message_read(None, "1700000000500"));
    assert!(!chat::urgent_message_read(Some(1), "not-a-time"));
    // The service's answer decides, whatever the chat's unread flag says
    // (a newer message sets it again after a read).
    assert!(!chat::urgent_reminder_due(Some(true), true, false, false));
    assert!(chat::urgent_reminder_due(Some(false), false, false, true));
    // The open chat in a window you aren't looking at still gets them...
    assert!(chat::urgent_reminder_due(Some(false), false, true, false));
    assert!(chat::urgent_reminder_due(None, false, true, false));
    // ...but not while you're looking at it.
    assert!(!chat::urgent_reminder_due(Some(false), true, true, true));
    assert!(!chat::urgent_reminder_due(None, true, true, true));
    // Without the service's answer: the chat's unread flag here.
    assert!(chat::urgent_reminder_due(None, true, false, true));
    assert!(!chat::urgent_reminder_due(None, false, false, false));
}

/// Codex on #740: a suggested-reply read answers only if no set was pushed
/// while it was on its way (the pushed set is newer).
#[test]
fn a_suggested_reply_read_yields_to_a_set_pushed_meanwhile() {
    assert!(chat::read_answer_still_current(3, 3));
    assert!(!chat::read_answer_still_current(3, 4));
    // Counted by chat: a push for another chat (the main window's, while
    // this one opens in its own window) doesn't outdate this chat's read.
    let (a, b) = ("19:helper-0879-a@thread.v2", "19:helper-0879-b@thread.v2");
    let asked = chat::smart_replies_pushed(a);
    chat::note_smart_replies_pushed(b);
    assert!(chat::read_answer_still_current(
        asked,
        chat::smart_replies_pushed(a)
    ));
    chat::note_smart_replies_pushed(a);
    assert!(!chat::read_answer_still_current(
        asked,
        chat::smart_replies_pushed(a)
    ));
}

/// Codex on #740: a chat in a window of its own takes its pushed suggested
/// replies too, whichever chat the main window has open.
#[test]
fn pushed_suggested_replies_reach_a_chat_in_its_own_window() {
    let mut windows = std::collections::HashMap::new();
    assert!(chat::pushed_replies_shown(
        "19:a@thread.v2",
        &windows,
        "19:a@thread.v2"
    ));
    assert!(!chat::pushed_replies_shown(
        "19:b@thread.v2",
        &windows,
        "19:a@thread.v2"
    ));
    windows.insert("win:19:a@thread.v2".to_string(), 1);
    assert!(chat::pushed_replies_shown(
        "19:b@thread.v2",
        &windows,
        "19:a@thread.v2"
    ));
    assert!(chat::pushed_replies_shown("", &windows, "19:a@thread.v2"));
    // A closed window's count left at nothing shows nothing.
    windows.insert("win:19:a@thread.v2".to_string(), 0);
    assert!(!chat::pushed_replies_shown(
        "19:b@thread.v2",
        &windows,
        "19:a@thread.v2"
    ));
}

/// TASK-0916: a chat selected again while its load is on its way doesn't
/// start another (TASK-0849's ten opens read three chats twice that way).
#[test]
fn a_second_select_of_a_chat_opening_reads_nothing_more() {
    assert!(chat::select_loads("19:a@thread.v2", None));
    assert!(!chat::select_loads(
        "19:a@thread.v2",
        Some("19:a@thread.v2")
    ));
    // Another chat's load on its way: this one loads.
    assert!(chat::select_loads("19:a@thread.v2", Some("19:b@thread.v2")));
    assert!(!chat::select_loads("", None));
}

/// TASK-0924: a meeting chat muted by your meeting-chat notification
/// settings follows them when they change, in its own RSVP mode (its
/// rsvpMode; none: v2); one whose alerts say (no settingsMute) or that you
/// muted from the menu (settingsMute null) doesn't.
#[test]
fn meeting_chats_muted_by_your_settings_follow_them() {
    let mut rows = vec![
        json!({"id": "19:meeting_a@thread.v2", "muted": false, "rsvpMode": "v2", "settingsMute": {"madeByYou": false, "rsvp": "Accepted"}}),
        json!({"id": "19:meeting_b@thread.v2", "muted": true, "rsvpMode": "v2", "settingsMute": {"madeByYou": false, "rsvp": null}}),
        json!({"id": "19:meeting_c@thread.v2", "muted": false, "rsvpMode": "v2", "settingsMute": {"madeByYou": true, "rsvp": "Accepted"}}),
        json!({"id": "19:meeting_d@thread.v2", "muted": false, "rsvpMode": "v2", "settingsMute": null}),
        json!({"id": "19:meeting_e@thread.v2", "muted": false, "rsvpMode": "v1"}),
        json!({"id": "19:meeting_f@thread.v2", "muted": true, "rsvpMode": "v1", "settingsMute": {"madeByYou": false, "rsvp": null}}),
        json!({"id": "19:meeting_g@thread.v2", "muted": true, "rsvpMode": "legacy", "settingsMute": {"madeByYou": true, "rsvp": null}}),
        json!({"id": "19:meeting_h@thread.v2", "muted": false, "settingsMute": {"madeByYou": false, "rsvp": "Tentative"}}),
    ];
    // Accepted meetings' chats muted in v2 (yours never), nothing in v1 or
    // legacy; each row by its own mode.
    let rule = |mode: api::RsvpMode, mine: bool, rsvp: Option<&str>| {
        mode == api::RsvpMode::V2 && !mine && rsvp == Some("Accepted")
    };
    assert!(remute_by_settings(&mut rows, rule));
    let muted: Vec<bool> = rows.iter().map(|c| c["muted"].as_bool().unwrap()).collect();
    assert_eq!(
        muted,
        [true, false, false, false, false, false, false, false]
    );
    // The same settings again: nothing changes.
    assert!(!remute_by_settings(&mut rows, rule));
    // Back to Teams' defaults (api's rule, nothing handed over here): v2
    // mutes the unanswered one, v1 the unanswered one, legacy yours too.
    assert!(remute_by_settings(&mut rows, api::meeting_chat_muted_in));
    let muted: Vec<bool> = rows.iter().map(|c| c["muted"].as_bool().unwrap()).collect();
    assert_eq!(muted, [false, true, false, false, false, true, true, false]);
}

// TASK-0894: a meeting chat's row once Teams' answer to a send, a join, a
// mention or the menu's unmute is written.
#[test]
fn a_woken_meeting_chat_is_shown_unmuted_and_listed_again() {
    use api::meeting_wake::{Wake, Woken};
    let mut rows = vec![
        json!({"id": "19:meeting_a@thread.v2", "muted": true, "hidden": true,
               "settingsMute": {"madeByYou": false, "rsvp": "Declined"}}),
        json!({"id": "19:meeting_b@thread.v2", "muted": true, "hidden": true,
               "settingsMute": {"madeByYou": false, "rsvp": "Declined"}}),
    ];
    let woken = |id: &str, unmute, unhide, still_hidden| Woken {
        chat_id: id.into(),
        wake: Wake { unmute, unhide },
        still_hidden,
    };
    assert!(apply_woken(
        &mut rows,
        &woken("19:meeting_a@thread.v2", true, true, false)
    ));
    assert_eq!(rows[0]["muted"], json!(false));
    assert_eq!(rows[0]["hidden"], json!(false));
    assert_eq!(rows[0]["settingsMute"], serde_json::Value::Null);
    // Listed again but hidden for another reason (Hide): still hidden;
    // only the unhide written: its mute as it was.
    assert!(apply_woken(
        &mut rows,
        &woken("19:meeting_b@thread.v2", false, true, true)
    ));
    assert_eq!(rows[1]["hidden"], json!(true));
    assert_eq!(rows[1]["muted"], json!(true));
    assert_eq!(rows[1]["settingsMute"]["rsvp"], json!("Declined"));
    // A chat with no row, or nothing written: nothing changes.
    assert!(!apply_woken(
        &mut rows,
        &woken("19:meeting_c@thread.v2", true, true, false)
    ));
    assert!(!apply_woken(
        &mut rows,
        &woken("19:meeting_b@thread.v2", false, false, false)
    ));
    assert_eq!(rows[1]["hidden"], json!(true));
}
