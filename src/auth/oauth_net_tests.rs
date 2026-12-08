//! Sign-in, refresh and minted tokens against the local HTTPS test server
//! standing in for Azure AD and Teams' authsvc. The thread's test
//! configuration stands in for the profile ([`MockServer::sign_in`]), so
//! what a refresh or sign-in saves is read back from it.
//!
//! These tests share the process's refresh lock and sign-in session, so
//! they run one at a time ([`ONE_AT_A_TIME`]). Sign-out paths (which also
//! clear the desktop's kept files and keyring entry) are not run here.

use super::*;
use crate::test_support::{MockServer, Reply, signed_in_config};
use serde_json::json;

pub(crate) static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) const WORK_TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
const WEB_TOKEN: &str = "https://login.microsoftonline.com/organizations/oauth2/v2.0/token";
const LIVE_TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const AUTHZ: &str = "https://teams.microsoft.com/api/authsvc/v1.0/authz";
const AUTHZ_PERSONAL: &str = "https://teams.live.com/api/auth/v2.0/authz/consumer";

/// A form body's fields.
fn form(r: &crate::test_support::Request) -> std::collections::HashMap<String, String> {
    url::form_urlencoded::parse(&r.body).into_owned().collect()
}

/// Azure AD's token endpoint: a token named after the scope it was asked
/// for (`at:<first scope word>`), and a rotated refresh token.
pub(crate) fn token_endpoint(server: &MockServer, url: &str) {
    let n = std::sync::atomic::AtomicUsize::new(0);
    server.on("POST", url, move |r| {
        let f = form(r);
        let scope = f.get("scope").cloned().unwrap_or_default();
        let first = scope.split(' ').next().unwrap_or_default().to_string();
        let i = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Reply::json(
            200,
            json!({
                "access_token": format!("at:{first}"),
                "refresh_token": format!("rt{i}"),
                "expires_in": 3599,
            }),
        )
    });
}

pub(crate) fn authz(server: &MockServer) {
    server.json(
        "POST",
        AUTHZ,
        200,
        json!({
            "tokens": {"skypeToken": "new-skype", "expiresIn": 86399},
            "regionGtms": {"chatService": "https://emea.ng.msg.teams.microsoft.com"},
            "licenseDetails": {"isFreemium": false},
        }),
    );
}

fn expired() -> Option<crate::auth::StoredToken> {
    Some(crate::auth::StoredToken {
        token: "old".into(),
        expires_at: Some(1),
    })
}

fn scopes(server: &MockServer, url: &str) -> Vec<String> {
    server
        .requests_to(url)
        .iter()
        .map(|r| form(r).remove("scope").unwrap_or_default())
        .collect()
}

#[tokio::test]
async fn a_work_refresh_renews_every_token_and_the_region() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    token_endpoint(&server, WORK_TOKEN);
    authz(&server);

    assert!(refresh().await.unwrap());

    let saved = server.saved_config().unwrap();
    assert_eq!(
        saved.get_access_token().unwrap().token,
        "at:https://api.spaces.skype.com/.default"
    );
    assert_eq!(saved.get_skype_token().unwrap().token, "new-skype");
    assert_eq!(
        saved.get_graph_token().unwrap().token,
        "at:https://graph.microsoft.com/.default"
    );
    assert_eq!(
        saved.get_ic3_token().unwrap().token,
        "at:https://ic3.teams.office.com/.default"
    );
    assert!(
        saved
            .get_recorder_token()
            .unwrap()
            .token
            .starts_with("at:4580fd1d")
    );
    assert_eq!(
        saved.get_region_gtms().unwrap()["chatService"],
        "https://emea.ng.msg.teams.microsoft.com"
    );
    assert_eq!(saved.get_license_details().unwrap()["isFreemium"], false);
    // Each audience is minted from the refresh token the last answer gave.
    assert_eq!(saved.get_refresh_token().as_deref(), Some("rt0"));

    let sent = server.requests_to(WORK_TOKEN);
    assert_eq!(sent.len(), 4);
    let first = form(&sent[0]);
    assert_eq!(first["grant_type"], "refresh_token");
    assert_eq!(first["refresh_token"], "test-refresh");
    assert_eq!(first["client_id"], AuthConfig::work().client_id);
    assert_eq!(first["scope"], SKYPE_SCOPE);
    // A device-code (native) client sends no Origin.
    assert_eq!(sent[0].header("origin"), None);
    assert_eq!(
        scopes(&server, WORK_TOKEN)[1..],
        [GRAPH_SCOPE, IC3_SCOPE, RECORDER_SCOPE]
    );
    let exchange = &server.requests_to(AUTHZ)[0];
    assert_eq!(
        exchange.header("authorization"),
        Some("Bearer at:https://api.spaces.skype.com/.default")
    );
}

