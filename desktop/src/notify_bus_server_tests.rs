// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Notifications shown to a stand-in org.freedesktop.Notifications over a
//! private peer-to-peer connection (a socket pair, no bus daemon): what
//! the server gets, and the clicks and closings it signals back.

use super::*;
use std::sync::Arc;
use std::time::Duration;
use zbus::OwnedVariant;

/// A notification as the server got it.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    app: String,
    replaces: u32,
    icon: String,
    summary: String,
    body: String,
    actions: Vec<String>,
    /// Each hint's name and value, as text.
    hints: Vec<(String, String)>,
    timeout: i32,
}

/// What the stand-in server answers and what it got.
#[derive(Default)]
struct Log {
    /// Its capabilities; None answers GetCapabilities with an error.
    caps: Option<Vec<String>>,
    next_id: u32,
    shown: Vec<Shown>,
    asked_caps: usize,
}

/// The body of a Notify call.
type Notify = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, OwnedVariant>,
    i32,
);

/// The stand-in server on its end of a connection: answers
/// GetCapabilities and Notify from `log` (and records them) until the
/// connection ends.
async fn serve(conn: zbus::Connection, log: Arc<Mutex<Log>>) {
    let mut calls = zbus::MessageStream::from(&conn);
    while let Some(Ok(msg)) = calls.next().await {
        let header = msg.header();
        if header.message_type() != zbus::message::Type::MethodCall {
            continue;
        }
        match header.member().map(|m| m.as_str()) {
            Some("GetCapabilities") => {
                let caps = {
                    let mut log = log.lock().unwrap();
                    log.asked_caps += 1;
                    log.caps.clone()
                };
                let sent = match caps {
                    Some(c) => conn.reply(&header, &c).await,
                    None => {
                        conn.reply_error(
                            &header,
                            "org.freedesktop.DBus.Error.Failed",
                            &"no capabilities",
                        )
                        .await
                    }
                };
                sent.unwrap();
            }
            Some("Notify") => {
                let (app, replaces, icon, summary, body, actions, hints, timeout): Notify =
                    msg.body().deserialize().unwrap();
                let mut hints: Vec<(String, String)> = hints
                    .into_iter()
                    .map(|(k, v)| {
                        let text = match k.as_str() {
                            "category" => String::try_from(v).unwrap(),
                            _ => bool::try_from(v).unwrap().to_string(),
                        };
                        (k, text)
                    })
                    .collect();
                hints.sort();
                let id = {
                    let mut log = log.lock().unwrap();
                    log.next_id += 1;
                    log.shown.push(Shown {
                        app,
                        replaces,
                        icon,
                        summary,
                        body,
                        actions,
                        hints,
                        timeout,
                    });
                    log.next_id
                };
                conn.reply(&header, &id).await.unwrap();
            }
            _ => {}
        }
    }
}

/// A notifier whose every connection goes to a new stand-in server over a
/// socket pair; the test's ends of it.
struct Setup {
    notifier: &'static Notifier,
    log: Arc<Mutex<Log>>,
    /// The servers' ends of the connections made, in order.
    servers: Arc<tokio::sync::Mutex<Vec<zbus::Connection>>>,
    /// Whether a connection can be made.
    up: Arc<std::sync::atomic::AtomicBool>,
}

