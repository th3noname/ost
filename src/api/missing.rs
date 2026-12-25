// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Reads the chat service answered 404 for (nothing there yet), or refused
//! for good, by account: asked again only after something here writes
//! there, or a push says it may have changed (TASK-0916).
//!
//! In TASK-0849's re-run (2026-12-19, OST Test 2), opening ten chats read
//! `/v1/users/ME/drafts` ten times, a 404 each time: the account has no
//! drafts. Six of the chats' rcmetadata also answered 404, on every open.
//! Teams 26334 read neither. The `48:` streams' 404s are kept the same way
//! (quick_views, TASK-0893). One chat's read horizons answered 403 on each
//! of its opens, and the open read them again; Teams asked for them in
//! none of its opens of that chat.
//!
//! A 404 is kept only if nothing said the resource may have changed while
//! its read was on its way (Codex on #764: a push that came between the
//! request and its answer).

use super::client::TeamsClient;
use std::collections::HashMap;
use std::sync::Mutex;

/// What answered 404.
#[derive(Clone, Copy, Debug)]
pub enum What<'a> {
    /// Your drafts list (scheduled messages, roamed drafts).
    Drafts,
    /// A conversation's reply-chain metadata (saved, followed, reminders).
    RcMetadata(&'a str),
    /// A chat's members' read horizons, refused (403: "You don't have
    /// access to this"): Teams 26334 didn't ask for them in the same chat.
    ReadHorizons(&'a str),
}

impl What<'_> {
    fn name(self) -> String {
        match self {
            What::Drafts => "drafts".to_string(),
            What::RcMetadata(conv) => format!("rcmetadata {conv}"),
            What::ReadHorizons(conv) => format!("horizons {conv}"),
        }
    }
}

/// What answered 404 (or 403), and what may have changed since, under one
/// lock: a 404 is kept only if nothing changed while its read was on its way,
/// checked and kept at once (Codex on #800: a change between the check and
/// the keep left a stale 404 kept).
#[derive(Default)]
struct State {
    /// `{account} {name}` for each read that answered 404, and when.
    missing: HashMap<String, std::time::Instant>,
    /// How many times something said each resource may have changed, by
    /// [`scope`] ([`key_in`]); [`ALL_RC`] and [`ALL`] count the changes
    /// that reach every conversation's rcmetadata, and everything.
    changes: HashMap<String, u64>,
}

/// Every conversation's rcmetadata may have changed (a push to Saved,
/// followed threads or reminders: a save, a follow or a reminder on another
/// device, in any chat): a name no read has.
const ALL_RC: &str = "rcmetadata *";
/// Everything kept was let go (pushes lost): a name no read has.
const ALL: &str = "*";

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default))
}

/// How long a 404 is kept at most: a change whose push was lost and not
/// reported still shows within this (Codex on #800). Teams keeps its own
/// store and reads none of these on an open.
const KEPT_FOR: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Whose reads: the account and, in tests, the test server, so tests that
/// run at once don't share what's missing.
fn account_key(client: &TeamsClient) -> String {
    format!("{}{}", client.self_mri().unwrap_or_default(), scope())
}

/// Which test server's state a change reaches: "" in OST (one account a
/// process: a change reaches every read it keeps); in tests, this thread's
/// test server ("@{addr}#{route number}"), as [`account_key`] keeps its
/// 404s. (Before, a test's draft write reached every test server's, and a
/// test run at the same time asked its drafts again: 2026-12-24.)
fn scope() -> String {
    #[cfg(any(test, feature = "test-support"))]
    if let Some((addr, id)) = crate::auth::token_hosts::test_route::id() {
        return format!("@{addr}#{id}");
    }
    String::new()
}

/// `name`'s change count's key in `scope`.
fn key_in(scope: &str, name: &str) -> String {
    if scope.is_empty() {
        name.to_string()
    } else {
        format!("{scope} {name}")
    }
}

/// How many times `name` may have changed for `scope`'s reads: the changes
/// said in it, and (in tests) those said with no test server, which reach
/// every one.
fn count(s: &State, scope: &str, name: &str) -> u64 {
    let unscoped = s.changes.get(name).copied().unwrap_or(0);
    if scope.is_empty() {
        return unscoped;
    }
    unscoped + s.changes.get(&key_in(scope, name)).copied().unwrap_or(0)
}

/// The kept 404 `key`'s name ("{account}{scope} {name}"), if it's in
/// `scope`: its account part ends with the scope whole (a route number ends
/// at the space, so route 1 isn't route 11). With no scope (OST), every
/// key's.
fn name_in<'k>(key: &'k str, scope: &str) -> Option<&'k str> {
    let (account, name) = key.split_once(' ')?;
    account.ends_with(scope).then_some(name)
}

/// Where `what` stands: taken before its read is sent, and handed to
/// [`found_missing`] with the 404.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked(u64, u64, u64);

