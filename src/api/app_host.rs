//! What OST's TeamsJS host needs to know about an embedded app (its Teams
//! app definition), and Teams' rules for which frame origins belong to it
//! (docs/spec/app-host.md).
//!
//! Teams trusts a frame's origin for an app when it matches the app's
//! valid domains: the definition's `validDomains` plus the hosts of its
//! tabs' configuration and content addresses (Teams' module 9883 `C`).
//! A valid domain matches `^https://<domain>((/|\?).*)?$` against the
//! origin's address, case-insensitive, each `*` standing for one label
//! (`[^/^.]+`).

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Context, Result};
use serde::Serialize;

use super::client::TeamsClient;

/// The parts of an app's definition the host uses.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AppFacts {
    /// Valid domains (with the tabs' hosts), as Teams collects them.
    pub valid_domains: Vec<String>,
    /// `webApplicationInfo`: the app's Azure AD app and resource (for
    /// authentication.getAuthToken).
    pub web_app_id: String,
    pub web_app_resource: String,
    /// Microsoft's own app (Teams lets only those add trusted origins and
    /// ask for any resource).
    pub microsoft_owned: bool,
    pub full_trust: bool,
    /// The manifest's version (getContext's manifestVersion).
    pub manifest_version: String,
    /// The app's personal tabs (staticTabs), in the definition's order.
    pub static_tabs: Vec<StaticTab>,
    /// The app hides Teams' app header (manifest `isFullScreen`: Shifts,
    /// Clipchamp, Copilot, the Office apps).
    pub full_screen: bool,
}

/// One of an app's personal tabs (manifest staticTabs), as Teams opens it
/// from the app bar (docs/spec/app-host.md "Personal apps").
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StaticTab {
    pub entity_id: String,
    pub name: String,
    pub content_url: String,
    pub website_url: String,
    pub scopes: Vec<String>,
}

/// The apps' facts read so far this run, by app id.
static FACTS: Mutex<Option<HashMap<String, AppFacts>>> = Mutex::new(None);

/// An app's facts if they have been read this run (without asking).
pub fn cached_facts(app_id: &str) -> Option<AppFacts> {
    FACTS
        .lock()
        .ok()
        .and_then(|c| c.as_ref()?.get(app_id).cloned())
}

/// The app's facts from its middle-tier definition (cached per app).
pub async fn facts(client: &TeamsClient, app_id: &str) -> Result<AppFacts> {
    if let Some(f) = cached_facts(app_id) {
        return Ok(f);
    }
    let (base, token) = super::tabs::middle_tier(client).await?;
    let enc: String = url::form_urlencoded::byte_serialize(app_id.as_bytes()).collect();
    let d: serde_json::Value = client
        .http()
        .get(format!("{base}/beta/users/apps/definitions/{enc}"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let f = facts_from(&d);
    if let Ok(mut c) = FACTS.lock() {
        c.get_or_insert_with(HashMap::new)
            .insert(app_id.to_string(), f.clone());
    }
    Ok(f)
}

/// [`facts`] from a definition.
pub fn facts_from(d: &serde_json::Value) -> AppFacts {
    let mut domains: Vec<String> = Vec::new();
    let mut add = |s: &str| {
        if !s.is_empty() && !domains.iter().any(|d| d.eq_ignore_ascii_case(s)) {
            domains.push(s.to_string());
        }
    };
    for v in d
        .get("validDomains")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        add(v.as_str().unwrap_or_default());
    }
    // A tab address's host; one that is a placeholder Teams fills from the
    // context (Lists' `https://{teamSiteDomain}{teamSitePath}/…`) is kept
    // as that placeholder and filled when checked ([`app_domains`]).
    let host = |u: &str| {
        let rest = u.strip_prefix("https://")?;
        if rest.starts_with('{') {
            let end = rest.find('}')?;
            return Some(rest[..=end].to_string());
        }
        url::Url::parse(u)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .filter(|h| !h.contains(['{', '}', '%']))
    };
    for (list, key) in [
        ("galleryTabs", "configurationUrl"),
        ("configurableTabs", "configurationUrl"),
        ("staticTabs", "contentUrl"),
    ] {
        for t in d.get(list).and_then(|v| v.as_array()).into_iter().flatten() {
            if let Some(h) = t.get(key).and_then(|v| v.as_str()).and_then(host) {
                add(&h);
            }
        }
    }
    // And its connector's configuration page (Teams' module 775554 `S`).
    let connectors = d
        .get("connectors")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten();
    for c in connectors.chain(d.get("connector")) {
        if let Some(h) = c
            .get("configurationUrl")
            .and_then(|v| v.as_str())
            .and_then(host)
        {
            add(&h);
        }
    }
    let s = |p: &str| {
        d.pointer(p)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let b = |k: &str| d.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let str_of = |t: &serde_json::Value, k: &str| {
        t.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let static_tabs = d
        .get("staticTabs")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .map(|t| StaticTab {
            entity_id: str_of(t, "entityId"),
            name: str_of(t, "name"),
            content_url: str_of(t, "contentUrl"),
            website_url: str_of(t, "websiteUrl"),
            scopes: t
                .get("scopes")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
        })
        .collect();
    AppFacts {
        static_tabs,
        full_screen: b("isFullScreen"),
        valid_domains: domains,
        web_app_id: s("/webApplicationInfo/id"),
        web_app_resource: s("/webApplicationInfo/resource"),
        microsoft_owned: b("isMicrosoftOwned"),
        full_trust: b("isFullTrust"),
        manifest_version: s("/manifestVersion"),
    }
}

/// The personal tab Teams opens for an app from the app bar: the asked
/// entity, else the first personal-scope tab with a page (conversation
/// and about tabs have no content address).
pub fn personal_tab<'a>(f: &'a AppFacts, entity: &str) -> Option<&'a StaticTab> {
    let usable = |t: &&StaticTab| {
        t.content_url.starts_with("https://")
            && (t.scopes.is_empty() || t.scopes.iter().any(|s| s.eq_ignore_ascii_case("personal")))
    };
    f.static_tabs
        .iter()
        .filter(usable)
        .find(|t| !entity.is_empty() && t.entity_id == entity)
        .or_else(|| f.static_tabs.iter().find(usable))
}

/// Whether an app gets teams.fullTrust (getUserJoinedTeams: every team
/// you're in, review M-02.3): Teams' full-trust apps and Microsoft's own
/// (Shifts, `42f6c1da`, calls it as it starts and isn't flagged
/// `isFullTrust`); no third-party app.
pub fn joined_teams_allowed(f: &AppFacts) -> bool {
    f.full_trust || f.microsoft_owned
}

/// Teams' answer to `getUserJoinedTeams` (teams.fullTrust.joinedTeams,
/// measured for Shifts): `{userJoinedTeams: [{teamId, teamName, groupId,
/// isTeamLocked, isTeamArchived, teamDescription, thumbnailUri,
/// userTeamRole, teamType}]}`, userTeamRole 0 owner, 1 member, 2 guest.
pub fn joined_teams_from(teams: &[super::teams::ListTeam]) -> serde_json::Value {
    let list: Vec<serde_json::Value> = teams
        .iter()
        .map(|t| {
            serde_json::json!({
                "teamId": t.thread_id,
                "teamName": t.name,
                "groupId": t.id,
                "isTeamLocked": false,
                "isTeamArchived": t.archived,
                "teamDescription": t.description,
                "thumbnailUri": "",
                "userTeamRole": match t.role.as_str() { "admin" => 0, "guest" => 2, _ => 1 },
                "teamType": t.team_type,
            })
        })
        .collect();
    serde_json::json!({ "userJoinedTeams": list })
}

/// Share to Outlook (measured 2026-11-16, Teams on the web): Teams asks the
/// middle tier to make a draft of the conversation in your mailbox, `GET
/// {mt}/beta/shareToOutlook/GetEmailIdForConversation?threadId=…
/// &messageId=…&locale=en-us[&bodyType=…]`, and frames Outlook's compose
/// for that draft.
pub async fn share_to_outlook_email(
    client: &TeamsClient,
    thread: &str,
    message_id: &str,
    body_type: &str,
) -> Result<String> {
    // Teams sends the thread id as it is (19:…@thread.v2).
    anyhow::ensure!(
        thread.starts_with("19:")
            && thread
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ":@._-".contains(c)),
        "Not a conversation id"
    );
    let (base, token) = super::tabs::middle_tier(client).await?;
    let e = super::tabs::encode_uri_component;
    let mut url = format!(
        "{base}/beta/shareToOutlook/GetEmailIdForConversation?threadId={thread}&messageId={}&locale=en-us",
        e(message_id)
    );
    if !body_type.is_empty() {
        url.push_str(&format!("&bodyType={}", e(body_type)));
    }
    let v: serde_json::Value = client
        .http()
        .get(url)
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let id = v
        .get("id")
        .or_else(|| v.get("emailId"))
        .and_then(|i| i.as_str())
        .or_else(|| v.as_str())
        .unwrap_or_default();
    anyhow::ensure!(!id.is_empty(), "No email draft for the conversation");
    Ok(id.to_string())
}

/// The compose page Teams frames for a Share to Outlook draft (Teams'
/// shareToOutlookOPXBaseUrl and shareToOutlookOPXConfig, culture added).
pub fn share_to_outlook_compose_url(email_id: &str, culture: &str) -> String {
    format!(
        "https://outlook.office.com/mail/opxdeeplink/compose/{}?isAnonymous=true&opxAuth=true&hostApp=teams&useOwaTheme=true&culture={}",
        super::tabs::encode_uri_component(email_id),
        super::tabs::encode_uri_component(culture)
    )
}

