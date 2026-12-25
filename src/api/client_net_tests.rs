// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! [`TeamsClient`]'s requests against the local HTTPS test server: which
//! token each service gets and how, what an error answer becomes, and the
//! media store's two-step uploads.

use super::*;
use crate::identity::{AccountIdentity, AccountKind};
use crate::test_support::{MockServer, Reply, signed_in_config};
use serde_json::json;
use std::time::Duration;

const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations";
const AMS: &str = "https://us-api.asm.skype.com";

fn personal_config() -> Config {
    let mut c = signed_in_config();
    c.set_identity(AccountIdentity {
        kind: AccountKind::Personal,
        mri: "8:live:.cid.123".into(),
        object_id: "00000000-0000-0000-0000-000000000123".into(),
        tenant_id: None,
        display_name: Some("Personal".into()),
        upn: Some("me@example.test".into()),
    });
    c.set_region_gtms(json!({
        "chatService": "https://amer.ng.msg.teams.microsoft.com",
        "chatServiceAfd": "https://teams.live.com/api/chatsvc/consumer/",
    }));
    c
}

#[tokio::test]
async fn graph_requests_carry_the_graph_token_and_their_body() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("GET", &format!("{GRAPH}/me"), 200, json!({"id": "me"}));
    server.json("POST", &format!("{GRAPH}/chats"), 201, json!({"id": "c"}));
    server.json("PATCH", &format!("{GRAPH}/me/x"), 200, json!({}));
    server.json("DELETE", &format!("{GRAPH}/me/x"), 204, json!(null));
    server.json("PUT", &format!("{GRAPH}/drive/f"), 201, json!({}));
    server.json("POST", &format!("{GRAPH}/onenote"), 201, json!({}));

    let me: serde_json::Value = client.graph_get("/me").await.unwrap().json().await.unwrap();
    assert_eq!(me["id"], "me");
    client.graph_post("/chats", &json!({"a": 1})).await.unwrap();
    client.graph_patch("/me/x", &json!({"b": 2})).await.unwrap();
    client.graph_delete("/me/x").await.unwrap();
    client
        .graph_put_bytes("/drive/f", b"bytes".to_vec(), "text/plain")
        .await
        .unwrap();
    client
        .graph_post_raw("/onenote", "application/xhtml+xml", "<html/>".into())
        .await
        .unwrap();
    client
        .graph_get_with("/me", &[("ConsistencyLevel", "eventual")])
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 7);
    for r in &sent {
        assert_eq!(
            r.header("authorization"),
            Some("Bearer test-graph"),
            "{}",
            r.url
        );
    }
    assert_eq!(sent[1].json(), json!({"a": 1}));
    assert_eq!(sent[2].method, "PATCH");
    assert_eq!(sent[2].json(), json!({"b": 2}));
    assert_eq!(sent[3].method, "DELETE");
    assert_eq!(sent[4].text(), "bytes");
    assert_eq!(sent[4].header("content-type"), Some("text/plain"));
    assert_eq!(
        sent[5].header("content-type"),
        Some("application/xhtml+xml")
    );
    assert_eq!(sent[5].text(), "<html/>");
    assert_eq!(sent[6].header("consistencylevel"), Some("eventual"));
}

