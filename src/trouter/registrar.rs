// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Trouter registrar — registers our endpoint with the Teams notification service

use anyhow::{Context, Result};

/// Registration entry: appId, templateKey, path suffix, context
struct RegEntry {
    app_id: &'static str,
    template_key: &'static str,
    path_suffix: &'static str,
    context: &'static str,
}

const REGISTRATIONS: &[RegEntry] = &[
    RegEntry {
        // Business-tenant CDL registration (template 2.1, empty
        // transport context). Was 2.6 + transport context "TFL" (the
        // consumer "Teams for Life" product context, and in the wrong
        // field): registrations succeeded but no chat-service messaging
        // push ever reached the socket.
        app_id: "TeamsCDLWebWorker",
        template_key: "TeamsCDLWebWorker_2.1",
        path_suffix: "",
        context: "",
    },
    RegEntry {
        app_id: "SkypeSpacesWeb",
        template_key: "SkypeSpacesWeb_2.4",
        path_suffix: "SkypeSpacesWeb",
        context: "",
    },
    RegEntry {
        app_id: "NextGenCalling",
        template_key: "DesktopNgc_2.5:SkypeNgc",
        path_suffix: "NGCallManagerWin",
        context: "",
    },
];

/// Register our trouter endpoint with the Teams registrar service.
///
/// Performs three separate registrations (TeamsCDLWebWorker, SkypeSpacesWeb,
/// NextGenCalling) as the real Teams client does.
pub async fn register(
    http: &reqwest::Client,
    skype_token: &str,
    registrar_url: &str,
    trouter_surl: &str,
) -> Result<()> {
    register_with_endpoint(http, skype_token, registrar_url, trouter_surl, None).await
}

/// Like [`register`], but the CDL (chat) registration's
/// `registrationId` is the socket's endpoint id (`epid`), as the Teams
/// clients do; other apps keep a random id.
pub async fn register_with_endpoint(
    http: &reqwest::Client,
    skype_token: &str,
    registrar_url: &str,
    trouter_surl: &str,
    epid: Option<&str>,
) -> Result<()> {
    register_all(http, skype_token, registrar_url, trouter_surl, epid, None).await
}

/// This process's calling registration id: Teams' calling endpoint id,
/// which is also its Better Together endpoint id.
/// It is kept across runs (the profile's `calling-endpoint-id`), as Teams
/// keeps its own: paired phones know the PC by it.
pub fn calling_registration_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        // A second client of the same profile on one machine (the emulated
        // phone) names its own.
        calling_id_from(
            std::env::var("OST_CALLING_ENDPOINT_ID").ok(),
            calling_id_path(),
        )
    })
}

/// Where the calling registration id is kept: the profile's
/// `calling-endpoint-id`.
fn calling_id_path() -> Option<std::path::PathBuf> {
    // Tests never read or write the user's profile (the desktop's tests
    // either, while one has signed its thread in).
    if cfg!(test) {
        return None;
    }
    #[cfg(feature = "test-support")]
    if crate::config::test_config::isolated() {
        return None;
    }
    crate::config::Config::config_dir()
        .ok()
        .map(|d| d.join("calling-endpoint-id"))
}

/// [`calling_registration_id`]: the one `env` names, else the one kept at
/// `path`, else a new one, kept there.
fn calling_id_from(env: Option<String>, path: Option<std::path::PathBuf>) -> String {
    if let Some(id) = env.filter(|s| uuid::Uuid::parse_str(s).is_ok()) {
        return id;
    }
    if let Some(id) = path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| uuid::Uuid::parse_str(s).is_ok())
    {
        return id;
    }
    let id = uuid::Uuid::new_v4().to_string();
    if let Some(p) = path {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::private_fs::write_private(&p, id.as_bytes());
    }
    id
}

/// The profile files that keep this account's Trouter endpoint: the
/// calling and chat endpoint ids, and (each file named from
/// [`super::v4c::CACHE_FILE`]) the chat socket's saved `v4/c` connection
/// parameters, one per endpoint id.
pub const KEPT_ENDPOINT_FILES: [&str; 2] = ["calling-endpoint-id", "chat-endpoint-id"];