/// Closing Share to Outlook without sending: Teams discards the draft,
/// `DELETE {mt}/v1/shareToOutlook/email?emailId=…`.
pub async fn share_to_outlook_discard(client: &TeamsClient, email_id: &str) -> Result<()> {
    let (base, token) = super::tabs::middle_tier(client).await?;
    client
        .http()
        .delete(format!(
            "{base}/v1/shareToOutlook/email?emailId={}",
            super::tabs::encode_uri_component(email_id)
        ))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}

/// Whether a frame served from `origin` belongs to the app (Teams'
/// isValidOriginForApp).
pub fn origin_valid_for_app(origin: &str, valid_domains: &[String]) -> bool {
    let Ok(u) = url::Url::parse(origin) else {
        return false;
    };
    if u.scheme() != "https" {
        return false;
    }
    let href = u.as_str().to_ascii_lowercase();
    valid_domains.iter().any(|d| {
        let d = d.to_ascii_lowercase();
        // The same shape Teams accepts: hostname labels, `*` labels, a port.
        if d.is_empty() || d.contains('/') || d.ends_with('*') {
            return false;
        }
        let pattern = format!(
            "^https://{}((/|\\?).*)?$",
            regex::escape(&d)
                .replace("\\.", "[.]")
                .replace("\\*", "[^/^.]+")
        );
        regex::Regex::new(&pattern).is_ok_and(|r| r.is_match(&href))
    })
}

/// The values Teams fills into an app's valid domains and token resources
/// from the app's context: its team's and your own SharePoint site, the
/// tenant's SharePoint hosts (`{sharePointDomains}`) and the tenant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HostSites {
    pub team_site_domain: String,
    pub my_site_domain: String,
    pub share_point_domains: Vec<String>,
    pub tid: String,
}

impl HostSites {
    /// `{teamSiteDomain}` and `{mySiteDomain}` filled, as Teams does (its
    /// module 775554 `te`/`G`); a placeholder without a value stays, so
    /// it matches nothing.
    pub fn fill(&self, s: &str) -> String {
        let mut out = s.to_string();
        for (k, v) in [
            ("{teamSiteDomain}", &self.team_site_domain),
            ("{mySiteDomain}", &self.my_site_domain),
        ] {
            if !v.is_empty() {
                out = out.replace(k, v);
            }
        }
        out
    }

    /// The tenant's SharePoint hosts: the root site's and its OneDrive
    /// (`<tenant>-my.sharepoint.com`), plus the context's sites.
    pub fn with_tenant_host(mut self, root: &str) -> Self {
        let root = root.trim().to_ascii_lowercase();
        let mut add = |h: String| {
            if !h.is_empty() && !self.share_point_domains.contains(&h) {
                self.share_point_domains.push(h);
            }
        };
        if let Some(name) = root.strip_suffix(".sharepoint.com") {
            add(root.clone());
            add(format!("{name}-my.sharepoint.com"));
        }
        add(self.team_site_domain.to_ascii_lowercase());
        add(self.my_site_domain.to_ascii_lowercase());
        self
    }
}

/// An app's valid domains as Teams checks origins against them (module
/// 775554 `S`): the definition's, placeholders filled from the context.
pub fn app_domains(f: &AppFacts, sites: &HostSites) -> Vec<String> {
    f.valid_domains.iter().map(|d| sites.fill(d)).collect()
}

/// Whether a page served from `origin` may have the app's tokens (getAuthToken,
/// the server-rendered first page's token): one of the app's valid domains
/// (Teams' isValidOriginForApp), or one a Microsoft-owned launch of it names
/// (`launch`, Teams' launch input for a task module). Any other page in the
/// app's frame (a site it navigated to) gets none.
pub fn sso_origin_allowed(
    origin: &str,
    f: &AppFacts,
    sites: &HostSites,
    launch: &[String],
) -> bool {
    origin_valid_for_app(origin, &app_domains(f, sites)) || origin_valid_for_app(origin, launch)
}

/// Whether a token resource belongs to the asking page (Teams' check for
/// an app's own webApplicationInfo resource, module 434318 `A`): the
/// origin itself, or `https://` / `api://` with the origin's host (and
/// port) followed by nothing, `:` or `/`.
pub fn resource_matches_origin(resource: &str, origin: &str) -> bool {
    if resource.is_empty() || origin.is_empty() {
        return false;
    }
    if resource == origin {
        return true;
    }
    let Some(host) = url::Url::parse(origin).ok().and_then(|u| {
        let h = u.host_str()?.to_string();
        Some(match u.port() {
            Some(p) => format!("{h}:{p}"),
            None => h,
        })
    }) else {
        return false;
    };
    let pattern = format!("(?i)^((https|api)://{}([:/].*)?)$", regex::escape(&host));
    regex::Regex::new(&pattern).is_ok_and(|r| r.is_match(resource))
}

/// The resources a full-trust Microsoft app may have a token for when
/// Teams' service names no list of its own for the app (ECS
/// `extensibility.restrictedFullTrustOverrides`): the resources Teams' own
/// lists give its first-party apps (measured 2026-11-27: Calendar,
/// SharePoint, Viva Connections and the Microsoft 365 app) and the ones
/// those apps were seen asking for in Teams. `{sharePointDomains}` stands
/// for the tenant's SharePoint hosts, `{mySiteDomain}` for your OneDrive's.
pub const FULL_TRUST_RESOURCES: &[&str] = &[
    "https://outlook.office.com",
    "https://outlook.office365.com",
    "https://outlook.office365.com/connectors",
    "https://ic3.teams.office.com",
    "https://api.spaces.skype.com",
    "https://teams.microsoft.com",
    "https://substrate.office.com",
    "https://substrate.office.com/search",
    "https://substrate.office.com/sydney",
    "https://substrate.office.com/tenantfeedback",
    "https://augloop.office.com/v2",
    "https://loki.delve.office.com",
    "https://clients.config.office.net",
    "https://titles.prod.mos.microsoft.com",
    "https://api.office.net",
    "https://gcs.office.com",
    "https://pushchannel.1drv.ms",
    "https://service.flow.microsoft.com",
    "https://api.powerplatform.com",
    "https://api.bap.microsoft.com",
    "https://apihub.azure.com",
    "https://designerappservice.officeapps.live.com",
    "https://dataservice.o365filtering.com",
    "https://safelinks.protection.office365.com",
    "https://graph.microsoft.com",
    "https://securebroker.sharepointonline.com",
    "https://{sharePointDomains}",
    "api://{sharePointDomains}",
    "https://{mySiteDomain}",
];

/// Teams' list of resources for a full-trust app (ECS
/// `restrictedFullTrustOverrides`), if its service names one: each entry
/// `{resource, requireOriginMatch}`.
pub fn full_trust_override(app_id: &str) -> Option<Vec<(String, bool)>> {
    let list = super::ecs::setting("extensibility", "restrictedFullTrustOverrides")?;
    full_trust_override_in(&list, app_id)
}

fn full_trust_override_in(list: &serde_json::Value, app_id: &str) -> Option<Vec<(String, bool)>> {
    let entry = list.as_array()?.iter().find(|e| {
        e.get("appId")
            .and_then(|a| a.as_str())
            .is_some_and(|a| a.eq_ignore_ascii_case(app_id))
    })?;
    Some(
        entry
            .get("resources")
            .and_then(|r| r.as_array())
            .into_iter()
            .flatten()
            .filter_map(|r| {
                let res = r.get("resource")?.as_str()?.to_string();
                let origin = r
                    .get("requireOriginMatch")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                Some((res, origin))
            })
            .collect(),
    )
}

/// The ways a listed resource can be written: placeholders filled, each of
/// the tenant's SharePoint hosts for `{sharePointDomains}`, the tenant for
/// `{tid}`.
fn listed_forms(listed: &str, sites: &HostSites) -> Vec<String> {
    let base = sites.fill(listed).replace("{tid}", &sites.tid);
    if base.contains("{sharePointDomains}") {
        sites
            .share_point_domains
            .iter()
            .map(|h| base.replace("{sharePointDomains}", h))
            .collect()
    } else {
        vec![base]
    }
}

/// Whether `resource` is on a list of resources (Teams' full-trust check,
/// module 434318 `x`): equal to an entry once both are filled in, and,
/// for an entry with `requireOriginMatch`, asked by a page on the
/// resource's own host.
pub fn resource_listed(
    resource: &str,
    list: &[(String, bool)],
    origin: &str,
    sites: &HostSites,
) -> bool {
    let host = |u: &str| {
        url::Url::parse(u)
            .ok()
            .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
    };
    let key = resource_key(&sites.fill(resource));
    list.iter().any(|(entry, need_origin)| {
        listed_forms(entry, sites).iter().any(|form| {
            resource_key(form) == key
                && (!need_origin || host(form).is_some_and(|h| Some(h) == host(origin)))
        })
    })
}

/// The hosts of Outlook's hosted calendar, the page OST frames for Teams'
/// Calendar (its own frame, whatever the app's definition lists).
pub fn hosted_calendar_domains() -> Vec<String> {
    vec!["outlook.office.com".into(), "outlook.office365.com".into()]
}

/// The resources Teams' Calendar (Outlook's hosted calendar) may have a
/// token for: Teams' list for it (ECS `restrictedFullTrustOverrides`, app
/// 5966c135-…), else the ones that list names in Microsoft's commercial
/// cloud (measured 2026-11-27).
pub fn calendar_resources() -> Vec<(String, bool)> {
    full_trust_override(super::app_bar::CALENDAR_M365).unwrap_or_else(|| {
        ["https://outlook.office.com", "https://ic3.teams.office.com"]
            .iter()
            .map(|r| (r.to_string(), false))
            .collect()
    })
}

