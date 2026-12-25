// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The test harness's one choke point for calendar changes (TASK-0841).
//!
//! In a harness run (a test-harness build started with a harness flag: the
//! desktop sets it with [`set_harness_run`]), every request that changes
//! something in a calendar passes [`check`] before it is sent: Outlook on
//! the web's service.svc actions, OWS, Teams' middle tier's calendar
//! requests (through [`GuardedSend`]) and Graph's calendar writes (through
//! [`crate::api::client::TeamsClient`]'s write methods). It gathers
//! everyone the request reaches: the people its body names, and the
//! people already on the event it acts on (organizer and attendees) or the
//! members of the team whose calendar it writes. It refuses unless every
//! one is an OST test account, and refuses when any of them can't be read.
//! The per-action code only builds requests; this decides. Off in a normal
//! run: real users invite anyone.
//!
//! It fails closed: a body it can't read (not JSON, a stream) refuses the
//! change; an address counts under any key, not just the ones it names; a
//! person named by id (a user MRI, a directory object id under an
//! attendee- or participant-like key) must be you, from your sign-in, or
//! a test account by the directory's answer, else the change is refused;
//! and a change from the calendar code that the classifier doesn't place
//! is still held to the rule for the people its body names.
//!
//! Its scope is the calendar, and Graph's Teams meetings (onlineMeetings)
//! whose body names participants: its classification passes every other
//! request untouched, harness run or not (Graph's chat posts, reactions,
//! presence and files, a Teams meeting without participants, the middle
//! tier's chats). Chats' and calls' safety in a
//! harness run comes from the harness's choice of test-only chats (#662),
//! not from here.

use anyhow::{Result, bail};
use reqwest::Method;
use reqwest::header::HeaderMap;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

static HARNESS_RUN: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static TEST_RUN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Turns the check on for this process (the desktop, at start, for a
/// harness run: [`harness_flags`]).
pub fn set_harness_run(on: bool) {
    HARNESS_RUN.store(on, Ordering::Relaxed);
}

/// Whether this is a harness run.
pub fn harness_run() -> bool {
    #[cfg(test)]
    if let Some(on) = TEST_RUN.with(std::cell::Cell::get) {
        return on;
    }
    HARNESS_RUN.load(Ordering::Relaxed)
}

/// A test's own harness run (this thread only).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn harness_run_in_tests(on: bool) {
    TEST_RUN.with(|c| c.set(Some(on)));
}

static CONFIG_ISOLATED: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static TEST_ISOLATED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// This process keeps its config in a folder of its own (`OST_HARNESS_CONFIG`,
/// TASK-1047): set by the desktop when it isolated itself, as a harness run
/// does and so does another account's window that a run started (which is no
/// harness run: it is given no harness flags).
pub fn set_config_isolated(on: bool) {
    CONFIG_ISOLATED.store(on, Ordering::Relaxed);
}

/// Whether a file of the device's config goes to this process's own folder:
/// a harness run, or a window a run started ([`set_config_isolated`]).
pub fn config_isolated() -> bool {
    #[cfg(test)]
    if let Some(on) = TEST_ISOLATED.with(std::cell::Cell::get) {
        return on || harness_run();
    }
    harness_run() || CONFIG_ISOLATED.load(Ordering::Relaxed)
}

/// A test's own isolation (this thread only).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn config_isolated_in_tests(on: bool) {
    TEST_ISOLATED.with(|c| c.set(Some(on)));
}

/// OST's ordinary options (a release build takes them too: the desktop's
/// release_argument_error): no harness run.
const ORDINARY_OPTIONS: &[&str] = &[
    "--help",
    "--version",
    "--room",
    "--print-policy",
    "--autostart",
    "--check-web",
];

/// Whether a launch is a harness run: a test-harness build started with a
/// harness flag (an argument "--…" other than OST's ordinary options).
/// Never in a normal build.
pub fn harness_flags(harness_build: bool, args: &[String]) -> bool {
    harness_build
        && args
            .iter()
            .any(|a| a.starts_with("--") && !ORDINARY_OPTIONS.contains(&a.as_str()))
}

/// The keys whose string is a person's address in a request's JSON.
const ADDRESS_KEYS: &[&str] = &[
    "address",
    "email",
    "emailaddress",
    "mail",
    "upn",
    "userprincipalname",
    "organizeraddress",
    "emailaddressstring",
];

/// An OST test account: the test tenant's (ost-…@scnetsolutions.com), or
/// one of the addresses in OST_HARNESS_ACCOUNTS (comma separated: the
/// personal test accounts, kept out of the source).
pub fn is_test_account(address: &str) -> bool {
    is_test_account_in(address, extra_test_accounts())
}