#[tokio::test]
async fn graph_beta_gets_or_posts_and_patches_with_headers() {
    let server = MockServer::start();
    let client = server.sign_in();
    let beta = "https://graph.microsoft.com/beta";
    server.json("GET", &format!("{beta}/sites/s"), 200, json!({}));
    server.json("POST", &format!("{beta}/sites/s"), 200, json!({}));
    server.json("PATCH", &format!("{beta}/sites/s"), 200, json!({}));
    server.json("PATCH", &format!("{GRAPH}/planner/tasks/t"), 200, json!({}));
    server.json(
        "DELETE",
        &format!("{GRAPH}/planner/tasks/t"),
        204,
        json!(null),
    );

    client.graph_beta("/sites/s", None).await.unwrap();
    client
        .graph_beta("/sites/s", Some(&json!({"q": 1})))
        .await
        .unwrap();
    client
        .graph_beta_patch("/sites/s", &json!({"p": 1}))
        .await
        .unwrap();
    client
        .graph_change_with(
            "/planner/tasks/t",
            Some(&json!({"title": "x"})),
            &[("If-Match", "W/\"1\"")],
        )
        .await
        .unwrap();
    client
        .graph_change_with("/planner/tasks/t", None, &[("If-Match", "W/\"2\"")])
        .await
        .unwrap();

    let sent = server.requests();
    let methods: Vec<_> = sent.iter().map(|r| r.method.as_str()).collect();
    assert_eq!(methods, ["GET", "POST", "PATCH", "PATCH", "DELETE"]);
    assert_eq!(sent[1].json(), json!({"q": 1}));
    assert_eq!(sent[2].json(), json!({"p": 1}));
    assert_eq!(sent[3].header("if-match"), Some("W/\"1\""));
    assert_eq!(sent[3].json(), json!({"title": "x"}));
    assert_eq!(sent[4].header("if-match"), Some("W/\"2\""));
}

#[tokio::test]
async fn a_missing_graph_resource_is_none_and_other_errors_stay_errors() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("GET", &format!("{GRAPH}/gone"), 404, json!({}));
    server.json("GET", &format!("{GRAPH}/here"), 200, json!({"ok": true}));
    server.json(
        "GET",
        &format!("{GRAPH}/broken"),
        500,
        json!({"error": "boom"}),
    );
    assert!(client.graph_get_opt("/gone").await.unwrap().is_none());
    assert!(client.graph_get_opt("/here").await.unwrap().is_some());
    let e = client.graph_get_opt("/broken").await.unwrap_err();
    let h = e.downcast_ref::<HttpError>().expect("an HttpError");
    assert_eq!(h.status, 500);
    assert!(h.body.contains("boom"));
}

#[tokio::test]
async fn error_answers_name_the_status_and_keep_the_wait_the_service_asked_for() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", &format!("{GRAPH}/throttled"), |_| {
        Reply::text(429, "slow down").header("retry-after", "7")
    });
    server.json("GET", &format!("{GRAPH}/denied"), 401, json!({}));

    let e = client.graph_get("/throttled").await.unwrap_err();
    let h = e.downcast_ref::<HttpError>().unwrap();
    assert_eq!(h.status, 429);
    assert_eq!(h.retry_after, Some(Duration::from_secs(7)));
    assert_eq!(h.url, format!("{GRAPH}/throttled"));
    assert_eq!(
        throttle_wait(&e, Duration::from_secs(2)),
        Some(Duration::from_secs(7))
    );
    assert!(format!("{e}").starts_with("HTTP 429 for "));

    let e = client.graph_get("/denied").await.unwrap_err();
    assert!(format!("{e}").contains("401 Unauthorized"), "{e}");
    assert!(e.downcast_ref::<HttpError>().is_none());
}

