// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A joined meeting's roster pushes, watched for the call window's notice
//! (TASK-0876): "OST isn't getting updates about this meeting, so it can't
//! show whether it's being recorded." Who joins or leaves, mutes, and a
//! recorder's state reach OST only as pushes over Trouter. When they don't
//! come, OST shows the meeting as it was at the join, so it says so.
//!
//! Two ways the pushes can be known to be missing:
//! - none has come FIRST_PUSH_WAIT after the meeting let us in. Teams
//!   pushes a rosterUpdate on every join (us being added): in ten joins
//!   measured 2026-12-20..22 (test PCs and linuxlt, preheated and not) the
//!   first came 2 to 264 ms after the join's answer.
//! - the conversation doesn't have the call's callbacks at the live
//!   Trouter session (the socket reconnected: a new session has a new
//!   address, and the conversation takes the callbacks there only when
//!   asked, TASK-0914), for ADDRESS_GRACE with no push since (a push starts
//!   the grace over). Once it took them at the new address, they still
//!   count as missing until a push comes there: that the conversation
//!   answered doesn't show they reach us.
//!
//! A push for the call takes the notice away, whichever way it came. It is
//! never shown while the meeting's lobby holds us, nor for 1:1 or group
//! calls (only meetings are watched).

use std::time::Duration;
use tokio::time::Instant;

/// How long after the meeting lets us in its first roster push may take:
/// about 38 times the slowest measured (264 ms), so a slow join doesn't
/// show the notice, and still soon enough to say so early in the meeting.
pub(super) const FIRST_PUSH_WAIT: Duration = Duration::from_secs(10);
/// How long the call's callbacks may name a session that isn't the live
/// one (none is, while the socket reconnects) before the notice shows.
pub(super) const ADDRESS_GRACE: Duration = Duration::from_secs(10);
/// How often the call is looked at.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(1);

/// One look at the watched call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    /// It's still the call shown.
    pub current: bool,
    /// The meeting has let us in (not held in its lobby).
    pub admitted: bool,
    /// Roster pushes for the call so far (its callback tag's).
    pub pushes: u64,
    /// The conversation has its callbacks at the live Trouter session.
    pub reaches_us: bool,
    /// How many times the conversation took its callbacks at a new address.
    pub relinks: u64,
    /// The pushes counted when it last did: those after it came there.
    pub pushes_at_relink: u64,
}

/// Why the notice shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Missing {
    /// No push since the meeting let us in.
    NoFirstPush,
    /// The call's push address isn't the live session's any more.
    AddressGone,
}

/// The watch's state between looks.
#[derive(Debug, Default)]
pub(super) struct PushWatch {
    /// Only the address check (b): a meeting resumed (back from a breakout
    /// room), whose resume may bring no push.
    resumed: bool,
    admitted_at: Option<Instant>,
    /// A push has been seen for the call (its count can drop back to 0
    /// when the counts are trimmed; the push still came).
    pushed: bool,
    /// When the call's address stopped being the live one, and the pushes
    /// counted then.
    lost: Option<(Instant, u64)>,
    /// The re-registrations seen so far: none before a join's first look
    /// (a call starts with none, so one done before that look is new,
    /// Codex), and for a resumed meeting from its first look (its earlier
    /// ones aren't new).
    relinks: Option<u64>,
    /// The callbacks moved to a new address since they were lost: only a
    /// push there brings them back.
    moved: bool,
}

impl PushWatch {
    /// The watch of a resumed meeting: only its push address is checked.
    pub(super) fn resumed() -> Self {
        Self {
            resumed: true,
            ..Self::default()
        }
    }

    /// The call as seen at `now`: whether (and why) its pushes are missing.
    pub(super) fn look(&mut self, now: Instant, seen: Seen) -> Option<Missing> {
        if !seen.current || !seen.admitted {
            self.admitted_at = None;
            self.lost = None;
            return None;
        }
        let since = *self.admitted_at.get_or_insert(now);
        self.pushed |= seen.pushes > 0;
        if !self.resumed && !self.pushed && now.duration_since(since) >= FIRST_PUSH_WAIT {
            return Some(Missing::NoFirstPush);
        }
        let before = self.relinks.replace(seen.relinks);
        if before
            .or((!self.resumed).then_some(0))
            .is_some_and(|r| r != seen.relinks)
        {
            // At a new address: lost (from now, if it wasn't yet) until a
            // push comes there. A push counts as one there when it came
            // after the conversation took the callbacks, not after this
            // look: Teams pushes a rosterUpdate right after the move (10 to
            // 177 ms after it in TASK-0914's live run), often before the
            // next look, and counted from the look that push would leave
            // the notice on until the next one (Codex). This errs the other
            // way only for a push still on its way to the old address as
            // the answer came: it counts as one at the new address, so the
            // notice stays off though none has come there yet. That's the
            // lesser error: a push did reach us a moment after the
            // conversation took the callbacks at the live session, while
            // the other way showed the notice wrongly after a reconnect.
            self.moved = true;
            let at = self.lost.map_or(now, |(at, _)| at);
            self.lost = Some((at, seen.pushes_at_relink));
        }
        if seen.reaches_us && !self.moved {
            self.lost = None;
            return None;
        }
        let (at, pushes) = *self.lost.get_or_insert((now, seen.pushes));
        if seen.pushes != pushes && seen.reaches_us {
            // A push at the address the conversation has: they're back.
            self.lost = None;
            self.moved = false;
            return None;
        }
        if seen.pushes != pushes {
            // A push came since (one still on its way as the socket went,
            // most likely: a stale address isn't one pushes reach): the
            // grace starts over from it, so the notice still comes if no
            // other follows (Codex).
            self.lost = Some((now, seen.pushes));
            return None;
        }
        (now.duration_since(at) >= ADDRESS_GRACE).then_some(Missing::AddressGone)
    }
}

/// Which watch may set the notice: the newest. A call that takes another's
/// place (a breakout room and back, a rejoin, a second join) starts its own
/// watch; the older call's watch ends with it and turns nothing off or on.
#[derive(Debug, Default)]
pub(super) struct Watches(std::sync::atomic::AtomicU64);

impl Watches {
    pub(super) const fn new() -> Self {
        Self(std::sync::atomic::AtomicU64::new(0))
    }

    /// A new watch: its number.
    pub(super) fn begin(&self) -> u64 {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }

    /// Whether watch `n` is still the newest.
    pub(super) fn is_latest(&self, n: u64) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed) == n
    }
}

/// How long a watched call may take to become the call shown (a resumed
/// meeting is stored once its participant list is read).
pub(super) const SHOWN_WAIT: Duration = Duration::from_secs(30);

/// Watches a call (with `state`: [`PushWatch::default`] for a join,
/// [`PushWatch::resumed`] for a resume) until it stops being the one shown:
/// `look` sees it, `show` is told each time the notice should turn on
/// (Some) or off (None).
pub(super) async fn watch<F: std::future::Future<Output = Seen>>(
    mut state: PushWatch,
    mut look: impl FnMut() -> F,
    mut show: impl FnMut(Option<Missing>),
) {
    let started = Instant::now();
    let mut was_current = false;
    let mut shown = None;
    loop {
        tokio::time::sleep(LOOK_EVERY).await;
        let seen = look().await;
        let now = state.look(Instant::now(), seen);
        if now != shown {
            shown = now;
            show(now);
        }
        was_current |= seen.current;
        if !seen.current && (was_current || started.elapsed() >= SHOWN_WAIT) {
            return;
        }
    }
}

#[cfg(test)]
#[path = "roster_push_watch_tests.rs"]
mod tests;