#[tokio::test]
async fn a_secondary_token_that_cant_be_had_leaves_the_old_one() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    token_endpoint(&server, WORK_TOKEN);
    authz(&server);
    // Graph's mint fails; the others go through.
    server.on("POST", WORK_TOKEN, {
        let n = std::sync::atomic::AtomicUsize::new(0);
        move |r| {
            let f = form(r);
            if f["scope"] == GRAPH_SCOPE {
                return Reply::json(
                    400,
                    json!({"error": "invalid_scope", "error_description": "AADSTS70011: bad"}),
                );
            }
            let i = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Reply::json(
                200,
                json!({"access_token": format!("ok{i}"), "refresh_token": "r", "expires_in": 60}),
            )
        }
    });
    server.json("POST", AUTHZ, 500, json!({"error": "down"}));

    assert!(refresh().await.unwrap());
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.get_access_token().unwrap().token, "ok0");
    // The Skype exchange and Graph failed: the earlier tokens stay.
    assert_eq!(saved.get_skype_token().unwrap().token, "test-skype");
    assert_eq!(saved.get_graph_token().unwrap().token, "test-graph");
    assert_eq!(saved.get_ic3_token().unwrap().token, "ok1");
}

#[tokio::test]
async fn a_failed_primary_refresh_saves_nothing() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        WORK_TOKEN,
        503,
        json!({"error": "temporarily_unavailable", "error_description": "try later"}),
    );
    let e = refresh().await.unwrap_err();
    assert!(
        format!("{e:#}").contains("temporarily_unavailable"),
        "{e:#}"
    );
    // The answer's text isn't a token, but nothing else leaks either.
    assert!(!format!("{e:#}").contains("test-refresh"));
    let kept = server.saved_config().unwrap();
    assert_eq!(kept.get_access_token().unwrap().token, "test-access");
    assert_eq!(kept.get_refresh_token().as_deref(), Some("test-refresh"));
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn refresh_expired_renews_only_when_a_token_has_lapsed() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, WORK_TOKEN);
    authz(&server);

    // Every token current: nothing to do.
    server.sign_in();
    assert!(!needs_refresh(&signed_in_config()));
    assert!(refresh_expired().await.unwrap());
    assert!(server.requests().is_empty());

    // No refresh token: nothing can be done.
    let mut c = signed_in_config();
    c.refresh_token = None;
    c.graph_token = expired();
    server.sign_in_with(c);
    assert!(!refresh_expired().await.unwrap());
    assert!(!has_credentials());
    assert!(server.requests().is_empty());

    // A lapsed Graph token: a work account renews them all.
    let mut c = signed_in_config();
    c.graph_token = expired();
    assert!(needs_refresh(&c));
    server.sign_in_with(c);
    assert!(has_credentials());
    assert!(refresh_expired().await.unwrap());
    assert_eq!(server.requests_to(WORK_TOKEN).len(), 4);
    assert_eq!(
        server
            .saved_config()
            .unwrap()
            .get_graph_token()
            .unwrap()
            .token,
        "at:https://graph.microsoft.com/.default"
    );
}

