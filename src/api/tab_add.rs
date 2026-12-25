// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Adding a tab, as Teams desktop does it (docs/spec/add-a-tab.md):
//! the "+" picker (Teams' in-context Store with the Tab capability), the
//! Website tab's configuration, and the chat service thread properties
//! (`tab::{guid}`) that hold a chat's or a channel's tabs. Captured on winpc
//! 2026-11-16 adding and removing a website tab in OST group test and in
//! OST Test Team › General:
//!
//! - add: `PUT {chatsvc}/v1/threads/{thread}/properties?name=tab::{id}`
//!   with `{"tab::{id}": "<the tab as JSON>"}`; with "Post to the chat
//!   (channel) about this tab" a post that links the tab, then the same
//!   PUT with the post as the tab's `replyChainId`;
//! - remove: the same PUT with `{"tab::{id}": null}`.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use anyhow::{Context, Result, bail};

use super::client::TeamsClient;
use super::store_content::{self, IcKind, InContext, StoreApp};
use super::tabs::{self, GAP, Kind, Tab, WALL, WEB_APP};

/// Pages, which Teams' tab picker leaves out (`filteredOutAppIds`).
const PAGES_APP: &str = tabs::PAGES_APP;

/// The text of the post that announces a new tab.
pub fn announcement(channel: bool) -> &'static str {
    if channel {
        "I added a tab at the top of this channel. Check it out!"
    } else {
        "I added a tab at the top of this chat. Check it out!"
    }
}

/// The order Teams gives a tab added after `orders` (worker module 61009:
/// `last.order > orderLeftWall ? last.order + defaultOrderGap :
/// orderLeftWall + defaultOrderGap`).
pub fn add_order(orders: &[f64]) -> f64 {
    match orders.iter().copied().reduce(f64::max) {
        Some(last) if last > WALL => last + GAP,
        _ => WALL + GAP,
    }
}

/// Why a Website tab's URL can't be saved ("That isn't a valid URL."), as
/// Teams' Website configuration judges it (tried on winpc 2026-11-16:
/// only `https://` in lower case, a host of letters, digits, dots and
/// hyphens, no spaces; `https://x` and `https://localhost` pass). An
/// empty field shows no error (Save just stays off).
pub fn website_url_error(url: &str) -> Option<String> {
    let err = || {
        Some(crate::i18n::tr_id(
            "That isn't a valid URL.",
            "extensibility:k3yoii7hk",
        ))
    };
    if url.is_empty() {
        return None;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return err();
    };
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return err();
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, port) = match rest[..end].rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (&rest[..end], None),
    };
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with('.')
        && !host.starts_with('-');
    let port_ok = port.is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let path_ok = !rest[end..].contains(['<', '>', '"', '`', '{', '}', '|', '\\', '^']);
    if host_ok && port_ok && path_ok && reqwest::Url::parse(url).is_ok() {
        None
    } else {
        err()
    }
}

/// Why a new tab's name can't be used (Teams' "Tab name": required, at
/// most 128 characters), in the app language.
pub fn tab_name_error(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        Some(crate::i18n::tr_id(
            "Name is required",
            "extensibility:k7hld280c",
        ))
    } else if name.chars().count() > 128 {
        Some("Tab name cannot exceed 128 characters.".into())
    } else {
        None
    }
}

/// A number as JavaScript's JSON writes it (110000, not 110000.0).
fn js_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        format!("{}", n as i64)
    } else {
        serde_json::json!(n).to_string()
    }
}

/// A website tab's thread property, byte for byte as Teams writes it.
pub fn website_property(id: &str, order: f64, url: &str, date_added: &str, name: &str) -> String {
    let q = |v: &str| serde_json::Value::String(v.to_string()).to_string();
    format!(
        r#"{{"id":{id},"order":{order},"definitionId":{def},"directive":"webpage-tab","type":"tab:","settings":{{"url":{url},"websiteUrl":{url},"dateAdded":{date}}},"name":{name}}}"#,
        id = q(id),
        order = js_number(order),
        def = q(WEB_APP),
        url = q(url),
        date = q(date_added),
        name = q(name),
    )
}

/// A tab property with its post as `replyChainId` (Teams sends the same
/// JSON with the field added at the end).
pub fn append_reply_chain(property: &str, root: &str) -> Result<String> {
    let body = property.trim_end();
    let Some(open) = body.strip_suffix('}') else {
        bail!("Tab property")
    };
    serde_json::from_str::<serde_json::Value>(property).context("Tab property")?;
    Ok(format!(
        "{open},\"replyChainId\":{}}}",
        serde_json::Value::String(root.to_string())
    ))
}

/// What follows a channel id to name one of its posts
/// (`<channel>;messageid=<post>`, as Breakout rooms name a channel
/// meeting's post).
pub const POST_MARK: &str = ";messageid=";

/// A channel meeting's tabs live on its channel post, not on a thread:
/// the channel and post of `id` when it names a post
/// (`<channel>;messageid=<post>`). Captured on winpc 2026-11-29 adding a
/// Website tab to "Design review" (OST Test Team > General) with its page's
/// "+": `PUT {chatsvc}/v1/users/ME/conversations/{channel}/messages/{post}/
/// properties?name=tab::{id}` with the tab JSON, and Remove the same PUT
/// with `""`.
pub fn meeting_post(id: &str) -> Option<(&str, &str)> {
    let (channel, post) = id.split_once(POST_MARK)?;
    (!post.is_empty() && post.len() < 30 && post.bytes().all(|b| b.is_ascii_digit()))
        .then_some((channel, post))
}

/// The tab property URL's path for `id` (a thread's, or a channel post's).
fn properties_path(client: &TeamsClient, id: &str) -> String {
    match meeting_post(id) {
        Some((channel, post)) => format!(
            "{}/v1/users/ME/conversations/{}/messages/{post}",
            client.chat_service_url(),
            tabs::encode_uri_component(channel)
        ),
        None => format!(
            "{}/v1/threads/{}",
            client.chat_service_url(),
            tabs::encode_uri_component(id)
        ),
    }
}

/// A conversation thread id (or a channel post, [`meeting_post`]),
/// checked before it reaches a URL path.
fn check_thread(id: &str) -> Result<()> {
    let id = meeting_post(id).map_or(id, |(c, _)| c);
    let ok = id.starts_with("19:")
        && id.len() < 200
        && id[3..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.@=".contains(&b));
    if ok {
        Ok(())
    } else {
        bail!("Not a conversation")
    }
}

/// The `tab::` properties of a thread's property map, parsed, in Teams'
/// order (by `order`).
pub fn property_tabs(props: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut tabs: Vec<serde_json::Value> = props
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.starts_with("tab::"))
        .filter_map(|(_, v)| match v {
            serde_json::Value::String(s) => serde_json::from_str(s).ok(),
            serde_json::Value::Object(_) => Some(v.clone()),
            _ => None,
        })
        .filter(|t: &serde_json::Value| {
            t.get("id")
                .and_then(|i| i.as_str())
                .is_some_and(|i| i.starts_with("tab::"))
        })
        .collect();
    tabs.sort_by(|a, b| order_of(a).total_cmp(&order_of(b)));
    tabs
}

fn order_of(t: &serde_json::Value) -> f64 {
    t.get("order").and_then(|o| o.as_f64()).unwrap_or(f64::MAX)
}

fn str_at(t: &serde_json::Value, p: &str) -> String {
    t.pointer(p)
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .to_string()
}

/// A thread's properties (`GET {chatsvc}/v1/threads/{id}?view=msnp24Equivalent`),
/// or a channel post's ([`meeting_post`]: the message's own properties).
pub async fn thread_properties(client: &TeamsClient, thread_id: &str) -> Result<serde_json::Value> {
    check_thread(thread_id)?;
    // (A thread's: the read its other readers share, TASK-0881: a chat's
    // open read it for its tabs besides its pins and members.)
    if meeting_post(thread_id).is_none() {
        let v = super::thread_read::thread_view(client, thread_id).await?;
        return Ok(v.get("properties").cloned().unwrap_or_default());
    }
    let url = format!(
        "{}?view=msnp24Equivalent",
        properties_path(client, thread_id)
    );
    let v: serde_json::Value = client
        .chat_get(&url)
        .await?
        .json()
        .await
        .context("Thread")?;
    Ok(v.get("properties").cloned().unwrap_or_default())
}

/// Set (or, with `None`, clear) a thread's `tab::` property; a channel
/// post's is cleared with `""`, as Teams' Remove clears it there.
async fn put_property(
    client: &TeamsClient,
    thread_id: &str,
    tab_id: &str,
    value: Option<&str>,
) -> Result<()> {
    check_thread(thread_id)?;
    tabs::check_tab(tab_id)?;
    let url = format!(
        "{}/properties?name={}",
        properties_path(client, thread_id),
        tabs::encode_uri_component(tab_id)
    );
    let body = match (value, meeting_post(thread_id)) {
        (None, Some(_)) => serde_json::json!({ tab_id: "" }),
        _ => serde_json::json!({ tab_id: value }),
    };
    client
        .chat_request(reqwest::Method::PUT, &url, &body)
        .await?;
    Ok(())
}

/// Set a thread's `defaultTabHiddenApps::` flag (Teams' setThreadProperty
/// with `true`), or clear it with `false` (null).
pub async fn put_thread_flag(
    client: &TeamsClient,
    thread_id: &str,
    name: &str,
    on: bool,
) -> Result<()> {
    check_thread(thread_id)?;
    anyhow::ensure!(meeting_post(thread_id).is_none(), "Not a conversation");
    anyhow::ensure!(
        name.starts_with("defaultTabHiddenApps::")
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b':'),
        "Not a tab flag"
    );
    let url = format!(
        "{}/v1/threads/{}/properties?name={}",
        client.chat_service_url(),
        tabs::encode_uri_component(thread_id),
        tabs::encode_uri_component(name)
    );
    let value = if on {
        serde_json::Value::Bool(true)
    } else {
        serde_json::Value::Null
    };
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ name: value }),
        )
        .await?;
    Ok(())
}

/// Remove a tab: its thread property set to null (Teams' Remove, in chats
/// and channels alike).
pub async fn remove_property(client: &TeamsClient, thread_id: &str, tab_id: &str) -> Result<()> {
    put_property(client, thread_id, tab_id, None).await
}

/// Rename a chat's tab: its thread property with the new name.
pub async fn rename_property(
    client: &TeamsClient,
    thread_id: &str,
    tab_id: &str,
    name: &str,
) -> Result<()> {
    let props = thread_properties(client, thread_id).await?;
    let tabs = property_tabs(&props);
    let others: Vec<String> = tabs
        .iter()
        .filter(|t| str_at(t, "/id") != tab_id)
        .map(|t| display_name(&str_at(t, "/name")))
        .collect();
    if let Some(e) = tabs::rename_error(name, &others) {
        bail!(e);
    }
    // In place, the name stored as Teams stores names (module 850195 `D`).
    let raw = raw_property(&props, tab_id).context("No such tab")?;
    let mut t: ordered::Json = serde_json::from_str(&raw).context("Tab property")?;
    t.set("name", Some(stored_name(name, &others).into()));
    put_property(client, thread_id, tab_id, Some(&serde_json::to_string(&t)?)).await
}

/// A tab's thread property once its app has set its settings (TeamsJS
/// `settings.setSettings` / pages.config.setConfig from the tab's content
/// page, e.g. the channel Notes page once it has made the channel's
/// section). Teams rewrote OST test channel 2's Notes tab this way on
/// 2026-11-16: `{"id","name","definitionId","directive","tabType":"tab:",
/// "order","replyChainId","settings":{"url","websiteUrl","entityId",
/// "subtype","removeUrl"}}`, in that order, `isUnconfigured` gone.
pub fn configured_property(old: &serde_json::Value, settings: &serde_json::Value) -> String {
    #[derive(serde::Serialize)]
    struct Settings<'a> {
        url: &'a str,
        #[serde(rename = "websiteUrl")]
        website_url: &'a str,
        #[serde(rename = "entityId")]
        entity_id: &'a str,
        subtype: &'a str,
        #[serde(rename = "removeUrl")]
        remove_url: &'a str,
    }
    #[derive(serde::Serialize)]
    struct Prop<'a> {
        id: &'a str,
        name: &'a str,
        #[serde(rename = "definitionId")]
        definition_id: &'a str,
        directive: &'a str,
        #[serde(rename = "tabType")]
        tab_type: &'a str,
        order: serde_json::Value,
        #[serde(rename = "replyChainId")]
        reply_chain_id: serde_json::Value,
        settings: Settings<'a>,
    }
    let o = |p: &str| old.pointer(p).and_then(|v| v.as_str()).unwrap_or_default();
    let n = |k: &str| settings.get(k).and_then(|v| v.as_str()).unwrap_or_default();
    let order = old.get("order").and_then(|v| v.as_f64()).unwrap_or(10000.0);
    let order = if order.fract() == 0.0 {
        serde_json::json!(order as i64)
    } else {
        serde_json::json!(order)
    };
    let reply = old
        .get("replyChainId")
        .cloned()
        .filter(|v| !v.is_null())
        .unwrap_or(serde_json::json!(0));
    serde_json::to_string(&Prop {
        id: o("/id"),
        name: o("/name"),
        definition_id: o("/definitionId"),
        directive: o("/directive"),
        tab_type: "tab:",
        order,
        reply_chain_id: reply,
        settings: Settings {
            url: n("contentUrl"),
            website_url: n("websiteUrl"),
            entity_id: n("entityId"),
            subtype: Some(o("/settings/subtype"))
                .filter(|s| !s.is_empty())
                .unwrap_or("extension"),
            remove_url: n("removeUrl"),
        },
    })
    .unwrap_or_default()
}

/// Whether a content address an app saves for its tab (settings.setSettings)
/// is on one of the app's valid domains (`domains`, Teams'
/// isValidOriginForApp), its host's `{teamSiteDomain}` / `{mySiteDomain}`
/// filled from the context's `sites` (Lists saves
/// `https://{teamSiteDomain}{teamSitePath}/…`). The address is saved on the
/// channel and every member's OST frames it as the app's own page, so a
/// page elsewhere is refused (review M-02.2c). Only a site path
/// placeholder may follow the host directly (its value starts with `/`);
/// any other placeholder there could make the filled host another site's.
pub fn content_url_allowed(
    url: &str,
    sites: &super::app_host::HostSites,
    domains: &[String],
) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let filled = sites.fill(&rest[..end]);
    let host = ["{teamSitePath}", "{mySitePath}"]
        .iter()
        .find_map(|p| filled.strip_suffix(p))
        .unwrap_or(&filled);
    if host.is_empty() || host.contains(['@', '{', '}', '%']) {
        return false;
    }
    super::app_host::origin_valid_for_app(&format!("https://{host}/"), domains)
}

/// The sites an app's tab address is filled from: the context's
/// (`team_site`, `my_site`) where the page gave them, else the tenant's
/// own SharePoint hosts (`tenant`: root, then OneDrive's).
pub fn tab_sites(team_site: &str, my_site: &str, tenant: &[String]) -> super::app_host::HostSites {
    let or = |v: &str, d: Option<&String>| {
        Some(v.to_string())
            .filter(|v| !v.is_empty())
            .or_else(|| d.cloned())
            .unwrap_or_default()
    };
    super::app_host::HostSites {
        team_site_domain: or(team_site, tenant.first()),
        my_site_domain: or(my_site, tenant.get(1)),
        ..Default::default()
    }
}

