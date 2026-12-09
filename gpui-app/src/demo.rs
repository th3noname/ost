//! `--demo`: a backend with fixtures (the design canvas' content), no
//! network. Used for development and for screenshot checks of the design.

use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use jiff::{Timestamp, ToSpan, civil, tz::TimeZone};

use crate::engine::{Channels, Cmd, Event};
use crate::model::*;

pub fn start() -> Channels {
    crate::engine::prefs::set_demo();
    let _ = crate::engine::prefs::update(&[
        ("micDevice", Some("USB-Headset Mikrofon".into())),
        ("secondaryRinger", Some("HDMI-Ausgang".into())),
        ("videoBackground", Some("blur".into())),
        ("videoBlur", Some("portrait".into())),
    ]);
    let (cmd_tx, cmd_rx) = unbounded::<Cmd>();
    let (ev_tx, ev_rx) = unbounded::<Event>();
    std::thread::Builder::new()
        .name("ost-demo".into())
        .spawn(move || futures::executor::block_on(run(cmd_rx, ev_tx)))
        .expect("demo thread");
    Channels { cmd: cmd_tx, events: ev_rx }
}

const ME: &str = "8:orgid:me";

/// Today (local) at h:m, `days` days ago, as epoch ms.
fn at(days: i64, h: i8, m: i8) -> i64 {
    let tz = TimeZone::system();
    let today = Timestamp::now().to_zoned_datetime(tz.clone()).date();
    let d = today.checked_sub(days.days()).unwrap_or(today);
    d.at(h, m, 0, 0).to_zoned_datetime(tz).map(|z| z.timestamp().as_millisecond()).unwrap_or(0)
}

/// Monday of this week at h:m plus `day` days, as epoch ms.
fn week(day: i64, h: i8, m: i8) -> i64 {
    let tz = TimeZone::system();
    let today = Timestamp::now().to_zoned_datetime(tz.clone()).date();
    let monday = today
        .checked_sub((today.weekday().to_monday_zero_offset() as i64).days())
        .unwrap_or(today);
    let d: civil::Date = monday.checked_add(day.days()).unwrap_or(monday);
    d.at(h, m, 0, 0).to_zoned_datetime(tz).map(|z| z.timestamp().as_millisecond()).unwrap_or(0)
}

fn chats() -> Vec<Chat> {
    let c = |id: &str, name: &str, group: bool, sender: &str, preview: &str, ms: i64, unread: bool| Chat {
        id: id.into(),
        name: name.into(),
        is_group: group,
        peer: (!group).then(|| format!("8:orgid:{id}")),
        preview: Some(preview.into()),
        preview_sender: (!sender.is_empty()).then(|| sender.into()),
        activity_ms: ms,
        unread,
        ..Default::default()
    };
    let mut v = vec![
        Chat { pinned: true, member_count: Some(7), ..c("19:plattform", "Plattform-Team", true, "Jonas", "Flatpak baut wieder", at(0, 12, 10), true) },
        c("lea", "Lea Wagner", false, "", "Kannst du kurz auf den PR schauen?", at(0, 11, 40), true),
        Chat { live_call: true, ..c("19:standup", "Daily Standup", true, "", "Meeting läuft", at(0, 12, 4), false) },
        c("tim", "Tim Becker", false, "", "Danke dir!", at(1, 16, 20), false),
        Chat { preview: None, ..c("19:g1", "Bernd, Peter, Stefan, +2", true, "", "", at(0, 11, 55), false) },
        c("19:g2", "Projektgruppe Barrierefreiheit und Dokumentation der Schnittstellen 2026", true, "Bernd", "Ich habe die Übersicht mit allen offenen Punkten für das nächste Treffen vorbereitet und verteilt", at(0, 11, 20), true),
        Chat { preview: None, ..c("p-empty", "Sabine Hoffmann-Lindner-Westphal", false, "", "", at(0, 10, 30), false) },
        c("19:ops", "Ops-Bereitschaft", true, "Mara", "Übergabe an Team B", at(4, 9, 0), false),
        Chat { muted: true, ..c("19:lunch", "Mittagessen", true, "Kai", "Heute Thai?", at(5, 11, 30), false) },
    ];
    for (i, n) in ["Anna Roth", "Ben Ali", "Clara Wolf", "David Kim", "Eva Brandt", "Felix Graf"].iter().enumerate() {
        v.push(c(&format!("p{i}"), n, false, "", "Alles klar, bis später.", at(6 + i as i64, 10, 0), false));
    }
    v
}