#[tokio::test]
async fn a_work_accounts_skype_token_counts_only_once_it_has_one() {
    let mut c = signed_in_config();
    c.skype_token = None;
    assert!(!needs_refresh(&c));
    c.skype_token = expired();
    assert!(needs_refresh(&c));
    // A personal account needs its Skype token.
    let mut p = signed_in_config();
    p.auth_flow = Some(super::super::TEAMS_LIVE_FLOW.into());
    p.skype_token = None;
    assert!(needs_refresh(&p));
}

fn personal_config() -> Config {
    let mut c = signed_in_config();
    c.auth_flow = Some(super::super::TEAMS_LIVE_FLOW.into());
    c
}

#[tokio::test]
async fn a_personal_account_renews_only_its_lapsed_tokens_and_keeps_the_rotated_one() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, LIVE_TOKEN);
    let mut c = personal_config();
    c.graph_token = expired();
    server.sign_in_with(c);

    assert!(refresh_expired().await.unwrap());

    // Only Graph was minted, from Teams free's client, from its origin.
    let sent = server.requests_to(LIVE_TOKEN);
    assert_eq!(sent.len(), 1);
    let f = form(&sent[0]);
    assert_eq!(f["scope"], PERSONAL_GRAPH_SCOPE);
    assert_eq!(f["client_id"], crate::auth::spa::PERSONAL_CLIENT_ID);
    assert_eq!(
        sent[0].header("origin"),
        Some(crate::auth::spa::PERSONAL_ORIGIN)
    );
    let saved = server.saved_config().unwrap();
    assert_eq!(
        saved.get_graph_token().unwrap().token,
        "at:https://graph.microsoft.com/.default"
    );
    assert_eq!(saved.get_refresh_token().as_deref(), Some("rt0"));
    assert_eq!(saved.get_skype_token().unwrap().token, "test-skype");
}

#[tokio::test]
async fn a_personal_refresh_renews_the_skype_token_through_the_consumer_authz() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, LIVE_TOKEN);
    server.json(
        "POST",
        AUTHZ_PERSONAL,
        200,
        json!({
            "skypeToken": {"skypetoken": "p-skype", "expiresIn": 28799, "skypeid": "live:.cid.abc"},
            "regionGtms": {"chatServiceAfd": "https://teams.live.com/api/chatsvc/consumer"},
        }),
    );
    let mut c = personal_config();
    c.set_identity(crate::identity::AccountIdentity {
        kind: crate::identity::AccountKind::Personal,
        mri: "8:live:.cid.0abc".into(),
        object_id: "00000000-0000-0000-0000-000000000abc".into(),
        tenant_id: None,
        display_name: None,
        upn: None,
    });
    server.sign_in_with(c);

    assert!(refresh().await.unwrap());

    assert_eq!(
        scopes(&server, LIVE_TOKEN),
        [
            format!(
                "{} offline_access",
                crate::auth::skype::PERSONAL_AUTHZ_SCOPE
            ),
            PERSONAL_MT_SCOPE.to_string(),
            PERSONAL_GRAPH_SCOPE.to_string(),
        ]
    );
    // The rotated refresh token is used for the next mint.
    let sent = server.requests_to(LIVE_TOKEN);
    assert_eq!(form(&sent[1])["refresh_token"], "rt0");
    assert_eq!(form(&sent[2])["refresh_token"], "rt1");
    let exchange = &server.requests_to(AUTHZ_PERSONAL)[0];
    // It had a Skype token: a renewal.
    assert_eq!(exchange.header("ms-teams-authz-type"), Some("TokenRefresh"));
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.get_skype_token().unwrap().token, "p-skype");
    assert_eq!(saved.get_refresh_token().as_deref(), Some("rt2"));
    // The Skype token's id names the account.
    assert_eq!(saved.identity().unwrap().mri, "8:live:.cid.abc");
    assert_eq!(
        saved.get_access_token().unwrap().token,
        "at:https://mtsvc.fl.teams.microsoft.com/teams.mt.readwrite"
    );
}

