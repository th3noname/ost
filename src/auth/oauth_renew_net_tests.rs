// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A refresh or sign-in when Azure AD throttles, can't be reached, or
//! answers that the session has ended, against the local HTTPS test
//! server: what is kept, what is named as missing, and what ends the
//! sign-in. They share the refresh lock and sign-in session with
//! oauth_net_tests, so they take its [`ONE_AT_A_TIME`] lock.

use super::net_tests::{ONE_AT_A_TIME, WORK_TOKEN, token_endpoint};
use super::*;
use crate::test_support::{MockServer, Reply, signed_in_config};
use serde_json::json;

const LIVE_TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const AUTHZ: &str = "https://teams.microsoft.com/api/authsvc/v1.0/authz";
const AUTHZ_PERSONAL: &str = "https://teams.live.com/api/auth/v2.0/authz/consumer";

fn scope_of(r: &crate::test_support::Request) -> String {
    url::form_urlencoded::parse(&r.body)
        .find(|(k, _)| k == "scope")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

/// Throttled, as Azure AD throttles a token request.
fn throttled() -> Reply {
    Reply::json(
        429,
        json!({"error": "temporarily_unavailable",
            "error_description": "AADSTS90055: too many requests"}),
    )
    .header("Retry-After", "30")
}

/// Refused: the session ended (a personal account's refresh token spent
/// or revoked).
fn refused() -> Reply {
    Reply::json(
        400,
        json!({"error": "invalid_grant",
            "error_description": "AADSTS70000: the grant is expired or revoked"}),
    )
}

/// A token endpoint that answers each scope's request with `reply` (its
/// scope), and every other with a token named after the scope and a
/// rotated refresh token (`rt0`, `rt1`, ...).
fn token_endpoint_but(
    server: &MockServer,
    url: &str,
    reply: impl Fn(&str) -> Option<Reply> + Send + Sync + 'static,
) {
    let n = std::sync::atomic::AtomicUsize::new(0);
    server.on("POST", url, move |r| {
        let scope = scope_of(r);
        if let Some(r) = reply(&scope) {
            return r;
        }
        let first = scope.split(' ').next().unwrap_or_default().to_string();
        let i = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Reply::json(
            200,
            json!({"access_token": format!("at:{first}"),
                "refresh_token": format!("rt{i}"), "expires_in": 3599}),
        )
    });
}

fn personal_authz(server: &MockServer) {
    server.json(
        "POST",
        AUTHZ_PERSONAL,
        200,
        json!({"skypeToken": {"skypetoken": "p-skype", "expiresIn": 28799}}),
    );
}

fn personal_config() -> Config {
    let mut c = signed_in_config();
    c.auth_flow = Some(super::super::TEAMS_LIVE_FLOW.into());
    c
}

/// A personal account's refresh whose middle tier token is throttled and
/// whose Graph token can't be reached still renews: the Skype token (which
/// everything needs) is new, the two others stay as they were, and the
/// refresh token rotated by the Skype mint is kept (the one used is spent).
#[tokio::test]
async fn a_personal_refresh_throttled_or_offline_for_one_token_keeps_the_rest() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    personal_authz(&server);
    token_endpoint_but(&server, LIVE_TOKEN, |scope| {
        if scope == PERSONAL_MT_SCOPE {
            Some(throttled())
        } else if scope == PERSONAL_GRAPH_SCOPE {
            Some(Reply::hang_up())
        } else {
            None
        }
    });
    server.sign_in_with(personal_config());

    assert!(refresh().await.unwrap());
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.get_skype_token().unwrap().token, "p-skype");
    assert_eq!(saved.get_access_token().unwrap().token, "test-access");
    assert_eq!(saved.get_graph_token().unwrap().token, "test-graph");
    assert_eq!(saved.get_refresh_token().as_deref(), Some("rt0"));
    // Each was asked once: a throttled token isn't asked again at once.
    assert_eq!(server.requests_to(LIVE_TOKEN).len(), 3);
    // Signed in still.
    assert!(!take_sign_in_refused());
}

/// The same tokens, refused because the session ended: the renewal fails,
/// naming which, as an ended session (so the app signs in again) rather
/// than one token left out.
#[tokio::test]
async fn a_personal_refresh_whose_session_ended_fails_as_ended() {
    let _one = ONE_AT_A_TIME.lock().await;
    for (gone, named) in [
        (PERSONAL_MT_SCOPE, "middle tier token"),
        (PERSONAL_GRAPH_SCOPE, "Graph token"),
    ] {
        let server = MockServer::start();
        personal_authz(&server);
        token_endpoint_but(&server, LIVE_TOKEN, move |scope| {
            (scope == gone).then(refused)
        });
        server.sign_in_with(personal_config());
        let mut config = Config::load().unwrap();
        let client = stored_client(&config);

        let e = personal_tokens(&client, &mut config, Renew::All)
            .await
            .unwrap_err();
        assert!(super::super::spa::needs_renewal(&e), "{e:#}");
        assert!(format!("{e:#}").contains(named), "{e:#}");
        // The mints before it rotated the refresh token: the config holds
        // the last one given (for the caller's sign-out or save).
        assert!(config.get_refresh_token().unwrap().starts_with("rt"));
    }
}