fn asked_in(s: &State, scope: &str, what: What<'_>) -> Asked {
    let own = count(s, scope, &what.name());
    let all = match what {
        What::RcMetadata(_) => count(s, scope, ALL_RC),
        What::Drafts | What::ReadHorizons(_) => 0,
    };
    Asked(own, all, count(s, scope, ALL))
}

pub fn asked(what: What<'_>) -> Asked {
    let scope = scope();
    with(|s| asked_in(s, &scope, what))
}

/// Whether `what` answered 404 for `client`'s account, with nothing since
/// that may have made it, and not longer ago than [`KEPT_FOR`].
pub fn known_missing(client: &TeamsClient, what: What<'_>) -> bool {
    let key = format!("{} {}", account_key(client), what.name());
    with(|s| {
        s.missing
            .get(&key)
            .is_some_and(|at| at.elapsed() < KEPT_FOR)
    })
}

/// `what` answered 404 to a read asked at `asked`: kept, unless something
/// said it may have changed meanwhile.
pub fn found_missing(client: &TeamsClient, what: What<'_>, asked_at: Asked) {
    let key = format!("{} {}", account_key(client), what.name());
    let scope = scope();
    with(|s| {
        if asked_in(s, &scope, what) == asked_at {
            s.missing.insert(key, std::time::Instant::now());
        }
    });
}

/// `what` may exist now (a write here, or a push naming it): the next read
/// asks the service, and a read on its way doesn't keep its 404.
pub fn changed(what: What<'_>) {
    let scope = scope();
    with(|s| changed_in(s, &scope, what));
}

fn changed_in(s: &mut State, scope: &str, what: What<'_>) {
    let name = what.name();
    *s.changes.entry(key_in(scope, &name)).or_insert(0) += 1;
    s.missing
        .retain(|k, _| name_in(k, scope) != Some(name.as_str()));
}

/// Every conversation's rcmetadata may exist now (Saved, followed threads
/// or reminders changed: on another device too).
pub fn rcmetadata_may_exist() {
    let scope = scope();
    with(|s| rcmetadata_may_exist_in(s, &scope));
}

fn rcmetadata_may_exist_in(s: &mut State, scope: &str) {
    *s.changes.entry(key_in(scope, ALL_RC)).or_insert(0) += 1;
    s.missing
        .retain(|k, _| !name_in(k, scope).is_some_and(|n| n.starts_with("rcmetadata ")));
}

/// Pushes were lost (the push channel's own loss report, or the app fell
/// behind its pushes): whatever they would have said may have changed, so
/// nothing kept stands, and no read on its way keeps its 404 (Codex on
/// #800). In OST everything; in tests, this test server's.
pub fn forget_all() {
    let scope = scope();
    with(|s| forget_all_in(s, &scope));
}

fn forget_all_in(s: &mut State, scope: &str) {
    *s.changes.entry(key_in(scope, ALL)).or_insert(0) += 1;
    s.missing.retain(|k, _| name_in(k, scope).is_none());
}