fn setup(caps: Option<&[&str]>) -> Setup {
    let log = Arc::new(Mutex::new(Log {
        caps: caps.map(|c| c.iter().map(|s| s.to_string()).collect()),
        next_id: 40,
        ..Default::default()
    }));
    let servers = Arc::new(tokio::sync::Mutex::new(Vec::new()));
    let up = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let connect: Connect = {
        let (log, servers, up) = (log.clone(), servers.clone(), up.clone());
        Box::new(move || {
            let (log, servers, up) = (log.clone(), servers.clone(), up.clone());
            futures::FutureExt::boxed(async move {
                if !up.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(zbus::Error::Failure("no session bus".into()));
                }
                let (a, b) = std::os::unix::net::UnixStream::pair().unwrap();
                let server = zbus::connection::Builder::unix_stream(b)
                    .server(zbus::Guid::generate())
                    .p2p()
                    .build();
                let client = zbus::connection::Builder::unix_stream(a).p2p().build();
                let (client, server) = futures::try_join!(client, server)?;
                tokio::spawn(serve(server.clone(), log));
                servers.lock().await.push(server);
                Ok(client)
            })
        })
    };
    let notifier = Box::leak(Box::new(Notifier::new(
        connect,
        Box::new(|f: futures::future::BoxFuture<'static, ()>| {
            tokio::spawn(f);
        }),
    )));
    Setup {
        notifier,
        log,
        servers,
        up,
    }
}

impl Setup {
    fn shown(&self) -> Vec<Shown> {
        self.log.lock().unwrap().shown.clone()
    }
}

/// The server of connection `$n` signals `$member` with `$body`.
macro_rules! signal {
    ($s:expr, $n:expr, $member:expr, $body:expr) => {{
        let server = $s.servers.lock().await[$n].clone();
        server
            .emit_signal(None::<&str>, PATH, DEST, $member, $body)
            .await
            .unwrap();
    }};
}

/// What the handlers were called with: (notification, action key).
type Hits = Arc<Mutex<Vec<(&'static str, String)>>>;

fn on(hits: &Hits, which: &'static str) -> Option<OnAction> {
    let hits = hits.clone();
    Some(Box::new(move |key| hits.lock().unwrap().push((which, key))))
}

/// Waits (up to five seconds) until `done` holds.
async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test]
async fn a_notification_reaches_the_server_with_its_text_actions_and_hints() {
    let s = setup(Some(&["actions", "body-markup"]));
    let mut toast = Toast::new("Ana <Lee>", "Lunch & <b>now</b>?")
        .action("default", "")
        .action("reply", "Reply");
    toast.category = Some("im.received");
    toast.suppress_sound = Some(true);
    toast.timeout_ms = 5000;
    let id = s.notifier.show(toast, None).await.unwrap();
    // The id is the server's.
    assert_eq!(id, 41);
    assert_eq!(
        s.shown(),
        [Shown {
            app: "OST".into(),
            replaces: 0,
            icon: ICON.into(),
            // The summary is never markup; the body is escaped for a server
            // that reads markup.
            summary: "Ana <Lee>".into(),
            body: "Lunch &amp; &lt;b&gt;now&lt;/b&gt;?".into(),
            actions: vec![
                "default".into(),
                String::new(),
                "reply".into(),
                "Reply".into()
            ],
            hints: vec![
                ("category".into(), "im.received".into()),
                ("suppress-sound".into(), "true".into()),
            ],
            timeout: 5000,
        }]
    );
    // A plain one: no hints, the server's timeout; the capabilities are
    // asked once, on one connection.
    let id = s
        .notifier
        .show(Toast::new("OST Test 2", "Hello"), None)
        .await
        .unwrap();
    assert_eq!(id, 42);
    let plain = &s.shown()[1];
    assert!(plain.hints.is_empty() && plain.actions.is_empty());
    assert_eq!(plain.timeout, -1);
    assert_eq!(s.log.lock().unwrap().asked_caps, 1);
    assert_eq!(s.servers.lock().await.len(), 1);
}

/// A server that doesn't read markup gets the body as it is; one that
/// doesn't say gets it escaped (the safe side).
#[tokio::test]
async fn a_body_is_escaped_only_for_a_server_that_reads_markup_or_doesnt_say() {
    let plain = setup(Some(&["actions"]));
    plain
        .notifier
        .show(Toast::new("A", "1 < 2 & <i>x</i>"), None)
        .await
        .unwrap();
    assert_eq!(plain.shown()[0].body, "1 < 2 & <i>x</i>");

    let unknown = setup(None);
    unknown
        .notifier
        .show(Toast::new("A", "1 < 2"), None)
        .await
        .unwrap();
    assert_eq!(unknown.shown()[0].body, "1 &lt; 2");
}