/// A personal refresh that asks only for what lapsed, throttled for it,
/// names it as missing and keeps the rest untouched.
#[tokio::test]
async fn a_personal_renewal_of_lapsed_tokens_names_the_one_it_couldnt_get() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint_but(&server, LIVE_TOKEN, |scope| {
        (scope == PERSONAL_GRAPH_SCOPE).then(throttled)
    });
    let mut c = personal_config();
    c.graph_token = Some(crate::auth::StoredToken {
        token: "old-graph".into(),
        expires_at: Some(1),
    });
    server.sign_in_with(c);
    let mut config = Config::load().unwrap();
    let client = stored_client(&config);

    let missing = personal_tokens(&client, &mut config, Renew::Expired)
        .await
        .unwrap();
    assert_eq!(missing, ["Graph"]);
    // Only Graph was asked: the Skype and middle tier tokens are current.
    assert_eq!(server.requests_to(LIVE_TOKEN).len(), 1);
    assert!(server.requests_to(AUTHZ_PERSONAL).is_empty());
    assert_eq!(config.get_skype_token().unwrap().token, "test-skype");
    assert_eq!(config.graph_token.as_ref().unwrap().token, "old-graph");
}

/// A work account's refresh whose IC3 token is throttled and whose
/// recorder token can't be reached keeps the earlier ones (calls and
/// recording keep working on them until they lapse) and saves the rest.
#[tokio::test]
async fn a_work_refresh_keeps_the_ic3_and_recorder_tokens_it_couldnt_renew() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.json(
        "POST",
        AUTHZ,
        200,
        json!({"tokens": {"skypeToken": "new-skype", "expiresIn": 86399}}),
    );
    token_endpoint_but(&server, WORK_TOKEN, |scope| {
        if scope == IC3_SCOPE {
            Some(throttled())
        } else if scope == RECORDER_SCOPE {
            Some(Reply::hang_up())
        } else {
            None
        }
    });
    server.sign_in();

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
    assert_eq!(saved.get_ic3_token().unwrap().token, "test-ic3");
    assert_eq!(saved.get_recorder_token().unwrap().token, "test-recorder");
    assert!(!take_sign_in_refused());
}

/// A refresh with no stored sign-in asks nothing and says so (false).
#[tokio::test]
async fn a_refresh_without_a_sign_in_asks_nothing() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, WORK_TOKEN);
    let mut c = signed_in_config();
    c.refresh_token = None;
    server.sign_in_with(c);
    assert!(!refresh().await.unwrap());
    assert!(server.requests().is_empty());
}

/// A sign-in whose Skype exchange and Graph token fail is still saved,
/// naming both as missing; one whose answer has no refresh token names
/// every token minted from it.
#[tokio::test]
async fn a_sign_in_names_each_token_it_couldnt_get() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", AUTHZ, 503, json!({"error": "unavailable"}));
    token_endpoint_but(&server, WORK_TOKEN, |scope| {
        (scope == GRAPH_SCOPE).then(throttled)
    });
    let client = stored_client(&Config::load().unwrap());
    let tokens = TokenSet {
        access_token: "signed-in".into(),
        refresh_token: Some("rt-new".into()),
        expires_in: Some(3599),
        id_token: None,
        refresh_token_expires_in: None,
    };

    let missing = store_sign_in(&client, &tokens, None).await.unwrap();
    assert_eq!(missing, ["Skype", "Graph"]);
    let saved = server.saved_config().unwrap();
    assert_eq!(saved.get_access_token().unwrap().token, "signed-in");
    assert_eq!(saved.get_refresh_token().as_deref(), Some("rt-new"));
    // The earlier sign-in's tokens are not kept in place of the missing.
    assert!(saved.get_skype_token().is_none());
    assert!(saved.get_graph_token().is_none());
    assert!(saved.get_ic3_token().is_some() && saved.get_recorder_token().is_some());

    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        AUTHZ,
        200,
        json!({"tokens": {"skypeToken": "s", "expiresIn": 86399}}),
    );
    let tokens = TokenSet {
        access_token: "no-refresh".into(),
        refresh_token: None,
        expires_in: Some(3599),
        id_token: None,
        refresh_token_expires_in: None,
    };
    let missing = store_sign_in(&client, &tokens, None).await.unwrap();
    assert_eq!(missing, ["Graph", "IC3", "Recorder"]);
    // Nothing was asked of Azure AD without a refresh token.
    assert!(server.requests_to(WORK_TOKEN).is_empty());
}