/// Signing out: this account's kept Trouter endpoint leaves the profile
/// (TASK-0823), so a later sign-in here starts with none of it.
pub fn forget_kept_endpoint() {
    super::v4c::forget();
    if let Some(dir) = calling_id_path()
        .as_deref()
        .and_then(std::path::Path::parent)
    {
        forget_kept_endpoint_in(dir);
    }
}

/// [`forget_kept_endpoint`]'s files in the profile folder `dir`.
pub fn forget_kept_endpoint_in(dir: &std::path::Path) {
    for name in KEPT_ENDPOINT_FILES {
        super::v4c::remove(&dir.join(name));
    }
    let prefix = format!("{}-", super::v4c::CACHE_FILE);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            super::v4c::remove(&entry.path());
        }
    }
}

/// This process's messaging Trouter endpoint id (`epid`): the chat socket
/// negotiates with it and its CDL registration is named by it. Kept across
/// runs (the profile's `chat-endpoint-id`), as Teams keeps its endpoint id
/// per install: Trouter stores the notifications for an endpoint that is
/// away (`mstore`) and delivers them when it connects again, so a chat made
/// while OST was closed arrives at the next start (TASK-0707's cold case;
/// Teams desktop 26334 gets its AddMember that way, 2026-12-15). A new id
/// each run lost them. A second client of the same profile on one machine
/// names its own (`OST_CHAT_ENDPOINT_ID`), and a profile copied to another
/// machine makes a new one there: the id is kept with the machine's id.
/// A second instance given only `OST_CALLING_ENDPOINT_ID` (the emulated
/// phone, set by hand) gets a chat id made from that one instead of the
/// kept one, so it can't take the first instance's socket.
pub fn messaging_endpoint_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        messaging_id_from(
            std::env::var("OST_CHAT_ENDPOINT_ID").ok(),
            std::env::var("OST_CALLING_ENDPOINT_ID").ok(),
            calling_id_path().map(|p| p.with_file_name("chat-endpoint-id")),
            &machine_id(),
        )
    })
}

/// A chat endpoint id made from a calling one: the same calling id always
/// gives the same chat id, and never the calling id itself.
fn chat_id_for_calling(calling: &str) -> String {
    let fnv = |salt: &str| {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in salt.bytes().chain(calling.bytes()) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    };
    let (a, b) = (fnv("ost-chat-endpoint/1:"), fnv("ost-chat-endpoint/2:"));
    // A UUID's shape (version 4, RFC 4122 variant), so it reads as one.
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0x0fff,
        ((b >> 48) & 0x3fff) | 0x8000,
        b & 0xffff_ffff_ffff
    )
}

/// This machine's id (systemd's machine-id; the host name where there is
/// none), which the kept messaging endpoint id is tied to.
fn machine_id() -> String {
    ["/etc/machine-id", "/var/lib/dbus/machine-id"]
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok().filter(|h| !h.is_empty()))
        .unwrap_or_default()
}

/// [`messaging_endpoint_id`]: the one `env` names, else one made from the
/// calling id `calling_env` names (a second instance), else the one kept at
/// `path` for this `machine` ("<id>\n<machine>"), else a new one, kept there.
fn messaging_id_from(
    env: Option<String>,
    calling_env: Option<String>,
    path: Option<std::path::PathBuf>,
    machine: &str,
) -> String {
    if let Some(id) = env.filter(|s| uuid::Uuid::parse_str(s).is_ok()) {
        return id;
    }
    if let Some(calling) = calling_env.filter(|s| uuid::Uuid::parse_str(s).is_ok()) {
        return chat_id_for_calling(&calling);
    }
    if let Some(id) = path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| {
            let mut lines = s.lines();
            let id = lines.next()?.trim().to_string();
            let kept_for = lines.next().unwrap_or_default().trim().to_string();
            (kept_for == machine && uuid::Uuid::parse_str(&id).is_ok()).then_some(id)
        })
    {
        return id;
    }
    let id = uuid::Uuid::new_v4().to_string();
    if let Some(p) = path {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::private_fs::write_private(&p, format!("{id}\n{machine}\n").as_bytes());
    }
    id
}