/// Refuse a tab address (`url`) that isn't on one of `app_id`'s valid
/// domains (content_url_allowed), as Teams checks it: a content page's
/// saved address (saveTab) and a configuration page's new tab alike.
pub async fn ensure_app_content_url(
    client: &TeamsClient,
    app_id: &str,
    url: &str,
    team_site: &str,
    my_site: &str,
) -> Result<()> {
    let f = super::app_host::facts(client, app_id).await?;
    let tenant =
        super::app_host::tenant_sharepoint_hosts(&super::app_host::sharepoint_host(client).await);
    let sites = tab_sites(team_site, my_site, &tenant);
    anyhow::ensure!(
        content_url_allowed(url, &sites, &super::app_host::app_domains(&f, &sites)),
        "The tab's address is not one of the app's valid domains"
    );
    Ok(())
}

/// Save a tab's new settings from its app, as Teams does: the thread
/// property rewritten. A tab Teams' client made (it has a `dateAdded`,
/// e.g. a channel's New list) is updated in place, Teams' updatePlatformTab
/// (see [`updated_property`], captured for Lists 2026-11-16); a tab the
/// service made (the team's first Notes) takes Teams' configured shape
/// ([`configured_property`]). Only https content addresses are taken.
pub async fn set_settings(
    client: &TeamsClient,
    thread_id: &str,
    tab_id: &str,
    settings: &serde_json::Value,
) -> Result<()> {
    let url = settings
        .get("contentUrl")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    anyhow::ensure!(
        url.starts_with("https://"),
        "The tab's address must be https"
    );
    let props = thread_properties(client, thread_id).await?;
    let tabs = property_tabs(&props);
    let old = tabs
        .iter()
        .find(|t| str_at(t, "/id") == tab_id)
        .context("No such tab")?;
    let property = if old.pointer("/settings/dateAdded").is_some() {
        let raw = raw_property(&props, tab_id).context("No such tab")?;
        let others: Vec<String> = tabs
            .iter()
            .filter(|t| str_at(t, "/id") != tab_id)
            .map(|t| display_name(&str_at(t, "/name")))
            .collect();
        updated_property(&raw, settings, &others)?
    } else {
        configured_property(old, settings)
    };
    put_property(client, thread_id, tab_id, Some(&property)).await
}

/// A `tab::` thread property as stored (the JSON text).
fn raw_property(props: &serde_json::Value, tab_id: &str) -> Option<String> {
    props.as_object()?.iter().find_map(|(_, v)| {
        let s = match v {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Object(_) => v.to_string(),
            _ => return None,
        };
        let t: serde_json::Value = serde_json::from_str(&s).ok()?;
        (t.get("id").and_then(|i| i.as_str()) == Some(tab_id)).then_some(s)
    })
}

/// A tab's name as Teams shows it: the stored name is URI-encoded (Teams
/// keeps `encodeURIComponent(name)`, e.g. "OST%20Notebook") and shown
/// decoded; a name that doesn't decode is shown as it is.
pub fn display_name(stored: &str) -> String {
    crate::text::percent_decode_strict(stored).unwrap_or_else(|| stored.to_string())
}

/// The name Teams stores for a new or renamed tab (worker module 850195
/// `l`): `encodeURIComponent` of the (decoded, trimmed) name, with " (n)"
/// added when another tab here already has that name ("OST test list" →
/// "OST%20test%20list (1)").
pub fn stored_name(name: &str, others: &[String]) -> String {
    let encoded = tabs::encode_uri_component(&display_name(name.trim()));
    let plain = display_name(&encoded);
    let mut n: i64 = -1;
    for o in others {
        if o.eq_ignore_ascii_case(&plain) {
            n = n.max(0);
        } else if let (Some(head), Some(rest)) = (o.get(..plain.len()), o.get(plain.len()..))
            && head.eq_ignore_ascii_case(&plain)
            && let Some(num) = rest.strip_prefix(" (").and_then(|r| r.strip_suffix(')'))
            && !num.is_empty()
            && num.bytes().all(|b| b.is_ascii_digit())
            && let Ok(k) = num.parse::<i64>()
        {
            n = n.max(k);
        }
    }
    if n > -1 {
        format!("{encoded} ({})", n + 1)
    } else {
        encoded
    }
}

/// JSON with its objects' keys kept in order (Teams rewrites a tab's
/// property in place, so its key order is kept).
mod ordered {
    use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
    use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

    #[derive(Debug, Clone, PartialEq)]
    pub enum Json {
        Plain(serde_json::Value),
        Array(Vec<Json>),
        Object(Vec<(String, Json)>),
    }

    impl Json {
        pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
            match self {
                Json::Object(o) => o.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
                _ => None,
            }
        }
        /// Set a key (kept in its place, or added at the end); `None`
        /// leaves it out, as JavaScript's JSON drops `undefined`.
        pub fn set(&mut self, key: &str, value: Option<serde_json::Value>) {
            if let Json::Object(o) = self {
                match value {
                    Some(v) => match o.iter_mut().find(|(k, _)| k == key) {
                        Some((_, slot)) => *slot = Json::Plain(v),
                        None => o.push((key.to_string(), Json::Plain(v))),
                    },
                    None => o.retain(|(k, _)| k != key),
                }
            }
        }
    }

    impl Serialize for Json {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Json::Plain(v) => v.serialize(s),
                Json::Array(a) => {
                    let mut seq = s.serialize_seq(Some(a.len()))?;
                    for x in a {
                        seq.serialize_element(x)?;
                    }
                    seq.end()
                }
                Json::Object(o) => {
                    let mut map = s.serialize_map(Some(o.len()))?;
                    for (k, v) in o {
                        map.serialize_entry(k, v)?;
                    }
                    map.end()
                }
            }
        }
    }

    impl<'de> Deserialize<'de> for Json {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                type Value = Json;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("JSON")
                }
                fn visit_bool<E>(self, v: bool) -> Result<Json, E> {
                    Ok(Json::Plain(v.into()))
                }
                fn visit_i64<E>(self, v: i64) -> Result<Json, E> {
                    Ok(Json::Plain(v.into()))
                }
                fn visit_u64<E>(self, v: u64) -> Result<Json, E> {
                    Ok(Json::Plain(v.into()))
                }
                fn visit_f64<E>(self, v: f64) -> Result<Json, E> {
                    Ok(Json::Plain(serde_json::json!(v)))
                }
                fn visit_str<E>(self, v: &str) -> Result<Json, E> {
                    Ok(Json::Plain(v.into()))
                }
                fn visit_string<E>(self, v: String) -> Result<Json, E> {
                    Ok(Json::Plain(v.into()))
                }
                fn visit_unit<E>(self) -> Result<Json, E> {
                    Ok(Json::Plain(serde_json::Value::Null))
                }
                fn visit_none<E>(self) -> Result<Json, E> {
                    Ok(Json::Plain(serde_json::Value::Null))
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Json, A::Error> {
                    let mut out = Vec::new();
                    while let Some(x) = a.next_element()? {
                        out.push(x);
                    }
                    Ok(Json::Array(out))
                }
                fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Json, A::Error> {
                    let mut out: Vec<(String, Json)> = Vec::new();
                    while let Some((k, v)) = m.next_entry::<String, Json>()? {
                        out.retain(|(o, _)| *o != k);
                        out.push((k, v));
                    }
                    Ok(Json::Object(out))
                }
            }
            d.deserialize_any(V)
        }
    }
}

/// A string setting an app gave, or `None` when it left it out (Teams'
/// property then has no such key).
fn given(settings: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
    settings.get(key).filter(|v| v.is_string()).cloned()
}

/// A tab's property after its content page set new settings, as Teams'
/// updatePlatformTab rewrites it (worker module 548096 `C`): the stored
/// JSON with its keys in place; the name, when the page suggests another,
/// stored as [`stored_name`] does; `settings.url`, `entityId`,
/// `removeUrl` and `websiteUrl` set from the page (left out when it gave
/// none). Captured: Lists' "Untitled list" became "OST%20test%20list"
/// with its list's address, `dateAdded` kept.
pub fn updated_property(
    raw: &str,
    settings: &serde_json::Value,
    other_names: &[String],
) -> Result<String> {
    let mut t: ordered::Json = serde_json::from_str(raw).context("Tab property")?;
    let name = settings
        .get("suggestedDisplayName")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim();
    let old_name = match t.get_mut("name") {
        Some(ordered::Json::Plain(serde_json::Value::String(s))) => s.clone(),
        _ => String::new(),
    };
    if !name.is_empty() && name != old_name {
        t.set("name", Some(stored_name(name, other_names).into()));
    }
    if let Some(s) = t.get_mut("settings") {
        s.set("url", given(settings, "contentUrl"));
        s.set("entityId", given(settings, "entityId"));
        s.set("removeUrl", given(settings, "removeUrl"));
        s.set("websiteUrl", given(settings, "websiteUrl"));
    }
    Ok(serde_json::to_string(&t)?)
}

/// A configurable tab's thread property as Teams' createPlatformTab makes
/// it for an ExtensionTab (worker module 707328 `v`), in its key order:
/// `{"id","order","definitionId","directive":"extension-tab","name",
/// "type":"tab:","settings":{"subtype":"extension","url","removeUrl",
/// "websiteUrl","entityId","dateAdded"}}`, settings the app didn't give
/// left out (OneNote's: no removeUrl).
pub fn extension_property(
    id: &str,
    order: f64,
    app_id: &str,
    name: &str,
    settings: &serde_json::Value,
    date_added: &str,
) -> String {
    let mut s = vec![(
        "subtype".to_string(),
        ordered::Json::Plain("extension".into()),
    )];
    for (key, from) in [
        ("url", "contentUrl"),
        ("removeUrl", "removeUrl"),
        ("websiteUrl", "websiteUrl"),
        ("entityId", "entityId"),
    ] {
        if let Some(v) = given(settings, from) {
            s.push((key.to_string(), ordered::Json::Plain(v)));
        }
    }
    s.push((
        "dateAdded".to_string(),
        ordered::Json::Plain(date_added.into()),
    ));
    let p = |k: &str, v: serde_json::Value| (k.to_string(), ordered::Json::Plain(v));
    let t = ordered::Json::Object(vec![
        p("id", id.into()),
        p(
            "order",
            serde_json::from_str(&js_number(order)).unwrap_or_default(),
        ),
        p("definitionId", app_id.into()),
        p("directive", "extension-tab".into()),
        p("name", name.into()),
        p("type", "tab:".into()),
        ("settings".to_string(), ordered::Json::Object(s)),
    ]);
    serde_json::to_string(&t).unwrap_or_default()
}

/// The tabs and orders a new tab is placed after, and the names it must
/// not repeat.
async fn existing_tabs(client: &TeamsClient, thread_id: &str) -> Result<(Vec<f64>, Vec<String>)> {
    let props = thread_properties(client, thread_id).await?;
    let tabs = property_tabs(&props);
    let orders = tabs
        .iter()
        .map(order_of)
        .filter(|o| o.is_finite() && *o < f64::MAX)
        .collect();
    let names = tabs
        .iter()
        .map(|t| display_name(&str_at(t, "/name")))
        .collect();
    Ok((orders, names))
}

/// Add another app's tab once its configuration page saved (Teams'
/// app-configuration Save: `settings.save`, the page's `setSettings` and
/// `settings.save.success`, then createPlatformTab), for everyone in the
/// chat or channel: the thread property ([`extension_property`]), named
/// after the page's suggestedDisplayName (else the app), then with `post`
/// "I added a tab…" and the reply chain, exactly as Website's. Captured
/// in OST group test adding OneNote's "OST Notebook" (2026-11-16). The
/// Channel calendar, which has no configuration page, is added as
/// [`add_calendar_tab`] adds it (`settings.suggestedDisplayName` its name).
/// Returns the tab's id.
pub async fn add_app_tab(
    client: &TeamsClient,
    thread_id: &str,
    channel: bool,
    app_id: &str,
    app_name: &str,
    settings: &serde_json::Value,
    post: bool,
) -> Result<String> {
    // The Channel calendar has no configuration page: Teams' own dialog
    // names it (no post).
    if app_id == CALENDAR_APP {
        anyhow::ensure!(channel, "The Channel calendar is a channel's");
        let name = settings
            .get("suggestedDisplayName")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        return add_calendar_tab(client, thread_id, name).await;
    }
    let url = settings
        .get("contentUrl")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    anyhow::ensure!(
        url.starts_with("https://"),
        "The tab's address must be https"
    );
    anyhow::ensure!(
        !app_id.is_empty() && app_id.len() < 100 && !app_id.contains(['"', '\\', '/']),
        "Not an app"
    );
    // The configuration page's address must be one of the app's, as for a
    // content page's saved one (saveTab): the tab is saved on the thread
    // and every member's OST frames it as the app's own page.
    ensure_app_content_url(client, app_id, url, "", "").await?;
    let (orders, names) = existing_tabs(client, thread_id).await?;
    let suggested = settings
        .get("suggestedDisplayName")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(app_name);
    let name = stored_name(suggested, &names);
    let id = format!("tab::{}", uuid::Uuid::new_v4());
    let now = crate::clock::now_iso_ms();
    let property = extension_property(&id, add_order(&orders), app_id, &name, settings, &now);
    put_property(client, thread_id, &id, Some(&property)).await?;
    record_used(app_id);
    // (A channel meeting's form has no post.)
    if post && meeting_post(thread_id).is_none() {
        let root = post_link(client, thread_id, &id, &name, announcement(channel)).await?;
        put_property(
            client,
            thread_id,
            &id,
            Some(&append_reply_chain(&property, &root)?),
        )
        .await?;
    }
    Ok(id)
}

/// SharePoint Lists' app (a channel's New list and Existing list).
pub const LISTS_APP: &str = "26bc2873-6023-480c-a11b-76b66605ce8c";

/// A channel's New list (`create`) or Existing list (`existing`) tab, as
/// Teams' useChannelSpListsTabActions makes it: an "Untitled list"
/// Lists tab whose page (SharePoint's teamsappstartup) then creates or
/// picks the list and sets the tab up (setSettings). No post. The address
/// is Teams' channelSpListNewListUrl / channelSpListExistingListUrl
/// (captured 2026-11-16 in OST test channel).
pub fn list_tab_url(existing: bool) -> String {
    format!(
        "https://{{teamSiteDomain}}{{teamSitePath}}/_layouts/15/teamsappstartup.aspx?launch={}&theme={{theme}}&locale={{locale}}&app=teamslist&teamId={{teamId}}&channelId={{channelId}}&ringId={{ringId}}&sid={{sessionId}}&asid={{appSessionId}}&userTeamRole={{userTeamRole}}",
        if existing { "existing" } else { "create" }
    )
}

/// Add a channel's New list or Existing list tab ([`list_tab_url`]).
/// Returns the tab's id.
pub async fn add_list_tab(
    client: &TeamsClient,
    channel_id: &str,
    existing: bool,
) -> Result<String> {
    let (orders, names) = existing_tabs(client, channel_id).await?;
    let id = format!("tab::{}", uuid::Uuid::new_v4());
    let now = crate::clock::now_iso_ms();
    let settings = serde_json::json!({ "contentUrl": list_tab_url(existing) });
    let property = extension_property(
        &id,
        add_order(&orders),
        LISTS_APP,
        &stored_name("Untitled list", &names),
        &settings,
        &now,
    );
    put_property(client, channel_id, &id, Some(&property)).await?;
    record_used(LISTS_APP);
    Ok(id)
}