#[tokio::test]
async fn a_personal_refresh_fails_without_its_skype_token_but_keeps_the_rotation() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, LIVE_TOKEN);
    server.json("POST", AUTHZ_PERSONAL, 500, json!({"error": "down"}));
    server.sign_in_with(personal_config());

    let e = refresh().await.unwrap_err();
    assert!(
        format!("{e:#}").contains("Skype token exchange failed"),
        "{e:#}"
    );
    // The refresh token used is spent: the new one is kept.
    assert_eq!(
        server
            .saved_config()
            .unwrap()
            .get_refresh_token()
            .as_deref(),
        Some("rt0")
    );
}

#[tokio::test]
async fn minted_tokens_are_kept_until_asked_fresh() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, WORK_TOKEN);
    server.sign_in();

    let scope = "https://outlook.office.com/.default";
    let (t, exp) = access_token_expiring(scope).await.unwrap();
    assert_eq!(t, format!("at:{scope}"));
    assert!(exp.is_some_and(|e| e <= 3599));
    assert_eq!(access_token_for(scope).await.unwrap(), t);
    assert_eq!(
        server.requests().len(),
        1,
        "the kept token was minted again"
    );
    let f = form(&server.requests()[0]);
    assert_eq!(f["scope"], format!("{scope} offline_access"));

    access_token_fresh(scope).await.unwrap();
    assert_eq!(server.requests().len(), 2);
    // Another scope is its own token.
    access_token_for("https://substrate.office.com/.default")
        .await
        .unwrap();
    assert_eq!(server.requests().len(), 3);
    forget_minted();
    access_token_for(scope).await.unwrap();
    assert_eq!(server.requests().len(), 4);

    let mut c = signed_in_config();
    c.refresh_token = None;
    server.sign_in_with(c);
    forget_minted();
    assert!(access_token_for(scope).await.is_err());
}

#[tokio::test]
async fn a_personal_mint_saves_the_rotated_refresh_token() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, LIVE_TOKEN);
    server.sign_in_with(personal_config());
    let t = access_token_for("https://api.fl.spaces.skype.com/.default")
        .await
        .unwrap();
    assert_eq!(t, "at:https://api.fl.spaces.skype.com/.default");
    assert_eq!(
        server
            .saved_config()
            .unwrap()
            .get_refresh_token()
            .as_deref(),
        Some("rt0")
    );
}

#[tokio::test]
async fn embedded_apps_get_brokered_tokens_from_the_browser_sign_in_only() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    let e = brokered_token("app-id", "https://app.example", "api://app/.default", None)
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("browser sign-in"), "{e}");

    let mut c = signed_in_config();
    c.auth_flow = Some(super::super::TEAMS_WEB_FLOW.into());
    server.sign_in_with(c);
    let tenant_token = format!(
        "https://login.microsoftonline.com/{}/oauth2/v2.0/token",
        crate::test_support::TENANT
    );
    server.json(
        "POST",
        &tenant_token,
        200,
        json!({"access_token": "app-at", "id_token": "app-id-token", "expires_in": 3599}),
    );
    let t = brokered_tokens(
        "app-id",
        "https://app.example",
        "api://app/.default",
        Some("{\"c\":1}"),
    )
    .await
    .unwrap();
    assert_eq!(t.access_token, "app-at");
    assert_eq!(t.id_token.as_deref(), Some("app-id-token"));
    assert!(t.refresh_token.is_none());
    // Kept: asked again, no new request; asked fresh, a new one.
    brokered_token(
        "app-id",
        "https://app.example",
        "api://app/.default",
        Some("{\"c\":1}"),
    )
    .await
    .unwrap();
    assert_eq!(server.requests().len(), 1);
    brokered_tokens_fresh(
        "app-id",
        "https://app.example",
        "api://app/.default",
        Some("{\"c\":1}"),
    )
    .await
    .unwrap();
    assert_eq!(server.requests().len(), 2);

    let sent = &server.requests()[0];
    assert_eq!(sent.query("client_id").as_deref(), Some("app-id"));
    assert_eq!(
        sent.query("brk_client_id").as_deref(),
        Some(crate::auth::spa::CLIENT_ID)
    );
    assert_eq!(sent.header("origin"), Some(crate::auth::spa::ORIGIN));
    let f = form(sent);
    assert_eq!(
        f["scope"],
        "api://app/.default openid profile offline_access"
    );
    assert_eq!(f["claims"], "{\"c\":1}");
    assert_eq!(f["refresh_token"], "test-refresh");
    assert_eq!(
        f["redirect_uri"],
        crate::auth::spa::app_redirect_uri("https://app.example")
    );
}