/// Like [`register_with_endpoint`]; with `better_together` the calling
/// (NextGenCalling) registration also carries Teams' Better Together
/// transport, as Teams desktop registers it: a second Trouter transport
/// with context `BetterTogether` at `<base>bettertogether/send` (`base`:
/// the session's `url`, the socket's address for user-token senders), under the
/// calling registration id ([`calling_registration_id`]).
pub async fn register_all(
    http: &reqwest::Client,
    skype_token: &str,
    registrar_url: &str,
    trouter_surl: &str,
    epid: Option<&str>,
    better_together: Option<&str>,
) -> Result<()> {
    // The registrar's address comes from the Trouter session's reply; the
    // Skype token goes only to a Microsoft service address.
    ensure_registrar(registrar_url)?;
    post_all(
        http,
        skype_token,
        registrar_url,
        trouter_surl,
        epid,
        better_together,
    )
    .await
}

/// Where a registration (and its Skype token) may go: a Teams service
/// address, or a host under Microsoft's own `.microsoft` top-level domain
/// (a work account's negotiate names
/// `communications.svc.cloud.microsoft`, checked live 2026-12-03), over
/// https with no credentials in the address.
fn ensure_registrar(registrar_url: &str) -> Result<()> {
    use crate::auth::token_hosts::{Audience, allowed, ensure};
    if allowed(registrar_url, Audience::Teams) || under_microsoft_tld(registrar_url) {
        return Ok(());
    }
    ensure(registrar_url, Audience::Teams).context("Trouter registrar")
}

fn under_microsoft_tld(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url.trim()) else {
        return false;
    };
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    match u.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            d.ends_with(".microsoft") && !d.starts_with('.')
        }
        _ => false,
    }
}

/// [`register_all`]'s registrations, posted in order; the first failure
/// is the result.
async fn post_all(
    http: &reqwest::Client,
    skype_token: &str,
    registrar_url: &str,
    trouter_surl: &str,
    epid: Option<&str>,
    better_together: Option<&str>,
) -> Result<()> {
    let url = registrar_url.trim_end_matches('/').to_string();

    for entry in REGISTRATIONS {
        let calling = entry.app_id == "NextGenCalling";
        let reg_id = match epid {
            Some(e) if entry.app_id == "TeamsCDLWebWorker" && !e.trim().is_empty() => e.to_string(),
            _ if calling && better_together.is_some() => calling_registration_id().to_string(),
            _ => uuid::Uuid::new_v4().to_string(),
        };
        let path = format!("{}{}", trouter_surl, entry.path_suffix);
        let mut transports =
            vec![serde_json::json!({"context": entry.context, "path": path, "ttl": 86400})];
        if calling && let Some(base) = better_together {
            transports.push(serde_json::json!({
                "context": crate::api::better_together::TRANSPORT_CONTEXT,
                "path": crate::api::better_together::trouter_url(base),
                "ttl": 86400
            }));
        }

        let payload = serde_json::json!({
            "clientDescription": {
                "appId": entry.app_id,
                "aesKey": "",
                "languageId": "en-US",
                "platform": "edge",
                "templateKey": entry.template_key,
                "platformUIVersion": "49/1.0.0"
            },
            "registrationId": reg_id,
            "nodeId": "",
            "transports": { "TROUTER": transports }
        });

        tracing::info!(
            "Registering {} at {} (appId={}, templateKey={})",
            if entry.path_suffix.is_empty() {
                "base"
            } else {
                entry.path_suffix
            },
            url,
            entry.app_id,
            entry.template_key,
        );

        let resp = http
            .post(&url)
            .header("X-Skypetoken", skype_token)
            .json(&payload)
            .send()
            .await
            .context("Registrar POST failed")?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!(
                "Registrar {} returned {}: {}",
                entry.app_id,
                status,
                crate::feedback::scrub_secrets(&body)
            );
        }
        tracing::info!("Registrar {} registration succeeded", entry.app_id);
    }

    Ok(())
}

