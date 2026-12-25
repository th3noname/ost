// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Trouter v4 session negotiation

use anyhow::{Context, Result};
use serde::Deserialize;
use serde::de;

pub(crate) fn string_or_u64<'de, D: de::Deserializer<'de>>(
    d: D,
) -> std::result::Result<u64, D::Error> {
    struct Visitor;
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = u64;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("u64 or stringified u64")
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> std::result::Result<u64, E> {
            Ok(v)
        }
        fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<u64, E> {
            v.parse().map_err(E::custom)
        }
    }
    d.deserialize_any(Visitor)
}

#[derive(Debug, Deserialize)]
pub struct ConnectParams {
    pub sr: String,
    pub issuer: String,
    pub sp: String,
    pub se: String,
    pub st: String,
    pub sig: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResponse {
    pub socketio: String,
    pub surl: String,
    pub url: String,
    #[serde(deserialize_with = "string_or_u64")]
    pub ttl: u64,
    pub connectparams: ConnectParams,
    pub ccid: Option<String>,
    #[serde(default)]
    pub registrar_url: Option<String>,
}

impl SessionResponse {
    /// Build URL query string for connectparams (URL-encoded).
    fn connectparams_query(&self) -> String {
        let cp = &self.connectparams;
        let e = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
        format!(
            "sr={}&issuer={}&sp={}&se={}&st={}&sig={}",
            e(&cp.sr),
            e(&cp.issuer),
            e(&cp.sp),
            e(&cp.se),
            e(&cp.st),
            e(&cp.sig),
        )
    }

    /// Build the socket.io session URL for GET (step 1: obtain session ID).
    pub fn session_url(&self, epid: &str) -> String {
        let host = self.socketio.trim_end_matches('/');
        let cp_query = self.connectparams_query();
        let e = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();

        let tc =
            r#"{"cv":"TEAMS_TROUTER_TCCV","ua":"TeamsCDL","hr":"","v":"TEAMS_CLIENTINFO_VERSION"}"#;

        let mut url = format!(
            "{}/socket.io/1/?v=v4&{}&tc={}&con_num=0_1&auth=true&timeout=40&epid={}",
            host,
            cp_query,
            e(tc),
            e(epid),
        );

        if let Some(ref ccid) = self.ccid {
            url.push_str(&format!("&ccid={}", e(ccid)));
        }

        url
    }

    /// Build the WebSocket URL given a session ID (step 2: connect WS).
    pub fn ws_url(&self, session_id: &str, epid: &str) -> String {
        let host = self.socketio.trim_end_matches('/');
        let cp_query = self.connectparams_query();
        let e = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();

        let tc =
            r#"{"cv":"TEAMS_TROUTER_TCCV","ua":"TeamsCDL","hr":"","v":"TEAMS_CLIENTINFO_VERSION"}"#;

        let mut url = format!(
            "{}/socket.io/1/websocket/{}?v=v4&{}&tc={}&con_num=0_1&auth=true&timeout=40&epid={}",
            host,
            session_id,
            cp_query,
            e(tc),
            e(epid),
        );

        if let Some(ref ccid) = self.ccid {
            url.push_str(&format!("&ccid={}", e(ccid)));
        }

        url
    }
}

/// Teams' Trouter for work and school accounts.
pub const WORK_HOST: &str = "go.trouter.teams.microsoft.com";
/// The Skype Trouter, where Teams free's web client gets a personal
/// account's chat pushes (`pub-csm-…-t.trouter.skype.com` sockets; checked
/// live 2026-11-27/28: its `v4/a` negotiate takes the consumer Skype token).
pub const PERSONAL_HOST: &str = "go.trouter.skype.com";

/// Negotiate a Trouter session, returning connection parameters.
pub async fn negotiate(
    http: &reqwest::Client,
    skype_token: &str,
) -> Result<(SessionResponse, String)> {
    negotiate_at(http, skype_token, WORK_HOST).await
}

/// [`negotiate`] at a Trouter host ([`WORK_HOST`] or [`PERSONAL_HOST`]),
/// as a new endpoint (a random `epid`).
pub async fn negotiate_at(
    http: &reqwest::Client,
    skype_token: &str,
    host: &str,
) -> Result<(SessionResponse, String)> {
    negotiate_with(http, skype_token, host, &uuid::Uuid::new_v4().to_string()).await
}

/// [`negotiate_at`] as the endpoint `epid` (the chat socket's kept one,
/// [`super::registrar::messaging_endpoint_id`]).
pub async fn negotiate_with(
    http: &reqwest::Client,
    skype_token: &str,
    host: &str,
    epid: &str,
) -> Result<(SessionResponse, String)> {
    let epid = epid.to_string();
    let url = format!("https://{host}/v4/a?epid={}", epid);

    tracing::info!("Negotiating trouter session (epid={})", epid);

    let resp = http
        .get(&url)
        .header("X-Skypetoken", skype_token)
        .send()
        .await
        .context("Trouter session negotiation request failed")?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Trouter session negotiation failed: {} — {}", status, body);
    }

    let session: SessionResponse = resp
        .json()
        .await
        .context("Failed to parse trouter session response")?;

    tracing::info!("Trouter session negotiated: socketio={}", session.socketio);
    tracing::debug!("Trouter surl={}", session.surl);

    Ok((session, epid))
}

/// The client the socket.io session request goes through: the shared
/// clients' settings (TLS 1.2 at least, the connect timeout), https only
/// and, as Squads does, following no redirect.
fn no_redirect_client() -> Result<reqwest::Client> {
    let builder = || {
        crate::auth::token_hosts::shared_builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .read_timeout(crate::auth::token_hosts::READ_TIMEOUT)
    };
    // A test's requests go to its local server ([`crate::test_support`]).
    #[cfg(any(test, feature = "test-support"))]
    if let Some(c) = crate::auth::token_hosts::test_route::client(builder()) {
        return Ok(c);
    }
    builder().build().context("Failed to build HTTP client")
}

/// Get a socket.io session ID by sending an authenticated GET request.
pub async fn get_session_id(
    session: &SessionResponse,
    skype_token: &str,
    epid: &str,
) -> Result<String> {
    let url = session.session_url(epid);
    // The socket's address comes from the negotiate reply: the Skype token
    // goes only to a Microsoft service address over https.
    crate::auth::token_hosts::ensure(&url, crate::auth::token_hosts::Audience::Teams)
        .context("Trouter socket.io session")?;

    tracing::info!("Getting socket.io session ID...");
    tracing::debug!("Session URL: {}", url);

    let resp = no_redirect_client()?
        .get(&url)
        .header("X-Skypetoken", skype_token)
        .send()
        .await
        .context("Socket.io session request failed")?;

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    if !status.is_success() {
        anyhow::bail!("Socket.io session request failed: {} — {}", status, text);
    }
    // Its first field is the session id, the socket's credential: only the
    // reply's length is logged.
    tracing::debug!("Session response: {} bytes", text.len());

    // Format: "{session_id}:180:180:websocket,xhr-polling"
    let session_id = text
        .split(':')
        .next()
        .context("Empty session response")?
        .to_string();

    // The id is the socket's credential (it is in the WebSocket's path):
    // never logged.
    tracing::info!("Got a socket.io session ID");
    Ok(session_id)
}

#[cfg(test)]
#[path = "session_net_tests.rs"]
mod net_tests;
