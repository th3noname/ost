// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Trouter's frame handling and whole sessions: negotiate, the socket.io
//! session, the socket (a local WebSocket server through
//! [`MockServer::websocket_at`]), registration and the event loop, against
//! the local HTTPS test server ([`crate::test_support`]).

use super::*;
use crate::event_hub::{Event, EventKind};
use crate::test_support::{MockServer, Reply, Request, signed_in_config};
use base64::Engine;
use futures::{SinkExt, StreamExt};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::broadcast::{Receiver, error::TryRecvError};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{
    Request as WsRequest, Response as WsResponse,
};

/// Held by the tests that publish or read this process's Trouter
/// endpoints ([`current_endpoint`], [`better_together_endpoint`]).
pub(crate) static ENDPOINTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

type WsServer = websocket::tests::WsServer;

const QUIET: ListenOptions = ListenOptions {
    console: false,
    auto_answer: false,
    better_together: false,
};

const REGISTRAR: &str = "https://teams.microsoft.com/registrar/prod/V2/registrations";
const WORK_SOCKET: &str = "https://pub-ent-test-t.trouter.teams.microsoft.com";
const WORK_SURL: &str = "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/abc/";

fn b64(text: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(text)
}

fn gzip_b64(text: &str) -> String {
    use std::io::Write;
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(text.as_bytes()).unwrap();
    base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap())
}

fn marker() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// A `3:::` data frame posting `body` to `url`.
fn data(id: i64, url: &str, body: &str) -> String {
    format!(
        "3:::{}",
        json!({"id": id, "method": "POST", "url": url, "headers": {}, "body": body})
    )
}

fn parsed(frame: &str) -> DataFrame {
    DataFrame::parse(frame.strip_prefix("3:::").unwrap_or(frame)).unwrap()
}

/// The events carrying `marker` published since `rx` subscribed.
fn marked(rx: &mut Receiver<Event>, marker: &str) -> Vec<(EventKind, String)> {
    let mut got = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(e) if e.json.contains(marker) => got.push((e.kind, e.json)),
            Ok(_) | Err(TryRecvError::Lagged(_)) => {}
            Err(_) => return got,
        }
    }
}

/// Handle one frame as the session does, with the CLI's console output
/// and auto-answer on.
async fn handle(text: &str) {
    let opts = ListenOptions {
        console: true,
        auto_answer: true,
        better_together: false,
    };
    let http = reqwest::Client::new();
    handle_frame(&websocket::Frame::new(text.to_string()), &http, "tok", opts).await;
}

#[tokio::test]
async fn socketio_events_are_published_by_kind() {
    let m = marker();
    let mut rx = crate::event_hub::subscribe();
    let chat = json!({"resourceType": "NewMessage", "resource": {"content": m}}).to_string();
    let inner = json!({"callNotification": {"m": m}}).to_string();
    let wrapped = json!({"evt": 107, "gp": b64(&inner), "to": "NGCallManagerWin"}).to_string();
    let plain_call = json!({"callEnd": {"m": m}, "to": "NGCallManagerWin"}).to_string();
    let broken_call = format!("{{NGCallManagerWin {m}");
    for f in [
        format!("2::{m}"),
        format!("5:3::{chat}"),
        format!(
            "5:4::{}",
            json!({"name": "info", "m": m, "to": "SkypeSpacesWeb"})
        ),
        format!("5:5::{wrapped}"),
        format!("5:6::{plain_call}"),
        format!("5:7::{broken_call}"),
        format!("5:8::not json {m}"),
        format!("6:::1+[{{\"m\":\"{m}\"}}]"),
        format!("6:::{{\"m\":\"{m}\"}}"),
        format!("1::{m}"),
    ] {
        handle(&f).await;
    }
    assert_eq!(
        marked(&mut rx, &m),
        [
            (EventKind::Chat, chat),
            // A call controller's wrapper comes off.
            (EventKind::Call, inner),
            (EventKind::Call, plain_call),
            (EventKind::Call, broken_call),
        ]
    );
}

#[tokio::test]
async fn data_frames_are_published_by_kind() {
    let m = marker();
    let mut rx = crate::event_hub::subscribe();
    let session_url = "/v4/f/abc/bettertogether/session/s-1/receive";
    let room = json!({"sessionMessage": {"m": m}});
    let bt_url = "/v4/f/abc/bettertogether/send";
    let command = |name: &str| {
        json!({"registrationId": "phone-1", "command": name, "commandSequenceNumber": 2,
            "commandDetails": json!({"m": m}).to_string()})
        .to_string()
    };
    let invitation = json!({"callInvitation": {"m": m}}).to_string();
    let controller = json!({"evt": 107, "gp": b64(&invitation)}).to_string();
    let internal = json!({"evt": 107,
        "gp": b64(&json!({"callAgentPath": "ost/controlInput/", "m": m}).to_string())})
    .to_string();
    let not_json = format!("\"callInvitation\" {m}");
    let gzipped = format!(
        "3:::{}",
        json!({"id": 7, "url": "/v4/f/abc/messaging",
            "headers": {"X-Microsoft-Skype-Content-Encoding": "gzip"}, "body": gzip_b64(&not_json)})
    );
    let chat = json!({"resourceType": "NewMessage", "resource": {"m": m}}).to_string();
    for f in [
        data(1, session_url, &room.to_string()),
        data(2, bt_url, &command("Broadcast")),
        // From a phone that isn't paired: turned down, not published.
        data(3, bt_url, &command("Lock")),
        data(4, "/v4/f/abc/", &controller),
        data(5, "/v4/f/abc/", &internal),
        data(6, "/v4/f/abc/NGCallManagerWin", &invitation),
        gzipped,
        data(8, "/v4/f/abc/messaging", &chat),
        data(9, "/v4/f/abc/other", &json!({"m": m}).to_string()),
        format!("3:::{}", json!({"id": 10, "url": format!("/v4/f/abc/{m}")})),
    ] {
        handle(&f).await;
    }
    let got = marked(&mut rx, &m);
    assert_eq!(got.len(), 6, "{got:?}");
    assert_eq!(got[0].0, EventKind::RoomRemote);
    let remote: serde_json::Value = serde_json::from_str(&got[0].1).unwrap();
    assert_eq!(remote, json!({"url": session_url, "body": room}));
    assert_eq!(got[1], (EventKind::BetterTogether, command("Broadcast")));
    assert_eq!(
        &got[2..],
        [
            (EventKind::Call, invitation.clone()),
            (EventKind::Call, invitation),
            (EventKind::Call, not_json),
            (EventKind::Chat, chat),
        ]
    );
}