/// Re-register only the CDL (chat) entry under `template_key`
/// with `registrationId` = `epid` (same id → replaces the first one). The
/// Teams clients do this with `TeamsCDLWebWorker_1.9` when the server
/// reports `trouter.message_loss` right after connect.
pub async fn register_cdl(
    http: &reqwest::Client,
    skype_token: &str,
    registrar_url: &str,
    trouter_surl: &str,
    epid: &str,
    template_key: &str,
) -> Result<()> {
    let payload = serde_json::json!({
        "clientDescription": {
            "appId": "TeamsCDLWebWorker",
            "aesKey": "",
            "languageId": "en-US",
            "platform": "edge",
            "templateKey": template_key,
            "platformUIVersion": "49/1.0.0"
        },
        "registrationId": epid,
        "nodeId": "",
        "transports": {"TROUTER": [{"context": "", "path": trouter_surl, "ttl": 86400}]}
    });
    ensure_registrar(registrar_url)?;
    let resp = http
        .post(registrar_url.trim_end_matches('/'))
        .header("X-Skypetoken", skype_token)
        .json(&payload)
        .send()
        .await
        .context("Registrar POST failed")?;
    let status = resp.status();
    if !status.is_success() {
        anyhow::bail!("Registrar CDL {} returned {}", template_key, status);
    }
    tracing::info!("Registrar CDL {} registration succeeded", template_key);
    Ok(())
}

/// Teams free's chat registrar (its web client's `registrarDefaultEndpoint`;
/// a work account's comes from the Trouter negotiate).
pub const PERSONAL_REGISTRAR: &str = "https://edge.skype.com/registrar/prod/v2/registrations";
/// How long a personal account's registrations last, as Teams free's web
/// client asks (re-registered before then).
pub const PERSONAL_TTL_SECS: u64 = 3600;
/// Teams free's web client version, as its registrations name it.
const PERSONAL_UI_VERSION: &str = "1415/26101516645";

/// The two chat registrations Teams free's web client makes for a
/// personal account's socket (captured on teams.live.com 2026-11-27/28;
/// it answers 202): the
/// chat worker under template `TeamsCDLWebWorker_2.7` with product
/// context `TFL` (whose pushes carry personal chats' messages, typing
/// and read receipts), and `<epid>_GG` under `TeamsCDLWebWorker_2.3` with
/// no context.
pub fn personal_registrations(surl: &str, epid: &str) -> Vec<serde_json::Value> {
    let entry =
        |id: String, template: &str, context: &str, language: &str, path: &str, ttl: u64| {
            serde_json::json!({
                "clientDescription": {
                    "appId": "TeamsCDLWebWorker",
                    "aesKey": "",
                    "languageId": language,
                    "platform": "edge",
                    "templateKey": template,
                    "platformUIVersion": PERSONAL_UI_VERSION,
                    "productContext": context
                },
                "registrationId": id,
                "nodeId": "",
                "transports": {"TROUTER": [{"context": "", "path": path, "ttl": ttl}]}
            })
        };
    let with_slash = format!("{}/", surl.trim_end_matches('/'));
    vec![
        entry(
            epid.to_string(),
            "TeamsCDLWebWorker_2.7",
            "TFL",
            "en-US",
            &with_slash,
            PERSONAL_TTL_SECS,
        ),
        // (as the web client sends it: no language, the path without its
        // trailing slash)
        entry(
            format!("{epid}_GG"),
            "TeamsCDLWebWorker_2.3",
            "",
            "",
            surl.trim_end_matches('/'),
            86523,
        ),
    ]
}

/// Register a personal account's Trouter socket for its chat pushes at
/// Teams free's registrar ([`personal_registrations`]), with the headers
/// its web client sends.
pub async fn register_personal(
    http: &reqwest::Client,
    skype_token: &str,
    trouter_surl: &str,
    epid: &str,
) -> Result<()> {
    for payload in personal_registrations(trouter_surl, epid) {
        let template = payload["clientDescription"]["templateKey"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let resp = http
            .post(PERSONAL_REGISTRAR)
            .header("X-Skypetoken", skype_token)
            .header("X-MS-Migration", "True")
            .header("x-ms-test-user", "False")
            .json(&payload)
            .send()
            .await
            .context("Registrar POST failed")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!(
                "Registrar {template} returned {status}: {}",
                crate::feedback::scrub_secrets(&body)
            );
        }
        tracing::info!("Registrar {template} registration succeeded (personal)");
    }
    Ok(())
}