/// The Channel calendar app (Teams' calendar-tab, drawn by Teams itself).
pub const CALENDAR_APP: &str = "44263ed4-f1ac-4e96-93aa-d24dd50459ea";

/// Add a channel's Channel calendar tab, as Teams' own configuration
/// dialog for it saves (captured in Teams on the web, 2026-12-09: an
/// extension-tab property with an empty `url` and nothing else set, no
/// post). Returns the tab's id.
pub async fn add_calendar_tab(
    client: &TeamsClient,
    channel_id: &str,
    name: &str,
) -> Result<String> {
    if let Some(e) = tab_name_error(name) {
        anyhow::bail!(e);
    }
    let (orders, names) = existing_tabs(client, channel_id).await?;
    let id = format!("tab::{}", uuid::Uuid::new_v4());
    let now = crate::clock::now_iso_ms();
    let property = extension_property(
        &id,
        add_order(&orders),
        CALENDAR_APP,
        &stored_name(name, &names),
        &serde_json::json!({ "contentUrl": "" }),
        &now,
    );
    put_property(client, channel_id, &id, Some(&property)).await?;
    record_used(CALENDAR_APP);
    Ok(id)
}

/// A channel Page tab's thread property as Teams' createPlatformTab makes
/// a ChannelPageTab (worker module 707328), in its key order:
/// `{"id","order","definitionId":Pages,"directive":"channel-page-tab",
/// "type":"tab:","settings":{"componentUrl","isLieChannelPageTab":false,
/// "isTabNameSynced","creatorUserMri","dateAdded"},"name"}` — the name
/// last. Existing page: the page's link and `isTabNameSynced: true`; New
/// page: no link yet, `isTabNameSynced: false` and the creator.
pub fn page_property(
    id: &str,
    order: f64,
    component_url: Option<&str>,
    creator: &str,
    name: &str,
    date_added: &str,
) -> String {
    let p = |k: &str, v: serde_json::Value| (k.to_string(), ordered::Json::Plain(v));
    let mut s = Vec::new();
    if let Some(u) = component_url {
        s.push(p("componentUrl", u.into()));
    }
    s.push(p("isLieChannelPageTab", false.into()));
    s.push(p("isTabNameSynced", component_url.is_some().into()));
    if component_url.is_none() {
        s.push(p("creatorUserMri", creator.into()));
    }
    s.push(p("dateAdded", date_added.into()));
    let t = ordered::Json::Object(vec![
        p("id", id.into()),
        p(
            "order",
            serde_json::from_str(&js_number(order)).unwrap_or_default(),
        ),
        p("definitionId", PAGES_APP.into()),
        p("directive", "channel-page-tab".into()),
        p("type", "tab:".into()),
        ("settings".to_string(), ordered::Json::Object(s)),
        p("name", name.into()),
    ]);
    serde_json::to_string(&t).unwrap_or_default()
}

/// A channel's New page, as Teams adds it before the page exists: an
/// "Untitled page" Page tab ([`page_property`] without a link, the creator
/// named), no post. Loop's page container then makes the page
/// ([`crate::api::loop_page`]) and [`set_page_component_url`] points the
/// tab at it. Returns the tab's id.
pub async fn add_new_page_tab(client: &TeamsClient, channel_id: &str) -> Result<String> {
    let me = client.self_mri().context("Not signed in")?;
    add_page_tab_without_link(client, channel_id, &me, "Untitled page").await
}

/// A Page tab whose page isn't made yet, named `name`, made by `creator`
/// (an MRI): what a New page leaves until Loop has made the page (and,
/// with someone else as its maker, what Teams hides). Returns the tab's id.
pub async fn add_page_tab_without_link(
    client: &TeamsClient,
    channel_id: &str,
    creator: &str,
    name: &str,
) -> Result<String> {
    let (orders, names) = existing_tabs(client, channel_id).await?;
    let id = format!("tab::{}", uuid::Uuid::new_v4());
    let now = crate::clock::now_iso_ms();
    let property = page_property(
        &id,
        add_order(&orders),
        None,
        creator,
        &stored_name(name, &names),
        &now,
    );
    put_property(client, channel_id, &id, Some(&property)).await?;
    Ok(id)
}

/// The stand-in Page's tab once someone opens it and Loop has made the
/// page, as Teams' provisionFluidForPageTab writes it (worker eEt with a
/// lieTabId): the stand-in's id, order 10, the page's link,
/// `isTabNameSynced: false`, no maker, and the stand-in's name.
pub fn lie_page_property(id: &str, component_url: &str, name: &str, date_added: &str) -> String {
    let mut t: ordered::Json = serde_json::from_str(&page_property(
        id,
        LIE_PAGE_ORDER,
        Some(component_url),
        "",
        name,
        date_added,
    ))
    .unwrap_or(ordered::Json::Plain(serde_json::Value::Null));
    if let Some(settings) = t.get_mut("settings") {
        settings.set("isTabNameSynced", Some(false.into()));
    }
    serde_json::to_string(&t).unwrap_or_default()
}

/// Where Teams puts a provisioned stand-in Page (worker constant bvt).
pub const LIE_PAGE_ORDER: f64 = 10.0;

/// Make the channel's stand-in Page a real tab pointing at the page Loop
/// made for it ([`lie_page_property`]); Teams checks first that no tab has
/// that id yet.
pub async fn provision_lie_page(
    client: &TeamsClient,
    channel_id: &str,
    tab_id: &str,
    component_url: &str,
) -> Result<()> {
    let u = url::Url::parse(component_url).context("Page link")?;
    anyhow::ensure!(
        u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".sharepoint.com")),
        "Page link"
    );
    let props = thread_properties(client, channel_id).await?;
    anyhow::ensure!(
        raw_property(&props, tab_id).is_none(),
        "The tab is already there"
    );
    // Named as Teams names a new tab (stored encoded, a number added when
    // the name is taken).
    let names: Vec<String> = property_tabs(&props)
        .iter()
        .map(|t| display_name(&str_at(t, "/name")))
        .collect();
    let now = crate::clock::now_iso_ms();
    let name = stored_name(&crate::i18n::tr("Page"), &names);
    let property = lie_page_property(tab_id, component_url, &name, &now);
    put_property(client, channel_id, tab_id, Some(&property)).await
}

/// A New page's tab once its page is made, as Teams rewrites it (seen in
/// OST test channel, 2026-11-16): the keys kept in their order, the
/// creator dropped and `componentUrl` (the page's link) added at the end of
/// the settings; the name and `isTabNameSynced: false` stay.
pub fn page_component_property(raw: &str, component_url: &str) -> Result<String> {
    let mut t: ordered::Json = serde_json::from_str(raw).context("Tab property")?;
    let settings = t.get_mut("settings").context("Tab property")?;
    settings.set("creatorUserMri", None);
    settings.set("componentUrl", Some(component_url.into()));
    Ok(serde_json::to_string(&t)?)
}

/// Point a New page's tab at the page Loop made ([`page_component_property`]).
pub async fn set_page_component_url(
    client: &TeamsClient,
    channel_id: &str,
    tab_id: &str,
    component_url: &str,
) -> Result<()> {
    let u = url::Url::parse(component_url).context("Page link")?;
    anyhow::ensure!(
        u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".sharepoint.com")),
        "Page link"
    );
    let props = thread_properties(client, channel_id).await?;
    let raw = raw_property(&props, tab_id).context("No such tab")?;
    put_property(
        client,
        channel_id,
        tab_id,
        Some(&page_component_property(&raw, component_url)?),
    )
    .await
}

/// A Loop page a pasted link points to (Teams' Add an existing page).
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct LinkedPage {
    pub name: String,
    pub edited_by: String,
    pub web_url: String,
    pub drive_id: String,
    pub item_id: String,
    pub site: String,
    /// The pasted link's `nav` (Teams keeps it on the tab's link).
    pub nav: String,
}

/// Graph's sharing id for a link (`u!` + unpadded base64url).
fn share_id(link: &str) -> String {
    use base64::Engine as _;
    format!(
        "u!{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(link.as_bytes())
    )
}

/// Resolve a pasted Loop link (Teams: `GET graph/v1.0/shares/u!{link}`),
/// for the page card: its name (without `.loop`), who edited it last.
pub async fn resolve_page_link(client: &TeamsClient, link: &str) -> Result<LinkedPage> {
    let link = link.trim();
    let u = url::Url::parse(link)
        .ok()
        .filter(|u| u.scheme() == "https")
        .context("That isn't a valid link.")?;
    let v: serde_json::Value = client
        .graph_get(&format!("/shares/{}/driveItem?$select=id,name,webUrl,lastModifiedBy,parentReference,sharepointIds", share_id(link)))
        .await?
        .json()
        .await
        .context("Page")?;
    let s = |p: &str| {
        v.pointer(p)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let name = s("/name");
    anyhow::ensure!(
        name.to_lowercase().ends_with(".loop") || name.to_lowercase().ends_with(".fluid"),
        "That link isn't a Loop page."
    );
    let web = s("/webUrl");
    let site = s("/sharepointIds/siteUrl");
    Ok(LinkedPage {
        name: name
            .rsplit_once('.')
            .map(|(n, _)| n.to_string())
            .unwrap_or(name.clone()),
        edited_by: s("/lastModifiedBy/user/displayName"),
        web_url: web,
        drive_id: s("/parentReference/driveId"),
        item_id: s("/id"),
        site: if site.is_empty() {
            format!("https://{}", u.host_str().unwrap_or_default())
        } else {
            site
        },
        nav: u
            .query_pairs()
            .find(|(k, _)| k == "nav")
            .map(|(_, v)| v.to_string())
            .unwrap_or_default(),
    })
}

/// Add an existing Loop page as a channel tab, as Teams' Confirm does:
/// an organization edit link for the page (`POST {site}/_api/v2.1/drives/
/// {drive}/items/{item}/createLink {"type":"edit","scope":"organization"}`),
/// the pasted link's `nav` kept on it, then the Page tab ([`page_property`])
/// named after the page. Returns the tab's id.
pub async fn add_existing_page(
    client: &TeamsClient,
    channel_id: &str,
    link: &str,
) -> Result<String> {
    let page = resolve_page_link(client, link).await?;
    let site = url::Url::parse(&page.site).context("Page site")?;
    anyhow::ensure!(
        site.host_str()
            .is_some_and(|h| h.ends_with(".sharepoint.com")),
        "That link isn't a Loop page."
    );
    let token = crate::auth::oauth::access_token_for(&format!(
        "https://{}/.default",
        site.host_str().unwrap_or_default()
    ))
    .await?;
    let made: serde_json::Value = client
        .http()
        .post(format!(
            "{}/_api/v2.1/drives/{}/items/{}/createLink",
            page.site.trim_end_matches('/'),
            tabs::encode_uri_component(&page.drive_id),
            tabs::encode_uri_component(&page.item_id)
        ))
        .bearer_auth(token)
        .json(&serde_json::json!({"type": "edit", "scope": "organization"}))
        .send()
        .await?
        .error_for_status()
        .context("Page link")?
        .json()
        .await?;
    let mut component = made
        .pointer("/link/webUrl")
        .and_then(|x| x.as_str())
        .context("Page link")?
        .to_string();
    anyhow::ensure!(component.starts_with("https://"), "Page link");
    if !page.nav.is_empty() {
        component.push_str(if component.contains('?') {
            "&nav="
        } else {
            "?nav="
        });
        component.push_str(&tabs::encode_uri_component(&page.nav));
    }
    let (orders, names) = existing_tabs(client, channel_id).await?;
    let id = format!("tab::{}", uuid::Uuid::new_v4());
    let now = crate::clock::now_iso_ms();
    let me = client.self_mri().unwrap_or_default();
    let property = page_property(
        &id,
        add_order(&orders),
        Some(&component),
        &me,
        &stored_name(&page.name, &names),
        &now,
    );
    put_property(client, channel_id, &id, Some(&property)).await?;
    Ok(id)
}

/// A chat's members' sign-in names, as Teams answers an app's
/// `getChatMembers` (`[{members: [{upn}, …]}]`).
pub async fn chat_member_upns(client: &TeamsClient, thread_id: &str) -> Result<Vec<String>> {
    check_thread(thread_id)?;
    let v: serde_json::Value = client
        .graph_get(&format!(
            "/chats/{}/members?$select=email",
            tabs::encode_uri_component(thread_id)
        ))
        .await?
        .json()
        .await
        .context("Chat members")?;
    Ok(v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            m.get("email")
                .and_then(|e| e.as_str())
                .filter(|e| !e.is_empty())
                .map(str::to_string)
        })
        .collect())
}

/// A chat's own tabs (its `tab::` thread properties), or a channel
/// meeting's (its post's, [`meeting_post`]), with their menus:
/// a chat's are the channel menus without Move left / Move right (Teams'
/// chat tabs can't be moved; a chat's website tab showed Copy link to
/// tab, Rename, About this tab and Remove on winpc); a channel meeting's
/// keep them, the page turning them on or off by the tab's place
/// ([`meeting_tab_moves`]).
pub async fn chat_tabs(client: &TeamsClient, chat_id: &str) -> Result<Vec<Tab>> {
    chat_tabs_then(client, chat_id, |_| {}).await
}

/// [`chat_tabs`], with `first` given the thread's own tabs before the
/// middle tier is read, where it is (TASK-1092): that read took 219–950 ms
/// (median about 350) on 2026-12-24, so the strip shows the thread's tabs
/// without waiting and the answer then has all of them, in Teams' order.
/// Not called where there's no middle tier read (the answer comes as
/// soon).
pub async fn chat_tabs_then(
    client: &TeamsClient,
    chat_id: &str,
    first: impl FnOnce(Vec<Tab>) + Send,
) -> Result<Vec<Tab>> {
    let started = std::time::Instant::now();
    let props = thread_properties(client, chat_id).await?;
    let thread_ms = started.elapsed().as_millis();
    let ctx = tabs::TabContext {
        tenant: client.tenant_id().unwrap_or_default(),
        upn: client.user_principal_name().unwrap_or_default(),
        ..Default::default()
    };
    let own = property_tabs(&props);
    let mut built = Vec::new();
    for t in merge_chat_tabs(own.clone(), &[]) {
        built.push(chat_tab(client, chat_id, &t, &ctx, false).await);
    }
    if !reads_mt_tabs(&props, chat_id) {
        return Ok(built);
    }
    first(built.clone());
    // The middle tier's tabs too, where Teams reads them: a failed read
    // leaves the thread's own.
    let asked = std::time::Instant::now();
    let read = mt_chat_tabs(client, chat_id).await;
    // (How long the middle tier adds to a meeting chat's tab strip.)
    tracing::info!(
        "chat tabs: the thread's in {thread_ms} ms (shown then), the middle tier's in {} ms more",
        asked.elapsed().as_millis()
    );
    // A failed read (throttled, offline, a refused token) keeps the ones
    // last read for this chat, so a refresh doesn't take an open app's tab
    // away; with none read yet, the thread's alone.
    let key = (account_of(client), chat_id.to_string());
    let stored = match read {
        Ok(v) => {
            mt_known(|known| {
                known.insert(key, v.clone());
            });
            v
        }
        Err(e) => match mt_known(|known| known.get(&key).cloned()) {
            Some(v) => {
                tracing::info!("chat tabs from the middle tier: {e:#} (the last read kept)");
                v
            }
            None => {
                tracing::info!("chat tabs from the middle tier: {e:#}");
                return Ok(built);
            }
        },
    };
    // In Teams' order (the thread's and the middle tier's sorted together):
    // the middle tier's usually come last, having the higher orders. The
    // thread's, already built, are reused.
    let own_ids: HashSet<String> = own.iter().map(|t| str_at(t, "/id")).collect();
    let mut out = Vec::new();
    for t in merge_chat_tabs(own, &stored) {
        let id = str_at(&t, "/id");
        if own_ids.contains(&id)
            && let Some(i) = built.iter().position(|b| b.id == id)
        {
            out.push(built.swap_remove(i));
            continue;
        }
        out.push(chat_tab(client, chat_id, &t, &ctx, !own_ids.contains(&id)).await);
    }
    Ok(out)
}