#[tokio::test]
async fn expired_or_missing_tokens_fail_before_anything_is_sent() {
    let server = MockServer::start();
    let mut config = signed_in_config();
    config.graph_token = Some(crate::auth::StoredToken {
        token: "old".into(),
        expires_at: Some(1),
    });
    config.skype_token = None;
    config.access_token = Some(crate::auth::StoredToken {
        token: "old".into(),
        expires_at: Some(1),
    });
    let client = server.sign_in_with(config);
    assert!(format!("{}", client.graph_get("/me").await.unwrap_err()).contains("expired"));
    assert!(format!("{}", client.chat_get(CHAT).await.unwrap_err()).contains("No Skype token"));
    assert!(
        client
            .access_token_value()
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
    assert!(server.requests().is_empty());

    let mut config = signed_in_config();
    config.skype_token = Some(crate::auth::StoredToken {
        token: "old".into(),
        expires_at: Some(1),
    });
    let client = server.sign_in_with(config);
    assert!(
        client
            .skype_token_value()
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
    assert_eq!(client.access_token_value().unwrap(), "test-access");
}

#[tokio::test]
async fn tokens_only_go_to_microsofts_hosts_for_them() {
    let server = MockServer::start();
    let client = server.sign_in();
    let e = client
        .chat_get("https://evil.example/v1/x")
        .await
        .unwrap_err();
    assert!(
        format!("{e}").contains("Refusing to send credentials"),
        "{e}"
    );
    // The Skype token doesn't go to Graph either.
    let e = client
        .teams_get("https://graph.microsoft.com/v1.0/me")
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("Refusing"), "{e}");
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn each_teams_service_gets_the_skype_token_its_way() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("GET", "https://teams.microsoft.com/api/", 200, json!({}));
    server.json("POST", "https://teams.microsoft.com/api/", 200, json!({}));
    server.json(
        "GET",
        "https://chatsvcagg.teams.microsoft.com/",
        200,
        json!({}),
    );
    server.json(
        "POST",
        "https://chatsvcagg.teams.microsoft.com/",
        409,
        json!({}),
    );
    server.json("GET", CHAT, 200, json!({}));
    server.json("POST", CHAT, 201, json!({}));
    server.json("PUT", CHAT, 200, json!({}));

    client
        .teams_get("https://teams.microsoft.com/api/a")
        .await
        .unwrap();
    client
        .teams_post("https://teams.microsoft.com/api/b", &json!({"x": 1}))
        .await
        .unwrap();
    client
        .csa_get("https://chatsvcagg.teams.microsoft.com/api/v1/teams/users/me")
        .await
        .unwrap();
    // csa_post hands back the answer whatever its status.
    let r = client
        .csa_post(
            "https://chatsvcagg.teams.microsoft.com/api/v1/x",
            &json!({}),
            &[("x-extra", "1")],
        )
        .await
        .unwrap();
    assert_eq!(r.status(), 409);
    client.chat_get(CHAT).await.unwrap();
    client
        .chat_post(CHAT, &json!({"content": "hi"}))
        .await
        .unwrap();
    client
        .chat_post_text(CHAT, "{\"b\":1,\"a\":2}")
        .await
        .unwrap();
    client
        .chat_request(reqwest::Method::PUT, CHAT, &json!({"p": 1}))
        .await
        .unwrap();
    client
        .chat_request_with(reqwest::Method::PUT, CHAT, &json!({}), &[("x-h", "v")])
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(sent[0].header("x-skypetoken"), Some("test-skype"));
    assert_eq!(sent[1].header("x-skypetoken"), Some("test-skype"));
    assert_eq!(sent[1].json(), json!({"x": 1}));
    for csa in &sent[2..4] {
        assert_eq!(csa.header("authorization"), Some("Bearer test-skype"));
        assert_eq!(
            csa.header("x-ms-client-version"),
            Some("1416/1.0.0.2024050301")
        );
    }
    assert_eq!(sent[3].header("x-extra"), Some("1"));
    for chat in &sent[4..] {
        assert_eq!(chat.header("authentication"), Some("skypetoken=test-skype"));
        // A work account sends no Teams free product headers.
        assert_eq!(chat.header("ms-ic3-product"), None);
    }
    assert_eq!(sent[5].json()["content"], "hi");
    // The text body goes as written, keys in their order.
    assert_eq!(sent[6].text(), "{\"b\":1,\"a\":2}");
    assert_eq!(sent[7].method, "PUT");
    assert_eq!(sent[8].header("x-h"), Some("v"));
}

#[tokio::test]
async fn unchecked_chat_posts_return_any_status() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("POST", CHAT, 403, json!({"errorCode": 403}));
    let r = client
        .chat_post_unchecked(CHAT, &json!({}), &[("clientmessageid", "1")])
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(server.requests()[0].header("clientmessageid"), Some("1"));
}