/// OST_HARNESS_ACCOUNTS's addresses (lower case): the test accounts
/// besides the test tenant's (the pages' guard gets them too).
pub fn extra_test_accounts() -> &'static [String] {
    static EXTRA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    EXTRA.get_or_init(|| {
        std::env::var("OST_HARNESS_ACCOUNTS")
            .unwrap_or_default()
            .split(',')
            .map(|a| a.trim().to_ascii_lowercase())
            .filter(|a| a.contains('@'))
            .collect()
    })
}

/// [`is_test_account`] with its extra addresses given.
fn is_test_account_in(address: &str, extra: &[String]) -> bool {
    let a = address
        .trim()
        .trim_start_matches("mailto:")
        .trim_start_matches("SMTP:")
        .trim_start_matches("smtp:")
        .to_ascii_lowercase();
    extra.contains(&a)
        || a.split_once('@').is_some_and(|(local, domain)| {
            domain == "scnetsolutions.com"
                && local.strip_prefix("ost-").is_some_and(|rest| {
                    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        })
}

/// Whether a bare string reads as a mail address (not a thread id such as
/// 19:…@thread.v2, nor text).
fn mail_like(s: &str) -> bool {
    let s = s.trim().trim_start_matches("mailto:");
    s.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && !local.contains(':')
            && domain.contains('.')
            && !domain.starts_with("thread.")
            && !domain.starts_with("unq.")
            && !s.chars().any(char::is_whitespace)
    })
}

/// Whether an object is a person known only by their Teams id (an MRI, no
/// mail address): it can't be checked.
fn mri_only(m: &serde_json::Map<String, Value>) -> bool {
    m.get("mri")
        .and_then(Value::as_str)
        .is_some_and(|r| r.starts_with("8:"))
        && !m.iter().any(|(k, x)| {
            ADDRESS_KEYS.contains(&k.to_ascii_lowercase().as_str())
                && x.as_str().is_some_and(|s| s.contains('@'))
        })
}

/// Whether an object is a Teams meeting's participant named only by their
/// directory id (Graph's meetingParticipantInfo with an identity and no
/// upn): it can't be checked.
fn identity_only(m: &serde_json::Map<String, Value>) -> bool {
    m.get("identity").and_then(|i| i.get("user")).is_some()
        && !m.iter().any(|(k, x)| {
            ADDRESS_KEYS.contains(&k.to_ascii_lowercase().as_str())
                && x.as_str().is_some_and(|s| s.contains('@'))
        })
}