/// Whose tabs these are: the signed-in account (the tenant and the user).
fn account_of(client: &TeamsClient) -> String {
    account_name(
        &client.tenant_id().unwrap_or_default(),
        &client.user_principal_name().unwrap_or_default(),
    )
}

/// An account's name for its chats' tabs: its tenant and user.
pub fn account_name(tenant: &str, upn: &str) -> String {
    format!("{tenant}/{upn}")
}

/// The middle tier's tabs last read, by (account, chat).
type KnownMtTabs = HashMap<(String, String), Vec<serde_json::Value>>;

/// `f` on the middle tier's tabs last read for each (account, chat).
fn mt_known<T>(f: impl FnOnce(&mut KnownMtTabs) -> T) -> T {
    static KNOWN: Mutex<Option<KnownMtTabs>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    f(known.get_or_insert_with(HashMap::new))
}

/// One of a chat's tabs, from its thread property or the middle tier's
/// (`from_mt`), with its menus, icon and side panel.
async fn chat_tab(
    client: &TeamsClient,
    chat_id: &str,
    t: &serde_json::Value,
    ctx: &tabs::TabContext,
    from_mt: bool,
) -> Tab {
    let mut tab = tab_from_property(t, ctx);
    // (How Teams renames the middle tier's tabs isn't known: not offered
    // for them.)
    let (perms, icon, config) = tabs::app_facts(client, &tab.app_id).await;
    let (menu, context) = tabs::menus(tab.kind, true, perms, false, false);
    // (A channel meeting's tab has no Copy link to tab either: its
    // chevron showed Rename, About this tab and Remove on winpc.)
    let meeting = meeting_post(chat_id).is_some();
    let here = |m: &Vec<tabs::MenuItem>| -> Vec<tabs::MenuItem> {
        m.iter()
            .filter(|i| meeting || (i.key != "moveLeft" && i.key != "moveRight"))
            .filter(|i| !meeting || i.key != "copyLink")
            .cloned()
            .collect()
    };
    // Rename, and Settings (whose save writes the thread's property: how
    // Teams saves a middle-tier tab's isn't known), aren't offered for the
    // middle tier's tabs; nor the divider that shows with Rename.
    let here = |m: &Vec<tabs::MenuItem>| -> Vec<tabs::MenuItem> {
        let mut out = here(m);
        if from_mt {
            if let Some(i) = out.iter().position(|i| i.key == "renameTab")
                && i > 0
                && out[i - 1].key == "divider"
            {
                out.remove(i - 1);
            }
            out.retain(|i| i.key != "renameTab" && i.key != "updateTab");
        }
        out
    };
    tab.menu = here(&menu);
    tab.context_menu = here(&context);
    tab.icon = icon;
    // (In this conversation's scope: a channel meeting's post is the
    // team's, a chat a group chat.)
    tab.meeting_side_panel = perms.side_panel_in(meeting);
    if tab.menu.iter().any(|m| m.key == "updateTab") {
        tab.config_url = config;
    }
    tab
}

/// Whether Teams reads a chat's tabs from the middle tier as well as from
/// its thread properties (TASK-1092): when the thread's
/// extensionDefinitionContainer has a tabs etag (an empty one counts), or
/// for a meeting's chat while extensibility.enableAdminPrePinnedTabsInMeetings
/// is on (Teams' default). Not a channel meeting's post.
pub fn reads_mt_tabs(props: &serde_json::Value, chat_id: &str) -> bool {
    if meeting_post(chat_id).is_some() {
        return false;
    }
    let container: Option<serde_json::Value> = match props.get("extensionDefinitionContainer") {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).ok(),
        Some(v @ serde_json::Value::Object(_)) => Some(v.clone()),
        _ => None,
    };
    let etag = container.as_ref().is_some_and(|c| {
        ["tabsEtag", "TabsEtag"]
            .iter()
            .any(|k| c.get(*k).is_some_and(|v| v.is_string()))
    });
    if etag {
        return true;
    }
    let meeting = props
        .get("threadType")
        .and_then(|t| t.as_str())
        .is_some_and(|t| t.eq_ignore_ascii_case("meeting"));
    meeting
        && super::ecs::setting("extensibility", "enableAdminPrePinnedTabsInMeetings")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
}

/// The middle tier's tabs of a chat (`GET {mt}/beta/chats/{thread}/tabs`,
/// v1.0 where extensibility.enableConfigurableTabsFromMT is on), as Teams
/// reads them; the directives Teams leaves out (websites, folders, pinned
/// messages: those come from the thread) left out.
async fn mt_chat_tabs(client: &TeamsClient, chat_id: &str) -> Result<Vec<serde_json::Value>> {
    check_thread(chat_id)?;
    let (base, token) = tabs::middle_tier(client).await?;
    let v: serde_json::Value = client
        .http()
        .get(format!(
            "{base}/{}/chats/{}/tabs",
            mt_tabs_version(),
            super::path_segment(chat_id)
        ))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("Chat tabs")?;
    Ok(mt_tabs_in(&v))
}

fn mt_tabs_version() -> &'static str {
    let v1 = super::ecs::setting("extensibility", "enableConfigurableTabsFromMT")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if v1 { "v1.0" } else { "beta" }
}

/// The middle tier's answer's tabs, each in a thread property's shape
/// (what [`tab_from_property`] reads).
pub fn mt_tabs_in(v: &serde_json::Value) -> Vec<serde_json::Value> {
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter(|t| {
            !matches!(
                t.get("directive").and_then(|d| d.as_str()),
                Some("webpage-tab" | "tab-folder" | "pinned-message-tab")
            )
        })
        .filter(|t| !str_at(t, "/id").is_empty())
        .map(|t| {
            let c = |k: &str| str_at(t, &format!("/configuration/{k}"));
            serde_json::json!({
                "id": str_at(t, "/id"),
                "definitionId": str_at(t, "/appId"),
                "name": str_at(t, "/name"),
                "order": t.get("order").cloned().unwrap_or(serde_json::Value::Null),
                "directive": str_at(t, "/directive"),
                "settings": {
                    "entityId": c("entityId"),
                    "contentUrl": c("contentUrl"),
                    "websiteUrl": c("websiteUrl"),
                    "removeUrl": c("removeUrl"),
                },
            })
        })
        .collect()
}

/// A chat's tabs as Teams merges its two sources: the thread's first, the
/// middle tier's after; one per id (the first kept); in order. Of the
/// middle tier's, only those with an order of 0 or more (Teams drops the
/// others of both; the thread's are kept as OST read them before).
pub fn merge_chat_tabs(
    thread: Vec<serde_json::Value>,
    mt: &[serde_json::Value],
) -> Vec<serde_json::Value> {
    let mut seen = HashSet::new();
    let placed = |t: &serde_json::Value| {
        t.get("order")
            .and_then(|o| o.as_f64())
            .is_some_and(|o| o >= 0.0)
    };
    let mut out: Vec<serde_json::Value> = thread
        .into_iter()
        .chain(mt.iter().filter(|t| placed(t)).cloned())
        .filter(|t| seen.insert(str_at(t, "/id")))
        .collect();
    out.sort_by(|a, b| order_of(a).total_cmp(&order_of(b)));
    out
}

/// Remove a chat's tab where it's kept: its thread property, or the
/// middle tier's tab (`DELETE {mt}/beta/chats/{thread}/tabs/{id}`, Teams'
/// Remove for one it added there, TASK-1092).
pub async fn remove_chat_tab(client: &TeamsClient, thread_id: &str, tab_id: &str) -> Result<()> {
    let props = thread_properties(client, thread_id).await?;
    let in_thread = property_tabs(&props)
        .iter()
        .any(|t| str_at(t, "/id") == tab_id);
    if in_thread || !reads_mt_tabs(&props, thread_id) {
        return remove_property(client, thread_id, tab_id).await;
    }
    check_thread(thread_id)?;
    if uuid::Uuid::parse_str(tab_id.trim_start_matches("tab::")).is_err() {
        bail!("Not a tab");
    }
    let (base, token) = tabs::middle_tier(client).await?;
    client
        .http()
        .delete(format!(
            "{base}/{}/chats/{}/tabs/{}",
            mt_tabs_version(),
            super::path_segment(thread_id),
            super::path_segment(tab_id)
        ))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()
        .context("Remove the tab")?;
    // (Gone from what a failed read keeps, too.)
    mt_known(|known| {
        if let Some(v) = known.get_mut(&(account_of(client), thread_id.to_string())) {
            v.retain(|t| str_at(t, "/id") != tab_id);
        }
    });
    Ok(())
}

/// A tab from its thread property (menus and icon left for the caller).
pub fn tab_from_property(t: &serde_json::Value, ctx: &tabs::TabContext) -> Tab {
    let id = str_at(t, "/id");
    let app_id = str_at(t, "/definitionId");
    let kind = tabs::kind_of(&app_id, &id);
    let entity_id = str_at(t, "/settings/entityId");
    let content = [
        str_at(t, "/settings/url"),
        str_at(t, "/settings/contentUrl"),
    ]
    .into_iter()
    .find(|u| !u.is_empty())
    .unwrap_or_default();
    Tab {
        name: display_name(&str_at(t, "/name")),
        content_url: tabs::fill(&content, ctx, &entity_id),
        content_template: tabs::https_template(&content),
        website_url: tabs::https_only(&tabs::fill(
            &str_at(t, "/settings/websiteUrl"),
            ctx,
            &entity_id,
        )),
        order: order_of(t),
        draggable: false,
        opens_in_browser: kind == Kind::Website,
        menu: Vec::new(),
        context_menu: Vec::new(),
        can_converse: false,
        conversation: Some(str_at(t, "/replyChainId"))
            .filter(|m| m.bytes().all(|b| b.is_ascii_digit()) && !m.is_empty())
            .unwrap_or_default(),
        icon: String::new(),
        config_url: String::new(),
        creator: String::new(),
        lie: false,
        meeting_side_panel: false,
        id,
        app_id,
        kind,
        entity_id,
    }
}

/// Add a website tab to a chat or a channel, as Teams' Website
/// configuration saves it; `post` posts "I added a tab…" with the tab's
/// link and makes that post the tab's reply chain. Returns the tab's id.
pub async fn add_website(
    client: &TeamsClient,
    thread_id: &str,
    channel: bool,
    name: &str,
    url: &str,
    post: bool,
) -> Result<String> {
    if let Some(e) = tab_name_error(name) {
        bail!(e);
    }
    if url.is_empty() {
        bail!(crate::i18n::tr_id(
            "That isn't a valid URL.",
            "extensibility:k3yoii7hk"
        ));
    }
    if let Some(e) = website_url_error(url) {
        bail!(e);
    }
    let (orders, names) = existing_tabs(client, thread_id).await?;
    let id = format!("tab::{}", uuid::Uuid::new_v4());
    let now = crate::clock::now_iso_ms();
    // (A channel meeting's tab is named as Teams' meeting form stores it,
    // URI-encoded: "Website%20(Link)"; its form has no post.)
    let meeting = meeting_post(thread_id).is_some();
    let stored = if meeting {
        stored_name(name, &names)
    } else {
        name.trim().to_string()
    };
    let name = stored.as_str();
    let property = website_property(&id, add_order(&orders), url, &now, name);
    put_property(client, thread_id, &id, Some(&property)).await?;
    record_used(WEB_APP);
    if post && !meeting {
        let root = post_link(client, thread_id, &id, name, announcement(channel)).await?;
        put_property(
            client,
            thread_id,
            &id,
            Some(&append_reply_chain(&property, &root)?),
        )
        .await?;
    }
    Ok(id)
}

/// Post `text` with the tab's link; the post's id.
async fn post_link(
    client: &TeamsClient,
    thread_id: &str,
    tab_id: &str,
    tab_name: &str,
    text: &str,
) -> Result<String> {
    let me = client.self_mri().context("Not signed in")?;
    let now = crate::clock::now_iso_ms();
    let body = tabs::tab_link_post(
        thread_id,
        tab_id,
        tab_name,
        text,
        &me,
        &client.display_name().unwrap_or_default(),
        &super::outbox::new_client_message_id(),
        &now,
    );
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages",
        client.chat_service_url(),
        tabs::encode_uri_component(thread_id)
    );
    let reply: serde_json::Value = client
        .chat_post(&url, &body)
        .await?
        .json()
        .await
        .context("Post")?;
    Ok(reply
        .get("OriginalArrivalTime")
        .and_then(|v| v.as_i64())
        .context("The post has no id")?
        .to_string())
}

/// Apps used this session, newest first (Teams' `recordAppMru`, which
/// puts an app first in the picker once you've used it).
static USED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn record_used(app_id: &str) {
    if let Ok(mut u) = USED.lock() {
        u.retain(|a| !a.eq_ignore_ascii_case(app_id));
        u.insert(0, app_id.to_string());
    }
}

/// Your apps' most recently used order (`GET {mt}/beta/users/apps/usage`:
/// `appsMru[].appId`, else `appIds`), with this session's use first.
pub fn mru_from(v: &serde_json::Value) -> Vec<String> {
    let v = v.get("value").filter(|x| x.is_object()).unwrap_or(v);
    let mru: Vec<String> = v
        .get("appsMru")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| a.get("appId").and_then(|i| i.as_str()).map(str::to_string))
        .collect();
    if !mru.is_empty() {
        return mru;
    }
    ["appIds", "apps"]
        .iter()
        .find_map(|k| v.get(*k).and_then(|a| a.as_array()))
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_string))
        .collect()
}

pub async fn apps_usage(client: &TeamsClient) -> Vec<String> {
    let mut out: Vec<String> = USED.lock().map(|u| u.clone()).unwrap_or_default();
    let fetched = async {
        let (base, token) = tabs::middle_tier(client).await?;
        let v: serde_json::Value = client
            .http()
            .get(format!("{base}/beta/users/apps/usage"))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        anyhow::Ok(mru_from(&v))
    }
    .await
    .unwrap_or_default();
    for a in fetched {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(&a)) {
            out.push(a);
        }
    }
    out
}

/// Teams' sort of the picker's apps (module 143369 `v8`): by place in
/// the most-recently-used list, the rest after in their own order.
pub fn sort_by_mru(ids: &mut [String], mru: &[String]) {
    let pos: HashMap<String, usize> = mru
        .iter()
        .enumerate()
        .map(|(i, a)| (a.to_lowercase(), i))
        .collect();
    ids.sort_by_key(|i| pos.get(&i.to_lowercase()).copied().unwrap_or(usize::MAX));
}

