// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Edits that weren't saved (TASK-1012): what the edit box held, kept as
//! that message's edit draft until Edit on it is chosen again and saved or
//! cancelled. In memory only, by chat and message, and emptied at sign-out
//! (each account runs in its own process), so one account's text never
//! shows for another, nor in another chat or for another message.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// What an edit box held: its own HTML, its quote and pictures as the box
/// sent them (JSON), its delivery option, and the rest of what Done sent
/// (`extras`: ComposeBox's editExtras, with a clip recorded in the edit,
/// files added or removed, a post's subject), as JSON.
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct EditBack {
    pub(crate) html: String,
    pub(crate) quote: String,
    pub(crate) media: String,
    pub(crate) importance: String,
    pub(crate) extras: String,
    /// The sign-in session the edit began in
    /// ([`teams_cli::auth::session`]): an edit that fails after a
    /// sign-out is the last account's, kept for no one.
    #[serde(skip)]
    pub(crate) session: u64,
}

fn kept() -> &'static Mutex<HashMap<(String, String), EditBack>> {
    static KEPT: OnceLock<Mutex<HashMap<(String, String), EditBack>>> = OnceLock::new();
    KEPT.get_or_init(Default::default)
}

/// Keep `back` as the edit draft of `message` in `chat`, in place of any
/// before it.
pub(crate) fn keep(chat: &str, message: &str, back: EditBack) {
    if chat.is_empty() || message.is_empty() {
        return;
    }
    if let Ok(mut k) = kept().lock() {
        k.insert((chat.into(), message.into()), back);
    }
}

/// The edit draft of `message` in `chat`, if one is kept.
pub(crate) fn draft(chat: &str, message: &str) -> Option<EditBack> {
    kept()
        .lock()
        .ok()?
        .get(&(chat.to_string(), message.to_string()))
        .cloned()
}

/// An edit's quote as its draft keeps it (JSON; empty for none): the quote
/// rebuilt from the stored message by its id (quote_from_view), so what a
/// restored edit shows and sends never depends on a masked view.
pub(crate) fn kept_quote(quote: &Option<teams_cli::api::messages::Quote>) -> String {
    quote
        .as_ref()
        .and_then(|q| serde_json::to_string(q).ok())
        .unwrap_or_default()
}

/// The edit draft of `message` in `chat` for its edit box (JSON), its
/// quote's author as the chat's meeting allows now: a draft kept while the
/// meeting showed more must not show a name it hides since. (What Done then
/// sends is rebuilt from the stored message by the quote's id,
/// quote_from_view, as for any quote a box hands back.)
pub(crate) fn shown_json(chat: &str, message: &str) -> Option<String> {
    let mut d = draft(chat, message)?;
    if let Ok(q) = serde_json::from_str::<serde_json::Value>(&d.quote) {
        let shown = crate::backend::identity_mask::shown_quote(chat, &q);
        d.quote = serde_json::to_string(&shown).ok()?;
    }
    serde_json::to_string(&d).ok()
}

/// Forget the edit draft of `message` in `chat` (its edit saved, or
/// cancelled).
pub(crate) fn drop_draft(chat: &str, message: &str) {
    if let Ok(mut k) = kept().lock() {
        k.remove(&(chat.to_string(), message.to_string()));
    }
}

/// After an edit of `message` in `chat` that held `back`: saved, its
/// draft goes; not saved (refused, throttled, no network), `back` is kept
/// as its draft and the answer is true, for the person to be told. Only
/// in the sign-in session the edit began in: after a sign-out (and any
/// sign-in since) nothing is kept and no one is told.
pub(crate) fn settle(
    chat: &str,
    message: &str,
    back: EditBack,
    result: &anyhow::Result<()>,
) -> bool {
    match result {
        Ok(()) => {
            drop_draft(chat, message);
            false
        }
        Err(_) => {
            let session = back.session;
            teams_cli::auth::save_in_session(session, || keep(chat, message, back))
        }
    }
}

/// Sign-out: every edit draft goes.
pub(crate) fn clear() {
    if let Ok(mut k) = kept().lock() {
        k.clear();
    }
}

#[cfg(test)]
#[path = "edit_drafts_tests.rs"]
mod tests;
