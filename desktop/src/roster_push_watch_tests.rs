// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The meeting push watch (roster_push_watch.rs).

use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn seen(admitted: bool, pushes: u64, reaches_us: bool) -> Seen {
    Seen {
        current: true,
        admitted,
        pushes,
        reaches_us,
        relinks: 0,
        pushes_at_relink: pushes,
    }
}

const S: Duration = Duration::from_secs(1);

/// What the notice was told, and when (seconds into the run).
type Shown = (u64, Option<Missing>);

#[test]
fn a_meeting_with_no_push_since_it_let_us_in_shows_it_after_the_wait() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    // In the lobby: never, however long.
    for s in 0..30 {
        assert_eq!(w.look(t0 + S * s, seen(false, 0, true)), None);
    }
    // Let in at 30 s: the wait counts from then.
    let t1 = t0 + S * 30;
    assert_eq!(w.look(t1, seen(true, 0, true)), None);
    assert_eq!(w.look(t1 + FIRST_PUSH_WAIT - S, seen(true, 0, true)), None);
    assert_eq!(
        w.look(t1 + FIRST_PUSH_WAIT, seen(true, 0, true)),
        Some(Missing::NoFirstPush)
    );
    // A push takes it away.
    assert_eq!(w.look(t1 + FIRST_PUSH_WAIT + S, seen(true, 1, true)), None);
}

#[test]
fn a_slow_first_push_inside_the_wait_never_shows_it() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, seen(true, 0, true)), None);
    // The slowest measured first push was 264 ms after the join; one at
    // 9 s is still in time.
    assert_eq!(w.look(t0 + S * 9, seen(true, 1, true)), None);
    for s in 10..120 {
        assert_eq!(w.look(t0 + S * s, seen(true, 1, true)), None);
    }
}

#[test]
fn a_push_address_that_isnt_the_live_sessions_shows_it_until_a_push_comes() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, seen(true, 3, true)), None);
    // The socket reconnects at 60 s: a moment with no session, then a new
    // one at another address.
    let t1 = t0 + S * 60;
    assert_eq!(w.look(t1, seen(true, 3, false)), None);
    assert_eq!(w.look(t1 + ADDRESS_GRACE - S, seen(true, 3, false)), None);
    assert_eq!(
        w.look(t1 + ADDRESS_GRACE, seen(true, 3, false)),
        Some(Missing::AddressGone)
    );
    assert_eq!(
        w.look(t1 + ADDRESS_GRACE * 5, seen(true, 3, false)),
        Some(Missing::AddressGone)
    );
    // A push came after all: off, and the grace starts over from it.
    let t2 = t1 + ADDRESS_GRACE * 6;
    assert_eq!(w.look(t2, seen(true, 4, false)), None);
    assert_eq!(w.look(t2 + ADDRESS_GRACE - S, seen(true, 4, false)), None);
    assert_eq!(
        w.look(t2 + ADDRESS_GRACE, seen(true, 4, false)),
        Some(Missing::AddressGone)
    );
}

/// A push still on its way as the socket went (counted just after the
/// first look at the stale address) doesn't keep the notice away for the
/// rest of the meeting: ten seconds with no other push still show it
/// (Codex).
#[test]
fn a_last_push_counted_after_the_address_went_only_starts_the_grace_over() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, seen(true, 3, true)), None);
    let t1 = t0 + S * 60;
    assert_eq!(w.look(t1, seen(true, 3, false)), None);
    assert_eq!(w.look(t1 + S, seen(true, 4, false)), None);
    assert_eq!(w.look(t1 + ADDRESS_GRACE, seen(true, 4, false)), None);
    assert_eq!(
        w.look(t1 + S + ADDRESS_GRACE, seen(true, 4, false)),
        Some(Missing::AddressGone)
    );
    for s in 0..600 {
        assert_eq!(
            w.look(t1 + S * 12 + ADDRESS_GRACE + S * s, seen(true, 4, false)),
            Some(Missing::AddressGone)
        );
    }
}