/// The web view (Qt WebEngine) is loaded ahead of a browser sign-in's
/// renewal: due within the lead when its refresh token ends within the
/// lead plus the renewal's own hour, or when its end isn't known; never
/// for a sign-in that doesn't renew in a browser.
#[tokio::test]
async fn the_web_view_is_loaded_ahead_of_a_browser_sign_ins_renewal_only() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    let now = now_secs();
    let mut c = signed_in_config();
    c.auth_flow = Some(super::super::TEAMS_WEB_FLOW.into());
    c.refresh_token_ends = Some(now + RENEW_AHEAD_SECS + 600);
    server.sign_in_with(c.clone());
    assert!(!browser_renewal_due());
    assert!(!browser_renewal_due_within(300));
    assert!(browser_renewal_due_within(900));

    c.refresh_token_ends = None;
    server.sign_in_with(c.clone());
    assert!(browser_renewal_due() && browser_renewal_due_within(0));

    // A device-code sign-in renews over HTTPS, never in the web view.
    c.auth_flow = None;
    c.refresh_token_ends = Some(1);
    server.sign_in_with(c);
    assert!(!browser_renewal_due() && !browser_renewal_due_within(u64::MAX));
}

/// A personal account's token asked for in a session that has ended since
/// (signed out, or another account signed in) isn't minted from the
/// stored sign-in, which is now someone else's or none.
#[tokio::test]
async fn a_token_asked_before_a_sign_out_is_not_minted_after_it() {
    let _one = ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    token_endpoint(&server, LIVE_TOKEN);
    server.sign_in_with(personal_config());
    let stale = SESSION.current().wrapping_sub(1);
    let e = mint_rotating("https://x.test/.default offline_access", "x", stale)
        .await
        .unwrap_err();
    assert!(
        format!("{e}").contains("Signed out or signed in again"),
        "{e}"
    );
    assert!(server.requests().is_empty());

    // Throttled in its own session: it fails, naming the token, and the
    // stored refresh token stays (nothing was rotated).
    let server = MockServer::start();
    server.on("POST", LIVE_TOKEN, |_| throttled());
    server.sign_in_with(personal_config());
    let e = mint_rotating(
        "https://x.test/.default offline_access",
        "x",
        SESSION.current(),
    )
    .await
    .unwrap_err();
    assert!(
        format!("{e:#}").contains("Failed to acquire x token"),
        "{e:#}"
    );
    assert_eq!(
        Config::load().unwrap().get_refresh_token().as_deref(),
        Some("test-refresh")
    );
}

/// A sign-out removes the desktop's files for this profile (its kept
/// timelines, queued sends, drafts and answered chat requests), keeps
/// another profile's, and doesn't mind ones that aren't there.
#[test]
fn a_sign_out_removes_only_this_profiles_desktop_files() {
    let dir = std::env::temp_dir().join(format!("ost-sign-out-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (cache, state) = (dir.join("cache"), dir.join("state"));
    for p in ["", "-work2"] {
        std::fs::create_dir_all(cache.join(format!("timelines{p}/x"))).unwrap();
        std::fs::write(cache.join(format!("timelines{p}/x/t.json")), "{}").unwrap();
    }
    std::fs::create_dir_all(&state).unwrap();
    for stem in ["outbox", "drafts", "chat-requests"] {
        for p in ["", "-work2"] {
            std::fs::write(state.join(format!("{stem}{p}.json")), "[]").unwrap();
        }
    }
    // (No drafts for the first account: it's fine.)
    std::fs::remove_file(state.join("drafts.json")).unwrap();

    remove_desktop_account_files(&cache, &state, None);
    assert!(!cache.join("timelines").exists());
    for stem in ["outbox", "drafts", "chat-requests"] {
        assert!(!state.join(format!("{stem}.json")).exists());
        assert!(state.join(format!("{stem}-work2.json")).exists());
    }
    assert!(cache.join("timelines-work2/x/t.json").exists());

    remove_desktop_account_files(&cache, &state, Some("work2"));
    assert!(!cache.join("timelines-work2").exists());
    assert_eq!(std::fs::read_dir(&state).unwrap().count(), 0);
    // Again, with nothing left: no harm.
    remove_desktop_account_files(&cache, &state, Some("work2"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A work account's renewal that Azure AD throttles, or that can't reach
/// it, fails and keeps the sign-in whole: the refresh token and every
/// token stay as they were, and nobody is signed out (only a refused
/// refresh token ends a sign-in).
#[tokio::test]
async fn a_throttled_or_offline_renewal_never_signs_anyone_out() {
    let _one = ONE_AT_A_TIME.lock().await;
    for (what, reply) in [("throttled", throttled()), ("offline", Reply::hang_up())] {
        let server = MockServer::start();
        server.on("POST", WORK_TOKEN, move |_| reply.clone());
        server.sign_in();

        assert!(refresh().await.is_err(), "{what}");
        let kept = server.saved_config().unwrap();
        assert_eq!(
            kept.get_refresh_token().as_deref(),
            Some("test-refresh"),
            "{what}"
        );
        assert_eq!(
            kept.get_access_token().unwrap().token,
            "test-access",
            "{what}"
        );
        assert_eq!(
            kept.get_skype_token().unwrap().token,
            "test-skype",
            "{what}"
        );
        assert!(!take_sign_in_refused(), "{what}");
        // Asked once: the failure isn't retried at once against a
        // throttled service.
        assert_eq!(server.requests_to(WORK_TOKEN).len(), 1, "{what}");
    }
}
