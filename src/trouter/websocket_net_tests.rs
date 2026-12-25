// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Trouter socket against a local WebSocket server.

use super::tests::{WsServer, connect_local, local_server};
use super::*;
use crate::test_support::{MockServer, websockets_opened};
use serde_json::json;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response as ServerResponse};

const SOCKET: &str = "pub-ent-test-t.trouter.teams.microsoft.com";

fn session(socketio: &str) -> SessionResponse {
    serde_json::from_value(json!({
        "socketio": socketio,
        "surl": "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/abc/",
        "url": "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/abc/",
        "ttl": 3600,
        "connectparams": {"sr": "a", "issuer": "b", "sp": "c", "se": "d", "st": "e", "sig": "f"}
    }))
    .unwrap()
}

/// Every message the server reads until the client goes away.
async fn read_all(ws: &mut WsServer) -> Vec<Message> {
    let mut got = Vec::new();
    while let Some(Ok(m)) = ws.next().await {
        got.push(m);
    }
    got
}

fn texts(msgs: &[Message]) -> Vec<String> {
    msgs.iter()
        .filter_map(|m| match m {
            Message::Text(t) => Some(t.to_string()),
            _ => None,
        })
        .collect()
}

/// `connect` opens the negotiated socket's checked `wss://` address (here
/// routed to a local server), with the session id in its path.
#[tokio::test]
async fn connect_opens_the_sessions_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (seen_tx, seen) = tokio::sync::oneshot::channel::<String>();
    let (got_tx, mut got) = tokio::sync::mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut ws =
            tokio_tungstenite::accept_hdr_async(tcp, |req: &Request, resp: ServerResponse| {
                let _ = seen_tx.send(req.uri().to_string());
                Ok(resp)
            })
            .await
            .unwrap();
        ws.send(Message::text("1::")).await.unwrap();
        for t in texts(&read_all(&mut ws).await) {
            let _ = got_tx.send(t);
        }
    });
    let server = MockServer::start();
    server.websocket_at(addr);
    let s = session(&format!("https://{SOCKET}/"));
    let mut sock = TrouterSocket::connect(&s, "SID", "ep-1").await.unwrap();

    let want = s.ws_url("SID", "ep-1").replacen("https://", "wss://", 1);
    assert_eq!(websockets_opened(), vec![want.clone()]);
    let path = seen.await.unwrap();
    assert!(
        path.starts_with("/socket.io/1/websocket/SID?v=v4&sr=a&"),
        "{path}"
    );
    assert!(want.ends_with(&path), "{want} / {path}");

    assert_eq!(sock.recv_frame().await.unwrap().as_deref(), Some("1::"));
    sock.send_text("2::").await.unwrap();
    // The server hands over what it read once the client has gone.
    drop(sock);
    assert_eq!(got.recv().await.as_deref(), Some("2::"));
}

/// A socket the negotiate answer names off Microsoft's services is never
/// opened (cleartext neither: `the_socket_is_only_opened_encrypted_at_microsoft`).
#[tokio::test]
async fn connect_refuses_a_socket_off_microsoft() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = MockServer::start();
    server.websocket_at(listener.local_addr().unwrap());
    for socketio in [
        "https://trouter.example.com/",
        "https://10.0.0.1/",
        &format!("https://{SOCKET}.example.com/"),
    ] {
        let err = match TrouterSocket::connect(&session(socketio), "SID", "e").await {
            Err(e) => e,
            Ok(_) => panic!("{socketio} was opened"),
        };
        assert!(format!("{err:#}").contains("Trouter socket"), "{err:#}");
    }
    assert!(websockets_opened().is_empty());
}

#[tokio::test]
async fn connect_reports_a_socket_that_cant_be_reached() {
    let addr = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap()
    };
    let server = MockServer::start();
    server.websocket_at(addr);
    let err = match TrouterSocket::connect(&session(&format!("https://{SOCKET}")), "S", "e").await {
        Err(e) => e,
        Ok(_) => panic!("a closed port was opened"),
    };
    assert!(
        format!("{err:#}").contains("WebSocket connection failed"),
        "{err:#}"
    );
}

/// A server that takes the connection but never answers the upgrade is
/// given up after [`CONNECT_TIMEOUT`].
#[tokio::test(start_paused = true)]
async fn an_unanswered_upgrade_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    let err = match connect_with_timeout(url.as_str()).await {
        Err(e) => e,
        Ok(_) => panic!("an unanswered upgrade connected"),
    };
    assert_eq!(err.to_string(), "WebSocket connection timed out after 20 s");
    drop(listener);
}

