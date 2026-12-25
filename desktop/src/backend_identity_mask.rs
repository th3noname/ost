// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! How a meeting participant is shown while the meeting hides attendees'
//! names (TASK-0642; Teams' meetingCapability.maskIdentitiesForRole and
//! each participant's isIdentityMasked / nonMaskedDisplayName).
//!
//! The one place OST decides it. Everything the meeting's views get about
//! a person passes through here on its way to the window: the roster, the
//! meeting chat (its messages, members, typing and pop-outs), captions,
//! RTT, the transcript and attendance as JSON (`scrub`), and the lookups
//! by identity (photos, profile and hover cards, a chat with them) as a
//! question (`identity_hidden`). A view added later gets what these give
//! it, so it is masked by construction.
//!
//! - A person the roster marks masked is "Attendee", with no identity
//!   behind it: their MRI becomes an opaque token ("masked:…", the same
//!   for the same person all session, so their messages still group),
//!   and no photo, profile, hover card or chat is looked up for it. An
//!   organizer or presenter, whom the roster gives the real name, sees
//!   "Attendee (name)" and keeps the identity.
//! - For an attendee, someone not (or no longer) in the roster is
//!   "Attendee" in the meeting's views too: the roster can't vouch that
//!   they may be named.
//! - Their real names are taken out of everything else in those views'
//!   text (mentions, chat events, previews), as whole words.
//! - You are always yourself.
//!
//! The meeting's masking is set on the Qt thread whenever the roster or
//! the meeting's capabilities change, and kept for its chat for the rest
//! of the session after the call ends.

use serde_json::Value;
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::{LazyLock, Mutex};

/// The prefix of the token that stands for a hidden identity.
pub(crate) const TOKEN: &str = "masked:";

/// How a person the meeting masks is shown.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Masked {
    pub name: String,
    /// Their identity (MRI, photo, card) may still show: an organizer or
    /// presenter given their real name.
    pub identity_shown: bool,
}

/// The meeting's masking as last known.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Mask {
    /// The meeting hides attendees' identities.
    pub active: bool,
    /// You're an attendee (not an organizer or presenter).
    pub viewer_attendee: bool,
    /// Your own identity (canonical).
    pub me: String,
    /// The meeting's chat thread.
    pub thread: String,
    /// The roster's people (canonical id): Some when the meeting masks them.
    pub people: HashMap<String, Option<Masked>>,
    /// The real names of the people whose identity is hidden (taken out
    /// of the views' text).
    pub hidden_names: Vec<String>,
    /// "Attendee" in the app's language.
    pub attendee: String,
    /// The names (lower case) of the roster's people shown as they are,
    /// you among them: a name with no identity beside it (the chat list's
    /// last sender) is shown only when it is one of these.
    pub named: Vec<String>,
    /// Made from a roster (yourself alone counts): one made from none says
    /// nothing about the meeting's people or your role in it.
    #[serde(default)]
    pub from_roster: bool,
    /// The real names the roster gave you for people it masks (shown as
    /// "Attendee (name)"), by canonical id: should you lose the right to
    /// them while one of them is out of the roster, their entry is hidden
    /// and the name taken out of the text (learned; Codex).
    #[serde(default)]
    pub revealed: HashMap<String, String>,
}

/// An identity's own part, as the meeting's views compare people: the
/// part after the last colon, lower case, without dashes ("8:orgid:AB-C"
/// and "8:teamsvisitor:abc" are the same person).
pub(crate) fn canon(id: &str) -> String {
    let v = id.to_ascii_lowercase();
    v.rsplit(':').next().unwrap_or("").replace('-', "")
}

/// The token for a hidden identity: stable for the session, and not
/// linkable to the person (a keyed hash with a key made at startup).
pub(crate) fn token(id: &str) -> String {
    static KEY: LazyLock<std::collections::hash_map::RandomState> =
        LazyLock::new(std::collections::hash_map::RandomState::new);
    format!("{TOKEN}{:016x}", KEY.hash_one(canon(id)))
}

/// The mask from the roster as the backend makes it (JSON objects: id,
/// name, role, identity_masked, unmasked_name), whether the meeting masks
/// identities, your MRI and the meeting's chat thread. `attendee` and
/// `attendee_of` are the translated labels ("Attendee", "Attendee (%1)").
pub(crate) fn mask_of(
    active: bool,
    roster: &[Value],
    me: &str,
    thread: &str,
    attendee: &str,
    attendee_of: &str,
) -> Mask {
    let me = canon(me);
    // A meeting that doesn't hide names masks no one: nothing to keep (so
    // the masking changes only when the meeting's does, not with every
    // roster update).
    if !active {
        return Mask {
            me,
            attendee: attendee.to_string(),
            ..Mask::default()
        };
    }
    let mut people = HashMap::new();
    let mut hidden_names = Vec::new();
    let mut named = Vec::new();
    let mut revealed = HashMap::new();
    let mut viewer_attendee = true;
    for p in roster {
        let id = canon(p["id"].as_str().unwrap_or_default());
        if id.is_empty() {
            continue;
        }
        let masked = p["identity_masked"].as_bool().unwrap_or(false);
        if (id == me || !masked)
            && let Some(n) = p["name"].as_str().filter(|n| !n.is_empty())
        {
            named.push(fold(n));
        }
        if id == me {
            let role = p["role"].as_str().unwrap_or_default().to_ascii_lowercase();
            viewer_attendee =
                !(role == "organizer" || role == "presenter" || role == "coorganizer");
            continue;
        }
        let real = p["unmasked_name"].as_str().filter(|n| !n.is_empty());
        let entry = masked.then(|| match real {
            Some(n) => {
                revealed.insert(id.clone(), n.to_string());
                Masked {
                    name: attendee_of.replace("%1", n),
                    identity_shown: true,
                }
            }
            None => {
                if let Some(n) = p["name"].as_str() {
                    hidden_names.push(n.to_string());
                }
                Masked {
                    name: attendee.to_string(),
                    identity_shown: false,
                }
            }
        });
        people.insert(id, entry);
    }
    Mask {
        active,
        viewer_attendee,
        me,
        thread: thread.to_string(),
        people,
        hidden_names,
        attendee: attendee.to_string(),
        named,
        from_roster: !roster.is_empty(),
        revealed,
    }
}

/// `now` with what the meeting taught `before` (Codex): people who have
/// left stay masked as they were, and their names stay out of the text
/// (a message that names someone hidden stays masked after they leave).
/// A mask made from no roster keeps `before` whole: it knows nothing new.
/// Demoted (an organizer or presenter now an attendee), the real names
/// given you go for those who have left too: hidden as anyone masked. A
/// real name given you for anyone whose identity is now hidden, present or
/// gone, is kept only to take out of the text (Codex).
fn learned(before: Mask, mut now: Mask) -> Mask {
    if !now.from_roster {
        return before;
    }
    let demoted = now.viewer_attendee && !before.viewer_attendee;
    for (id, entry) in before.people {
        if now.people.contains_key(&id) {
            continue;
        }
        let entry = match entry {
            Some(m) if demoted && m.identity_shown => Some(Masked {
                name: now.attendee.clone(),
                identity_shown: false,
            }),
            e => {
                if let Some(n) = before.revealed.get(&id) {
                    now.revealed.insert(id.clone(), n.clone());
                }
                e
            }
        };
        now.people.insert(id, entry);
    }
    // Anyone whose real name you were given and whose identity is now
    // hidden (you were demoted, or the roster no longer gives it), still
    // in the meeting or gone: that name is taken out of the text (Codex).
    for (id, n) in &before.revealed {
        let hidden = matches!(
            now.people.get(id),
            Some(Some(Masked {
                identity_shown: false,
                ..
            }))
        );
        if hidden && !now.hidden_names.contains(n) && !now.named.contains(&fold(n)) {
            now.hidden_names.push(n.clone());
        }
    }
    // (Not a name the roster now shows as it is: someone made a presenter,
    // Codex.)
    for name in before.hidden_names {
        if !now.hidden_names.contains(&name) && !now.named.contains(&fold(&name)) {
            now.hidden_names.push(name);
        }
    }
    now
}