#[tokio::test]
async fn a_personal_account_uses_teams_free_front_door_and_product_headers() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    assert!(client.is_personal());
    assert_eq!(
        client.chat_service_url(),
        "https://teams.live.com/api/chatsvc/consumer"
    );
    server.json(
        "GET",
        "https://teams.live.com/api/chatsvc/consumer/",
        200,
        json!({}),
    );
    client
        .chat_get("https://teams.live.com/api/chatsvc/consumer/v1/users/ME/conversations")
        .await
        .unwrap();
    let sent = &server.requests()[0];
    assert_eq!(sent.header("ms-ic3-product"), Some("tfl"));
    assert_eq!(sent.header("ms-ic3-additional-product"), Some("Sfl"));

    // The middle tier wants the Skype token next to the bearer for a
    // personal account, and only the bearer for a work account.
    let http = client.http().clone();
    let req = client
        .middle_tier_auth(http.get("https://teams.live.com/api/mt/x"), "mt")
        .build()
        .unwrap();
    assert_eq!(req.headers()["authorization"], "Bearer mt");
    assert_eq!(req.headers()["x-skypetoken"], "test-skype");
    let work = TeamsClient::for_tests(signed_in_config());
    let req = work
        .middle_tier_auth(http.get("https://teams.microsoft.com/api/mt/x"), "mt")
        .build()
        .unwrap();
    assert!(req.headers().get("x-skypetoken").is_none());
}

#[tokio::test]
async fn region_endpoints_come_from_the_account_and_must_be_https() {
    let _server = MockServer::start();
    let mut c = signed_in_config();
    c.set_region_gtms(json!({
        "chatService": "https://emea.ng.msg.teams.microsoft.com",
        "middleTier": "https://teams.microsoft.com/api/mt/emea/",
        "ams": "http://insecure.example",
        "amsV2": "https://eu-prod.asyncgw.teams.microsoft.com/",
        "appsSuggestionService": "https://x.teams.microsoft.com/s/",
    }));
    let client = TeamsClient::for_tests(c);
    assert_eq!(
        client.chat_service_url(),
        "https://emea.ng.msg.teams.microsoft.com"
    );
    assert_eq!(
        client.middle_tier_url().as_deref(),
        Some("https://teams.microsoft.com/api/mt/emea")
    );
    assert_eq!(client.ams_url(), None);
    assert_eq!(
        client.ams_v2_url().as_deref(),
        Some("https://eu-prod.asyncgw.teams.microsoft.com")
    );
    assert_eq!(
        client.region_endpoint("appsSuggestionService").as_deref(),
        Some("https://x.teams.microsoft.com/s")
    );
    assert_eq!(client.region_endpoint("nothing"), None);
    // Without regional endpoints: the defaults.
    let bare = TeamsClient::for_tests(Config::default());
    assert_eq!(bare.chat_service_url(), DEFAULT_CHAT_SERVICE);
    assert_eq!(bare.chatsvcagg_url(), CHATSVCAGG);
    assert_eq!(bare.middle_tier_url(), None);
    assert!(bare.display_name().is_none() && bare.self_mri().is_none());
    assert!(!bare.is_personal());
}

#[tokio::test]
async fn the_account_details_come_from_the_config() {
    let _server = MockServer::start();
    let mut c = signed_in_config();
    c.set_license_details(json!({"isFreemium": false}));
    let client = TeamsClient::for_tests(c);
    assert_eq!(client.display_name().as_deref(), Some("Test User"));
    assert_eq!(
        client.user_principal_name().as_deref(),
        Some("test.user@example.test")
    );
    assert_eq!(
        client.object_id().as_deref(),
        Some(crate::test_support::ME_OID)
    );
    assert_eq!(
        client.self_mri(),
        Some(format!("8:orgid:{}", crate::test_support::ME_OID))
    );
    assert_eq!(client.license_details().unwrap()["isFreemium"], false);
    assert!(client.identity().is_some());
}

