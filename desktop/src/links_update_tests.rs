// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The re-registration at a new push address (links_update.rs).

use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn addr(n: u32) -> Option<(String, String)> {
    Some((format!("https://t/{n}/"), format!("ep-{n}")))
}

/// Each address is handled once, in turn: the next waits for the one being
/// handled (never two at once), and of those published meanwhile only the
/// newest is handled.
#[tokio::test(start_paused = true)]
async fn each_new_address_is_handled_once_and_never_two_at_once() {
    let (tx, rx) = tokio::sync::watch::channel(None);
    let handled = Rc::new(RefCell::new(Vec::new()));
    let busy = Rc::new(Cell::new(0u32));
    let most = Rc::new(Cell::new(0u32));
    let (h, b, m) = (handled.clone(), busy.clone(), most.clone());
    let local = tokio::task::LocalSet::new();
    let nudge: &'static tokio::sync::Notify = Box::leak(Box::default());
    local.spawn_local(follow(
        rx,
        nudge,
        || None,
        move |surl, _epid| {
            let (h, b, m) = (h.clone(), b.clone(), m.clone());
            async move {
                b.set(b.get() + 1);
                m.set(m.get().max(b.get()));
                // Each takes 5 s (a slow answer).
                tokio::time::sleep(Duration::from_secs(5)).await;
                h.borrow_mut().push(surl);
                b.set(b.get() - 1);
            }
        },
    ));
    local
        .run_until(async {
            tokio::task::yield_now().await;
            tx.send_replace(addr(1));
            tokio::time::sleep(Duration::from_secs(1)).await;
            // Two more while the first is out: only the newest follows.
            tx.send_replace(addr(2));
            tx.send_replace(addr(3));
            tokio::time::sleep(Duration::from_secs(20)).await;
            // The same address again (a session publishing once more):
            // handed over again; the call side asks only once per address
            // (OutgoingCall::links_update_for).
            tx.send_replace(addr(4));
            tokio::time::sleep(Duration::from_secs(20)).await;
        })
        .await;
    assert_eq!(
        *handled.borrow(),
        ["https://t/1/", "https://t/3/", "https://t/4/"]
    );
    assert_eq!(most.get(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_failure_is_sent_once_more_after_the_wait() {
    let tries = Cell::new(0u32);
    let t0 = tokio::time::Instant::now();
    let at = RefCell::new(Vec::new());
    let r: anyhow::Result<u32> = send_retried(
        || {
            tries.set(tries.get() + 1);
            at.borrow_mut().push(t0.elapsed());
            let n = tries.get();
            async move {
                if n == 1 {
                    anyhow::bail!("UpdateConversationLinks failed: HTTP 503")
                }
                Ok(n)
            }
        },
        || true,
    )
    .await;
    assert_eq!(r.unwrap(), 2);
    assert_eq!(*at.borrow(), [Duration::ZERO, RETRY_AFTER]);
}

#[tokio::test(start_paused = true)]
async fn only_one_retry() {
    let tries = Cell::new(0u32);
    let r: anyhow::Result<()> = send_retried(
        || {
            tries.set(tries.get() + 1);
            async { anyhow::bail!("UpdateConversationLinks failed: HTTP 503") }
        },
        || true,
    )
    .await;
    assert!(format!("{:#}", r.unwrap_err()).contains("HTTP 503"));
    assert_eq!(tries.get(), 2);
}

#[tokio::test(start_paused = true)]
async fn no_retry_once_the_address_changed_again() {
    let tries = Cell::new(0u32);
    let r: anyhow::Result<()> = send_retried(
        || {
            tries.set(tries.get() + 1);
            async { anyhow::bail!("UpdateConversationLinks failed: HTTP 503") }
        },
        || false,
    )
    .await;
    assert!(format!("{:#}", r.unwrap_err()).contains("push address changed"));
    assert_eq!(tries.get(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_success_is_sent_once() {
    let tries = Cell::new(0u32);
    let r = send_retried(
        || {
            tries.set(tries.get() + 1);
            async { anyhow::Ok(7) }
        },
        || true,
    )
    .await;
    assert_eq!(r.unwrap(), 7);
    assert_eq!(tries.get(), 1);
}

/// TASK-0914 (Codex): the answer of every request that takes a call's
/// callbacks somewhere is recorded with the call, the no-first-push resend
/// as well as a move: once when it comes (after a retry too), never for a
/// request that failed.
#[tokio::test(start_paused = true)]
async fn an_answer_is_recorded_once_it_comes_and_a_failure_never() {
    let (tries, recorded) = (Cell::new(0u32), Cell::new(0u32));
    let r: anyhow::Result<u32> = send_recorded(
        || {
            tries.set(tries.get() + 1);
            let n = tries.get();
            async move {
                if n == 1 {
                    anyhow::bail!("UpdateConversationLinks failed: HTTP 503")
                }
                Ok(n)
            }
        },
        || true,
        || recorded.set(recorded.get() + 1),
    )
    .await;
    assert_eq!((r.unwrap(), recorded.get()), (2, 1));
    let failed: anyhow::Result<()> = send_recorded(
        || async { anyhow::bail!("UpdateConversationLinks failed: HTTP 503") },
        || true,
        || recorded.set(recorded.get() + 1),
    )
    .await;
    assert!(failed.is_err());
    assert_eq!(recorded.get(), 1);
}

#[test]
fn the_answers_roster_is_read_where_a_conversation_response_has_it() {
    let participants = serde_json::json!({ "28:bot": { "state": "active" } });
    let top = serde_json::json!({ "roster": { "participants": participants } });
    assert_eq!(
        answer_roster(&top),
        Some(serde_json::json!({ "roster": { "participants": participants } }))
    );
    let nested = serde_json::json!({ "conversationResponse": { "roster": { "participants": participants } } });
    assert_eq!(answer_roster(&nested), answer_roster(&top));
    assert_eq!(answer_roster(&serde_json::json!({})), None);
    assert_eq!(answer_roster(&serde_json::Value::Null), None);
    assert_eq!(
        answer_roster(&serde_json::json!({ "roster": { "type": "Delta" } })),
        None
    );
}

/// A call that lands after its session's address was handled (it was being
/// joined then) has the live address handed over again.
#[tokio::test(start_paused = true)]
async fn a_nudge_hands_the_live_address_over_again() {
    let (tx, rx) = tokio::sync::watch::channel(None);
    let nudge: &'static tokio::sync::Notify = Box::leak(Box::default());
    let handled = Rc::new(RefCell::new(Vec::new()));
    let h = handled.clone();
    let local = tokio::task::LocalSet::new();
    local.spawn_local(follow(
        rx,
        nudge,
        || addr(1),
        move |surl, _epid| {
            let h = h.clone();
            async move { h.borrow_mut().push(surl) }
        },
    ));
    local
        .run_until(async {
            tokio::task::yield_now().await;
            tx.send_replace(addr(1));
            tokio::time::sleep(Duration::from_secs(1)).await;
            nudge.notify_one();
            tokio::time::sleep(Duration::from_secs(1)).await;
        })
        .await;
    assert_eq!(*handled.borrow(), ["https://t/1/", "https://t/1/"]);
}

/// A nudge hands over the live address (the one the call's callbacks are
/// checked against), not the watch's value, which can trail it for a
/// moment as a session publishes: otherwise the call stays behind and the
/// slot nudges again, without end. With no live address, a nudge does
/// nothing.
#[tokio::test(start_paused = true)]
async fn a_nudge_hands_over_the_live_address_even_while_the_watch_trails_it() {
    let (tx, rx) = tokio::sync::watch::channel(None);
    let nudge: &'static tokio::sync::Notify = Box::leak(Box::default());
    let live = Rc::new(RefCell::new(addr(2)));
    // The call's callbacks: where it was last told to move them.
    let callbacks = Rc::new(RefCell::new(None));
    let handled = Rc::new(RefCell::new(Vec::new()));
    let (h, c, l) = (handled.clone(), callbacks.clone(), live.clone());
    let local = tokio::task::LocalSet::new();
    let l2 = live.clone();
    local.spawn_local(follow(
        rx,
        nudge,
        move || l2.borrow().clone(),
        move |surl, epid| {
            let (h, c, l) = (h.clone(), c.clone(), l.clone());
            async move {
                h.borrow_mut().push(surl.clone());
                *c.borrow_mut() = Some((surl, epid));
                // As the call slot does when it's let go: a call behind the
                // live session nudges (here at most a few times, so a loop
                // shows as a failure, not a hang).
                let behind = l
                    .borrow()
                    .as_ref()
                    .is_some_and(|live| c.borrow().as_ref() != Some(live));
                if behind && h.borrow().len() < 5 {
                    nudge.notify_one();
                }
            }
        },
    ));
    local
        .run_until(async {
            tokio::task::yield_now().await;
            // The watch has address 1 while the live endpoint is 2.
            tx.send_replace(addr(1));
            tokio::time::sleep(Duration::from_secs(1)).await;
            *live.borrow_mut() = None;
            nudge.notify_one();
            tokio::time::sleep(Duration::from_secs(1)).await;
        })
        .await;
    // Moved to 2 after the one nudge, then quiet; the nudge with no live
    // address handed nothing over.
    assert_eq!(*handled.borrow(), ["https://t/1/", "https://t/2/"]);
    assert_eq!(*callbacks.borrow(), addr(2));
}

fn found(shown: Option<&mut String>, held: Option<&mut String>) -> Option<(bool, String)> {
    call_now(shown, held, "main", |c: &String| c.as_str()).map(|(s, c)| (s, c.clone()))
}

/// The main meeting went under a breakout room (held) while its request
/// was out: the answer still counts for it, as a held call (no catch-up).
#[test]
fn an_answer_for_a_meeting_that_went_under_a_breakout_room_finds_it_held() {
    let (mut main, mut room) = ("main".to_string(), "room".to_string());
    assert_eq!(found(Some(&mut main), None), Some((true, "main".into())));
    assert_eq!(
        found(Some(&mut room), Some(&mut main)),
        Some((false, "main".into()))
    );
}

/// The way back: the request went for the held meeting, the user left the
/// room before the answer came. It's the call shown now, so the answer
/// catches it up (recorder state, participant list).
#[test]
fn an_answer_for_a_meeting_back_from_its_breakout_room_finds_it_shown() {
    let (mut main, mut room) = ("main".to_string(), "room".to_string());
    // Sent while held under the room...
    assert_eq!(
        found(Some(&mut room), Some(&mut main)),
        Some((false, "main".into()))
    );
    // ...answered after the user left it (another call held, or none).
    let mut other = "other".to_string();
    assert_eq!(found(Some(&mut main), None), Some((true, "main".into())));
    assert_eq!(
        found(Some(&mut main), Some(&mut other)),
        Some((true, "main".into()))
    );
}

/// A call that ended meanwhile is nowhere: the answer changes nothing.
#[test]
fn an_answer_for_a_call_that_ended_finds_nothing() {
    let (mut room, mut other) = ("room".to_string(), "other".to_string());
    assert_eq!(found(Some(&mut room), Some(&mut other)), None);
    assert_eq!(found(Some(&mut room), None), None);
    assert_eq!(found(None, None), None);
}