/// The registrations Teams on the web for personal use makes for its
/// calling socket: `SkypeSpacesWeb` with the `TFLSkypeSpacesWeb_2.0`
/// template and transport context `TFL`, under the endpoint id and again
/// under `<id>-gg` (the path without its trailing slash, no language).
pub fn personal_calling_registrations(
    surl: &str,
    registration_id: &str,
    ttl: u64,
) -> Vec<serde_json::Value> {
    let ui = crate::auth::skype::PERSONAL_CLIENT_VERSION;
    vec![
        serde_json::json!({
            "clientDescription": {
                "appId": "SkypeSpacesWeb",
                "aesKey": "",
                "languageId": "en-US",
                "platform": "chrome",
                "templateKey": "TFLSkypeSpacesWeb_2.0",
                "platformUIVersion": ui
            },
            "registrationId": registration_id,
            "nodeId": "",
            "transports": {"TROUTER": [{"context": crate::calling::consumer::APPLICATION_TYPE, "path": surl, "ttl": ttl}]}
        }),
        serde_json::json!({
            "clientDescription": {
                "appId": "SkypeSpacesWeb",
                "templateKey": "TFLSkypeSpacesWeb_2.0",
                "platform": "chrome",
                "platformUIVersion": ui,
                "languageId": "",
                "aesKey": "",
                "productContext": ""
            },
            "registrationId": format!("{registration_id}-gg"),
            "nodeId": "",
            "transports": {"TROUTER": [{
                "context": crate::calling::consumer::APPLICATION_TYPE,
                "path": surl.trim_end_matches('/'),
                "ttl": ttl
            }]}
        }),
    ]
}

/// Teams for personal use's calling registrar (its `registrarServiceUrl`).
pub const PERSONAL_CALLING_REGISTRAR: &str =
    "https://teams.microsoft.com/registrar/prod/v2/registrations";