#[tokio::test]
async fn a_device_code_sign_in_stores_every_token_and_names_the_missing_ones() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        "https://login.microsoftonline.com/common/oauth2/v2.0/devicecode",
        200,
        json!({
            "device_code": "dc", "user_code": "ABC123",
            "verification_uri": "https://microsoft.com/devicelogin",
            "expires_in": 900, "interval": 1,
        }),
    );
    token_endpoint(&server, WORK_TOKEN);
    authz(&server);
    // IC3 can't be had.
    server.on("POST", WORK_TOKEN, {
        let inner = std::sync::atomic::AtomicUsize::new(0);
        move |r| {
            let f = form(r);
            if f.get("scope").is_some_and(|s| s == IC3_SCOPE) {
                return Reply::json(400, json!({"error": "invalid_scope"}));
            }
            let i = inner.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Reply::json(
                200,
                json!({"access_token": format!("t{i}"), "refresh_token": "rt", "expires_in": 3599}),
            )
        }
    });

    let pending = begin_sign_in().await.unwrap();
    assert_eq!(pending.user_code(), "ABC123");
    assert_eq!(
        pending.verification_uri(),
        "https://microsoft.com/devicelogin"
    );
    let missing = finish_sign_in(pending).await.unwrap();
    assert_eq!(missing, ["IC3"]);

    let poll = form(&server.requests_to(WORK_TOKEN)[0]);
    assert_eq!(
        poll["grant_type"],
        "urn:ietf:params:oauth:grant-type:device_code"
    );
    assert_eq!(poll["device_code"], "dc");
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.auth_flow, None);
    assert_eq!(saved.get_access_token().unwrap().token, "t0");
    assert_eq!(saved.get_skype_token().unwrap().token, "new-skype");
    // The earlier sign-in's IC3 token is not kept (review H3.4).
    assert!(saved.get_ic3_token().is_none());
    assert!(saved.get_graph_token().is_some() && saved.get_recorder_token().is_some());
    assert!(!browser_sign_in());
    assert_eq!(browser_session(), None);
    assert!(!personal_session());
}

#[tokio::test]
async fn a_browser_sign_in_redeems_its_code_from_teams_origin() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    token_endpoint(&server, WEB_TOKEN);
    authz(&server);
    let pending = crate::auth::spa::BrowserSignIn::new(Some("a@b.test"), false);
    let missing = finish_browser_sign_in(&pending, "the-code").await.unwrap();
    assert!(missing.is_empty(), "{missing:?}");

    let redeem = &server.requests_to(WEB_TOKEN)[0];
    let f = form(redeem);
    assert_eq!(f["grant_type"], "authorization_code");
    assert_eq!(f["code"], "the-code");
    assert_eq!(f["code_verifier"], pending.verifier());
    assert_eq!(f["redirect_uri"], crate::auth::spa::REDIRECT_URI);
    assert_eq!(redeem.header("origin"), Some(crate::auth::spa::ORIGIN));
    let saved = server.saved_config().unwrap();
    assert_eq!(
        saved.auth_flow.as_deref(),
        Some(super::super::TEAMS_WEB_FLOW)
    );
    assert!(browser_sign_in());
    assert_eq!(browser_session(), Some(false));

    // A refused code is the caller's error, and the stored sign-in stays.
    server.json(
        "POST",
        WEB_TOKEN,
        400,
        json!({"error": "invalid_request", "error_description": "AADSTS9002313: bad code"}),
    );
    let before = server
        .saved_config()
        .unwrap()
        .get_access_token()
        .unwrap()
        .token;
    let e = finish_browser_sign_in(&pending, "bad").await.unwrap_err();
    assert!(format!("{e:#}").contains("AADSTS9002313"), "{e:#}");
    assert_eq!(
        server
            .saved_config()
            .unwrap()
            .get_access_token()
            .unwrap()
            .token,
        before
    );
}