/// Whether an app definition has a capability in `scope` (Teams' worker
/// module 37924 `z`: a bot, connector, static or gallery tab or message
/// extension whose scopes include it).
pub fn has_scope(def: &serde_json::Value, scope: &str) -> bool {
    [
        "bots",
        "connectors",
        "staticTabs",
        "galleryTabs",
        "configurableTabs",
        "inputExtensions",
        "composeExtensions",
    ]
    .iter()
    .any(|k| {
        def.get(*k)
            .and_then(|l| l.as_array())
            .into_iter()
            .flatten()
            .any(|x| {
                x.get("scopes")
                    .and_then(|s| s.as_array())
                    .into_iter()
                    .flatten()
                    .any(|s| s.as_str().is_some_and(|s| s.eq_ignore_ascii_case(scope)))
            })
    })
}

/// Whether a recently used app is one Teams offers unconsented in
/// `scope`: its ContextlessAppsSyncStrategy keeps a usage app unless it
/// is a custom app (an external id without a tenant) or only personal,
/// and the merge (module 37924 `C`) keeps it where it has the scope.
pub fn unconsented_mru_app(def: &serde_json::Value, scope: &str) -> bool {
    let s = |k: &str| def.get(k).and_then(|x| x.as_str()).unwrap_or_default();
    let custom = !s("externalId").is_empty() && s("tenantId").is_empty();
    let personal_only =
        has_scope(def, "personal") && !has_scope(def, "team") && !has_scope(def, "groupChat");
    !custom && !personal_only && has_scope(def, scope)
}

/// Chats whose apps OST has had before, newest first, as
/// "<account>|<chat>" (kept across runs, as Teams keeps them).
static CHATS_SEEN: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// How many chats are remembered.
const CHATS_SEEN_KEEP: usize = 500;

#[cfg(not(test))]
fn chats_seen_path() -> Option<std::path::PathBuf> {
    crate::private_fs::state_dir().map(|d| d.join("chat-apps-seen.json"))
}

/// (Tests remember in memory only, never in the user's file.)
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
fn chats_seen_path() -> Option<std::path::PathBuf> {
    None
}

/// The remembered chats, loaded once.
fn with_chats_seen<T>(f: impl FnOnce(&mut Vec<String>) -> T) -> Option<T> {
    let mut guard = CHATS_SEEN.lock().ok()?;
    let seen = guard.get_or_insert_with(|| {
        chats_seen_path()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    });
    Some(f(seen))
}

/// Put `key` first among the remembered chats, saved for the next run.
/// `key` first, then this run's and the file's chats, once each, newest
/// first as far as each knows, kept to the limit.
fn merge_seen(key: &str, ours: &[String], disk: &[String]) -> Vec<String> {
    let mut out = vec![key.to_string()];
    for k in ours.iter().chain(disk) {
        if !out.contains(k) {
            out.push(k.clone());
        }
    }
    out.truncate(CHATS_SEEN_KEEP);
    out
}

fn remember_chat(key: &str) {
    with_chats_seen(|seen| {
        if seen.first().is_some_and(|k| k == key) {
            return;
        }
        let Some(file) = chats_seen_path() else {
            seen.retain(|k| k != key);
            seen.insert(0, key.to_string());
            seen.truncate(CHATS_SEEN_KEEP);
            return;
        };
        // (Other OST instances, other accounts, share the file: merged
        // under its lock with what they wrote since.)
        let _lock = crate::private_fs::FileLock::exclusive(&file);
        let on_disk: Vec<String> = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        *seen = merge_seen(key, seen, &on_disk);
        if let Ok(bytes) = serde_json::to_vec(&*seen)
            && let Err(e) = crate::private_fs::write_private(&file, &bytes)
        {
            tracing::warn!("chat apps cache: {e:#}");
        }
    });
}

/// A chat's own app entitlements as Teams' worker reads them
/// (`GET {mt}/beta/chats/{thread}/apps/chatentitlements`, its
/// ChatInstalledAppsManager): each app's id and state, and the
/// definitions sent with them. A chat with no apps of its own has none,
/// though its definitionsv2 lists Teams' own (Website, PDF…); a brand-new
/// meeting chat has its preinstalled apps here (Polls Installed) before
/// definitionsv2 gives them a state.
#[derive(Debug, Default)]
struct ChatEntitlements {
    states: Vec<(String, String)>,
    definitions: Vec<serde_json::Value>,
}

impl ChatEntitlements {
    /// Teams' isEmptyAppResponse, inverted: what it caches.
    fn cacheable(&self) -> bool {
        !self.states.is_empty() && !self.definitions.is_empty()
    }
}

fn chat_entitlements_from(v: &serde_json::Value) -> ChatEntitlements {
    let v = v.get("value").filter(|x| x.is_object()).unwrap_or(v);
    let states = v
        .get("entitlements")
        .and_then(|e| e.as_array())
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let id = e.get("id").or_else(|| e.get("appId"))?.as_str()?;
            let state = e.get("state").and_then(|s| s.as_str()).unwrap_or_default();
            Some((id.to_string(), state.to_string()))
        })
        .collect();
    let definitions = match v.get("definitions") {
        Some(serde_json::Value::Array(a)) => a.clone(),
        Some(serde_json::Value::Object(o)) => o.values().cloned().collect(),
        _ => Vec::new(),
    };
    ChatEntitlements {
        states,
        definitions,
    }
}

async fn chat_entitlements(client: &TeamsClient, chat: &str) -> ChatEntitlements {
    let fetched = async {
        let (base, token) = tabs::middle_tier(client).await?;
        let v: serde_json::Value = client
            .http()
            .get(format!(
                "{base}/beta/chats/{}/apps/chatentitlements",
                super::path_segment(chat)
            ))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        anyhow::Ok(v)
    }
    .await;
    match fetched {
        Ok(v) => {
            let e = chat_entitlements_from(&v);
            tracing::info!(
                "chat entitlements: {} apps, {} definitions",
                e.states.len(),
                e.definitions.len()
            );
            e
        }
        Err(e) => {
            tracing::info!("chat entitlements: {e:#}");
            ChatEntitlements::default()
        }
    }
}

/// Whether Teams would have chat `chat`'s apps in its cache, and so merges
/// your unconsented recently used apps into them. Teams' worker merges
/// them (ChatInstalledAppsManager.getInstalledApps, module 37924 `N3`)
/// only when the chat's apps come from its cache; the first fetch, from
/// the network, returns the chat's own apps alone and caches them when
/// the chat has some (`cacheable`). So in a brand-new Meet now the Apps
/// pane first shows the meeting's apps (Polls), and the next time also
/// the apps you used lately (Polly); a chat with no apps of its own never
/// gets them. Teams keeps the cache across runs: so does this.
fn chat_apps_cached(client: &TeamsClient, chat: &str, cacheable: bool) -> bool {
    let account = client.user_principal_name().unwrap_or_default();
    let key = format!("{}|{}", account.to_lowercase(), chat.to_lowercase());
    let cached = with_chats_seen(|seen| seen.contains(&key)).unwrap_or(false);
    if cached || cacheable {
        remember_chat(&key);
    }
    cached
}

/// Whether you may add apps where the picker opened (Teams'
/// useIsUserAllowedToInstall): anywhere but a team; in a team as its
/// owner, or as a member when its settings let members add apps.
async fn may_add_apps(client: &TeamsClient, kind: IcKind, team_thread: Option<&str>) -> bool {
    if kind.scope() != "team" {
        return true;
    }
    let Some(t) = team_thread else { return false };
    match super::teams::list_teams_csa(client).await {
        Ok(teams) => teams
            .iter()
            .find(|x| x.thread_id.eq_ignore_ascii_case(t))
            .is_some_and(|x| match x.role.as_str() {
                "admin" => true,
                "guest" => x.guest_apps,
                _ => x.member_apps,
            }),
        Err(_) => false,
    }
}

/// The states Teams' picker leaves out (module 143369 `h3`).
pub fn offered_state(state: &str) -> bool {
    !matches!(
        state,
        "NotInstalled" | "InstalledAndHidden" | "InstalledAndDeprecated" | "Featured"
    )
}

/// Your apps and their states in Teams' order (aggregated user
/// entitlements, as `app_details::entitlements` reads them).
pub async fn your_apps(client: &TeamsClient) -> Result<Vec<(String, String)>> {
    let (base, token) = tabs::middle_tier(client).await?;
    let v: serde_json::Value = client
        .http()
        .post(format!(
            "{base}/beta/users/apps/aggregatedEntitlements?appbarview=userpinned"
        ))
        .bearer_auth(token)
        .json(&serde_json::json!([]))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(v.pointer("/value/userEntitlements")
        .and_then(|u| u.as_object())
        .into_iter()
        .flat_map(|o| o.values())
        .filter_map(|l| l.as_array())
        .flatten()
        .filter_map(|e| {
            Some((
                e.get("id")?.as_str()?.to_string(),
                e.get("state")
                    .and_then(|s| s.as_str())
                    .unwrap_or_default()
                    .to_string(),
            ))
        })
        .collect())
}

/// Each conversation's app catalogue as last read ([`conversation_apps`]).
static CONVERSATION_APPS: Mutex<Option<HashMap<String, std::sync::Arc<Vec<serde_json::Value>>>>> =
    Mutex::new(None);

/// Forget a conversation's kept app catalogue (an app was added to it or
/// removed): the next [`conversation_apps`] reads its states afresh.
pub fn forget_conversation_apps(thread_id: &str) {
    let thread_id = meeting_post(thread_id).map_or(thread_id, |(c, _)| c);
    if let Ok(mut c) = CONVERSATION_APPS.lock()
        && let Some(m) = c.as_mut()
    {
        m.remove(thread_id);
    }
}

/// A conversation's app catalogue with each app's `state` there
/// (`GET {mt}/beta/chats/{thread}/apps/definitionsv2`, paged with
/// `x-ms-continuation`), kept for the session (until an app is added to it
/// or removed: [`forget_conversation_apps`]).
pub async fn conversation_apps(
    client: &TeamsClient,
    thread_id: &str,
) -> Result<std::sync::Arc<Vec<serde_json::Value>>> {
    // (A channel meeting's apps are its channel's.)
    let thread_id = meeting_post(thread_id).map_or(thread_id, |(c, _)| c);
    check_thread(thread_id)?;
    if let Some(c) = CONVERSATION_APPS
        .lock()
        .ok()
        .and_then(|c| c.as_ref()?.get(thread_id).cloned())
    {
        return Ok(c);
    }
    let (base, token) = tabs::middle_tier(client).await?;
    let mut all = Vec::new();
    let mut cont: Option<String> = None;
    for _ in 0..50 {
        let mut rq = client
            .http()
            .get(format!(
                "{base}/beta/chats/{}/apps/definitionsv2",
                super::path_segment(thread_id)
            ))
            .bearer_auth(&token);
        if let Some(c) = &cont {
            rq = rq.header("x-ms-continuation", c);
        }
        let v: serde_json::Value = rq
            .send()
            .await?
            .error_for_status()
            .context("Conversation apps")?
            .json()
            .await?;
        all.extend(
            v.pointer("/value/appDefinitions")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default(),
        );
        cont = v
            .pointer("/value/continuationToken")
            .and_then(|c| c.as_str())
            .filter(|c| !c.is_empty())
            .map(str::to_string);
        if cont.is_none() {
            break;
        }
    }
    let all = std::sync::Arc::new(all);
    if let Ok(mut c) = CONVERSATION_APPS.lock() {
        c.get_or_insert_with(HashMap::new)
            .insert(thread_id.to_string(), all.clone());
    }
    Ok(all)
}

/// App definitions (`POST {mt}/beta/users/apps/batchedDefinitions`), by
/// lowercase id.
pub async fn definitions(
    client: &TeamsClient,
    ids: &[String],
) -> Result<HashMap<String, serde_json::Value>> {
    let (base, token) = tabs::middle_tier(client).await?;
    let mut out = HashMap::new();
    for chunk in ids.chunks(50) {
        let v: serde_json::Value = client
            .http()
            .post(format!("{base}/beta/users/apps/batchedDefinitions"))
            .bearer_auth(&token)
            .json(&chunk)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let list = v.get("value").cloned().unwrap_or(v);
        for d in list.as_array().into_iter().flatten() {
            if let Some(id) = d.get("id").and_then(|i| i.as_str()) {
                out.insert(id.to_lowercase(), d.clone());
            }
        }
    }
    Ok(out)
}

