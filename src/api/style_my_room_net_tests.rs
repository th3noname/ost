// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Style my room's call against the local test server.

use super::*;
use crate::test_support::{MockServer, Reply, signed_in_config};
use serde_json::json;

const MT: &str = "https://teams.microsoft.com/api/mt/part/amer-03";
const THEME: &str = "9a8a22c4-504b-4b87-ba18-6f3ebfdfb566";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

fn sign_in(server: &MockServer) -> TeamsClient {
    let mut c = signed_in_config();
    c.set_region_gtms(json!({ "middleTier": MT }));
    server.mint_tokens();
    server.sign_in_with(c)
}

#[tokio::test]
async fn a_generation_posts_teams_three_fields_with_both_tokens() {
    let server = MockServer::start();
    let client = sign_in(&server);
    let url = format!("{MT}{SCORE_PATH}");
    let reply = Reply::bytes(200, "image/png", PNG.to_vec());
    server.on("POST", &url, move |_| reply.clone());
    let png = score(&client, SCORE_PATH, b"JPEGDATA", THEME, false)
        .await
        .unwrap();
    assert_eq!(png, PNG);
    let sent = &server.requests_to(&url)[0];
    assert!(
        sent.header("authorization")
            .is_some_and(|h| h.starts_with("Bearer ") && h.len() > 7)
    );
    assert_eq!(sent.header("x-skypetoken"), Some("test-skype"));
    let ct = sent.header("content-type").unwrap();
    assert!(ct.starts_with("multipart/form-data; boundary="), "{ct}");
    let body = sent.text();
    assert!(body.contains(
        "name=\"image\"; filename=\"blob\"\r\nContent-Type: image/jpeg\r\n\r\nJPEGDATA\r\n"
    ));
    assert!(body.contains(&format!("\r\n\r\n{{\"theme_id\": \"{THEME}\"}}\r\n")));
    assert!(body.contains("name=\"enableVisibleWatermark\"\r\n\r\nfalse\r\n"));
}

#[tokio::test]
async fn a_failed_or_odd_answer_is_an_error() {
    let server = MockServer::start();
    let client = sign_in(&server);
    let url = format!("{MT}{SCORE_PATH}");
    server.sequence(
        "POST",
        &url,
        vec![
            Reply::json(500, json!({ "error": "x" })),
            Reply::bytes(200, "text/html", b"<html>".to_vec()),
        ],
    );
    // Each outcome on its own, as the log says it: the status, or the
    // answer's type and size; never its body.
    let e = score(&client, "", b"J", THEME, false).await.unwrap_err();
    assert_eq!(e, ScoreError::Http(500));
    assert_eq!(e.to_string(), "HTTP 500");
    let e = score(&client, "", b"J", THEME, false).await.unwrap_err();
    assert_eq!(
        e,
        ScoreError::NotPicture {
            content_type: "text/html".into(),
            len: 6
        }
    );
    assert_eq!(e.to_string(), "not a picture (text/html, 6 bytes)");
    // Not a theme: nothing is sent.
    let e = score(&client, "", b"J", "x", false).await.unwrap_err();
    assert_eq!(e, ScoreError::Call("not a theme".into()));
    assert_eq!(server.requests_to(&url).len(), 2);
}

#[tokio::test]
async fn without_a_middle_tier_nothing_is_sent_and_the_log_says_so() {
    let server = MockServer::start();
    let mut c = signed_in_config();
    c.set_region_gtms(json!({}));
    server.mint_tokens();
    let client = server.sign_in_with(c);
    let e = score(&client, "", b"J", THEME, false).await.unwrap_err();
    assert_eq!(e, ScoreError::Call("no Teams middle-tier endpoint".into()));
    assert_eq!(server.requests_to(&format!("{MT}{SCORE_PATH}")).len(), 0);
}