/// An unsigned JWT with `claims` (the sign-in code reads claims only).
fn jwt(claims: serde_json::Value) -> String {
    use base64::Engine;
    let b = |v: &serde_json::Value| {
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(v.to_string())
    };
    format!("{}.{}.sig", b(&json!({"alg": "none"})), b(&claims))
}

#[tokio::test]
async fn a_personal_browser_sign_in_takes_the_account_from_its_openid_token() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    let id_token = jwt(json!({
        "oid": "00000000-0000-0000-0ca2-738c364862c6",
        "name": "OST Personal",
        "preferred_username": "p@example.test",
    }));
    server.on("POST", LIVE_TOKEN, move |r| {
        let f = form(r);
        if f["grant_type"] == "authorization_code" {
            return Reply::json(
                200,
                json!({"access_token": "x", "refresh_token": "rt-signin", "id_token": id_token}),
            );
        }
        Reply::json(
            200,
            json!({"access_token": format!("at:{}", f["scope"]), "refresh_token": "rt-next"}),
        )
    });
    server.json(
        "POST",
        AUTHZ_PERSONAL,
        200,
        json!({"skypeToken": {"skypetoken": "p-skype", "expiresIn": 28799}}),
    );
    let pending = crate::auth::spa::BrowserSignIn::personal(None, false);
    let missing = finish_browser_sign_in(&pending, "code").await.unwrap();
    assert!(missing.is_empty());

    let saved = server.saved_config().unwrap();
    let me = saved.identity().unwrap();
    assert!(me.is_personal());
    assert_eq!(me.mri, "8:live:.cid.ca2738c364862c6");
    assert_eq!(me.display_name.as_deref(), Some("OST Personal"));
    assert_eq!(
        saved.auth_flow.as_deref(),
        Some(super::super::TEAMS_LIVE_FLOW)
    );
    assert_eq!(saved.get_skype_token().unwrap().token, "p-skype");
    // The earlier (work) account's tokens are gone.
    assert!(saved.get_ic3_token().is_none() && saved.get_recorder_token().is_none());
    // A first sign-in asks the authz for an explicit login.
    assert_eq!(
        server.requests_to(AUTHZ_PERSONAL)[0].header("ms-teams-authz-type"),
        Some("ExplicitLogin")
    );
    assert!(personal_session());
    assert_eq!(browser_session(), Some(true));
}

#[tokio::test]
async fn a_sign_in_without_a_personal_account_in_its_openid_token_is_refused() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        LIVE_TOKEN,
        200,
        json!({"access_token": "x", "refresh_token": "r", "id_token": jwt(json!({"oid": "not-a-guid"}))}),
    );
    let pending = crate::auth::spa::BrowserSignIn::personal(None, false);
    let e = finish_browser_sign_in(&pending, "code").await.unwrap_err();
    assert!(format!("{e}").contains("personal Microsoft account"), "{e}");
    // Nothing was stored over the existing sign-in.
    assert_eq!(
        server
            .saved_config()
            .unwrap()
            .get_access_token()
            .unwrap()
            .token,
        "test-access"
    );
}