/// Control frames: binary is ignored, a ping is answered with its
/// payload, a socket.io event is acked, a data frame with an id is
/// confirmed (one without is not), and a close ends the stream.
#[tokio::test]
async fn frames_are_answered_as_trouter_expects() {
    let (tx, mut got) = tokio::sync::mpsc::unbounded_channel::<Vec<Message>>();
    let url = local_server(move |mut ws| async move {
        ws.send(Message::Binary(vec![1, 2, 3].into()))
            .await
            .unwrap();
        ws.send(Message::Ping(b"hi".to_vec().into())).await.unwrap();
        ws.send(Message::text("5:12::{\"name\":\"x\"}"))
            .await
            .unwrap();
        ws.send(Message::text(
            r#"3:::{"id":3,"method":"POST","url":"/v4/f/abc/messaging","headers":{},"body":"{}"}"#,
        ))
        .await
        .unwrap();
        ws.send(Message::text(r#"3:::{"url":"/v4/f/abc/x","body":"{}"}"#))
            .await
            .unwrap();
        ws.send(Message::text("1::")).await.unwrap();
        ws.close(None).await.unwrap();
        let _ = tx.send(read_all(&mut ws).await);
    })
    .await;
    let mut sock = connect_local(&url).await;

    let f = sock.recv().await.unwrap().unwrap();
    assert_eq!(f.text, "5:12::{\"name\":\"x\"}");
    assert!(f.data.is_none());
    let f = sock.recv().await.unwrap().unwrap();
    let data = f.data.as_ref().unwrap();
    assert_eq!(data.id, Some(3));
    assert_eq!(data.url, "/v4/f/abc/messaging");
    let f = sock.recv().await.unwrap().unwrap();
    assert_eq!(f.data.as_ref().unwrap().id, None);
    assert_eq!(sock.recv_frame().await.unwrap().as_deref(), Some("1::"));
    assert!(sock.recv().await.unwrap().is_none());
    drop(sock);

    let msgs = got.recv().await.unwrap();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Message::Pong(p) if p.as_ref() == b"hi")),
        "{msgs:?}"
    );
    assert_eq!(
        texts(&msgs),
        ["6:12::", r#"3:::{"id":3,"status":200}"#],
        "{msgs:?}"
    );
}

/// A connection dropped without a close is an error (the session then
/// reconnects).
#[tokio::test]
async fn a_dropped_connection_is_a_receive_error() {
    let url = local_server(|ws| async move {
        drop(ws);
    })
    .await;
    let mut sock = connect_local(&url).await;
    let err = match sock.recv().await {
        Err(e) => e,
        Ok(f) => panic!("got {:?}", f.map(|f| f.text)),
    };
    assert!(
        format!("{err:#}").contains("WebSocket receive error"),
        "{err:#}"
    );
}

/// The replies the Call Controller and Better Together wait for come back
/// in the socket's own answer: a call acceptance gets its
/// acknowledgement's links, a command from an unpaired phone is turned
/// down.
#[tokio::test]
async fn synchronous_replies_carry_their_bodies() {
    let _endpoints = crate::trouter::net_tests::ENDPOINTS.lock().await;
    // (The real endpoint, even where a test before on this thread set none.)
    crate::trouter::test_endpoint::use_real();
    let surl = "https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/abc/";
    let _published = crate::trouter::PublishedEndpoints::publish(
        Some((surl.to_string(), "epid-1".to_string())),
        None,
    );
    let acceptance = json!({"id": 8, "method": "POST",
        "url": "/v4/f/abc/x0f3a/callAgent/ep-1/h/call/acceptance/", "headers": {},
        "body": json!({"callAcceptance": {"acceptedBy": "x"}}).to_string()});
    let command = json!({"id": 9, "method": "POST",
        "url": "/v4/f/abc/bettertogether/send", "headers": {},
        "body": json!({"registrationId": "phone-1", "command": "Lock",
            "commandSequenceNumber": 1, "commandDetails": "{}"}).to_string()});
    let (tx, mut got) = tokio::sync::mpsc::unbounded_channel::<String>();
    let url = local_server(move |mut ws| async move {
        for f in [acceptance, command] {
            ws.send(Message::text(format!("3:::{f}"))).await.unwrap();
        }
        for t in texts(&read_all(&mut ws).await) {
            let _ = tx.send(t);
        }
    })
    .await;
    let mut sock = connect_local(&url).await;
    // (each frame comes out once its reply has gone)
    assert_eq!(
        sock.recv().await.unwrap().unwrap().data.unwrap().id,
        Some(8)
    );
    assert_eq!(
        sock.recv().await.unwrap().unwrap().data.unwrap().id,
        Some(9)
    );
    drop(sock);

    let reply = |t: String| -> serde_json::Value {
        serde_json::from_str(t.strip_prefix("3:::").unwrap()).unwrap()
    };
    let ack = reply(got.recv().await.unwrap());
    assert_eq!(ack["id"], 8);
    assert_eq!(ack["status"], 200);
    assert_eq!(ack["headers"]["Content-Type"], "application/json");
    let body: serde_json::Value = serde_json::from_str(ack["body"].as_str().unwrap()).unwrap();
    let link = body["callAcceptanceAcknowledgement"]["links"]["transfer"]
        .as_str()
        .unwrap();
    // Under the call's tag, at this endpoint.
    assert!(
        link.starts_with(&format!("{surl}x0f3a/callAgent/ep-1/")),
        "{link}"
    );
    assert!(link.ends_with("/call/transfer/"), "{link}");

    let turned_down = reply(got.recv().await.unwrap());
    assert_eq!(turned_down["id"], 9);
    assert_eq!(turned_down["status"], 300);
    let body: serde_json::Value =
        serde_json::from_str(turned_down["body"].as_str().unwrap()).unwrap();
    assert_eq!(body["errorCode"], "DEVICE_NOT_PAIRED");
}

