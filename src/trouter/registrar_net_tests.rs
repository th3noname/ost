// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The registrar's requests against the local HTTPS test server
//! ([`crate::test_support`]).

use super::*;
use crate::test_support::{MockServer, Reply, Request};
use serde_json::json;

const REGISTRAR: &str = "https://teams.microsoft.com/registrar/prod/V2/registrations";
const SURL: &str = "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/abc/";

fn http() -> reqwest::Client {
    crate::auth::token_hosts::http_client()
}

/// The registration a request carries, with the JSON content type and the
/// Skype token checked.
fn registration(req: &Request) -> serde_json::Value {
    assert_eq!(req.method, "POST");
    assert_eq!(req.header("x-skypetoken"), Some("skype-tok"));
    assert_eq!(req.header("content-type"), Some("application/json"));
    req.json()
}

#[tokio::test]
async fn the_three_registrations_are_posted_as_teams_makes_them() {
    let server = MockServer::start();
    server.json("POST", REGISTRAR, 201, json!({}));
    // (a trailing slash on the registrar's address is dropped)
    register(&http(), "skype-tok", &format!("{REGISTRAR}/"), SURL)
        .await
        .unwrap();
    let sent = server.requests();
    assert_eq!(sent.len(), 3);
    let got: Vec<_> = sent.iter().map(registration).collect();
    for r in &sent {
        assert_eq!(r.url, REGISTRAR);
    }
    let apps: Vec<_> = got
        .iter()
        .map(|g| {
            (
                g["clientDescription"]["appId"].as_str().unwrap(),
                g["clientDescription"]["templateKey"].as_str().unwrap(),
                g["transports"]["TROUTER"][0]["path"].as_str().unwrap(),
            )
        })
        .collect();
    let spaces = format!("{SURL}SkypeSpacesWeb");
    let calling = format!("{SURL}NGCallManagerWin");
    assert_eq!(
        apps,
        [
            ("TeamsCDLWebWorker", "TeamsCDLWebWorker_2.1", SURL),
            ("SkypeSpacesWeb", "SkypeSpacesWeb_2.4", spaces.as_str()),
            (
                "NextGenCalling",
                "DesktopNgc_2.5:SkypeNgc",
                calling.as_str()
            ),
        ]
    );
    for g in &got {
        assert_eq!(g["clientDescription"]["platform"], "edge");
        assert_eq!(g["clientDescription"]["languageId"], "en-US");
        assert_eq!(g["nodeId"], "");
        let t = g["transports"]["TROUTER"].as_array().unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0]["context"], "");
        assert_eq!(t[0]["ttl"], 86400);
        assert!(uuid::Uuid::parse_str(g["registrationId"].as_str().unwrap()).is_ok());
    }
    // Without an endpoint id every registration has its own random id.
    assert_ne!(got[0]["registrationId"], got[1]["registrationId"]);
    assert_ne!(got[1]["registrationId"], got[2]["registrationId"]);
}

#[tokio::test]
async fn the_chat_registration_is_under_the_sockets_endpoint_id() {
    let server = MockServer::start();
    server.json("POST", REGISTRAR, 201, json!({}));
    register_with_endpoint(&http(), "skype-tok", REGISTRAR, SURL, Some("ep-1"))
        .await
        .unwrap();
    // A blank endpoint id is no id.
    register_with_endpoint(&http(), "skype-tok", REGISTRAR, SURL, Some("  "))
        .await
        .unwrap();
    let got: Vec<_> = server.requests().iter().map(registration).collect();
    assert_eq!(got.len(), 6);
    assert_eq!(got[0]["registrationId"], "ep-1");
    assert_ne!(got[1]["registrationId"], "ep-1");
    assert_ne!(got[2]["registrationId"], "ep-1");
    assert!(uuid::Uuid::parse_str(got[3]["registrationId"].as_str().unwrap()).is_ok());
}