#[tokio::test]
async fn media_store_downloads_use_its_own_auth_and_respect_a_cap() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", &format!("{AMS}/v1/objects/0-a/views/imgo"), |_| {
        Reply::bytes(200, "image/png", vec![7; 100])
    });
    let url = format!("{AMS}/v1/objects/0-a/views/imgo");
    assert_eq!(client.ams_get(&url).await.unwrap().len(), 100);
    assert_eq!(
        server.requests()[0].header("authorization"),
        Some("skype_token test-skype")
    );
    assert_eq!(client.ams_get_capped(&url, 100).await.unwrap().len(), 100);
    assert!(client.ams_get_capped(&url, 99).await.is_err());
    server.json("GET", &format!("{AMS}/v1/objects/0-b"), 404, json!({}));
    assert!(
        client
            .ams_get(&format!("{AMS}/v1/objects/0-b/views/imgo"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn an_image_upload_creates_the_object_then_puts_its_bytes() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{AMS}/v1/objects/"),
        201,
        json!({"id": "0-eus-d1-abc"}),
    );
    server.json(
        "PUT",
        &format!("{AMS}/v1/objects/0-eus-d1-abc/content/imgpsh"),
        201,
        json!({}),
    );
    let id = client
        .ams_upload_image("19:c@thread.v2", vec![1, 2, 3], "a.png")
        .await
        .unwrap();
    assert_eq!(id, "0-eus-d1-abc");
    let id = client
        .ams_upload_image_attached("19:c@thread.v2", vec![4], "b.png")
        .await
        .unwrap();
    assert_eq!(id, "0-eus-d1-abc");

    let sent = server.requests();
    assert_eq!(sent.len(), 4);
    let create = sent[0].json();
    assert_eq!(create["type"], "pish/image");
    assert_eq!(create["permissions"]["19:c@thread.v2"], json!(["read"]));
    assert_eq!(create["filename"], "a.png");
    assert!(create.get("sharingMode").is_none());
    assert!(
        sent[0]
            .header("user-agent")
            .is_some_and(|ua| ua.contains("Teams/"))
    );
    assert_eq!(sent[1].body, vec![1, 2, 3]);
    assert_eq!(
        sent[1].header("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(sent[2].json()["sharingMode"], "Attached");
    assert_eq!(sent[2].header("x-ams-post-sharing-mode"), Some("Attached"));
    assert_eq!(sent[3].body, vec![4]);
}

#[tokio::test]
async fn an_upload_refuses_an_object_id_that_could_change_the_address() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{AMS}/v1/objects/"),
        201,
        json!({"id": "../../evil"}),
    );
    let e = client
        .ams_upload_image_for("*:tid:t", vec![1], "e.png")
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("Unexpected media object id"));
    assert!(
        client
            .ams_upload_video("19:c@thread.v2", vec![1], vec![2])
            .await
            .is_err()
    );
    // Only the two creates went out, no PUT.
    assert!(server.requests().iter().all(|r| r.method == "POST"));
    server.json("POST", &format!("{AMS}/v1/objects/"), 201, json!({}));
    let e = client
        .ams_upload_image("19:c@thread.v2", vec![1], "e.png")
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("No media object id"));
}

#[tokio::test]
async fn a_video_clip_upload_puts_poster_recording_and_transcript_info() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{AMS}/v1/objects/"),
        201,
        json!({"id": "0-v"}),
    );
    server.json(
        "PUT",
        &format!("{AMS}/v1/objects/0-v/content/"),
        201,
        json!({}),
    );
    let id = client
        .ams_upload_video("19:c@thread.v2", b"mp4".to_vec(), b"jpg".to_vec())
        .await
        .unwrap();
    assert_eq!(id, "0-v");
    let sent = server.requests();
    assert_eq!(sent[0].json()["type"], "sharing/videototranscode");
    assert_eq!(sent[0].json()["sharingMode"], "Unknown");
    let puts: Vec<_> = sent[1..].iter().map(|r| (r.path(), r.text())).collect();
    assert_eq!(
        puts,
        [
            (
                "/v1/objects/0-v/content/thumbnail".to_string(),
                "jpg".to_string()
            ),
            (
                "/v1/objects/0-v/content/original".to_string(),
                "mp4".to_string()
            ),
            (
                "/v1/objects/0-v/content/transcript_info".to_string(),
                "transcript_info".to_string()
            ),
        ]
    );
}