#[test]
fn a_reconnect_that_comes_back_at_the_same_address_inside_the_grace_never_shows_it() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, seen(true, 1, true)), None);
    assert_eq!(w.look(t0 + S, seen(true, 1, false)), None);
    assert_eq!(w.look(t0 + S * 5, seen(true, 1, true)), None);
    // The grace starts over at the next loss.
    assert_eq!(w.look(t0 + S * 6, seen(true, 1, false)), None);
    assert_eq!(w.look(t0 + S * 15, seen(true, 1, false)), None);
    assert_eq!(
        w.look(t0 + S * 16, seen(true, 1, false)),
        Some(Missing::AddressGone)
    );
}

#[test]
fn held_in_the_lobby_again_hides_it() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    w.look(t0, seen(true, 0, true));
    assert!(w.look(t0 + FIRST_PUSH_WAIT, seen(true, 0, true)).is_some());
    assert_eq!(w.look(t0 + FIRST_PUSH_WAIT + S, seen(false, 0, true)), None);
}

/// The forced no-push run: a meeting whose pushes never come shows the
/// notice once, FIRST_PUSH_WAIT after it let us in; the first push hides
/// it; the call ending ends the watch with the notice off.
#[tokio::test(start_paused = true)]
async fn a_meeting_whose_pushes_never_come_turns_the_notice_on_then_a_push_turns_it_off() {
    let pushes = Rc::new(Cell::new(0u64));
    let current = Rc::new(Cell::new(true));
    let shown: Rc<RefCell<Vec<Shown>>> = Rc::default();
    let start = Instant::now();
    let secs = move || Instant::now().duration_since(start).as_secs();
    let watch = {
        let (pushes, current, shown) = (pushes.clone(), current.clone(), shown.clone());
        async move {
            watch(
                PushWatch::default(),
                || {
                    let s = Seen {
                        current: current.get(),
                        admitted: true,
                        pushes: pushes.get(),
                        reaches_us: true,
                        relinks: 0,
                        pushes_at_relink: 0,
                    };
                    async move { s }
                },
                |m| shown.borrow_mut().push((secs(), m)),
            )
            .await
        }
    };
    let drive = async {
        // (Half-way between looks, so the order is the clock's.)
        tokio::time::sleep(Duration::from_millis(30_500)).await;
        pushes.set(1);
        tokio::time::sleep(Duration::from_secs(30)).await;
        current.set(false);
    };
    tokio::join!(watch, drive);
    // First looked at 1 s in: admitted from then, so shown at 11 s.
    let first = LOOK_EVERY.as_secs() + FIRST_PUSH_WAIT.as_secs();
    assert_eq!(
        *shown.borrow(),
        vec![(first, Some(Missing::NoFirstPush)), (31, None)]
    );
}

#[tokio::test(start_paused = true)]
async fn the_watch_ends_with_the_call_and_turns_the_notice_off() {
    let current = Rc::new(Cell::new(true));
    let shown: Rc<RefCell<Vec<Option<Missing>>>> = Rc::default();
    let watch = {
        let (current, shown) = (current.clone(), shown.clone());
        async move {
            watch(
                PushWatch::default(),
                || {
                    let s = seen(true, 0, true);
                    let s = Seen {
                        current: current.get(),
                        ..s
                    };
                    async move { s }
                },
                |m| shown.borrow_mut().push(m),
            )
            .await
        }
    };
    let drive = async {
        tokio::time::sleep(Duration::from_millis(20_500)).await;
        current.set(false);
    };
    tokio::join!(watch, drive);
    assert_eq!(*shown.borrow(), vec![Some(Missing::NoFirstPush), None]);
}

#[test]
fn a_push_seen_once_counts_even_if_the_counts_are_trimmed_later() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, seen(true, 2, true)), None);
    // (note_roster_push trims the counts past 32 calls' worth.)
    assert_eq!(w.look(t0 + FIRST_PUSH_WAIT * 3, seen(true, 0, true)), None);
}