fn teams() -> Vec<Team> {
    let ch = |team: &str, id: &str, name: &str, unread: bool, pinned: bool| Channel {
        id: id.into(),
        team_id: team.into(),
        name: name.into(),
        unread,
        pinned,
        ..Default::default()
    };
    vec![
        Team {
            id: "backend".into(),
            name: "Backend".into(),
            pinned: true,
            channels: vec![
                ch("backend", "19:be-general", "Allgemein", false, false),
                ch("backend", "19:be-releases", "releases", true, true),
                ch("backend", "19:be-reviews", "beitrag-reviews", false, false),
            ],
        },
        Team {
            id: "design".into(),
            name: "Design".into(),
            pinned: false,
            channels: vec![ch("design", "19:de-general", "allgemein", false, false)],
        },
    ]
}

fn msg(conv: &str, id: &str, sender: &str, ms: i64, html: &str) -> Message {
    Message {
        id: id.into(),
        conv: conv.into(),
        sender: sender.into(),
        sender_mri: if sender == "Du" { ME.into() } else { format!("8:orgid:{sender}") },
        mine: sender == "Du",
        time_ms: ms,
        html: html.into(),
        text: html.replace("<p>", "").replace("</p>", "\n"),
        ..Default::default()
    }
}

/// A Power Automate style card: title, facts, picture, button.
fn workflow_card() -> CardJson {
    CardJson {
        content_type: "application/vnd.microsoft.card.adaptive".into(),
        content: serde_json::json!({
            "type": "AdaptiveCard", "version": "1.5",
            "body": [
                {"type": "ColumnSet", "columns": [
                    {"type": "Column", "width": "auto", "items": [
                        {"type": "Image", "url": "https://example.invalid/aws.png", "altText": "AWS", "size": "Small", "style": "Person"}]},
                    {"type": "Column", "width": "stretch", "items": [
                        {"type": "TextBlock", "text": "Deployment **erfolgreich**", "size": "Medium", "weight": "Bolder", "wrap": true},
                        {"type": "TextBlock", "text": "Pipeline release-prod · vor 2 Minuten", "isSubtle": true, "spacing": "None", "wrap": true}]}]},
                {"type": "Container", "style": "good", "spacing": "Medium", "items": [
                    {"type": "FactSet", "facts": [
                        {"title": "Branch", "value": "main"},
                        {"title": "Commit", "value": "a1b2c3d Release-Notes ergänzt"},
                        {"title": "Dauer", "value": "4 min 12 s"}]}]},
                {"type": "Image", "url": "https://example.invalid/chart.png", "altText": "Build-Verlauf", "size": "Stretch"},
                {"type": "TextBlock", "text": "Details im [Run-Protokoll](https://example.invalid/run/1204).", "wrap": true, "size": "Small"}
            ],
            "actions": [
                {"type": "Action.OpenUrl", "title": "Run öffnen", "url": "https://example.invalid/run/1204"},
                {"type": "Action.ShowCard", "title": "Log", "card": {"type": "AdaptiveCard", "body": [
                    {"type": "TextBlock", "text": "Alle 14 Schritte grün.", "wrap": true}]}},
                {"type": "Action.Submit", "title": "Erneut ausführen"}
            ]
        }),
    }
}

