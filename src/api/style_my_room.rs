// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams' Style my room ("Decorate", TASK-0778): one still picture from
//! your camera, sent with a theme, comes back as a background picture.
//!
//! Measured live in Teams 26334.1708 (testpc2, 2026-12-22, a drawn room
//! on a virtual camera): "Generate backgrounds" sends two of these calls at
//! once (ECS `styleMyRoomGenerationInParallel`), each `POST
//! {middle tier}{styleMyRoomURL}` (`/beta/cleanMyRoom/score`) with the
//! middle-tier token and the Skype token, and a `multipart/form-data` body
//! of three fields: `image` (the picture, image/jpeg, 1280 x 720) and `args`
//! (application/json, `{"theme_id": "<one of the mood's themes>"}`, 52
//! bytes; a different theme in each call),
//! both Blobs appended with no file name, which a browser sends as
//! `filename="blob"`, and `enableVisibleWatermark` (`"false"`). Each answers 200 with
//! one image/png (896 x 512, opaque: the whole room redrawn) in 3 to 4 s.

use super::client::TeamsClient;
use anyhow::{Result, bail};

/// Why a call gave no picture, as OST logs it: never the answer's body or
/// a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoreError {
    /// The call wasn't made or didn't complete: no token or middle tier,
    /// not a theme, an unexpected `styleMyRoomURL`, a connection that
    /// failed or a timeout.
    Call(String),
    /// The service answered with this HTTP status.
    Http(u16),
    /// It answered, but not with a PNG: its content type and size.
    NotPicture { content_type: String, len: usize },
}

impl std::fmt::Display for ScoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScoreError::Call(why) => write!(f, "the call failed: {why}"),
            ScoreError::Http(status) => write!(f, "HTTP {status}"),
            ScoreError::NotPicture { content_type, len } => {
                write!(f, "not a picture ({content_type}, {len} bytes)")
            }
        }
    }
}

impl std::error::Error for ScoreError {}

/// A call that wasn't made or didn't complete, and why.
fn call_failed(e: impl std::fmt::Display) -> ScoreError {
    ScoreError::Call(e.to_string())
}

/// Teams' default `styleMyRoomURL` path, used when ECS has none.
pub const SCORE_PATH: &str = "/beta/cleanMyRoom/score";

/// Teams' themes list (ECS `styleMyRoomThemesCdnUrl`, a path on Teams'
/// static assets host): each mood (`id`, Teams' moodId) with its themes
/// (`themes[].id`). A call's `theme_id` is one of the chosen mood's themes,
/// not the mood's own id (TASK-0778: the service answered 424 to a mood's).
pub const THEMES_PATH: &str = "/evergreen-assets/stylemyroom/themes.json";
/// Where Teams' static assets are (as its presenter backgrounds).
pub const THEMES_HOST: &str = "statics.teams.cdn.office.net";

fn session_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| uuid::Uuid::new_v4().to_string())
}

/// The longest a call may take (Teams' own answers took 3 to 4 s).
pub const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// The `args` field: the theme, as Teams writes it.
pub fn args_json(theme_id: &str) -> String {
    format!("{{\"theme_id\": \"{theme_id}\"}}")
}

/// The request body and its content type for `image` (a JPEG) and the
/// theme: Teams' three fields in Teams' order.
pub fn score_body(
    image: &[u8],
    theme_id: &str,
    watermark: bool,
    boundary: &str,
) -> (String, Vec<u8>) {
    let mut body = Vec::with_capacity(image.len() + 512);
    let mut part = |name: &str, extra: &str, data: &[u8]| {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"{extra}\r\n").as_bytes(),
        );
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n");
    };
    // A Blob without a name goes out as "blob", with its type.
    part(
        "image",
        "; filename=\"blob\"\r\nContent-Type: image/jpeg\r\n",
        image,
    );
    part(
        "args",
        "; filename=\"blob\"\r\nContent-Type: application/json\r\n",
        args_json(theme_id).as_bytes(),
    );
    part(
        "enableVisibleWatermark",
        "\r\n",
        if watermark { b"true" } else { b"false" },
    );
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

/// The middle tier's address for `path` (ECS `styleMyRoomURL`): a path
/// under the middle tier, never another host.
pub fn score_url(middle_tier: &str, path: &str) -> Result<String> {
    let path = if path.is_empty() { SCORE_PATH } else { path };
    if !path.starts_with('/') || path.contains("..") || path.contains("//") || path.contains('?') {
        bail!("Unexpected styleMyRoomURL");
    }
    Ok(format!("{}{path}", middle_tier.trim_end_matches('/')))
}