/// A resource as compared with a list: without case or a trailing `/`.
fn resource_key(r: &str) -> String {
    r.trim().trim_end_matches('/').to_ascii_lowercase()
}

/// The resource authentication.getAuthToken asks a token for, as Teams
/// picks it (module 434318 `D`, module 775554 `N`):
/// - a full-trust Microsoft app's first asked resource, when every asked
///   resource is on Teams' list for the app (`overrides`, ECS
///   `restrictedFullTrustOverrides`; an entry with `requireOriginMatch`
///   only for a page on the resource's own host) or, without one, on
///   [`FULL_TRUST_RESOURCES`];
/// - else the app's webApplicationInfo resource (its `{teamSiteDomain}` or
///   `{mySiteDomain}` filled; `api://` for it when the app asks so), which
///   must be the asking page's own (`origin`, [`resource_matches_origin`]).
pub fn sso_resource(
    f: &AppFacts,
    origin: &str,
    sites: &HostSites,
    asked: Option<&serde_json::Value>,
    overrides: Option<&[(String, bool)]>,
) -> Result<String> {
    let asked: Vec<String> = asked
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if f.full_trust && f.microsoft_owned && !asked.is_empty() {
        let default: Vec<(String, bool)> = FULL_TRUST_RESOURCES
            .iter()
            .map(|r| (r.to_string(), false))
            .collect();
        let list = overrides.unwrap_or(&default);
        let listed = |r: &str| resource_listed(r, list, origin, sites);
        if let Some(bad) = asked.iter().find(|r| !listed(r)) {
            anyhow::bail!("Resource {bad} is not one this app may have");
        }
        return Ok(sites.fill(&asked[0]));
    }
    anyhow::ensure!(
        !f.web_app_resource.is_empty(),
        "App webApplicationInfo or resource not defined in manifest"
    );
    let api_form = asked.len() == 1
        && ((asked[0] == "api://{teamSiteDomain}"
            && f.web_app_resource == "https://{teamSiteDomain}")
            || (asked[0] == "api://{mySiteDomain}"
                && f.web_app_resource == "https://{mySiteDomain}"));
    let mine = sites.fill(if api_form {
        &asked[0]
    } else {
        &f.web_app_resource
    });
    anyhow::ensure!(
        resource_matches_origin(&mine, origin),
        "App resource defined in manifest and iframe origin do not match"
    );
    Ok(mine)
}

/// A value as JavaScript source that is safe inside an inline `<script>`
/// of a page OST builds: JSON with `<`, `>` and `&` written as `\u003c`,
/// `\u003e`, `\u0026` (so `</script>` or `<!--` in it can't end or
/// change the script element) and U+2028/U+2029 escaped (line
/// terminators to older JavaScript). Quotes, backslashes and newlines are
/// escaped by JSON itself.
pub fn script_json(v: &serde_json::Value) -> String {
    let json = serde_json::to_string(v).unwrap_or_else(|_| "null".into());
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        match c {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

/// Whether a page served from `origin` may have the camera, microphone,
/// location or notifications an app's App permissions allow: one of the
/// app's valid domains (Teams' isValidOriginForApp), or, for Microsoft's
/// own apps, Microsoft's own service hosts over https. Any other page in
/// the app's view (a link it navigated to, a frame from another site, a
/// redirect elsewhere) gets nothing.
pub fn device_origin_allowed(origin: &str, facts: &AppFacts) -> bool {
    // Chromium hands the requesting frame's origin ("https://host[:port]").
    let origin = origin.trim();
    if !url::Url::parse(origin).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some()) {
        return false;
    }
    origin_valid_for_app(origin, &facts.valid_domains)
        || (facts.microsoft_owned && crate::auth::token_hosts::redirect_allowed(origin))
}

/// Whether a NAA token request may be answered with a token (review H-01):
/// always from the app's own frame; from a frame nested in it (deeply
/// nested NAA) only when its origin is trusted (`trusted`: the app's valid
/// domains, or one a Microsoft app added with manageNAATrustedOrigins), or,
/// in one of Microsoft's own apps, one of Microsoft's own services (Teams
/// minted tokens for Office add-ins' `*.resources.office.net` frames in
/// the Notes tab without trusting them, docs/spec/app-host.md). Any other
/// page the app frames gets none.
pub fn nested_naa_tokens_allowed(
    origin: &str,
    facts: &AppFacts,
    trusted: bool,
    nested: bool,
) -> bool {
    !nested
        || trusted
        || (facts.microsoft_owned && crate::auth::token_hosts::redirect_allowed(origin))
}

/// Whether Teams offers deeply nested NAA (and managing trusted origins)
/// to an app: its id in ECS `extensibility.deeplyNestedAppAuthAllowList`
/// (Teams' NAA service, module 985817: `isDeeplyNestedAuthSupported()` is
/// `allowList.includes(appId)`, `canParentManageNAATrustedOrigins()` the
/// same). Measured: OneNote and Storyline yes; Lists, Whiteboard, Q&A
/// and Workflows no. Without the ECS list, the apps measured with it.
pub fn deep_naa(app_id: &str) -> bool {
    const MEASURED: [&str; 2] = [
        "0d820ecd-def2-4297-adad-78056cde7c78",
        "683f3525-d193-4a67-8d91-22093beab1ca",
    ];
    super::ecs::setting("extensibility", "deeplyNestedAppAuthAllowList")
        .and_then(|l| deep_naa_in(&l, app_id))
        .unwrap_or_else(|| MEASURED.iter().any(|a| a.eq_ignore_ascii_case(app_id)))
}

fn deep_naa_in(list: &serde_json::Value, app_id: &str) -> Option<bool> {
    Some(
        list.as_array()?
            .iter()
            .filter_map(|v| v.as_str())
            .any(|a| a.eq_ignore_ascii_case(app_id)),
    )
}

/// One id for this run of OST: Teams' `sessionId` in app contexts.
pub fn session_id() -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| uuid::Uuid::new_v4().to_string()).clone()
}

/// The signed-in user, as the context names them.
#[derive(Debug, Clone, Default)]
pub struct HostUser {
    pub tid: String,
    pub oid: String,
    pub upn: String,
    pub mri: String,
}

/// An app's context as Teams answers `getContext` (measured for the
/// channel Notes tab, docs/spec/app-host.md): the user, the host and, for
/// a channel tab, its channel and team from their thread properties
/// (`channel_props`, `team_props`; empty outside channels). The caller
/// adds appSessionId, appLaunchId, theme, frameContext and the tab's
/// entityId.
#[allow(clippy::too_many_arguments)]
pub fn context_from(
    app_id: &str,
    manifest_version: &str,
    user: &HostUser,
    chat_id: &str,
    tenant_site_domain: &str,
    channel_id: &str,
    channel_props: &serde_json::Value,
    team_id: &str,
    team_props: &serde_json::Value,
    team_members: &[serde_json::Value],
) -> serde_json::Value {
    let p = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let site = p(team_props, "sharepointSiteUrl");
    let (site_domain, site_path) = url::Url::parse(&site)
        .ok()
        .map(|u| {
            (
                u.host_str().unwrap_or_default().to_string(),
                u.path().trim_end_matches('/').to_string(),
            )
        })
        .unwrap_or_default();
    // Teams' userTeamRole: 0 owner (Admin), 1 member, 2 guest.
    let role = team_members
        .iter()
        .find(|m| m.get("id").and_then(|i| i.as_str()) == Some(user.mri.as_str()))
        .and_then(|m| m.get("role").and_then(|r| r.as_str()))
        .map(|r| match r {
            "Admin" => 0,
            "Guest" => 2,
            _ => 1,
        })
        .unwrap_or(1);
    let mut c = serde_json::json!({
        "locale": "en-us",
        "appId": app_id,
        "osLocaleInfo": { "platform": "windows", "regionalFormat": "en-us", "shortDate": "M/d/yyyy", "longDate": "dddd, MMMM d, yyyy",
                          "shortTime": "h:mm tt", "longTime": "h:mm:ss tt", "timezone": iana_zone() },
        "parentMessageId": "",
        "userClickTime": crate::clock::now_ms(),
        "userClickTimeV2": 0,
        "userFileOpenPreference": "inline",
        "manifestVersion": if manifest_version.is_empty() { "devPreview" } else { manifest_version },
        "hostName": "TeamsModern",
        "hostFeatures": { "nestedWildcardsInValidDomains": false, "serverSideRendering": false },
        "hostClientType": "desktop",
        "sessionId": session_id(),
        "ringId": super::ecs::ring(),
        "hostAncestors": ["TeamsModern"],
        "subEntityId": "",
        "isFullScreen": false,
        "isMultiWindow": false,
        "isBackgroundLoad": false,
        "sourceOrigin": "",
        "userObjectId": user.oid,
        "userLicenseType": "Unknown",
        "loginHint": user.upn,
        "userPrincipalName": user.upn,
        "upn": user.upn,
        "userDisplayName": "",
        "tid": user.tid,
        "tenantSKU": "enterprise",
        "defaultOneNoteSectionId": "",
        "chatId": "",
        "meetingId": "",
    });
    if !chat_id.is_empty() {
        // A chat's tab (Storyline): the chat, Teams' meeting id for it
        // (base64 of "0#<chat>#0") and the tenant's SharePoint host.
        use base64::Engine as _;
        let extra = serde_json::json!({
            "channelId": "",
            "chatId": chat_id,
            "meetingId": base64::engine::general_purpose::STANDARD.encode(format!("0#{chat_id}#0")),
            "teamSiteId": "",
            "teamSiteUrl": "",
            "teamSiteDomain": tenant_site_domain,
            "teamSitePath": "",
        });
        if let (Some(o), serde_json::Value::Object(e)) = (c.as_object_mut(), extra) {
            o.extend(e);
        }
    } else if channel_id.is_empty() && !tenant_site_domain.is_empty() {
        // A personal app (Whiteboard, Shifts, Copilot…): no conversation,
        // the tenant's SharePoint host (measured).
        let extra = serde_json::json!({
            "channelId": "",
            "teamSiteId": "",
            "teamSiteUrl": "",
            "teamSiteDomain": tenant_site_domain,
            "teamSitePath": "",
        });
        if let (Some(o), serde_json::Value::Object(e)) = (c.as_object_mut(), extra) {
            o.extend(e);
            // (Teams gives a conversation-free app no OneNote section:
            // Copilot's context, captured on winpc 2026-11-23.)
            o.remove("defaultOneNoteSectionId");
        }
    }
    if !channel_id.is_empty() {
        let extra = serde_json::json!({
            "channelId": channel_id,
            "channelName": Some(p(channel_props, "topic")).filter(|t| !t.is_empty()).unwrap_or_else(|| "General".into()),
            "channelRelativeUrl": p(channel_props, "channelDocsFolderRelativeUrl"),
            "channelType": match p(channel_props, "threadType").as_str() { "topic" | "space" | "" => "Regular", _ => "Private" },
            "teamId": team_id,
            "teamName": p(team_props, "spaceThreadTopic"),
            "teamType": 0,
            "groupId": p(team_props, "groupId"),
            "isTeamArchived": false,
            "userTeamRole": role,
            "teamSiteId": "",
            "teamSiteUrl": site,
            "teamSiteDomain": site_domain,
            "teamSitePath": site_path,
        });
        if let (Some(o), serde_json::Value::Object(e)) = (c.as_object_mut(), extra) {
            o.extend(e);
        }
    }
    c
}