#[tokio::test]
async fn uploads_need_the_accounts_media_store() {
    let server = MockServer::start();
    let mut c = signed_in_config();
    c.set_region_gtms(json!({}));
    let client = server.sign_in_with(c);
    let e = client
        .ams_upload_image("19:c@thread.v2", vec![1], "a.png")
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("No media store address"));
    assert!(
        client
            .ams_upload_video("19:c@thread.v2", vec![1], vec![2])
            .await
            .is_err()
    );
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_throttled_request_is_asked_again_after_the_wait() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.sequence(
        "GET",
        &format!("{GRAPH}/me"),
        vec![
            Reply::text(429, "busy").header("retry-after", "0.05"),
            Reply::text(429, "busy").header("retry-after", "0.05"),
            Reply::json(200, json!({"id": "me"})),
        ],
    );
    let started = std::time::Instant::now();
    let me: serde_json::Value =
        retry_throttled(|| async { Ok(client.graph_get("/me").await?.json().await?) })
            .await
            .unwrap();
    assert_eq!(me["id"], "me");
    assert_eq!(server.requests().len(), 3);
    // It waited as asked, twice.
    assert!(started.elapsed() >= Duration::from_millis(100));

    // Another error is not retried.
    server.json("GET", &format!("{GRAPH}/bad"), 400, json!({}));
    let before = server.requests().len();
    assert!(
        retry_throttled(|| async { client.graph_get("/bad").await.map(|_| ()) })
            .await
            .is_err()
    );
    assert_eq!(server.requests().len(), before + 1);
}

// Issue #400: Teams' CSA base is the profile's chatSvcAggAfd when it names
// one, else the chat service host's region as before.
#[tokio::test]
async fn the_csa_base_is_the_profiles_when_it_names_one() {
    let _server = MockServer::start();
    let mut c = signed_in_config();
    c.set_region_gtms(json!({
        "chatService": "https://se.ng.msg.teams.microsoft.com",
        "chatSvcAggAfd": "https://teams.microsoft.com/api/csa/emea/",
    }));
    assert_eq!(
        TeamsClient::for_tests(c.clone()).csa_base(),
        "https://teams.microsoft.com/api/csa/emea"
    );
    c.set_region_gtms(json!({ "chatService": "https://se.ng.msg.teams.microsoft.com" }));
    assert_eq!(
        TeamsClient::for_tests(c).csa_base(),
        "https://teams.microsoft.com/api/csa/se"
    );
    assert_eq!(
        TeamsClient::for_tests(Config::default()).csa_base(),
        "https://teams.microsoft.com/api/csa/amer"
    );
}

