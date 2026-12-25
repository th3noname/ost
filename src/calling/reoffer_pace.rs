// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Pacing a 1:1 call's video-limit re-offers (TASK-1007).
//!
//! Teams desktop can re-offer a 1:1 call again and again with nothing new
//! but the H.264 limits it asks of our video (`max-fs` flipping between
//! 2040 and 3600, live 2026-12-22): up to five a second, each sent 0.3 s
//! after our answer to the one before. Teams' call controller then ends the
//! leg after 99 renegotiations (`call/end` 429, subCode 10087, "Too many
//! media renegotiations have occurred on this call leg"), however long the
//! call has lasted, with all our answers accepted.
//!
//! Teams waits for each answer before it offers again, so the time we take
//! sets the pace. A re-offer that differs from the last one answered only
//! in its session version (`o=`) and those limits is answered at once the
//! first few times, then later and later ([`PACE`]), up to 30 s: a storm
//! that never stops then reaches the 99 after about 23 minutes instead of
//! 2. (Teams accepted every answer held up to 30 s, the most tried, live
//! 2026-12-23; while one is held, Teams holds back its own changes too, its
//! camera going on for one, so no answer waits longer.) Sending the camera
//! at 30 fps in a 1:1 call keeps the storm from starting most of the time
//! (0.6.3 fills a slower camera up to 30; this sender goes at the camera's
//! own rate, measured for TASK-1007). Anything else (a hold, a resume, a
//! share, a new track, new ICE) is answered at once, as before.
//!
//! If a storm goes on anyway, the camera goes off once at [`NET_AT`]
//! renegotiations on the call leg (ours counted too), with a notice: the
//! re-offers are about our video, and the call is worth more than the
//! picture. Turning it on again is the user's choice; it isn't turned off
//! a second time in that call.
//!
//! Offer/answer lets neither side offer while an offer is open, so a held
//! answer must never hold up our own changes: [`HeldAnswer::flush`], before
//! each operation of ours on the call (a hold, the camera, a share), sends
//! it first.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::{Notify, watch};

/// The fmtp parameters that only say how much video the other side takes
/// (RFC 6184 8.1, Teams' subscription by re-offer).
const LIMIT_KEYS: [&str; 7] = [
    "max-fs",
    "max-mbps",
    "max-fps",
    "max-br",
    "max-smbps",
    "max-cpb",
    "max-dpb",
];

/// How long an answer to a limits-only re-offer waits, by how many were
/// answered before it in the call: (below this many, wait seconds). Never
/// more than 30 s: Teams waits for the answer before it sends a change of
/// its own (live 2026-12-23).
pub const PACE: [(u32, u64); 4] = [(10, 0), (30, 2), (60, 5), (u32::MAX, 30)];

/// The renegotiations on a 1:1 call leg (the peer's re-offers answered and
/// our own offers) at which our camera goes off, once: 14 short of Teams'
/// 99, room for a hold, a share and turning the camera on again.
pub const NET_AT: u32 = 85;

/// [`NET_AT`], or lower in a test build (`OST_TEST_REOFFER_NET_AT`, so a
/// test call reaches it in minutes); never higher.
pub fn net_at() -> u32 {
    net_at_from(crate::dev_env_string("OST_TEST_REOFFER_NET_AT").as_deref())
}

fn net_at_from(v: Option<&str>) -> u32 {
    v.and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|&n| n > 0)
        .map_or(NET_AT, |n| n.min(NET_AT))
}

/// A call's limits-only re-offers so far, and the last offer answered.
#[derive(Debug, Default, Clone)]
pub struct ReofferPacer {
    last: Option<String>,
    paced: u32,
    /// Every renegotiation on the leg: re-offers answered, offers of ours.
    renegotiations: u32,
    /// The camera went off at [`NET_AT`] in this call.
    net_fired: bool,
}

