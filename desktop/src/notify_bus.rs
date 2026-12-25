// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The desktop's notifications (org.freedesktop.Notifications) over one
//! shared session-bus connection, where OST has no banner window of its own
//! (GNOME Wayland, or OST_SYSTEM_NOTIFICATIONS=1).
//!
//! One listener follows the server's ActionInvoked and NotificationClosed
//! signals for every notification OST shows and runs the clicked one's
//! handler, looked up by the notification's id (review H-8). Before, each
//! notification held a thread and a session-bus connection of its own until
//! it was clicked or dismissed.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use futures::StreamExt;

const DEST: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const ICON: &str = "io.github.RandyNorthrup.ost";

/// What a click on a notification does, given the action's key
/// ("default" for the notification itself).
pub type OnAction = Box<dyn FnOnce(String) + Send>;

/// At most this many notifications wait for a click: a server that never
/// says a notification closed (one kept in its history) can't grow the
/// table without bound; the oldest go first.
const MAX_PENDING: usize = 256;

/// The handlers of shown notifications, by id, oldest first.
#[derive(Default)]
struct Pending {
    order: VecDeque<u32>,
    handlers: HashMap<u32, OnAction>,
}

impl Pending {
    fn insert(&mut self, id: u32, on_action: OnAction) {
        if self.handlers.insert(id, on_action).is_none() {
            self.order.push_back(id);
        }
        while self.order.len() > MAX_PENDING {
            if let Some(old) = self.order.pop_front() {
                self.handlers.remove(&old);
            }
        }
    }

    /// The handler for `id`, removed: a notification's first action runs
    /// it, and closing it (or a later action) finds nothing.
    fn take(&mut self, id: u32) -> Option<OnAction> {
        let f = self.handlers.remove(&id)?;
        self.order.retain(|i| *i != id);
        Some(f)
    }

    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    fn len(&self) -> usize {
        self.handlers.len()
    }

    /// A signal from the server: ActionInvoked runs the notification's
    /// handler with the action's key; NotificationClosed forgets it.
    /// Signals for notifications that aren't OST's are ignored.
    fn signal(&mut self, member: &str, id: u32, key: Option<String>) -> Option<(OnAction, String)> {
        match (member, key) {
            ("ActionInvoked", Some(key)) => self.take(id).map(|f| (f, key)),
            ("NotificationClosed", _) => {
                self.take(id);
                None
            }
            _ => None,
        }
    }
}

/// A connection to the notification server, made when asked.
type Connect = Box<
    dyn Fn() -> futures::future::BoxFuture<'static, zbus::Result<zbus::Connection>> + Send + Sync,
>;

/// Where notifications go: a connection made on first use (and again once
/// it was lost) with its listener, the handlers of the notifications shown,
/// and whether the server reads bodies as markup. The app has one, on the
/// session bus ([`desktop`]); a test makes its own over a private
/// connection.
struct Notifier {
    connect: Connect,
    /// Runs the listener (the engine's runtime in the app).
    spawn: Box<dyn Fn(futures::future::BoxFuture<'static, ()>) + Send + Sync>,
    slot: tokio::sync::Mutex<Option<zbus::Connection>>,
    pending: Mutex<Pending>,
    markup: tokio::sync::OnceCell<bool>,
}

impl Notifier {
    fn new(
        connect: Connect,
        spawn: Box<dyn Fn(futures::future::BoxFuture<'static, ()>) + Send + Sync>,
    ) -> Self {
        Notifier {
            connect,
            spawn,
            slot: tokio::sync::Mutex::const_new(None),
            pending: Mutex::new(Pending::default()),
            markup: tokio::sync::OnceCell::const_new(),
        }
    }

    /// The shared connection, with its listener; made again if it was lost.
    async fn bus(&'static self) -> zbus::Result<zbus::Connection> {
        let mut slot = self.slot.lock().await;
        if let Some(c) = slot.as_ref() {
            return Ok(c.clone());
        }
        let conn = (self.connect)().await?;
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(DEST)
            .path(PATH)
            .build()?;
        // Subscribed before the first notification is shown, so no click is
        // missed.
        let stream =
            zbus::MessageStream::for_match_rule(rule, &conn, std::num::NonZeroUsize::new(64))
                .await?;
        *slot = Some(conn.clone());
        (self.spawn)(Box::pin(async move {
            self.listen(stream).await;
            tracing::info!("notifications: session bus listener ended");
            *self.slot.lock().await = None;
        }));
        Ok(conn)
    }

    async fn listen(&self, mut stream: zbus::MessageStream) {
        while let Some(msg) = stream.next().await {
            let Ok(msg) = msg else { continue };
            let header = msg.header();
            let Some(member) = header.member().map(|m| m.to_string()) else {
                continue;
            };
            let (id, key) = match member.as_str() {
                "ActionInvoked" => match msg.body().deserialize::<(u32, String)>() {
                    Ok((id, key)) => (id, Some(key)),
                    Err(_) => continue,
                },
                "NotificationClosed" => match msg.body().deserialize::<(u32, u32)>() {
                    Ok((id, _reason)) => (id, None),
                    Err(_) => continue,
                },
                _ => continue,
            };
            let run = self
                .pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .signal(&member, id, key);
            if let Some((f, key)) = run {
                f(key);
            }
        }
    }

    /// Whether the server parses bodies as markup (asked once).
    async fn body_markup(&self, conn: &zbus::Connection) -> bool {
        *self
            .markup
            .get_or_init(|| async {
                let caps = conn
                    .call_method(Some(DEST), PATH, Some(DEST), "GetCapabilities", &())
                    .await
                    .and_then(|r| r.body().deserialize::<Vec<String>>());
                // Unknown (no answer): escape, the safe side.
                caps.map(|c| c.iter().any(|c| c == "body-markup"))
                    .unwrap_or(true)
            })
            .await
    }

    /// Show `toast`; `on_action` runs (once, on the listener's task) when one
    /// of its actions is clicked.
    async fn show(&'static self, toast: Toast, on_action: Option<OnAction>) -> zbus::Result<u32> {
        let conn = self.bus().await?;
        let markup = self.body_markup(&conn).await;
        let body = crate::backend::notify_body_for(&toast.body, markup);
        let actions: Vec<&str> = toast
            .actions
            .iter()
            .flat_map(|(k, l)| [k.as_str(), l.as_str()])
            .collect();
        let mut hints: HashMap<&str, zbus::Variant> = HashMap::new();
        if let Some(c) = toast.category {
            hints.insert("category", c.into());
        }
        if let Some(s) = toast.suppress_sound {
            hints.insert("suppress-sound", s.into());
        }
        let reply = conn
            .call_method(
                Some(DEST),
                PATH,
                Some(DEST),
                "Notify",
                &(
                    "OST",
                    0u32,
                    ICON,
                    toast.summary.as_str(),
                    body.as_str(),
                    actions,
                    hints,
                    toast.timeout_ms,
                ),
            )
            .await?;
        let id: u32 = reply.body().deserialize()?;
        if let Some(f) = on_action {
            self.pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(id, f);
        }
        Ok(id)
    }
}

/// The app's notifications, on the session bus.
fn desktop() -> &'static Notifier {
    static N: std::sync::OnceLock<Notifier> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        Notifier::new(
            Box::new(|| futures::FutureExt::boxed(zbus::Connection::session())),
            Box::new(|f: futures::future::BoxFuture<'static, ()>| {
                crate::backend::runtime().spawn(f);
            }),
        )
    })
}