#[tokio::test]
async fn calendar_changes_are_published_for_the_calendar() {
    // Teams' /tpsUpdate/calendar push, as OST Test 2's socket got it on
    // 2026-12-09 for an event created in Outlook (the body a JSON string
    // whose rawPayload is JSON again).
    let m = marker();
    let mut rx = crate::event_hub::subscribe();
    let raw =
        json!({"ActionType": "Create", "ActionSubType": "CreateCalendarItem", "IsInitiator": true,
        "EventInfo": {"ObjectId": m, "StartTime": "2026-12-09T19:00:00+00:00"}})
        .to_string();
    let scenario =
        json!({"eventType": "CalendarScenario", "version": 410, "rawPayload": raw}).to_string();
    let other = json!({"eventType": "SomethingElse", "m": m}).to_string();
    for f in [
        data(1, "/v4/f/abc/tpsUpdate/calendar", &scenario),
        // Another TPS scenario, or a calendar scenario elsewhere: not ours.
        data(2, "/v4/f/abc/tpsUpdate/calendar", &other),
        data(
            3,
            "/v4/f/abc/tpsUpdate/other",
            &json!({"eventType": "Other", "m": m}).to_string(),
        ),
    ] {
        handle(&f).await;
    }
    assert_eq!(marked(&mut rx, &m), [(EventKind::Calendar, scenario)]);
}