/// Register a personal account's calling socket as Teams for personal use
/// does ([`personal_calling_registrations`]): incoming calls ring there.
pub async fn register_personal_calling(
    http: &reqwest::Client,
    skype_token: &str,
    trouter_surl: &str,
    registration_id: &str,
) -> Result<()> {
    for payload in personal_calling_registrations(trouter_surl, registration_id, PERSONAL_TTL_SECS)
    {
        let resp = http
            .post(PERSONAL_CALLING_REGISTRAR)
            .header("X-Skypetoken", skype_token)
            .header("X-MS-Migration", "True")
            .json(&payload)
            .send()
            .await
            .context("Registrar POST failed")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!(
                "Registrar TFLSkypeSpacesWeb_2.0 returned {status}: {}",
                crate::feedback::scrub_secrets(&body)
            );
        }
    }
    tracing::info!("Registrar TFLSkypeSpacesWeb_2.0 registration succeeded (personal calling)");
    Ok(())
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn personal_calling_socket_registrations_match_teams_free() {
        let r = personal_calling_registrations(
            "https://pub-ent-x-f.trouter.teams.microsoft.com:3443/v4/f/abc/",
            "id1",
            3600,
        );
        assert_eq!(r.len(), 2);
        assert_eq!(
            r[0]["clientDescription"]["templateKey"],
            "TFLSkypeSpacesWeb_2.0"
        );
        assert_eq!(r[0]["transports"]["TROUTER"][0]["context"], "TFL");
        assert!(
            r[0]["transports"]["TROUTER"][0]["path"]
                .as_str()
                .unwrap()
                .ends_with('/')
        );
        assert_eq!(r[1]["registrationId"], "id1-gg");
        assert!(
            !r[1]["transports"]["TROUTER"][0]["path"]
                .as_str()
                .unwrap()
                .ends_with('/')
        );
    }

    #[test]
    fn a_personal_socket_registers_as_teams_free() {
        let r = personal_registrations("https://pub-csm-x-f.trouter.skype.com:3443/v4/f/A/", "ep");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0]["registrationId"], "ep");
        assert_eq!(
            r[0]["clientDescription"]["templateKey"],
            "TeamsCDLWebWorker_2.7"
        );
        assert_eq!(r[0]["clientDescription"]["productContext"], "TFL");
        assert_eq!(r[0]["transports"]["TROUTER"][0]["ttl"], 3600);
        assert_eq!(
            r[0]["transports"]["TROUTER"][0]["path"],
            "https://pub-csm-x-f.trouter.skype.com:3443/v4/f/A/"
        );
        assert_eq!(r[1]["registrationId"], "ep_GG");
        assert_eq!(
            r[1]["clientDescription"]["templateKey"],
            "TeamsCDLWebWorker_2.3"
        );
        assert_eq!(r[1]["clientDescription"]["productContext"], "");
        assert_eq!(
            r[1]["transports"]["TROUTER"][0]["path"],
            "https://pub-csm-x-f.trouter.skype.com:3443/v4/f/A"
        );
    }

    /// A local HTTP server answering every request with `status`, and how
    /// many requests it has had.
    pub(crate) async fn http_server(
        status: u16,
    ) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::atomic::Ordering;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v2/registrations", listener.local_addr().unwrap());
        let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = hits.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                counter.fetch_add(1, Ordering::SeqCst);
                let mut got = Vec::new();
                let mut buf = vec![0u8; 16 * 1024];
                loop {
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                    let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") else {
                        continue;
                    };
                    let head = String::from_utf8_lossy(&got[..end]).to_ascii_lowercase();
                    let len = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:"))
                        .and_then(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if got.len() >= end + 4 + len {
                        break;
                    }
                }
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
                );
                let _ = s.write_all(reply.as_bytes()).await;
            }
        });
        (url, hits)
    }

    fn client() -> reqwest::Client {
        reqwest::Client::builder().no_proxy().build().unwrap()
    }

    /// A registrar that turns a registration down makes the whole
    /// registration fail (the socket then reconnects), and nothing after
    /// it is posted.
    #[tokio::test]
    async fn a_refused_registration_is_an_error() {
        let (url, hits) = http_server(500).await;
        let err = post_all(
            &client(),
            "tok",
            &url,
            "https://t.example/v4/f/a/",
            Some("ep"),
            None,
        )
        .await
        .unwrap_err();
        assert!(format!("{err:#}").contains("500"), "{err:#}");
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn every_registration_is_posted_when_they_succeed() {
        let (url, hits) = http_server(201).await;
        post_all(
            &client(),
            "tok",
            &url,
            "https://t.example/v4/f/a/",
            Some("ep"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(
            hits.load(std::sync::atomic::Ordering::SeqCst),
            REGISTRATIONS.len()
        );
    }

    /// The registrar's address comes from the session's reply: the Skype
    /// token goes nowhere but a Microsoft service.
    #[tokio::test]
    async fn the_token_goes_only_to_a_microsoft_registrar() {
        let (url, hits) = http_server(201).await;
        let surl = "https://t.example/v4/f/a/";
        assert!(
            register_all(&client(), "tok", &url, surl, Some("ep"), None)
                .await
                .is_err()
        );
        assert!(
            register_cdl(&client(), "tok", &url, surl, "ep", "TeamsCDLWebWorker_1.9")
                .await
                .is_err()
        );
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(
            ensure_registrar("https://teams.microsoft.com/registrar/prod/V2/registrations").is_ok()
        );
        assert!(ensure_registrar("https://prod.registrar.skype.com/v2/registrations").is_ok());
        // A work account's registrar, as the negotiate names it.
        assert!(
            ensure_registrar(
                "https://communications.svc.cloud.microsoft/registrar/prod/V2/registrations"
            )
            .is_ok()
        );
        for bad in [
            "http://communications.svc.cloud.microsoft/registrar/prod/V2/registrations",
            "https://user:pw@communications.svc.cloud.microsoft/registrar",
            "https://communications.svc.cloud.microsoft.evil.example/registrar",
            "https://evilmicrosoft/registrar",
            "https://registrar.example.com/v2/registrations",
            "https://10.0.0.1/v2/registrations",
        ] {
            assert!(ensure_registrar(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
#[path = "registrar_net_tests.rs"]
mod net_tests;