/// With Better Together the calling registration carries a second
/// transport, under the calling registration id; the others are as before.
#[tokio::test]
async fn better_together_adds_a_transport_to_the_calling_registration() {
    let server = MockServer::start();
    server.json("POST", REGISTRAR, 201, json!({}));
    let base = "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/abc/";
    register_all(
        &http(),
        "skype-tok",
        REGISTRAR,
        SURL,
        Some("ep-1"),
        Some(base),
    )
    .await
    .unwrap();
    let got: Vec<_> = server.requests().iter().map(registration).collect();
    assert_eq!(got.len(), 3);
    assert_eq!(got[0]["registrationId"], "ep-1");
    assert_eq!(got[0]["transports"]["TROUTER"].as_array().unwrap().len(), 1);
    assert_eq!(got[1]["transports"]["TROUTER"].as_array().unwrap().len(), 1);
    let calling = &got[2];
    assert_eq!(calling["clientDescription"]["appId"], "NextGenCalling");
    assert_eq!(calling["registrationId"], calling_registration_id());
    let t = calling["transports"]["TROUTER"].as_array().unwrap();
    assert_eq!(t.len(), 2);
    assert_eq!(t[0]["path"], format!("{SURL}NGCallManagerWin"));
    assert_eq!(t[1]["context"], "BetterTogether");
    assert_eq!(
        t[1]["path"],
        "https://pub-ent-test-t.trouter.teams.microsoft.com:443/v4/f/abc/bettertogether/send"
    );
    assert_eq!(t[1]["ttl"], 86400);
}

/// A registration the registrar turns down fails the whole registration
/// and nothing after it is posted; the error names the app and status,
/// with credentials in the answer taken out.
#[tokio::test]
async fn a_refused_registration_stops_the_rest_and_scrubs_the_answer() {
    let server = MockServer::start();
    let jwt = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl";
    server.sequence(
        "POST",
        REGISTRAR,
        vec![
            Reply::json(201, json!({})),
            Reply::text(403, &format!("forbidden for {jwt}")),
        ],
    );
    let err = register(&http(), "skype-tok", REGISTRAR, SURL)
        .await
        .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("Registrar SkypeSpacesWeb returned 403"),
        "{msg}"
    );
    assert!(msg.contains("forbidden for"), "{msg}");
    assert!(!msg.contains(jwt), "{msg}");
    assert_eq!(server.requests().len(), 2);
}

/// Throttling is no success either: no retry, the session reconnects.
#[tokio::test]
async fn a_throttled_registration_is_an_error() {
    let server = MockServer::start();
    server.on("POST", REGISTRAR, |_| {
        Reply::status(429).header("retry-after", "0")
    });
    let err = register(&http(), "skype-tok", REGISTRAR, SURL)
        .await
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("Registrar TeamsCDLWebWorker returned 429"),
        "{err:#}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn an_unreachable_registrar_is_an_error() {
    let server = MockServer::start();
    // No route: the harness answers 404.
    let err = register_all(
        &http(),
        "skype-tok",
        "https://communications.svc.cloud.microsoft/registrar/prod/V2/registrations",
        SURL,
        None,
        None,
    )
    .await
    .unwrap_err();
    assert!(format!("{err:#}").contains("404"), "{err:#}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn the_chat_entry_is_re_registered_under_another_template() {
    let server = MockServer::start();
    server.sequence(
        "POST",
        REGISTRAR,
        vec![Reply::json(202, json!({})), Reply::text(500, "boom")],
    );
    register_cdl(
        &http(),
        "skype-tok",
        &format!("{REGISTRAR}/"),
        SURL,
        "ep-1",
        "TeamsCDLWebWorker_1.9",
    )
    .await
    .unwrap();
    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].url, REGISTRAR);
    let r = registration(&sent[0]);
    assert_eq!(r["clientDescription"]["appId"], "TeamsCDLWebWorker");
    assert_eq!(
        r["clientDescription"]["templateKey"],
        "TeamsCDLWebWorker_1.9"
    );
    assert_eq!(r["registrationId"], "ep-1");
    assert_eq!(
        r["transports"]["TROUTER"],
        json!([{"context": "", "path": SURL, "ttl": 86400}])
    );
    let err = register_cdl(
        &http(),
        "skype-tok",
        REGISTRAR,
        SURL,
        "ep-1",
        "TeamsCDLWebWorker_1.9",
    )
    .await
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Registrar CDL TeamsCDLWebWorker_1.9 returned 500 Internal Server Error"
    );
}

#[tokio::test]
async fn a_personal_socket_registers_at_teams_frees_registrar() {
    let server = MockServer::start();
    server.json("POST", PERSONAL_REGISTRAR, 202, json!({}));
    let surl = "https://pub-csm-x-f.trouter.skype.com:3443/v4/f/A/";
    register_personal(&http(), "skype-tok", surl, "ep")
        .await
        .unwrap();
    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    let want = personal_registrations(surl, "ep");
    for (req, want) in sent.iter().zip(&want) {
        assert_eq!(req.url, PERSONAL_REGISTRAR);
        assert_eq!(req.header("x-ms-migration"), Some("True"));
        assert_eq!(req.header("x-ms-test-user"), Some("False"));
        assert_eq!(&registration(req), want);
    }
}