/// Teams' "Add a tab" picker for a chat, a meeting's chat or a channel
/// (`team_thread` for a channel's team): the grid holds your apps that have
/// a tab here, most recently used first (Pages left out); the collections
/// are the in-context Store's Tab collections without them.
pub async fn tab_store(
    client: &TeamsClient,
    kind: IcKind,
    conversation: &str,
    team_thread: Option<&str>,
) -> Result<InContext> {
    // The conversation's apps with their states here (Teams' worker asks
    // `{mt}/beta/chats/{thread}/apps/definitionsv2`, for a channel too):
    // Website and PDF are InstalledAndPermanent there though not among
    // your entitlements; apps you have only for yourself have no state.
    let conv = conversation_apps(client, conversation).await?;
    let mut apps: Vec<(String, String)> = conv
        .iter()
        .filter_map(|d| {
            let state = d
                .get("state")
                .and_then(|s| s.as_str())
                .filter(|s| !s.is_empty() && *s != "None")?;
            Some((d.get("id")?.as_str()?.to_string(), state.to_string()))
        })
        .collect();
    if let Some(t) = team_thread
        && let Ok(team) = store_content::channel_apps(client, t).await
    {
        // The team's apps (Planner, Forms, …), those it has: not "None", and
        // not Files, which every channel has as Shared.
        for (id, state) in team {
            if state.is_empty() || state == "None" || id.eq_ignore_ascii_case(tabs::FILES_APP) {
                continue;
            }
            match apps.iter_mut().find(|(i, _)| i.eq_ignore_ascii_case(&id)) {
                Some(e) => {
                    if !offered_state(&e.1) {
                        e.1 = state
                    }
                }
                None => apps.push((id, state)),
            }
        }
    }
    // A chat's (or meeting chat's) own apps as Teams reads them: their
    // states win over definitionsv2's (a new Meet now's Polls is Installed
    // here first).
    let own = if kind.scope() == "team" {
        None
    } else {
        Some(
            chat_entitlements(
                client,
                meeting_post(conversation).map_or(conversation, |(c, _)| c),
            )
            .await,
        )
    };
    for (id, state) in own.iter().flat_map(|o| o.states.iter()) {
        if state.is_empty() || state == "None" {
            continue;
        }
        match apps.iter_mut().find(|(i, _)| i.eq_ignore_ascii_case(id)) {
            Some(e) => e.1 = state.clone(),
            None => apps.push((id.clone(), state.clone())),
        }
    }
    let mru = apps_usage(client).await;
    let mut defs: HashMap<String, serde_json::Value> = conv
        .iter()
        .filter_map(|d| Some((d.get("id")?.as_str()?.to_lowercase(), d.clone())))
        .collect();
    for d in own.iter().flat_map(|o| o.definitions.iter()) {
        if let Some(id) = d.get("id").and_then(|i| i.as_str()) {
            defs.entry(id.to_lowercase()).or_insert_with(|| d.clone());
        }
    }
    // Apps you used lately that aren't here yet (Polly, Workflows): Teams
    // offers them too when you may add apps here (its unconsented MRU
    // apps, merged into the conversation's apps as RequireConsent), in a
    // chat once it has the chat's apps cached (`chat_apps_cached`). (A
    // team's apps Teams keeps cached as well: it syncs your favourite
    // teams' apps in the background.)
    let cached = match &own {
        None => true,
        Some(own) => chat_apps_cached(
            client,
            meeting_post(conversation).map_or(conversation, |(c, _)| c),
            own.cacheable(),
        ),
    };
    tracing::info!(
        "tab store {}: {} apps here, recent apps merged: {cached}",
        conversation.chars().take(24).collect::<String>(),
        apps.len()
    );
    if cached && may_add_apps(client, kind, team_thread).await {
        let candidates: Vec<String> = mru
            .iter()
            .filter(|m| {
                // (Hidden or deprecated here stays so, as Teams' merge
                // keeps them; Files is every channel's Shared tab.)
                !m.eq_ignore_ascii_case(tabs::FILES_APP)
                    && !apps.iter().any(|(id, state)| {
                        id.eq_ignore_ascii_case(m)
                            && (offered_state(state)
                                || matches!(
                                    state.as_str(),
                                    "InstalledAndHidden" | "InstalledAndDeprecated"
                                ))
                    })
            })
            .cloned()
            .collect();
        let missing: Vec<String> = candidates
            .iter()
            .filter(|i| !defs.contains_key(&i.to_lowercase()))
            .cloned()
            .collect();
        if !missing.is_empty() {
            defs.extend(definitions(client, &missing).await.unwrap_or_default());
        }
        for id in candidates {
            if defs
                .get(&id.to_lowercase())
                .is_some_and(|d| unconsented_mru_app(d, kind.scope()))
            {
                apps.retain(|(i, _)| !i.eq_ignore_ascii_case(&id));
                apps.push((id, "RequireConsent".into()));
            }
        }
    }
    // Teams lists the conversation's own apps first and appends the
    // merged ones (module 37924 `C`): PreConsented and RequireConsent last.
    let merged = |s: &str| matches!(s, "PreConsented" | "RequireConsent");
    apps.sort_by_key(|(_, state)| merged(state));
    let mut seen = HashSet::new();
    let mut ids: Vec<String> = apps
        .iter()
        .filter(|(id, state)| {
            offered_state(state)
                && !id.eq_ignore_ascii_case(PAGES_APP)
                && seen.insert(id.to_lowercase())
        })
        .map(|(id, _)| id.clone())
        .collect();
    let missing: Vec<String> = ids
        .iter()
        .filter(|i| !defs.contains_key(&i.to_lowercase()))
        .cloned()
        .collect();
    if !missing.is_empty() {
        defs.extend(definitions(client, &missing).await.unwrap_or_default());
    }
    ids.retain(|id| {
        defs.get(&id.to_lowercase())
            .is_some_and(|d| kind.supports(d))
    });
    let ids = picker_order(ids, &defs, &mru, kind);
    // The configuration page's address stays a template: the host fills it
    // from the tab's context (the team's site for SharePoint's
    // `https://{teamSiteDomain}{teamSitePath}/…`), as Teams does.
    // (Installed here: in the conversation, not merged in for consent;
    // a static side panel opens at once only then.)
    let here: HashSet<String> = apps
        .iter()
        .filter(|(_, state)| !merged(state))
        .map(|(id, _)| id.to_lowercase())
        .collect();
    let installed: Vec<StoreApp> = ids
        .iter()
        .filter_map(|id| Some((id, defs.get(&id.to_lowercase())?)))
        .map(|(id, d)| {
            let mut a = store_content::store_app(d, None);
            a.config_url = tabs::https_template(&a.config_url);
            a.meeting = store_content::meeting_side_panel(d, kind.scope());
            a.installed = here.contains(&id.to_lowercase());
            a
        })
        .collect();
    let excluded: HashSet<String> = ids.iter().map(|i| i.to_lowercase()).collect();
    let (collections, _, _) = store_content::ic_collections(client, kind, &excluded).await?;
    Ok(InContext {
        installed,
        collections,
    })
}

/// The picker grid's order (Teams' module 143369 `v8`): by place in your
/// recently used apps (the rest after, in their own order); a meeting's
/// picker then puts its meeting apps first (hoistMeetingOptimizedApps, for
/// a meeting chat or a channel meeting's page: a stable partition).
pub fn picker_order(
    mut ids: Vec<String>,
    defs: &HashMap<String, serde_json::Value>,
    mru: &[String],
    kind: IcKind,
) -> Vec<String> {
    sort_by_mru(&mut ids, mru);
    if matches!(
        kind,
        IcKind::TabMeeting
            | IcKind::TabChannelMeeting
            | IcKind::TabMeetingPanel
            | IcKind::TabChannelMeetingPanel
    ) {
        let optimized = |id: &String| {
            defs.get(&id.to_lowercase())
                .is_some_and(|d| store_content::meeting_optimized(d, kind.scope()))
        };
        let (first, rest): (Vec<String>, Vec<String>) = ids.into_iter().partition(|i| optimized(i));
        return first.into_iter().chain(rest).collect();
    }
    ids
}

/// Move left / Move right for a tab on a channel meeting's page, as Teams'
/// tab list (module 454179: the row `Gt`, the menu's `Ht`) offers them,
/// read on winpc as ost-test1 (Teams 26304, "Design review",
/// 2026-11-29). `count` tabs in the page's order, `shown` the indices in
/// the row (ascending; the rest are under "+N"), `active` the open tab,
/// `index` the tab whose menu opens. Each is the index the tab moves to,
/// or None when that item is off:
/// - only a tab in the row moves (under "+N" its menu has no Move);
/// - the meeting's own tabs (Chat, Details, …) have no isNotDraggable, so
///   Move left is off for the first tab and for the first one shown
///   after it (Details), and reaches the second place, never the first;
/// - Move right is off for the last tab, for the open tab when it only
///   shows because it is open (tabs before it are under "+N"), and, from
///   the open tab on, for the last tab shown before "+N" (and after it);
/// - the tab moves to its place in the row less or plus one, counted in
///   the whole list: an open tab pulled into the row from "+N" goes
///   before the tab shown before it and the hidden ones (Teams' Home,
///   after Meeting Whiteboard with Breakout rooms and Q&A under "+2",
///   went before Meeting Whiteboard).
///
/// Teams stores nothing for it: its reorder asks the worker to update the
/// tab on the channel's own thread (updatePlatformTab without the post),
/// which doesn't hold it, so no request is sent and the post's property
/// keeps its order; reopened, the page shows the stored order again (see
/// docs/spec/add-a-tab.md).
pub fn meeting_tab_moves(
    count: usize,
    shown: &[usize],
    active: Option<usize>,
    index: usize,
) -> (Option<usize>, Option<usize>) {
    let Some(pos) = shown.iter().position(|&i| i == index) else {
        return (None, None);
    };
    let first_after_start = shown.iter().copied().find(|&i| i > 0);
    let left = (index > 0 && Some(index) != first_after_start).then(|| pos - 1);
    let is_shown = |i: usize| shown.contains(&i);
    let pulled_in = active.is_some_and(|a| (0..a).any(|i| !is_shown(i)));
    let mut off = false;
    for &i in shown.iter().take(pos + 1) {
        let last = i + 1 >= count;
        let next_hidden = !last && !is_shown(i + 1) && Some(i + 1) != active;
        let open_seen = active.is_some_and(|a| a <= i);
        off = off || last || (next_hidden && open_seen) || (Some(i) == active && pulled_in);
    }
    let right = (!off).then_some(pos + 1);
    (left, right)
}