#[tokio::test]
async fn the_themes_list_is_read_from_teams_assets_and_a_moods_themes_picked() {
    let server = MockServer::start();
    let client = sign_in(&server);
    let list = json!([
        {"id": "0872e36a-410c-44f6-940e-12b64e46c467", "name": "Fancy", "themes": [
            {"id": "2408a2c3-f6cb-4f5f-b16f-4824cfeaf21c", "name": "Boutique"},
            {"id": "896c257c-8d51-4fa6-962e-70b17bd2df2a", "name": "Opulence"},
            {"id": "not-a-uuid", "name": "Odd"}]},
        {"id": "44cfd039-4938-4837-b7a8-ce75b8b6451e", "themes": [
            {"id": "f221ca92-27d2-499f-8e08-e86a05d50877"}]}
    ]);
    let url = format!("https://{THEMES_HOST}{THEMES_PATH}");
    server.json("GET", &url, 200, list.clone());
    let got = themes(&client, "").await.unwrap();
    assert_eq!(server.requests_to(&url).len(), 1);
    let fancy = mood_themes(&got, "0872e36a-410c-44f6-940e-12b64e46c467");
    assert_eq!(
        fancy,
        [
            "2408a2c3-f6cb-4f5f-b16f-4824cfeaf21c",
            "896c257c-8d51-4fa6-962e-70b17bd2df2a"
        ]
    );
    // Not a mood of the list: none.
    assert!(mood_themes(&got, THEME).is_empty());
    // Two different ones; all of them when there are fewer.
    let two = pick_themes(&fancy, 2);
    assert_eq!(two.len(), 2);
    assert_ne!(two[0], two[1]);
    assert!(two.iter().all(|t| fancy.contains(t)));
    assert_eq!(pick_themes(&fancy[..1], 2), fancy[..1]);
    // Another host or a path out of it: not read.
    assert!(themes_url("https://evil.example/x.json").is_err());
    assert!(themes_url("/a/../b").is_err());
    // A list that can't be read: an error, nothing guessed.
    server.json(
        "GET",
        &format!("https://{THEMES_HOST}/missing.json"),
        404,
        json!({}),
    );
    assert_eq!(
        themes(&client, "/missing.json").await.unwrap_err(),
        ScoreError::Http(404)
    );
}

#[test]
fn accept_language_is_the_app_language() {
    assert_eq!(accept_language(""), "en-US");
    assert_eq!(accept_language("de-de"), "de-DE");
    assert_eq!(accept_language("ja"), "ja");
}

/// One multipart part: its header lines and its data.
fn parts_of(body: &[u8], boundary: &str) -> Vec<(Vec<String>, Vec<u8>)> {
    let text = body.to_vec();
    let sep = format!("--{boundary}");
    let mut out = Vec::new();
    let mut at = 0;
    let find = |from: usize, needle: &[u8]| {
        text[from..]
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|p| p + from)
    };
    while let Some(start) = find(at, sep.as_bytes()) {
        let after = start + sep.len();
        if text[after..].starts_with(b"--") {
            break;
        }
        let head_end = find(after, b"\r\n\r\n").unwrap();
        let heads = String::from_utf8_lossy(&text[after + 2..head_end])
            .split("\r\n")
            .map(str::to_string)
            .collect();
        let next = find(head_end, format!("\r\n{sep}").as_bytes()).unwrap();
        out.push((heads, text[head_end + 4..next].to_vec()));
        at = next + 2;
    }
    out
}

/// The whole request OST sends, pinned (TASK-0778's comparison with
/// Teams' captured one): its URL, header names, and each part's name,
/// file name, type and data.
#[tokio::test]
async fn the_whole_request_as_ost_sends_it() {
    let server = MockServer::start();
    let client = sign_in(&server);
    let url = format!("{MT}{SCORE_PATH}");
    let reply = Reply::bytes(200, "image/png", PNG.to_vec());
    server.on("POST", &url, move |_| reply.clone());
    score(&client, "", b"\xFF\xD8JPEG\xFF\xD9", THEME, false)
        .await
        .unwrap();
    let sent = &server.requests_to(&url)[0];
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.url, url);
    let mut names: Vec<&str> = sent.headers.iter().map(|(k, _)| k.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names.join(","),
        "accept,accept-language,authorization,content-length,content-type,host,x-ms-client-type,x-ms-request-id,x-ms-session-id,x-skypetoken"
    );
    let ct = sent.header("content-type").unwrap();
    let boundary = ct.strip_prefix("multipart/form-data; boundary=").unwrap();
    let parts = parts_of(&sent.body, boundary);
    let shape: Vec<(String, usize)> = parts
        .iter()
        .map(|(h, d)| (h.join(" | "), d.len()))
        .collect();
    assert_eq!(
        shape,
        [
            (
                "Content-Disposition: form-data; name=\"image\"; filename=\"blob\" | Content-Type: image/jpeg".to_string(),
                8
            ),
            (
                "Content-Disposition: form-data; name=\"args\"; filename=\"blob\" | Content-Type: application/json".to_string(),
                52
            ),
            (
                "Content-Disposition: form-data; name=\"enableVisibleWatermark\"".to_string(),
                5
            ),
        ]
    );
    assert_eq!(
        String::from_utf8_lossy(&parts[1].1),
        format!("{{\"theme_id\": \"{THEME}\"}}")
    );
    assert_eq!(parts[2].1, b"false");
    assert_eq!(sent.header("x-ms-client-type"), Some("cdlworker"));
    assert_eq!(sent.header("accept-language"), Some("en-US"));
    for h in ["x-ms-request-id", "x-ms-session-id"] {
        assert!(
            sent.header(h)
                .is_some_and(|v| uuid::Uuid::parse_str(v).is_ok()),
            "{h}"
        );
    }
    // Not sent: what isn't known of Teams' values.
    for h in [
        "x-ms-client-version",
        "x-ms-client-caller",
        "x-ms-object-id",
        "referer",
    ] {
        assert_eq!(sent.header(h), None, "{h}");
    }
}