impl ReofferPacer {
    /// How long to hold the answer to `offer` back: zero unless it changes
    /// nothing from the last offer answered but its version and limits.
    pub fn hold(&self, offer: &str) -> Duration {
        if !self.limits_only(offer) {
            return Duration::ZERO;
        }
        let secs = PACE
            .iter()
            .find(|(below, _)| self.paced < *below)
            .map_or(0, |(_, s)| *s);
        Duration::from_secs(secs)
    }

    /// `offer` was answered.
    pub fn answered(&mut self, offer: &str) {
        if self.limits_only(offer) {
            self.paced = self.paced.saturating_add(1);
        }
        self.renegotiations = self.renegotiations.saturating_add(1);
        self.last = Some(shape(offer));
    }

    /// An offer of ours went out (the camera, a share, a hold): Teams
    /// counts it towards the leg's limit too.
    pub fn offered(&mut self) {
        self.renegotiations = self.renegotiations.saturating_add(1);
    }

    /// A peer's new offer moved the leg to a new session: answered without
    /// [`Self::answered`], counted by Teams all the same.
    pub fn moved(&mut self) {
        self.renegotiations = self.renegotiations.saturating_add(1);
    }

    /// Renegotiations on the leg so far.
    pub fn renegotiations(&self) -> u32 {
        self.renegotiations
    }

    /// Whether the camera should go off now: from the leg's `at`-th
    /// renegotiation until [`Self::net_spent`].
    pub fn net_due(&self, at: u32) -> bool {
        !self.net_fired && self.renegotiations >= at
    }

    /// The camera went off for the net: never again in this call. Only
    /// once it really did (a camera still starting is left on, and the
    /// next re-offer asks again).
    pub fn net_spent(&mut self) {
        self.net_fired = true;
    }

    /// Limits-only re-offers answered so far.
    pub fn paced(&self) -> u32 {
        self.paced
    }

    fn limits_only(&self, offer: &str) -> bool {
        self.last.as_deref() == Some(shape(offer).as_str())
    }
}

/// A call leg's [`ReofferPacer`], shared by the media sessions a new offer
/// moves the leg through: Teams counts the leg's renegotiations, not a
/// session's, and the net is the leg's too.
#[derive(Debug, Default, Clone)]
pub struct LegPace(Arc<std::sync::Mutex<ReofferPacer>>);

impl LegPace {
    /// The leg's pacer.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, ReofferPacer> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A peer's new offer moved the leg to `self`, a new session: it takes
    /// the leg's pacer over and counts that offer ([`ReofferPacer::moved`]).
    pub fn moved_from(&mut self, old: &Self) {
        *self = old.clone();
        self.lock().moved();
    }

    /// The net, when it's due on this leg at `at`: a handle to this very
    /// leg, which stays its own whatever call is shown when it's spent.
    pub fn net_due(&self, at: u32) -> Option<NetDue> {
        self.lock().net_due(at).then(|| NetDue(self.clone()))
    }
}

/// The net due on one leg ([`LegPace::net_due`]).
#[derive(Debug, Clone)]
pub struct NetDue(LegPace);

impl NetDue {
    /// The camera goes off for the net now: spent on its own leg, never
    /// again in that call. False when it already was (an earlier re-offer's
    /// turn came first): then the camera is left alone.
    pub fn spend(&self) -> bool {
        let mut p = self.0.lock();
        !std::mem::replace(&mut p.net_fired, true)
    }
}

/// The answer held back now, if any, and the re-offers' order around it.
#[derive(Default)]
pub struct HeldAnswer {
    /// Re-offers received: a held answer goes out only if none came after
    /// its offer.
    seq: AtomicU64,
    held: std::sync::Mutex<Option<Held>>,
}

struct Held {
    seq: u64,
    wake: Arc<Notify>,
    /// Closed once the held answer is sent, or left.
    done: watch::Receiver<()>,
}

/// A held answer's turn to go out: keep it until the answer is sent;
/// dropping it lets the operations [`HeldAnswer::flush`] held up go on.
pub struct AnswerTurn<'a> {
    owner: &'a HeldAnswer,
    seq: u64,
    _done: watch::Sender<()>,
}