/// Whether `s` names a person: an MRI ("8:…") or a masked token.
fn person_id(s: &str) -> bool {
    s.starts_with("8:") || s.starts_with(TOKEN)
}

/// An object's people under keys not named as identities (a live call's
/// "initiator", a share's "presenter", a shared file's "by", an event's
/// "actor"): each key and the MRI it holds.
fn other_people(map: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    map.iter()
        .filter(|(k, v)| !id_key(k) && v.as_str().is_some_and(person_id))
        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
        .collect()
}

/// The keys that may hold a person's identity in the views' JSON.
fn id_key(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k == "id"
        || k == "mri"
        || k == "oid"
        || k.ends_with("mri")
        || k.ends_with("_id")
        || k.ends_with("userid")
}

/// Whether an object's one identity (`ids`) also owns its generic name
/// keys ("name", "sender"...): not the person a bot's message was sent for
/// (`on_behalf_of_mri`), whose message's sender is the bot (Codex).
fn alone_id(ids: &[(String, String)]) -> bool {
    ids.len() == 1 && ids[0].0 != "on_behalf_of_mri"
}

/// The keys that hold the name for the identity under `id_key` in the
/// same object ("sender_mri" → "sender", "sender_name").
fn name_keys(id_key: &str, alone: bool) -> Vec<String> {
    let lower = id_key.to_ascii_lowercase();
    let stem_len = ["_mri", "mri", "_id", "id", "oid"]
        .iter()
        .find(|s| lower.ends_with(*s))
        .map_or(id_key.len(), |s| id_key.len() - s.len());
    let stem = &id_key[..stem_len];
    let mut keys = Vec::new();
    if !stem.is_empty() {
        keys.push(stem.to_string());
        keys.push(format!("{stem}_name"));
        keys.push(format!("{stem}Name"));
        keys.push(format!("{stem}DisplayName"));
    }
    if stem.is_empty() || alone {
        for k in [
            "name",
            "display_name",
            "displayName",
            "sender",
            "sender_name",
            "senderName",
        ] {
            keys.push(k.to_string());
        }
    }
    keys
}

/// The keys that describe the person whose identity is in the same
/// object: emptied when that identity is hidden.
const DETAIL_KEYS: [&str; 18] = [
    "mail",
    "sender_mail",
    "email",
    "upn",
    "userPrincipalName",
    "user_principal_name",
    "jobTitle",
    "job_title",
    "department",
    "phone",
    "photo",
    "photo_url",
    "avatar",
    "initials",
    "short_name",
    "givenName",
    // (A Calls history participant's: Codex security review.)
    "given",
    "surname",
];

impl Mask {
    /// How `mri` shows in one of the meeting's views: Some when the
    /// meeting masks them, None to show them as they are.
    /// Whether `v`, under identity key `k`, is a person: an MRI, or a
    /// roster person's bare object id under an "…mri" key (an msGraph
    /// activity's attributedToActor gives one; an app's id isn't a person;
    /// Codex: the name fields' audit).
    fn person_under(&self, k: &str, v: &str) -> bool {
        person_id(v)
            || (k.to_ascii_lowercase().ends_with("mri")
                && v.len() == 36
                && v.matches('-').count() == 4
                && v.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
                && self.people.contains_key(&canon(v)))
    }

    pub(crate) fn hide(&self, mri: &str) -> Option<Masked> {
        if !self.active {
            return None;
        }
        if mri.starts_with(TOKEN) {
            return Some(Masked {
                name: self.attendee.clone(),
                identity_shown: false,
            });
        }
        let id = canon(mri);
        if id.is_empty() || id == self.me {
            return None;
        }
        match self.people.get(&id) {
            Some(entry) => entry.clone(),
            None if self.viewer_attendee => Some(Masked {
                name: self.attendee.clone(),
                identity_shown: false,
            }),
            None => None,
        }
    }

    /// Whether `id`'s photo, profile, hover card and chat are refused
    /// anywhere in the app: a masked token, or someone the roster masks
    /// for you (a view outside the meeting can't tell an absent attendee
    /// from anyone else, so only the roster's people).
    pub(crate) fn identity_hidden(&self, id: &str) -> bool {
        id.starts_with(TOKEN)
            || (self.active
                && matches!(
                    self.people.get(&canon(id)),
                    Some(Some(Masked {
                        identity_shown: false,
                        ..
                    }))
                ))
    }

    /// `e[key]`, a name with no identity beside it (the chat list's last
    /// sender, a recap transcript's speaker), shown to an attendee only
    /// when the roster shows that name as it is.
    pub(crate) fn bare_name(&self, e: &mut Value, key: &str) {
        if self.active
            && self.viewer_attendee
            && let Some(n) = e[key].as_str().filter(|n| !n.is_empty())
            && !self.named.contains(&fold(n))
        {
            e[key] = Value::String(self.attendee.clone());
        }
    }

    /// A chat list row's names with no identity (the name fields' audit,
    /// Codex): a row with no topic is named by its last sender, shown as
    /// a bare name; a chat's members' names (`memberNames`, matched by
    /// go-to search) keep only those the roster shows as they are.
    pub(crate) fn row_names(&self, e: &mut Value) {
        if !self.active || !self.viewer_attendee {
            return;
        }
        if e.get("topic").and_then(Value::as_str) == Some("")
            && !e["name"].as_str().unwrap_or_default().starts_with("19:")
        {
            self.bare_name(e, "name");
        }
        if let Some(Value::Array(list)) = e.get_mut("memberNames") {
            list.retain(|n| n.as_str().is_some_and(|n| self.named.contains(&fold(n))));
        }
    }

    /// Whether this mask is for chat `chat_id` (the meeting's thread).
    pub(crate) fn is_for_chat(&self, chat_id: &str) -> bool {
        self.active && !self.thread.is_empty() && self.thread.eq_ignore_ascii_case(chat_id)
    }

    /// `v` (any of the views' JSON) as the meeting allows: each identity
    /// in it ("8:…" under an id key) that the meeting hides becomes a
    /// token, and the name beside it the shown name; then the hidden
    /// people's real names are taken out of all its text. `keep_ids`
    /// leaves the identities themselves (the roster, which the window
    /// acts on by id; photos and cards are refused by id instead).
    pub(crate) fn scrub(&self, v: &mut Value, keep_ids: bool) {
        if !self.active {
            return;
        }
        let mut names = self.hidden_names.clone();
        self.scrub_ids(v, keep_ids, &mut names);
        // (A one-letter name isn't looked for in text, but a one-character
        // name that isn't ASCII is: a CJK name; Codex.)
        names.retain(|n| {
            !n.is_empty() && *n != self.attendee && (n.chars().count() >= 2 || !n.is_ascii())
        });
        names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
        names.dedup();
        if !names.is_empty() {
            let text = Text {
                names: &names,
                permitted: &self.named,
                attendee: &self.attendee,
            };
            self.scrub_names(v, &text);
        }
    }

    /// The text pass: hidden names out of every string a view reads, but
    /// not out of a name the meeting shows (a permitted person's own name
    /// field, or a permitted name inside the text: "Ann Smith" stays when
    /// only "Ann" is hidden).
    fn scrub_names(&self, v: &mut Value, text: &Text) {
        match v {
            Value::String(s) => {
                if let Some(out) = text.scrub(s) {
                    *s = out;
                }
            }
            Value::Array(list) => list.iter_mut().for_each(|e| self.scrub_names(e, text)),
            Value::Object(map) => {
                // The name fields beside an identity shown as it is.
                let ids: Vec<(String, String)> = map
                    .iter()
                    .filter(|(k, v)| {
                        id_key(k) && v.as_str().is_some_and(|v| self.person_under(k, v))
                    })
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                    .collect();
                let alone = alone_id(&ids);
                let mut kept: Vec<String> = Vec::new();
                for (k, id) in &ids {
                    if self.hide(id).is_none_or(|m| m.identity_shown) {
                        kept.extend(name_keys(k, alone));
                    }
                }
                for (k, id) in other_people(map) {
                    if self.hide(&id).is_none_or(|m| m.identity_shown) {
                        kept.extend(name_keys(&k, false).into_iter().filter(|nk| *nk != k));
                    }
                }
                // Your own message's edit source stays as you wrote it: an
                // edit starts from it and is saved for everyone, so a masked
                // copy would save the masking (Codex). (It isn't shown.)
                let mine = map.get("mine").and_then(Value::as_bool) == Some(true);
                let card_type = map
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                for (k, e) in map.iter_mut() {
                    // An address or an identity under its key stays as it
                    // is; a container under such a key (a URL preview) is
                    // searched like any other: its title and description
                    // are text (Codex).
                    let leaf = !e.is_object() && !e.is_array();
                    if kept.contains(k)
                        || (operational_key(k) && leaf)
                        || (mine && k == "edit_html")
                        || card_operational(&card_type, k)
                    {
                        continue;
                    }
                    if k == "choices" {
                        scrub_choices(e, |c| self.scrub_names(c, text));
                        continue;
                    }
                    self.scrub_names(e, text);
                }
            }
            _ => {}
        }
    }