#[test]
fn data_frames_decode_whatever_shape_they_come_in() {
    assert!(DataFrame::parse("[1,2]").is_none());
    assert!(DataFrame::parse("nope").is_none());
    // Names in any case, the url and body under `data`, a non-numeric id.
    let d = DataFrame::parse(r#"{"id":"7","Data":{"URL":"/u","Body":"{\"a\":1}"}}"#).unwrap();
    assert_eq!(d.id, None);
    assert_eq!(d.url, "/u");
    assert_eq!(d.body.as_deref(), Some(r#"{"a":1}"#));
    assert_eq!(d.json, Some(json!({"a": 1})));
    // A url that isn't text names nowhere; a number is no body.
    let d = DataFrame::parse(r#"{"id":2,"url":5,"body":7}"#).unwrap();
    assert_eq!((d.id, d.url.as_str()), (Some(2), ""));
    assert!(d.body.is_none() && d.json.is_none());
    // `data` that isn't an object is ignored.
    let d = DataFrame::parse(r#"{"id":4,"data":"x","body":"{}"}"#).unwrap();
    assert_eq!(d.body.as_deref(), Some("{}"));
    // Said to be gzip but isn't: no body.
    let d = DataFrame::parse(
        &json!({"id": 3, "headers": {"x-microsoft-skype-content-encoding": "GZIP"},
            "body": "{\"a\":1}"})
        .to_string(),
    )
    .unwrap();
    assert!(d.body.is_none() && d.json.is_none());
    // Text that is neither JSON nor base64 + gzip: no body.
    let d = parsed(&data(5, "/x", "plain words"));
    assert!(d.body.is_none());
    // Gzipped text that isn't JSON: the text, no JSON.
    let d = DataFrame::parse(
        &json!({"id": 6, "headers": {"X-Microsoft-Skype-Content-Encoding": "gzip"},
            "body": gzip_b64("plain words")})
        .to_string(),
    )
    .unwrap();
    assert_eq!(d.body.as_deref(), Some("plain words"));
    assert!(d.json.is_none());
}

#[test]
fn call_callbacks_and_wrappers_edge_cases() {
    // A callback whose body isn't JSON is tagged with a null body.
    let f = json!({"id": 1, "url": "/v4/f/abc/callAgent/ep/1/call/end/",
        "headers": {"X-Microsoft-Skype-Content-Encoding": "gzip"}, "body": gzip_b64("bye")})
    .to_string();
    let (v, internal) = data_frame_call(&DataFrame::parse(&f).unwrap()).unwrap();
    assert_eq!(v, r#"{"body":null,"callAgentPath":"call/end/"}"#);
    assert!(!internal);
    // Only a hex tag counts.
    for seg in ["xZZ", "x"] {
        let d = parsed(&data(
            2,
            &format!("/v4/f/abc/{seg}/callAgent/ep/1/call/end/"),
            "{}",
        ));
        let (v, _) = data_frame_call(&d).unwrap();
        assert!(!v.contains("callTag"), "{seg}: {v}");
        assert_eq!(
            tagged_base(WORK_SURL, &format!("/v4/f/abc/{seg}/callAgent/ep/")),
            WORK_SURL
        );
    }
    // No body, or nothing call-like: no call.
    assert!(data_frame_call(&parsed(r#"{"id":3,"url":"/v4/f/abc/callAgent/e/1/x"}"#)).is_none());
    assert!(
        data_frame_call(&parsed(&data(4, "/v4/f/abc/", r#"{"evt":"107","gp":"x"}"#))).is_none()
    );

    // Call controller wrappers.
    let inner = r#"{"callInvitation":{}}"#;
    assert!(is_call_controller_event(&json!({"evt": 107, "cp": "x"})));
    assert!(!is_call_controller_event(&json!({"evt": -1, "gp": "x"})));
    assert!(!is_call_controller_event(&json!({"evt": 107, "cp": 5})));
    assert!(!is_call_controller_event(&json!({"evt": 107})));
    assert_eq!(
        unwrap_call_payload(&json!({"gp": b64(inner)}).to_string()),
        inner
    );
    // A `cp` that doesn't inflate falls back to `gp`.
    assert_eq!(
        unwrap_call_payload(&json!({"cp": "not gzip", "gp": b64(inner)}).to_string()),
        inner
    );
    let invalid = [
        json!({"gp": "!!!"}).to_string(),
        json!({"gp": base64::engine::general_purpose::STANDARD.encode([0xff, 0xfe])}).to_string(),
        "not json".to_string(),
    ];
    for w in &invalid {
        assert_eq!(&unwrap_call_payload(w), w);
    }
    // A wrapped call event on an internal path (with a leading slash) is
    // internal once unwrapped; another path isn't.
    let (inner, internal) =
        socket_call_event(&json!({"gp": b64(r#"{"callAgentPath":"/ost/x/"}"#)}).to_string());
    assert_eq!(inner, r#"{"callAgentPath":"/ost/x/"}"#);
    assert!(internal);
    let (_, internal) =
        socket_call_event(&json!({"gp": b64(r#"{"callAgentPath":"call/ost/"}"#)}).to_string());
    assert!(!internal);
}

#[test]
fn chat_events_unwrap_only_valid_wrappers() {
    let bad_utf8 = base64::engine::general_purpose::STANDARD.encode([0xff, 0xfe]);
    for text in [
        json!({"gp": "!!!"}).to_string(),
        json!({"gp": bad_utf8}).to_string(),
        json!({"cp": "not gzip"}).to_string(),
        "[1]".to_string(),
        "not json".to_string(),
        r#"{"type":"x"}"#.to_string(),
    ] {
        assert!(chat_event_json(&text).is_none(), "{text}");
    }
    let ev = r#"{"Resource":{},"EventMessages":[]}"#;
    assert_eq!(chat_event_json(ev).as_deref(), Some(ev));
}

/// The synchronous replies and the Better Together endpoint follow the
/// endpoints this process has published.
#[tokio::test]
async fn replies_and_endpoints_follow_the_published_session() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    let acceptance = parsed(&data(
        1,
        "/v4/f/abc/callAgent/ep-1/h/call/acceptance",
        r#"{"callAcceptance":{}}"#,
    ));
    // No socket: no acknowledgement, no Better Together endpoint.
    assert!(sync_reply(&acceptance).is_none());
    assert!(better_together_endpoint().is_none());
    {
        let _p = PublishedEndpoints::publish(
            Some((WORK_SURL.into(), "epid".into())),
            Some((WORK_SURL.into(), String::new())),
        );
        let (status, body) = sync_reply(&acceptance).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, acceptance_ack_body(WORK_SURL, "ep-1").to_string());
        // An acceptance path without an acceptance body gets none.
        let other = parsed(&data(
            2,
            "/v4/f/abc/callAgent/ep-1/h/call/acceptance/",
            "{}",
        ));
        assert!(sync_reply(&other).is_none());
        // A room remote session message is acknowledged as received.
        let room = parsed(&data(3, "/v4/f/abc/bettertogether/session/s/receive", "{}"));
        assert_eq!(sync_reply(&room), Some((200, "{}".to_string())));
        // No registrar named: SlimCore's default.
        let (ep, registrar) = better_together_endpoint().unwrap();
        assert_eq!(ep.id, registrar::calling_registration_id());
        assert_eq!(ep.url, crate::api::better_together::trouter_url(WORK_SURL));
        assert_eq!(registrar, crate::api::better_together::REGISTRAR_URL);
    }
    {
        let _p = PublishedEndpoints::publish(None, Some((WORK_SURL.into(), REGISTRAR.into())));
        assert_eq!(better_together_endpoint().unwrap().1, REGISTRAR);
        assert!(current_endpoint().is_none());
    }
    assert!(better_together_endpoint().is_none());
}

// ---- Whole sessions ----

fn negotiated(socketio: &str, surl: &str, registrar: Option<&str>) -> serde_json::Value {
    let mut v = json!({
        "socketio": format!("{socketio}/"), "surl": surl, "url": surl, "ttl": "589000",
        "connectparams": {"sr": "a", "issuer": "b", "sp": "c", "se": "d", "st": "e", "sig": "f"}
    });
    if let Some(r) = registrar {
        v["registrarUrl"] = json!(r);
    }
    v
}

/// The Trouter at `host` negotiates a socket at `socketio` whose
/// socket.io session is `sid`.
fn trouter(
    server: &MockServer,
    host: &str,
    socketio: &str,
    surl: &str,
    registrar: Option<&str>,
    sid: &str,
) {
    server.json(
        "GET",
        &format!("https://{host}/v4/a"),
        200,
        negotiated(socketio, surl, registrar),
    );
    let reply = format!("{sid}:180:180:websocket,xhr-polling");
    server.on("GET", &format!("{socketio}/socket.io/1/"), move |_| {
        Reply::text(200, &reply)
    });
}

/// A local WebSocket server this thread's Trouter sockets go to: `serve`
/// gets each socket with the path and query it was opened with.
async fn ws_server<F, Fut>(server: &MockServer, serve: F)
where
    F: Fn(String, WsServer) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    server.websocket_at(listener.local_addr().unwrap());
    let serve = Arc::new(serve);
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let serve = serve.clone();
            tokio::spawn(async move {
                let mut path = String::new();
                let ws = tokio_tungstenite::accept_hdr_async(
                    tcp,
                    |req: &WsRequest, resp: WsResponse| {
                        path = req.uri().to_string();
                        Ok(resp)
                    },
                )
                .await;
                if let Ok(ws) = ws {
                    serve(path, ws).await;
                }
            });
        }
    });
}

/// The next text frame the client sends.
async fn next_text(ws: &mut WsServer) -> String {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(t))) => return t.to_string(),
            Some(Ok(_)) => {}
            other => panic!("the client went away: {other:?}"),
        }
    }
}

/// The error a short session ended with.
fn ended_with(r: Result<DisconnectReason>) -> anyhow::Error {
    match r {
        Err(e) => e,
        Ok(DisconnectReason::Shutdown) => panic!("the session shut down"),
        Ok(DisconnectReason::Error(e)) => panic!("a short session counted as stable: {e:#}"),
    }
}

fn never() -> std::future::Pending<()> {
    std::future::pending()
}

/// The requests under `prefix`, once there are `n` (spawned requests come
/// a little later).
async fn requests(server: &MockServer, prefix: &str, n: usize) -> Vec<Request> {
    for _ in 0..250 {
        let got = server.requests_to(prefix);
        if got.len() >= n {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    server.requests_to(prefix)
}

/// A work account's session from negotiate to the server's close: the
/// socket.io session and socket under the negotiated epid, the three
/// registrations (with Better Together's transport), the presence
/// endpoint, Teams' `user.activity` report, a pushed chat message
/// confirmed and published, and the chat entry re-registered after a
/// message loss. Its endpoints are withdrawn when it ends.
#[tokio::test]
async fn a_work_session_registers_reports_activity_and_handles_pushes() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    // (Its presence endpoint is published here, whatever an earlier test
    // published under the same kept endpoint id.)
    crate::api::presence::forget_published_endpoint();
    let server = MockServer::start();
    server.sign_in();
    trouter(
        &server,
        session::WORK_HOST,
        WORK_SOCKET,
        WORK_SURL,
        Some(REGISTRAR),
        "SID1",
    );
    server.json("POST", REGISTRAR, 201, json!({}));
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": "test-presence", "expires_in": 3600}),
    );
    server.json(
        "PUT",
        "https://presence.teams.microsoft.com/v1/me/endpoints/",
        200,
        json!({}),
    );
    let m = marker();
    let chat = json!({"resourceType": "NewMessage", "resource": {"content": m}}).to_string();
    let push = data(5, "/v4/f/abc/messaging", &chat);
    let (tx, mut seen) = tokio::sync::mpsc::unbounded_channel::<String>();
    ws_server(&server, move |path, mut ws| {
        let (tx, push) = (tx.clone(), push.clone());
        async move {
            let _ = tx.send(path);
            ws.send(Message::text("1::")).await.unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            let _ = tx.send(format!("{:?}", current_endpoint()));
            let bt = better_together_endpoint().map(|(e, r)| (e.id, e.url, r));
            let _ = tx.send(format!("{bt:?}"));
            ws.send(Message::text("6:::1+[]")).await.unwrap();
            ws.send(Message::text(push)).await.unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            ws.send(Message::text(r#"5:9::{"name":"trouter.message_loss"}"#))
                .await
                .unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            ws.close(None).await.unwrap();
        }
    })
    .await;
    let mut events = crate::event_hub::subscribe();
    let opts = ListenOptions {
        better_together: true,
        ..QUIET
    };
    let ended = tokio::time::timeout(Duration::from_secs(20), connect_and_run_inner(opts, &never))
        .await
        .expect("the session ends");
    let err = ended_with(ended);
    assert!(
        format!("{err:#}").contains("WebSocket closed by server"),
        "{err:#}"
    );

    let negotiate = &server.requests_to("https://go.trouter.teams.microsoft.com/v4/a")[0];
    assert_eq!(negotiate.header("x-skypetoken"), Some("test-skype"));
    let epid = negotiate.query("epid").unwrap();
    // The chat socket is the kept endpoint (TASK-0707: Trouter delivers what
    // it stored for it while OST was away).
    assert_eq!(epid, super::registrar::messaging_endpoint_id());
    let sid = &server.requests_to(&format!("{WORK_SOCKET}/socket.io/1/"))[0];
    assert_eq!(sid.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(sid.query("epid").as_deref(), Some(epid.as_str()));
    let opened = crate::test_support::websockets_opened();
    assert_eq!(opened.len(), 1);
    assert!(
        opened[0].starts_with(
            "wss://pub-ent-test-t.trouter.teams.microsoft.com/socket.io/1/websocket/SID1?"
        ),
        "{}",
        opened[0]
    );
    assert!(
        opened[0].ends_with(&format!("&epid={epid}")),
        "{}",
        opened[0]
    );

    let path = seen.recv().await.unwrap();
    assert!(path.starts_with("/socket.io/1/websocket/SID1?"), "{path}");
    // Teams' activity report, asking for an ack.
    let report = seen.recv().await.unwrap();
    let (head, body) = report.split_once("::").unwrap();
    assert_eq!(head, "5:1+");
    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["name"], "user.activity");
    assert_eq!(body["args"][0]["state"], "active");
    assert!(
        body["args"][0]["cv"].as_str().unwrap().ends_with(".0.1"),
        "{body}"
    );
    // Published once registered.
    assert_eq!(
        seen.recv().await.unwrap(),
        format!("{:?}", Some((WORK_SURL.to_string(), epid.clone())))
    );
    let bt_allowed = crate::policy::current().better_together_allowed();
    let want_bt = bt_allowed.then(|| {
        (
            registrar::calling_registration_id().to_string(),
            crate::api::better_together::trouter_url(WORK_SURL),
            REGISTRAR.to_string(),
        )
    });
    assert_eq!(seen.recv().await.unwrap(), format!("{want_bt:?}"));
    assert_eq!(seen.recv().await.unwrap(), r#"3:::{"id":5,"status":200}"#);
    assert_eq!(seen.recv().await.unwrap(), "6:9::");

    // The three registrations, then the chat entry's 1.9 re-registration.
    let regs: Vec<_> = requests(&server, REGISTRAR, 4)
        .await
        .iter()
        .map(|r| {
            assert_eq!(r.header("x-skypetoken"), Some("test-skype"));
            r.json()
        })
        .collect();
    assert_eq!(regs.len(), 4);
    assert_eq!(regs[0]["registrationId"], epid.as_str());
    assert_eq!(
        regs[0]["clientDescription"]["templateKey"],
        "TeamsCDLWebWorker_2.1"
    );
    assert_eq!(
        regs[2]["transports"]["TROUTER"].as_array().unwrap().len(),
        if bt_allowed { 2 } else { 1 }
    );
    assert_eq!(
        regs[3]["clientDescription"]["templateKey"],
        "TeamsCDLWebWorker_1.9"
    );
    assert_eq!(regs[3]["registrationId"], epid.as_str());
    // The presence endpoint, so the user isn't shown offline.
    let put = server.requests_to("https://presence.teams.microsoft.com/v1/me/endpoints/");
    assert_eq!(put.len(), 1);
    assert_eq!(put[0].header("x-ms-endpoint-id"), Some(epid.as_str()));
    assert_eq!(put[0].json()["id"], epid.as_str());

    let mut connected = false;
    let mut chats = Vec::new();
    loop {
        match events.try_recv() {
            Ok(e) if e.kind == EventKind::Connected => connected = true,
            Ok(e) if e.json.contains(&m) => chats.push((e.kind, e.json)),
            Ok(_) | Err(TryRecvError::Lagged(_)) => {}
            Err(_) => break,
        }
    }
    assert!(connected);
    assert_eq!(chats, [(EventKind::Chat, chat)]);
    // Withdrawn with the session.
    assert!(current_endpoint().is_none());
    assert!(better_together_endpoint().is_none());
}

/// A personal account runs its chat socket at the Skype Trouter and a
/// calling socket at Teams', each registered at its own registrar, until
/// shutdown. A first frame that isn't the handshake doesn't stop either.
#[tokio::test]
async fn a_personal_account_runs_chat_and_calling_sockets_until_shutdown() {
    const CHAT_SOCKET: &str = "https://pub-csm-test-t.trouter.skype.com";
    const CHAT_SURL: &str = "https://pub-csm-test-f.trouter.skype.com:3443/v4/f/chat/";
    const CALL_SURL: &str = "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/call/";
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    let server = MockServer::start();
    let mut config = signed_in_config();
    config.auth_flow = Some(crate::auth::TEAMS_LIVE_FLOW.into());
    server.sign_in_with(config);
    trouter(
        &server,
        session::PERSONAL_HOST,
        CHAT_SOCKET,
        CHAT_SURL,
        None,
        "CHATSID",
    );
    trouter(
        &server,
        session::WORK_HOST,
        WORK_SOCKET,
        CALL_SURL,
        None,
        "CALLSID",
    );
    server.json("POST", registrar::PERSONAL_REGISTRAR, 202, json!({}));
    server.json(
        "POST",
        registrar::PERSONAL_CALLING_REGISTRAR,
        201,
        json!({}),
    );
    let m = marker();
    let invitation = json!({"callInvitation": {"m": m}}).to_string();
    let call_push = data(
        21,
        "/v4/f/call/",
        &json!({"evt": 107, "gp": b64(&invitation)}).to_string(),
    );
    let (tx, mut seen) = tokio::sync::mpsc::unbounded_channel::<(String, String)>();
    ws_server(&server, move |path, mut ws| {
        let (tx, call_push) = (tx.clone(), call_push.clone());
        async move {
            ws.send(Message::text("0::")).await.unwrap();
            if path.contains("/websocket/CHATSID?") {
                let _ = tx.send(("chat".into(), next_text(&mut ws).await));
                ws.send(Message::text("6:::1")).await.unwrap();
            } else {
                ws.send(Message::text(call_push)).await.unwrap();
                let _ = tx.send(("call".into(), next_text(&mut ws).await));
                let _ = tx.send(("endpoint".into(), format!("{:?}", current_endpoint())));
            }
            while let Some(Ok(_)) = ws.next().await {}
        }
    })
    .await;
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let shutdown = move || {
        let mut rx = stop_rx.clone();
        async move {
            let _ = rx.wait_for(|stop| *stop).await;
        }
    };
    let driver = async {
        let mut got = std::collections::HashMap::new();
        while got.len() < 3 {
            let (k, v) = seen.recv().await.unwrap();
            got.insert(k, v);
        }
        stop_tx.send(true).unwrap();
        got
    };
    let mut events = crate::event_hub::subscribe();
    let (ended, got) = tokio::time::timeout(Duration::from_secs(20), async {
        tokio::join!(listen(ListenOptions::EMBEDDED, shutdown), driver)
    })
    .await
    .expect("both sockets shut down");
    ended.unwrap();

    let chat_epid = server.requests_to("https://go.trouter.skype.com/v4/a")[0]
        .query("epid")
        .unwrap();
    let call_epid = server.requests_to("https://go.trouter.teams.microsoft.com/v4/a")[0]
        .query("epid")
        .unwrap();
    assert_ne!(chat_epid, call_epid);
    let mut opened = crate::test_support::websockets_opened();
    opened.sort();
    assert_eq!(opened.len(), 2);
    assert!(
        opened[0]
            .starts_with("wss://pub-csm-test-t.trouter.skype.com/socket.io/1/websocket/CHATSID?"),
        "{}",
        opened[0]
    );
    assert!(
        opened[1].starts_with(
            "wss://pub-ent-test-t.trouter.teams.microsoft.com/socket.io/1/websocket/CALLSID?"
        ),
        "{}",
        opened[1]
    );

    assert!(got["chat"].starts_with("5:1+::"), "{}", got["chat"]);
    assert!(got["chat"].contains("user.activity"), "{}", got["chat"]);
    assert_eq!(got["call"], r#"3:::{"id":21,"status":200}"#);
    // Call signalling names the calling socket.
    assert_eq!(
        got["endpoint"],
        format!("{:?}", Some((CALL_SURL.to_string(), call_epid.clone())))
    );

    let chat_regs = server.requests_to(registrar::PERSONAL_REGISTRAR);
    assert_eq!(chat_regs.len(), 2);
    assert_eq!(chat_regs[0].json()["registrationId"], chat_epid.as_str());
    assert_eq!(
        chat_regs[1].json()["registrationId"],
        format!("{chat_epid}_GG")
    );
    let call_regs = server.requests_to(registrar::PERSONAL_CALLING_REGISTRAR);
    assert_eq!(call_regs.len(), 2);
    assert_eq!(call_regs[0].json()["registrationId"], call_epid.as_str());
    assert_eq!(
        call_regs[0].json()["transports"]["TROUTER"][0]["path"],
        CALL_SURL
    );
    assert_eq!(
        call_regs[1].json()["registrationId"],
        format!("{call_epid}-gg")
    );
    assert!(server.requests_to(REGISTRAR).is_empty());

    assert_eq!(marked(&mut events, &m), [(EventKind::Call, invitation)]);
    assert!(current_endpoint().is_none());
}

/// A session that fails is retried after a second, then two, for each
/// socket, until shutdown.
#[tokio::test]
async fn failed_sessions_are_retried_until_shutdown() {
    let server = MockServer::start();
    let mut config = signed_in_config();
    config.auth_flow = Some(crate::auth::TEAMS_LIVE_FLOW.into());
    server.sign_in_with(config);
    let chat = Arc::new(AtomicUsize::new(0));
    let call = Arc::new(AtomicUsize::new(0));
    for (host, n) in [
        ("https://go.trouter.skype.com/v4/a", chat.clone()),
        ("https://go.trouter.teams.microsoft.com/v4/a", call.clone()),
    ] {
        server.on("GET", host, move |_| {
            n.fetch_add(1, Ordering::SeqCst);
            Reply::text(503, "down")
        });
    }
    let (c, k) = (chat.clone(), call.clone());
    let shutdown = move || {
        let (c, k) = (c.clone(), k.clone());
        async move {
            while c.load(Ordering::SeqCst) < 2 || k.load(Ordering::SeqCst) < 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    };
    let started = std::time::Instant::now();
    tokio::time::timeout(
        Duration::from_secs(20),
        listen(ListenOptions::CLI, shutdown),
    )
    .await
    .expect("shut down")
    .unwrap();
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(chat.load(Ordering::SeqCst), 2);
    assert_eq!(call.load(Ordering::SeqCst), 2);
}

/// No session starts without a live Skype token, and nothing is sent.
#[tokio::test]
async fn a_session_needs_a_live_skype_token() {
    let server = MockServer::start();
    server.sign_in_with(Config::default());
    let err = ended_with(connect_and_run_inner(QUIET, &never).await);
    assert!(
        format!("{err:#}").contains("No skype token found"),
        "{err:#}"
    );
    let mut lapsed = Config::default();
    lapsed.set_skype_token("old".into(), Some(60));
    server.sign_in_with(lapsed);
    let err = ended_with(connect_and_run_inner(QUIET, &never).await);
    assert!(
        format!("{err:#}").contains("Skype token expired"),
        "{err:#}"
    );
    let err = ended_with(calling_session(QUIET, &never).await);
    assert!(
        format!("{err:#}").contains("No usable Skype token for the calling socket"),
        "{err:#}"
    );
    assert!(server.requests().is_empty());
}

/// A lapsed Skype token is renewed before connecting; a renewal that fails
/// ends the attempt before Trouter is asked.
#[tokio::test]
async fn a_failed_token_renewal_ends_the_attempt() {
    let server = MockServer::start();
    let mut config = signed_in_config();
    config.set_skype_token("old".into(), Some(60));
    server.sign_in_with(config);
    server.on("POST", "https://login.microsoftonline.com/", |_| {
        Reply::json(
            400,
            json!({"error": "temporarily_unavailable", "error_description": "try later"}),
        )
    });
    let err = ended_with(connect_and_run_inner(QUIET, &never).await);
    assert!(
        format!("{err:#}").contains("Token refresh failed"),
        "{err:#}"
    );
    assert!(
        !server
            .requests_to("https://login.microsoftonline.com/")
            .is_empty()
    );
    assert!(server.requests_to("https://go.trouter").is_empty());
}

/// A socket closed before its handshake, a registration turned down, and
/// a connection dropped mid-session each end the session with their error.
#[tokio::test]
async fn sessions_that_break_end_with_their_error() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    let server = MockServer::start();
    server.sign_in();
    // No registrar named: SlimCore's default, which first turns it down.
    trouter(
        &server,
        session::WORK_HOST,
        WORK_SOCKET,
        WORK_SURL,
        None,
        "SID",
    );
    let default_registrar = crate::api::better_together::REGISTRAR_URL;
    server.on("POST", default_registrar, |_| Reply::text(500, "no"));
    let round = Arc::new(AtomicUsize::new(0));
    ws_server(&server, move |_, mut ws| {
        let n = round.fetch_add(1, Ordering::SeqCst);
        async move {
            match n {
                0 => {
                    let _ = ws.close(None).await;
                }
                1 => {
                    ws.send(Message::text("1::")).await.unwrap();
                    while let Some(Ok(_)) = ws.next().await {}
                }
                _ => {
                    ws.send(Message::text("1::")).await.unwrap();
                    // The activity report, then gone without a close.
                    let _ = next_text(&mut ws).await;
                    drop(ws);
                }
            }
        }
    })
    .await;
    let run = || async {
        tokio::time::timeout(
            Duration::from_secs(20),
            connect_and_run_inner(QUIET, &never),
        )
        .await
        .expect("the session ends")
    };

    let err = ended_with(run().await);
    assert!(
        format!("{err:#}").contains("Connection closed before handshake"),
        "{err:#}"
    );

    let err = ended_with(run().await);
    let msg = format!("{err:#}");
    assert!(
        msg.contains("Initial registrar registration failed"),
        "{msg}"
    );
    assert!(msg.contains("500"), "{msg}");
    assert_eq!(server.requests_to(default_registrar).len(), 1);
    assert!(current_endpoint().is_none());

    server.json("POST", default_registrar, 201, json!({}));
    let err = ended_with(run().await);
    assert!(
        format!("{err:#}").contains("WebSocket recv error"),
        "{err:#}"
    );
    assert_eq!(server.requests_to(default_registrar).len(), 4);
    assert_eq!(crate::test_support::websockets_opened().len(), 3);
    assert!(current_endpoint().is_none());
}

/// TASK-0707: Trouter's loss report reaches the app once per flow tag (a
/// repeat of the same report isn't told again), and each report is
/// acknowledged with `trouter.processed_message_loss`, as Teams does.
#[tokio::test]
async fn a_message_loss_is_told_once_and_acknowledged() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    // (Its presence endpoint is published here, whatever an earlier test
    // published under the same kept endpoint id.)
    crate::api::presence::forget_published_endpoint();
    let server = MockServer::start();
    server.sign_in();
    trouter(
        &server,
        session::WORK_HOST,
        WORK_SOCKET,
        WORK_SURL,
        Some(REGISTRAR),
        "SID1",
    );
    server.json("POST", REGISTRAR, 201, json!({}));
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": "test-presence", "expires_in": 3600}),
    );
    server.json(
        "PUT",
        "https://presence.teams.microsoft.com/v1/me/endpoints/",
        200,
        json!({}),
    );
    let loss = r#"{"name":"trouter.message_loss","args":[{"droppedIndicators":[{"tag":"","etag":"2026-12-15T08:28:26.1Z"},{"tag":"messaging","etag":"2026-12-15T08:28:26.2Z"},{"tag":"tps","etag":"2026-12-15T08:28:26.3Z"}]}]}"#;
    let (tx, mut seen) = tokio::sync::mpsc::unbounded_channel::<String>();
    ws_server(&server, move |_path, mut ws| {
        let tx = tx.clone();
        async move {
            ws.send(Message::text("1::")).await.unwrap();
            // (user.activity)
            let _ = next_text(&mut ws).await;
            ws.send(Message::text("6:::1+[]")).await.unwrap();
            for n in [2, 3] {
                ws.send(Message::text(format!("5:{n}::{loss}")))
                    .await
                    .unwrap();
                let _ = tx.send(next_text(&mut ws).await);
                let _ = tx.send(next_text(&mut ws).await);
            }
            ws.close(None).await.unwrap();
        }
    })
    .await;
    let mut events = crate::event_hub::subscribe();
    let ended = tokio::time::timeout(
        Duration::from_secs(20),
        connect_and_run_inner(QUIET, &never),
    )
    .await
    .expect("the session ends");
    let _ = ended_with(ended);

    for n in [2, 3] {
        // The socket.io ack, then Teams' processed acknowledgement.
        assert_eq!(seen.recv().await.unwrap(), format!("6:{n}::"));
        let ack = seen.recv().await.unwrap();
        let body: serde_json::Value =
            serde_json::from_str(ack.strip_prefix("5:::").unwrap()).unwrap();
        assert_eq!(body["name"], "trouter.processed_message_loss");
        assert_eq!(
            body["args"][0]["droppedIndicators"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["tag"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["", "messaging", "tps"]
        );
    }
    let mut told = Vec::new();
    while let Ok(ev) = events.try_recv() {
        if ev.kind == EventKind::MessageLoss {
            told.push(ev.json);
        }
    }
    assert_eq!(told, [r#"{"tags":["","messaging","tps"]}"#]);
}

/// The mocks a work session needs besides its Trouter: the registrar, the
/// presence token and the presence endpoint.
fn work_services(server: &MockServer) {
    server.sign_in();
    server.json("POST", REGISTRAR, 201, json!({}));
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": "test-presence", "expires_in": 3600}),
    );
    server.json(
        "PUT",
        "https://presence.teams.microsoft.com/v1/me/endpoints/",
        200,
        json!({}),
    );
}

const CHECK: &str = "https://go.trouter.teams.microsoft.com/?check";
/// A `v4/c` socket's next address (made up, as every parameter here).
const RECONNECT: &str = "wss://pub-ent-test-t.trouter.teams.microsoft.com:443/v4/c";

/// The server's `trouter.connected`, with made-up connection parameters
/// that last two hours.
fn trouter_connected(ccid: &str) -> String {
    let se = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis()
        + 7_200_000)
        .to_string();
    format!(
        "5:::{}",
        json!({"name": "trouter.connected", "args": [{
            "id": "conn-1", "ccid": ccid, "surl": WORK_SURL, "ttl": "3600",
            "reconnectUrl": RECONNECT, "registrarUrl": REGISTRAR,
            "connectparams": {"sr": "synthetic", "se": se, "sig": "synthetic-sig"}
        }]})
    )
}

/// The chat socket on `v4/c` (TASK-0823), as Teams' Trouter client opens
/// it: the check request (no token), the go host's `/v4/c` socket with
/// Teams' parameters and no negotiate, `user.authenticate` after `1::`,
/// registration and the call endpoint at the `surl` of `trouter.connected`,
/// a stored push answered with its headers carried back and published.
/// The next session connects at the saved `reconnectUrl` with the `ccid`
/// and the connection parameters the first was given.
#[tokio::test]
async fn a_v4c_session_connects_as_teams_and_the_next_one_comes_back() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    crate::api::presence::forget_published_endpoint();
    v4c::test_wire::set_v4c(true);
    let server = MockServer::start();
    work_services(&server);
    server.on("GET", CHECK, |_| Reply::text(200, "Trouter"));
    let m = marker();
    let chat = json!({"resourceType": "NewMessage", "resource": {"content": m}}).to_string();
    let stored = format!(
        "3:::{}",
        json!({"id": 5, "method": "POST", "url": "/v4/f/abc/messaging",
               "headers": {"MS-CV": "cv-test.1", "trouter-request": "{\"id\":\"r-1\",\"mstore\":true,\"flow\":\"messaging\"}"},
               "body": chat})
    );
    // A push before trouter.connected: unanswered and not kept (Trouter
    // delivers it again), as Teams' client handles requests only once
    // connected.
    let m0 = marker();
    let early_chat = json!({"resourceType": "NewMessage", "resource": {"content": m0}}).to_string();
    let early = data(3, "/v4/f/abc/messaging", &early_chat);
    let (tx, mut seen) = tokio::sync::mpsc::unbounded_channel::<String>();
    let sessions = Arc::new(AtomicUsize::new(0));
    ws_server(&server, move |path, mut ws| {
        let early = early.clone();
        let (tx, stored, n) = (
            tx.clone(),
            stored.clone(),
            sessions.fetch_add(1, Ordering::SeqCst),
        );
        async move {
            let _ = tx.send(path);
            ws.send(Message::text("1::")).await.unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            if n > 0 {
                ws.close(None).await.unwrap();
                return;
            }
            ws.send(Message::text(early)).await.unwrap();
            // (the server's heartbeat, echoed; no reply to the early push
            // comes before it)
            ws.send(Message::text("2::")).await.unwrap();
            ws.send(Message::text(trouter_connected("cc-1")))
                .await
                .unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            // user.activity, acked
            let _ = tx.send(next_text(&mut ws).await);
            let _ = tx.send(format!("{:?}", current_endpoint()));
            ws.send(Message::text("6:::1+[]")).await.unwrap();
            ws.send(Message::text(stored)).await.unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            ws.close(None).await.unwrap();
        }
    })
    .await;
    let mut events = crate::event_hub::subscribe();
    let first = tokio::time::timeout(
        Duration::from_secs(20),
        connect_and_run_inner(QUIET, &never),
    )
    .await
    .expect("the session ends");
    assert!(format!("{:#}", ended_with(first)).contains("WebSocket closed by server"));

    let epid = super::registrar::messaging_endpoint_id();
    // The check: the go host's, Teams' parameters, no token.
    let check = &server.requests_to(CHECK)[0];
    assert_eq!(check.header("x-skypetoken"), None);
    assert_eq!(check.header("accept"), Some("text/plain"));
    assert_eq!(check.query("epid").as_deref(), Some(epid));
    assert!(check.query("cor_id").is_some_and(|c| !c.is_empty()));
    assert_eq!(check.query("tc"), Some(v4c::tc()));
    // No negotiate, no socket.io session.
    assert!(
        server
            .requests_to("https://go.trouter.teams.microsoft.com/v4/a")
            .is_empty()
    );
    let opened = crate::test_support::websockets_opened();
    assert!(
        opened[0].starts_with("wss://go.trouter.teams.microsoft.com/v4/c?tc="),
        "{}",
        opened[0]
    );
    assert!(
        opened[0].contains(&format!("&timeout=40&epid={epid}&ccid=&cor_id=")),
        "{}",
        opened[0]
    );
    let path = seen.recv().await.unwrap();
    assert!(path.starts_with("/v4/c?tc="), "{path}");

    // user.authenticate: the token and Teams' headers, nothing saved yet.
    let auth: serde_json::Value =
        serde_json::from_str(seen.recv().await.unwrap().strip_prefix("5:::").unwrap()).unwrap();
    assert_eq!(auth["name"], "user.authenticate");
    assert_eq!(auth["args"][0]["headers"]["X-Skypetoken"], "test-skype");
    assert_eq!(auth["args"][0]["headers"]["X-MS-Migration"], "True");
    assert!(auth["args"][0].get("connectparams").is_none());
    // The server's heartbeat echoed.
    assert_eq!(seen.recv().await.unwrap(), "2::");
    let report = seen.recv().await.unwrap();
    assert!(
        report.starts_with("5:1+::") && report.contains("user.activity"),
        "{report}"
    );
    // Registered and published at trouter.connected's surl.
    assert_eq!(
        seen.recv().await.unwrap(),
        format!("{:?}", Some((WORK_SURL.to_string(), epid.to_string())))
    );
    let regs = requests(&server, REGISTRAR, 3).await;
    assert_eq!(regs[0].json()["registrationId"], epid);
    assert!(
        regs[0].json()["transports"]["TROUTER"][0]["path"]
            .as_str()
            .unwrap()
            .starts_with(WORK_SURL)
    );
    // The stored push's reply: its headers carried back as Teams' client
    // does.
    let reply: serde_json::Value =
        serde_json::from_str(seen.recv().await.unwrap().strip_prefix("3:::").unwrap()).unwrap();
    assert_eq!(reply["id"], 5);
    assert_eq!(reply["status"], 200);
    assert_eq!(reply["headers"]["MS-CV"], "cv-test.1.0");
    assert_eq!(
        reply["headers"]["trouter-request"],
        "{\"id\":\"r-1\",\"mstore\":true,\"flow\":\"messaging\"}"
    );
    assert_eq!(reply["headers"]["trouter-client"], "{\"cd\":0}");
    let (mut chats, mut early_seen) = (Vec::new(), 0);
    while let Ok(e) = events.try_recv() {
        if e.json.contains(&m) {
            chats.push(e.kind);
        }
        if e.json.contains(&m0) {
            early_seen += 1;
        }
    }
    assert_eq!(chats, [EventKind::Chat]);
    // The push before trouter.connected was neither answered (the client's
    // next frame after user.authenticate was the 2:: echo) nor published.
    assert_eq!(early_seen, 0);
    assert!(current_endpoint().is_none());

    // The next session: at the saved reconnectUrl, with the ccid and the
    // connection parameters it was given.
    let second = tokio::time::timeout(
        Duration::from_secs(20),
        connect_and_run_inner(QUIET, &never),
    )
    .await
    .expect("the session ends");
    assert!(format!("{:#}", ended_with(second)).contains("closed"));
    let opened = crate::test_support::websockets_opened();
    assert!(
        opened[1].starts_with("wss://pub-ent-test-t.trouter.teams.microsoft.com/v4/c?tc="),
        "{}",
        opened[1]
    );
    assert!(opened[1].contains("&ccid=cc-1&"), "{}", opened[1]);
    let _path = seen.recv().await.unwrap();
    let auth: serde_json::Value =
        serde_json::from_str(seen.recv().await.unwrap().strip_prefix("5:::").unwrap()).unwrap();
    assert_eq!(auth["args"][0]["connectparams"]["sig"], "synthetic-sig");
    assert_eq!(auth["args"][0]["connectparams"]["sr"], "synthetic");
    assert!(
        auth["args"][0]["connectparams"]
            .get("reconnectUrl")
            .is_none()
    );
    v4c::test_wire::set_v4c(false);
}

/// The fallback (red drill for it: TASK-0823): a Trouter that refuses the
/// check fails three attempts on `v4/c`; the fourth connects on socket.io,
/// where chat pushes are delivered as before.
#[tokio::test]
async fn a_refused_check_falls_back_to_socketio_with_pushes_working() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    crate::api::presence::forget_published_endpoint();
    v4c::test_wire::set_v4c(true);
    let server = MockServer::start();
    work_services(&server);
    trouter(
        &server,
        session::WORK_HOST,
        WORK_SOCKET,
        WORK_SURL,
        Some(REGISTRAR),
        "SID1",
    );
    server.on("GET", CHECK, |_| Reply::text(503, "no"));
    let m = marker();
    let chat = json!({"resourceType": "NewMessage", "resource": {"content": m}}).to_string();
    let push = data(5, "/v4/f/abc/messaging", &chat);
    let (tx, mut seen) = tokio::sync::mpsc::unbounded_channel::<String>();
    ws_server(&server, move |path, mut ws| {
        let (tx, push) = (tx.clone(), push.clone());
        async move {
            let _ = tx.send(path);
            ws.send(Message::text("1::")).await.unwrap();
            // user.activity, acked
            let _ = next_text(&mut ws).await;
            ws.send(Message::text("6:::1+[]")).await.unwrap();
            ws.send(Message::text(push)).await.unwrap();
            let _ = tx.send(next_text(&mut ws).await);
            ws.close(None).await.unwrap();
        }
    })
    .await;
    for _ in 0..v4c::CHECK_FAILURES_RETRIED {
        let e = ended_with(connect_and_run_inner(QUIET, &never).await);
        assert!(
            format!("{e:#}").contains("Trouter check answered 503"),
            "{e:#}"
        );
    }
    assert!(crate::test_support::websockets_opened().is_empty());
    let mut events = crate::event_hub::subscribe();
    let fourth = tokio::time::timeout(
        Duration::from_secs(20),
        connect_and_run_inner(QUIET, &never),
    )
    .await
    .expect("the session ends");
    assert!(format!("{:#}", ended_with(fourth)).contains("WebSocket closed by server"));
    assert_eq!(server.requests_to(CHECK).len(), 4);
    let path = seen.recv().await.unwrap();
    assert!(path.starts_with("/socket.io/1/websocket/SID1?"), "{path}");
    // The push confirmed as on socket.io, and published.
    assert_eq!(seen.recv().await.unwrap(), r#"3:::{"id":5,"status":200}"#);
    let mut chats = Vec::new();
    while let Ok(e) = events.try_recv() {
        if e.json.contains(&m) {
            chats.push(e.kind);
        }
    }
    assert_eq!(chats, [EventKind::Chat]);
    v4c::test_wire::set_v4c(false);
}

/// A sign-out while the socket waits for `trouter.connected` keeps nothing
/// of that connect (Codex on TASK-0823): sign-out removed the saved
/// connection parameters, and the connect begun before it neither writes
/// them back nor keeps its `ccid`.
#[tokio::test]
async fn a_sign_out_while_connecting_keeps_no_connection_parameters() {
    let _endpoints = ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    v4c::test_wire::set_v4c(true);
    let server = MockServer::start();
    server.sign_in();
    server.on("GET", CHECK, |_| Reply::text(200, "Trouter"));
    ws_server(&server, move |_path, mut ws| async move {
        ws.send(Message::text("1::")).await.unwrap();
        // (user.authenticate)
        let _ = next_text(&mut ws).await;
        // The user signs out while the socket waits.
        crate::auth::oauth::sign_out_on_this_thread();
        ws.send(Message::text(trouter_connected("cc-9")))
            .await
            .unwrap();
        let _ = ws.next().await;
    })
    .await;
    let http = crate::auth::token_hosts::http_client();
    let opened = v4c::open(&http, "test-skype", session::WORK_HOST, "ep-signout").await;
    assert!(opened.is_ok(), "the socket itself connects");
    assert!(
        v4c::attempts()
            .saved(session::WORK_HOST, "ep-signout")
            .is_none()
    );
    assert_eq!(v4c::attempts().ccid, "");
    v4c::test_wire::set_v4c(false);
}
