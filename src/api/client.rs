// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Authenticated HTTP client for Teams APIs
//!
//! Wraps reqwest::Client with automatic token injection and refresh.

use super::harness_guard::GuardedSend;
use anyhow::{Context, Result, bail};

use crate::auth::TokenStore;
use crate::auth::token_hosts::{self, Audience};
use crate::config::Config;
use crate::net::TimedSend;

/// Whether sign-in errors use the desktop app's words. The TUI and
/// teams-cli tell someone to run `teams-cli login`; the desktop app signs
/// in in its own window, so it says so instead (and tells "not signed in"
/// apart from "expired"). The desktop app sets it at start
/// ([`use_desktop_wording`]).
static DESKTOP_WORDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Word sign-in errors for the desktop app from now on (see
/// [`DESKTOP_WORDING`]).
pub fn use_desktop_wording() {
    DESKTOP_WORDING.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn desktop_wording() -> bool {
    DESKTOP_WORDING.load(std::sync::atomic::Ordering::Relaxed)
}

/// The error when the stored sign-in needs renewing and has no refresh
/// token. The TUI and teams-cli keep their wording; the desktop app tells
/// "never signed in" (no token at all, a fresh profile) apart from
/// "expired", and doesn't name teams-cli.
fn no_refresh_token_message(desktop: bool, has_access_token: bool) -> &'static str {
    match (desktop, has_access_token) {
        (false, _) => "Token expired and no refresh token. Run 'teams-cli login'.",
        (true, false) => "Not signed in.",
        (true, true) => "The sign-in has expired and can't be renewed. Sign in to OST again.",
    }
}

/// The end of a sign-in error: how to sign in again.
pub(crate) fn sign_in_again() -> &'static str {
    if desktop_wording() {
        "Sign in to OST again."
    } else {
        "Run 'teams-cli login'."
    }
}

/// The end of a "no token" error: how to sign in.
pub(crate) fn sign_in_first() -> &'static str {
    if desktop_wording() {
        "Sign in to OST first."
    } else {
        "Run 'teams-cli login' first."
    }
}

const GRAPH_BASE: &str = "https://graph.microsoft.com/v1.0";
/// Teams web's User-Agent on Linux. AMS reads the platform from its
/// `Teams/{version}/{platform}` part; SharePoint words friendly dates only
/// for browsers.
pub const TEAMS_WEB_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/157.0.0.0 Safari/537.36 Teams/26276.513.5241.9675/1415";
const DEFAULT_CHAT_SERVICE: &str = "https://amer.ng.msg.teams.microsoft.com";
const CHATSVCAGG: &str = "https://chatsvcagg.teams.microsoft.com";

/// Authenticated client that handles both Graph (AAD) and Teams (Skype) APIs.
pub struct TeamsClient {
    http: reqwest::Client,
    config: std::sync::Arc<Config>,
    session: u64,
}

impl TeamsClient {
    /// The sign-in session this client was made in ([`crate::auth::session`]):
    /// work done with it keeps what it brings only while that sign-in holds
    /// (a sign-out, or a sign-in as another account, ends it).
    pub fn session(&self) -> u64 {
        self.session
    }

    /// Another handle on the same sign-in (its HTTP client and config are
    /// shared, its session the same), for work that goes on in a task of
    /// its own.
    pub(crate) fn detached(&self) -> TeamsClient {
        TeamsClient {
            http: self.http.clone(),
            config: self.config.clone(),
            session: self.session,
        }
    }

    /// The signed-in user's display name, for message `imdisplayname`.
    pub fn display_name(&self) -> Option<String> {
        self.config.display_name()
    }

    /// The signed-in tenant.
    pub fn tenant_id(&self) -> Option<String> {
        self.config.tenant_id()
    }

    /// Teams' authz `licenseDetails` for the signed-in user.
    pub fn license_details(&self) -> Option<serde_json::Value> {
        self.config.get_license_details()
    }

    /// The signed-in user's sign-in name (user@domain).
    pub fn user_principal_name(&self) -> Option<String> {
        self.config.user_principal_name()
    }

    /// The signed-in user's object id (a work account's Entra `oid`).
    pub fn object_id(&self) -> Option<String> {
        self.config.object_id()
    }

    /// The signed-in account's identity.
    pub fn identity(&self) -> Option<&crate::identity::AccountIdentity> {
        self.config.identity()
    }

    /// The signed-in user's own MRI, to recognise their own messages and
    /// name them in requests.
    pub fn self_mri(&self) -> Option<String> {
        self.config.self_mri()
    }

    /// Whether a personal Microsoft account (Teams free) is signed in.
    pub fn is_personal(&self) -> bool {
        self.identity().is_some_and(|i| i.is_personal())
    }

    /// Teams free's product headers on a chat-service request, as its web
    /// worker sends them (`ms-ic3-product: tfl`, `ms-ic3-additional-product:
    /// Sfl`, captured 2026-11-27); a work account's requests are unchanged.
    fn chat_product(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.is_personal() {
            req.header("ms-ic3-product", "tfl")
                .header("ms-ic3-additional-product", "Sfl")
        } else {
            req
        }
    }

    /// A middle-tier request's credentials: the bearer `token`, and for a
    /// personal account its Skype token too (Teams free's middle tier
    /// refuses either alone with 401; live check 2026-11-27).
    pub fn middle_tier_auth(
        &self,
        req: reqwest::RequestBuilder,
        token: &str,
    ) -> reqwest::RequestBuilder {
        let req = req.bearer_auth(token);
        match self
            .is_personal()
            .then(|| self.skype_token().ok())
            .flatten()
        {
            Some(skype) => req.header("x-skypetoken", skype),
            None => req,
        }
    }

    /// Load config and build client. Renews the tokens that are missing or
    /// about to expire first: the access and Graph tokens, and the Skype
    /// token on its own expiry (a personal account's lasts 8 hours, less
    /// than its other tokens; see [`crate::auth::oauth::refresh_expired`]).
    pub async fn new() -> Result<Self> {
        let started = std::time::Instant::now();
        // (Before the config: the sign-in it belongs to.)
        let session = crate::auth::session();
        let mut config = Config::shared()?;

        if crate::auth::oauth::needs_refresh(&config) {
            if config.get_refresh_token().is_some() {
                tracing::info!("Tokens missing or expired, refreshing...");
                match crate::auth::oauth::refresh_expired().await {
                    Ok(true) => {
                        config = Config::shared()?;
                        tracing::info!("Token refreshed");
                    }
                    Ok(false) => {
                        bail!("No refresh token available. {}", sign_in_again());
                    }
                    Err(e) => {
                        bail!("Token refresh failed: {:#}. {}", e, sign_in_again());
                    }
                }
            } else {
                bail!(
                    "{}",
                    no_refresh_token_message(
                        desktop_wording(),
                        config.get_access_token().is_some()
                    )
                );
            }
        }

        let http = token_hosts::http_client();
        tracing::debug!(
            target: crate::net::TARGET,
            ms = started.elapsed().as_millis() as u64,
            "TeamsClient::new"
        );
        Ok(Self {
            http,
            config,
            session,
        })
    }

