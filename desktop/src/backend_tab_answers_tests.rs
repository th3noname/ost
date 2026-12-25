// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A conversation's tab answers (TASK-1092): a meeting chat's come twice,
//! the middle tier's late, and a channel's or a chat's may come after the
//! next conversation's, so an earlier load's answer mustn't replace a later
//! one's in the same slot; and a refresh of the conversation shown gets no
//! early answer. Every answer is written through TabAnswers::take
//! (AppHostBackend::put_tabs).

use super::app_host::{TabAnswer, TabAnswers, TabSlot};

/// A whole answer, `text`, for a conversation of its own.
fn take(answers: &mut TabAnswers, slot: TabSlot, ticket: u64, text: &str) -> Option<String> {
    answer(answers, slot, ticket, ("me", text), Kind::Whole, text)
}

/// Which answer of a load.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Early,
    Whole,
    Error,
}

/// `ticket`'s answer for `whose` (account, conversation).
fn answer(
    answers: &mut TabAnswers,
    slot: TabSlot,
    ticket: u64,
    whose: (&str, &str),
    kind: Kind,
    text: &str,
) -> Option<String> {
    answers.take(
        slot,
        ticket,
        TabAnswer {
            account: whose.0.to_string(),
            conversation: whose.1.to_string(),
            early: kind == Kind::Early,
            failed: kind == Kind::Error,
            text: text.to_string(),
        },
    )
}

#[test]
fn a_slow_loads_late_answers_dont_replace_a_fast_ones_in_either_slot() {
    for slot in [TabSlot::Conversation, TabSlot::Meeting] {
        let mut answers = TabAnswers::default();
        // A (a meeting chat with a slow middle tier, or a channel) is
        // asked, then B (a plain chat) before A's answers come.
        let a = answers.ask(slot);
        let b = answers.ask(slot);
        // B's answer goes in; A's early and late ones, after it, don't.
        assert_eq!(
            take(&mut answers, slot, b, "B").as_deref(),
            Some("B"),
            "{slot:?}"
        );
        assert_eq!(take(&mut answers, slot, a, "A early"), None, "{slot:?}");
        assert_eq!(take(&mut answers, slot, a, "A late"), None, "{slot:?}");
        // Asking for A again makes its answers the ones that go in.
        let a2 = answers.ask(slot);
        assert_eq!(
            take(&mut answers, slot, a2, "A").as_deref(),
            Some("A"),
            "{slot:?}"
        );
        assert_eq!(take(&mut answers, slot, b, "B"), None, "{slot:?}");
    }
}

#[test]
fn each_slot_keeps_its_own_latest_load() {
    let mut answers = TabAnswers::default();
    // The call window's meeting chat, then the conversation's strip going
    // to another chat: the call window's answers still go in.
    let meeting = answers.ask(TabSlot::Meeting);
    let strip = answers.ask(TabSlot::Conversation);
    assert!(take(&mut answers, TabSlot::Meeting, meeting, "m").is_some());
    assert!(take(&mut answers, TabSlot::Conversation, strip, "c").is_some());
    // A channel's load in the strip replaces a chat's still to come, and a
    // chat's after it replaces the channel's.
    let channel = answers.ask(TabSlot::Conversation);
    assert_eq!(
        take(&mut answers, TabSlot::Conversation, strip, "chat"),
        None
    );
    assert!(take(&mut answers, TabSlot::Conversation, channel, "channel").is_some());
    let chat = answers.ask(TabSlot::Conversation);
    assert_eq!(
        take(&mut answers, TabSlot::Conversation, channel, "channel"),
        None
    );
    assert!(take(&mut answers, TabSlot::Conversation, chat, "chat").is_some());
    assert!(take(&mut answers, TabSlot::Meeting, meeting, "m").is_some());
}

#[test]
fn a_refresh_of_the_conversation_shown_gets_no_early_answer() {
    for slot in [TabSlot::Conversation, TabSlot::Meeting] {
        let mut answers = TabAnswers::default();
        let chat = ("test1", "19:meeting_a@thread.v2");
        // A first load: the thread's tabs early, then all.
        let first = answers.ask(slot);
        assert!(answer(&mut answers, slot, first, chat, Kind::Early, "thread's").is_some());
        assert!(answer(&mut answers, slot, first, chat, Kind::Whole, "all").is_some());
        // Its refresh (a tab renamed or removed): the early answer would
        // take the middle tier's tabs away, an open app's page with them.
        let again = answers.ask(slot);
        assert_eq!(
            answer(&mut answers, slot, again, chat, Kind::Early, "thread's"),
            None,
            "{slot:?}"
        );
        assert!(answer(&mut answers, slot, again, chat, Kind::Whole, "all").is_some());
        // Another chat's load is a first one; so is the same chat's after it.
        let other = ("test1", "19:meeting_b@thread.v2");
        let b = answers.ask(slot);
        assert!(answer(&mut answers, slot, b, other, Kind::Early, "b").is_some());
        assert!(answer(&mut answers, slot, b, other, Kind::Whole, "b all").is_some());
        let back = answers.ask(slot);
        assert!(answer(&mut answers, slot, back, chat, Kind::Early, "thread's").is_some());
        assert!(answer(&mut answers, slot, back, chat, Kind::Whole, "all").is_some());
        // The same chat id for another account (switched to) is a first load.
        let switched = ("test2", chat.1);
        let s = answers.ask(slot);
        assert!(
            answer(&mut answers, slot, s, switched, Kind::Early, "thread's").is_some(),
            "{slot:?}"
        );
        assert!(answer(&mut answers, slot, s, switched, Kind::Whole, "all").is_some());
        // A load that ends in an error shows no tabs: the next one's early
        // answer goes in.
        let failed = answers.ask(slot);
        assert!(answer(&mut answers, slot, failed, switched, Kind::Error, "error").is_some());
        let retry = answers.ask(slot);
        assert!(
            answer(&mut answers, slot, retry, switched, Kind::Early, "thread's").is_some(),
            "{slot:?}: early after an error"
        );
        assert!(answer(&mut answers, slot, retry, switched, Kind::Whole, "all").is_some());
        // The slot emptied (the call window joining the same meeting again):
        // the next load is a first one.
        answers.forget(slot);
        let rejoin = answers.ask(slot);
        assert!(
            answer(
                &mut answers,
                slot,
                rejoin,
                switched,
                Kind::Early,
                "thread's"
            )
            .is_some(),
            "{slot:?}: early after forget"
        );
        assert!(answer(&mut answers, slot, rejoin, switched, Kind::Whole, "all").is_some());
        // Then a refresh during the call (an app just added): none.
        let added = answers.ask(slot);
        assert_eq!(
            answer(&mut answers, slot, added, switched, Kind::Early, "thread's"),
            None,
            "{slot:?}"
        );
    }
}