impl Drop for AnswerTurn<'_> {
    fn drop(&mut self) {
        self.owner.forget(self.seq);
    }
}

/// An answer held back ([`HeldAnswer::hold`]); dropped unwaited, it is
/// left.
pub struct Holding<'a> {
    turn: AnswerTurn<'a>,
    wake: Arc<Notify>,
}

impl<'a> Holding<'a> {
    /// Waits `hold`, or until [`HeldAnswer::flush`]ed: the answer's turn to
    /// go out, or None when a newer re-offer came meanwhile (that one is
    /// answered instead).
    pub async fn wait(self, hold: Duration) -> Option<AnswerTurn<'a>> {
        tokio::select! {
            () = tokio::time::sleep(hold) => {}
            () = self.wake.notified() => {}
        }
        let owner = self.turn.owner;
        (owner.seq.load(Ordering::SeqCst) == self.turn.seq).then_some(self.turn)
    }
}

impl HeldAnswer {
    pub const fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            held: std::sync::Mutex::new(None),
        }
    }

    /// A re-offer came: its number, for [`Self::wait`].
    pub fn offered(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Holds the answer to re-offer `seq` back from now on, before its task
    /// runs, so that a [`Self::flush`] from this moment on waits for it;
    /// [`Holding::wait`] then holds it for its time.
    pub fn hold(&self, seq: u64) -> Holding<'_> {
        let wake = Arc::new(Notify::new());
        let (tx, rx) = watch::channel(());
        let older = self.lock().replace(Held {
            seq,
            wake: wake.clone(),
            done: rx,
        });
        // An older held answer is left at once: this offer replaced it.
        if let Some(o) = older {
            o.wake.notify_one();
        }
        Holding {
            turn: AnswerTurn {
                owner: self,
                seq,
                _done: tx,
            },
            wake,
        }
    }

    /// Before an operation of ours on the call: an answer held back goes
    /// out now (or is left, if a newer re-offer came), and this returns
    /// once it has.
    pub async fn flush(&self) {
        let pending = self
            .lock()
            .as_ref()
            .map(|h| (h.wake.clone(), h.done.clone()));
        if let Some((wake, mut done)) = pending {
            wake.notify_one();
            // Closed when the answer is sent or left.
            while done.changed().await.is_ok() {}
        }
    }

    fn forget(&self, seq: u64) {
        let mut held = self.lock();
        if held.as_ref().is_some_and(|h| h.seq == seq) {
            *held = None;
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The offer without its session version and video limits.
fn shape(offer: &str) -> String {
    let mut out = String::with_capacity(offer.len());
    for l in offer.lines().map(str::trim_end) {
        if l.starts_with("o=") || l.is_empty() {
            continue;
        }
        match l.strip_prefix("a=fmtp:").and_then(|r| r.split_once(' ')) {
            Some((pt, params)) => {
                let kept: Vec<&str> = params
                    .split(';')
                    .map(str::trim)
                    .filter(|kv| {
                        let k = kv.split_once('=').map_or(*kv, |(k, _)| k).trim();
                        !kv.is_empty() && !LIMIT_KEYS.contains(&k)
                    })
                    .collect();
                out.push_str("a=fmtp:");
                out.push_str(pt);
                out.push(' ');
                out.push_str(&kept.join(";"));
            }
            None => out.push_str(l),
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    /// Teams desktop's storm re-offer (2026-12-22, shortened): `version`
    /// in o=, `fs` as max-fs.
    fn offer(version: u32, fs: u32, audio: &str) -> String {
        format!(
            "v=0\r\no=- 1 {version} IN IP4 127.0.0.1\r\ns=session\r\nt=0 0\r\n\
             m=audio 50000 UDP/TLS/RTP/SAVPF 111\r\na=mid:1\r\na={audio}\r\n\
             a=rtpmap:111 OPUS/48000/2\r\n\
             m=video 50002 UDP/TLS/RTP/SAVPF 107\r\na=mid:2\r\na=sendrecv\r\n\
             a=rtpmap:107 H264/90000\r\n\
             a=fmtp:107 profile-level-id=42e01f;packetization-mode=1;max-fs={fs};max-mbps=108000\r\n\
             a=ssrc:100 cname:x\r\n"
        )
    }

    /// When the n-th answer goes out in a storm of identical-but-for-limits
    /// re-offers, each sent 0.3 s after the answer before (Teams desktop).
    fn storm(n: usize) -> Vec<f64> {
        let mut p = ReofferPacer::default();
        let (mut t, mut sent) = (0.0, Vec::new());
        for i in 0..n {
            let o = offer(
                i as u32 + 3,
                if i % 2 == 0 { 2040 } else { 3600 },
                "sendrecv",
            );
            t += 0.3 + p.hold(&o).as_secs_f64();
            p.answered(&o);
            sent.push(t);
        }
        sent
    }

    #[test]
    fn a_storm_of_limits_only_re_offers_reaches_teams_99_after_20_minutes_not_2() {
        let sent = storm(200);
        // The 99th renegotiation ends the leg: our 98th answer (the first
        // offer was the call's own) comes after more than 20 minutes (with
        // every answer at once: 30 s).
        assert!(sent[97] > 20.0 * 60.0, "98th answer at {} s", sent[97]);
        // The first few are answered at once (a tile resized once or twice).
        assert!(sent[9] < 5.0, "10th answer at {} s", sent[9]);
        // No answer is ever held more than 30 s: Teams' own changes wait
        // for it.
        let longest = sent.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(longest <= 30.3 + 1e-9, "an answer held {longest} s");
    }

    #[test]
    fn the_camera_goes_off_once_at_the_threshold_not_below_it_nor_again() {
        let mut p = ReofferPacer::default();
        for i in 0..(NET_AT - 2) {
            p.answered(&offer(
                i + 3,
                if i % 2 == 0 { 2040 } else { 3600 },
                "sendrecv",
            ));
            assert!(!p.net_due(NET_AT), "due after {} answers", i + 1);
        }
        // Our own camera change counts too.
        p.offered();
        assert!(!p.net_due(NET_AT));
        p.answered(&offer(NET_AT + 2, 2040, "sendrecv"));
        assert_eq!(p.renegotiations(), NET_AT);
        assert!(p.net_due(NET_AT), "not due at {NET_AT}");
        p.net_spent();
        // The camera went off (our offer); the user turns it on again
        // (ours too), and the storm goes on: never a second time.
        p.offered();
        p.offered();
        for i in 0..20 {
            p.answered(&offer(
                NET_AT + 3 + i,
                if i % 2 == 0 { 3600 } else { 2040 },
                "sendrecv",
            ));
            assert!(!p.net_due(NET_AT), "due again after the user's camera");
        }
    }

    #[test]
    fn the_net_isnt_spent_while_nothing_went_off() {
        let mut p = ReofferPacer::default();
        for i in 0..NET_AT {
            p.answered(&offer(i + 3, 2040, "sendrecv"));
        }
        // Due, but the camera was still starting: nothing went off, so the
        // next re-offer asks again.
        assert!(p.net_due(NET_AT));
        p.answered(&offer(NET_AT + 3, 3600, "sendrecv"));
        assert!(p.net_due(NET_AT), "spent with the camera left on");
        p.net_spent();
        p.answered(&offer(NET_AT + 4, 2040, "sendrecv"));
        assert!(!p.net_due(NET_AT));
    }

    #[test]
    fn a_new_call_counts_from_zero() {
        let mut p = ReofferPacer::default();
        for i in 0..NET_AT {
            p.answered(&offer(i + 3, 2040, "sendrecv"));
        }
        assert!(p.net_due(NET_AT));
        p.net_spent();
        let fresh = ReofferPacer::default();
        assert_eq!(fresh.renegotiations(), 0);
        assert_eq!(fresh.paced(), 0);
        assert!(!fresh.net_due(NET_AT));
    }

    #[test]
    fn a_new_offer_that_moves_the_leg_counts_too() {
        // N re-offers answered, then a new offer moves the leg to a new
        // session: Teams counts N + 1, and so do we.
        let old = LegPace::default();
        for i in 0..NET_AT - 1 {
            old.lock().answered(&offer(i + 3, 2040, "sendrecv"));
        }
        assert!(old.net_due(NET_AT).is_none());
        let mut fresh = LegPace::default();
        fresh.moved_from(&old);
        assert_eq!(fresh.lock().renegotiations(), NET_AT);
        assert!(
            fresh.net_due(NET_AT).is_some(),
            "the moving offer wasn't counted"
        );
        // The leg's count goes on in the new session.
        fresh.lock().answered(&offer(NET_AT + 3, 3600, "sendrecv"));
        assert_eq!(fresh.lock().renegotiations(), NET_AT + 1);
    }

    #[test]
    fn the_net_is_spent_on_its_own_call_whatever_call_is_shown() {
        // The net comes due on call A; call B is shown by the time A's
        // camera goes off. A is spent, B isn't.
        let (a, b) = (LegPace::default(), LegPace::default());
        for i in 0..NET_AT {
            a.lock().answered(&offer(i + 3, 2040, "sendrecv"));
            b.lock().answered(&offer(i + 3, 2040, "sendrecv"));
        }
        let due = a.net_due(NET_AT).expect("due on A");
        assert!(due.spend());
        assert!(a.net_due(NET_AT).is_none(), "A wasn't spent");
        assert!(
            b.net_due(NET_AT).is_some(),
            "B was spent without its camera going off"
        );
    }

    #[test]
    fn two_reoffers_due_at_once_turn_the_camera_off_once() {
        // Two re-offers answered before the first one's camera went off:
        // both found the net due, only the first spends it.
        let leg = LegPace::default();
        for i in 0..NET_AT {
            leg.lock().answered(&offer(i + 3, 2040, "sendrecv"));
        }
        let first = leg.net_due(NET_AT).expect("due");
        let second = leg.net_due(NET_AT).expect("due");
        assert!(first.spend());
        assert!(!second.spend(), "the camera would go off twice");
        assert!(leg.net_due(NET_AT).is_none());
    }

    #[test]
    fn a_test_build_may_lower_the_threshold_never_raise_it() {
        assert_eq!(net_at_from(None), NET_AT);
        assert_eq!(net_at_from(Some("12")), 12);
        assert_eq!(net_at_from(Some(" 12 ")), 12);
        assert_eq!(net_at_from(Some("500")), NET_AT);
        assert_eq!(net_at_from(Some("0")), NET_AT);
        assert_eq!(net_at_from(Some("many")), NET_AT);
    }

    #[test]
    fn a_hold_or_a_share_in_a_storm_is_answered_at_once() {
        let mut p = ReofferPacer::default();
        for i in 0..60 {
            let o = offer(i + 3, if i % 2 == 0 { 2040 } else { 3600 }, "sendrecv");
            p.answered(&o);
        }
        assert_eq!(p.paced(), 59);
        assert_eq!(p.hold(&offer(63, 2040, "sendrecv")), Duration::from_secs(5));
        // A hold: the audio stops sending.
        assert_eq!(p.hold(&offer(63, 2040, "sendonly")), Duration::ZERO);
        // A share: a line added.
        let share = offer(63, 2040, "sendrecv")
            + "m=video 50004 UDP/TLS/RTP/SAVPF 107\r\na=mid:3\r\na=content:slides\r\n";
        assert_eq!(p.hold(&share), Duration::ZERO);
        // A new track: new SSRCs.
        let track = offer(63, 2040, "sendrecv").replace("a=ssrc:100", "a=ssrc:200");
        assert_eq!(p.hold(&track), Duration::ZERO);
        // The resume after a hold is answered at once too.
        p.answered(&offer(64, 2040, "sendonly"));
        assert_eq!(p.hold(&offer(65, 2040, "sendrecv")), Duration::ZERO);
    }

    /// A hold of ours while an answer is held: the answer goes out first,
    /// at once, and only then our offer.
    #[tokio::test(start_paused = true)]
    async fn a_local_change_sends_the_held_answer_first() {
        static HELD: HeldAnswer = HeldAnswer::new();
        let order = Arc::new(std::sync::Mutex::new(Vec::new()));
        let start = tokio::time::Instant::now();
        let seq = HELD.offered();
        let o = order.clone();
        let answer = tokio::spawn(async move {
            let turn = HELD.hold(seq).wait(Duration::from_secs(600)).await;
            assert!(turn.is_some(), "no newer re-offer came: it is answered");
            // Sending the answer takes a while.
            tokio::time::sleep(Duration::from_millis(300)).await;
            o.lock().unwrap().push(("answer", start.elapsed()));
        });
        tokio::time::sleep(Duration::from_secs(2)).await;
        HELD.flush().await;
        order.lock().unwrap().push(("our hold", start.elapsed()));
        answer.await.unwrap();
        let order = order.lock().unwrap().clone();
        assert_eq!(
            order.iter().map(|o| o.0).collect::<Vec<_>>(),
            ["answer", "our hold"]
        );
        assert!(order[1].1 < Duration::from_secs(3), "{order:?}");
        // Nothing held now: a flush goes straight on.
        HELD.flush().await;
    }

    /// A change of ours right after a re-offer, before the task holding its
    /// answer has run at all: the answer is held from the moment it is
    /// received, so it still goes out first, at once.
    #[tokio::test(start_paused = true)]
    async fn a_local_change_before_the_held_answers_task_runs_still_sends_it_first() {
        static HELD: HeldAnswer = HeldAnswer::new();
        let sent = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let start = tokio::time::Instant::now();
        let seq = HELD.offered();
        let holding = HELD.hold(seq);
        let s = sent.clone();
        let answer = tokio::spawn(async move {
            let turn = holding.wait(Duration::from_secs(30)).await;
            assert!(turn.is_some(), "no newer re-offer came: it is answered");
            s.store(true, Ordering::SeqCst);
        });
        // No yield since the spawn: the task hasn't been polled yet.
        HELD.flush().await;
        assert!(
            sent.load(Ordering::SeqCst),
            "our change went before the answer"
        );
        assert!(start.elapsed() < Duration::from_secs(1));
        answer.await.unwrap();
    }

    /// A newer re-offer while an answer is held: the held one is left, and
    /// a flush for the newer one's answer doesn't wait for 10 minutes.
    #[tokio::test(start_paused = true)]
    async fn a_newer_re_offer_leaves_the_held_answer() {
        static HELD: HeldAnswer = HeldAnswer::new();
        let start = tokio::time::Instant::now();
        let old = HELD.offered();
        let held = tokio::spawn(async move {
            HELD.hold(old)
                .wait(Duration::from_secs(600))
                .await
                .is_some()
        });
        tokio::time::sleep(Duration::from_secs(1)).await;
        let _newer = HELD.offered();
        HELD.flush().await;
        assert!(!held.await.unwrap(), "the held answer is left");
        assert!(start.elapsed() < Duration::from_secs(2));
        // Unflushed, a held answer waits its time.
        let seq = HELD.offered();
        let t = tokio::time::Instant::now();
        assert!(HELD.hold(seq).wait(Duration::from_secs(30)).await.is_some());
        assert_eq!(t.elapsed(), Duration::from_secs(30));
    }

    #[test]
    fn the_first_re_offer_and_an_unchanged_codec_line_are_told_apart() {
        let p = ReofferPacer::default();
        // Nothing answered yet: at once.
        assert_eq!(p.hold(&offer(3, 2040, "sendrecv")), Duration::ZERO);
        let mut p = ReofferPacer::default();
        p.answered(&offer(3, 2040, "sendrecv"));
        // Another profile is a change, not a limit.
        let other = offer(4, 2040, "sendrecv").replace("42e01f", "640c1f");
        assert!(!p.limits_only(&other));
        assert!(p.limits_only(&offer(4, 3600, "sendrecv")));
        assert!(p.limits_only(&offer(4, 2040, "sendrecv")));
    }
}