/// The local time zone's IANA name (Teams sends it in osLocaleInfo).
fn iana_zone() -> String {
    std::env::var("TZ")
        .ok()
        .filter(|z| z.contains('/'))
        .or_else(|| {
            std::fs::read_link("/etc/localtime").ok().and_then(|p| {
                let s = p.to_string_lossy().to_string();
                s.split("zoneinfo/").nth(1).map(str::to_string)
            })
        })
        .unwrap_or_else(|| "UTC".into())
}

/// The tenant's own SharePoint hosts from its root site's host
/// (`<tenant>.sharepoint.com`): that host and your OneDrive's
/// (`<tenant>-my.sharepoint.com`, where OneDrive's Copilot pane lives).
pub fn tenant_sharepoint_hosts(root_host: &str) -> Vec<String> {
    let root = root_host.trim().to_ascii_lowercase();
    match root.strip_suffix(".sharepoint.com") {
        Some(t) if !t.is_empty() && !t.contains('.') => {
            vec![root.clone(), format!("{t}-my.sharepoint.com")]
        }
        _ => Vec::new(),
    }
}

/// The services a OneDrive Copilot pane's fetchAuthToken may name by
/// `type` (OneDrive's SDK token kinds), and the resource each one is.
const ODSP_TOKEN_KINDS: &[(&str, &str)] = &[
    ("graph", "https://graph.microsoft.com"),
    ("msgraph", "https://graph.microsoft.com"),
    ("substrate", "https://substrate.office.com"),
    ("mssubstrate", "https://substrate.office.com"),
    ("mssubstratetenantfeedback", "https://substrate.office.com"),
    ("augloop", "https://augloop.office.com"),
    ("ocps", "https://clients.config.office.net"),
];

/// The service a OneDrive Copilot pane's fetchAuthToken asks for: its
/// `resource` when that is one of the tenant's own SharePoint hosts
/// (`tenant_hosts`: your OneDrive's and the tenant's root site; SharePoint
/// sends the site) or one of the services the pane names by type; else
/// the service its `type` names. Anything else (another tenant's site,
/// Outlook, any other Microsoft service) is refused.
pub fn odsp_token_resource(kind: &str, resource: &str, tenant_hosts: &[String]) -> Result<String> {
    if let Ok(u) = reqwest::Url::parse(resource.trim()) {
        let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
        let tenant = tenant_hosts
            .iter()
            .any(|h| !h.is_empty() && h.eq_ignore_ascii_case(&host));
        let named = ODSP_TOKEN_KINDS
            .iter()
            .any(|(_, r)| r.strip_prefix("https://") == Some(host.as_str()));
        anyhow::ensure!(
            u.scheme() == "https"
                && u.port().is_none()
                && u.username().is_empty()
                && u.password().is_none()
                && (tenant || named),
            "Not one of the tenant's SharePoint sites or the pane's services"
        );
        return Ok(format!("https://{host}"));
    }
    let kind = kind.to_ascii_lowercase();
    ODSP_TOKEN_KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, r)| (*r).to_string())
        .context("Unknown token kind")
}

/// The tenant's SharePoint host (`<tenant>.sharepoint.com`), from Graph's
/// root site (cached).
pub async fn sharepoint_host(client: &TeamsClient) -> String {
    tenant_site_domain(client).await
}

/// Your OneDrive site as Teams' context names it for Copilot
/// (`mySiteDomain` `<tenant>-my.sharepoint.com`, `mySitePath`
/// `/personal/<you>`), from Graph's drive address.
pub async fn my_site(client: &TeamsClient) -> Option<(String, String)> {
    let v: serde_json::Value = client
        .graph_get("/me/drive?$select=webUrl")
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    my_site_from(v.get("webUrl")?.as_str()?)
}

fn my_site_from(web_url: &str) -> Option<(String, String)> {
    let u = url::Url::parse(web_url).ok()?;
    let mut parts = u.path().split('/').filter(|p| !p.is_empty());
    let (a, b) = (parts.next()?, parts.next()?);
    Some((u.host_str()?.to_string(), format!("/{a}/{b}")))
}

async fn tenant_site_domain(client: &TeamsClient) -> String {
    static HOST: super::app_details::SessionCache<String> = super::app_details::SessionCache::new();
    if let Some(h) = HOST.get() {
        return h;
    }
    let h = async {
        let v: serde_json::Value = client
            .graph_get("/sites/root?$select=siteCollection")
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        v.pointer("/siteCollection/hostname")
            .and_then(|h| h.as_str())
            .map(str::to_string)
    }
    .await
    .unwrap_or_default();
    if !h.is_empty() {
        HOST.set(h.clone());
    }
    h
}

/// [`context_from`] with the user from OST's sign-in and, for a channel,
/// the channel's and team's thread properties read from the chat service
/// (`thread` a channel or a chat; `team_thread` the channel's team).
pub async fn context(
    client: &TeamsClient,
    app_id: &str,
    thread: &str,
    team_thread: &str,
) -> Result<serde_json::Value> {
    let user = HostUser {
        tid: client.tenant_id().unwrap_or_default(),
        oid: client.object_id().unwrap_or_default(),
        upn: client.user_principal_name().unwrap_or_default(),
        mri: client.self_mri().unwrap_or_default(),
    };
    let manifest = facts(client, app_id)
        .await
        .map(|f| f.manifest_version)
        .unwrap_or_default();
    let is_channel = thread.ends_with("@thread.tacv2") || thread.ends_with("@thread.skype");
    let (mut channel, mut team, mut members) =
        (serde_json::Value::Null, serde_json::Value::Null, Vec::new());
    let team_id = if team_thread.is_empty() {
        thread
    } else {
        team_thread
    };
    if is_channel {
        channel = super::tab_add::thread_properties(client, thread)
            .await
            .unwrap_or_default();
        let url = format!(
            "{}/v1/threads/{}?view=msnp24Equivalent",
            client.chat_service_url(),
            super::tabs::encode_uri_component(team_id)
        );
        if let Ok(r) = client.chat_get(&url).await
            && let Ok(v) = r.json::<serde_json::Value>().await
        {
            team = v.get("properties").cloned().unwrap_or_default();
            members = v
                .get("members")
                .and_then(|m| m.as_array())
                .cloned()
                .unwrap_or_default();
        }
    }
    let chat = if !is_channel && !thread.is_empty() {
        thread
    } else {
        ""
    };
    // Chats and personal apps carry the tenant's SharePoint host.
    let site = if is_channel {
        String::new()
    } else {
        tenant_site_domain(client).await
    };
    Ok(context_from(
        app_id,
        &manifest,
        &user,
        chat,
        &site,
        if is_channel { thread } else { "" },
        &channel,
        if is_channel { team_id } else { "" },
        &team,
        &members,
    ))
}

/// The meeting's own whiteboard, which Teams keeps for the meeting so
/// everyone opens the same board (captured 2026-11-16 in a "Meeting with
/// OST Test 1" chat): `GET {mt}/beta/meetings/fluidboard?threadId=…
/// &messageId=0&organizerId=8:orgid:{organizer}&tenantId=…&meetingTitle=…`
/// answers `{url, shareUrl}`, the board's Whiteboard address (with its
/// `encodedShareLink` once there is a board).
pub async fn meeting_board(
    client: &TeamsClient,
    thread: &str,
    message: &str,
    organizer_oid: &str,
    title: &str,
) -> Result<String> {
    let (base, token) = super::tabs::middle_tier(client).await?;
    let q = board_query(client, thread, message, organizer_oid);
    let v: serde_json::Value = client
        .http()
        .get(format!(
            "{base}/beta/meetings/fluidboard?{q}&meetingTitle={}",
            super::tabs::encode_uri_component(title)
        ))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let url = v.get("url").and_then(|u| u.as_str()).unwrap_or_default();
    anyhow::ensure!(
        url.starts_with("https://"),
        "No whiteboard url for this meeting"
    );
    Ok(url.to_string())
}