/// The headers Teams sends on the call whose values OST can derive (Teams'
/// own, captured 2026-12-22 and 2026-12-24, gave their names only): a new
/// request id per call, this run's session id, the app language, and the
/// client type Teams' worker sends on every middle-tier call. Left out, as
/// their values aren't known: x-ms-client-version, x-ms-client-caller,
/// x-ms-object-id, Referer and the browser's sec-ch-ua headers.
fn client_headers() -> reqwest::header::HeaderMap {
    let mut h = reqwest::header::HeaderMap::new();
    let request = uuid::Uuid::new_v4().to_string();
    let language = accept_language(&crate::i18n::locale());
    for (k, v) in [
        ("x-ms-client-type", "cdlworker"),
        ("x-ms-session-id", session_id()),
        ("x-ms-request-id", request.as_str()),
        ("accept-language", language.as_str()),
    ] {
        if let Ok(v) = reqwest::header::HeaderValue::from_str(v) {
            h.insert(k, v);
        }
    }
    h
}

/// Accept-Language for the app's `locale` ("de-de"; empty in English):
/// "de-DE", "en-US".
pub fn accept_language(locale: &str) -> String {
    match locale.split_once('-') {
        Some((l, r)) if !l.is_empty() && !r.is_empty() => {
            format!("{}-{}", l.to_ascii_lowercase(), r.to_ascii_uppercase())
        }
        _ if !locale.is_empty() => locale.to_ascii_lowercase(),
        _ => "en-US".into(),
    }
}

/// The themes list's address for `path` (ECS `styleMyRoomThemesCdnUrl`,
/// [`THEMES_PATH`] when ECS has none): a path on [`THEMES_HOST`], never
/// another host.
pub fn themes_url(path: &str) -> Result<String> {
    let path = if path.is_empty() { THEMES_PATH } else { path };
    if !path.starts_with('/') || path.contains("..") || path.contains("//") {
        bail!("Unexpected styleMyRoomThemesCdnUrl");
    }
    Ok(format!("https://{THEMES_HOST}{path}"))
}

/// The theme ids of the mood `mood_id` in Teams' themes list, in its order
/// (none if the list doesn't have the mood).
pub fn mood_themes(list: &serde_json::Value, mood_id: &str) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .find(|m| m.get("id").and_then(|i| i.as_str()) == Some(mood_id))
        .and_then(|m| m.get("themes")?.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|t| t.get("id")?.as_str())
        .filter(|id| uuid::Uuid::parse_str(id).is_ok())
        .map(str::to_string)
        .collect()
}

/// `n` different themes of `themes`, at random (all of them if there are
/// fewer). How Teams picks them isn't known: its captured Fancy had two
/// themes and sent both.
pub fn pick_themes(themes: &[String], n: usize) -> Vec<String> {
    let mut keyed: Vec<(u128, &String)> = themes
        .iter()
        .map(|t| (uuid::Uuid::new_v4().as_u128(), t))
        .collect();
    keyed.sort_unstable_by_key(|(k, _)| *k);
    keyed.into_iter().take(n).map(|(_, t)| t.clone()).collect()
}

/// Teams' themes list, read from `path` (ECS `styleMyRoomThemesCdnUrl`).
pub async fn themes(client: &TeamsClient, path: &str) -> Result<serde_json::Value, ScoreError> {
    let url = themes_url(path).map_err(call_failed)?;
    let resp = client
        .http()
        .get(url)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| call_failed(format!("the themes list: {e:#}")))?;
    if !resp.status().is_success() {
        return Err(ScoreError::Http(resp.status().as_u16()));
    }
    resp.json()
        .await
        .map_err(|e| call_failed(format!("the themes list: {e:#}")))
}