/// A call that takes another's place (a breakout room, a rejoin after a
/// drop, joining again): the new call's watch owns the notice from its
/// start, and the old call's watch, ending later, turns nothing off.
#[tokio::test(start_paused = true)]
async fn an_older_calls_watch_ending_leaves_the_newer_calls_notice_alone() {
    let watches = Rc::new(Watches::new());
    let notice = Rc::new(Cell::new(false));
    let a_current = Rc::new(Cell::new(true));
    // The glue: a watch sets the notice only while it's the newest, and a
    // new call's watch starts with it off.
    let run = |n: u64, current: Rc<Cell<bool>>| {
        let (watches, notice) = (watches.clone(), notice.clone());
        async move {
            watch(
                PushWatch::default(),
                || {
                    let s = Seen {
                        current: current.get(),
                        admitted: true,
                        pushes: 0,
                        reaches_us: true,
                        relinks: 0,
                        pushes_at_relink: 0,
                    };
                    async move { s }
                },
                |m| {
                    if watches.is_latest(n) {
                        notice.set(m.is_some())
                    }
                },
            )
            .await
        }
    };
    let a = watches.begin();
    let first = run(a, a_current.clone());
    let then = async {
        // Call a's pushes are missing: its notice is on at 11 s.
        tokio::time::sleep(Duration::from_millis(15_500)).await;
        assert!(notice.get());
        // Call b takes its place: a new watch, the notice off.
        let b = watches.begin();
        notice.set(false);
        assert!(!watches.is_latest(a));
        let b_current = Rc::new(Cell::new(true));
        let second = run(b, b_current.clone());
        let later = async {
            // b's own pushes are missing too: on again at its 11 s.
            tokio::time::sleep(Duration::from_millis(12_000)).await;
            assert!(notice.get());
            // a's watch only ends now, and turns b's notice off: never.
            a_current.set(false);
            tokio::time::sleep(Duration::from_secs(3)).await;
            assert!(notice.get());
            b_current.set(false);
        };
        tokio::join!(second, later);
        // b ended: its watch turned its own notice off.
        assert!(!notice.get());
    };
    tokio::join!(first, then);
}

#[test]
fn only_the_newest_watch_is_the_latest() {
    let w = Watches::new();
    let a = w.begin();
    assert!(w.is_latest(a));
    let b = w.begin();
    assert!(!w.is_latest(a));
    assert!(w.is_latest(b));
}

#[test]
fn a_resumed_meeting_is_watched_for_its_address_only() {
    let mut w = PushWatch::resumed();
    let t0 = Instant::now();
    // No push since the resume, for minutes: nothing said.
    for s in 0..300 {
        assert_eq!(w.look(t0 + S * s, seen(true, 0, true)), None);
    }
    // Its address stops being the live session's: said after the grace.
    let t1 = t0 + S * 300;
    assert_eq!(w.look(t1, seen(true, 0, false)), None);
    assert_eq!(
        w.look(t1 + ADDRESS_GRACE, seen(true, 0, false)),
        Some(Missing::AddressGone)
    );
}

/// A resumed meeting is stored once its participant list is read: its
/// watch waits for it to be the call shown instead of ending at once.
#[tokio::test(start_paused = true)]
async fn a_watch_waits_for_its_call_to_be_shown() {
    let current = Rc::new(Cell::new(false));
    let shown: Rc<RefCell<Vec<Option<Missing>>>> = Rc::default();
    let watching = {
        let (current, shown) = (current.clone(), shown.clone());
        async move {
            watch(
                PushWatch::default(),
                || {
                    let s = Seen {
                        current: current.get(),
                        ..seen(true, 0, true)
                    };
                    async move { s }
                },
                |m| shown.borrow_mut().push(m),
            )
            .await
        }
    };
    let drive = async {
        tokio::time::sleep(Duration::from_millis(3_500)).await;
        current.set(true);
        tokio::time::sleep(Duration::from_secs(20)).await;
        current.set(false);
    };
    tokio::join!(watching, drive);
    // Shown 10 s after it became the call shown (looked at from 4 s), then off.
    assert_eq!(*shown.borrow(), vec![Some(Missing::NoFirstPush), None]);
}