fn messages(conv: &str) -> Vec<Message> {
    match conv {
        "19:plattform" => vec![
            msg(conv, "m0", "Mara Schulz", at(1, 17, 2), "<p>Morgen ist Release-Freeze, bitte alles bis 18 Uhr mergen.</p>"),
            Message {
                reactions: vec![Reaction { key: "like".into(), emoji: "👍".into(), count: 3, mine: true }, Reaction { key: "heart".into(), emoji: "❤️".into(), count: 1, mine: false }, Reaction { key: "party".into(), emoji: "🎉".into(), count: 2, mine: false }],
                ..msg(conv, "m1", "Jonas Keller", at(0, 11, 58), "<p>Flatpak baut wieder, der Cache war kaputt.</p>")
            },
            msg(conv, "m2", "Lea Wagner", at(0, 12, 2),
                "<p>Super. Für die Release-Notes:</p><pre>cargo build --release -p ost-gpui\njust flatpak</pre>"),
            msg(conv, "m3", "Du", at(0, 12, 6), "<p>Ich übernehme den <b>Changelog</b>.<br>Deadline morgen 10 Uhr?</p>"),
            msg(conv, "m4", "Jonas Keller", at(0, 12, 10),
                "<p>Passt. Ich prüfe vorher noch <code>cargo deny</code>:</p><ul><li>Lizenzen</li><li>Advisories</li></ul>"),
            Message {
                text: "Sent a card".into(),
                cards: vec![workflow_card()],
                ..msg(conv, "m5", "Shared User Workflow (AWS-Team)", at(0, 12, 14), "")
            },
        ],
        "19:be-releases" => {
            let root = Message {
                subject: Some("Hotfix 0.5.3".into()),
                reply_count: 3,
                ..msg(conv, "r0", "Mara Schulz", at(0, 10, 31),
                    "<p>Hotfix 0.5.3: Trouter-Reconnect hängt nach Suspend. Wer schaut?</p>")
            };
            let reply = |id: &str, s: &str, ms: i64, h: &str| Message { root_id: Some("r0".into()), ..msg(conv, id, s, ms, h) };
            vec![
                root,
                reply("r1", "Tim Becker", at(0, 10, 45), "<p>Repro gefunden, liegt am Timer nach Resume.</p>"),
                reply("r2", "Du", at(0, 11, 20), "<p>PR ist offen, bitte reviewen: <a href=\"https://example.invalid/pr/312\">#312</a></p>"),
                reply("r3", "Mara Schulz", at(0, 11, 52), "<p>Approved, geht heute raus.</p>"),
                Message {
                    subject: Some("Release 0.6 Planung".into()),
                    ..msg(conv, "r4", "Jonas Keller", at(1, 9, 15), "<p>Wer übernimmt welchen Teil der 0.6?</p>")
                },
            ]
        }
        "lea" => vec![msg(conv, "l1", "Lea Wagner", at(0, 11, 40), "<p>Kannst du kurz auf den PR schauen?</p>")],
        _ => vec![msg(conv, "x1", "Tim Becker", at(1, 16, 20), "<p>Danke dir!</p>")],
    }
}

fn activity() -> Vec<ActivityItem> {
    let a = |id: &str, kind, title: &str, preview: &str, context: &str, actor: &str, ms, unread, target| ActivityItem {
        id: id.into(),
        kind,
        title: title.into(),
        preview: preview.into(),
        context: context.into(),
        actor: actor.into(),
        time_ms: ms,
        unread,
        target,
    };
    let rel = Some(PaneItem::Channel { team: "backend".into(), channel: "19:be-releases".into(), thread: Some("r0".into()) });
    vec![
        a("a1", ActivityKind::Mention, "Mara Schulz hat dich erwähnt", "@Du kannst du die Release-Notes gegenlesen?", "Backend › releases", "Mara Schulz", at(0, 12, 14), true, rel.clone()),
        a("a2", ActivityKind::Reply, "Antwort von Tim Becker", "Repro gefunden, liegt am Timer nach Resume.", "Thread: Hotfix 0.5.3", "Tim Becker", at(0, 10, 45), true, rel),
        a("a3", ActivityKind::MissedCall, "Verpasster Anruf", "Lea Wagner", "Anruf", "Lea Wagner", at(0, 9, 58), true, Some(PaneItem::Chat("lea".into()))),
        a("a4", ActivityKind::Reaction, "Jonas Keller hat reagiert", "👍 auf: Ich übernehme den Changelog.", "Plattform-Team", "Jonas Keller", at(1, 15, 0), false, Some(PaneItem::Chat("19:plattform".into()))),
        a("a5", ActivityKind::AddedToTeam, "Zu Team hinzugefügt", "Design hat dich hinzugefügt", "Team Design", "Design", at(6, 9, 0), false, None),
    ]
}

fn calendar() -> Vec<CalendarEvent> {
    let e = |id: &str, subject: &str, start: i64, mins: i64, loc: &str, online: bool| CalendarEvent {
        id: id.into(),
        subject: subject.into(),
        start_ms: start,
        end_ms: start + mins * 60_000,
        location: (!loc.is_empty()).then(|| loc.into()),
        organizer: "Mara Schulz".into(),
        join_url: online.then(|| "https://teams.microsoft.com/l/meetup-join/demo".into()),
        rsvp: Rsvp::Accepted,
        ..Default::default()
    };
    let mut v = Vec::new();
    for d in 0..5 {
        v.push(e(&format!("standup{d}"), "Daily Standup", week(d, 9, 0), 30, "Online", true));
    }
    v.push(e("arch", "Architektur-Runde", week(0, 13, 0), 60, "Raum 2.14", false));
    v.push(e("lea11", "1:1 Lea", week(1, 11, 0), 60, "Online", true));
    v.push(CalendarEvent { live: true, ..e("review", "Sprint-Review", week(1, 14, 0), 60, "Online", true) });
    v.push(CalendarEvent { rsvp: Rsvp::None, show_as: ShowAs::Tentative, ..e("plan", "Release-Planung", week(2, 10, 0), 90, "Online", true) });
    v.push(e("ops", "Ops-Übergabe", week(3, 15, 0), 60, "Kanal-Meeting", true));
    v
}