/// One generation: `image` (a JPEG of your camera) with the theme
/// `theme_id`; the background picture (a PNG) Teams' service makes of it,
/// or why there is none ([`ScoreError`]).
pub async fn score(
    client: &TeamsClient,
    path: &str,
    image: &[u8],
    theme_id: &str,
    watermark: bool,
) -> Result<Vec<u8>, ScoreError> {
    if uuid::Uuid::parse_str(theme_id).is_err() {
        return Err(call_failed("not a theme"));
    }
    let base = client
        .middle_tier_url()
        .ok_or_else(|| call_failed("no Teams middle-tier endpoint"))?;
    let url = score_url(&base, path).map_err(call_failed)?;
    let token = super::directory::middle_tier_token()
        .await
        .map_err(|e| call_failed(format!("no middle-tier token: {e:#}")))?;
    let skype = client
        .skype_token_value()
        .map_err(|e| call_failed(format!("no Skype token: {e:#}")))?;
    let mut skype = reqwest::header::HeaderValue::from_str(&skype)
        .map_err(|_| call_failed("the Skype token isn't a header value"))?;
    skype.set_sensitive(true);
    let boundary = format!("----OSTFormBoundary{}", uuid::Uuid::new_v4().simple());
    let (content_type, body) = score_body(image, theme_id, watermark, &boundary);
    let resp = client
        .http()
        .post(url)
        .bearer_auth(token)
        .header("x-skypetoken", skype)
        .header("content-type", content_type)
        .headers(client_headers())
        .timeout(TIMEOUT)
        .body(body)
        .send()
        .await
        .map_err(|e| call_failed(format!("{e:#}")))?;
    let status = resp.status();
    // (For a refusal, its headers' names, never their values: what a next
    // guess at the request would rest on.)
    let names = (!status.is_success()).then(|| {
        let mut n: Vec<&str> = resp.headers().keys().map(|k| k.as_str()).collect();
        n.sort_unstable();
        n.dedup();
        n.join(", ")
    });
    let answer_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|t| {
            t.chars()
                .filter(|c| !c.is_control())
                .take(60)
                .collect::<String>()
        })
        .unwrap_or_else(|| "no content type".into());
    let png = resp
        .bytes()
        .await
        .map_err(|e| call_failed(format!("{e:#}")))?;
    // Each call's outcome (never the answer's body or a token).
    tracing::info!(
        "Style my room: theme {theme_id}: HTTP {} {answer_type}, {} bytes",
        status.as_u16(),
        png.len()
    );
    if let Some(names) = names {
        tracing::info!("Style my room: theme {theme_id}: the answer's headers: {names}");
        return Err(ScoreError::Http(status.as_u16()));
    }
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(ScoreError::NotPicture {
            content_type: answer_type,
            len: png.len(),
        });
    }
    Ok(png.to_vec())
}

#[cfg(test)]
#[path = "style_my_room_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn args_are_teams_own_52_bytes() {
        let a = args_json("9a8a22c4-504b-4b87-ba18-6f3ebfdfb566");
        assert_eq!(a, r#"{"theme_id": "9a8a22c4-504b-4b87-ba18-6f3ebfdfb566"}"#);
        assert_eq!(a.len(), 52);
    }

    #[test]
    fn the_body_has_teams_three_fields_in_order() {
        let (ct, body) = score_body(b"JPEG", "t", false, "B");
        assert_eq!(ct, "multipart/form-data; boundary=B");
        let text = String::from_utf8(body).unwrap();
        let image = text.find("name=\"image\"").unwrap();
        let args = text.find("name=\"args\"").unwrap();
        let mark = text
            .find("name=\"enableVisibleWatermark\"\r\n\r\nfalse\r\n")
            .unwrap();
        assert!(image < args && args < mark);
        assert!(text.contains("Content-Type: image/jpeg\r\n\r\nJPEG\r\n"));
        assert!(text.contains("Content-Type: application/json\r\n\r\n{\"theme_id\": \"t\"}\r\n"));
        assert!(text.ends_with("--B--\r\n"));
    }

    #[test]
    fn the_address_stays_under_the_middle_tier() {
        let mt = "https://teams.microsoft.com/api/mt/part/amer-03/";
        assert_eq!(
            score_url(mt, "/beta/cleanMyRoom/score").unwrap(),
            "https://teams.microsoft.com/api/mt/part/amer-03/beta/cleanMyRoom/score"
        );
        assert_eq!(
            score_url(mt, "").unwrap(),
            format!("{}{SCORE_PATH}", mt.trim_end_matches('/'))
        );
        for bad in [
            "https://evil.example/x",
            "//evil.example/x",
            "/a/../b",
            "/a?x=1",
            "beta/x",
        ] {
            assert!(score_url(mt, bad).is_err(), "{bad}");
        }
    }
}