#[tokio::test]
async fn a_refused_personal_registration_names_its_template() {
    let server = MockServer::start();
    server.on("POST", PERSONAL_REGISTRAR, |_| Reply::text(400, "bad"));
    let err = register_personal(&http(), "skype-tok", "https://s/", "ep")
        .await
        .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("Registrar TeamsCDLWebWorker_2.7 returned 400"),
        "{msg}"
    );
    assert!(msg.ends_with("bad"), "{msg}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_personal_calling_socket_registers_at_teams_calling_registrar() {
    let server = MockServer::start();
    server.sequence(
        "POST",
        PERSONAL_CALLING_REGISTRAR,
        vec![
            Reply::json(201, json!({})),
            Reply::json(201, json!({})),
            Reply::text(503, "later"),
        ],
    );
    let surl = "https://pub-ent-x-f.trouter.teams.microsoft.com:3443/v4/f/abc/";
    register_personal_calling(&http(), "skype-tok", surl, "id1")
        .await
        .unwrap();
    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    let want = personal_calling_registrations(surl, "id1", PERSONAL_TTL_SECS);
    for (req, want) in sent.iter().zip(&want) {
        assert_eq!(req.url, PERSONAL_CALLING_REGISTRAR);
        assert_eq!(req.header("x-ms-migration"), Some("True"));
        assert_eq!(req.header("x-ms-test-user"), None);
        assert_eq!(&registration(req), want);
    }
    let err = register_personal_calling(&http(), "skype-tok", surl, "id1")
        .await
        .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("Registrar TFLSkypeSpacesWeb_2.0 returned 503"),
        "{msg}"
    );
    assert!(msg.ends_with("later"), "{msg}");
    assert_eq!(server.requests().len(), 3);
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "ost-registrar-{name}-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// The messaging endpoint id (TASK-0707): kept across runs for this
/// machine, so Trouter's stored notifications reach the next start; a new
/// one on another machine (a copied profile), and the environment's for a
/// second client of the same profile.
#[test]
fn the_messaging_endpoint_id_is_kept_for_this_machine() {
    let env_id = "1c9f8d5b-2e3f-4a4c-8b7d-6e5f4a3b2c1d";
    let dir = temp_dir("chat-id");
    let path = dir.join("profile").join("chat-endpoint-id");

    // First run: a new id, written with the machine it's for.
    let first = messaging_id_from(None, None, Some(path.clone()), "machine-a");
    assert!(uuid::Uuid::parse_str(&first).is_ok());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        format!("{first}\nmachine-a\n")
    );
    // Next run on the same machine: the same one.
    assert_eq!(
        messaging_id_from(None, None, Some(path.clone()), "machine-a"),
        first
    );
    // The same profile copied to another machine: a new one, kept there.
    let other = messaging_id_from(None, None, Some(path.clone()), "machine-b");
    assert_ne!(other, first);
    assert_eq!(
        messaging_id_from(None, None, Some(path.clone()), "machine-b"),
        other
    );
    // A second client of the profile names its own…
    assert_eq!(
        messaging_id_from(Some(env_id.into()), None, Some(path.clone()), "machine-b"),
        env_id
    );
    // …unless it isn't a UUID.
    assert_eq!(
        messaging_id_from(
            Some("not-a-uuid".into()),
            None,
            Some(path.clone()),
            "machine-b"
        ),
        other
    );
    // A damaged file is replaced; nowhere to keep it, still an id.
    std::fs::write(&path, "garbage").unwrap();
    let replaced = messaging_id_from(None, None, Some(path.clone()), "machine-b");
    assert!(uuid::Uuid::parse_str(&replaced).is_ok() && replaced != other);
    assert!(uuid::Uuid::parse_str(&messaging_id_from(None, None, None, "m")).is_ok());

    // A second instance given only a calling id (set by hand) gets a chat
    // id made from it: stable, its own, never the kept one or the calling
    // one, and the chat id named outright still wins.
    let calling = "2d0a9e6c-3f4b-4c5d-9e8f-7a6b5c4d3e2f";
    std::fs::write(&path, format!("{first}\nmachine-a\n")).unwrap();
    let second = messaging_id_from(None, Some(calling.into()), Some(path.clone()), "machine-a");
    assert!(uuid::Uuid::parse_str(&second).is_ok());
    assert_ne!(second, first);
    assert_ne!(second, calling);
    assert_eq!(
        messaging_id_from(None, Some(calling.into()), Some(path.clone()), "machine-a"),
        second
    );
    assert_ne!(
        messaging_id_from(None, Some(env_id.into()), Some(path.clone()), "machine-a"),
        second
    );
    assert_eq!(
        messaging_id_from(
            Some(env_id.into()),
            Some(calling.into()),
            Some(path.clone()),
            "machine-a"
        ),
        env_id
    );
    // …and leaves the first instance's kept id alone.
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        format!("{first}\nmachine-a\n")
    );
    let _ = std::fs::remove_dir_all(&dir);

    // The process's id is one id, every time, and not the calling one.
    assert_eq!(messaging_endpoint_id(), messaging_endpoint_id());
    assert_ne!(messaging_endpoint_id(), calling_registration_id());
}