/// A click runs its notification's handler once with the action's key; a
/// closing forgets it; another app's notifications, other signals and
/// malformed ones change nothing.
#[tokio::test]
async fn a_click_runs_its_notifications_handler_once() {
    let s = setup(Some(&["actions"]));
    let hits: Hits = Arc::new(Mutex::new(Vec::new()));
    let chat = s
        .notifier
        .show(Toast::new("Ana", "Hi"), on(&hits, "chat"))
        .await
        .unwrap();
    let call = s
        .notifier
        .show(Toast::new("Bo", "Calling"), on(&hits, "call"))
        .await
        .unwrap();
    let quiet = s
        .notifier
        .show(Toast::new("OST", "Saved"), None)
        .await
        .unwrap();

    // Nothing that is a click of ours: another app's, our handler-less
    // one, another signal of the interface, a malformed click.
    signal!(s, 0, "ActionInvoked", &(99u32, "default"));
    signal!(s, 0, "ActionInvoked", &(quiet, "default"));
    signal!(s, 0, "ActivationToken", &(chat, "token"));
    signal!(s, 0, "ActionInvoked", &(chat, 7u32));
    signal!(s, 0, "NotificationClosed", &(chat,));
    // Clicked: "reply" on the chat's.
    signal!(s, 0, "ActionInvoked", &(chat, "reply"));
    until("the chat's handler", || !hits.lock().unwrap().is_empty()).await;
    assert_eq!(*hits.lock().unwrap(), [("chat", "reply".to_string())]);

    // Clicked again, or closed and clicked: nothing more.
    signal!(s, 0, "ActionInvoked", &(chat, "default"));
    signal!(s, 0, "NotificationClosed", &(call, 2u32));
    signal!(s, 0, "ActionInvoked", &(call, "default"));
    // (A last notification's click shows the signals before it are done.)
    let last = s
        .notifier
        .show(Toast::new("Cy", "Last"), on(&hits, "last"))
        .await
        .unwrap();
    signal!(s, 0, "ActionInvoked", &(last, "default"));
    until("the last handler", || hits.lock().unwrap().len() == 2).await;
    assert_eq!(
        *hits.lock().unwrap(),
        [
            ("chat", "reply".to_string()),
            ("last", "default".to_string())
        ]
    );
}

/// The listener ends with its connection; the next notification makes a
/// new one (and listens on it). No connection to be had: the
/// notification fails.
#[tokio::test]
async fn a_lost_connection_is_made_again_for_the_next_notification() {
    let s = setup(Some(&["actions"]));
    s.notifier.show(Toast::new("A", "1"), None).await.unwrap();
    // The server goes away.
    let gone = s.servers.lock().await.remove(0);
    gone.close().await.unwrap();
    let n = s.notifier;
    until("the lost connection forgotten", || {
        n.slot.try_lock().is_ok_and(|slot| slot.is_none())
    })
    .await;

    let hits: Hits = Arc::new(Mutex::new(Vec::new()));
    let id = s
        .notifier
        .show(Toast::new("A", "2"), on(&hits, "second"))
        .await
        .unwrap();
    assert_eq!(s.shown().len(), 2);
    signal!(s, 0, "ActionInvoked", &(id, "default"));
    until("the click on the new connection", || {
        !hits.lock().unwrap().is_empty()
    })
    .await;

    // No session bus: the notification fails, and nothing is kept.
    let none = setup(Some(&["actions"]));
    none.up.store(false, std::sync::atomic::Ordering::SeqCst);
    let e = none
        .notifier
        .show(Toast::new("A", "3"), None)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("no session bus"), "{e}");
    assert!(none.notifier.slot.lock().await.is_none());
}