/// A notification to show.
pub struct Toast {
    pub summary: String,
    /// Plain text: escaped here when the server reads markup.
    pub body: String,
    /// (key, label) pairs; "default" is a click on the notification.
    pub actions: Vec<(String, String)>,
    pub category: Option<&'static str>,
    pub suppress_sound: Option<bool>,
    /// Milliseconds, or -1 for the server's default.
    pub timeout_ms: i32,
}

impl Toast {
    pub fn new(summary: impl Into<String>, body: impl Into<String>) -> Self {
        Toast {
            summary: summary.into(),
            body: body.into(),
            actions: Vec::new(),
            category: None,
            suppress_sound: None,
            timeout_ms: -1,
        }
    }

    pub fn action(mut self, key: &str, label: &str) -> Self {
        self.actions.push((key.into(), label.into()));
        self
    }
}

/// [`Notifier::show`] on the engine's runtime, logging a failure.
pub fn spawn_show(toast: Toast, on_action: Option<OnAction>) {
    crate::backend::runtime().spawn(async move {
        if let Err(e) = desktop().show(toast, on_action).await {
            tracing::warn!("notification failed: {e}");
        }
    });
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn counter(hits: &Arc<Mutex<Vec<(u32, String)>>>, id: u32) -> OnAction {
        let hits = hits.clone();
        Box::new(move |key| hits.lock().unwrap().push((id, key)))
    }

    /// Each notification's click runs its own handler, once; closing a
    /// notification forgets it; other apps' notifications are ignored.
    #[test]
    fn signals_reach_the_notification_by_id() {
        let hits = Arc::new(Mutex::new(Vec::new()));
        let mut p = Pending::default();
        for id in [10, 11, 12] {
            p.insert(id, counter(&hits, id));
        }
        assert_eq!(p.len(), 3);

        let (f, key) = p.signal("ActionInvoked", 11, Some("join".into())).unwrap();
        f(key);
        assert_eq!(*hits.lock().unwrap(), vec![(11, "join".to_string())]);
        // GNOME closes the notification after the click: nothing to run.
        assert!(p.signal("NotificationClosed", 11, None).is_none());
        // A second click on the same notification finds nothing.
        assert!(
            p.signal("ActionInvoked", 11, Some("default".into()))
                .is_none()
        );

        // Dismissed: forgotten, its handler never runs.
        assert!(p.signal("NotificationClosed", 10, None).is_none());
        assert!(
            p.signal("ActionInvoked", 10, Some("default".into()))
                .is_none()
        );

        // Another app's notification.
        assert!(
            p.signal("ActionInvoked", 99, Some("default".into()))
                .is_none()
        );
        // Some other signal of the interface.
        assert!(p.signal("ActivationToken", 12, Some("x".into())).is_none());

        let (f, key) = p
            .signal("ActionInvoked", 12, Some("default".into()))
            .unwrap();
        f(key);
        assert_eq!(hits.lock().unwrap().len(), 2);
        assert_eq!(p.len(), 0);
    }

    /// A server that never reports closing can't grow the table without
    /// bound: past the cap, the oldest notifications are forgotten.
    #[test]
    fn pending_is_capped_oldest_first() {
        let dropped = Arc::new(AtomicUsize::new(0));
        let mut p = Pending::default();
        for id in 0..(MAX_PENDING as u32 + 20) {
            let d = dropped.clone();
            p.insert(
                id,
                Box::new(move |_| {
                    d.fetch_add(1, Ordering::SeqCst);
                }),
            );
        }
        assert_eq!(p.len(), MAX_PENDING);
        assert!(p.take(0).is_none());
        assert!(p.take(19).is_none());
        assert!(p.take(20).is_some());
        assert!(p.take(MAX_PENDING as u32 + 19).is_some());
    }
}

#[cfg(test)]
#[path = "notify_bus_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "notify_bus_server_tests.rs"]
mod server_tests;