fn meeting() -> Meeting {
    let p = |id: &str, name: &str, muted: bool, video: bool| Participant {
        id: id.into(),
        name: name.into(),
        muted,
        video_on: video,
        video_key: video.then(|| format!("demo-cam-{id}")),
        ..Default::default()
    };
    Meeting {
        id: "review".into(),
        title: "Sprint-Review".into(),
        conv: Some("19:standup".into()),
        started_ms: Timestamp::now().as_millisecond() - 23 * 60_000 - 41_000,
        participants: vec![
            Participant { speaking: true, ..p("tim", "Tim Becker", false, true) },
            p("mara", "Mara Schulz", false, true),
            Participant { hand_raised: true, ..p("lea", "Lea Wagner", true, true) },
            p("jonas", "Jonas Keller", true, false),
            p("me", "Du", true, false),
            p("anna", "Anna Roth", true, false),
            p("ben", "Ben Ali", true, false),
            p("clara", "Clara Wolf", true, false),
            Participant { in_lobby: true, ..p("kai", "Kai Neumann", true, false) },
        ],
        share: Some(("Mara Schulz".into(), "demo-share".into())),
        muted: true,
        captions_on: true,
        caption: Some(("Tim Becker".into(), "… und damit ist der Reconnect nach Suspend stabil, wir haben das über Nacht getestet.".into())),
        ..Default::default()
    }
}

/// Publishes synthetic frames for the demo meeting's video keys into the
/// engine's frame registry (the path the H.264 decoder uses in a call).
fn start_frames() {
    std::thread::Builder::new()
        .name("demo-frames".into())
        .spawn(|| {
            let cams = [("demo-cam-tim", 0x5FD4C4u32), ("demo-cam-mara", 0xE58AB0), ("demo-cam-lea", 0xF0A14B)];
            let mut t: u32 = 0;
            loop {
                let start = Instant::now();
                for (key, col) in cams {
                    teams_cli::calling::frames::publish(key, 320, 180, gradient(320, 180, col, t));
                }
                teams_cli::calling::frames::publish("demo-share", 1280, 720, slide(1280, 720, t));
                tracing::debug!(target: "fps", us = start.elapsed().as_micros() as u64, "demo gen");
                t = t.wrapping_add(1);
                std::thread::sleep(Duration::from_millis(33).saturating_sub(start.elapsed()));
            }
        })
        .expect("frames thread");
}

/// A synthetic camera picture for the settings view's preview.
pub fn preview_frame() {
    teams_cli::calling::frames::publish("self", 320, 180, gradient(320, 180, 0x7C9CFF, 40));
}

fn gradient(w: u32, h: u32, col: u32, t: u32) -> Vec<u8> {
    let (r, g, b) = ((col >> 16) as u8, (col >> 8) as u8, col as u8);
    let mut v = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let k = (((x + t) % w) as f32 / w as f32) * 0.5 + 0.25;
            let l = 1.0 - (y as f32 / h as f32) * 0.6;
            v[i] = (r as f32 * k * l) as u8;
            v[i + 1] = (g as f32 * k * l) as u8;
            v[i + 2] = (b as f32 * k * l) as u8;
        }
    }
    v
}

/// A fake shared document: light page with text bars.
fn slide(w: u32, h: u32, t: u32) -> Vec<u8> {
    let mut v = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let bar = (y / 40) % 3 != 2 && y > 120 && x > 120 && x < w - 120 - ((y / 40) * 37 % 300) && (y % 40) < 16;
            let title = y > 50 && y < 90 && x > 120 && x < 640;
            let cursor = x.abs_diff(300 + (t * 3) % 600) < 6 && y.abs_diff(400) < 6;
            let px = if cursor { 0x7C9CFF } else if title { 0x30343C } else if bar { 0xBFC4CC } else { 0xF4F5F7 };
            v[i] = (px >> 16) as u8;
            v[i + 1] = (px >> 8) as u8;
            v[i + 2] = px as u8;
            v[i + 3] = 255;
        }
    }
    v
}