#[tokio::test(start_paused = true)]
async fn a_watch_whose_call_never_shows_ends() {
    let shown: Rc<RefCell<Vec<Option<Missing>>>> = Rc::default();
    let s2 = shown.clone();
    let start = Instant::now();
    watch(
        PushWatch::default(),
        || {
            let s = Seen {
                current: false,
                ..seen(true, 0, true)
            };
            async move { s }
        },
        |m| s2.borrow_mut().push(m),
    )
    .await;
    assert!(shown.borrow().is_empty());
    // It gave the call SHOWN_WAIT to show, and no longer.
    let waited = Instant::now().duration_since(start);
    assert!(waited >= SHOWN_WAIT && waited <= SHOWN_WAIT + LOOK_EVERY);
}

// --- Callbacks registered again at a new address (TASK-0914) -------------

fn moved(pushes: u64, reaches_us: bool, relinks: u64) -> Seen {
    Seen {
        relinks,
        ..seen(true, pushes, reaches_us)
    }
}

/// The conversation answering the re-registration doesn't show the pushes
/// reach us: only a push at the new address takes the notice away.
#[test]
fn callbacks_moved_to_a_new_address_still_show_it_until_a_push_comes_there() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, moved(3, true, 0)), None);
    // The socket reconnects at 60 s; the conversation takes the callbacks
    // at the new address 3 s later.
    let t1 = t0 + S * 60;
    assert_eq!(w.look(t1, moved(3, false, 0)), None);
    assert_eq!(w.look(t1 + S * 3, moved(3, true, 1)), None);
    assert_eq!(w.look(t1 + ADDRESS_GRACE - S, moved(3, true, 1)), None);
    for s in 0..600 {
        assert_eq!(
            w.look(t1 + ADDRESS_GRACE + S * s, moved(3, true, 1)),
            Some(Missing::AddressGone)
        );
    }
    // A push there: off, for good.
    let t2 = t1 + ADDRESS_GRACE + S * 600;
    assert_eq!(w.look(t2, moved(4, true, 1)), None);
    for s in 1..600 {
        assert_eq!(w.look(t2 + S * s, moved(4, true, 1)), None);
    }
}

/// A reconnect and its re-registration both between two looks.
#[test]
fn a_move_between_two_looks_still_waits_for_a_push() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, moved(3, true, 0)), None);
    assert_eq!(w.look(t0 + S, moved(3, true, 1)), None);
    assert_eq!(w.look(t0 + S + ADDRESS_GRACE - S, moved(3, true, 1)), None);
    assert_eq!(
        w.look(t0 + S + ADDRESS_GRACE, moved(3, true, 1)),
        Some(Missing::AddressGone)
    );
    assert_eq!(w.look(t0 + S * 30, moved(5, true, 1)), None);
}

/// A push that came before the move (on its way as the socket went) isn't
/// one at the new address.
#[test]
fn a_push_from_before_the_move_doesnt_bring_them_back() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, moved(3, true, 0)), None);
    let t1 = t0 + S * 60;
    assert_eq!(w.look(t1, moved(3, false, 0)), None);
    assert_eq!(w.look(t1 + S, moved(4, false, 0)), None);
    assert_eq!(w.look(t1 + S * 2, moved(4, true, 1)), None);
    assert_eq!(
        w.look(t1 + S + ADDRESS_GRACE, moved(4, true, 1)),
        Some(Missing::AddressGone)
    );
}

/// Moved again before any push came: still missing; a push at the second
/// new address brings them back.
#[test]
fn moved_twice_waits_for_a_push_at_the_latest_address() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, moved(3, true, 0)), None);
    assert_eq!(w.look(t0 + S, moved(3, true, 1)), None);
    assert_eq!(w.look(t0 + S * 5, moved(3, false, 1)), None);
    assert_eq!(w.look(t0 + S * 8, moved(3, true, 2)), None);
    assert_eq!(
        w.look(t0 + S + ADDRESS_GRACE, moved(3, true, 2)),
        Some(Missing::AddressGone)
    );
    assert_eq!(w.look(t0 + S * 40, moved(4, true, 2)), None);
}