// TASK-0728: one 429 from the chat service holds back every chat-service
// caller for its Retry-After: refused at once, nothing sent (ost-test1's
// activity feed had sent 20 thread reads into a throttle within a second).
#[tokio::test]
async fn a_chat_service_429_holds_back_every_caller() {
    let server = MockServer::start();
    let client = server.sign_in();
    let a = format!("{CHAT}/19%3Agatea%40thread.v2");
    let b = format!("{CHAT}/19%3Agateb%40thread.v2");
    server.on("GET", &a, |_| {
        Reply::text(429, "slow down").header("retry-after", "30")
    });
    server.json("GET", &b, 200, json!({}));
    server.json("POST", &b, 200, json!({}));

    let e = client.chat_get(&a).await.unwrap_err();
    assert_eq!(e.downcast_ref::<HttpError>().unwrap().status, 429);
    // Another read and a write: refused at once with the time left.
    let e = client.chat_get(&b).await.unwrap_err();
    let h = e.downcast_ref::<HttpError>().unwrap();
    assert_eq!(h.status, 429);
    // (A throttle to callers that ask again after one, though chat_get's
    // context hides the 429 from its outer text.)
    assert!(is_throttled(&e), "{e:#}");
    assert!(
        h.retry_after.is_some_and(|w| w > Duration::from_secs(25)),
        "{h:?}"
    );
    assert!(client.chat_post(&b, &json!({})).await.is_err());
    assert!(server.requests_to(&b).is_empty());
    assert!(chat_gate::remaining(&b) > Duration::from_secs(25));
    // An answer to a call sent before the 429 doesn't end the wait, and
    // a shorter 429 meanwhile doesn't shorten it.
    chat_gate::note(&b, 200, None);
    chat_gate::note(&b, 429, Some(Duration::from_secs(1)));
    assert!(chat_gate::remaining(&b) > Duration::from_secs(25));
}

// Issue #671 (Randy's 0.6.0): a 429 asking for 180 s held every chat GET
// that long, and opening a chat then failed at once as "Chat GET <url>
// failed", its cause past the status bar's 200 characters. The gate now
// holds at most Teams' 144 s, and the error shows its cause first, the
// URL's ids redacted.
#[tokio::test]
async fn issue_671_a_long_throttle_is_capped_and_a_refused_open_shows_why() {
    let server = MockServer::start();
    let client = server.sign_in();
    let list = CHAT.to_string();
    let open = format!(
        "{CHAT}/19%3A6d498bd5-0ea3-48c9-8c67-071cff52b49f_b4f409f5-e27b-4061-9648-49d387757906%40unq.gbl.spaces/messages"
    );
    server.on("GET", &list, |_| {
        Reply::text(429, "slow down").header("retry-after", "180")
    });
    server.json("GET", &open, 200, json!({ "messages": [] }));
    assert!(client.chat_get(&list).await.is_err());
    let left = chat_gate::remaining(&open);
    assert!(
        left <= Duration::from_secs(144) && left > Duration::from_secs(140),
        "{left:?}"
    );
    // A chat opened meanwhile: refused, nothing sent, and its error says
    // why before where.
    let e = client.chat_get(&open).await.unwrap_err();
    assert!(server.requests_to(&open).is_empty());
    // The user is told why in words; the log keeps where.
    let shown = display_error(&e, 200);
    assert!(
        shown.starts_with("The service is busy (too many requests) and asked to wait 2 min 2"),
        "{shown}"
    );
    assert!(
        !shown.contains("conversations") && !shown.contains("6d498bd5"),
        "{shown}"
    );
    let logged = error_detail(&e, 200);
    assert!(logged.contains("/conversations/19:…/messages"), "{logged}");
    assert!(!logged.contains("6d498bd5"), "{logged}");
}

// A gate a test closed goes with its server: another test's server given
// the same port later found a 144 s hold and was refused (#694's CI).
#[tokio::test]
async fn a_test_servers_gates_go_with_it() {
    let server = MockServer::start();
    let client = server.sign_in();
    let base = client.chat_service_url();
    chat_gate::note(&base, 429, Some(Duration::from_secs(144)));
    assert!(chat_gate::remaining(&base) > Duration::from_secs(140));
    chat_gate::forget_test_server(server.address());
    assert!(chat_gate::remaining(&base).is_zero());
}

// A gate is its test server's alone, also when the next server on the
// thread gets the port the first one freed, and whether or not the first
// one's gates were forgotten: api::files' channel upload test was refused
// as throttled on #662's CI by a hold another test had left on the port its
// server was then given.
#[tokio::test]
async fn a_gate_is_one_test_servers_alone() {
    let server = MockServer::start();
    let client = server.sign_in();
    let base = client.chat_service_url();
    chat_gate::note(&base, 429, Some(Duration::from_secs(144)));
    assert!(chat_gate::remaining(&base) > Duration::from_secs(140));
    // Another server on this thread at the same address (as one given the
    // freed port sets it): its gate is open.
    let ca = reqwest::Certificate::from_pem(server.ca_pem()).unwrap();
    crate::auth::token_hosts::test_route::set(Some((server.address(), ca)));
    assert!(chat_gate::remaining(&base).is_zero());
}