    /// A client over `config` as it is (no refresh), through this thread's
    /// test server ([`crate::test_support::MockServer`]).
    #[cfg(any(test, feature = "test-support"))]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub(crate) fn for_tests(config: Config) -> Self {
        Self {
            http: token_hosts::http_client(),
            config: std::sync::Arc::new(config),
            session: crate::auth::session(),
        }
    }

    fn graph_token(&self) -> Result<String> {
        let token = self
            .config
            .get_graph_token()
            .with_context(|| format!("No Graph token. {}", sign_in_first()))?;
        if token.is_expired() {
            bail!("Graph token expired. {}", sign_in_again());
        }
        Ok(token.token)
    }

    /// The primary access token (a work account's Teams token, a personal
    /// account's middle tier token), for services that take it as a
    /// bearer next to the Skype token.
    pub fn access_token_value(&self) -> Result<String> {
        let token = self
            .config
            .get_access_token()
            .with_context(|| format!("Not signed in. {}", sign_in_first()))?;
        if token.is_expired() {
            bail!("Access token expired. {}", sign_in_again());
        }
        Ok(token.token)
    }

    /// The Skype token, for services that want it as `x-skypetoken`.
    pub fn skype_token_value(&self) -> Result<String> {
        self.skype_token()
    }

    fn skype_token(&self) -> Result<String> {
        let token = self
            .config
            .get_skype_token()
            .with_context(|| format!("No Skype token. {}", sign_in_first()))?;
        if token.is_expired() {
            bail!("Skype token expired. {}", sign_in_again());
        }
        Ok(token.token)
    }

    /// GET request to Microsoft Graph API (bearer auth with Graph token).
    pub async fn graph_get(&self, path: &str) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        tracing::debug!("Graph GET {}", url);

        let resp = self
            .http
            .get(&url)
            .bearer_auth(&token)
            .send_timed()
            .await
            .with_context(|| format!("Graph GET {} failed", no_query(&url)))?;

        check_response(resp, &url).await
    }

    /// POST request to Microsoft Graph API (bearer auth with Graph token).
    /// GET with extra request headers (e.g. `ConsistencyLevel` for $search).
    pub async fn graph_get_with(
        &self,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        tracing::debug!("Graph GET {}", url);
        let mut req = self.http.get(&url).bearer_auth(token);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let resp = req
            .send_timed()
            .await
            .with_context(|| format!("Graph GET {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// GET a Graph resource that may not exist: `Ok(None)` for 404.
    pub async fn graph_get_opt(&self, path: &str) -> Result<Option<reqwest::Response>> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let resp = self
            .http
            .get(&url)
            .bearer_auth(&token)
            .send_timed()
            .await
            .with_context(|| format!("Graph GET {} failed", no_query(&url)))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Ok(Some(check_response(resp, &url).await?))
    }

    pub async fn graph_post(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        tracing::debug!("Graph POST {}", url);

        let resp = self
            .http
            .post(&url)
            .bearer_auth(&token)
            .json(body)
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph POST {} failed", no_query(&url)))?;

        check_response(resp, &url).await
    }

    /// Graph's translateExchangeIds (`POST /me/translateExchangeIds`): an
    /// Exchange id from one form to another. It changes nothing, so it isn't
    /// sent through the harness check, which itself uses it to read an
    /// event's people (TASK-0869; checking it there would loop).
    pub async fn graph_translate_exchange_ids(
        &self,
        ids: &[&str],
        source: &str,
        target: &str,
    ) -> Result<serde_json::Value> {
        let token = self.graph_token()?;
        let url = format!("{}/me/translateExchangeIds", GRAPH_BASE);
        token_hosts::ensure(&url, Audience::Graph)?;
        tracing::debug!("Graph POST {}", url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&token)
            .json(&serde_json::json!({ "inputIds": ids, "sourceIdType": source, "targetIdType": target }))
            .send_timed()
            .await
            .with_context(|| format!("Graph POST {} failed", url))?;
        Ok(check_response(resp, &url).await?.json().await?)
    }

    /// GET or POST on Graph's beta endpoint (features v1.0 lacks, such as
    /// a site's recycle bin). `body` None is a GET.
    pub async fn graph_beta(
        &self,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("https://graph.microsoft.com/beta{}", path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let req = match body {
            Some(b) => self.http.post(&url).json(b),
            None => self.http.get(&url),
        }
        .bearer_auth(&token);
        let resp = req
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph beta {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// POST a raw body with its content type (OneNote takes XHTML).
    pub async fn graph_post_raw(
        &self,
        path: &str,
        content_type: &str,
        body: String,
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&token)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(body)
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// PATCH on Graph's beta endpoint.
    pub async fn graph_beta_patch(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("https://graph.microsoft.com/beta{}", path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(&token)
            .json(body)
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph beta {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// PATCH a Graph path with a JSON body.
    pub async fn graph_patch(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(&token)
            .json(body)
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph PATCH {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// PATCH or DELETE a Graph path with extra headers (Planner needs
    /// `If-Match: <etag>`); `body` is None for DELETE.
    pub async fn graph_change_with(
        &self,
        path: &str,
        body: Option<&serde_json::Value>,
        headers: &[(&str, &str)],
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let mut req = match body {
            Some(b) => self.http.patch(&url).json(b),
            None => self.http.delete(&url),
        }
        .bearer_auth(&token);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let resp = req
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph change {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// DELETE a Graph path.
    pub async fn graph_delete(&self, path: &str) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(&token)
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph DELETE {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// PUT raw bytes to a Graph path (small file uploads).
    pub async fn graph_put_bytes(
        &self,
        path: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<reqwest::Response> {
        let token = self.graph_token()?;
        let url = format!("{}{}", GRAPH_BASE, path);
        token_hosts::ensure(&url, Audience::Graph)?;
        let resp = token_hosts::transfer_client()
            .put(&url)
            .bearer_auth(&token)
            .header("Content-Type", content_type)
            .body(bytes)
            .send_timed_guarded()
            .await
            .with_context(|| format!("Graph PUT {} failed", no_query(&url)))?;
        check_response(resp, &url).await
    }

    /// GET request to Teams/Skype API (X-SkypeToken header).
    pub async fn teams_get(&self, url: &str) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Teams GET {}", url);

        let resp = self
            .http
            .get(url)
            .header("X-SkypeToken", &token)
            .send_timed()
            .await
            .with_context(|| format!("Teams GET {} failed", no_query(url)))?;

        check_response(resp, url).await
    }

    /// POST request to Teams/Skype API (X-SkypeToken header).
    pub async fn teams_post(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Teams POST {}", url);

        let resp = self
            .http
            .post(url)
            .header("X-SkypeToken", &token)
            .json(body)
            .send_timed()
            .await
            .with_context(|| format!("Teams POST {} failed", no_query(url)))?;

        check_response(resp, url).await
    }

    /// Chat service base URL from region_gtms, falling back to default. A
    /// personal account's is Teams free's front door (`chatServiceAfd`,
    /// `https://teams.live.com/api/chatsvc/consumer`), which its web client
    /// uses.
    pub fn chat_service_url(&self) -> String {
        if self.is_personal()
            && let Some(afd) = self.region_endpoint("chatServiceAfd")
        {
            return afd;
        }
        self.config
            .get_region_gtms()
            .and_then(|v| {
                v.get("chatService")
                    .and_then(|s| s.as_str())
                    .map(String::from)
            })
            .unwrap_or_else(|| DEFAULT_CHAT_SERVICE.to_string())
    }

    /// Teams' CSA (chat service aggregator) base for this account,
    /// `https://teams.microsoft.com/api/csa/{region}`: the profile's
    /// `chatSvcAggAfd` when it has one, else the region named by the chat
    /// service host's first label (`amer.ng.msg…` → `amer`). The two can
    /// differ: issue #400's tenant has its chat service on `se.…` and its
    /// CSA on `/api/csa/emea`, and `/api/csa/se` answered 401.
    pub fn csa_base(&self) -> String {
        if let Some(afd) = self.region_endpoint("chatSvcAggAfd")
            && afd.contains("/api/csa/")
        {
            return afd;
        }
        let region = self
            .chat_service_url()
            .split("//")
            .nth(1)
            .and_then(|h| h.split('.').next())
            .unwrap_or("amer")
            .to_string();
        format!("https://teams.microsoft.com/api/csa/{region}")
    }

    /// The Teams middle-tier base URL (e.g. …/api/mt/part/amer-03) from
    /// region_gtms, which serves pictures among other things.
    pub fn middle_tier_url(&self) -> Option<String> {
        self.config
            .get_region_gtms()?
            .get("middleTier")?
            .as_str()
            .filter(|u| token_hosts::allowed(u, Audience::Teams))
            .map(|u| u.trim_end_matches('/').to_string())
    }

    /// Any endpoint from region_gtms by its key (such as
    /// "appsSuggestionService"). These and the ones above carry Teams'
    /// tokens, so each must be on Teams' services
    /// ([`token_hosts::allowed`]), where every regional endpoint authsvc
    /// hands out is; anything else is as good as none.
    pub fn region_endpoint(&self, key: &str) -> Option<String> {
        self.config
            .get_region_gtms()?
            .get(key)?
            .as_str()
            .filter(|u| token_hosts::allowed(u, Audience::Teams))
            .map(|u| u.trim_end_matches('/').to_string())
    }

    /// Teams' media store (AMS) base URL from region_gtms ("ams").
    pub fn ams_url(&self) -> Option<String> {
        self.config
            .get_region_gtms()?
            .get("ams")?
            .as_str()
            .filter(|u| token_hosts::allowed(u, Audience::Teams))
            .map(|u| u.trim_end_matches('/').to_string())
    }

    /// The AMS v2 gateway (asyncgw) base URL from region_gtms ("amsV2"),
    /// where custom emoji pictures are served.
    pub fn ams_v2_url(&self) -> Option<String> {
        self.config
            .get_region_gtms()?
            .get("amsV2")?
            .as_str()
            .filter(|u| token_hosts::allowed(u, Audience::Teams))
            .map(|u| u.trim_end_matches('/').to_string())
    }

    /// The shared HTTP client ([`token_hosts::http_client`]): a server that
    /// goes quiet for a minute fails the request. Uploads use
    /// [`Self::transfer`].
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// The shared client for uploads and slow answers
    /// ([`token_hosts::transfer_client`]): no read timeout.
    pub fn transfer(&self) -> reqwest::Client {
        token_hosts::transfer_client()
    }

    /// Chat service aggregator URL from region_gtms, falling back to default.
    pub fn chatsvcagg_url(&self) -> String {
        self.config
            .get_region_gtms()
            .and_then(|v| {
                v.get("chatServiceAggregator")
                    .and_then(|s| s.as_str())
                    .map(String::from)
            })
            .unwrap_or_else(|| CHATSVCAGG.to_string())
    }

    /// GET using `Authorization: Bearer {skype_token}` with client version header (CSA/AFD endpoint).
    pub async fn csa_get(&self, url: &str) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("CSA GET {}", url);

        let resp = self
            .http
            .get(url)
            .bearer_auth(&token)
            .header("x-ms-client-version", "1416/1.0.0.2024050301")
            .send_timed()
            .await
            .with_context(|| format!("CSA GET {} failed", no_query(url)))?;

        check_response(resp, url).await
    }

    /// POST to CSA (the chat service aggregator) with the same auth as
    /// `csa_get`; the reply is returned whatever its status.
    pub async fn csa_post(
        &self,
        url: &str,
        body: &serde_json::Value,
        headers: &[(&str, &str)],
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("CSA POST {}", url);
        let mut req = self
            .http
            .post(url)
            .bearer_auth(&token)
            .header("x-ms-client-version", "1416/1.0.0.2024050301")
            .json(body);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        req.send_timed()
            .await
            .with_context(|| format!("CSA POST {} failed", no_query(url)))
    }

    /// GET using `Authentication: skypetoken=...` header (native chat API).
    pub async fn chat_get(&self, url: &str) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat GET {}", url);

        let resp = self
            .http
            .get(url)
            .header("Authentication", format!("skypetoken={}", token));
        let resp = self
            .chat_send(url, self.chat_product(resp))
            .await
            .with_context(|| format!("Chat GET {} failed", no_query(url)))?;

        check_response(resp, url).await
    }

    /// [`Self::chat_get`] with more request headers.
    pub async fn chat_get_with(
        &self,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat GET {}", url);
        let req = self
            .http
            .get(url)
            .header("Authentication", format!("skypetoken={}", token));
        let req = headers
            .iter()
            .fold(self.chat_product(req), |r, (k, v)| r.header(*k, *v));
        let resp = self
            .chat_send(url, req)
            .await
            .with_context(|| format!("Chat GET {} failed", no_query(url)))?;
        check_response(resp, url).await
    }

    /// POST using `Authentication: skypetoken=...` header (native chat API).
    pub async fn chat_post(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat POST {}", url);

        let resp = self
            .http
            .post(url)
            .header("Authentication", format!("skypetoken={}", token))
            .json(body);
        // (A thread changed: its next read is a new one; TASK-0881.)
        self.wrote(&reqwest::Method::POST, url);
        let resp = self.chat_send(url, self.chat_product(resp)).await;
        self.wrote(&reqwest::Method::POST, url);
        let resp = resp.with_context(|| format!("Chat POST {} failed", no_query(url)))?;

        check_response(resp, url).await
    }

    /// POST a JSON body given as text (its keys in the order the client
    /// sends them) to the chat service.
    pub async fn chat_post_text(&self, url: &str, body: &str) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat POST {}", url);
        let resp = self
            .http
            .post(url)
            .header("Authentication", format!("skypetoken={}", token))
            .header("Content-Type", "application/json")
            .body(body.to_string());
        let resp = self
            .chat_send(url, self.chat_product(resp))
            .await
            .with_context(|| format!("Chat POST {} failed", no_query(url)))?;
        check_response(resp, url).await
    }

    /// POST to the chat service and hand back the reply whatever its status
    /// (the send pipeline classifies failures itself). Err only when no reply
    /// came at all.
    pub async fn chat_post_unchecked(
        &self,
        url: &str,
        body: &serde_json::Value,
        headers: &[(&str, &str)],
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat POST {}", url);
        let mut req = self
            .http
            .post(url)
            .header("Authentication", format!("skypetoken={}", token))
            .json(body);
        req = self.chat_product(req);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        // (Not through the shared throttle: the send pipeline keeps Teams'
        // own per-message retry, Retry-After included.)
        req.send_timed()
            .await
            .with_context(|| format!("Chat POST {} failed", no_query(url)))
    }

    /// GET from Teams' media store (AMS), which wants `skype_token`.
    pub async fn ams_get(&self, url: &str) -> Result<Vec<u8>> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        let resp = self
            .http
            .get(url)
            .header("Authorization", format!("skype_token {}", token))
            .send_timed()
            .await
            .context("Media GET failed")?;
        let resp = check_response(resp, url).await?;
        Ok(resp.bytes().await.context("Media body")?.to_vec())
    }

    /// [`Self::ams_get`], giving up once the body passes `max` bytes
    /// (pictures that come through Teams' URL proxy are third-party).
    pub async fn ams_get_capped(&self, url: &str, max: usize) -> Result<Vec<u8>> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        let resp = self
            .http
            .get(url)
            .header("Authorization", format!("skype_token {}", token))
            .send_timed()
            .await
            .context("Media GET failed")?;
        let resp = check_response(resp, url).await?;
        crate::net::read_capped(resp, max)
            .await
            .context("Media body")
    }

    /// Upload a picture to AMS for the members of `conv`, as Teams does for
    /// inline pictures: `POST {ams}/v1/objects/` with type `pish/image` and
    /// read permission for the conversation, then `PUT …/content/imgpsh`
    /// with the bytes. Returns the object id.
    pub async fn ams_upload_image(
        &self,
        conv: &str,
        bytes: Vec<u8>,
        filename: &str,
    ) -> Result<String> {
        self.ams_upload_image_for(conv, bytes, filename).await
    }

    /// As ams_upload_image, readable by `conv`: a conversation id, or
    /// `*:tid:{tenant}` for the whole organisation (custom emoji).
    pub async fn ams_upload_image_for(
        &self,
        conv: &str,
        bytes: Vec<u8>,
        filename: &str,
    ) -> Result<String> {
        self.ams_upload_image_mode(conv, bytes, filename, None)
            .await
    }

    /// As ams_upload_image, as Teams free stores a picture file's preview
    /// (captured 2026-11-28): `sharingMode: Attached`, also in the
    /// `x-ams-post-sharing-mode` header.
    pub async fn ams_upload_image_attached(
        &self,
        conv: &str,
        bytes: Vec<u8>,
        filename: &str,
    ) -> Result<String> {
        self.ams_upload_image_mode(conv, bytes, filename, Some("Attached"))
            .await
    }

    async fn ams_upload_image_mode(
        &self,
        conv: &str,
        bytes: Vec<u8>,
        filename: &str,
        sharing_mode: Option<&str>,
    ) -> Result<String> {
        let token = self.skype_token()?;
        let base = self
            .ams_url()
            .context("No media store address for this account")?;
        token_hosts::ensure(&base, Audience::Teams)?;
        let auth = format!("skype_token {}", token);
        // AMS reads the caller's platform from the User-Agent's
        // `Teams/{version}/{platform}` part (Teams desktop sends …/49) and
        // refuses a request without it; OST is platform 1415 elsewhere.
        const UA: &str = TEAMS_WEB_UA;
        let mut body = serde_json::json!({
            "type": "pish/image",
            "permissions": { conv: ["read"] },
            "filename": filename,
        });
        let mut req = self
            .http
            .post(format!("{base}/v1/objects/"))
            .header("Authorization", &auth)
            .header(reqwest::header::USER_AGENT, UA);
        if let Some(mode) = sharing_mode {
            body["sharingMode"] = serde_json::Value::String(mode.to_string());
            req = req.header("x-ams-post-sharing-mode", mode);
        }
        let created = req
            .json(&body)
            .send_timed()
            .await
            .context("Media create failed")?;
        let created = check_response(created, &base).await?;
        let v: serde_json::Value = created.json().await.context("Media create reply")?;
        let id = v
            .get("id")
            .and_then(|i| i.as_str())
            .context("No media object id")?
            .to_string();
        anyhow::ensure!(
            id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "Unexpected media object id"
        );
        let put = token_hosts::transfer_client()
            .put(format!("{base}/v1/objects/{id}/content/imgpsh"))
            .header("Authorization", &auth)
            .header(reqwest::header::USER_AGENT, UA)
            .header("Content-Type", "application/octet-stream")
            .body(bytes)
            .send_timed()
            .await
            .context("Media upload failed")?;
        check_response(put, &base).await?;
        Ok(id)
    }

    /// Store a recorded video clip in AMS for the members of `conv`, as
    /// Teams does after its recorder (captured on winpc, 2026-11-14):
    /// `POST {ams}/v1/objects/` with type `sharing/videototranscode`, then
    /// `PUT …/content/thumbnail` (the poster), `…/content/original` (the
    /// recording) and `…/content/transcript_info`. AMS then transcodes it
    /// (`…/views/video`). Returns the object id.
    pub async fn ams_upload_video(
        &self,
        conv: &str,
        original: Vec<u8>,
        thumbnail: Vec<u8>,
    ) -> Result<String> {
        let token = self.skype_token()?;
        let base = self
            .ams_url()
            .context("No media store address for this account")?;
        token_hosts::ensure(&base, Audience::Teams)?;
        let auth = format!("skype_token {}", token);
        const UA: &str = TEAMS_WEB_UA;
        let created = self
            .http
            .post(format!("{base}/v1/objects/"))
            .header("Authorization", &auth)
            .header(reqwest::header::USER_AGENT, UA)
            .json(&serde_json::json!({
                "type": "sharing/videototranscode",
                "permissions": { conv: ["read"] },
                "sharingMode": "Unknown",
            }))
            .send_timed()
            .await
            .context("Media create failed")?;
        let created = check_response(created, &base).await?;
        let v: serde_json::Value = created.json().await.context("Media create reply")?;
        let id = v
            .get("id")
            .and_then(|i| i.as_str())
            .context("No media object id")?
            .to_string();
        anyhow::ensure!(
            id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "Unexpected media object id"
        );
        for (content, bytes) in [
            ("thumbnail", thumbnail),
            ("original", original),
            ("transcript_info", b"transcript_info".to_vec()),
        ] {
            let put = token_hosts::transfer_client()
                .put(format!("{base}/v1/objects/{id}/content/{content}"))
                .header("Authorization", &auth)
                .header(reqwest::header::USER_AGENT, UA)
                .header("Content-Type", "application/octet-stream")
                .body(bytes)
                .send_timed()
                .await
                .context("Media upload failed")?;
            check_response(put, &base).await?;
        }
        Ok(id)
    }

    /// `chat_request` with extra headers.
    pub async fn chat_request_with(
        &self,
        method: reqwest::Method,
        url: &str,
        body: &serde_json::Value,
        headers: &[(&str, &str)],
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat {} {}", method, url);
        let req = self
            .http
            .request(method.clone(), url)
            .header("Authentication", format!("skypetoken={}", token));
        let req = self.chat_product(req);
        let req = headers
            .iter()
            .fold(req, |r, (k, v)| r.header(*k, *v))
            .json(body);
        self.wrote(&method, url);
        let resp = self.chat_send(url, req).await;
        self.wrote(&method, url);
        let resp = resp.with_context(|| format!("Chat {} {} failed", method, url))?;
        check_response(resp, url).await
    }

    /// A write to the chat service (any method but GET) is on its way, or
    /// its answer came: what each kept or shared read it changes is read
    /// again (the user properties, TASK-0883; a thread, TASK-0881; the 48:
    /// streams, TASK-0893; a drafts list or rcmetadata that answered 404,
    /// TASK-0916).
    fn wrote(&self, method: &reqwest::Method, url: &str) {
        super::user_props::wrote(self, method, url);
        super::thread_read::wrote(self, method, url);
        super::quick_views::wrote(self, method, url);
        super::missing::wrote(self, method, url);
    }

    /// Any method with `Authentication: skypetoken=...` (native chat API).
    pub async fn chat_request(
        &self,
        method: reqwest::Method,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<reqwest::Response> {
        let token = self.skype_token()?;
        token_hosts::ensure(url, Audience::Teams)?;
        tracing::debug!("Chat {} {}", method, url);
        let resp = self
            .http
            .request(method.clone(), url)
            .header("Authentication", format!("skypetoken={}", token))
            .json(body);
        self.wrote(&method, url);
        let resp = self.chat_send(url, self.chat_product(resp)).await;
        self.wrote(&method, url);
        let resp = resp.with_context(|| format!("Chat {} {} failed", method, url))?;
        check_response(resp, url).await
    }

    /// Background work's wait for a closed chat-service gate (issue #671):
    /// until the service lets OST ask again, and up to two seconds more
    /// so the loops that waited don't all ask in the same instant. A list
    /// reload or an unread check that was refused at once kept asking
    /// every second or two through a hold, and all asked together as it
    /// ended.
    pub async fn wait_for_chat_gate(&self) {
        let url = self.chat_service_url();
        loop {
            let left = chat_gate::remaining(&url);
            if left.is_zero() {
                return;
            }
            tokio::time::sleep(left + chat_gate::spread()).await;
        }
    }

    /// Send a chat-service request through the service's shared throttle
    /// ([`chat_gate`]): while the service has asked for a wait (a 429), a
    /// call waits out the last two seconds of it or is refused at once as
    /// throttled (an [`HttpError`] 429 with the time left), without
    /// reaching the service; a reply's status opens or closes it again.
    async fn chat_send(
        &self,
        url: &str,
        req: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        chat_gate::admit(url).await?;
        let resp = req.send_timed().await?;
        chat_gate::note(url, resp.status().as_u16(), retry_after(resp.headers()));
        Ok(resp)
    }
}

/// The chat service's throttle as Teams honours it (TASK-0728): its
/// retry policy waits after a 429 for the reply's `Retry-After`, or for
/// its own backoff when there is none (`0.5 × 4^n` s plus up to `2^n`
/// s, at most 144 s; 26304's `nextDelay`), before the next call. Teams'
/// calls share one service, so one 429 holds back every caller here:
/// a host's gate stays closed until then, and each further 429 in a row
/// lengthens it. Any other reply opens it.
pub mod chat_gate {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    struct Gate {
        until: Instant,
        refusals: u32,
    }

    static GATES: Mutex<Option<HashMap<String, Gate>>> = Mutex::new(None);

    /// A wait this short is waited out rather than refused.
    const WAIT_OUT: Duration = Duration::from_secs(2);
    const MAX_BACKOFF: Duration = Duration::from_secs(144);
    /// The longest the gate stays closed after one 429: Teams' retry
    /// policy's longest wait (`nextDelay`, 144 s, TASK-0728). A longer
    /// `Retry-After` (seen: 180 s) is clipped, loudly: one header must not
    /// keep every chat from loading for longer (issue #671).
    pub const MAX_HOLD: Duration = MAX_BACKOFF;

    /// The gate a URL goes through: its scheme, host and port (in a test,
    /// with the test's own server and the route it was set under, so tests
    /// running side by side, or one after another on a port the first
    /// freed, never share one).
    fn key(url: &str) -> String {
        let k = url::Url::parse(url)
            .map(|u| {
                format!(
                    "{}://{}:{}",
                    u.scheme(),
                    u.host_str().unwrap_or_default(),
                    u.port_or_known_default().unwrap_or(0)
                )
            })
            .unwrap_or_default();
        #[cfg(any(test, feature = "test-support"))]
        if let Some((addr, id)) = crate::auth::token_hosts::test_route::id() {
            return format!("{k}@{addr}#{id}");
        }
        k
    }

    /// Teams' backoff after the `n`th 429 in a row that named no wait
    /// (without its random part: the low end of each step).
    pub fn backoff(n: u32) -> Duration {
        let e = n.saturating_sub(1).min(8) as i32;
        let secs = 0.5 * 4f64.powi(e) + 0.5 * 2f64.powi(e);
        Duration::from_secs_f64(secs).min(MAX_BACKOFF)
    }

    /// A spread of 250 ms to 2 s for waiters leaving a closed gate, so
    /// they don't all ask the moment it opens.
    pub fn spread() -> Duration {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or_default();
        Duration::from_millis(250 + u64::from(nanos % 1_750_000_000) / 1_000_000)
    }

    /// A test server gone: its gates go with it, so another test's server
    /// given its port later doesn't find one closed (a 144 s hold left by
    /// one test refused another test's request on #694).
    #[cfg(any(test, feature = "test-support"))]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub fn forget_test_server(addr: std::net::SocketAddr) {
        let at = format!("@{addr}#");
        if let Some(gates) = GATES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            gates.retain(|k, _| !k.contains(&at));
        }
    }

    /// How long the gate for `url` stays closed from now (zero: open).
    pub fn remaining(url: &str) -> Duration {
        let now = Instant::now();
        GATES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|m| m.get(&key(url)))
            .map_or(Duration::ZERO, |g| g.until.saturating_duration_since(now))
    }

    /// Before a call: wait out a short rest, or refuse it as throttled.
    /// (After a wait the gate is looked at again: another call's 429 may
    /// have lengthened it meanwhile.)
    pub async fn admit(url: &str) -> anyhow::Result<()> {
        let mut left = remaining(url);
        while !left.is_zero() && left <= WAIT_OUT {
            tokio::time::sleep(left).await;
            left = remaining(url);
        }
        if left.is_zero() {
            return Ok(());
        }
        Err(super::HttpError {
            status: 429,
            url: url.to_string(),
            body: format!(
                "throttled: the chat service asked to wait {} s more",
                left.as_secs()
            ),
            retry_after: Some(left),
        }
        .into())
    }

    /// After a reply: a 429 closes the gate (for its Retry-After, else the
    /// backoff); anything else opens it once its wait is over.
    pub fn note(url: &str, status: u16, retry_after: Option<Duration>) {
        let mut gates = GATES.lock().unwrap_or_else(|e| e.into_inner());
        let gates = gates.get_or_insert_with(HashMap::new);
        let k = key(url);
        if status != 429 {
            // (Only a gate whose wait is over opens: an answer to a call
            // sent before another call's 429 doesn't end that wait.)
            if gates.get(&k).is_some_and(|g| Instant::now() >= g.until) {
                gates.remove(&k);
            }
            return;
        }
        // (One step of the backoff per hold: a 429 that answers a call
        // sent before or during a wait still running (the other reads of
        // the same burst) is that wait's refusal, not the next. A fresh
        // sign-in's four names' reads refused together went 9 s, then
        // 136-144 s.)
        let refusals = match gates.get(&k) {
            Some(g) if Instant::now() < g.until => g.refusals,
            Some(g) => g.refusals + 1,
            None => 1,
        };
        let asked = retry_after.unwrap_or_else(|| backoff(refusals));
        if asked > MAX_HOLD {
            tracing::warn!(
                "chat service Retry-After of {} s clipped to {} s (issue #671)",
                asked.as_secs(),
                MAX_HOLD.as_secs()
            );
        }
        let wait = asked.min(MAX_HOLD);
        tracing::warn!(
            "chat service throttled ({k}): holding calls for {} ms",
            wait.as_millis()
        );
        // (Never shorter than a wait already running: an earlier 429 may
        // have asked for longer.)
        let until = gates.get(&k).map_or(Instant::now() + wait, |g| {
            g.until.max(Instant::now() + wait)
        });
        gates.insert(k, Gate { until, refusals });
    }
}

/// Check HTTP response status code and return a clear error on failure.
async fn check_response(resp: reqwest::Response, url: &str) -> Result<reqwest::Response> {
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        if desktop_wording() {
            bail!(
                "401 Unauthorized for {}. The sign-in may be invalid: sign in to OST again.",
                url
            );
        }
        bail!(
            "401 Unauthorized for {}. Token may be invalid -- run 'teams-cli login'.",
            url
        );
    }
    if !status.is_success() {
        let retry_after = retry_after(resp.headers());
        tracing::debug!(
            status = status.as_u16(),
            url = url.split('?').next().unwrap_or_default(),
            "HTTP error answer"
        );
        let body = resp.text().await.unwrap_or_default();
        return Err(HttpError {
            status: status.as_u16(),
            url: url.to_string(),
            body,
            retry_after,
        }
        .into());
    }
    Ok(resp)
}

/// A service's error answer, worded "HTTP {status} for {url}: {body}",
/// with the wait it asked for (`Retry-After`) when it throttled the
/// request.
#[derive(Debug)]
pub struct HttpError {
    pub status: u16,
    pub url: String,
    pub body: String,
    pub retry_after: Option<std::time::Duration>,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "HTTP {} for {}: {}",
            self.status,
            no_query(&self.url),
            self.body
        )
    }
}

impl std::error::Error for HttpError {}

/// A URL as errors (and so the log) show it: without its query, which can
/// carry what was typed (a people search's `$search`) or names (TASK-0995).
pub fn no_query(url: &str) -> &str {
    url.split_once('?').map_or(url, |(u, _)| u)
}

/// A `Retry-After` in seconds, as the Teams services send it. Zero (the
/// chat service's throttle sends `Retry-After: 0`) says nothing, as for
/// Teams' retry policy, which waits only for a positive one.
pub(crate) fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<std::time::Duration> {
    let secs: f64 = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    // A value too large for a Duration (`1e20`, `inf`) panicked in
    // `from_secs_f64`, and one that fits but runs past what an `Instant`
    // can hold panicked where the wait is added to now (chat_sync): any
    // wait is read as at most a day (TASK-0456).
    (secs > 0.0).then(|| {
        std::time::Duration::try_from_secs_f64(secs)
            .map_or(RETRY_AFTER_CAP, |d| d.min(RETRY_AFTER_CAP))
    })
}

/// The longest wait a `Retry-After` is read as.
const RETRY_AFTER_CAP: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// The longest `Retry-After` waited for before asking again; a longer one
/// fails the request.
const MAX_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

/// A URL as an error shown to the user names it (issue #671): its host,
/// then its path with the ids in it redacted (a conversation's or a
/// person's id as `19:…`, `8:orgid:…`; GUIDs and long numbers as `…`),
/// without the query, so the cause after it isn't pushed out of view.
pub fn display_url(url: &str) -> String {
    let Ok(u) = url::Url::parse(url) else {
        return "…".to_string();
    };
    let path: Vec<String> = u
        .path_segments()
        .map(|segs| {
            segs.map(|seg| redact_segment(&crate::text::percent_decode(seg)))
                .collect()
        })
        .unwrap_or_default();
    format!("{}/{}", u.host_str().unwrap_or_default(), path.join("/"))
}

fn redact_segment(seg: &str) -> String {
    let guid = |s: &str| s.len() >= 32 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let long_number = |s: &str| s.len() >= 10 && s.chars().all(|c| c.is_ascii_digit());
    if guid(seg) || long_number(seg) {
        return "…".to_string();
    }
    // An MRI or a thread id: its kind and the first name in it
    // (`8:orgid:…`, `19:…`); a short one such as `48:mentions` stays.
    if seg.contains('@') || (seg.contains(':') && seg.len() > 16) {
        let mut parts: Vec<&str> = seg.split(':').collect();
        parts.pop();
        let kept: Vec<&str> = parts.into_iter().take_while(|p| !guid(p)).collect();
        return format!("{}:…", kept.join(":"));
    }
    seg.to_string()
}

/// An error as the log keeps it (issue #671). One that names a URL: its
/// cause first (a throttle and how long it lasts, a timeout, a refused
/// connection, an HTTP status), then where it happened, URLs shortened and
/// redacted (display_url), the whole at most `max` characters and cut only
/// in the where part; before, a chat GET's URL filled the line and the
/// cause never showed. Any other: as before, its contexts then its cause.
/// Never a token or a body beyond the services' short error text. What the
/// user is shown is display_error.
pub fn error_detail(e: &anyhow::Error, max: usize) -> String {
    // (An error that names no URL reads as before: its contexts, then its
    // cause.)
    let whole = format!("{e:#}");
    if !whole.contains("http://") && !whole.contains("https://") {
        return whole.chars().take(max).collect();
    }
    let cause = e
        .chain()
        .find_map(|c| c.downcast_ref::<HttpError>())
        .map(|h| {
            if h.status == 429 {
                match h.retry_after {
                    Some(w) => format!(
                        "throttled by the service (it asked to wait {} s)",
                        w.as_secs().max(1)
                    ),
                    None => "throttled by the service".to_string(),
                }
            } else {
                let body: String = h
                    .body
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(80)
                    .collect();
                if body.trim().is_empty() {
                    format!("HTTP {}", h.status)
                } else {
                    format!("HTTP {}: {}", h.status, body.trim())
                }
            }
        })
        .or_else(|| {
            e.chain()
                .find_map(|c| c.downcast_ref::<reqwest::Error>())
                .map(|r| {
                    if r.is_timeout() {
                        "timed out".to_string()
                    } else if r.is_connect() {
                        "couldn't connect".to_string()
                    } else {
                        let mut text = r.to_string();
                        if let Some(u) = r.url() {
                            text = text.replace(u.as_str(), &display_url(u.as_str()));
                        }
                        text
                    }
                })
        })
        .unwrap_or_else(|| redact_urls(&e.root_cause().to_string()));
    // Where: the outermost context ("Chat GET <url> failed"), when it
    // isn't the cause itself.
    let outer = e.to_string();
    let place = if e.chain().count() > 1 {
        redact_urls(&outer)
    } else {
        String::new()
    };
    let mut text = cause.clone();
    if !place.is_empty() && place != cause {
        let room = max.saturating_sub(cause.chars().count() + 3);
        if room >= 8 {
            let mut p: String = place.chars().take(room).collect();
            if place.chars().count() > room {
                p.pop();
                p.push('…');
            }
            text = format!("{cause} ({p})");
        }
    }
    text.chars().take(max).collect()
}

/// An error as the user is shown it (issue #671): its cause in words, never
/// a request's URL or an id, at most `max` characters. A throttle says how
/// long the service asked to wait; a network failure, a refusal and a
/// service's own failure say which. The details are the log's (error_detail).
pub fn display_error(e: &anyhow::Error, max: usize) -> String {
    let text = if let Some(h) = e.chain().find_map(|c| c.downcast_ref::<HttpError>()) {
        match h.status {
            429 => match h.retry_after {
                Some(w) => format!("{BUSY} and asked to wait {}", wait_words(w)),
                None => BUSY.to_string(),
            },
            401 => "Your sign-in has expired".to_string(),
            403 => "You don't have access to this".to_string(),
            404 => "This isn't available".to_string(),
            408 | 504 => SLOW.to_string(),
            s if s >= 500 => format!("{PROBLEM} (HTTP {s})"),
            s => format!("The service refused the request (HTTP {s})"),
        }
    } else if let Some(r) = e.chain().find_map(|c| c.downcast_ref::<reqwest::Error>()) {
        if r.is_timeout() {
            TIMED_OUT.to_string()
        } else if r.is_connect() {
            NO_CONNECTION.to_string()
        } else {
            CONNECTION_FAILED.to_string()
        }
    } else {
        // Anything else: its own words, URLs left out (or its contexts and
        // cause when it names none, as before).
        let whole = format!("{e:#}");
        if whole.contains("http://") || whole.contains("https://") {
            strip_urls(&e.root_cause().to_string())
        } else {
            whole
        }
    };
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(max)
        .collect()
}

// What display_error says for a failure that passes with time (a throttle,
// the network, the service's own trouble): is_passing_error tells them.
const BUSY: &str = "The service is busy (too many requests)";
const SLOW: &str = "The service didn't answer in time";
const PROBLEM: &str = "The service had a problem";
const TIMED_OUT: &str = "The connection timed out";
const NO_CONNECTION: &str = "Couldn't connect to the service";
const CONNECTION_FAILED: &str = "The connection failed";

/// Whether a text display_error gave is a failure that passes with time (a
/// throttle, the network, the service's own trouble): one a later request
/// that works shows to be over (the app-wide line clears then). One about
/// the request itself (a refusal, no access, a sign-in) isn't (Codex on
/// #694: a mute that failed was cleared by the list read after it).
pub fn is_passing_error(text: &str) -> bool {
    [
        BUSY,
        SLOW,
        PROBLEM,
        TIMED_OUT,
        NO_CONNECTION,
        CONNECTION_FAILED,
    ]
    .iter()
    .any(|p| text.starts_with(p))
}

/// A wait in words: "45 s", "2 min 55 s".
fn wait_words(w: std::time::Duration) -> String {
    let s = w.as_secs().max(1);
    if s < 60 {
        format!("{s} s")
    } else if s.is_multiple_of(60) {
        format!("{} min", s / 60)
    } else {
        format!("{} min {} s", s / 60, s % 60)
    }
}

/// `text` without its http(s) URLs (and the space before each).
fn strip_urls(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("http") {
        let tail = &rest[at..];
        if !(tail.starts_with("https://") || tail.starts_with("http://")) {
            out.push_str(&rest[..at + 4]);
            rest = &rest[at + 4..];
            continue;
        }
        let end = tail
            .find(|c: char| c.is_whitespace() || c == ')' || c == '"' || c == '\'')
            .unwrap_or(tail.len());
        out.push_str(rest[..at].trim_end());
        rest = &tail[end..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Every http(s) URL in `text` shortened and redacted (display_url).
fn redact_urls(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("http") {
        let tail = &rest[at..];
        if !(tail.starts_with("https://") || tail.starts_with("http://")) {
            out.push_str(&rest[..at + 4]);
            rest = &rest[at + 4..];
            continue;
        }
        let end = tail
            .find(|c: char| c.is_whitespace() || c == ')' || c == '"' || c == '\'')
            .unwrap_or(tail.len());
        out.push_str(&rest[..at]);
        out.push_str(&display_url(&tail[..end]));
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Whether `e` is a throttle (HTTP 429) under whatever context wraps it:
/// a service's answer, or the shared chat-service gate refusing at once
/// (whose error a caller such as `chat_get` wraps, so its outer text
/// doesn't say 429).
pub fn is_throttled(e: &anyhow::Error) -> bool {
    match e.chain().find_map(|c| c.downcast_ref::<HttpError>()) {
        Some(h) => h.status == 429,
        None => format!("{e:#}").contains("HTTP 429"),
    }
}

/// How long to wait before asking again after the error `e`: for a
/// throttled request (HTTP 429), the `Retry-After` it gave, else
/// `fallback`. `None` for any other error, or for a wait longer than
/// [`MAX_RETRY_AFTER`].
pub fn throttle_wait(
    e: &anyhow::Error,
    fallback: std::time::Duration,
) -> Option<std::time::Duration> {
    match e.chain().find_map(|c| c.downcast_ref::<HttpError>()) {
        Some(h) if h.status == 429 => Some(h.retry_after.unwrap_or(fallback)),
        Some(_) => None,
        // An error that only quotes one in its text.
        None => format!("{e:#}").contains("HTTP 429").then_some(fallback),
    }
    .filter(|w| *w <= MAX_RETRY_AFTER)
}

/// Teams' HTTP layer waits and asks again when a service throttles a
/// request (HTTP 429): as long as its `Retry-After` says (Teams'
/// HttpThrottleHandler), or 2, 4 and 8 s apart when it says nothing; up
/// to three more times.
pub async fn retry_throttled<T, F, Fut>(mut f: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let mut fallback = std::time::Duration::from_secs(2);
    for _ in 0..3 {
        match f().await {
            Err(e) => match throttle_wait(&e, fallback) {
                Some(wait) => {
                    tracing::info!(
                        wait_ms = wait.as_millis() as u64,
                        "throttled (429): asking again"
                    );
                    tokio::time::sleep(wait).await;
                    fallback *= 2;
                }
                None => return Err(e),
            },
            r => return r,
        }
    }
    f().await
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A refused request's error (logged, shown) names the address, never
    /// its query: a search's words or a file's name stay out of the log.
    #[test]
    fn a_refused_requests_error_leaves_out_the_query() {
        let e = HttpError {
            status: 400,
            url: "https://graph.microsoft.com/v1.0/users?$search=\"displayName:ann\"&$top=5".into(),
            body: "Bad request".into(),
            retry_after: None,
        };
        let shown = e.to_string();
        assert_eq!(
            shown,
            "HTTP 400 for https://graph.microsoft.com/v1.0/users: Bad request"
        );
        assert_eq!(no_query("https://x.test/a/b"), "https://x.test/a/b");
        assert_eq!(no_query("https://x.test/a?q=1"), "https://x.test/a");
    }

    #[test]
    fn the_desktop_app_words_a_missing_sign_in_without_teams_cli() {
        // The TUI and teams-cli keep theirs.
        for signed_in in [false, true] {
            assert_eq!(
                no_refresh_token_message(false, signed_in),
                "Token expired and no refresh token. Run 'teams-cli login'."
            );
        }
        // The desktop app: a fresh profile isn't "expired".
        assert_eq!(no_refresh_token_message(true, false), "Not signed in.");
        let expired = no_refresh_token_message(true, true);
        assert!(
            expired.contains("expired") && !expired.contains("teams-cli"),
            "{expired}"
        );
    }

    fn throttled(retry_after: Option<Duration>) -> anyhow::Error {
        anyhow::Error::new(HttpError {
            status: 429,
            url: "https://chat/v1/threads/19:x@thread.v2".into(),
            body: "API calls quota exceeded! 20Per10Secs".into(),
            retry_after,
        })
        .context("Group members unavailable")
    }

    /// TASK-0728 (Codex on #457): a throttle is one under any context, as
    /// a gate refusal wrapped by chat_get; other errors aren't.
    #[test]
    fn a_wrapped_throttle_is_still_a_throttle() {
        let e = throttled(None).context("Chat GET https://chat/x failed");
        assert!(!e.to_string().contains("HTTP 429"));
        assert!(is_throttled(&e));
        assert!(is_throttled(&anyhow::anyhow!("HTTP 429 Too Many Requests")));
        let other = anyhow::Error::new(HttpError {
            status: 503,
            url: "https://chat/x".into(),
            body: String::new(),
            retry_after: None,
        })
        .context("Chat GET https://chat/x failed");
        assert!(!is_throttled(&other));
        assert!(!is_throttled(&anyhow::anyhow!("connection reset")));
    }

    #[test]
    fn throttled_requests_wait_as_the_service_says() {
        let fallback = Duration::from_secs(2);
        let e = throttled(Some(Duration::from_secs(7)));
        assert_eq!(throttle_wait(&e, fallback), Some(Duration::from_secs(7)));
        // The error reads as it always has.
        assert!(format!("{e:#}").contains("HTTP 429 for https://chat/"));
        assert_eq!(throttle_wait(&throttled(None), fallback), Some(fallback));
        // Longer than Teams would wait: fails now.
        assert_eq!(
            throttle_wait(&throttled(Some(Duration::from_secs(600))), fallback),
            None
        );
        let other = anyhow::Error::new(HttpError {
            status: 404,
            url: String::new(),
            body: String::new(),
            retry_after: None,
        });
        assert_eq!(throttle_wait(&other, fallback), None);
        assert_eq!(
            throttle_wait(&anyhow::anyhow!("HTTP 429 for x: busy"), fallback),
            Some(fallback)
        );
    }

    #[test]
    fn retry_after_is_read_in_seconds() {
        let mut h = reqwest::header::HeaderMap::new();
        assert_eq!(retry_after(&h), None);
        h.insert(reqwest::header::RETRY_AFTER, "3".parse().unwrap());
        assert_eq!(retry_after(&h), Some(Duration::from_secs(3)));
        h.insert(reqwest::header::RETRY_AFTER, "0.5".parse().unwrap());
        assert_eq!(retry_after(&h), Some(Duration::from_millis(500)));
        h.insert(reqwest::header::RETRY_AFTER, "soon".parse().unwrap());
        assert_eq!(retry_after(&h), None);
        // The chat service's throttle: no wait given.
        h.insert(reqwest::header::RETRY_AFTER, "0".parse().unwrap());
        assert_eq!(retry_after(&h), None);
    }

    #[test]
    fn a_huge_retry_after_does_not_panic() {
        // `Duration::from_secs_f64(1e20)` panicked (TASK-0456).
        let day = Duration::from_secs(24 * 60 * 60);
        let mut h = reqwest::header::HeaderMap::new();
        for v in ["1e20", "inf", "18446744073709551615", "1e15"] {
            h.insert(reqwest::header::RETRY_AFTER, v.parse().unwrap());
            let wait = retry_after(&h).unwrap();
            assert_eq!(wait, day, "{v}");
            // A wait is added to now (chat_sync's retry time).
            let _ = std::time::Instant::now() + wait;
        }
        for v in ["NaN", "-1e20", "-inf"] {
            h.insert(reqwest::header::RETRY_AFTER, v.parse().unwrap());
            assert_eq!(retry_after(&h), None, "{v}");
        }
        assert_eq!(
            throttle_wait(&throttled(Some(day)), Duration::from_secs(2)),
            None
        );
    }

    #[tokio::test]
    async fn throttled_reads_are_asked_again() {
        let tries = std::cell::Cell::new(0);
        let r = retry_throttled(|| {
            tries.set(tries.get() + 1);
            let n = tries.get();
            async move {
                if n < 3 {
                    Err(throttled(Some(Duration::ZERO)))
                } else {
                    Ok(n)
                }
            }
        })
        .await;
        assert_eq!(r.unwrap(), 3);
        // Other errors aren't.
        tries.set(0);
        let r: Result<()> = retry_throttled(|| {
            tries.set(tries.get() + 1);
            async { Err(anyhow::anyhow!("HTTP 403 for x: no")) }
        })
        .await;
        assert!(r.is_err());
        assert_eq!(tries.get(), 1);
    }

    /// Issue #671: the chat-service gate refusing a chat open, as the log
    /// keeps it: the cause first, the URL shortened with its ids redacted,
    /// nothing cut before the cause.
    #[test]
    fn an_error_in_the_log_has_its_cause_first_with_the_url_shortened_and_redacted() {
        let url = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/19%3A6d498bd5-0ea3-48c9-8c67-071cff52b49f_b4f409f5-e27b-4061-9648-49d387757906%40unq.gbl.spaces/messages?view=msnp24Equivalent|supportsMessageProperties&pageSize=200&startTime=1";
        let refusal = anyhow::Error::new(HttpError {
            status: 429,
            url: url.into(),
            body: "throttled: the chat service asked to wait 175 s more".into(),
            retry_after: Some(Duration::from_secs(175)),
        })
        .context(format!("Chat GET {url} failed"));
        let shown = error_detail(&refusal, 200);
        assert!(
            shown.starts_with("throttled by the service (it asked to wait 175 s)"),
            "{shown}"
        );
        assert!(
            shown.contains(
                "amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/19:…/messages"
            ),
            "{shown}"
        );
        for id in ["6d498bd5", "b4f409f5", "%3A", "pageSize"] {
            assert!(!shown.contains(id), "{id} in {shown}");
        }
        assert!(shown.chars().count() <= 200);
        // A tight limit cuts the place, never the cause.
        let short = error_detail(&refusal, 60);
        assert!(
            short.starts_with("throttled by the service (it asked to wait 175 s)"),
            "{short}"
        );
        assert!(short.chars().count() <= 60);
        // Another status: its own short text.
        let gone = anyhow::Error::new(HttpError {
            status: 503,
            url: url.into(),
            body: "Service Unavailable".into(),
            retry_after: None,
        })
        .context(format!("Chat GET {url} failed"));
        assert!(error_detail(&gone, 200).starts_with("HTTP 503: Service Unavailable ("));
        // An error without a context is its own (redacted) text.
        let plain = anyhow::anyhow!(
            "no route to https://h.example/v1/users/8:orgid:2c3a7b1e-1d3c-4f9e-9f3e-0a1b2c3d4e5f/x"
        );
        assert_eq!(
            error_detail(&plain, 200),
            "no route to h.example/v1/users/8:orgid:…/x"
        );
    }

    /// Issue #671 (Randy's 0.6.0 banner: "Chat GET https://…/conversations/
    /// 19%3A…", clipped before its cause): what the user is shown names the
    /// cause in words, never a request's URL or an id.
    #[test]
    fn an_error_as_the_user_sees_it_is_its_cause_in_words() {
        let url = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/19%3A6d498bd5-0ea3-48c9-8c67-071cff52b49f_b4f409f5-e27b-4061-9648-49d387757906%40unq.gbl.spaces/messages?view=msnp24Equivalent&pageSize=200";
        let http = |status: u16, wait: Option<u64>| {
            anyhow::Error::new(HttpError {
                status,
                url: url.into(),
                body: "throttled: the chat service asked to wait 175 s more".into(),
                retry_after: wait.map(Duration::from_secs),
            })
            .context(format!("Chat GET {url} failed"))
        };
        assert_eq!(
            display_error(&http(429, Some(175)), 200),
            "The service is busy (too many requests) and asked to wait 2 min 55 s"
        );
        assert_eq!(
            display_error(&http(429, Some(40)), 200),
            "The service is busy (too many requests) and asked to wait 40 s"
        );
        assert_eq!(
            display_error(&http(401, None), 200),
            "Your sign-in has expired"
        );
        assert_eq!(
            display_error(&http(503, None), 200),
            "The service had a problem (HTTP 503)"
        );
        assert_eq!(
            display_error(&http(400, None), 200),
            "The service refused the request (HTTP 400)"
        );
        let plain = anyhow::anyhow!(
            "no route to https://h.example/v1/users/8:orgid:2c3a7b1e-1d3c-4f9e-9f3e-0a1b2c3d4e5f/x"
        )
        .context("Chat GET https://h.example/v1/users/ME/conversations/19%3Ax%40thread.v2 failed");
        assert_eq!(display_error(&plain, 200), "no route to");
        for e in [http(429, Some(175)), http(503, None), plain] {
            let shown = display_error(&e, 200);
            for leak in [
                "http",
                "amer.ng",
                "conversations",
                "19:",
                "19%3A",
                "6d498bd5",
                "8:orgid",
            ] {
                assert!(!shown.contains(leak), "{leak} in {shown}");
            }
        }
        // An error naming no URL reads as before.
        let e = anyhow::anyhow!("root cause").context("Couldn't load");
        assert_eq!(display_error(&e, 200), "Couldn't load: root cause");
        // Which pass with time (the app-wide line clears once a request
        // works): a throttle, the service's trouble; not a refusal.
        assert!(is_passing_error(&display_error(&http(429, Some(40)), 200)));
        assert!(is_passing_error(&display_error(&http(503, None), 200)));
        assert!(!is_passing_error(&display_error(&http(400, None), 200)));
        assert!(!is_passing_error(&display_error(&http(401, None), 200)));
        assert!(!is_passing_error("Couldn't mute the chat"));
    }

    #[test]
    fn display_urls_keep_the_place_and_drop_the_ids() {
        assert_eq!(
            display_url(
                "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/48:mentions/messages?view=x"
            ),
            "amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/48:mentions/messages"
        );
        assert_eq!(
            display_url(
                "https://h/v1/threads/19:abcdefabcdefabcdefabcdef@thread.v2/consumptionhorizons"
            ),
            "h/v1/threads/19:…/consumptionhorizons"
        );
        assert_eq!(
            display_url(
                "https://h/v1/users/ME/conversations/19:x@unq.gbl.spaces/messages/1797341555350"
            ),
            "h/v1/users/ME/conversations/19:…/messages/…"
        );
        assert_eq!(display_url("not a url"), "…");
    }

    /// Issue #671: one 429's Retry-After holds the gate at most Teams'
    /// 144 s (it was read as up to a day), so chats can't stay unloadable.
    #[test]
    fn a_long_retry_after_closes_the_gate_for_at_most_144_s() {
        let url = "https://gate-cap-test.invalid/v1/users/ME/conversations";
        chat_gate::note(url, 429, Some(Duration::from_secs(3600)));
        let left = chat_gate::remaining(url);
        assert!(left <= Duration::from_secs(144), "{left:?}");
        assert!(left > Duration::from_secs(140), "{left:?}");
        chat_gate::note(url, 200, None);
    }
}

#[cfg(test)]
#[path = "client_net_tests.rs"]
mod net_tests;