#[tokio::test]
async fn login_with_a_valid_sign_in_does_nothing_and_refuses_a_cross_account_device_code() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    // Valid, with every derived token: nothing is sent.
    login(false, false, false).await.unwrap();
    assert!(server.requests().is_empty());
    // A work profile isn't signed in as a personal account.
    let e = login(true, false, true).await.unwrap_err();
    assert!(format!("{e}").contains("work or school account"), "{e}");
    // A browser profile switches to a device code only with the flag.
    let mut c = signed_in_config();
    c.auth_flow = Some(super::super::TEAMS_WEB_FLOW.into());
    server.sign_in_with(c);
    let e = login(true, false, false).await.unwrap_err();
    assert!(format!("{e}").contains("--device-code"), "{e}");
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn login_with_lapsed_tokens_refreshes_instead_of_a_new_sign_in() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, WORK_TOKEN);
    authz(&server);
    let mut c = signed_in_config();
    c.access_token = expired();
    server.sign_in_with(c);
    login(false, false, false).await.unwrap();
    assert_eq!(server.requests_to(WORK_TOKEN).len(), 4);
    assert!(
        server
            .requests_to("https://login.microsoftonline.com/common/oauth2/v2.0/devicecode")
            .is_empty()
    );
    // A valid token without the derived IC3 and recorder tokens refreshes
    // to get them.
    let mut c = signed_in_config();
    c.ic3_token = None;
    server.sign_in_with(c);
    login(false, false, false).await.unwrap();
    assert_eq!(server.requests_to(WORK_TOKEN).len(), 8);
    assert!(server.saved_config().unwrap().get_ic3_token().is_some());
}

#[test]
fn the_session_guards_saves_made_after_it_moved_on() {
    let started = session();
    let mut ran = false;
    // (the session only moves on with a sign-in or sign-out, which these
    // tests don't run concurrently with this one... unless they do: a
    // moved session refuses, which is also what's checked)
    let saved = save_in_session(started, || ran = true);
    assert_eq!(saved, ran);
    assert!(!save_in_session(started.wrapping_sub(1), || panic!("ran")));
}

#[tokio::test]
async fn another_tests_sign_out_keeps_this_tests_minted_tokens() {
    let server = MockServer::start();
    token_endpoint(&server, WORK_TOKEN);
    server.sign_in();
    let scope = "https://outlook.office.com/.default";
    access_token_for(scope).await.unwrap();
    // A test on another thread mints and forgets its own tokens.
    std::thread::spawn(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let other = MockServer::start();
                token_endpoint(&other, WORK_TOKEN);
                other.sign_in();
                let scope = "https://outlook.office.com/.default";
                access_token_for(scope).await.unwrap();
                forget_minted();
                access_token_for(scope).await.unwrap();
                // Its own token was forgotten: minted again.
                assert_eq!(other.requests().len(), 2);
            })
    })
    .join()
    .unwrap();
    // This test's token is still kept.
    access_token_for(scope).await.unwrap();
    assert_eq!(server.requests().len(), 1);
}

/// Licence details fetched apart from a refresh are kept over the stored
/// sign-in as it is when they're saved (a refresh token rotated meanwhile
/// stays), and not at all once the account signed out or in again.
#[tokio::test]
async fn licence_details_are_kept_over_the_current_sign_in_only() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    let started = SESSION.current();
    // A refresh rotated the refresh token after the licence fetch began.
    let mut c = Config::load().unwrap();
    c.set_refresh_token("rotated".into());
    c.save().unwrap();
    assert!(
        save_license_details(started, json!({"isFreemium": true}))
            .await
            .unwrap()
    );
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.get_refresh_token().as_deref(), Some("rotated"));
    assert_eq!(saved.get_license_details().unwrap()["isFreemium"], true);
    // Another session since: nothing is written.
    assert!(
        !save_license_details(started.wrapping_sub(1), json!({"isFreemium": false}))
            .await
            .unwrap()
    );
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.get_license_details().unwrap()["isFreemium"], true);
}