/// The people a JSON value names who aren't OST test accounts (addresses;
/// a person known only by an MRI or a directory id counts as one). A
/// string under one of [`ADDRESS_KEYS`] counts when it holds an `@`; a
/// string under any other key, or in a list, when it reads as a mail
/// address ([`mail_like`]: thread ids, MRIs, links and text don't), so an
/// address under a key this doesn't know is still counted (fail closed).
pub fn non_test_addresses(v: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if mri_only(m) {
                    out.push(m["mri"].as_str().unwrap_or_default().to_string());
                }
                if identity_only(m) {
                    // (Its directory id when it has one: a lookup can clear it, see decide_cleared.)
                    let id = m["identity"]["user"]["id"]
                        .as_str()
                        .filter(|i| !i.is_empty());
                    out.push(id.unwrap_or("identity-only participant").to_string());
                }
                for (k, x) in m {
                    match x.as_str() {
                        Some(s) if ADDRESS_KEYS.contains(&k.to_ascii_lowercase().as_str()) => {
                            if s.contains('@') && !is_test_account(s) {
                                out.push(s.trim().to_string());
                            }
                        }
                        Some(s) if mail_like(s) && !is_test_account(s) => {
                            out.push(s.trim().to_string())
                        }
                        Some(_) => {}
                        None => walk(x, out),
                    }
                }
            }
            Value::Array(a) => {
                for x in a {
                    match x.as_str() {
                        Some(s) if mail_like(s) && !is_test_account(s) => {
                            out.push(s.trim().to_string())
                        }
                        Some(_) => {}
                        None => walk(x, out),
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(v, &mut out);
    out
}

/// Keys whose value lists or describes people: an attendee list, a
/// participant, an organizer, a recipient… (a substring of the key, in
/// lower case), or one of [`PEOPLE_KEYS_EXACT`].
const PEOPLE_KEY_PARTS: &[&str] = &[
    "attendee",
    "participant",
    "organizer",
    "invitee",
    "guest",
    "recipient",
    "member",
    "people",
    "presenter",
];
const PEOPLE_KEYS_EXACT: &[&str] = &[
    "to",
    "cc",
    "bcc",
    "required",
    "optional",
    "resources",
    "identity",
    "user",
    "mailbox",
];

/// Keys whose string is a person's directory object id when it's a GUID
/// (inside a people value).
fn id_key(k: &str) -> bool {
    [
        "id",
        "objectid",
        "oid",
        "userid",
        "aadobjectid",
        "tenantuserid",
    ]
    .contains(&k)
        || k.ends_with("ids")
}

/// The people a request's body names by id rather than by address, under
/// attendee- or participant-like keys: user MRIs (`8:…`) and directory
/// object ids (GUIDs under an id key). Thread ids (`19:…`), meeting ids,
/// bots (`28:…`) and links aren't people ids and aren't collected.
pub(crate) fn person_ids(v: &Value) -> Vec<String> {
    fn walk(v: &Value, in_people: bool, key: &str, out: &mut Vec<String>) {
        match v {
            Value::String(s) if in_people => {
                let s = s.trim();
                if crate::identity::is_person_mri(s) || (id_key(key) && crate::identity::is_guid(s))
                {
                    out.push(s.to_string());
                }
            }
            Value::Object(m) => {
                for (k, x) in m {
                    let k = k.to_ascii_lowercase();
                    let people = in_people
                        || PEOPLE_KEYS_EXACT.contains(&k.as_str())
                        || PEOPLE_KEY_PARTS.iter().any(|p| k.contains(p));
                    walk(x, people, &k, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, in_people, key, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(v, false, "", &mut out);
    out.sort_by_key(|s| s.to_ascii_lowercase());
    out.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    out
}

/// How a person named by id is read: the signed-in account itself (its
/// sign-in name, when that's known), a work account's directory object id
/// to look up, or someone who can't be read (a personal account's MRI that
/// isn't yours, a visitor…).
#[derive(Debug, PartialEq)]
pub(crate) enum IdPerson {
    Me(String),
    Directory(String),
    Unknown,
}

pub(crate) fn id_person(id: &str, me: Option<&crate::identity::AccountIdentity>) -> IdPerson {
    if let Some(me) = me
        && me.is_me(id)
        && let Some(upn) = me.upn.as_deref().filter(|u| u.contains('@'))
    {
        return IdPerson::Me(upn.to_string());
    }
    let oid = crate::identity::work_object_id(id).unwrap_or(id);
    if crate::identity::is_guid(oid) {
        IdPerson::Directory(oid.to_ascii_lowercase())
    } else {
        IdPerson::Unknown
    }
}

/// The people named by id, as addresses for the decision: yours, the
/// directory's answer for an object id (`found`: id → mail or sign-in name;
/// none reads as unknown@invalid), and an MRI that can't be read (refused,
/// as [`non_test_addresses`] counts a person known only by an MRI).
pub(crate) fn id_people_from(
    ids: &[String],
    me: Option<&crate::identity::AccountIdentity>,
    found: &std::collections::HashMap<String, String>,
) -> Value {
    let people: Vec<Value> = ids
        .iter()
        .map(|id| match id_person(id, me) {
            IdPerson::Me(upn) => json!({ "address": upn }),
            IdPerson::Directory(oid) => json!({
                "address": found.get(&oid).map_or("unknown@invalid", String::as_str)
            }),
            IdPerson::Unknown if crate::identity::is_person_mri(id) => json!({ "mri": id }),
            IdPerson::Unknown => json!({ "mri": format!("8:unknown:{id}") }),
        })
        .collect();
    Value::Array(people)
}

/// The ids a lookup showed to be OST test accounts (lower case; an MRI's
/// object id too): the body's people known only by such an id aren't
/// counted against the change ([`decide_cleared`]; Codex on #776).
pub(crate) fn cleared_ids(
    ids: &[String],
    me: Option<&crate::identity::AccountIdentity>,
    found: &std::collections::HashMap<String, String>,
) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for id in ids {
        let test = match id_person(id, me) {
            IdPerson::Me(upn) => is_test_account(&upn),
            IdPerson::Directory(oid) => found.get(&oid).is_some_and(|a| is_test_account(a)),
            IdPerson::Unknown => false,
        };
        if test {
            out.insert(id.to_ascii_lowercase());
            out.insert(crate::identity::mri_id(id).to_ascii_lowercase());
        }
    }
    out
}

/// Directory lookups already made in this run (object id → mail or
/// sign-in name).
static FOUND: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> =
    std::sync::Mutex::new(None);

/// The people a body names by id ([`person_ids`]), read now: your own ids
/// from your sign-in, a work object id from the directory (its mail, else
/// its sign-in name); a lookup that fails refuses the change.
async fn id_people(ids: &[String]) -> Result<(Value, std::collections::HashSet<String>)> {
    let client = crate::api::client::TeamsClient::new().await?;
    let me = client.identity();
    let mut found = FOUND
        .lock()
        .map(|f| f.clone().unwrap_or_default())
        .unwrap_or_default();
    for id in ids {
        if let IdPerson::Directory(oid) = id_person(id, me)
            && !found.contains_key(&oid)
        {
            let v: Value = client
                .graph_get(&format!("/users/{oid}?$select=mail,userPrincipalName"))
                .await?
                .json()
                .await?;
            let address = v["mail"]
                .as_str()
                .filter(|m| m.contains('@'))
                .or_else(|| v["userPrincipalName"].as_str())
                .unwrap_or("unknown@invalid")
                .to_string();
            found.insert(oid, address);
        }
    }
    let people = id_people_from(ids, me, &found);
    let cleared = cleared_ids(ids, me, &found);
    if let Ok(mut f) = FOUND.lock() {
        *f = Some(found);
    }
    Ok((people, cleared))
}

/// What a calendar change reaches besides the people its body names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Target {
    /// No existing event or team (a new event, a setting).
    Nothing,
    /// An event by its Graph or Outlook id (Outlook's EWS ids taken to
    /// Graph's form), or a personal account's middle-tier objectId.
    Event(String),
    /// An event by its iCalUId (Teams' middle tier's calendar requests).
    ICalUid(String),
    /// A team's calendar, by its group id: its members, and the people
    /// of the event the request names in it (by id or iCalUId), if any.
    Group(String, Option<String>),
    /// A team's calendar, by its group mailbox (the middle tier's
    /// groups/smtp:…), and the event the request names in it.
    GroupMail(String, Option<String>),
}

/// Outlook's service.svc actions that change nothing.
fn owa_reads(action: &str) -> bool {
    action.starts_with("Get") || action.starts_with("Find") || action.starts_with("Subscribe")
}

/// An EWS id in Graph's form: the same base64 URL-safe, its padding kept
/// (Graph's ids keep their `=`; without it the id is malformed, TASK-0869).
fn rest_id(ews: &str) -> String {
    ews.replace('/', "-").replace('+', "_")
}

/// The fields of an Outlook action's body that name an event (not a
/// calendar group's or a folder's ItemId, which share its type).
const EVENT_ID_KEYS: &[&str] = &[
    "EventId",
    "ItemId",
    "ParentItemId",
    "CalendarItemId",
    "AssociatedCalendarItemId",
];

/// An ItemId:#Exchange's id, as a REST id.
fn owa_item_id(v: &Value) -> Option<String> {
    (v.get("__type").and_then(Value::as_str) == Some("ItemId:#Exchange"))
        .then(|| v.get("Id").and_then(Value::as_str))
        .flatten()
        .filter(|i| !i.is_empty())
        .map(rest_id)
}

/// The events an Outlook action's body names: each ItemId:#Exchange under
/// one of [`EVENT_ID_KEYS`] (EventId, an ItemChange's ItemId…), in order.
fn owa_events(body: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    match owa_item_id(x).filter(|_| EVENT_ID_KEYS.contains(&k.as_str())) {
                        Some(id) => out.push(id),
                        None => walk(x, out),
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(body, &mut out);
    out
}

/// The event an Outlook action's body names: the first of [`owa_events`].
fn owa_event(body: &Value) -> Option<String> {
    owa_events(body).into_iter().next()
}

/// Whether an Outlook gateway GraphQL body only reads (every operation a
/// query, as the work plan's and colleagues' schedules are; a mutation
/// changes something).
fn graphql_reads(body: &Value) -> bool {
    let ops: Vec<&Value> = match body {
        Value::Array(a) => a.iter().collect(),
        v => vec![v],
    };
    !ops.is_empty()
        && ops.iter().all(|o| {
            o["query"].as_str().is_some_and(|q| {
                let q = q.trim_start();
                q.starts_with("query") || q.starts_with('{')
            })
        })
}

/// What a request is to the check ([`kind`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    /// A calendar change, and what it reaches beyond its body.
    Change(Target),
    /// A read, some sent as POSTs (free/busy, time suggestions, a gateway
    /// query, Outlook's Get/Find actions).
    Read,
    /// Not a calendar's (chats, files, presence…).
    Other,
}

/// Whether a request is a calendar change, and what it reaches beyond its
/// body; None for a read or for something that isn't a calendar's (the
/// tests' view of [`kind`]).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn classify(
    method: &Method,
    url: &reqwest::Url,
    headers: &HeaderMap,
    body: &Value,
) -> Option<Target> {
    match kind(method, url, headers, body) {
        Kind::Change(t) => Some(t),
        Kind::Read | Kind::Other => None,
    }
}

/// [`classify`], telling a read from a request that isn't a calendar's.
pub(crate) fn kind(method: &Method, url: &reqwest::Url, headers: &HeaderMap, body: &Value) -> Kind {
    if *method == Method::GET || *method == Method::HEAD || *method == Method::OPTIONS {
        return Kind::Read;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let segs: Vec<String> = url
        .path_segments()
        .map(|s| s.map(|x| x.to_string()).collect())
        .unwrap_or_default();
    let lower: Vec<String> = segs.iter().map(|s| s.to_ascii_lowercase()).collect();
    let last = lower.last().cloned().unwrap_or_default();
    let has = |k: &str| lower.iter().any(|s| s == k);
    match host.as_str() {
        "graph.microsoft.com" => {
            // A Teams meeting made or changed through Graph invites the
            // participants its body names: in scope when it names any.
            if lower.iter().any(|s| s == "onlinemeetings") {
                return match body.get("participants") {
                    Some(_) => Kind::Change(Target::Nothing),
                    None => Kind::Other,
                };
            }
            // (Free/busy and time suggestions are reads, sent as POSTs.)
            if ["getschedule", "findmeetingtimes"].contains(&last.as_str()) {
                return Kind::Read;
            }
            let calendar = lower.iter().any(|s| {
                s == "events"
                    || s == "calendar"
                    || s == "calendars"
                    || s == "calendarview"
                    || s == "calendargroups"
            });
            if !calendar {
                return Kind::Other;
            }
            if lower.get(1).map(String::as_str) == Some("groups") {
                let event = lower
                    .iter()
                    .position(|s| s == "events")
                    .and_then(|i| segs.get(i + 1).cloned());
                return Kind::Change(Target::Group(
                    segs.get(2).cloned().unwrap_or_default(),
                    event,
                ));
            }
            Kind::Change(match lower.iter().position(|s| s == "events") {
                Some(i) if i + 1 < segs.len() => Target::Event(segs[i + 1].clone()),
                _ => Target::Nothing,
            })
        }
        "outlook.office.com" | "outlook.office365.com" => {
            if has("startupdata.ashx") || has("lang.owa") || last == "findmeetingtimes" {
                return Kind::Read;
            }
            if has("graphql") && graphql_reads(body) {
                return Kind::Read;
            }
            if has("service.svc") {
                let action = url
                    .query_pairs()
                    .find(|(k, _)| k == "action")
                    .map(|(_, v)| v.to_string())
                    .or_else(|| {
                        headers
                            .get("action")
                            .and_then(|v| v.to_str().ok())
                            .map(str::to_string)
                    })
                    .unwrap_or_default();
                if owa_reads(&action) {
                    return Kind::Read;
                }
            }
            Kind::Change(owa_event(body).map_or(Target::Nothing, Target::Event))
        }
        _ if (host.ends_with("teams.microsoft.com")
            || host.ends_with("teams.cloud.microsoft")
            || host.ends_with("teams.live.com"))
            && has("mt") =>
        {
            if !has("calendars") && !has("groups") {
                return Kind::Other;
            }
            if last == "schedules" || last == "findmeetingtimes" {
                return Kind::Read;
            }
            if let Some(g) = segs.iter().find_map(|s| s.strip_prefix("smtp:")) {
                let event = lower
                    .iter()
                    .position(|s| s == "events")
                    .and_then(|i| segs.get(i + 1).cloned());
                return Kind::Change(Target::GroupMail(g.to_string(), event));
            }
            Kind::Change(match lower.iter().position(|s| s == "events") {
                Some(i) if i + 1 < segs.len() => {
                    let x = &segs[i + 1];
                    if x.len() >= 32 && x.bytes().all(|b| b.is_ascii_hexdigit()) {
                        Target::ICalUid(x.clone())
                    } else {
                        Target::Event(x.clone())
                    }
                }
                _ => Target::Nothing,
            })
        }
        _ => Kind::Other,
    }
}

/// The people a target reaches, as read now.
async fn people(target: &Target) -> Result<Value> {
    use crate::api::client::TeamsClient;
    if *target == Target::Nothing {
        return Ok(json!([]));
    }
    let client = TeamsClient::new().await?;
    match target {
        Target::Nothing => Ok(json!([])),
        Target::Event(id) => crate::api::calendar::event_people(&client, id).await,
        Target::ICalUid(uid) => crate::api::calendar::event_people_by_ical(&client, uid).await,
        Target::Group(gid, event) => team_and_event(&client, gid, event.as_deref()).await,
        Target::GroupMail(mail, event) => {
            let gid = crate::api::calendar::group_id_of_mail(&client, mail).await?;
            team_and_event(&client, &gid, event.as_deref()).await
        }
    }
}

/// A team's members and, when the request names one, its event's people
/// (a channel meeting's attendees need not be members).
async fn team_and_event(
    client: &crate::api::client::TeamsClient,
    gid: &str,
    event: Option<&str>,
) -> Result<Value> {
    let members = crate::api::calendar::team_member_addresses(client, gid).await?;
    let event = match event {
        Some(e) => crate::api::calendar::group_event_people(client, gid, e).await?,
        None => json!([]),
    };
    Ok(json!([members, event]))
}

/// A request's body as the check is given it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Body<'a> {
    /// Its bytes (none: no body).
    Bytes(Option<&'a [u8]>),
    /// A stream, which can't be read before it's sent.
    Stream,
}

/// The JSON a request sends: Outlook's x-owa-urlpostdata header
/// (URL-encoded JSON; the body is then a file, as an upload's), else its
/// body; Null for no body. None when it can't be read: a header that isn't
/// JSON, a body that isn't JSON, a stream. A calendar change whose people
/// can't be read is refused (fail closed).
fn request_json(headers: &HeaderMap, body: Body) -> Option<Value> {
    if let Some(h) = headers.get("x-owa-urlpostdata") {
        return h
            .to_str()
            .ok()
            .and_then(crate::text::percent_decode_strict)
            .and_then(|s| serde_json::from_str(&s).ok());
    }
    match body {
        Body::Stream => None,
        Body::Bytes(None) => Some(Value::Null),
        Body::Bytes(Some(b)) if b.iter().all(u8::is_ascii_whitespace) => Some(Value::Null),
        Body::Bytes(Some(b)) => serde_json::from_slice(b).ok(),
    }
}

/// The decision ([`check`]) with the target's people given: refused unless
/// everyone the body names and everyone the target reaches is an OST test
/// account; people who couldn't be read (Err) refuse too.
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn decide(what: &str, body: &Value, people: Result<&Value, String>) -> Result<()> {
    decide_cleared(what, body, people, &std::collections::HashSet::new())
}

/// [`decide`], with the ids a lookup showed to be test accounts
/// ([`cleared_ids`]): a body's person known only by one of them (an MRI, a
/// directory id) isn't counted; explicit addresses always are.
pub(crate) fn decide_cleared(
    what: &str,
    body: &Value,
    people: Result<&Value, String>,
    cleared: &std::collections::HashSet<String>,
) -> Result<()> {
    let mut bad: Vec<String> = non_test_addresses(body)
        .into_iter()
        .filter(|p| {
            !(p.contains(':') || crate::identity::is_guid(p))
                || !cleared.contains(&p.to_ascii_lowercase())
        })
        .collect();
    match people {
        Ok(p) => bad.extend(non_test_addresses(p)),
        Err(e) => bail!("Refused in a test run: {what} reaches people who couldn't be read ({e})"),
    }
    if !bad.is_empty() {
        bail!(
            "Refused in a test run: {what} reaches {} people who aren't OST test accounts",
            bad.len()
        );
    }
    Ok(())
}

/// The choke point: in a harness run, a calendar change goes ahead only if
/// everyone it reaches is an OST test account. A read, a request that
/// isn't a calendar's, or a normal run passes untouched.
pub async fn check(
    method: &Method,
    url: &reqwest::Url,
    headers: &HeaderMap,
    body: Option<&[u8]>,
) -> Result<()> {
    check_from(method, url, headers, Body::Bytes(body), false).await
}

/// What [`check`] does, for a request from `calendar_code` (sent with
/// [`GuardedSend::send_guarded`]) too: there, a change this doesn't
/// recognise is still held to the rule for the people its body names
/// (fail closed), where Graph's other writes (chats, files) pass.
pub(crate) async fn check_from(
    method: &Method,
    url: &reqwest::Url,
    headers: &HeaderMap,
    body: Body<'_>,
    calendar_code: bool,
) -> Result<()> {
    let from = if calendar_code {
        Asker::CalendarCode
    } else {
        Asker::Request
    };
    check_as(method, url, headers, body, from).await
}

/// Whose request [`check_as`] checks.
#[derive(Clone, Copy, PartialEq)]
enum Asker {
    /// One OST sends ([`check`]).
    Request,
    /// The calendar code's ([`GuardedSend`]).
    CalendarCode,
    /// A hosted page's change to an existing event ([`check_page`]).
    Page,
}

/// The event a hosted page's change reaches, for [`check_page`]: only an
/// event (or a team's calendar) the classifier places. Anything else, a
/// new event, a host or an id form it doesn't know (outlook.live.com), a
/// read, is a no: the page asks only about a change to an existing event,
/// and a yes needs that event's people read.
pub(crate) fn page_target(
    method: &Method,
    url: &reqwest::Url,
    headers: &HeaderMap,
    json: &Value,
) -> Result<Target> {
    match kind(method, url, headers, json) {
        Kind::Change(Target::Nothing) | Kind::Other | Kind::Read => bail!(
            "Refused in a test run: {method} {}{} names no event OST can read",
            url.host_str().unwrap_or_default(),
            url.path()
        ),
        // (An Outlook batch, UpdateItem's ItemChanges, can reach several
        // events; only the one placed would be read: no. Codex on #926.)
        Kind::Change(_) if distinct(&owa_events(json)) > 1 => bail!(
            "Refused in a test run: {method} {}{} names more than one event",
            url.host_str().unwrap_or_default(),
            url.path()
        ),
        Kind::Change(t) => Ok(t),
    }
}

/// How many different ids `ids` holds.
fn distinct(ids: &[String]) -> usize {
    ids.iter().collect::<std::collections::HashSet<_>>().len()
}

/// Whether the people read for an event name anyone (an event has its
/// organizer at least): an empty read checks no one, so it can't clear a
/// page's change.
pub(crate) fn people_named(people: &Value) -> bool {
    match people {
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => a.iter().any(people_named),
        Value::Object(m) => m.values().any(people_named),
        _ => false,
    }
}

async fn check_as(
    method: &Method,
    url: &reqwest::Url,
    headers: &HeaderMap,
    body: Body<'_>,
    from: Asker,
) -> Result<()> {
    if !harness_run() {
        return Ok(());
    }
    let json = request_json(headers, body);
    // (A body that can't be read is classified as one naming participants,
    // so a Graph Teams meeting with such a body is in scope too.)
    let seen = json
        .clone()
        .unwrap_or_else(|| json!({ "participants": [] }));
    let target = match from {
        Asker::Page => page_target(method, url, headers, &seen)?,
        _ => match kind(method, url, headers, &seen) {
            Kind::Change(t) => t,
            Kind::Read => return Ok(()),
            Kind::Other if from == Asker::CalendarCode => Target::Nothing,
            Kind::Other => return Ok(()),
        },
    };
    let what = format!(
        "{method} {}{}",
        url.host_str().unwrap_or_default(),
        url.path()
    );
    let r = match &json {
        None => Err(anyhow::anyhow!(
            "Refused in a test run: {what}'s body couldn't be read, so who it reaches can't be checked"
        )),
        Some(json) => {
            let ids = person_ids(json);
            let mut cleared = std::collections::HashSet::new();
            let read = async {
                let mut p = people(&target).await?;
                if from == Asker::Page && !people_named(&p) {
                    anyhow::bail!("the event's people came back empty");
                }
                if !ids.is_empty() {
                    let (named, ok) = id_people(&ids).await?;
                    p = json!([p, named]);
                    cleared = ok;
                }
                Ok::<Value, anyhow::Error>(p)
            }
            .await
            .map_err(|e| e.to_string());
            decide_cleared(&what, json, read.as_ref().map_err(String::clone), &cleared)
        }
    };
    if let Err(e) = &r {
        tracing::warn!("{e}");
    }
    r
}

// ── A hosted page's change to an existing event (TASK-0844) ─────────────
//
// The page guard (desktop/src/harness_web_guard.js) can't read the people
// already on an event, so it asks: the request goes, as the page would send
// it, through the frame's host (app_host.js) to [`check_page`], and the
// answer, signed with this run's key, lets that one request through or not.
// Nothing else is done with it: no request is sent from here.

/// This run's key for the page guard's answers: random, made once, and
/// known only to OST and the guard it bakes the key into.
pub fn page_key() -> &'static str {
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        )
    })
}

/// The text OST signs for its answer to the page guard's question `id`:
/// the id, the verdict and the request asked about (method, address,
/// action, x-owa-urlpostdata, body, each as its length in UTF-16 units, as
/// JavaScript counts, and its text), so a yes is good for that request
/// only (Codex on #926). The guard's signedText makes the same.
pub fn page_answer_text(id: &str, ok: bool, r: &PageRequest) -> String {
    let mut t = format!("ost-harness-check|{id}|{}", if ok { "ok" } else { "no" });
    for f in [&r.method, &r.url, &r.action, &r.post_data, &r.body] {
        t.push_str(&format!("|{}:{f}", f.encode_utf16().count()));
    }
    t
}

/// The signature on the answer to the page guard's question `id` about
/// request `r`: HMAC-SHA-256 under `key` of [`page_answer_text`], in
/// lowercase hex (the guard checks it with the browser's crypto.subtle).
pub fn page_answer_sig(key: &str, id: &str, ok: bool, r: &PageRequest) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    let mut mac = <Hmac<sha2::Sha256> as KeyInit>::new_from_slice(key.as_bytes())
        .expect("HMAC takes a key of any length");
    mac.update(page_answer_text(id, ok, r).as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// How many page questions a run remembers (a test run asks a few dozen).
const PAGE_QUESTIONS_MAX: usize = 4096;

/// Whether question `id` is asked for the first time in this harness run:
/// a second question under an id already asked is answered no (Codex on
/// #926). Outside a harness run nothing is kept (every answer is no), and
/// past [`PAGE_QUESTIONS_MAX`] ids every new one is a no as well, so a
/// page posting questions can't grow OST's memory.
pub fn page_question_first(id: &str) -> bool {
    static SEEN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    harness_run()
        && SEEN
            .get_or_init(Default::default)
            .lock()
            .map(|mut seen| seen.len() < PAGE_QUESTIONS_MAX && seen.insert(id.to_string()))
            .unwrap_or(false)
}

/// The page guard's question: the request as the page would send it.
#[derive(Debug, Default, Clone, serde::Deserialize)]
#[serde(default)]
pub struct PageRequest {
    pub method: String,
    pub url: String,
    /// Its `action` header (Outlook's service.svc), if any.
    pub action: String,
    /// Its `x-owa-urlpostdata` header (URL-encoded JSON), if any.
    #[serde(rename = "postData")]
    pub post_data: String,
    /// Its body as text.
    pub body: String,
}

/// A page's request as [`check_from`] takes it: an https address and a
/// method a change uses; None for anything else.
pub(crate) fn page_request(r: &PageRequest) -> Option<(Method, reqwest::Url, HeaderMap)> {
    let method = match r.method.to_ascii_uppercase().as_str() {
        "POST" => Method::POST,
        "PUT" => Method::PUT,
        "PATCH" => Method::PATCH,
        "DELETE" => Method::DELETE,
        _ => return None,
    };
    let url = reqwest::Url::parse(&r.url)
        .ok()
        .filter(|u| u.scheme() == "https")?;
    let mut headers = HeaderMap::new();
    for (name, v) in [("action", &r.action), ("x-owa-urlpostdata", &r.post_data)] {
        if !v.is_empty() {
            headers.insert(name, reqwest::header::HeaderValue::from_str(v).ok()?);
        }
    }
    Some((method, url, headers))
}

/// Whether a hosted page's change to an existing event may go: in a
/// harness run only, and only when the classifier places the event
/// ([`page_target`]) and its people are read and name someone; then held
/// to the same rule as OST's own requests (everyone the body names, and
/// everyone already on the event, is a test account). Refused outside a
/// harness run (the guard isn't there to ask), for a request that isn't one
/// a change uses, for an event that can't be placed or read, and for one
/// naming its change in two places: x-owa-urlpostdata and a body both
/// filled (only one of them would be read, and the other could name
/// another event; Outlook's own changes use one or the other).
pub async fn check_page(r: &PageRequest) -> Result<()> {
    if !harness_run() {
        bail!("Refused: not a test run");
    }
    if !r.post_data.trim().is_empty() && !r.body.trim().is_empty() {
        bail!(
            "Refused in a test run: a page's request that names its change in two places (x-owa-urlpostdata and a body)"
        );
    }
    let Some((method, url, headers)) = page_request(r) else {
        bail!("Refused in a test run: a page's request that isn't a change");
    };
    check_as(
        &method,
        &url,
        &headers,
        Body::Bytes(Some(r.body.as_bytes())),
        Asker::Page,
    )
    .await
}

/// A request's body for the check: its bytes, or a stream that can't be
/// read.
fn body_of(request: &reqwest::Request) -> Body<'_> {
    match request.body() {
        None => Body::Bytes(None),
        Some(b) => b.as_bytes().map_or(Body::Stream, |b| Body::Bytes(Some(b))),
    }
}

/// A request sent through the choke point ([`check`] first in a harness
/// run): the calendar code's Outlook, OWS and middle-tier requests.
pub trait GuardedSend {
    fn send_guarded(self) -> impl std::future::Future<Output = Result<reqwest::Response>> + Send;
    /// [`GuardedSend::send_guarded`] for Graph's writes, timed as the
    /// client's other Graph requests ([`crate::net::TimedSend`]).
    fn send_timed_guarded(
        self,
    ) -> impl std::future::Future<Output = Result<reqwest::Response>> + Send;
    /// A read the check itself makes to learn who an event reaches (a
    /// personal event's middle-tier GET): sent as it is, never checked (a
    /// read changes nothing, and checking it would loop), refused unless it
    /// is a GET.
    fn send_read(self) -> impl std::future::Future<Output = Result<reqwest::Response>> + Send;
}

impl GuardedSend for reqwest::RequestBuilder {
    async fn send_guarded(self) -> Result<reqwest::Response> {
        if !harness_run() {
            return Ok(self.send().await?);
        }
        let (client, request) = self.build_split();
        let request = request?;
        check_from(
            request.method(),
            request.url(),
            request.headers(),
            body_of(&request),
            true,
        )
        .await?;
        Ok(client.execute(request).await?)
    }

    async fn send_read(self) -> Result<reqwest::Response> {
        let (client, request) = self.build_split();
        let request = request?;
        if request.method() != Method::GET {
            bail!("Not a read: {}", request.method());
        }
        Ok(client.execute(request).await?)
    }

    async fn send_timed_guarded(self) -> Result<reqwest::Response> {
        if !harness_run() {
            return Ok(crate::net::TimedSend::send_timed(self).await?);
        }
        let (client, request) = self.build_split();
        let request = request?;
        check_from(
            request.method(),
            request.url(),
            request.headers(),
            body_of(&request),
            false,
        )
        .await?;
        // (Timed as the client's other Graph requests: the perf tools
        // count a harness run's requests too.)
        let builder = reqwest::RequestBuilder::from_parts(client, request);
        Ok(crate::net::TimedSend::send_timed(builder).await?)
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
#[path = "harness_guard_tests.rs"]
mod tests;