    fn scrub_ids(&self, v: &mut Value, keep_ids: bool, names: &mut Vec<String>) {
        match v {
            Value::Array(list) => {
                for e in list {
                    self.scrub_ids(e, keep_ids, names);
                }
            }
            Value::Object(map) => {
                // Messages you sent stay yours (their sender is you; the
                // quote and the rest are still masked).
                let mine = map.get("mine").and_then(Value::as_bool) == Some(true);
                let ids: Vec<(String, String)> = map
                    .iter()
                    .filter(|(k, v)| {
                        id_key(k) && v.as_str().is_some_and(|v| self.person_under(k, v))
                    })
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                    .collect();
                // The person a bot's message was sent for, named with no
                // identity beside it (the service gave none): shown to an
                // attendee only when the roster shows that name (Codex).
                // With one, it's masked by it as any name beside its id.
                if self.viewer_attendee
                    && !ids.iter().any(|(k, _)| k == "on_behalf_of_mri")
                    && let Some(n) = map
                        .get("on_behalf_of")
                        .and_then(Value::as_str)
                        .filter(|n| !n.is_empty())
                    && !self.named.contains(&fold(n))
                {
                    map.insert("on_behalf_of".into(), Value::String(self.attendee.clone()));
                }
                let alone = alone_id(&ids);
                for (k, id) in &ids {
                    if mine && k == "sender_mri" {
                        continue;
                    }
                    let Some(m) = self.hide(id) else { continue };
                    for nk in name_keys(k, alone) {
                        if let Some(Value::String(old)) = map.get(&nk) {
                            if !m.identity_shown && !old.is_empty() && *old != m.name {
                                names.push(old.clone());
                            }
                            map.insert(nk, Value::String(m.name.clone()));
                        }
                    }
                    if !m.identity_shown {
                        for dk in DETAIL_KEYS {
                            if let Some(Value::String(old)) = map.get(dk) {
                                if old.contains('@') {
                                    names.push(old.clone());
                                }
                                map.insert(dk.to_string(), Value::String(String::new()));
                            }
                        }
                        if !keep_ids {
                            map.insert(k.clone(), Value::String(token(id)));
                        }
                    }
                }
                // A person under a key not named as an identity (a live
                // call's initiator, a share's presenter, a shared file's
                // "by", an event's actor): the names beside it under its
                // stem (initiator_name, presenterName, by_name...) are
                // theirs, masked as a name beside its id is; the identity
                // itself becomes a token below (Codex: the name fields'
                // audit, IDENTITY_KEYS).
                // (A chat event whose value is its actor's new name: "Ann
                // changed their display name to Annie".)
                let renamed = map.get("kind").and_then(Value::as_str) == Some("MemberRenamed");
                for (k, id) in other_people(map) {
                    let Some(m) = self.hide(&id) else { continue };
                    let value = (renamed && k == "actor").then(|| "value".to_string());
                    let keys = name_keys(&k, false).into_iter().filter(|nk| *nk != k);
                    for nk in keys.chain(value) {
                        if let Some(Value::String(old)) = map.get(&nk) {
                            if !m.identity_shown && !old.is_empty() && *old != m.name {
                                names.push(old.clone());
                            }
                            map.insert(nk, Value::String(m.name.clone()));
                        }
                    }
                }
                // Names listed beside their identities, one for one
                // ("members" beside "member_mris": a search's chat hit).
                let lists: Vec<(String, Vec<String>)> = map
                    .iter()
                    .filter_map(|(k, v)| {
                        let stem = k.strip_suffix("_mris")?;
                        let ids = v.as_array()?.iter();
                        let ids = ids.map(|i| i.as_str().unwrap_or_default().to_string());
                        Some((format!("{stem}s"), ids.collect()))
                    })
                    .collect();
                for (nk, ids) in lists {
                    let Some(Value::Array(list)) = map.get_mut(&nk) else {
                        continue;
                    };
                    for (e, id) in list.iter_mut().zip(&ids) {
                        let (Value::String(old), Some(m)) = (&*e, self.hide(id)) else {
                            continue;
                        };
                        if !m.identity_shown && !old.is_empty() && *old != m.name {
                            names.push(old.clone());
                        }
                        *e = Value::String(m.name.clone());
                    }
                }
                let card_type = map
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                for (k, e) in map.iter_mut() {
                    if card_operational(&card_type, k) {
                        continue;
                    }
                    if k == "choices" {
                        scrub_choices(e, |c| self.scrub_ids(c, keep_ids, names));
                        continue;
                    }
                    self.scrub_ids(e, keep_ids, names);
                }
            }
            // An identity anywhere else (a chat event's actor and targets):
            // a token when it is hidden.
            Value::String(s) if !keep_ids && person_id(s) => {
                if let Some(m) = self.hide(s)
                    && !m.identity_shown
                    && !s.starts_with(TOKEN)
                {
                    *s = token(s);
                }
            }
            _ => {}
        }
    }
}

/// Every string in `v` with the whole-word occurrences of `names` (and
/// their HTML-escaped forms), ignoring case, replaced by `attendee`.
/// The hidden names to take out of text, the permitted names to leave in
/// it, and what replaces them.
struct Text<'a> {
    names: &'a [String],
    permitted: &'a [String],
    attendee: &'a str,
}