/// A resumed meeting (back from a breakout room) may have moved before:
/// those moves aren't new to its watch.
#[test]
fn a_resumed_meetings_earlier_moves_arent_new() {
    let mut w = PushWatch::resumed();
    let t0 = Instant::now();
    for s in 0..120 {
        assert_eq!(w.look(t0 + S * s, moved(0, true, 2)), None);
    }
    // Its next one is.
    assert_eq!(w.look(t0 + S * 120, moved(0, true, 3)), None);
    assert_eq!(
        w.look(t0 + S * 120 + ADDRESS_GRACE, moved(0, true, 3)),
        Some(Missing::AddressGone)
    );
}

fn relinked(pushes: u64, relinks: u64, pushes_at_relink: u64) -> Seen {
    Seen {
        relinks,
        pushes_at_relink,
        ..seen(true, pushes, true)
    }
}

/// The reconnect, the move and Teams' push right after it, all between two
/// looks (Codex): the push came after the move, so they're back at once.
#[test]
fn a_push_right_after_a_move_between_two_looks_keeps_it_off() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, relinked(3, 0, 0)), None);
    for s in 1..600 {
        assert_eq!(w.look(t0 + S * s, relinked(4, 1, 3)), None);
    }
}

/// The same move with no push after it still shows it after the grace.
#[test]
fn a_move_between_two_looks_with_no_push_after_it_shows_it() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, relinked(3, 0, 0)), None);
    assert_eq!(w.look(t0 + S, relinked(3, 1, 3)), None);
    assert_eq!(w.look(t0 + ADDRESS_GRACE, relinked(3, 1, 3)), None);
    assert_eq!(
        w.look(t0 + S + ADDRESS_GRACE, relinked(3, 1, 3)),
        Some(Missing::AddressGone)
    );
    assert_eq!(w.look(t0 + S * 30, relinked(4, 1, 3)), None);
}

/// Two moves in a row between two looks: only a push after the second
/// counts, whether one came between them or not.
#[test]
fn two_moves_between_two_looks_wait_for_a_push_after_the_second() {
    // No push between the moves, one after the second: off.
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    assert_eq!(w.look(t0, relinked(3, 0, 0)), None);
    for s in 1..60 {
        assert_eq!(w.look(t0 + S * s, relinked(4, 2, 3)), None);
    }
    // A push at the first new address, then the second move, nothing
    // after it: shown after the grace, off with a push there.
    let mut w = PushWatch::default();
    assert_eq!(w.look(t0, relinked(3, 0, 0)), None);
    assert_eq!(w.look(t0 + S, relinked(4, 2, 4)), None);
    assert_eq!(
        w.look(t0 + S + ADDRESS_GRACE, relinked(4, 2, 4)),
        Some(Missing::AddressGone)
    );
    assert_eq!(w.look(t0 + S * 30, relinked(5, 2, 4)), None);
}

/// The join's push on the old session, then the reconnect and the move,
/// all before a new watch's first look (Codex): a join's call starts with
/// no move, so this one is new, and only a push after it counts.
#[test]
fn a_move_before_a_joins_first_look_still_waits_for_a_push() {
    let mut w = PushWatch::default();
    let t0 = Instant::now();
    // Codex's case word for word: pushes = pushes_at_relink = 1, relinks
    // = 1 on the first look, then nothing.
    assert_eq!(w.look(t0, relinked(1, 1, 1)), None);
    assert_eq!(w.look(t0 + ADDRESS_GRACE - S, relinked(1, 1, 1)), None);
    for s in 0..600 {
        assert_eq!(
            w.look(t0 + ADDRESS_GRACE + S * s, relinked(1, 1, 1)),
            Some(Missing::AddressGone)
        );
    }
    // A push there: off.
    assert_eq!(w.look(t0 + S * 700, relinked(2, 1, 1)), None);
    // Teams' push right after the move, before that first look: off from
    // the start.
    let mut w = PushWatch::default();
    for s in 0..600 {
        assert_eq!(w.look(t0 + S * s, relinked(2, 1, 1)), None);
    }
}