/// The picker's search: the Store's matches that have a tab here.
pub async fn tab_store_search(
    client: &TeamsClient,
    kind: IcKind,
    query: &str,
) -> Result<Vec<StoreApp>> {
    store_content::search_in_context(client, query, kind, &HashSet::new()).await
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_meeting_chat_or_a_tabs_etag_reads_the_middle_tiers_tabs() {
        let chat = "19:abc@thread.v2";
        // A meeting's chat (Teams' enableAdminPrePinnedTabsInMeetings, on by
        // default).
        assert!(reads_mt_tabs(
            &serde_json::json!({"threadType": "meeting"}),
            "19:meeting_x@thread.v2"
        ));
        assert!(reads_mt_tabs(
            &serde_json::json!({"threadType": "Meeting"}),
            chat
        ));
        // A tabs etag in the thread's extension container, an empty one too,
        // as text or as an object.
        for c in [
            serde_json::json!({"extensionDefinitionContainer": "{\"tabsEtag\":\"\"}"}),
            serde_json::json!({"extensionDefinitionContainer": {"TabsEtag": "W/1"}}),
        ] {
            assert!(reads_mt_tabs(&c, chat), "{c}");
        }
        // Not: a plain chat, an etag that isn't text, a channel meeting's
        // post.
        for c in [
            serde_json::json!({"threadType": "chat"}),
            serde_json::json!({"extensionDefinitionContainer": "{\"tabsEtag\":1}"}),
            serde_json::json!({"extensionDefinitionContainer": "not json"}),
            serde_json::Value::Null,
        ] {
            assert!(!reads_mt_tabs(&c, chat), "{c}");
        }
        assert!(!reads_mt_tabs(
            &serde_json::json!({"threadType": "meeting"}),
            "19:ch@thread.tacv2;messageid=12"
        ));
    }

    #[test]
    fn the_middle_tiers_tabs_read_as_thread_properties_without_websites_folders_or_pins() {
        let v = serde_json::json!({"value": [
            {"id": "024acb4f-0000-4000-8000-000000000001", "appId": "polls-app", "name": "Polls", "order": 110000,
             "directive": "extension-tab",
             "configuration": {"entityId": "e1", "contentUrl": "https://polls.example.test/tab?l={locale}",
                               "websiteUrl": "https://polls.example.test/", "removeUrl": "https://polls.example.test/rm"}},
            {"id": "w", "appId": WEB_APP, "name": "Site", "order": 1, "directive": "webpage-tab"},
            {"id": "f", "appId": "x", "name": "Folder", "order": 2, "directive": "tab-folder"},
            {"id": "p", "appId": "x", "name": "Pin", "order": 3, "directive": "pinned-message-tab"},
            {"appId": "no-id", "name": "No id", "order": 4},
            {"id": "s", "appId": "static-app", "name": "Static", "order": 5},
        ]});
        let t = mt_tabs_in(&v);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0]["definitionId"], "polls-app");
        assert_eq!(
            t[0]["settings"]["contentUrl"],
            "https://polls.example.test/tab?l={locale}"
        );
        assert_eq!(t[0]["settings"]["entityId"], "e1");
        assert_eq!(t[0]["order"], 110000);
        assert_eq!(t[1]["id"], "s");
        let tab = tab_from_property(&t[0], &tabs::TabContext::default());
        assert_eq!(tab.name, "Polls");
        assert_eq!(tab.kind, Kind::Extension);
        assert_eq!(tab.website_url, "https://polls.example.test/");
        assert!(mt_tabs_in(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn a_chats_tabs_merge_the_threads_first_one_per_id_in_order() {
        let t = |id: &str, name: &str, order: serde_json::Value| serde_json::json!({"id": id, "name": name, "order": order});
        let thread = vec![
            t("tab::a", "Thread A", serde_json::json!(120000)),
            t("same", "Thread copy", serde_json::json!(130000)),
        ];
        let mt = [
            t("same", "Middle tier copy", serde_json::json!(100)),
            t("m", "Middle tier", serde_json::json!(110000)),
            t("neg", "Below zero", serde_json::json!(-1)),
            t("none", "No order", serde_json::Value::Null),
        ];
        let names: Vec<String> = merge_chat_tabs(thread, &mt)
            .iter()
            .map(|x| str_at(x, "/name"))
            .collect();
        assert_eq!(names, ["Middle tier", "Thread A", "Thread copy"]);
    }

    #[test]
    fn remembered_chats_merge_with_other_instances() {
        let ours = vec!["me|a".to_string(), "me|b".to_string()];
        let disk = vec!["you|x".to_string(), "me|a".to_string()];
        assert_eq!(
            merge_seen("me|c", &ours, &disk),
            ["me|c", "me|a", "me|b", "you|x"]
        );
        assert_eq!(merge_seen("me|a", &ours, &disk), ["me|a", "me|b", "you|x"]);
    }

    #[test]
    fn a_channel_calendar_tab_is_teams_own() {
        let p = extension_property(
            "tab::ff9d5ba7-b082-42a7-a4cc-bbf0d90c0e2b",
            110000.0,
            CALENDAR_APP,
            &stored_name("Channel Calendar", &[]),
            &serde_json::json!({ "contentUrl": "" }),
            "2026-12-09T05:45:06.467Z",
        );
        assert_eq!(
            p,
            r#"{"id":"tab::ff9d5ba7-b082-42a7-a4cc-bbf0d90c0e2b","order":110000,"definitionId":"44263ed4-f1ac-4e96-93aa-d24dd50459ea","directive":"extension-tab","name":"Channel%20Calendar","type":"tab:","settings":{"subtype":"extension","url":"","dateAdded":"2026-12-09T05:45:06.467Z"}}"#
        );
    }

    #[test]
    fn saved_content_addresses_are_the_apps() {
        let sites = super::super::app_host::HostSites {
            team_site_domain: "contoso.sharepoint.com".into(),
            ..Default::default()
        };
        // The app's valid domains (as Teams fills them from the context).
        let domains: Vec<String> = ["*.onenote.com", "{teamSiteDomain}"]
            .iter()
            .map(|d| sites.fill(d))
            .collect();
        let ok = |u: &str| content_url_allowed(u, &sites, &domains);
        assert!(ok("https://www.onenote.com/teams/ChannelNotes?ui={locale}"));
        assert!(ok(
            "https://{teamSiteDomain}{teamSitePath}/_layouts/15/list.aspx"
        ));
        assert!(ok("https://contoso.sharepoint.com/sites/x"));
        assert!(ok("https://WWW.onenote.com"));
        for bad in [
            "https://evil.example/x",
            "http://www.onenote.com/x",
            "https://www.onenote.com.evil.example/x",
            "https://user@www.onenote.com/x",
            "https://evil.example\\@www.onenote.com/x",
            "https://{mySiteDomain}/x",
            // A placeholder next to the host could fill in another site
            // (a channel named ".evil.example").
            "https://www.onenote.com{channelName}/x",
            "https://{teamSiteDomain}{channelName}/x",
            "https://%77ww.onenote.com/x",
            "https:///x",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }

    #[test]
    fn a_new_tabs_sites_come_from_the_page_or_the_tenant() {
        let tenant = vec![
            "contoso.sharepoint.com".to_string(),
            "contoso-my.sharepoint.com".to_string(),
        ];
        // A configuration page's new tab: the tenant's own sites.
        let s = tab_sites("", "", &tenant);
        assert_eq!(s.team_site_domain, "contoso.sharepoint.com");
        assert_eq!(s.my_site_domain, "contoso-my.sharepoint.com");
        // A content page's context wins where it names them.
        let s = tab_sites("fabrikam.sharepoint.com", "", &tenant);
        assert_eq!(s.team_site_domain, "fabrikam.sharepoint.com");
        assert_eq!(s.my_site_domain, "contoso-my.sharepoint.com");
        // No tenant sites known: a placeholder host fills to nothing and
        // is refused.
        let s = tab_sites("", "", &[]);
        let domains = vec![s.fill("{teamSiteDomain}")];
        assert!(!content_url_allowed(
            "https://{teamSiteDomain}/sites/x",
            &s,
            &domains
        ));
        // A new tab from a configuration page on a foreign site is refused,
        // one on the app's domain kept.
        let s = tab_sites("", "", &tenant);
        let domains: Vec<String> = ["*.onenote.com", "{teamSiteDomain}"]
            .iter()
            .map(|d| s.fill(d))
            .collect();
        assert!(content_url_allowed(
            "https://{teamSiteDomain}/sites/x",
            &s,
            &domains
        ));
        assert!(!content_url_allowed(
            "https://evil.example/tab",
            &s,
            &domains
        ));
    }

    #[test]
    fn configured_notes_tab_is_teams_property() {
        // OST layout test's Notes before its first opening, as stored.
        let old = serde_json::json!({"name":"Notes","id":"tab::bd0832e4-b2df-4f65-9da5-93178e668f4d","definitionId":"0d820ecd-def2-4297-adad-78056cde7c78",
            "type":"tab:","settings":{"url":"https://www.onenote.com/teams/ChannelNotes?ui={locale}","websiteUrl":"https://www.onenote.com","entityId":"NOTES","subtype":"extension"},
            "directive":"extension-tab","order":10000.0,"isUnconfigured":"True"});
        let set = serde_json::json!({"entityId":"NOTES_d9d63f71","contentUrl":"https://www.microsoft365.com/launch/onenote/officeunihost/teams?locale={locale}",
            "suggestedDisplayName":"Notes","websiteUrl":"https://onenote.com/","removeUrl":""});
        assert_eq!(
            configured_property(&old, &set),
            r#"{"id":"tab::bd0832e4-b2df-4f65-9da5-93178e668f4d","name":"Notes","definitionId":"0d820ecd-def2-4297-adad-78056cde7c78","directive":"extension-tab","tabType":"tab:","order":10000,"replyChainId":0,"settings":{"url":"https://www.microsoft365.com/launch/onenote/officeunihost/teams?locale={locale}","websiteUrl":"https://onenote.com/","entityId":"NOTES_d9d63f71","subtype":"extension","removeUrl":""}}"#
        );
    }

    #[test]
    fn app_tabs_are_teams_properties_byte_for_byte() {
        // OneNote's "OST Notebook" saved in OST group test (2026-11-16):
        // no removeUrl from the page, so none in the property.
        let set = serde_json::json!({"entityId": "3604df1d-f46c-45b4-a6ac-3ad052836bda", "websiteUrl": "https://m365.cloud.microsoft/launch/onenote?auth=2",
            "contentUrl": "https://m365.cloud.microsoft/launch/onenote/officeunihost/teams?auth=2&locale={locale}", "suggestedDisplayName": "OST Notebook",
            "apiUrl": "https://www.onenote.com/api/v1.0/x", "notebookSource": "Pick"});
        assert_eq!(stored_name("OST Notebook", &[]), "OST%20Notebook");
        assert_eq!(
            extension_property(
                "tab::0967ad02-4eb1-4e25-8802-bbd1e7e0e326",
                110_000.0,
                "0d820ecd-def2-4297-adad-78056cde7c78",
                "OST%20Notebook",
                &set,
                "2026-11-16T15:10:41.974Z"
            ),
            r#"{"id":"tab::0967ad02-4eb1-4e25-8802-bbd1e7e0e326","order":110000,"definitionId":"0d820ecd-def2-4297-adad-78056cde7c78","directive":"extension-tab","name":"OST%20Notebook","type":"tab:","settings":{"subtype":"extension","url":"https://m365.cloud.microsoft/launch/onenote/officeunihost/teams?auth=2&locale={locale}","websiteUrl":"https://m365.cloud.microsoft/launch/onenote?auth=2","entityId":"3604df1d-f46c-45b4-a6ac-3ad052836bda","dateAdded":"2026-11-16T15:10:41.974Z"}}"#
        );
        // A channel's New list, then the list made on its page (OST test
        // channel): the page's setSettings rewrites it in place.
        let new_list = extension_property(
            "tab::f2f8c4b5-a61c-465e-83c4-fa025ffd6563",
            110_000.0,
            LISTS_APP,
            &stored_name("Untitled list", &[]),
            &serde_json::json!({"contentUrl": list_tab_url(false)}),
            "2026-11-16T15:14:53.036Z",
        );
        assert_eq!(
            new_list,
            r#"{"id":"tab::f2f8c4b5-a61c-465e-83c4-fa025ffd6563","order":110000,"definitionId":"26bc2873-6023-480c-a11b-76b66605ce8c","directive":"extension-tab","name":"Untitled%20list","type":"tab:","settings":{"subtype":"extension","url":"https://{teamSiteDomain}{teamSitePath}/_layouts/15/teamsappstartup.aspx?launch=create&theme={theme}&locale={locale}&app=teamslist&teamId={teamId}&channelId={channelId}&ringId={ringId}&sid={sessionId}&asid={appSessionId}&userTeamRole={userTeamRole}","dateAdded":"2026-11-16T15:14:53.036Z"}}"#
        );
        let made = serde_json::json!({"entityId": "", "contentUrl": "https://scnetsolutions.sharepoint.com/sites/OSTTestTeam/_layouts/15/FileBrowser.aspx?app=Teams&scenario=Lists&teamId={teamId}", "suggestedDisplayName": "OST test list"});
        assert_eq!(
            updated_property(&new_list, &made, &["Notes".into(), "Page".into()]).unwrap(),
            r#"{"id":"tab::f2f8c4b5-a61c-465e-83c4-fa025ffd6563","order":110000,"definitionId":"26bc2873-6023-480c-a11b-76b66605ce8c","directive":"extension-tab","name":"OST%20test%20list","type":"tab:","settings":{"subtype":"extension","url":"https://scnetsolutions.sharepoint.com/sites/OSTTestTeam/_layouts/15/FileBrowser.aspx?app=Teams&scenario=Lists&teamId={teamId}","dateAdded":"2026-11-16T15:14:53.036Z","entityId":""}}"#
        );
        // Existing list picked the same list: Teams numbered the name.
        assert_eq!(
            stored_name("OST test list", &["Notes".into(), "OST test list".into()]),
            "OST%20test%20list (1)"
        );
        assert_eq!(
            stored_name(
                "OST test list",
                &["ost test list (1)".into(), "OST test list".into()]
            ),
            "OST%20test%20list (2)"
        );
        assert_eq!(
            stored_name("Untitled list", &["OST test list".into()]),
            "Untitled%20list"
        );
        assert_eq!(display_name("OST%20test%20list (1)"), "OST test list (1)");
        assert_eq!(display_name("100% done"), "100% done");
        assert_eq!(display_name("Website"), "Website");
    }

    #[test]
    fn a_stand_in_page_is_provisioned_as_teams_writes_it() {
        assert_eq!(
            lie_page_property(
                "tab::f628e5d0-3baf-44aa-9fc1-70a46fcba4c0",
                "https://contoso.sharepoint.com/sites/t/Shared%20Documents/c/Loop.loop",
                "Page",
                "2026-11-27T19:20:21.123Z"
            ),
            r#"{"id":"tab::f628e5d0-3baf-44aa-9fc1-70a46fcba4c0","order":10,"definitionId":"5ae80e49-7ada-461a-a6bd-c5df2e0cdb06","directive":"channel-page-tab","type":"tab:","settings":{"componentUrl":"https://contoso.sharepoint.com/sites/t/Shared%20Documents/c/Loop.loop","isLieChannelPageTab":false,"isTabNameSynced":false,"dateAdded":"2026-11-27T19:20:21.123Z"},"name":"Page"}"#
        );
    }

    #[test]
    fn page_tabs_are_teams_properties() {
        // New page and Existing page in OST test channel (2026-11-16).
        assert_eq!(
            page_property(
                "tab::1d556e44-09de-48f9-a4e4-2d8e6781a076",
                130_000.0,
                None,
                "8:orgid:4287e791-1b98-4963-8b94-281c50472683",
                "Untitled%20page",
                "2026-11-16T15:20:47.685Z"
            ),
            r#"{"id":"tab::1d556e44-09de-48f9-a4e4-2d8e6781a076","order":130000,"definitionId":"5ae80e49-7ada-461a-a6bd-c5df2e0cdb06","directive":"channel-page-tab","type":"tab:","settings":{"isLieChannelPageTab":false,"isTabNameSynced":false,"creatorUserMri":"8:orgid:4287e791-1b98-4963-8b94-281c50472683","dateAdded":"2026-11-16T15:20:47.685Z"},"name":"Untitled%20page"}"#
        );
        assert_eq!(
            page_property(
                "tab::3695a39f-1e11-43d8-bd64-b34e28a2c8df",
                140_000.0,
                Some("https://scnetsolutions.sharepoint.com/:fl:/s/OSTTestTeam/IQBu0v?nav=cz0l"),
                "8:orgid:x",
                "Loop%20paragraph",
                "2026-11-16T15:26:44.086Z"
            ),
            r#"{"id":"tab::3695a39f-1e11-43d8-bd64-b34e28a2c8df","order":140000,"definitionId":"5ae80e49-7ada-461a-a6bd-c5df2e0cdb06","directive":"channel-page-tab","type":"tab:","settings":{"componentUrl":"https://scnetsolutions.sharepoint.com/:fl:/s/OSTTestTeam/IQBu0v?nav=cz0l","isLieChannelPageTab":false,"isTabNameSynced":true,"dateAdded":"2026-11-16T15:26:44.086Z"},"name":"Loop%20paragraph"}"#
        );
        assert!(share_id("https://x.sharepoint.com/:fl:/r/a?b=1").starts_with("u!aHR0cHM6Ly94"));
    }

    #[test]
    fn new_page_tab_gets_its_link_as_teams_writes_it() {
        // OST test channel's New page in Teams on the web, before and after
        // Loop made the page (2026-11-16; the link shortened).
        let before = page_property(
            "tab::0b173dfb-e612-4fc7-b9cf-d48602e3b856",
            110_000.0,
            None,
            "8:orgid:4287e791-1b98-4963-8b94-281c50472683",
            "Untitled%20page",
            "2026-11-16T18:19:58.790Z",
        );
        let link = "https://scnetsolutions.sharepoint.com/:fl:/r/sites/OSTTestTeam/Shared%20Documents/OST%20test%20channel/Loop%20paragraph.loop?d=w58019e7b&csf=1&web=1&nav=cz0l";
        assert_eq!(
            page_component_property(&before, link).unwrap(),
            format!(
                r#"{{"id":"tab::0b173dfb-e612-4fc7-b9cf-d48602e3b856","order":110000,"definitionId":"5ae80e49-7ada-461a-a6bd-c5df2e0cdb06","directive":"channel-page-tab","type":"tab:","settings":{{"isLieChannelPageTab":false,"isTabNameSynced":false,"dateAdded":"2026-11-16T18:19:58.790Z","componentUrl":"{link}"}},"name":"Untitled%20page"}}"#
            )
        );
        assert!(page_component_property("not json", link).is_err());
    }

    #[test]
    fn new_tabs_go_after_the_wall() {
        // OST group test had no tabs; General had Page (10) and Notes
        // (10000): both new website tabs got 110000.
        assert_eq!(add_order(&[]), 110_000.0);
        assert_eq!(add_order(&[10.0, 10_000.0]), 110_000.0);
        assert_eq!(add_order(&[10.0, 110_000.0]), 120_000.0);
    }

    #[test]
    fn website_urls_as_teams_judges_them() {
        for ok in [
            "https://example.com",
            "https://example",
            "https://x",
            "https://localhost",
            "https://example.com/x?y=1",
            "https://a-b.example.com:8443/p",
        ] {
            assert_eq!(website_url_error(ok).as_deref(), None, "{ok}");
        }
        for bad in [
            "http://example",
            "example.com",
            "www.example.com",
            "HTTPS://example.com",
            "https://",
            "https://a b.com",
            "https://ex<ample.com",
            "https://example.com ",
            "https://exa%mple.com",
        ] {
            assert_eq!(
                website_url_error(bad).as_deref(),
                Some("That isn't a valid URL."),
                "{bad}"
            );
        }
        assert_eq!(website_url_error("").as_deref(), None);
        assert_eq!(tab_name_error(" ").as_deref(), Some("Name is required"));
        assert_eq!(
            tab_name_error(&"x".repeat(129)).as_deref(),
            Some("Tab name cannot exceed 128 characters.")
        );
        assert_eq!(tab_name_error("Website").as_deref(), None);
    }

    #[test]
    fn website_property_is_teams_byte_for_byte() {
        // Captured from Teams (OST group test, 2026-11-16).
        let p = website_property(
            "tab::506f2aac-c7a2-4eb2-b232-7a948ea7c597",
            110_000.0,
            "https://example.com",
            "2026-11-16T07:55:18.702Z",
            "Website",
        );
        assert_eq!(
            p,
            r#"{"id":"tab::506f2aac-c7a2-4eb2-b232-7a948ea7c597","order":110000,"definitionId":"com.microsoft.teamspace.tab.web","directive":"webpage-tab","type":"tab:","settings":{"url":"https://example.com","websiteUrl":"https://example.com","dateAdded":"2026-11-16T07:55:18.702Z"},"name":"Website"}"#
        );
        assert_eq!(
            append_reply_chain(&p, "1794815719181").unwrap(),
            r#"{"id":"tab::506f2aac-c7a2-4eb2-b232-7a948ea7c597","order":110000,"definitionId":"com.microsoft.teamspace.tab.web","directive":"webpage-tab","type":"tab:","settings":{"url":"https://example.com","websiteUrl":"https://example.com","dateAdded":"2026-11-16T07:55:18.702Z"},"name":"Website","replyChainId":"1794815719181"}"#
        );
        assert_eq!(js_number(120_000.5), "120000.5");
    }

    #[test]
    fn the_announcement_is_teams() {
        let v = tabs::tab_link_post(
            "19:x@thread.v2",
            "tab::1",
            "Website",
            announcement(false),
            "8:orgid:me",
            "OST Test 1",
            "1",
            "2026-11-16T07:55:18.994Z",
        );
        assert_eq!(
            v["content"],
            "I added a tab at the top of this chat. Check it out!"
        );
        assert_eq!(v["messagetype"], "Text");
        assert!(
            v["properties"]["files"]
                .as_str()
                .unwrap()
                .contains(r#""itemid":"tab::1","fileName":"Website","fileType":"deeplink""#)
        );
        assert_eq!(
            announcement(true),
            "I added a tab at the top of this channel. Check it out!"
        );
    }

    #[test]
    fn chat_tabs_come_from_thread_properties() {
        let props = serde_json::json!({
            "topic": "OST group test",
            "tab::b": "{\"id\":\"tab::0bb8bcb0-d5a3-47d2-977c-692a7ca35ebc\",\"order\":120000,\"definitionId\":\"0d820ecd-def2-4297-adad-78056cde7c78\",\"type\":\"tab:\",\"settings\":{\"entityId\":\"n1\",\"contentUrl\":\"https://x/{entityId}\"},\"name\":\"Notes\"}",
            "tab::a": "{\"id\":\"tab::506f2aac-c7a2-4eb2-b232-7a948ea7c597\",\"order\":110000,\"definitionId\":\"com.microsoft.teamspace.tab.web\",\"directive\":\"webpage-tab\",\"type\":\"tab:\",\"settings\":{\"url\":\"https://example.com\",\"websiteUrl\":\"https://example.com\"},\"name\":\"Website\",\"replyChainId\":\"1794815719181\"}",
            "tab::gone": null,
        });
        let list = property_tabs(&props);
        assert_eq!(list.len(), 2);
        let ctx = tabs::TabContext::default();
        let web = tab_from_property(&list[0], &ctx);
        assert_eq!(
            (web.name.as_str(), web.kind, web.opens_in_browser),
            ("Website", Kind::Website, true)
        );
        assert_eq!(web.website_url, "https://example.com");
        assert_eq!(web.conversation, "1794815719181");
        // A chat tab's link is a chat's (module 407834).
        let (link, _) = tabs::copy_link_in(
            &web,
            "19:ef213c7c46cf4036b11608300e96fee4@thread.v2",
            true,
            "t1",
        );
        assert_eq!(
            link,
            "https://teams.microsoft.com/l/chat/19%3Aef213c7c46cf4036b11608300e96fee4%40thread.v2/tab%3A%3A506f2aac-c7a2-4eb2-b232-7a948ea7c597?context=%7B%22chatId%22%3A%2219%3Aef213c7c46cf4036b11608300e96fee4%40thread.v2%22%2C%22contextType%22%3A%22chat%22%7D&tenantId=t1"
        );
        let notes = tab_from_property(&list[1], &ctx);
        assert_eq!(
            (notes.kind, notes.content_url.as_str()),
            (Kind::Extension, "https://x/n1")
        );
        // A chat website tab's menu (right-click, or ">" under "+N"):
        // Copy link, Rename, About, Remove. It never becomes the open tab,
        // so it has no chevron menu.
        let (_, context) =
            tabs::menus(Kind::Website, true, tabs::AppFlags::default(), false, false);
        let keys: Vec<&str> = context
            .iter()
            .map(|m| m.key)
            .filter(|k| *k != "moveLeft" && *k != "moveRight")
            .collect();
        assert_eq!(
            keys,
            [
                "copyLink",
                "divider",
                "renameTab",
                "aboutTab",
                "divider",
                "removeTab"
            ]
        );
    }

    /// Move left / Move right on "Design review" as Teams offered them
    /// (winpc, ost-test1, 2026-11-29): Chat, Details, Scheduling
    /// Assistant, Recap, Attendance, Meeting Whiteboard, Breakout rooms,
    /// Q&A, then the SharePoint tab Home (and later News).
    #[test]
    fn meeting_tabs_move_as_teams() {
        let row = |r: std::ops::Range<usize>, more: &[usize]| -> Vec<usize> {
            r.chain(more.iter().copied()).collect()
        };
        // Home open, pulled into the row after Meeting Whiteboard
        // (Breakout rooms and Q&A under "+2"): Move left puts it before
        // Meeting Whiteboard; Move right is off.
        assert_eq!(
            meeting_tab_moves(9, &row(0..6, &[8]), Some(8), 8),
            (Some(5), None)
        );
        // Then Home before Meeting Whiteboard, both in the row: both on.
        assert_eq!(
            meeting_tab_moves(9, &row(0..7, &[]), Some(5), 5),
            (Some(4), Some(6))
        );
        // Moved on to second place: Move left off (it never passes Chat).
        assert_eq!(
            meeting_tab_moves(9, &row(0..7, &[]), Some(2), 2),
            (Some(1), Some(3))
        );
        assert_eq!(
            meeting_tab_moves(9, &row(0..7, &[]), Some(1), 1),
            (None, Some(2))
        );
        // Right-clicked in the row while Details is open: both on.
        assert_eq!(
            meeting_tab_moves(9, &row(0..7, &[]), Some(1), 2),
            (Some(1), Some(3))
        );
        // From the open tab on, the last one shown before "+N" can't move
        // right; before the open tab (pulled in later) it can.
        assert_eq!(
            meeting_tab_moves(9, &row(0..7, &[]), Some(5), 6),
            (Some(5), None)
        );
        assert_eq!(
            meeting_tab_moves(9, &row(0..6, &[8]), Some(8), 5),
            (Some(4), Some(6))
        );
        // Under "+N": no Move.
        assert_eq!(
            meeting_tab_moves(9, &row(0..6, &[8]), Some(8), 7),
            (None, None)
        );
        // Home and News both shown, Home open: Move right swaps them; the
        // last tab can't move right.
        assert_eq!(
            meeting_tab_moves(10, &row(0..10, &[]), Some(8), 8),
            (Some(7), Some(9))
        );
        assert_eq!(
            meeting_tab_moves(10, &row(0..10, &[]), Some(9), 9),
            (Some(8), None)
        );
        // Only Chat and the open tab fit: Move left is off for it too.
        assert_eq!(meeting_tab_moves(9, &[0, 8], Some(8), 8), (None, None));
    }

    #[test]
    fn the_picker_keeps_teams_order() {
        let mut ids: Vec<String> = [
            "0d820ecd",
            "95de633a",
            "com.microsoft.teamspace.tab.planner",
            "com.microsoft.teamspace.tab.web",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        sort_by_mru(
            &mut ids,
            &[
                "com.microsoft.teamspace.tab.web".to_string(),
                "95DE633A".to_string(),
            ],
        );
        assert_eq!(
            ids,
            [
                "com.microsoft.teamspace.tab.web",
                "95de633a",
                "0d820ecd",
                "com.microsoft.teamspace.tab.planner"
            ]
        );
        assert!(
            !offered_state("NotInstalled")
                && !offered_state("InstalledAndHidden")
                && offered_state("PreConsented")
                && offered_state("InstalledAndPermanent")
        );
        let usage = serde_json::json!({"appIds": ["a"], "appsMru": [{"appId": "b", "lastUsedTimeStamp": "x"}, {"appId": "c"}]});
        assert_eq!(mru_from(&usage), ["b", "c"]);
        assert_eq!(mru_from(&serde_json::json!({"appIds": ["a"]})), ["a"]);
    }

    #[test]
    fn a_channel_meetings_tabs_live_on_its_post() {
        let home =
            "19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2;messageid=1795643454739";
        assert_eq!(
            meeting_post(home),
            Some((
                "19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2",
                "1795643454739"
            ))
        );
        assert!(check_thread(home).is_ok());
        assert_eq!(meeting_post("19:abc@thread.tacv2"), None);
        assert_eq!(meeting_post("19:abc@thread.tacv2;messageid="), None);
        assert_eq!(meeting_post("19:abc@thread.tacv2;messageid=12/../x"), None);
        assert!(check_thread("19:a b@thread.tacv2;messageid=1").is_err());
        // Teams' meeting form stores the name URI-encoded ("Website%20(Link)").
        assert_eq!(stored_name("Website (Link)", &[]), "Website%20(Link)");
    }

    #[test]
    fn a_channel_meetings_picker_takes_team_tabs_for_meetings() {
        // Polls' tab as Teams' picker had it on "Design review" (2026-11-29).
        let polls = serde_json::json!({"galleryTabs": [{"scopes": ["GroupChat", "Team"], "context": ["MeetingChatTab", "MeetingDetailsTab", "MeetingSidePanel"]}]});
        // A tab for the channel and the meeting's side panel only: Teams'
        // filter maps no store feature to the side panel.
        let panel = serde_json::json!({"galleryTabs": [{"scopes": ["Team"], "context": ["ChannelTab", "MeetingSidePanel"]}]});
        let planner = serde_json::json!({"galleryTabs": [{"scopes": ["Team"]}]});
        let loop_ =
            serde_json::json!({"galleryTabs": [{"scopes": ["Team"], "context": ["ChannelTab"]}]});
        let chat_only = serde_json::json!({"galleryTabs": [{"scopes": ["GroupChat"], "context": ["MeetingChatTab"]}]});
        let side = serde_json::json!({"galleryTabs": [{"scopes": ["Team"], "context": ["ChannelTab"], "meetingSurfaces": ["SidePanel"]}]});
        // Loop's: its team tab for the channel and the meeting's stage.
        let stage = serde_json::json!({"galleryTabs": [{"scopes": ["Team"], "context": ["ChannelTab", "MeetingStage"]}]});
        for (def, offered, first) in [
            (&polls, true, true),
            (&planner, true, false),
            (&loop_, false, false),
            (&chat_only, false, false),
            (&side, false, true),
            (&stage, false, true),
            (&panel, false, true),
        ] {
            assert_eq!(IcKind::TabChannelMeeting.supports(def), offered, "{def}");
            assert_eq!(
                store_content::meeting_optimized(def, "team"),
                first,
                "{def}"
            );
        }
        assert_eq!(IcKind::TabChannelMeeting.scope(), "team");
    }

    #[test]
    fn recently_used_apps_join_the_picker_unless_custom_or_personal_only() {
        // Polly and Workflows as Teams' picker had them (PreConsented,
        // ost-test1 had used them; neither is installed in the team).
        let polly = serde_json::json!({"id": "1542629c-01b3-4a6d-8f76-1938b779e48d", "externalId": null, "tenantId": null,
            "galleryTabs": [{"scopes": ["Team", "GroupChat"], "context": ["ChannelTab", "PrivateChatTab", "MeetingChatTab", "MeetingDetailsTab", "MeetingSidePanel"]}],
            "staticTabs": [{"scopes": ["Personal"]}]});
        let workflows = serde_json::json!({"id": "c3a1996d-db0f-4857-a6ea-7aabf0266b00",
            "configurableTabs": [{"scopes": ["team"]}], "staticTabs": [{"scopes": ["personal"]}]});
        let personal = serde_json::json!({"staticTabs": [{"scopes": ["personal"]}], "bots": [{"scopes": ["personal"]}]});
        let custom = serde_json::json!({"externalId": "x", "tenantId": "", "configurableTabs": [{"scopes": ["team"]}]});
        let lob = serde_json::json!({"externalId": "x", "tenantId": "t", "configurableTabs": [{"scopes": ["team"]}]});
        let bot_only_chat = serde_json::json!({"bots": [{"scopes": ["groupChat"]}]});
        assert!(unconsented_mru_app(&polly, "team"));
        assert!(unconsented_mru_app(&polly, "groupchat"));
        assert!(unconsented_mru_app(&workflows, "team"));
        assert!(!unconsented_mru_app(&workflows, "groupChat"));
        assert!(!unconsented_mru_app(&personal, "team"));
        assert!(!unconsented_mru_app(&custom, "team"));
        assert!(unconsented_mru_app(&lob, "team"));
        assert!(!unconsented_mru_app(&bot_only_chat, "team"));
        // It then still needs a tab for the meeting.
        assert!(IcKind::TabChannelMeeting.supports(&polly));
        assert!(IcKind::TabChannelMeeting.supports(&workflows));
    }

    #[test]
    fn a_channel_meetings_picker_orders_as_teams() {
        // Teams' picker on "Design review" (winpc as ost-test1, 2026-11-29):
        // its apps' tabs and its own usage store's order (apps-usage-manager
        // appsMru, the picker's apps only).
        let meeting = |ctx: &[&str]| serde_json::json!({"galleryTabs": [{"scopes": ["GroupChat", "Team"], "context": ctx}]});
        let plain = serde_json::json!({"galleryTabs": [{"scopes": ["Team", "GroupChat"]}]});
        let apps: Vec<(&str, serde_json::Value)> = vec![
            (
                "word",
                meeting(&["ChannelTab", "MeetingDetailsTab", "MeetingChatTab"]),
            ),
            (
                "whiteboard",
                meeting(&["ChannelTab", "MeetingChatTab", "MeetingStage"]),
            ),
            (
                "polly",
                meeting(&["ChannelTab", "MeetingChatTab", "MeetingSidePanel"]),
            ),
            (
                "polls",
                meeting(&["MeetingChatTab", "MeetingDetailsTab", "MeetingSidePanel"]),
            ),
            (
                "onenote",
                meeting(&["ChannelTab", "MeetingChatTab", "MeetingDetailsTab"]),
            ),
            (
                "powerpoint",
                meeting(&["ChannelTab", "MeetingChatTab", "MeetingDetailsTab"]),
            ),
            (
                "excel",
                meeting(&["ChannelTab", "MeetingDetailsTab", "MeetingChatTab"]),
            ),
            (
                "visio",
                meeting(&["ChannelTab", "MeetingChatTab", "MeetingDetailsTab"]),
            ),
            (
                "forms",
                meeting(&["ChannelTab", "MeetingChatTab", "MeetingSidePanel"]),
            ),
            ("website", plain.clone()),
            ("sharepoint", plain.clone()),
            ("workflows", plain.clone()),
            ("planner", plain.clone()),
            ("powerbi", plain.clone()),
            ("pdf", plain.clone()),
            ("sharepointpages", plain.clone()),
            ("powerapps", plain.clone()),
        ];
        let defs: HashMap<String, serde_json::Value> = apps
            .iter()
            .map(|(i, d)| (i.to_string(), d.clone()))
            .collect();
        let mru: Vec<String> = [
            "sharepoint",
            "website",
            "workflows",
            "word",
            "whiteboard",
            "planner",
            "polly",
            "powerbi",
            "polls",
            "onenote",
            "powerpoint",
            "excel",
            "pdf",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        // Whatever order the conversation listed them in.
        let mut listed: Vec<String> = apps.iter().map(|(i, _)| i.to_string()).collect();
        listed.reverse();
        listed
            .retain(|i| !["visio", "forms", "sharepointpages", "powerapps"].contains(&i.as_str()));
        listed.extend(["visio", "forms", "sharepointpages", "powerapps"].map(String::from));
        let got = picker_order(listed, &defs, &mru, IcKind::TabChannelMeeting);
        assert_eq!(
            got,
            [
                "word",
                "whiteboard",
                "polly",
                "polls",
                "onenote",
                "powerpoint",
                "excel",
                "visio",
                "forms",
                "sharepoint",
                "website",
                "workflows",
                "planner",
                "powerbi",
                "pdf",
                "sharepointpages",
                "powerapps"
            ]
        );
        // A channel's picker doesn't hoist.
        let got = picker_order(got, &defs, &mru, IcKind::TabChannel);
        assert_eq!(got[..3], ["sharepoint", "website", "workflows"]);
    }

    #[test]
    fn tab_capability_follows_scope_and_context() {
        let onenote = serde_json::json!({"galleryTabs": [{"scopes": ["Team", "GroupChat"], "context": ["ChannelTab", "PrivateChatTab", "MeetingChatTab"]}]});
        let planner = serde_json::json!({"galleryTabs": [{"scopes": ["Team"]}], "staticTabs": [{"scopes": ["Personal"]}]});
        let forms = serde_json::json!({"galleryTabs": [{"scopes": ["GroupChat", "Team"], "context": ["ChannelTab", "MeetingChatTab"]}]});
        let loop_ = serde_json::json!({"galleryTabs": [{"scopes": ["Team"], "context": ["ChannelTab"]}], "staticTabs": [{"scopes": ["GroupChat"], "context": ["MeetingStage"]}]});
        let web = serde_json::json!({"configurableTabs": [{"scopes": ["team", "groupchat"]}]});
        for (def, chat, meeting, channel) in [
            (&onenote, true, true, true),
            (&planner, false, false, true),
            (&forms, false, true, true),
            (&loop_, false, false, true),
            (&web, true, true, true),
        ] {
            assert_eq!(IcKind::TabChat.supports(def), chat);
            assert_eq!(IcKind::TabMeeting.supports(def), meeting);
            assert_eq!(IcKind::TabChannel.supports(def), channel);
        }
        let bot = serde_json::json!({"bots": [{"scopes": ["GroupChat"]}]});
        assert!(
            IcKind::BotGroupChat.supports(&bot)
                && !IcKind::BotTeam.supports(&bot)
                && !IcKind::TabChat.supports(&bot)
        );
    }
}

#[cfg(test)]
#[path = "tab_add_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "tab_add_url_tests.rs"]
mod url_tests;