/// The host the mock services route tests open sockets at: no resolver
/// knows `.invalid`, so only the route can reach it.
const UNRESOLVABLE: &str = "wss://ost-route-check.invalid/socket.io/1/websocket/SID?epid=e";

/// The mock services' socket route exists in a `test-support` build only
/// (docs/testing/coverage.md, "Integration coverage"). With
/// `OST_MOCK_SERVICES` naming a live mock, a socket to a host nobody
/// resolves reaches the mock in such a build, and fails in any other, as in
/// a release. A child process runs the connection: the route is read from
/// the environment once per process.
#[test]
fn the_mock_services_socket_route_is_test_support_only() {
    let server = MockServer::start();
    let opened = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = opened.clone();
    server.socket("wss://ost-route-check.invalid/", move |peer| {
        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        peer.close();
    });
    let ca = std::env::temp_dir().join(format!("ost-ws-route-{}.pem", std::process::id()));
    std::fs::write(&ca, server.ca_pem()).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "trouter::websocket::net_tests::mock_services_socket_route_child",
            "--ignored",
            "--nocapture",
        ])
        .env("OST_MOCK_SERVICES", server.address().to_string())
        .env("OST_MOCK_SERVICES_CA", &ca)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&ca);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains("1 passed"),
        "the child test didn't run: {said}"
    );
    assert_eq!(
        opened.load(std::sync::atomic::Ordering::SeqCst),
        usize::from(cfg!(feature = "test-support")),
    );
}

#[tokio::test]
#[ignore = "run by the_mock_services_socket_route_is_test_support_only, in a child process"]
async fn mock_services_socket_route_child() {
    let opened = connect_with_timeout(UNRESOLVABLE).await;
    assert_eq!(
        opened.is_ok(),
        cfg!(feature = "test-support"),
        "{:?}",
        opened.err()
    );
}

/// The route's TLS trusts the mock services' authority and nothing else:
/// the same server, presented with another authority, is refused.
#[cfg(feature = "test-support")]
#[tokio::test]
async fn the_mock_services_route_trusts_only_their_authority() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let server = MockServer::start();
    let other = MockServer::start();
    server.socket("wss://ost-route-check.invalid/", |mut peer| {
        peer.send_text("1::");
        peer.close_and_drain();
    });
    let request = || UNRESOLVABLE.into_client_request().unwrap();

    let (mut ws, _) = connect_to_mock_services(request(), server.address(), server.ca_pem())
        .await
        .unwrap();
    assert_eq!(
        ws.next().await.unwrap().unwrap(),
        Message::text("1::"),
        "the server's first frame"
    );
    let opened = server.requests_to("wss://ost-route-check.invalid/socket.io/1/websocket/");
    assert_eq!(opened.len(), 1);

    let refused = connect_to_mock_services(request(), server.address(), other.ca_pem()).await;
    assert!(refused.is_err(), "another authority's server was trusted");
    assert_eq!(
        server
            .requests_to("wss://ost-route-check.invalid/socket.io/1/websocket/")
            .len(),
        1,
        "no socket opened past the refused TLS"
    );
}
