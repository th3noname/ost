// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A call's end event: what it ends, decided apart from on_call_event's
//! Qt-thread glue and the live calls, so it's measured and unit-tested
//! (TASK-0943, group 1). on_call_event reads the event once ([`CallEnd`]),
//! asks these in Teams' order whether the end is the call we're in, and
//! applies what they say.

use super::*;

/// How long after joining a group call instead of answering its
/// invitation that invitation's untagged end may still come.
pub(super) const GROUP_INVITE_ENDS: std::time::Duration = std::time::Duration::from_secs(300);

/// What a call's end event says (Trouter's call end or its conversation's).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct CallEnd {
    /// The ended call's id (`body.debugContent.callId`).
    pub ended_id: Option<String>,
    /// Its callback tag, when the event names one as a string.
    pub tag: Option<String>,
    /// The event carries a `callTag` at all (ours are tagged; a call we
    /// didn't place or answer here, or a conversation's end, isn't).
    pub tagged: bool,
    /// Who sent it (incoming::end_sender).
    pub sender: Option<String>,
    /// The caller gave up while it rang (SIP's 487).
    pub missed: bool,
}

impl CallEnd {
    pub(super) fn read(json: &str) -> Self {
        let v = serde_json::from_str::<serde_json::Value>(json).ok();
        CallEnd {
            ended_id: v.as_ref().and_then(|v| {
                v.pointer("/body/debugContent/callId")
                    .and_then(|c| c.as_str())
                    .map(str::to_string)
            }),
            tag: v
                .as_ref()
                .and_then(|v| v["callTag"].as_str().map(str::to_string)),
            tagged: json.contains("\"callTag\""),
            sender: teams_cli::calling::incoming::end_sender(json),
            missed: json.contains("\"code\":487"),
        }
    }
}

/// An end that isn't the call we're in: it goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GoesOn {
    /// The call a consult transfer replaced ended (its untagged ends).
    ReplacedPeer,
    /// The group call's invitation we joined instead of answering ended.
    GroupInvite,
    /// The call a transfer or park replaced ended.
    Superseded,
}

/// The first check, by the ended call's id: a breakout room ended while
/// the main meeting's lobby holds us. The main meeting comes back (from
/// the lobby): what the slot kept for it, the room's call gone. A meeting
/// we moved out of that ended is forgotten as such.
pub(super) fn room_ended_to_lobby(
    slot: &mut CallSlot,
    ended_id: &str,
) -> Option<(OutgoingCall, QString, QString)> {
    if slot
        .moved_from
        .as_ref()
        .is_some_and(|c| c.call_id() == ended_id)
    {
        slot.moved_from = None;
    }
    if slot
        .outgoing
        .as_ref()
        .is_some_and(|c| c.call_id() == ended_id)
        && let Some(back) = slot.lobby_return.take()
    {
        slot.outgoing = None;
        return Some(back);
    }
    None
}

/// Whether the ended call is a meeting we moved out of (to a breakout
/// room, or back): the one we're in goes on. Checked under the same lock
/// as [`room_ended_to_lobby`], right after it.
pub(super) fn moved_out_ended(slot: &CallSlot, ended_id: &str) -> bool {
    slot.left_calls.iter().any(|c| c == ended_id)
}

/// Whether the end is a call's other than the one we're in, as Teams has
/// it (checked in its order, under the call lock taken again after
/// [`room_ended_to_lobby`] and [`moved_out_ended`]): the call a consult
/// transfer replaced (any of its untagged ends, by who sent it); the invitation of a group call we
/// joined instead (untagged, within [`GROUP_INVITE_ENDS`] of joining: the
/// note is used up either way); the call a transfer or park replaced
/// (untagged; a tagged end means the replacement's own, and the note goes).
pub(super) fn goes_on(slot: &mut CallSlot, end: &CallEnd) -> Option<GoesOn> {
    if slot.replaced_peer.is_some() && end.sender == slot.replaced_peer {
        return Some(GoesOn::ReplacedPeer);
    }
    if !end.tagged
        && let Some(at) = slot.group_invite_at.take()
        && at.elapsed() < GROUP_INVITE_ENDS
    {
        return Some(GoesOn::GroupInvite);
    }
    if slot.superseded_untagged {
        if !end.tagged {
            return Some(GoesOn::Superseded);
        }
        slot.superseded_untagged = false;
    }
    None
}

/// Who answered the call we took elsewhere, for Teams' end screen ("Call
/// was answered by <name>", else "Call was answered elsewhere": calling's
/// CallAcceptedElsewhere, shown while ECS's
/// enableCallAcceptedElsewhereCallEndScreen is on, its default). The name
/// the event gives, else the one known for its MRI, else none (the
/// screen's "elsewhere"). None when the event says nothing of it, or the
/// screen is off.
pub(super) fn answered_elsewhere(
    event: &serde_json::Value,
    screen_on: Option<bool>,
    known_name: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    if !screen_on.unwrap_or(true) {
        return None;
    }
    let (mri, name) = teams_cli::calling::call_toast::answered_elsewhere_end(event)?;
    Some(
        Some(name)
            .filter(|n| !n.trim().is_empty())
            .or_else(|| known_name(&mri))
            .unwrap_or_default(),
    )
}

/// A call queue's ringing call someone else took: its toast, with Teams'
/// "answered by" line (createCallAnsweredElsewhereNotification, ECS
/// enableCQUpdatableToast). None for other calls (their toasts just go).
pub(super) fn queue_call_taken_toast(
    ringing: &IncomingCall,
    event: &serde_json::Value,
) -> Option<String> {
    if !ringing.toast_context().is_call_queue() {
        return None;
    }
    let (_, name) = teams_cli::calling::call_toast::accepted_elsewhere(event)?;
    let mut toast: serde_json::Value =
        serde_json::from_str(&incoming_toast_json(ringing)).unwrap_or_default();
    toast["answered"] =
        serde_json::Value::from(teams_cli::calling::call_toast::answered_line(&name));
    Some(toast.to_string())
}

/// The tag of a call answered over another (call waiting) when the call
/// we're in ends: its late callbacks aren't the held call's once that's
/// back.
pub(super) fn second_call_tag(slot: &CallSlot) -> Option<String> {
    slot.waiting_held.as_ref()?;
    slot.outgoing
        .as_ref()
        .map(|c| c.call_tag().to_string())
        .or_else(|| {
            slot.active
                .as_ref()
                .and_then(|c| c.call_tag())
                .map(str::to_string)
        })
}

/// What the window does once the call we're in or a ringing call ended
/// (the other side ended it, nothing carries on in the window).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct EndShown {
    /// The caller gave up while it rang: a missed call, which Teams tells
    /// a Teams device (its Teams button then opens Calls).
    pub missed: bool,
    /// The call was answered elsewhere: Teams' end screen says by whom.
    pub answered_elsewhere: Option<String>,
    /// The call window ends.
    pub end_window: bool,
}

pub(super) fn end_shown(
    was_ringing: bool,
    was_active: bool,
    end: &CallEnd,
    answered_elsewhere: Option<String>,
) -> EndShown {
    EndShown {
        missed: was_ringing && end.missed,
        answered_elsewhere: answered_elsewhere.filter(|_| was_active),
        end_window: was_ringing || was_active,
    }
}

#[cfg(test)]
#[path = "call_end_logic_tests.rs"]
mod tests;