impl Text<'_> {
    /// `s` without the hidden names, or None when nothing changes.
    fn scrub(&self, s: &str) -> Option<String> {
        // Addresses stay as they are (a file's URL can hold a name): a
        // whole value that is one, not text that only starts like one
        // ("/ Ann joined", Codex).
        if operational_value(s) && !s.contains(char::is_whitespace) {
            return None;
        }
        let original = s;
        let html = s.contains('<') && s.contains('>');
        // Text drawn in another order than it is stored (an explicit bidi
        // override, embedding, isolate or mark, or its character
        // reference) is shown as stored: the order names are looked for in
        // (Codex security review).
        let unbidi = without_bidi(s);
        let s = unbidi.as_deref().unwrap_or(s);
        // Text colours and backgrounds go too: text drawn unseen inside a
        // name (a colour with no alpha, the same as its background, or as
        // the surface the view draws it on, a bubble in some theme, that no
        // HTML here says) is drawn in the view's colours instead, so the
        // text matched is the text shown (Codex security review; TASK-0904).
        let uncoloured = if html { without_colors(s) } else { None };
        let s = uncoloured.as_deref().unwrap_or(s);
        // A mention of a hidden person, whatever its name's length or the
        // text around it (no word edges in CJK): the mention's own text
        // (Codex).
        let mut out = if html {
            self.mentions(s)
        } else {
            s.to_string()
        };
        for n in self.names {
            let escaped = html_escape(n);
            for w in [n.as_str(), escaped.as_str()] {
                out = if html {
                    map_html_text(&out, |t| self.replace(t, w))
                } else {
                    self.replace(&out, w)
                };
                if escaped == *n {
                    break;
                }
            }
        }
        // A name split by markup or written with entities ("Ann&nbsp;Lee",
        // a mention per word: <span>Ann</span>&nbsp;<span>Lee</span>) is
        // found in the text as shown, across tags (Codex).
        // The same in a body without tags that is drawn as rich text: a
        // no-break space, a character reference, a character drawn as
        // nothing, or white space drawn as one space (a run of it, a tab,
        // a line end) inside a name (Codex). (A lone "<" there is text.)
        // Or a name, or the text, written in another canonical form than
        // the other: "é" as one character or as "e" and a mark (Codex
        // security review).
        let drawn_differently = s.contains(['&', '\u{a0}'])
            || s.contains("  ")
            || s.chars()
                .any(|c| invisible(c) || (c.is_whitespace() && c != ' '))
            || !decomposed(s)
            || self
                .names
                .iter()
                .chain(self.permitted)
                .any(|n| !decomposed(n));
        if html || drawn_differently {
            out = across_html(&out, self.names, self.permitted, self.attendee, html);
        }
        (out != original).then_some(out)
    }

    /// `html` with each mention (`<span class="mention">` or
    /// `"mention-me"`, as the sanitizer writes them) whose text is one of
    /// the hidden names (fold) given the attendee label.
    fn mentions(&self, html: &str) -> String {
        let mut out = String::with_capacity(html.len());
        let mut rest = html;
        while let Some(at) = rest.find("<span class=\"mention") {
            let Some(open_end) = rest[at..].find('>').map(|e| at + e + 1) else {
                break;
            };
            let Some(close) = rest[open_end..].find("</span>").map(|c| open_end + c) else {
                break;
            };
            let inner = &rest[open_end..close];
            let shown = decoded(inner);
            out.push_str(&rest[..open_end]);
            if !inner.contains('<')
                && self.names.iter().any(|n| fold(n) == fold(shown.trim()))
                && !self.permitted.iter().any(|p| fold(p) == fold(shown.trim()))
            {
                out.push_str(&html_escape(self.attendee));
            } else {
                out.push_str(inner);
            }
            rest = &rest[close..];
        }
        out.push_str(rest);
        out
    }

    /// `text` with `word` replaced, except inside a permitted name.
    fn replace(&self, text: &str, word: &str) -> String {
        // (Spans of `text` itself: its lower case can be longer.)
        let keep: Vec<(usize, usize)> = self
            .permitted
            .iter()
            .filter(|p| p.chars().count() > word.chars().count())
            .flat_map(|p| word_spans(text, p))
            .collect();
        replace_word_except(text, word, self.attendee, &keep)
    }
}

/// A card's value that is sent, never drawn (an action's `data`, an
/// Input.ChoiceSet's or Input.Toggle's values): left as the bot sent it,
/// so what the card sends back is what the bot gave, not a masked copy
/// (and a toggle's value still matches its valueOn: Codex)
/// that two hidden people could share (Codex). (A choice's `value`:
/// scrub_choices.)
fn card_operational(card_type: &str, k: &str) -> bool {
    let t = card_type.to_ascii_lowercase();
    (t.starts_with("action.") && k == "data")
        || (t == "input.choiceset" && k == "value")
        || (t == "input.toggle" && (k == "value" || k == "valueOn" || k == "valueOff"))
}

/// A card's choices (`[{title, value}]`) with `f` applied to each but its
/// `value`, which is sent, not drawn (card_operational).
fn scrub_choices(choices: &mut Value, mut f: impl FnMut(&mut Value)) {
    let Value::Array(list) = choices else {
        f(choices);
        return;
    };
    for c in list {
        match c {
            Value::Object(map) => {
                for (k, e) in map.iter_mut() {
                    if k != "value" {
                        f(e);
                    }
                }
            }
            other => f(other),
        }
    }
}

/// A key whose value is an address or an identity, not text to read (a
/// file's URL, a link, a path): left as it is.
fn operational_key(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    ["url", "link", "href", "src", "path", "uri"]
        .iter()
        .any(|w| k.contains(w))
        || id_key(&k)
}

/// A value that is an address rather than text.
fn operational_value(s: &str) -> bool {
    [
        "http://", "https://", "file:", "data:", "msteams:", "mailto:", "/",
    ]
    .iter()
    .any(|p| s.starts_with(p))
}

/// Tags drawn as a break between words: a line break, a rule, and every
/// block-level element of Qt's rich text (its HTML subset: address,
/// blockquote, center, dd/dl/dt, div, h1-h6, hr, li/ol/ul, p, pre, table
/// and its parts) (Codex).
const BREAKS: [&str; 28] = [
    "br",
    "hr",
    "p",
    "div",
    "pre",
    "blockquote",
    "address",
    "center",
    "li",
    "ul",
    "ol",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "caption",
];

/// `s` as names are compared (TASK-0642): in its compatibility
/// decomposition (NFKD: a fullwidth "Ａ", a ligature "ﬁ" and other
/// compatibility forms as their plain letters, accents as combining marks),
/// case-folded (each character's whole lower case, a final "ς" as "σ", "ß"
/// as "ss"), and decomposed again, so "José" written with "é" or with "e"
/// and a combining accent, "Ａｎｎ" and "ANN" are all "ann" (Codex
/// security review; the coordinator's NFKC check).
pub(crate) fn fold(s: &str) -> String {
    let nfkd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd();
    // (What is drawn as nothing isn't part of it: invisible.)
    let folded: String = nfkd
        .normalize(s)
        .chars()
        .filter(|c| !invisible(*c))
        .flat_map(case_fold)
        .collect();
    nfkd.normalize(&folded).into_owned()
}

/// `c` case-folded: its whole lower case, a final sigma as any other, and
/// a sharp s as "ss" (its full case folding).
fn case_fold(c: char) -> Vec<char> {
    if matches!(c, 'ß' | 'ẞ') {
        return vec!['s', 's'];
    }
    lower(c).collect()
}

/// `c`'s whole lower case, a final sigma as any other.
fn lower(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().map(|l| if l == 'ς' { 'σ' } else { l })
}

/// Whether `s` is already in the form fold compares in (NFKD, with no
/// sharp s, whose folding is two letters): the plain pass can match it.
fn decomposed(s: &str) -> bool {
    s.is_ascii()
        || (icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd().is_normalized(s)
            && !s.contains(['ß', 'ẞ']))
}

/// Whether `c` is drawn on the character before it (a combining mark: its
/// canonical decomposition starts with one).
fn mark(c: char) -> bool {
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    let mut buf = [0u8; 4];
    nfd.normalize(c.encode_utf8(&mut buf))
        .chars()
        .next()
        .is_some_and(|d| {
            icu_normalizer::properties::CanonicalCombiningClassMapBorrowed::new().get_u8(d) != 0
        })
}

/// Whether `c` is an explicit bidi control or mark (an embedding, override
/// or isolate, LRM, RLM, ALM): what makes text drawn in another order than
/// it is stored.
fn bidi_control(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{61c}')
}