/// The meeting's annotation board (Teams' Annotate; 326418
/// `getAnnotationUrl`): `GET {mt}/beta/meetings/annotation?threadId=…
/// &organizerId=…&tenantId=…&meetingTitle=…` (no messageId) answers
/// `{url, shareUrl}`.
pub async fn meeting_annotation_board(
    client: &TeamsClient,
    thread: &str,
    organizer_oid: &str,
    title: &str,
) -> Result<String> {
    let (base, token) = super::tabs::middle_tier(client).await?;
    let e = super::tabs::encode_uri_component;
    let q = format!(
        "threadId={}&organizerId={}&tenantId={}&meetingTitle={}",
        e(thread),
        e(&crate::identity::user_mri(organizer_oid)),
        e(&client.tenant_id().unwrap_or_default()),
        e(title)
    );
    let v: serde_json::Value = client
        .http()
        .get(format!("{base}/beta/meetings/annotation?{q}"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let url = v.get("url").and_then(|u| u.as_str()).unwrap_or_default();
    anyhow::ensure!(
        url.starts_with("https://"),
        "No annotation board for this meeting"
    );
    Ok(url.to_string())
}

/// Keep the meeting's annotation board as Teams does once Whiteboard
/// reports it (326418 `postAnnotationWhiteboard`): `POST {mt}/beta/
/// meetings/annotation?threadId=…&messageId=…&organizerId=…&tenantId=…`,
/// the address (without its proof token) as a JSON string.
pub async fn save_meeting_annotation_board(
    client: &TeamsClient,
    thread: &str,
    organizer_oid: &str,
    url: &str,
) -> Result<()> {
    let url = board_url_to_save(url).context("Not a whiteboard address")?;
    let (base, token) = super::tabs::middle_tier(client).await?;
    client
        .http()
        .post(format!(
            "{base}/beta/meetings/annotation?{}",
            board_query(client, thread, "0", organizer_oid)
        ))
        .bearer_auth(&token)
        .json(&url)
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}

/// A shared board's address in the meeting stage, as Teams' whiteboard
/// renderer loads it (measured 2026-11-18, Teams presenting Whiteboard in
/// a Meet now): the session's address (`meeting?embed=1&meetingTitle=…
/// &initiatorId=…&initiatorTimestamp=…`, `meetingType`, `meetingTenantId`
/// from 89637 `Tm`), then correlationId, culture, enableReactApp,
/// isInitiator, isEduUser, meetingId, teamsEnvV2, client, userRole,
/// teamsCallId, meetingTenantId, isMeetingRecurring, isEU, userId,
/// userTenantId, isNAAEnabled. `extra` adds Annotate's parameters
/// (screenSharer, sharedScreenWidth…).
#[allow(clippy::too_many_arguments)]
pub fn shared_board_frame_url(
    session_url: &str,
    correlation: &str,
    initiator: bool,
    meeting_id: &str,
    call_id: &str,
    user: &str,
    tenant: &str,
    extra: &[(&str, String)],
) -> Option<String> {
    // Only Whiteboard's own pages: the stage frames it as Microsoft's
    // Whiteboard app, which Teams' host trusts.
    if !stage_frame_allowed("whiteboard", session_url) {
        return None;
    }
    let mut u = url::Url::parse(session_url).ok()?;
    {
        let mut q = u.query_pairs_mut();
        for (k, v) in extra {
            q.append_pair(k, v);
        }
        q.append_pair("correlationId", correlation)
            .append_pair("culture", "en-us")
            .append_pair("enableReactApp", "1")
            .append_pair("isInitiator", if initiator { "1" } else { "0" })
            .append_pair("isEduUser", "0")
            .append_pair("meetingId", meeting_id)
            .append_pair("teamsEnvV2", "prod")
            .append_pair("client", "TeamsModern")
            .append_pair("userRole", "Member")
            .append_pair("teamsCallId", call_id)
            .append_pair("meetingTenantId", tenant)
            .append_pair("isMeetingRecurring", "false")
            .append_pair("isEU", "false")
            .append_pair("userId", user)
            .append_pair("userTenantId", tenant)
            .append_pair("isNAAEnabled", "true");
    }
    Some(u.to_string())
}

/// A meeting's coordinates: its thread and post ("0" for a meeting chat; a
/// channel meeting's post id).
fn board_query(client: &TeamsClient, thread: &str, message: &str, organizer_oid: &str) -> String {
    let e = super::tabs::encode_uri_component;
    let message = if !message.is_empty() && message.bytes().all(|b| b.is_ascii_digit()) {
        message
    } else {
        "0"
    };
    format!(
        "threadId={}&messageId={}&organizerId={}&tenantId={}",
        e(thread),
        message,
        e(&crate::identity::user_mri(organizer_oid)),
        e(&client.tenant_id().unwrap_or_default())
    )
}

/// Whether the meeting stage may frame `url` for a content-sharing session
/// of `kind`: the stage hosts it under the app id of Microsoft's own app
/// for it (Whiteboard for a board or an annotation, Excel for Excel Live),
/// which the app host trusts as Microsoft's, so only that service's own
/// pages: https on the default port, no user info, and Whiteboard's hosts
/// or Office's (`*.officeapps.live.com`, where Excel Live's page is). A
/// session's address comes from whoever started it; any other address
/// isn't framed.
pub fn stage_frame_allowed(kind: &str, url: &str) -> bool {
    // QML hands the address on as a QUrl, which reads a backslash, spaces
    // or control characters differently from this parser: refused, so both
    // see the same host.
    let url = url.trim();
    if url
        .chars()
        .any(|c| c == '\\' || c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    if u.scheme() != "https"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
    {
        return false;
    }
    let Some(url::Host::Domain(host)) = u.host() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    match kind {
        "whiteboard" | "annotation" => {
            host == "app.whiteboard.microsoft.com"
                || host == "whiteboard.cloud.microsoft"
                || host.ends_with(".whiteboard.microsoft.com")
        }
        "extensible_app" => host.ends_with(".officeapps.live.com"),
        _ => false,
    }
}

/// Whether a page of the app at `origin` may read what its user's
/// account holds through the app host (the teams they're in, a chat's
/// members): the app's own pages only, the ones that may have its token
/// ([`sso_origin_allowed`]), never another site the app's frame shows (a
/// page it navigated to, or one a meeting's content session named).
pub fn page_may_read_account(
    origin: &str,
    f: &AppFacts,
    sites: &HostSites,
    launch: &[String],
) -> bool {
    sso_origin_allowed(origin, f, sites, launch)
}

/// Whether origins an app added with `manageNAATrustedOrigins` count as
/// trusted for its NAA requests: Microsoft's own apps that Teams offers
/// deeply nested NAA to ([`deep_naa`], Teams' canParentManageNAATrustedOrigins
/// and isRestrictedToMicrosoftOwnedApps), and only when the app says so.
pub fn naa_added_origin_trusted(app_id: &str, f: &AppFacts, added: bool) -> bool {
    added && f.microsoft_owned && deep_naa(app_id)
}

/// A board address as Teams keeps it for the meeting: what Whiteboard
/// sent in `changeWhiteboardUrl`, without its `proofToken` (a credential;
/// Teams' saved address has none).
pub fn board_url_to_save(url: &str) -> Option<String> {
    if !stage_frame_allowed("whiteboard", url) {
        return None;
    }
    let mut u = url::Url::parse(url).ok()?;
    // The other parameters exactly as sent.
    let kept: Vec<&str> = u
        .query()
        .unwrap_or_default()
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("proofToken=") && *p != "proofToken")
        .collect();
    let query = kept.join("&");
    u.set_query(if query.is_empty() { None } else { Some(&query) });
    Some(u.to_string())
}

/// Keep the meeting's board, as Teams does when Whiteboard reports it
/// (`changeWhiteboardUrl`): `POST {mt}/beta/meetings/v2/whiteboard?
/// threadId=…&messageId=0&organizerId=…&tenantId=…` with the address as a
/// JSON string; answered `{"success": true}`.
pub async fn save_meeting_board(
    client: &TeamsClient,
    thread: &str,
    message: &str,
    organizer_oid: &str,
    url: &str,
) -> Result<()> {
    let url = board_url_to_save(url).context("Not a whiteboard address")?;
    let (base, token) = super::tabs::middle_tier(client).await?;
    client
        .http()
        .post(format!(
            "{base}/beta/meetings/v2/whiteboard?{}",
            board_query(client, thread, message, organizer_oid)
        ))
        .bearer_auth(&token)
        .json(&url)
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}

/// Teams' parameters on a meeting board's address in the meeting chat's
/// Whiteboard tab (measured): the stored address, then tabStartTime,
/// correlationId, culture, enableReactApp, isInitiator, isEduUser,
/// meetingId, teamsEnvV2, client, userRole, isEU, userId, userTenantId,
/// isNAAEnabled.
#[allow(clippy::too_many_arguments)]
pub fn board_frame_url(
    stored: &str,
    tab_start: i64,
    correlation: &str,
    initiator: bool,
    meeting_id: &str,
    user: &str,
    tenant: &str,
) -> Option<String> {
    let mut u = url::Url::parse(stored)
        .ok()
        .filter(|u| u.scheme() == "https")?;
    u.query_pairs_mut()
        .append_pair("tabStartTime", &tab_start.to_string())
        .append_pair("correlationId", correlation)
        .append_pair("culture", "en-us")
        .append_pair("enableReactApp", "1")
        .append_pair("isInitiator", if initiator { "1" } else { "0" })
        .append_pair("isEduUser", "0")
        .append_pair("meetingId", meeting_id)
        .append_pair("teamsEnvV2", "prod")
        .append_pair("client", "TeamsModern")
        .append_pair("userRole", "Member")
        .append_pair("isEU", "false")
        .append_pair("userId", user)
        .append_pair("userTenantId", tenant)
        .append_pair("isNAAEnabled", "true");
    Some(u.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_teams_only_for_full_trust_or_microsoft_apps() {
        assert!(!joined_teams_allowed(&AppFacts::default()));
        assert!(joined_teams_allowed(&AppFacts {
            full_trust: true,
            ..Default::default()
        }));
        assert!(joined_teams_allowed(&AppFacts {
            microsoft_owned: true,
            ..Default::default()
        }));
    }

    #[test]
    fn nested_frames_get_tokens_only_when_trusted() {
        let third_party = AppFacts::default();
        let microsoft = AppFacts {
            microsoft_owned: true,
            ..Default::default()
        };
        // The app's own frame: as before (the broker's other checks).
        assert!(nested_naa_tokens_allowed(
            "https://evil.example",
            &third_party,
            false,
            false
        ));
        // A trusted nested frame.
        assert!(nested_naa_tokens_allowed(
            "https://app.example",
            &third_party,
            true,
            true
        ));
        // An untrusted one: refused (H-01), in any app.
        assert!(!nested_naa_tokens_allowed(
            "https://evil.example",
            &third_party,
            false,
            true
        ));
        assert!(!nested_naa_tokens_allowed(
            "https://evil.example",
            &microsoft,
            false,
            true
        ));
        // Office add-ins in a Microsoft app (measured in Teams' Notes tab).
        assert!(nested_naa_tokens_allowed(
            "https://fa000000128.resources.office.net",
            &microsoft,
            false,
            true
        ));
        assert!(!nested_naa_tokens_allowed(
            "https://fa000000128.resources.office.net",
            &third_party,
            false,
            true
        ));
    }

    #[test]
    fn odsp_tokens_only_for_the_tenant_and_the_pane_services() {
        let tenant = [
            "x-my.sharepoint.com".to_string(),
            "x.sharepoint.com".to_string(),
        ];
        let r = |kind: &str, resource: &str| odsp_token_resource(kind, resource, &tenant);
        assert_eq!(
            r("SharePoint", "https://x-my.sharepoint.com/personal/a").unwrap(),
            "https://x-my.sharepoint.com"
        );
        assert_eq!(
            r("SharePoint", "https://X.sharepoint.com/sites/team").unwrap(),
            "https://x.sharepoint.com"
        );
        assert_eq!(r("MSGraph", "").unwrap(), "https://graph.microsoft.com");
        assert_eq!(
            r("msSubstrate", "").unwrap(),
            "https://substrate.office.com"
        );
        // The services the pane names by type, also as a resource.
        assert_eq!(
            r("MSGraph", "https://graph.microsoft.com").unwrap(),
            "https://graph.microsoft.com"
        );
        assert!(r("SharePoint", "https://evil.example/x").is_err());
        assert!(r("SharePoint", "http://x.sharepoint.com").is_err());
        assert!(r("Other", "").is_err());
        // Another tenant's site, or any other Microsoft service, is not
        // the pane's (H-08.e).
        for other in [
            "https://other.sharepoint.com",
            "https://other-my.sharepoint.com/personal/a",
            "https://outlook.office.com",
            "https://login.microsoftonline.com",
            "https://teams.cloud.microsoft",
            "https://x.sharepoint.com.evil.example",
            "https://x.sharepoint.com:444",
            "https://user@x.sharepoint.com",
        ] {
            assert!(r("SharePoint", other).is_err(), "{other}");
        }
        assert_eq!(
            tenant_sharepoint_hosts("X.sharepoint.com"),
            ["x.sharepoint.com", "x-my.sharepoint.com"]
        );
        assert!(tenant_sharepoint_hosts("").is_empty());
        assert!(tenant_sharepoint_hosts("x.example.com").is_empty());
        // Without the tenant's hosts no site is anyone's.
        assert!(odsp_token_resource("SharePoint", "https://x.sharepoint.com", &[]).is_err());
        assert!(
            odsp_token_resource("SharePoint", "https://x.sharepoint.com", &[String::new()])
                .is_err()
        );
    }

    #[test]
    fn deep_naa_follows_teams_allow_list() {
        let list = serde_json::json!([
            "0d820ecd-def2-4297-adad-78056cde7c78",
            "683F3525-D193-4A67-8D91-22093BEAB1CA"
        ]);
        assert_eq!(
            deep_naa_in(&list, "0d820ecd-def2-4297-adad-78056cde7c78"),
            Some(true)
        );
        assert_eq!(
            deep_naa_in(&list, "683f3525-d193-4a67-8d91-22093beab1ca"),
            Some(true)
        );
        assert_eq!(
            deep_naa_in(&list, "26bc2873-6023-480c-a11b-76b66605ce8c"),
            Some(false)
        );
        assert_eq!(deep_naa_in(&serde_json::json!("x"), "a"), None);
    }

    #[test]
    fn the_stage_frames_only_the_services_own_pages() {
        for (kind, url) in [
            (
                "whiteboard",
                "https://app.whiteboard.microsoft.com/meeting?embed=1",
            ),
            (
                "annotation",
                "https://whiteboard.cloud.microsoft/me/whiteboards/x?annotation=true",
            ),
            ("whiteboard", "https://eu.whiteboard.microsoft.com/meeting"),
            (
                "extensible_app",
                "https://excel.officeapps.live.com/x/_layouts/xlembed.aspx?src=Teams",
            ),
        ] {
            assert!(stage_frame_allowed(kind, url), "{kind} {url}");
        }
        for (kind, url) in [
            ("whiteboard", "https://evil.example/meeting"),
            (
                "whiteboard",
                "https://app.whiteboard.microsoft.com.evil.example/",
            ),
            ("whiteboard", "http://app.whiteboard.microsoft.com/meeting"),
            (
                "whiteboard",
                "https://x@app.whiteboard.microsoft.com/meeting",
            ),
            (
                "whiteboard",
                "https://app.whiteboard.microsoft.com:8443/meeting",
            ),
            ("whiteboard", "https://excel.officeapps.live.com/x"),
            (
                "extensible_app",
                "https://evil.example/?x=.officeapps.live.com",
            ),
            // Qt's QUrl reads the host after `\@` (and keeps tabs and
            // newlines this parser drops): refused.
            (
                "extensible_app",
                r"https://x.officeapps.live.com\@evil.example/p",
            ),
            ("whiteboard", "https://app.whiteboard.microsoft.com/a\tb"),
            (
                "extensible_app",
                "https://app.whiteboard.microsoft.com/meeting",
            ),
            (
                "extensible_app",
                "https://officeapps.live.com.evil.example/",
            ),
            ("other", "https://app.whiteboard.microsoft.com/meeting"),
        ] {
            assert!(!stage_frame_allowed(kind, url), "{kind} {url}");
        }
        // A viewer's frame address is built only from Whiteboard's pages.
        let frame = |u: &str| shared_board_frame_url(u, "c", false, "m", "call", "u", "t", &[]);
        assert!(frame("https://app.whiteboard.microsoft.com/meeting?embed=1").is_some());
        assert!(frame("https://evil.example/board").is_none());
    }

    #[test]
    fn only_the_apps_own_pages_read_the_account() {
        // Microsoft's Whiteboard (Microsoft-owned): its pages may, a page
        // its frame shows from elsewhere may not.
        let whiteboard = AppFacts {
            microsoft_owned: true,
            valid_domains: vec!["*.whiteboard.microsoft.com".into()],
            ..Default::default()
        };
        let sites = HostSites::default();
        assert!(page_may_read_account(
            "https://app.whiteboard.microsoft.com",
            &whiteboard,
            &sites,
            &[]
        ));
        assert!(!page_may_read_account(
            "https://evil.example",
            &whiteboard,
            &sites,
            &[]
        ));
        assert!(!page_may_read_account("", &whiteboard, &sites, &[]));
    }

    #[test]
    fn added_naa_origins_count_only_for_deeply_nested_microsoft_apps() {
        let microsoft = AppFacts {
            microsoft_owned: true,
            ..Default::default()
        };
        // OneNote (deeply nested NAA, measured) may add origins; Whiteboard
        // (no deeply nested NAA) and third-party apps may not.
        let onenote = "0d820ecd-def2-4297-adad-78056cde7c78";
        let whiteboard = "95de633a-083e-42f5-b444-a4295d8e9314";
        assert!(naa_added_origin_trusted(onenote, &microsoft, true));
        assert!(!naa_added_origin_trusted(onenote, &microsoft, false));
        assert!(!naa_added_origin_trusted(whiteboard, &microsoft, true));
        assert!(!naa_added_origin_trusted(
            onenote,
            &AppFacts::default(),
            true
        ));
    }

    #[test]
    fn meeting_boards_are_kept_as_teams() {
        // Whiteboard's changeWhiteboardUrl carries a proof token; Teams'
        // saved address has none.
        let sent = "https://app.whiteboard.microsoft.com/meeting?embed=1&encodedShareLink=aHR0cA%3D%3D&shareLinkId=ae8a&canEditBoardUsingProofToken=1&proofToken=v1.secret&fluidFileId=c3Bv";
        assert_eq!(
            board_url_to_save(sent).unwrap(),
            "https://app.whiteboard.microsoft.com/meeting?embed=1&encodedShareLink=aHR0cA%3D%3D&shareLinkId=ae8a&canEditBoardUsingProofToken=1&fluidFileId=c3Bv"
        );
        assert!(board_url_to_save("https://evil.example/meeting?x=1").is_none());
        assert!(board_url_to_save("http://app.whiteboard.microsoft.com/meeting").is_none());
        let f = board_frame_url("https://app.whiteboard.microsoft.com/meeting?embed=1&encodedShareLink=aHR0cA%3d%3d&shareLinkId=ae8a&meetingTitle=Meeting%20with%20OST%20Test%201",
            1794843119003, "c", true, "MCMx", "u", "t").unwrap();
        let keys: Vec<String> = url::Url::parse(&f)
            .unwrap()
            .query_pairs()
            .map(|(k, _)| k.into_owned())
            .collect();
        assert_eq!(
            keys,
            [
                "embed",
                "encodedShareLink",
                "shareLinkId",
                "meetingTitle",
                "tabStartTime",
                "correlationId",
                "culture",
                "enableReactApp",
                "isInitiator",
                "isEduUser",
                "meetingId",
                "teamsEnvV2",
                "client",
                "userRole",
                "isEU",
                "userId",
                "userTenantId",
                "isNAAEnabled"
            ]
        );
    }

    #[test]
    fn channel_context_is_teams() {
        let user = HostUser {
            tid: "t".into(),
            oid: "o".into(),
            upn: "u@x".into(),
            mri: "8:orgid:o".into(),
        };
        let channel = serde_json::json!({"topic": "OST test channel 2", "channelDocsFolderRelativeUrl": "/sites/OSTTestTeam/Shared Documents/OST test channel 2", "threadType": "topic"});
        let team = serde_json::json!({"spaceThreadTopic": "OST Test Team", "groupId": "g", "sharepointSiteUrl": "https://scnetsolutions.sharepoint.com/sites/OSTTestTeam"});
        let members = vec![serde_json::json!({"id": "8:orgid:o", "role": "Admin"})];
        let c = context_from(
            "0d820ecd-def2-4297-adad-78056cde7c78",
            "devPreview",
            &user,
            "",
            "",
            "19:c@thread.tacv2",
            &channel,
            "19:t@thread.tacv2",
            &team,
            &members,
        );
        assert_eq!(c["channelName"], "OST test channel 2");
        assert_eq!(
            c["channelRelativeUrl"],
            "/sites/OSTTestTeam/Shared Documents/OST test channel 2"
        );
        assert_eq!(c["channelType"], "Regular");
        assert_eq!(c["teamId"], "19:t@thread.tacv2");
        assert_eq!(c["teamSiteDomain"], "scnetsolutions.sharepoint.com");
        assert_eq!(c["teamSitePath"], "/sites/OSTTestTeam");
        assert_eq!(c["userTeamRole"], 0);
        assert_eq!(c["hostName"], "TeamsModern");
        assert_eq!(c["upn"], "u@x");
        let chat = context_from(
            "683f3525-d193-4a67-8d91-22093beab1ca",
            "1.25",
            &user,
            "19:a_b@unq.gbl.spaces",
            "x.sharepoint.com",
            "",
            &serde_json::Value::Null,
            "",
            &serde_json::Value::Null,
            &[],
        );
        assert_eq!(chat["channelId"], "");
        assert_eq!(chat["chatId"], "19:a_b@unq.gbl.spaces");
        // Teams' meetingId for a chat: base64 of "0#<chat>#0".
        assert_eq!(chat["meetingId"], "MCMxOTphX2JAdW5xLmdibC5zcGFjZXMjMA==");
        assert_eq!(chat["teamSiteDomain"], "x.sharepoint.com");
        assert_eq!(chat["manifestVersion"], "1.25");
        assert_eq!(chat["tid"], "t");
    }

    #[test]
    fn personal_apps_open_as_teams() {
        let d = serde_json::json!({
            "isFullScreen": true,
            "staticTabs": [
                {"entityId": "conversations", "scopes": ["personal"]},
                {"entityId": "shifts", "name": "Shifts", "contentUrl": "https://flw.teams.microsoft.com/shifts-web-app?ui-culture={locale}&tid={tid}", "scopes": ["personal"]},
                {"entityId": "about", "contentUrl": "https://example.com/about", "scopes": ["team"]}
            ]
        });
        let f = facts_from(&d);
        assert!(f.full_screen);
        assert_eq!(personal_tab(&f, "").unwrap().entity_id, "shifts");
        assert_eq!(personal_tab(&f, "about").unwrap().entity_id, "shifts");
        assert!(personal_tab(&facts_from(&serde_json::json!({})), "").is_none());
        let user = HostUser {
            tid: "t".into(),
            oid: "o".into(),
            upn: "u@x".into(),
            mri: "8:orgid:o".into(),
        };
        let c = context_from(
            "95de633a-083e-42f5-b444-a4295d8e9314",
            "1.25",
            &user,
            "",
            "x.sharepoint.com",
            "",
            &serde_json::Value::Null,
            "",
            &serde_json::Value::Null,
            &[],
        );
        assert_eq!(c["teamSiteDomain"], "x.sharepoint.com");
        assert_eq!(c["chatId"], "");
        assert_eq!(c["channelId"], "");
        assert!(
            c.get("defaultOneNoteSectionId").is_none(),
            "Teams gives Copilot no OneNote section"
        );
        assert_eq!(
            my_site_from("https://x-my.sharepoint.com/personal/u_x_com/Documents"),
            Some(("x-my.sharepoint.com".into(), "/personal/u_x_com".into()))
        );
    }

    #[test]
    fn joined_teams_and_share_to_outlook_as_teams() {
        let t = super::super::teams::ListTeam {
            id: "g".into(),
            thread_id: "19:t@thread.tacv2".into(),
            name: "OST Test Team".into(),
            role: "admin".into(),
            ..Default::default()
        };
        let v = joined_teams_from(&[t]);
        assert_eq!(v["userJoinedTeams"][0]["teamId"], "19:t@thread.tacv2");
        assert_eq!(v["userJoinedTeams"][0]["groupId"], "g");
        assert_eq!(v["userJoinedTeams"][0]["userTeamRole"], 0);
        assert_eq!(
            share_to_outlook_compose_url("AAMk=", "en-us"),
            "https://outlook.office.com/mail/opxdeeplink/compose/AAMk%3D?isAnonymous=true&opxAuth=true&hostApp=teams&useOwaTheme=true&culture=en-us"
        );
    }

    #[test]
    fn script_values_cannot_break_out_of_the_script() {
        let evil =
            "https://x.example/?a=</script><script>alert(1)</script><!--\"'\n\r\u{2028}\u{2029}&\\";
        let v = serde_json::json!({ "url": evil, "domains": [evil] });
        let js = script_json(&v);
        for bad in ["<", ">", "\n", "\r", "\u{2028}", "\u{2029}", "&"] {
            assert!(!js.contains(bad), "{bad:?} left unescaped");
        }
        // Every quote is escaped: the string literal can't end early.
        let lit = script_json(&serde_json::json!(evil));
        assert!(lit.starts_with('"') && lit.ends_with('"'));
        assert!(
            !lit[1..lit.len() - 1]
                .replace("\\\\", "")
                .replace("\\\"", "")
                .contains('"'),
            "a quote ends the literal early"
        );
        // It is still the same value to a JavaScript (and JSON) parser.
        let back: serde_json::Value = serde_json::from_str(&js).unwrap();
        assert_eq!(back, v);
        // Inside the page it stays one script element.
        let page = format!("<script>const v = {js};</script>");
        assert_eq!(page.matches("</script>").count(), 1);
        assert_eq!(page.matches("<script>").count(), 1);
    }

    #[test]
    fn valid_domains_match_as_teams() {
        let d = vec![
            "*.officeapps.live.com".to_string(),
            "www.microsoft365.com".to_string(),
            "*.resources.office.net".to_string(),
        ];
        assert!(origin_valid_for_app("https://www.microsoft365.com", &d));
        assert!(origin_valid_for_app(
            "https://oauth.officeapps.live.com",
            &d
        ));
        assert!(origin_valid_for_app(
            "https://fa000000128.resources.office.net",
            &d
        ));
        // One label per `*`, https only, no look-alikes.
        assert!(!origin_valid_for_app("https://a.b.officeapps.live.com", &d));
        assert!(!origin_valid_for_app("http://www.microsoft365.com", &d));
        // Device permissions follow the same rule.
        let f = AppFacts {
            valid_domains: d.clone(),
            ..Default::default()
        };
        assert!(device_origin_allowed("https://www.microsoft365.com", &f));
        assert!(!device_origin_allowed("http://www.microsoft365.com", &f));
        assert!(!device_origin_allowed("https://evil.example", &f));
        assert!(!device_origin_allowed(
            "https://www.microsoft365.com.evil.example",
            &f
        ));
        assert!(!device_origin_allowed("", &f));
        assert!(!device_origin_allowed("null", &f));
        // A third-party app's page can't borrow Microsoft's hosts.
        assert!(!device_origin_allowed("https://teams.microsoft.com", &f));
        let ms = AppFacts {
            microsoft_owned: true,
            ..f.clone()
        };
        assert!(device_origin_allowed("https://tasks.office.com", &ms));
        assert!(!device_origin_allowed("https://evil.example", &ms));
        assert!(!origin_valid_for_app(
            "https://www.microsoft365.com.evil.example",
            &d
        ));
        assert!(!origin_valid_for_app("https://wwwxmicrosoft365.com", &d));
        assert!(!origin_valid_for_app("not a url", &d));
    }

    #[test]
    fn facts_collect_domains_and_web_app() {
        let d = serde_json::json!({
            "validDomains": ["*.onenote.com", "www.microsoft365.com"],
            "galleryTabs": [{"configurationUrl": "https://www.onenote.com/teams/TabConfigure?x={locale}"}],
            "staticTabs": [{"contentUrl": "https://WWW.MICROSOFT365.COM/launch"}],
            "webApplicationInfo": {"id": "app", "resource": "https://onenote.com"}
        });
        let f = facts_from(&d);
        assert_eq!(
            f.valid_domains,
            vec!["*.onenote.com", "www.microsoft365.com", "www.onenote.com"]
        );
        assert_eq!(f.web_app_id, "app");
        assert_eq!(f.web_app_resource, "https://onenote.com");
        assert!(!f.microsoft_owned);
    }

    #[test]
    fn facts_count_the_connector_page_host() {
        for d in [
            serde_json::json!({"validDomains": ["a.example.com"], "connectors": [{"configurationUrl": "https://hooks.example.net/setup"}]}),
            serde_json::json!({"validDomains": ["a.example.com"], "connector": {"configurationUrl": "https://hooks.example.net/setup"}}),
        ] {
            assert_eq!(
                facts_from(&d).valid_domains,
                vec!["a.example.com", "hooks.example.net"]
            );
        }
    }

    fn sites() -> HostSites {
        HostSites {
            team_site_domain: "contoso.sharepoint.com".into(),
            my_site_domain: "contoso-my.sharepoint.com".into(),
            tid: "tenant-id".into(),
            ..Default::default()
        }
        .with_tenant_host("contoso.sharepoint.com")
    }

    #[test]
    fn placeholder_tab_hosts_are_filled_from_the_context() {
        let d = serde_json::json!({
            "validDomains": ["{teamSiteDomain}"],
            "staticTabs": [{"contentUrl": "https://{mySiteDomain}{mySitePath}/_layouts/15/x.aspx"},
                           {"contentUrl": "https://tasks.office.com/{tid}/Home"}]
        });
        let f = facts_from(&d);
        assert_eq!(
            f.valid_domains,
            vec!["{teamSiteDomain}", "{mySiteDomain}", "tasks.office.com"]
        );
        let s = sites();
        assert!(sso_origin_allowed(
            "https://contoso.sharepoint.com",
            &f,
            &s,
            &[]
        ));
        assert!(sso_origin_allowed(
            "https://contoso-my.sharepoint.com",
            &f,
            &s,
            &[]
        ));
        assert!(sso_origin_allowed("https://tasks.office.com", &f, &s, &[]));
        assert!(!sso_origin_allowed(
            "https://fabrikam.sharepoint.com",
            &f,
            &s,
            &[]
        ));
        // Without a site in the context its placeholder matches nothing.
        assert!(!sso_origin_allowed(
            "https://contoso.sharepoint.com",
            &f,
            &HostSites::default(),
            &[]
        ));
    }

    #[test]
    fn tokens_only_for_the_apps_own_pages() {
        let f = AppFacts {
            valid_domains: vec!["app.contoso.com".into(), "*.contoso.net".into()],
            ..Default::default()
        };
        let s = sites();
        assert!(sso_origin_allowed("https://app.contoso.com", &f, &s, &[]));
        assert!(sso_origin_allowed("https://eu.contoso.net", &f, &s, &[]));
        // A site the frame navigated to, a look-alike, http, an opaque origin.
        for o in [
            "https://evil.example",
            "https://app.contoso.com.evil.example",
            "https://a.b.contoso.net",
            "http://app.contoso.com",
            "null",
            "",
        ] {
            assert!(!sso_origin_allowed(o, &f, &s, &[]), "{o}");
        }
        // A Microsoft-owned launch's own domains count.
        assert!(sso_origin_allowed(
            "https://make.powerautomate.com",
            &f,
            &s,
            &["make.powerautomate.com".into()]
        ));
    }

    #[test]
    fn resources_belong_to_the_asking_page() {
        assert!(resource_matches_origin(
            "api://app.contoso.com/1234-abcd",
            "https://app.contoso.com"
        ));
        assert!(resource_matches_origin(
            "https://app.contoso.com",
            "https://app.contoso.com"
        ));
        assert!(resource_matches_origin(
            "https://APP.contoso.com/x",
            "https://app.contoso.com"
        ));
        assert!(!resource_matches_origin(
            "api://app.contoso.com.evil.example/x",
            "https://app.contoso.com"
        ));
        assert!(!resource_matches_origin(
            "api://app.contoso.com/x",
            "https://evil.example"
        ));
        assert!(!resource_matches_origin(
            "https://graph.microsoft.com",
            "https://app.contoso.com"
        ));
        assert!(!resource_matches_origin("", "https://app.contoso.com"));
    }

    #[test]
    fn sso_resource_for_an_app_is_its_own() {
        let f = AppFacts {
            web_app_resource: "api://app.contoso.com/1234".into(),
            ..Default::default()
        };
        let s = sites();
        let asked = serde_json::json!(["https://graph.microsoft.com"]);
        // What the app asks for doesn't matter: its manifest's resource.
        assert_eq!(
            sso_resource(&f, "https://app.contoso.com", &s, Some(&asked), None).unwrap(),
            "api://app.contoso.com/1234"
        );
        // Not for another site in the frame.
        assert!(sso_resource(&f, "https://evil.example", &s, Some(&asked), None).is_err());
        // SharePoint's api:// form for its own site.
        let sp = AppFacts {
            web_app_resource: "https://{teamSiteDomain}".into(),
            ..Default::default()
        };
        let api = serde_json::json!(["api://{teamSiteDomain}"]);
        assert_eq!(
            sso_resource(&sp, "https://contoso.sharepoint.com", &s, Some(&api), None).unwrap(),
            "api://contoso.sharepoint.com"
        );
        assert_eq!(
            sso_resource(&sp, "https://contoso.sharepoint.com", &s, None, None).unwrap(),
            "https://contoso.sharepoint.com"
        );
        // Unfilled (no team site): nothing.
        assert!(
            sso_resource(
                &sp,
                "https://contoso.sharepoint.com",
                &HostSites::default(),
                None,
                None
            )
            .is_err()
        );
        assert!(
            sso_resource(
                &AppFacts::default(),
                "https://app.contoso.com",
                &s,
                None,
                None
            )
            .is_err()
        );
    }

    #[test]
    fn full_trust_resources_are_limited() {
        let f = AppFacts {
            full_trust: true,
            microsoft_owned: true,
            ..Default::default()
        };
        let s = sites();
        let ask = |r: &[&str]| serde_json::json!(r);
        let o = "https://outlook.office.com";
        // Without Teams' own list for the app: OST's list.
        for r in [
            "https://outlook.office.com/",
            "https://substrate.office.com/search",
            "https://contoso.sharepoint.com",
            "api://contoso-my.sharepoint.com",
        ] {
            assert_eq!(
                sso_resource(&f, o, &s, Some(&ask(&[r])), None).unwrap(),
                r,
                "{r}"
            );
        }
        for r in [
            "https://management.azure.com",
            "https://vault.azure.net",
            "https://fabrikam.sharepoint.com",
            "https://evil.example",
            "api://evil.example/x",
        ] {
            assert!(
                sso_resource(&f, o, &s, Some(&ask(&[r])), None).is_err(),
                "{r}"
            );
        }
        // Every asked resource must be listed.
        assert!(
            sso_resource(
                &f,
                o,
                &s,
                Some(&ask(&[
                    "https://outlook.office.com",
                    "https://management.azure.com"
                ])),
                None
            )
            .is_err()
        );
        // Teams' list for the app (ECS restrictedFullTrustOverrides).
        let list = serde_json::json!([{ "appId": "OTHER", "resources": [] }, { "appId": "app-1", "resources": [
            { "requireOriginMatch": false, "resource": "https://{sharePointDomains}" },
            { "requireOriginMatch": false, "resource": "https://{tid}/{sharePointDomains}" },
            { "requireOriginMatch": true, "resource": "https://securebroker.sharepointonline.com" }
        ] }]);
        assert!(full_trust_override_in(&list, "app-2").is_none());
        let over = full_trust_override_in(&list, "APP-1").unwrap();
        assert_eq!(over.len(), 3);
        let r =
            |res: &str, origin: &str| sso_resource(&f, origin, &s, Some(&ask(&[res])), Some(&over));
        assert!(r("https://contoso.sharepoint.com", o).is_ok());
        assert!(r("https://tenant-id/contoso-my.sharepoint.com", o).is_ok());
        // Graph isn't on this app's list.
        assert!(r("https://graph.microsoft.com", o).is_err());
        // requireOriginMatch: only for a page on that host.
        assert!(r("https://securebroker.sharepointonline.com", o).is_err());
        assert!(
            r(
                "https://securebroker.sharepointonline.com",
                "https://securebroker.sharepointonline.com"
            )
            .is_ok()
        );
        // No resource asked: the app's own (none here).
        assert!(sso_resource(&f, o, &s, None, Some(&over)).is_err());
    }
}

#[cfg(test)]
#[path = "app_host_net_tests.rs"]
mod net_tests;