/// The calling registration id: the environment's when it is a UUID, else
/// the one kept in the profile, else a new one, kept for the next run.
#[test]
fn the_calling_registration_id_is_kept_across_runs() {
    let env_id = "0b8e7c4a-1f2d-4e3b-9a6c-5d4e3f2a1b0c";
    let dir = temp_dir("calling-id");
    let path = dir.join("profile").join("calling-endpoint-id");

    // First run: a new id, written (with its folder) for the next.
    let first = calling_id_from(None, Some(path.clone()));
    assert!(uuid::Uuid::parse_str(&first).is_ok());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
    // Next run: the same one.
    assert_eq!(calling_id_from(None, Some(path.clone())), first);
    // The environment names another (the emulated phone)…
    assert_eq!(
        calling_id_from(Some(env_id.into()), Some(path.clone())),
        env_id
    );
    // …unless it isn't a UUID.
    assert_eq!(
        calling_id_from(Some("not-a-uuid".into()), Some(path.clone())),
        first
    );
    // A kept id is read with surrounding whitespace dropped.
    std::fs::write(&path, format!("  {env_id}\n")).unwrap();
    assert_eq!(calling_id_from(None, Some(path.clone())), env_id);
    // A damaged file is replaced.
    std::fs::write(&path, "garbage").unwrap();
    let replaced = calling_id_from(None, Some(path.clone()));
    assert!(uuid::Uuid::parse_str(&replaced).is_ok());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), replaced);
    // Nowhere to keep it: still an id.
    assert!(uuid::Uuid::parse_str(&calling_id_from(None, None)).is_ok());
    let _ = std::fs::remove_dir_all(&dir);

    // The process's id is one id, every time.
    assert_eq!(calling_registration_id(), calling_registration_id());
    assert!(uuid::Uuid::parse_str(calling_registration_id()).is_ok());
}

#[test]
fn only_https_hosts_under_microsoft_without_credentials_pass_the_tld_check() {
    assert!(under_microsoft_tld(
        " https://communications.svc.cloud.microsoft/registrar "
    ));
    assert!(under_microsoft_tld("https://A.B.MICROSOFT/x"));
    for bad in [
        "not a url",
        "https://microsoft.example/x",
        "https://[::1]/x",
        "https://10.0.0.1/x",
        "https://u@x.microsoft/",
        "https://:pw@x.microsoft/",
        "wss://x.microsoft/",
    ] {
        assert!(!under_microsoft_tld(bad), "{bad}");
    }
}

/// Signing out removes this account's kept Trouter endpoint from its
/// profile folder (TASK-0823): both endpoint ids and the chat socket's
/// saved v4/c connection parameters (written owner-only, as the socket
/// keeps them), and nothing else there.
#[test]
fn signing_out_leaves_no_kept_endpoint_in_the_profile() {
    let dir = temp_dir("forget-endpoint").join("profile");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("calling-endpoint-id"), "c\n").unwrap();
    std::fs::write(dir.join("chat-endpoint-id"), "e\nm\n").unwrap();
    let saved = super::super::v4c::Saved {
        service_url: super::super::v4c::service_url("go.trouter.teams.microsoft.com"),
        epid: "synthetic-epid".into(),
        reconnect_url: Some("wss://pub-ent-test-t.trouter.teams.microsoft.com/v4/c".into()),
        connectparams: serde_json::json!({"se": "1", "sig": "synthetic"})
            .as_object()
            .unwrap()
            .clone(),
    };
    let cache = dir.join(super::super::v4c::cache_file_name("synthetic-epid"));
    super::super::v4c::save(&cache, &saved);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&cache).unwrap().permissions().mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "the saved parameters are the owner's only"
        );
    }
    assert_eq!(super::super::v4c::load(&cache), Some(saved));
    std::fs::write(dir.join("config.json"), "{}").unwrap();
    // A second instance's (its own endpoint id) goes too.
    std::fs::write(
        dir.join(super::super::v4c::cache_file_name("second-instance")),
        "{}",
    )
    .unwrap();

    forget_kept_endpoint_in(&dir);
    let left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["config.json"]);
    // Again, with nothing left to remove: fine.
    forget_kept_endpoint_in(&dir);
}