async fn run(mut cmds: UnboundedReceiver<Cmd>, ev: UnboundedSender<Event>) {
    let send = |e: Event| {
        let _ = ev.unbounded_send(e);
    };
    send(Event::Me(Me {
        mri: ME.into(),
        name: "Du".into(),
        presence: Presence { availability: Availability::Available, ..Default::default() },
    }));
    send(Event::Conn(ConnState::Connected));
    // OST_DEMO_LOGIN=1: start signed out, to look at the sign-in screen.
    let login = std::env::var_os("OST_DEMO_LOGIN").is_some();
    let code_now = std::env::var("OST_DEMO_LOGIN").is_ok_and(|v| v == "code");
    send(Event::Session(match (login, code_now) {
        (true, true) => Session::DeviceCode { code: "K7QM-X2LP".into(), url: "https://microsoft.com/devicelogin".into() },
        (true, false) => Session::SignedOut,
        _ => Session::SignedIn,
    }));
    start_frames();
    // OST_DEMO_RING=1: a call rings instead (for screenshots of the card).
    if std::env::var_os("OST_DEMO_RING").is_some() {
        send(Event::Meeting(Some(Meeting {
            id: "ring".into(),
            title: "Mara Schulz".into(),
            phase: CallPhase::Ringing,
            is_call: true,
            incoming: Some(IncomingCall { id: "demo-ring".into(), caller: "Mara Schulz".into(), caller_mri: "8:orgid:mara".into(), video: true, group: None }),
            ..Default::default()
        })));
    } else {
        send(Event::Meeting(Some(meeting())));
    }
    let mut n = 0u64;
    while let Some(cmd) = cmds.next().await {
        match cmd {
            Cmd::Start if login => {}
            Cmd::SignIn if login => send(Event::Session(Session::DeviceCode {
                code: "K7QM-X2LP".into(),
                url: "https://microsoft.com/devicelogin".into(),
            })),
            Cmd::Start | Cmd::SignIn => send(Event::Session(Session::SignedIn)),
            Cmd::SignOut => send(Event::Session(Session::SignedOut)),
            Cmd::LoadChats => send(Event::Chats(chats())),
            Cmd::LoadTeams => send(Event::Teams(teams())),
            Cmd::LoadMessages { conv, older } => {
                let first_unread = (conv == "19:plattform").then(|| "m1".to_string());
                send(Event::Messages { messages: if older { vec![] } else { messages(&conv) }, conv, older, has_more: false, first_unread })
            }
            Cmd::Send { conv, html, local_id } | Cmd::Reply { channel: conv, html, local_id, .. } => {
                n += 1;
                let m = Message {
                    id: format!("sent{n}"),
                    conv: conv.clone(),
                    sender: "Du".into(),
                    sender_mri: ME.into(),
                    mine: true,
                    time_ms: Timestamp::now().as_millisecond(),
                    text: html.clone(),
                    html,
                    ..Default::default()
                };
                send(Event::SendResult { conv, local_id, result: Ok(m) });
            }
            Cmd::LoadActivity => send(Event::Activity(activity())),
            Cmd::LoadCalendar { .. } => send(Event::Calendar(calendar())),
            Cmd::LoadPresence { mris } => send(Event::Presence(
                mris.into_iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let a = [Availability::Available, Availability::Busy, Availability::Away, Availability::Offline][i % 4];
                        (m, Presence { availability: a, ..Default::default() })
                    })
                    .collect(),
            )),
            Cmd::LeaveMeeting => send(Event::Meeting(None)),
            Cmd::JoinMeeting { .. } | Cmd::Answer { .. } => send(Event::Meeting(Some(meeting()))),
            Cmd::Decline => send(Event::Meeting(None)),
            Cmd::TestCall => {}
            Cmd::Call { conv } => {
                // A demo call: rings for a moment, then connects.
                let title = chats().into_iter().find(|c| c.id == conv).map(|c| c.name).unwrap_or_else(|| "Anruf".into());
                send(Event::Meeting(Some(Meeting { id: "demo-call".into(), title: title.clone(), conv: Some(conv.clone()), phase: CallPhase::Calling, is_call: true, ..Default::default() })));
                let ev = ev.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(1500));
                    let mut m = meeting();
                    m.id = "demo-call".into();
                    m.title = title;
                    m.conv = Some(conv);
                    m.is_call = true;
                    m.share = None;
                    m.participants.retain(|p| p.id == "tim" || p.id == "me");
                    let _ = ev.unbounded_send(Event::Meeting(Some(m)));
                });
            }
            other => tracing::debug!("demo: ignoring {other:?}"),
        }
    }
}