// Issue #671: background loops (the chat list, unread states, Activity)
// wait for a closed gate to open, and a moment more, instead of being
// refused at once and asking again every second or two through the hold.
#[tokio::test]
async fn background_work_waits_for_a_closed_gate_then_goes_on() {
    let server = MockServer::start();
    let client = server.sign_in();
    let base = client.chat_service_url();
    chat_gate::note(&base, 429, Some(Duration::from_secs(1)));
    assert!(!chat_gate::remaining(&base).is_zero());
    let started = std::time::Instant::now();
    client.wait_for_chat_gate().await;
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(1_200), "{waited:?}");
    assert!(waited < Duration::from_secs(4), "{waited:?}");
    assert!(chat_gate::remaining(&base).is_zero());
    // An open gate doesn't wait.
    let started = std::time::Instant::now();
    client.wait_for_chat_gate().await;
    assert!(started.elapsed() < Duration::from_millis(100));
}

// A wait of two seconds or less is waited out, and an answer opens the
// gate again; with no Retry-After, Teams' backoff.
#[tokio::test]
async fn a_short_chat_service_wait_is_waited_out_and_an_answer_opens_the_gate() {
    let server = MockServer::start();
    let client = server.sign_in();
    let a = format!("{CHAT}/19%3Agatec%40thread.v2");
    server.sequence(
        "GET",
        &a,
        vec![
            Reply::text(429, "busy").header("retry-after", "1"),
            Reply::json(200, json!({})),
            Reply::text(429, "busy"),
        ],
    );
    assert!(client.chat_get(&a).await.is_err());
    let started = std::time::Instant::now();
    client.chat_get(&a).await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(900));
    assert_eq!(server.requests_to(&a).len(), 2);
    assert!(chat_gate::remaining(&a).is_zero());
    // No Retry-After: the first step of Teams' backoff (1 s).
    assert!(client.chat_get(&a).await.is_err());
    let left = chat_gate::remaining(&a);
    assert!(
        left > Duration::from_millis(500) && left <= Duration::from_secs(1),
        "{left:?}"
    );
}

// The reads of one burst refused together are one step of Teams' backoff,
// not one each (a fresh sign-in on 0.6.3: four names' reads refused at
// once, then the next refusal held every call for 136-144 s).
#[test]
fn reads_refused_together_are_one_step_of_the_backoff() {
    let url = "https://gate-burst.invalid/v1/threads/19%3Ab%40thread.v2";
    for _ in 0..4 {
        chat_gate::note(url, 429, Some(Duration::from_millis(50)));
    }
    std::thread::sleep(Duration::from_millis(80));
    for _ in 0..4 {
        chat_gate::note(url, 429, None);
    }
    // The second step (3 s), not the fifth (136 s).
    let left = chat_gate::remaining(url);
    assert!(
        left > Duration::from_millis(2500) && left <= Duration::from_secs(3),
        "{left:?}"
    );
    // A longer wait the service asks for during the hold still lengthens it.
    chat_gate::note(url, 429, Some(Duration::from_secs(60)));
    assert!(chat_gate::remaining(url) > Duration::from_secs(55));
}

#[test]
fn the_backoff_steps_as_teams_does() {
    let s = |n| chat_gate::backoff(n).as_secs_f64();
    assert_eq!(s(1), 1.0);
    assert_eq!(s(2), 3.0);
    assert_eq!(s(3), 10.0);
    assert_eq!(s(4), 36.0);
    assert_eq!(s(5), 136.0);
    assert_eq!(s(6), 144.0);
    assert_eq!(s(40), 144.0);
}
