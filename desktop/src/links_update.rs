// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A call's conversation callbacks registered again when OST's Trouter
//! address changes (TASK-0914), as Teams' updateLinksToTrouter does: on
//! 0.6.x every reconnect of the push socket negotiates a new session with
//! a new address, and the conversation keeps pushing the call's updates
//! (who joins or leaves, mutes, recording) to the old one until it's told
//! (UpdateConversationLinks). Each new address is handled once, one at a
//! time, with one retry after a failure.

use std::future::Future;
use std::time::Duration;

/// How long after a failed request it's sent once more.
pub(super) const RETRY_AFTER: Duration = Duration::from_secs(3);

/// Follows the call endpoints as sessions publish them: each address
/// (`surl`, `epid`) is handed to `moved`, and the next waits until that's
/// done (never two at once). Of addresses published meanwhile, only the
/// newest is handled. `nudged` hands over the live one (`live`, the one a
/// call's callbacks are checked against; none: nothing): a call that was
/// being joined as a session registered lands with the older address. (The
/// watch's value can trail `live` for a moment as a session publishes:
/// handing that over would leave the call behind and nudging again.)
pub(super) async fn follow<F: Future<Output = ()>>(
    mut changes: tokio::sync::watch::Receiver<Option<(String, String)>>,
    nudged: &tokio::sync::Notify,
    live: impl Fn() -> Option<(String, String)>,
    mut moved: impl FnMut(String, String) -> F,
) {
    let mut now = changes.borrow_and_update().clone();
    loop {
        if let Some((surl, epid)) = now {
            moved(surl, epid).await;
        }
        now = tokio::select! {
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
                changes.borrow_and_update().clone()
            }
            () = nudged.notified() => live(),
        };
    }
}

/// Held while a call's UpdateConversationLinks is out, so a move to a new
/// address and a re-send are never out at once.
pub(super) fn turn() -> &'static tokio::sync::Mutex<()> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    &TURN
}

/// Wakes [`follow`] when a call in the slot has callbacks at an older
/// address than the live session's (checked each time the slot is let go).
pub(super) fn nudge() -> &'static tokio::sync::Notify {
    static NUDGE: tokio::sync::Notify = tokio::sync::Notify::const_new();
    &NUDGE
}

/// `send`'s answer, sent once more RETRY_AFTER after a failure if it's
/// still `wanted` then (the address it moves to is still the live one):
/// the first success, else the last failure.
pub(super) async fn send_retried<T, F: Future<Output = anyhow::Result<T>>>(
    mut send: impl FnMut() -> F,
    wanted: impl Fn() -> bool,
) -> anyhow::Result<T> {
    match send().await {
        Ok(t) => Ok(t),
        Err(e) => {
            tracing::info!(
                "calls: UpdateConversationLinks failed; once more in {} s: {e:#}",
                RETRY_AFTER.as_secs()
            );
            tokio::time::sleep(RETRY_AFTER).await;
            if !wanted() {
                return Err(e.context("not sent again: the push address changed meanwhile"));
            }
            send().await
        }
    }
}

/// [`send_retried`], with `answered` called once its answer comes
/// (outgoing::LinksUpdate::answered with the call's pushes counted then):
/// every request that moves or registers again a call's callbacks records
/// its answer the same way. The resend when a meeting's first push never
/// came too: after both tries of a move failed it's the one that takes the
/// callbacks to the live session, and unrecorded the notice came back ten
/// quiet seconds later though pushes arrived (Codex).
pub(super) async fn send_recorded<T, F: Future<Output = anyhow::Result<T>>>(
    send: impl FnMut() -> F,
    wanted: impl Fn() -> bool,
    answered: impl FnOnce(),
) -> anyhow::Result<T> {
    let reply = send_retried(send, wanted).await?;
    answered();
    Ok(reply)
}

/// The conversation's roster in an UpdateConversationLinks answer (Teams
/// reads it as a conversation response), in a join answer's form
/// (`{"roster": {"participants": …}}`) for the call's recorder state.
pub(super) fn answer_roster(reply: &serde_json::Value) -> Option<serde_json::Value> {
    let roster = reply
        .get("roster")
        .or_else(|| reply.pointer("/conversationResponse/roster"))?;
    roster
        .get("participants")
        .is_some_and(|p| p.is_object())
        .then(|| serde_json::json!({ "roster": roster }))
}

/// The call `id` where it is when the conversation's answer comes: the
/// call shown (`true`) or a meeting held under a breakout room (`false`).
/// Not where it was when the request went: entering or leaving a breakout
/// room meanwhile moves the main meeting between the two, and its answer
/// still counts there.
pub(super) fn call_now<'a, C>(
    shown: Option<&'a mut C>,
    held: Option<&'a mut C>,
    id: &str,
    id_of: impl Fn(&C) -> &str,
) -> Option<(bool, &'a mut C)> {
    match shown {
        Some(c) if id_of(c) == id => Some((true, c)),
        _ => held.filter(|c| id_of(c) == id).map(|c| (false, c)),
    }
}

#[cfg(test)]
#[path = "links_update_tests.rs"]
mod tests;