/// `html` without the text colours and backgrounds its tags' style
/// attributes set (`color`, `background-color`, `background`; an attribute
/// left with nothing goes), or None when they set none: drawn in the view's
/// own colours, on its own surface. Text between tags stays as it is.
fn without_colors(html: &str) -> Option<String> {
    if !html.contains("style=") && !html.contains("STYLE=") && !html.contains("Style=") {
        return None;
    }
    let mut out = String::with_capacity(html.len());
    let mut changed = false;
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>').map(|c| open + c) else {
            break;
        };
        out.push_str(&rest[..open]);
        let tag = &rest[open..close];
        match tag.to_ascii_lowercase().find(" style=\"") {
            Some(at) => {
                let start = at + " style=\"".len();
                let len = tag[start..].find('"').unwrap_or(tag.len() - start);
                let kept: Vec<&str> = tag[start..start + len]
                    .split(';')
                    .map(str::trim)
                    .filter(|d| {
                        let key = d.split(':').next().unwrap_or_default().trim();
                        let colour = ["color", "background-color", "background"]
                            .iter()
                            .any(|k| key.eq_ignore_ascii_case(k));
                        changed |= colour;
                        !colour && !d.is_empty()
                    })
                    .collect();
                out.push_str(&tag[..at]);
                if !kept.is_empty() {
                    out.push_str(" style=\"");
                    out.push_str(&kept.join("; "));
                    out.push('"');
                }
                out.push_str(tag.get(start + len + 1..).unwrap_or_default());
            }
            None => out.push_str(tag),
        }
        rest = &rest[close..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// `s` without its explicit bidi controls and marks (the characters and
/// their character references), or None when it has none.
fn without_bidi(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut changed = false;
    let mut i = 0;
    while let Some(c) = s[i..].chars().next() {
        if c == '&'
            && let Some((d, len)) = teams_cli::html_safe::char_ref_at(&s[i..])
            && !d.is_empty()
            && d.chars().all(bidi_control)
        {
            changed = true;
            i += len;
            continue;
        }
        if bidi_control(c) {
            changed = true;
        } else {
            out.push(c);
        }
        i += c.len_utf8();
    }
    changed.then_some(out)
}

/// A character the view draws as nothing (a soft hyphen, a zero-width
/// space or joiner, a word joiner, a byte-order mark, an invisible
/// separator...): left out of the text names are looked for in, and of the
/// names (fold), so one inside a name doesn't hide it.
fn invisible(c: char) -> bool {
    // Every Default_Ignorable_Code_Point (Unicode's: U+2063 INVISIBLE
    // SEPARATOR, bidi controls, variation selectors, tags...), not a list
    // of the ones found so far (Codex security review).
    icu_properties::CodePointSetData::new::<icu_properties::props::DefaultIgnorableCodePoint>()
        .contains(c)
}

/// `html` with each of `names` that its shown text holds (tags left out,
/// entities read, as a whole word, ignoring case) replaced by `with`,
/// across tags and entities: the first piece of text the name covers
/// takes `with`, the rest of the name's text goes, and the tags stay.
/// A name inside a longer permitted one stays. Without `tags` (a body with
/// no markup), a "<" is text like any other.
fn across_html(
    html: &str,
    names: &[String],
    permitted: &[String],
    with: &str,
    tags: bool,
) -> String {
    // The shown text: each character with the source bytes it comes from.
    let mut shown: Vec<(char, usize, usize)> = Vec::new();
    // White space as it is drawn: any run of it (spaces, line ends, no-break
    // spaces, breaks) is one space.
    fn push(shown: &mut Vec<(char, usize, usize)>, c: char, s0: usize, s1: usize) {
        if c.is_whitespace() {
            if shown.last().is_none_or(|l| l.0 != ' ') {
                shown.push((' ', s0, s1));
            }
        } else {
            shown.push((c, s0, s1));
        }
    }
    let b = html.as_bytes();
    let mut i = 0;
    // (Text colours and backgrounds are gone by now, without_colors: text
    // is drawn in the view's colours, so none of it is drawn unseen.)
    while i < html.len() {
        if tags && b[i] == b'<' {
            let end = html[i..].find('>').map_or(html.len(), |e| i + e + 1);
            // A line break or a block's edge is drawn as a break: read as a
            // space, so a name split by one is still found (Codex).
            let name: String = html[i + 1..]
                .trim_start_matches('/')
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase();
            if BREAKS.contains(&name.as_str()) {
                push(&mut shown, ' ', i, i);
            }
            i = end;
            continue;
        }
        // Every character reference as the view reads it, numeric and
        // named (`A&#110;n`, `L&eacute;e`; Codex).
        if b[i] == b'&'
            && let Some((decoded, len)) = teams_cli::html_safe::char_ref_at(&html[i..])
        {
            let mut at = i;
            for c in decoded.chars() {
                // (A two-character reference: the second takes no bytes.)
                let end = if at == i { i + len } else { at };
                if !invisible(c) {
                    push(&mut shown, c, at, end);
                }
                at = end;
            }
            i += len;
            continue;
        }
        let c = html[i..].chars().next().unwrap_or(' ');
        let len = c.len_utf8();
        if !invisible(c) {
            push(&mut shown, c, i, i + len);
        }
        i += len;
    }
    // The shown text in pieces a canonical form can reorder within: a
    // character and the marks drawn on it (each a span of `shown`).
    let mut pieces: Vec<(usize, usize)> = Vec::new();
    for (i, (c, _, _)) in shown.iter().enumerate() {
        match pieces.last_mut() {
            Some(p) if mark(*c) => p.1 = i + 1,
            _ => pieces.push((i, i + 1)),
        }
    }
    // The shown text folded as the names are (fold: one canonical form, each
    // character's whole lower case: "İ" is "i̇", two characters; Codex),
    // each folded character with the span of `shown` it comes from: its
    // own character, or its whole piece when the canonical form reorders
    // the marks of two (Codex security review).
    let mut text: Vec<char> = Vec::new();
    let mut owner: Vec<(usize, usize)> = Vec::new();
    for (a, z) in pieces {
        let each: Vec<String> = shown[a..z].iter().map(|s| fold(&s.0.to_string())).collect();
        let whole = fold(&shown[a..z].iter().map(|s| s.0).collect::<String>());
        if each.concat() == whole {
            for (k, f) in each.iter().enumerate() {
                for l in f.chars() {
                    text.push(l);
                    owner.push((a + k, a + k + 1));
                }
            }
        } else {
            for l in whole.chars() {
                text.push(l);
                owner.push((a, z));
            }
        }
    }
    // Matches as spans of `shown`, starting and ending on an owner's edge.
    let find = |word: &str| -> Vec<(usize, usize)> {
        let w: Vec<char> = fold(word).chars().collect();
        let mut out = Vec::new();
        if w.is_empty() || w.len() > text.len() {
            return out;
        }
        for at in 0..=text.len() - w.len() {
            let edge = |k: Option<&char>| k.is_none_or(|c| !c.is_alphanumeric());
            if text[at..at + w.len()] == w[..]
                && (at == 0 || owner[at - 1] != owner[at])
                && (at + w.len() == text.len() || owner[at + w.len()] != owner[at + w.len() - 1])
                && edge(at.checked_sub(1).and_then(|p| text.get(p)))
                && edge(text.get(at + w.len()))
            {
                out.push((owner[at].0, owner[at + w.len() - 1].1));
            }
        }
        out
    };
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    for name in names {
        let keep: Vec<(usize, usize)> = permitted
            .iter()
            .filter(|p| p.chars().count() > name.chars().count())
            .flat_map(|p| find(p))
            .collect();
        for (a, z) in find(name) {
            if keep.iter().any(|(ka, kz)| a >= *ka && z <= *kz)
                || cuts.iter().any(|(ca, cz)| a < *cz && z > *ca)
            {
                continue;
            }
            cuts.push((a, z));
        }
    }
    if cuts.is_empty() {
        return html.to_string();
    }
    // Source edits, from the end: the name's first run of text takes
    // `with`, its other runs (between tags) go.
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (a, z) in cuts {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for (_, s0, s1) in &shown[a..z] {
            match runs.last_mut() {
                Some(r) if r.1 == *s0 => r.1 = *s1,
                _ => runs.push((*s0, *s1)),
            }
        }
        for (k, (s0, s1)) in runs.into_iter().enumerate() {
            edits.push((
                s0,
                s1,
                if k == 0 {
                    html_escape(with)
                } else {
                    String::new()
                },
            ));
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = html.to_string();
    for (s0, s1, rep) in edits {
        out.replace_range(s0..s1, &rep);
    }
    out
}

/// `html` with `f` applied to its text only (not to its tags and their
/// attributes, where links are).
fn map_html_text(html: &str, f: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        out.push_str(&f(&rest[..lt]));
        match rest[lt..].find('>') {
            Some(gt) => {
                out.push_str(&rest[lt..lt + gt + 1]);
                rest = &rest[lt + gt + 1..];
            }
            None => {
                out.push_str(&rest[lt..]);
                rest = "";
            }
        }
    }
    out.push_str(&f(rest));
    out
}

/// HTML text (`s`, no tags) as it reads: its character references
/// decoded.
fn decoded(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(c) = s[i..].chars().next() {
        if c == '&'
            && let Some((d, len)) = teams_cli::html_safe::char_ref_at(&s[i..])
        {
            out.push_str(&d);
            i += len;
            continue;
        }
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// `s` as HTML text writes it.
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// `text` with each whole-word, case-insensitive occurrence of `word`
/// replaced by `with`.
pub(crate) fn replace_word(text: &str, word: &str, with: &str) -> String {
    replace_word_except(text, word, with, &[])
}

/// The byte spans of `text` where `word` stands as a whole word, ignoring
/// case.
fn word_spans(text: &str, word: &str) -> Vec<(usize, usize)> {
    let marked = replace_word(text, word, "\u{0}");
    let mut spans = Vec::new();
    let (mut a, mut b) = (0usize, 0usize);
    let (ta, tb) = (text.as_bytes(), marked.as_bytes());
    while a < ta.len() && b < tb.len() {
        if tb[b] == 0 {
            spans.push((a, a + word.len()));
            a += word.len();
            b += 1;
        } else {
            a += 1;
            b += 1;
        }
    }
    spans
}

/// `text` with each whole-word, case-insensitive occurrence of `word`
/// replaced by `with`, except where it lies inside one of the `keep` byte
/// spans.
fn replace_word_except(text: &str, word: &str, with: &str, keep: &[(usize, usize)]) -> String {
    let low = |c: char| lower(c).next().unwrap_or(c);
    let t: Vec<(usize, char)> = text.char_indices().collect();
    let w: Vec<char> = word.chars().map(low).collect();
    if w.is_empty() || t.len() < w.len() {
        return text.to_string();
    }
    // A word ends at a space or punctuation, not inside an address or a
    // file name: "_", "@", "/" and "\\" join, and so does a "." with more
    // of the word after it ("ann.lee", "ann_contoso_com", "ann@contoso").
    let joins = |c: char| c.is_alphanumeric() || matches!(c, '_' | '@' | '/' | '\\');
    let boundary_at = |k: usize, step: isize| -> bool {
        let Some((_, c)) = t.get(k) else { return true };
        if *c == '.' {
            let beyond = k as isize + step;
            return beyond < 0 || t.get(beyond as usize).is_none_or(|(_, d)| !joins(*d));
        }
        !joins(*c)
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut copied = 0;
    while i + w.len() <= t.len() {
        let start = t[i].0;
        let end = t.get(i + w.len()).map_or(text.len(), |(b, _)| *b);
        let hit = !keep.iter().any(|(a, b)| *a <= start && end <= *b)
            && t[i..i + w.len()]
                .iter()
                .zip(&w)
                .all(|((_, c), d)| low(*c) == *d)
            && (i == 0 || boundary_at(i - 1, -1))
            && boundary_at(i + w.len(), 1);
        if hit {
            out.push_str(&text[copied..t[i].0]);
            out.push_str(with);
            copied = t.get(i + w.len()).map_or(text.len(), |(b, _)| *b);
            i += w.len();
        } else {
            i += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

struct State {
    /// The call's masking.
    call: Option<Mask>,
    /// Masked meetings' chats after their call (by thread, lower case),
    /// kept on disk too, so a restart doesn't unmask their history (Codex).
    kept: HashMap<String, Mask>,
    /// Whose masks `kept` holds (canonical; empty until the account is
    /// known and its kept masks read).
    owner: String,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        call: None,
        kept: HashMap::new(),
        owner: String::new(),
    })
});

/// The kept masks on disk: a private file in OST's state folder, per
/// profile, each account's masks under its identity (canonical).
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct KeptFile {
    by_owner: HashMap<String, HashMap<String, Mask>>,
}

#[cfg(not(test))]
fn kept_path() -> Option<std::path::PathBuf> {
    super::state_file("meeting-masks")
}

/// Unit tests keep nothing on disk (the file's tests use their own).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
fn kept_path() -> Option<std::path::PathBuf> {
    None
}

fn read_kept(path: &std::path::Path) -> KeptFile {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// `owner`'s kept masks in the file at `path`.
fn load_kept(path: &std::path::Path, owner: &str) -> HashMap<String, Mask> {
    read_kept(path).by_owner.remove(owner).unwrap_or_default()
}

/// Put `owner`'s kept masks in the file at `path` (other accounts' stay).
fn save_kept(path: &std::path::Path, owner: &str, kept: &HashMap<String, Mask>) {
    let mut file = read_kept(path);
    file.by_owner.insert(owner.to_string(), kept.clone());
    if let Ok(bytes) = serde_json::to_vec(&file)
        && let Err(e) = teams_cli::private_fs::write_private(path, &bytes)
    {
        tracing::warn!("couldn't keep the meetings' name masking: {e}");
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.owner.is_empty() {
        // The account's kept masks, once it is known (a mask kept before
        // then stays, beside them).
        let me = canon(&crate::backend::core_user_mri());
        if !me.is_empty() {
            if let Some(path) = kept_path() {
                for (thread, mask) in load_kept(&path, &me) {
                    s.kept.entry(thread).or_insert(mask);
                }
            }
            s.owner = me;
        }
    }
    s
}

/// The call's masking now (inactive outside a masking meeting).
pub(crate) fn current() -> Mask {
    state().call.clone().unwrap_or_default()
}

/// The masking for chat `chat_id`'s views: the call's when it is the
/// call's meeting chat, or the one its meeting had (this session).
pub(crate) fn for_chat(chat_id: &str) -> Option<Mask> {
    let s = state();
    if let Some(m) = s.call.as_ref().filter(|m| m.is_for_chat(chat_id)) {
        return Some(m.clone());
    }
    s.kept.get(&chat_id.to_ascii_lowercase()).cloned()
}

/// A list of people (`json`, a JSON array of objects) without those whose
/// identity `mask` hides: a meeting's chat members, the call's chat
/// members and suggestions. (Who they are is the list's whole point.)
pub(crate) fn people_json(mask: Option<&Mask>, json: &str) -> String {
    let Some(mask) = mask.filter(|m| m.active) else {
        return json.to_string();
    };
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    mask.scrub(&mut v, false);
    let hidden = |p: &Value| {
        p.as_object().is_some_and(|o| {
            o.iter()
                .any(|(k, v)| id_key(k) && v.as_str().is_some_and(|s| s.starts_with(TOKEN)))
        })
    };
    match &mut v {
        Value::Array(list) => list.retain(|p| !hidden(p)),
        Value::Object(map) => {
            for list in map.values_mut() {
                if let Value::Array(list) = list {
                    list.retain(|p| !hidden(p));
                }
            }
        }
        _ => {}
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// A chat's members (`json`, a JSON array) as [`people_json`] shows them,
/// each carrying `chat_size`: how many members the chat has, the people
/// the meeting hides from you included (a count, no identities), which
/// compose's Everyone counts (Codex).
pub(crate) fn members_json(mask: Option<&Mask>, json: &str) -> String {
    let count = serde_json::from_str::<Vec<Value>>(json).map_or(0, |l| l.len());
    let shown = people_json(mask, json);
    let Ok(mut list) = serde_json::from_str::<Vec<Value>>(&shown) else {
        return shown;
    };
    for m in &mut list {
        if let Value::Object(o) = m {
            o.insert("chat_size".into(), Value::from(count));
        }
    }
    serde_json::to_string(&list).unwrap_or(shown)
}

/// Meeting Recaps' list (`json`: `{days: [{meetings: [...]}]}`), each meeting
/// as its own meeting allows (by its `threadId`): its speakers (named by
/// object id: `displayName`, `objectId`) masked by their MRI, a hidden one's
/// object id left out, then the rest of the meeting (its mentions, action
/// items) through the masking (Codex).
pub(crate) fn recap_meetings(json: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    let mut changed = false;
    let days = v.get_mut("days").and_then(Value::as_array_mut);
    for day in days.into_iter().flatten() {
        let meetings = day.get_mut("meetings").and_then(Value::as_array_mut);
        for m in meetings.into_iter().flatten() {
            let thread = m["threadId"].as_str().unwrap_or_default().to_string();
            let Some(mask) = (!thread.is_empty()).then(|| for_chat(&thread)).flatten() else {
                continue;
            };
            // (Speakers named by object id: masked by their MRI as any
            // name beside its id, their real names then out of the text.)
            if let Some(Value::Array(speakers)) = m.get_mut("speakers") {
                for s in speakers.iter_mut() {
                    if let Some(oid) = s["objectId"].as_str().filter(|o| !o.is_empty()) {
                        s["mri"] = Value::String(format!("8:orgid:{oid}"));
                    }
                }
            }
            mask.scrub(m, false);
            // (Its action items' owners: names with no identity.)
            bare_names_in(&mask, m);
            // A hidden speaker's object id goes too (their photo is looked
            // up by it).
            if let Some(Value::Array(speakers)) = m.get_mut("speakers") {
                for s in speakers.iter_mut() {
                    if s["mri"].as_str().is_some_and(|i| i.starts_with(TOKEN)) {
                        s["objectId"] = Value::String(String::new());
                        s["tenantId"] = Value::String(String::new());
                    }
                }
            }
            changed = true;
        }
    }
    if !changed {
        return json.to_string();
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// One person in a view of chat `chat_id` (a chat bubble, a banner, a
/// notification): their identity, name and the `text` that comes with
/// them, as its meeting allows.
pub(crate) fn person_in_chat(
    chat_id: &str,
    mri: &str,
    name: &str,
    text: &str,
) -> (String, String, String) {
    match for_chat(chat_id) {
        Some(mask) => person_with(&mask, mri, name, text),
        None => (mri.to_string(), name.to_string(), text.to_string()),
    }
}

/// The same in one of the call's views.
pub(crate) fn person_in_call(mri: &str, name: &str, text: &str) -> (String, String, String) {
    person_with(&current(), mri, name, text)
}

fn person_with(mask: &Mask, mri: &str, name: &str, text: &str) -> (String, String, String) {
    let mut v = serde_json::json!({ "mri": mri, "name": name, "text": text });
    mask.scrub(&mut v, false);
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    (s("mri"), s("name"), s("text"))
}

/// A list across chats (`json`, a JSON array: the activity feed, the chat
/// list) with each entry about a meeting's chat (its `chat_key`) as that
/// meeting allows.
pub(crate) fn scrub_by_chat(json: &str, chat_key: &str, sender_key: Option<&str>) -> String {
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    let mut changed = false;
    if let Value::Array(list) = &mut v {
        for e in list.iter_mut() {
            let chat = e[chat_key].as_str().unwrap_or_default().to_string();
            if let Some(mask) = (!chat.is_empty()).then(|| for_chat(&chat)).flatten() {
                mask.scrub(e, false);
                if let Some(k) = sender_key {
                    mask.bare_name(e, k);
                }
                mask.row_names(e);
                changed = true;
            }
        }
    }
    if !changed {
        return json.to_string();
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// `json` with every object in it that names its chat (`chat_key`: a
/// quick view's row, a reminder) as that chat's meeting allows, however
/// deep: the answers that gather rows from many chats (TASK-0642, the
/// audit).
pub(crate) fn scrub_rows_by_chat(json: &str, chat_key: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    fn walk(v: &mut Value, chat_key: &str, changed: &mut bool) {
        let chat = v
            .get(chat_key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if let Some(mask) = (!chat.is_empty()).then(|| for_chat(&chat)).flatten() {
            mask.scrub(v, false);
            *changed = true;
            return;
        }
        match v {
            Value::Array(list) => list.iter_mut().for_each(|e| walk(e, chat_key, changed)),
            Value::Object(map) => map.values_mut().for_each(|e| walk(e, chat_key, changed)),
            _ => {}
        }
    }
    let mut changed = false;
    walk(&mut v, chat_key, &mut changed);
    if !changed {
        return json.to_string();
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// The call's roster (`json`) as the meeting allows: each person named as
/// it shows them, their ids kept (the window acts on people by id; their
/// photo, card and chat are refused by id), and `identity_hidden` on
/// those whose identity it hides, for the views to leave them out of
/// what only makes sense with one (the private chat picker).
pub(crate) fn scrub_roster(json: &str) -> String {
    let mask = current();
    if !mask.active {
        return json.to_string();
    }
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    mask.scrub(&mut v, true);
    if let Value::Array(list) = &mut v {
        for p in list.iter_mut() {
            let id = p["id"].as_str().unwrap_or_default().to_string();
            if mask.identity_hidden(&id) {
                p["identity_hidden"] = Value::Bool(true);
            }
        }
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// The pre-join screen's facts (`json`: its `people`, whom the call's
/// roster names before you join): when the service masks any of them, the
/// meeting hides names, and they are masked as in the meeting (you not
/// yet in it, as an attendee).
pub(crate) fn scrub_prejoin(json: &str, me: &str, attendee: &str, attendee_of: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    let people = v["people"].as_array().cloned().unwrap_or_default();
    if !people
        .iter()
        .any(|p| p["identity_masked"].as_bool() == Some(true))
    {
        return json.to_string();
    }
    let mut mask = mask_of(true, &people, me, "", attendee, attendee_of);
    mask.viewer_attendee = true;
    mask.scrub(&mut v["people"], false);
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// A chat's Shared tab (`items`: api::chat_shared's items) as the chat's
/// meeting allows: who shared each (`by_name`, `by_mri`, `by_smtp`) as a
/// name beside its identity, or a bare name when it has none; the item's
/// own `name` (a file's) is not a person's and stays (the name fields'
/// audit, Codex).
pub(crate) fn shared_items(chat_id: &str, mut items: Value) -> Value {
    let Some(mask) = for_chat(chat_id).filter(|m| m.active && m.viewer_attendee) else {
        return items;
    };
    for it in items.as_array_mut().into_iter().flatten() {
        let mri = it["by_mri"].as_str().unwrap_or_default().to_string();
        let before = it["by_name"].clone();
        match mask.hide(&mri).filter(|_| person_id(&mri)) {
            Some(m) => {
                it["by_name"] = Value::String(m.name.clone());
                if !m.identity_shown {
                    it["by_mri"] = Value::String(token(&mri));
                    it["by_smtp"] = Value::String(String::new());
                }
            }
            None if !person_id(&mri) => {
                mask.bare_name(it, "by_name");
                if it["by_name"] != before {
                    it["by_smtp"] = Value::String(String::new());
                }
            }
            None => {}
        }
    }
    items
}

/// `json` (an answer with no meeting to go by: an audio recap's list or
/// captions) with the hidden names every meeting masked this session knows
/// taken out (each mask's text pass; TASK-0642).
pub(crate) fn scrub_with_every_mask(json: &str) -> String {
    let masks: Vec<Mask> = {
        let s = state();
        s.call
            .iter()
            .chain(s.kept.values())
            .filter(|m| m.active && m.viewer_attendee)
            .cloned()
            .collect()
    };
    if masks.is_empty() {
        return json.to_string();
    }
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    for mask in masks {
        mask.scrub(&mut v, false);
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// A search hit with no chat (a file's: who last changed or shared it) as
/// every meeting masked this session allows: the hidden names it knows
/// taken out of its people fields (it has no identity to go by; the name
/// fields' audit, Codex).
fn chatless_hit(map: &mut serde_json::Map<String, Value>) {
    let masks: Vec<Mask> = {
        let s = state();
        s.call
            .iter()
            .chain(s.kept.values())
            .filter(|m| m.active && m.viewer_attendee)
            .cloned()
            .collect()
    };
    for mask in masks {
        let mut people = serde_json::Map::new();
        for k in ["sender_name", "file_by"] {
            if let Some(v) = map.get(k) {
                people.insert(k.to_string(), v.clone());
            }
        }
        let mut obj = Value::Object(people);
        mask.scrub(&mut obj, false);
        if let Value::Object(people) = obj {
            map.extend(people);
        }
    }
}

/// Search results across chats (find in a chat, the search page): each
/// hit, wherever it sits in `json`, as its chat's meeting allows. A hit is
/// an object naming its chat ("thread", "thread_id", "conversation",
/// "conversation_id" or "chat_id").
pub(crate) fn scrub_hits(json: &str) -> String {
    fn walk(v: &mut Value, changed: &mut bool) {
        match v {
            Value::Array(list) => list.iter_mut().for_each(|e| walk(e, changed)),
            Value::Object(map) => {
                let chat = [
                    "thread",
                    "thread_id",
                    "conversation",
                    "conversation_id",
                    "chat_id",
                ]
                .iter()
                .find_map(|k| {
                    map.get(*k)
                        .and_then(Value::as_str)
                        .filter(|c| !c.is_empty())
                })
                .map(str::to_string);
                if let Some(mask) = chat.and_then(|c| for_chat(&c)) {
                    let mut obj = Value::Object(std::mem::take(map));
                    mask.scrub(&mut obj, false);
                    mask.bare_name(&mut obj, "sender_name");
                    if let Value::Object(m) = obj {
                        *map = m;
                    }
                    *changed = true;
                    return;
                }
                // (A file's hit: no chat to go by.)
                if map.contains_key("file_name") {
                    let before = map.clone();
                    chatless_hit(map);
                    *changed |= *map != before;
                    return;
                }
                map.values_mut().for_each(|e| walk(e, changed));
            }
            _ => {}
        }
    }
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    let mut changed = false;
    walk(&mut v, &mut changed);
    if !changed {
        return json.to_string();
    }
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// A recap's answer (`json`) with the people it names only by name
/// (RECAP_BARE_NAMES) named as chat `chat_id`'s meeting allows now: each
/// one the masking hides becomes the attendee label (bare_name).
pub(crate) fn recap_bare_names(chat_id: &str, json: &str) -> String {
    let (Some(mask), Ok(mut v)) = (for_chat(chat_id), serde_json::from_str::<Value>(json)) else {
        return json.to_string();
    };
    bare_names_in(&mask, &mut v);
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// The names a recap gives with no identity beside them, by the list that
/// holds them and their key: a transcript's speakers (recapOpen), the AI
/// notes' task owners (recapAINotes) and a Meeting Recaps meeting's action
/// item owners (recap_meetings; Codex).
const RECAP_BARE_NAMES: [(&str, &str); 3] = [
    ("transcript", "speaker"),
    ("tasks", "owner"),
    ("actionItems", "ownerName"),
];

/// `v`'s recap names with no identity (RECAP_BARE_NAMES) as `mask` shows a
/// bare name.
fn bare_names_in(mask: &Mask, v: &mut Value) {
    for (list, key) in RECAP_BARE_NAMES {
        if let Some(items) = v.get_mut(list).and_then(Value::as_array_mut) {
            items.iter_mut().for_each(|e| mask.bare_name(e, key));
        }
    }
}

/// `json` (one of chat `chat_id`'s views) as its meeting allows.
pub(crate) fn scrub_chat_json(chat_id: &str, json: &str) -> String {
    let Some(mask) = for_chat(chat_id) else {
        return json.to_string();
    };
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    mask.scrub(&mut v, false);
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// A quote going back into a compose box (a message that couldn't go, or
/// a kept draft's: 0.6.1), as chat `chat_id`'s meeting allows: it was
/// rebuilt from the stored message, so its author is the real one. The box
/// only shows it; Send rebuilds it from the stored message by its id
/// (set_reply_quote). The draft's own text, the user's, isn't touched.
pub(crate) fn shown_quote(chat_id: &str, quote: &Value) -> Value {
    let mut q = quote.clone();
    if let Some(mask) = for_chat(chat_id).filter(|_| !q.is_null()) {
        mask.scrub(&mut q, false);
    }
    q
}

/// A message's box `draft` (draft_json's form) handed back to its box in
/// `chat_id` (compose_returned): its quote as the meeting chat allows; the
/// rest as it is.
pub(crate) fn shown_draft(chat_id: &str, draft: &Value) -> Value {
    let mut d = draft.clone();
    if d.get("quote").is_some() {
        d["quote"] = shown_quote(chat_id, &d["quote"]);
    }
    d
}

/// `json` (one of the call's views) as the meeting allows.
pub(crate) fn scrub_call_json(json: &str, keep_ids: bool) -> String {
    let mask = current();
    if !mask.active {
        return json.to_string();
    }
    let Ok(mut v) = serde_json::from_str::<Value>(json) else {
        return json.to_string();
    };
    mask.scrub(&mut v, keep_ids);
    serde_json::to_string(&v).unwrap_or_else(|_| json.to_string())
}

/// Set when a masking change hides more than before (tightens); taken by
/// crate::backend::republish_people_views, which then closes what QML
/// copied while it showed more (every open popup).
static TIGHTENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a masking change hid more since it was last taken.
pub(crate) fn take_tightened() -> bool {
    TIGHTENED.swap(false, std::sync::atomic::Ordering::SeqCst)
}

/// Whether `now` hides something `before` (the same meeting's masking
/// before it, if any) showed: masking that begins, a viewer demoted to
/// attendee, a person newly hidden (or newly shown only as "Attendee
/// (name)"), or a name the roster no longer shows as it is.
fn tightens(before: Option<&Mask>, now: &Mask) -> bool {
    if !now.active || !now.viewer_attendee {
        return false;
    }
    let Some(before) = before.filter(|b| b.active && b.viewer_attendee) else {
        return true;
    };
    let hidden = |m: Option<Masked>| m.is_some_and(|m| !m.identity_shown);
    now.people
        .keys()
        .any(|id| hidden(now.hide(id)) && !hidden(before.hide(id)))
        || now
            .people
            .keys()
            .any(|id| now.hide(id).is_some() && before.hide(id).is_none())
        || before.named.iter().any(|n| !now.named.contains(n))
}

/// Set the call's masking (the Qt thread, as the roster or capabilities
/// change); whether it changed.
pub(crate) fn set(mut mask: Mask) -> bool {
    let mut s = state();
    // What the meeting taught before: the call's masking for it, else the
    // one kept for its chat.
    if mask.active && !mask.thread.is_empty() {
        let key = mask.thread.to_ascii_lowercase();
        let before = s
            .call
            .as_ref()
            .filter(|m| m.active && m.thread.eq_ignore_ascii_case(&key))
            .cloned()
            .or_else(|| s.kept.get(&key).cloned());
        if let Some(before) = before {
            mask = learned(before, mask);
        }
    }
    if s.call.as_ref() == Some(&mask) {
        return false;
    }
    // Whether it hides more than the masking before it for this meeting:
    // what QML copied while it showed more goes (take_tightened).
    let key = mask.thread.to_ascii_lowercase();
    let before = s
        .call
        .as_ref()
        .filter(|m| m.thread.eq_ignore_ascii_case(&key))
        .or_else(|| s.kept.get(&key));
    if tightens(before, &mask) {
        TIGHTENED.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    // (A mask made from no roster, with nothing learned before, says
    // nothing about the meeting: nothing is kept from it. Yourself alone
    // is a roster: that meeting's chat stays masked.)
    if mask.active && !mask.thread.is_empty() && (mask.from_roster || !mask.people.is_empty()) {
        s.kept
            .insert(mask.thread.to_ascii_lowercase(), mask.clone());
        if !s.owner.is_empty()
            && let Some(path) = kept_path()
        {
            save_kept(&path, &s.owner, &s.kept);
        }
    }
    s.call = Some(mask);
    true
}

/// The meeting of chat `thread` says it no longer hides names (its own
/// capability, explicitly): the masking kept for its chat goes, on disk too
/// (Codex). True when there was one.
pub(crate) fn unkeep(thread: &str) -> bool {
    let key = thread.to_ascii_lowercase();
    let mut s = state();
    if s.kept.remove(&key).is_none() {
        return false;
    }
    if !s.owner.is_empty()
        && let Some(path) = kept_path()
    {
        save_kept(&path, &s.owner, &s.kept);
    }
    true
}

/// Whether `id` is one of this session's tokens for a hidden person
/// (only a masked view has them).
pub(crate) fn identity_hidden_token(id: &str) -> bool {
    id.starts_with(TOKEN)
}

/// Forget everything (signing out: the next account starts with no
/// meeting's masking). What's on disk stays, under its account: it comes
/// back when that account signs in again, and its meetings' history with it.
pub(crate) fn forget() {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.call = None;
    s.kept.clear();
    s.owner.clear();
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
#[path = "backend_identity_mask_tests.rs"]
mod tests;