/// `client` is sending a request other than a read of `url`, or its answer
/// came: a draft written (`/v1/users/ME/drafts…`) or a conversation's
/// reply-chain metadata written (`/conversations/{id}/rcmetadata…`) may
/// make what answered 404. Both times, so a read on its way meanwhile
/// doesn't keep its 404.
pub fn wrote(_client: &TeamsClient, method: &reqwest::Method, url: &str) {
    if method == reqwest::Method::GET {
        return;
    }
    let path = url.split('?').next().unwrap_or_default();
    if path.contains("/v1/users/ME/drafts") {
        changed(What::Drafts);
    }
    if path.contains("/rcmetadata")
        && let Some(rest) = path.split("/conversations/").nth(1)
    {
        let conv = crate::text::percent_decode(rest.split('/').next().unwrap_or_default());
        if !conv.is_empty() {
            changed(What::RcMetadata(&conv));
        }
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_change_meanwhile_outdates_a_404() {
        // On a test server of its own: its changes reach only its reads.
        let _server = crate::test_support::MockServer::start();
        let conv = "19:missing-unit0916@thread.v2";
        let before = asked(What::RcMetadata(conv));
        changed(What::RcMetadata(conv));
        assert_ne!(asked(What::RcMetadata(conv)), before);
        // Another conversation's change doesn't.
        let other = asked(What::RcMetadata("19:missing-unit0916-b@thread.v2"));
        changed(What::RcMetadata(conv));
        assert_eq!(
            asked(What::RcMetadata("19:missing-unit0916-b@thread.v2")),
            other
        );
        // Saved, followed threads or reminders changed: every one's.
        rcmetadata_may_exist();
        assert_ne!(
            asked(What::RcMetadata("19:missing-unit0916-b@thread.v2")),
            other
        );
        // Pushes lost: everything's.
        let drafts = asked(What::Drafts);
        forget_all();
        assert_ne!(asked(What::Drafts), drafts);
    }

    /// A change reaches its own test server's kept 404s only: a test's
    /// draft write on another thread (its own test server) leaves this
    /// one's drafts 404 kept and its count alone. (2026-12-24: a scheduled
    /// post's draft written by a test run at the same time made the
    /// backend's second open ask its drafts again.)
    #[test]
    fn a_change_on_another_test_server_leaves_this_ones_404() {
        let server = crate::test_support::MockServer::start();
        let client = server.sign_in();
        let at = asked(What::Drafts);
        found_missing(&client, What::Drafts, at);
        assert!(known_missing(&client, What::Drafts));
        std::thread::spawn(|| {
            let other = crate::test_support::MockServer::start();
            let _client = other.sign_in();
            changed(What::Drafts);
        })
        .join()
        .unwrap();
        assert!(known_missing(&client, What::Drafts));
        assert_eq!(asked(What::Drafts), at);
        // Its own change still lets it go.
        changed(What::Drafts);
        assert!(!known_missing(&client, What::Drafts));
    }

    /// Pushes lost and Saved changed on another test server leave this
    /// one's 404s kept and its counts alone (a_change_meanwhile_outdates_a_404
    /// does both, at the same time).
    #[test]
    fn pushes_lost_on_another_test_server_leave_this_ones_404s() {
        let conv = "19:missing-unit0916-c@thread.v2";
        let server = crate::test_support::MockServer::start();
        let client = server.sign_in();
        let drafts = asked(What::Drafts);
        found_missing(&client, What::Drafts, drafts);
        let rc = asked(What::RcMetadata(conv));
        found_missing(&client, What::RcMetadata(conv), rc);
        std::thread::spawn(|| {
            let other = crate::test_support::MockServer::start();
            let _client = other.sign_in();
            rcmetadata_may_exist();
            forget_all();
        })
        .join()
        .unwrap();
        assert!(known_missing(&client, What::Drafts));
        assert!(known_missing(&client, What::RcMetadata(conv)));
        assert_eq!(asked(What::Drafts), drafts);
        assert_eq!(asked(What::RcMetadata(conv)), rc);
        // Its own still let them go.
        rcmetadata_may_exist();
        assert!(!known_missing(&client, What::RcMetadata(conv)));
        assert!(known_missing(&client, What::Drafts));
        forget_all();
        assert!(!known_missing(&client, What::Drafts));
    }

    /// A scope matches whole: route 1 isn't route 11, and the account
    /// before it may be any.
    #[test]
    fn a_scope_matches_its_route_number_whole() {
        let s1 = "@127.0.0.1:4000#1";
        let key = "8:orgid:a@127.0.0.1:4000#1 rcmetadata 19:x";
        assert_eq!(name_in(key, s1), Some("rcmetadata 19:x"));
        assert_eq!(name_in("8:orgid:a@127.0.0.1:4000#11 drafts", s1), None);
        assert_eq!(name_in("8:orgid:a@127.0.0.1:14000#1 drafts", s1), None);
        // (In OST, no scope: every account's, as before.)
        assert_eq!(name_in("8:orgid:a drafts", ""), Some("drafts"));
        assert_eq!(name_in("@127.0.0.1:4000#11 drafts", ""), Some("drafts"));
    }

    /// With no scope (OST), a change, Saved changed and pushes lost reach
    /// every account's kept 404s, as before: pushes lost empty them all.
    #[test]
    fn with_no_scope_every_accounts_404s_go() {
        let now = std::time::Instant::now();
        let mut s = State::default();
        let keys = [
            "8:orgid:a drafts",
            "8:orgid:b drafts",
            "8:orgid:a rcmetadata 19:x",
            "8:orgid:b horizons 19:x",
        ];
        let keep = |s: &mut State| {
            for k in keys {
                s.missing.insert(k.to_string(), now);
            }
        };
        keep(&mut s);
        let before = asked_in(&s, "", What::RcMetadata("19:x"));
        changed_in(&mut s, "", What::Drafts);
        assert_eq!(s.missing.len(), 2);
        rcmetadata_may_exist_in(&mut s, "");
        assert_eq!(s.missing.len(), 1);
        assert_ne!(asked_in(&s, "", What::RcMetadata("19:x")), before);
        keep(&mut s);
        let before = asked_in(&s, "", What::Drafts);
        forget_all_in(&mut s, "");
        assert!(s.missing.is_empty());
        assert_ne!(asked_in(&s, "", What::Drafts), before);
        // (In tests, a change said with no test server reaches every test
        // server's reads on their way.)
        let routed = asked_in(&s, "@127.0.0.1:4000#1", What::Drafts);
        changed_in(&mut s, "", What::Drafts);
        assert_ne!(asked_in(&s, "@127.0.0.1:4000#1", What::Drafts), routed);
    }
}
