// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Trouter WebSocket connection and frame handling

use std::time::Duration;

use anyhow::{Context, Result};
use futures::{SinkExt, StreamExt};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Response;

use super::DataFrame;
use super::session::SessionResponse;

pub(crate) type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// How long opening a WebSocket (TCP, TLS and the HTTP upgrade) may take
/// before it is given up as a dead network.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// The TLS every WebSocket uses: the system OpenSSL's defaults and
/// configuration (X25519MLKEM768 first where it has ML-KEM, TLS 1.3
/// preferred) with TLS 1.2 at least, as the HTTP clients
/// ([`crate::tls`]).
pub(crate) fn tls_connector() -> Result<native_tls::TlsConnector> {
    native_tls::TlsConnector::builder()
        .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
        .build()
        .context("WebSocket TLS setup")
}

/// Open a WebSocket, giving up after [`CONNECT_TIMEOUT`] (a black-holed
/// network otherwise leaves the caller waiting on the kernel's retries).
pub async fn connect_with_timeout<R>(request: R) -> Result<(WsStream, Response)>
where
    R: IntoClientRequest + Unpin,
{
    #[cfg(any(test, feature = "test-support"))]
    let request = crate::test_support::ws_route(request.into_client_request()?);
    #[cfg(feature = "test-support")]
    if let Some((addr, ca)) = crate::auth::token_hosts::test_route::process_services()
        && request.uri().scheme_str() == Some("wss")
    {
        return connect_to_mock_services(request, *addr, ca).await;
    }
    let connect = tokio_tungstenite::connect_async_tls_with_config(
        request,
        None,
        false,
        Some(tokio_tungstenite::Connector::NativeTls(tls_connector()?)),
    );
    match tokio::time::timeout(CONNECT_TIMEOUT, connect).await {
        Ok(r) => r.map_err(anyhow::Error::from),
        Err(_) => anyhow::bail!(
            "WebSocket connection timed out after {} s",
            CONNECT_TIMEOUT.as_secs()
        ),
    }
}

/// A `wss://` socket in a `test-support` build whose process has mock
/// services (docs/testing/coverage.md, "Integration coverage";
/// `token_hosts::test_route::process_services`): the connection goes to
/// their loopback address, and its TLS trusts their authority (`ca`, PEM)
/// and nothing else, the built-in roots off. Verification stays on: the
/// address keeps its host, so the server's certificate must name it.
/// Compiled into `test-support` builds only, which no release has.
#[cfg(feature = "test-support")]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) async fn connect_to_mock_services(
    request: tokio_tungstenite::tungstenite::handshake::client::Request,
    addr: std::net::SocketAddr,
    ca: &[u8],
) -> Result<(WsStream, Response)> {
    let tls = native_tls::TlsConnector::builder()
        .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
        .disable_built_in_roots(true)
        .add_root_certificate(
            native_tls::Certificate::from_pem(ca).context("the mock services' authority")?,
        )
        .build()
        .context("WebSocket TLS setup")?;
    let connect = async {
        let tcp = tokio::net::TcpStream::connect(addr).await?;
        tokio_tungstenite::client_async_tls_with_config(
            request,
            tcp,
            None,
            Some(tokio_tungstenite::Connector::NativeTls(tls)),
        )
        .await
        .map_err(anyhow::Error::from)
    };
    match tokio::time::timeout(CONNECT_TIMEOUT, connect).await {
        Ok(r) => r,
        Err(_) => anyhow::bail!(
            "WebSocket connection timed out after {} s",
            CONNECT_TIMEOUT.as_secs()
        ),
    }
}

/// The `wss://` address of a socket the negotiate reply names (as `https`
/// or `wss`). Its path carries the socket.io session id, a credential, so
/// it may only go encrypted to a Microsoft service: anything else (plain
/// `http`/`ws`, another host) is refused.
fn secure_ws_url(url: &str) -> Result<String> {
    let lower = url.get(..8).unwrap_or_default().to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &url[8..]
    } else if lower.starts_with("wss://") {
        &url[6..]
    } else {
        anyhow::bail!("Refusing a Trouter socket that isn't https/wss");
    };
    crate::auth::token_hosts::ensure(
        &format!("https://{rest}"),
        crate::auth::token_hosts::Audience::Teams,
    )
    .context("Trouter socket")?;
    Ok(format!("wss://{rest}"))
}

/// One text frame from the socket. A `3:::` data frame (Trouter's
/// HTTP-over-WebSocket request) is decoded once, here, and its handlers
/// read the result instead of parsing the text again.
pub struct Frame {
    pub text: String,
    pub(crate) data: Option<DataFrame>,
}

impl Frame {
    pub(crate) fn new(text: String) -> Self {
        let data = text.strip_prefix("3:::").and_then(DataFrame::parse);
        Self { text, data }
    }
}

pub struct TrouterSocket {
    stream: WsStream,
    /// When anything (a frame, a ping, a pong) last came in.
    last_rx: Instant,
    /// Replies (delivery confirmations, acks, pongs) owed for frames read
    /// but not yet handed to the sink.
    outbox: std::collections::VecDeque<Message>,
    /// A frame read whose replies were still going out when the caller
    /// stopped waiting (a `select!` taking another branch): handed out by
    /// the next [`Self::recv`] instead of being lost.
    ready: Option<Frame>,
    /// Replies are in the sink but its flush hasn't finished.
    unflushed: bool,
    /// Sending owed replies failed while a frame was ready: the frame went
    /// out first, the next [`Self::recv`] returns this.
    failed: Option<anyhow::Error>,
    /// The protocol on this socket, which decides how replies and acks look.
    wire: super::v4c::Wire,
    /// Frames already read and replied to, handed out again first
    /// ([`Self::requeue`]).
    requeued: std::collections::VecDeque<Frame>,
    /// Whether a request (`3:::`) gets its delivery reply. A `v4/c` socket
    /// answers none before `trouter.connected` ([`Self::start_replying`]),
    /// as Teams' client handles requests only once connected: Trouter
    /// delivers an unanswered one again, where an answered one that the
    /// session then lost (a failed handshake or registration) would be
    /// gone (TASK-0823).
    replying: bool,
}

impl TrouterSocket {
    /// Connect to the Trouter WebSocket endpoint.
    ///
    /// Auth is handled by the session ID in the URL (obtained via authenticated GET).
    /// No auth headers or messages needed on the WebSocket itself.
    pub async fn connect(session: &SessionResponse, session_id: &str, epid: &str) -> Result<Self> {
        let ws_url = secure_ws_url(&session.ws_url(session_id, epid))?;

        // Only the host: the path carries the socket.io session id.
        tracing::info!(
            host = url::Url::parse(&ws_url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default(),
            "Connecting WebSocket"
        );
        Self::connect_url(&ws_url, super::v4c::Wire::SocketIo).await
    }

    /// Connect to a `v4/c` socket at `url` (the go host's, or a saved
    /// `reconnectUrl`): only to a Microsoft service, encrypted, since our
    /// Skype token follows in `user.authenticate`.
    pub async fn connect_v4c(url: &str) -> Result<Self> {
        let ws_url = secure_ws_url(url)?;
        tracing::info!(
            host = url::Url::parse(&ws_url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default(),
            "Connecting WebSocket (v4/c)"
        );
        Self::connect_url(&ws_url, super::v4c::Wire::V4c).await
    }

    async fn connect_url(ws_url: &str, wire: super::v4c::Wire) -> Result<Self> {
        let (stream, response) = connect_with_timeout(ws_url)
            .await
            .context("WebSocket connection failed")?;

        tracing::info!("WebSocket connected (status={})", response.status());

        Ok(Self {
            stream,
            last_rx: Instant::now(),
            outbox: std::collections::VecDeque::new(),
            ready: None,
            unflushed: false,
            failed: None,
            wire,
            requeued: std::collections::VecDeque::new(),
            replying: wire == super::v4c::Wire::SocketIo,
        })
    }

    /// From now on, requests get their delivery replies (a `v4/c`
    /// socket's `trouter.connected` came).
    pub fn start_replying(&mut self) {
        self.replying = true;
    }

    /// Hand `frames` (read and replied to already: a `v4/c` socket's
    /// frames before `trouter.connected`) out again, first, in order.
    pub fn requeue(&mut self, frames: Vec<Frame>) {
        self.requeued.extend(frames);
    }

    /// The protocol this socket speaks.
    pub fn wire(&self) -> super::v4c::Wire {
        self.wire
    }

    /// Send a frame that carries a credential (`user.authenticate`): only
    /// its length is logged.
    pub async fn send_secret(&mut self, msg: &str) -> Result<()> {
        tracing::debug!("WS send: a {}-byte frame with a credential", msg.len());
        self.stream
            .send(Message::text(msg.to_string()))
            .await
            .context("Failed to send WebSocket message")
    }

    /// Send a text frame.
    pub async fn send_text(&mut self, msg: &str) -> Result<()> {
        tracing::debug!("WS send: {}", msg);
        self.stream
            .send(Message::text(msg.to_string()))
            .await
            .context("Failed to send WebSocket message")
    }

    /// Receive the next text frame's text, ignoring pings/pongs (see
    /// [`Self::recv`]).
    pub async fn recv_frame(&mut self) -> Result<Option<String>> {
        Ok(self.recv().await?.map(|f| f.text))
    }

    /// [`Self::recv`], failing once the socket has been silent for `idle`.
    /// The server answers our heartbeat and pings us, so a socket that
    /// brings in nothing at all is half-open (a sleeping laptop, a dropped
    /// NAT mapping), which TCP alone notices only after many minutes.
    pub async fn recv_live(&mut self, idle: Duration) -> Result<Option<Frame>> {
        loop {
            match tokio::time::timeout_at(self.last_rx + idle, self.recv()).await {
                Ok(r) => return r,
                // Pings moved the deadline while we waited for a frame.
                Err(_) if self.last_rx.elapsed() < idle => {}
                Err(_) => anyhow::bail!("Trouter sent nothing for {} s", idle.as_secs()),
            }
        }
    }

    /// Receive the next text frame, ignoring pings/pongs.
    ///
    /// Automatically sends HTTP 200 responses for Trouter data frame deliveries.
    /// Trouter uses HTTP-over-WebSocket: each `3:::` data frame contains an `"id"` field.
    /// The client MUST respond with `3:::{"id":N,"status":200}` to confirm delivery.
    /// Without this, Trouter returns 504 to the sender (e.g. Call Controller),
    /// which kills calls with error 430/10065.
    ///
    /// Cancel safe, so it can sit in a `select!`: a frame is kept in
    /// `ready` from the moment it is read and its replies are queued in
    /// `outbox`, each taken off only once the sink has it, so dropping the
    /// future while a reply is going out loses neither (the next call
    /// sends what is left and returns the frame).
    pub async fn recv(&mut self) -> Result<Option<Frame>> {
        loop {
            if let Some(e) = self.failed.take() {
                return Err(e);
            }
            // A reply that can't go out fails the socket, so the caller
            // reconnects at once: kept reading, it would leave deliveries
            // unconfirmed (the sender gets 504; a call is dropped with
            // 430/10065) and events unacked until the idle timeout. A frame
            // already read still comes out first.
            if let Err(e) = self.send_owed().await {
                let e = e.context("Failed to send a Trouter reply");
                match self.ready.take() {
                    Some(frame) => {
                        self.failed = Some(e);
                        return Ok(Some(frame));
                    }
                    None => return Err(e),
                }
            }
            if let Some(frame) = self.ready.take() {
                return Ok(Some(frame));
            }
            if let Some(frame) = self.requeued.pop_front() {
                return Ok(Some(frame));
            }
            let msg = self.stream.next().await;
            if let Some(Ok(_)) = msg {
                self.last_rx = Instant::now();
            }
            match msg {
                Some(Ok(Message::Text(text))) => {
                    tracing::debug!("WS recv: {}", received_for_log(&text));
                    let frame = Frame::new(text.to_string());

                    // Auto-respond to Trouter data frame deliveries (3::: HTTP-over-WS)
                    if let Some(data) = &frame.data
                        && let Some(req_id) = data.id
                        && self.replying
                    {
                        let resp = match self.wire {
                            super::v4c::Wire::SocketIo => socketio_reply(data, req_id),
                            super::v4c::Wire::V4c => v4c_reply(data, req_id),
                        };
                        tracing::debug!("Trouter response: {}", resp);
                        self.outbox.push_back(Message::Text(resp.into()));
                    }

                    match self.wire {
                        // Auto-ack Socket.IO event frames (5:ID::)
                        // Without acks, the server retries indefinitely and blocks new events.
                        super::v4c::Wire::SocketIo => {
                            if let Some(ack_id) = extract_socketio_ack_id(&frame.text) {
                                let ack = format!("6:{}::", ack_id);
                                tracing::debug!("Socket.IO ack: {}", ack);
                                self.outbox.push_back(Message::Text(ack.into()));
                            }
                        }
                        // As Teams' socket.io client: the server's heartbeat
                        // echoed, a frame that asks for an automatic ack
                        // (an id without `+`) acked `6:::<id>`; events
                        // asking for a data ack (`<id>+`) get none, as
                        // Teams' handlers send none.
                        super::v4c::Wire::V4c => {
                            if frame.text == "2::" {
                                self.outbox.push_back(Message::Text("2::".into()));
                            } else if let Some(ack_id) = auto_ack_id(&frame.text) {
                                let ack = format!("6:::{ack_id}");
                                tracing::debug!("Socket.IO ack: {}", ack);
                                self.outbox.push_back(Message::Text(ack.into()));
                            }
                        }
                    }

                    // Returned on the next turn, once its replies are out.
                    self.ready = Some(frame);
                }
                Some(Ok(Message::Ping(data))) => {
                    self.outbox.push_back(Message::Pong(data));
                }
                Some(Ok(Message::Close(frame))) => {
                    tracing::info!("WebSocket closed: {:?}", frame);
                    return Ok(None);
                }
                Some(Ok(other)) => {
                    tracing::debug!("WS frame (ignored): {:?}", other);
                }
                Some(Err(e)) => {
                    return Err(e).context("WebSocket receive error");
                }
                None => {
                    return Ok(None);
                }
            }
        }
    }

    /// Hand every owed reply to the sink and flush it. Each step is
    /// cancel safe: waiting for room holds nothing, a reply leaves the
    /// queue only in the same (synchronous) step that gives it to the
    /// sink, and a flush can be repeated.
    async fn send_owed(&mut self) -> Result<()> {
        if self.outbox.is_empty() && !self.unflushed {
            return Ok(());
        }
        while !self.outbox.is_empty() {
            std::future::poll_fn(|cx| self.stream.poll_ready_unpin(cx)).await?;
            if let Some(m) = self.outbox.pop_front() {
                self.stream.start_send_unpin(m)?;
                self.unflushed = true;
            }
        }
        self.stream.flush().await?;
        self.unflushed = false;
        Ok(())
    }
}

/// A received frame as the debug log shows it: whole, except a frame that
/// carries Trouter's signed connection parameters (`trouter.connected` on
/// `v4/c`), a credential kept owner-only and never logged: only its length.
fn received_for_log(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains("connectparams") {
        std::borrow::Cow::Owned(format!(
            "a {}-byte frame with connection parameters",
            text.len()
        ))
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// The reply to a request on the socket.io path: `200` with no headers
/// (or the sync reply's body).
fn socketio_reply(data: &DataFrame, req_id: i64) -> String {
    match super::sync_reply(data) {
        Some((status, body)) => format!(
            "3:::{}",
            serde_json::json!({
                "id": req_id,
                "status": status,
                "headers": { "Content-Type": "application/json" },
                "body": body
            })
        ),
        None => format!("3:::{{\"id\":{},\"status\":200}}", req_id),
    }
}

/// The reply to a request on `v4/c`, as Teams' Trouter client writes it:
/// the request's `MS-CV` extended (`.0`), its `trouter-request` and
/// `trouter-is-broadcast` echoed, and `trouter-client` (the handling time).
fn v4c_reply(data: &DataFrame, req_id: i64) -> String {
    let mut headers = serde_json::Map::new();
    for (k, v) in &data.reply_headers {
        headers.insert(k.clone(), serde_json::Value::String(v.clone()));
    }
    headers.insert(
        "trouter-client".into(),
        serde_json::Value::String(r#"{"cd":0}"#.into()),
    );
    let (status, body) = match super::sync_reply(data) {
        Some((status, body)) => {
            headers.insert("Content-Type".into(), "application/json".into());
            (status, body)
        }
        None => (200, String::new()),
    };
    format!(
        "3:::{}",
        serde_json::json!({"id": req_id, "status": status, "headers": headers, "body": body})
    )
}

/// The id of a message asking for an automatic ack: a `3` or `4` frame
/// with an id and no `+` after it (socket.io 0.9 acks those `6:::<id>`;
/// an event's ack is its handler's, and Teams' handlers send none).
fn auto_ack_id(frame: &str) -> Option<u64> {
    let mut parts = frame.splitn(3, ':');
    let kind = parts.next()?;
    if !matches!(kind, "3" | "4") {
        return None;
    }
    let id = parts.next()?;
    if id.is_empty() || id.ends_with('+') {
        return None;
    }
    id.parse().ok()
}

/// Extract Socket.IO event ack ID from a `5:ID::` frame.
///
/// Socket.IO v1 event frames have format `5:ACK_ID:ENDPOINT:JSON`.
/// Returns the numeric ack ID if present.
fn extract_socketio_ack_id(frame: &str) -> Option<u64> {
    let rest = frame.strip_prefix("5:")?;
    let colon_pos = rest.find(':')?;
    let id_part = &rest[..colon_pos];
    if id_part.is_empty() {
        return None;
    }
    id_part.parse().ok()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// A local WebSocket server: `serve` runs on the accepted socket.
    pub(crate) async fn local_server<F, Fut>(serve: F) -> String
    where
        F: FnOnce(WsServer) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
            serve(ws).await;
        });
        format!("ws://{addr}/")
    }

    pub(crate) type WsServer = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;

    pub(crate) async fn connect_local(url: &str) -> TrouterSocket {
        TrouterSocket::connect_url(url, super::super::v4c::Wire::SocketIo)
            .await
            .unwrap()
    }

    /// A half-open socket (the server never sends anything) is noticed
    /// once it has been silent for the liveness window.
    #[tokio::test]
    async fn a_silent_socket_fails_the_liveness_deadline() {
        let url = local_server(|ws| async move {
            // Hold the connection open, silent.
            tokio::time::sleep(Duration::from_secs(30)).await;
            drop(ws);
        })
        .await;
        let mut sock = connect_local(&url).await;
        let started = std::time::Instant::now();
        let err = match sock.recv_live(Duration::from_millis(300)).await {
            Err(e) => e,
            Ok(_) => panic!("a silent socket returned a frame"),
        };
        assert!(err.to_string().contains("sent nothing"), "{err:#}");
        let waited = started.elapsed();
        assert!(waited >= Duration::from_millis(300), "{waited:?}");
        assert!(waited < Duration::from_secs(5), "{waited:?}");
    }

    /// `recv` in a `select!` that keeps taking another branch (here a
    /// timeout that fires almost at once) loses no frame and no reply: a
    /// frame read while its delivery confirmation was going out comes from
    /// the next call.
    #[tokio::test]
    async fn a_cancelled_recv_loses_no_frame_or_reply() {
        const N: i64 = 200;
        let (tx, mut got) = tokio::sync::mpsc::unbounded_channel::<String>();
        let url = local_server(move |mut ws| async move {
            for i in 1..=N {
                let f = serde_json::json!({"id": i, "method": "POST", "url": "/x", "headers": {}, "body": "{}"});
                let _ = ws.send(Message::text(format!("3:::{f}"))).await;
            }
            while let Some(Ok(m)) = ws.next().await {
                if let Message::Text(t) = m {
                    let _ = tx.send(t.to_string());
                }
            }
        })
        .await;
        let mut sock = connect_local(&url).await;
        let mut ids = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while (ids.len() as i64) < N && std::time::Instant::now() < deadline {
            tokio::select! {
                f = sock.recv() => {
                    let f = f.unwrap().unwrap();
                    ids.push(f.data.and_then(|d| d.id).unwrap());
                }
                _ = tokio::time::sleep(Duration::from_micros(20)) => {}
            }
        }
        assert_eq!(ids, (1..=N).collect::<Vec<_>>());
        let mut replies = Vec::new();
        while replies.len() < N as usize {
            let r = tokio::time::timeout(Duration::from_secs(5), got.recv())
                .await
                .expect("a reply for every frame")
                .unwrap();
            replies.push(r);
        }
        for (i, r) in replies.iter().enumerate() {
            assert_eq!(r, &format!("3:::{{\"id\":{},\"status\":200}}", i + 1));
        }
    }

    /// A frame left by a dropped `recv` (its reply still owed) comes out
    /// of the next call, after the reply has gone out.
    #[tokio::test]
    async fn a_frame_left_by_a_dropped_recv_comes_next() {
        let (tx, mut got) = tokio::sync::mpsc::unbounded_channel::<String>();
        let url = local_server(move |mut ws| async move {
            while let Some(Ok(m)) = ws.next().await {
                if let Message::Text(t) = m {
                    let _ = tx.send(t.to_string());
                }
            }
        })
        .await;
        let mut sock = connect_local(&url).await;
        sock.ready = Some(Frame::new("5:3::{}".into()));
        sock.outbox.push_back(Message::text("6:3::"));
        let f = sock.recv().await.unwrap().unwrap();
        assert_eq!(f.text, "5:3::{}");
        let r = tokio::time::timeout(Duration::from_secs(5), got.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r, "6:3::");
        assert!(sock.outbox.is_empty() && !sock.unflushed);
    }

    /// A reply that can't be sent fails the socket (the caller
    /// reconnects) instead of being dropped while reading goes on; a frame
    /// already read comes out first.
    #[tokio::test]
    async fn a_reply_that_cant_be_sent_fails_the_socket() {
        let url = local_server(|mut ws| async move {
            let _ = ws.close(None).await;
            while let Some(Ok(_)) = ws.next().await {}
        })
        .await;
        let mut sock = connect_local(&url).await;
        assert!(sock.recv().await.unwrap().is_none());
        // Closed: owed replies can't go out.
        sock.outbox.push_back(Message::text("6:3::"));
        assert!(sock.recv().await.is_err());
        sock.ready = Some(Frame::new("5:4::{}".into()));
        sock.outbox.push_back(Message::text("6:4::"));
        let f = sock.recv().await.unwrap().unwrap();
        assert_eq!(f.text, "5:4::{}");
        assert!(sock.recv().await.is_err());
    }

    /// Pings count as life: a socket the server keeps pinging stays up
    /// past the window until its next frame.
    #[tokio::test]
    async fn pings_keep_the_socket_alive() {
        let url = local_server(|mut ws| async move {
            for _ in 0..8 {
                tokio::time::sleep(Duration::from_millis(100)).await;
                let _ = ws.send(Message::Ping(Vec::new().into())).await;
            }
            let _ = ws.send(Message::text("2::")).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        })
        .await;
        let mut sock = connect_local(&url).await;
        let frame = sock
            .recv_live(Duration::from_millis(300))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(frame.text, "2::");
    }

    /// The socket's address (its path holds the session id) is only ever
    /// opened encrypted, at a Microsoft service.
    #[test]
    fn the_socket_is_only_opened_encrypted_at_microsoft() {
        let path = "/socket.io/1/websocket/SID?v=v4&epid=e";
        assert_eq!(
            secure_ws_url(&format!(
                "https://pub-ent-ussc-05-t.trouter.teams.microsoft.com:3443{path}"
            ))
            .unwrap(),
            format!("wss://pub-ent-ussc-05-t.trouter.teams.microsoft.com:3443{path}")
        );
        assert_eq!(
            secure_ws_url(&format!("wss://pub-csm-x-t.trouter.skype.com{path}")).unwrap(),
            format!("wss://pub-csm-x-t.trouter.skype.com{path}")
        );
        for bad in [
            format!("http://pub-ent-ussc-05-t.trouter.teams.microsoft.com{path}"),
            format!("ws://pub-ent-ussc-05-t.trouter.teams.microsoft.com{path}"),
            format!("https://trouter.example.com{path}"),
            format!("https://10.0.0.1{path}"),
            "wss://".to_string(),
            String::new(),
        ] {
            assert!(secure_ws_url(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn socketio_ack_ids() {
        assert_eq!(extract_socketio_ack_id("5:12::{\"a\":1}"), Some(12));
        assert_eq!(extract_socketio_ack_id("5:::{\"a\":1}"), None);
        assert_eq!(extract_socketio_ack_id("3:::{}"), None);
    }

    /// The debug log never shows Trouter's signed connection parameters:
    /// a frame carrying them is logged by its length only.
    #[test]
    fn received_connection_parameters_are_not_logged() {
        let connected = r#"5:::{"name":"trouter.connected","args":[{"surl":"https://s/","ttl":60,"connectparams":{"sig":"synthetic-sig-value"}}]}"#;
        let logged = received_for_log(connected);
        assert!(!logged.contains("synthetic-sig-value"), "{logged}");
        assert_eq!(
            logged,
            format!(
                "a {}-byte frame with connection parameters",
                connected.len()
            )
        );
        assert_eq!(received_for_log("1::"), "1::");
    }

    /// On `v4/c`, as socket.io 0.9 in Teams' client: a message (`3`, `4`)
    /// with an id and no `+` gets `6:::<id>`; events and data acks none.
    #[test]
    fn v4c_automatic_ack_ids() {
        assert_eq!(auto_ack_id("3:7::hello"), Some(7));
        assert_eq!(auto_ack_id("4:8::{\"a\":1}"), Some(8));
        assert_eq!(auto_ack_id("3:7+::hello"), None);
        assert_eq!(auto_ack_id("3:::{\"id\":5}"), None);
        assert_eq!(auto_ack_id("5:12::{\"name\":\"x\"}"), None);
        assert_eq!(auto_ack_id("5:12+::{\"name\":\"x\"}"), None);
        assert_eq!(auto_ack_id("2::"), None);
    }

    /// A `v4/c` reply carries the request's headers back as Teams' client
    /// does; a request without them gets only `trouter-client`.
    #[test]
    fn v4c_replies_carry_the_requests_headers_back() {
        let data = DataFrame::parse(
            r#"{"id":4,"url":"/v4/f/x/messaging","headers":{"ms-cv":"a.1","Trouter-Request":"{\"mstore\":true}","trouter-is-broadcast":"false","Other":"no"},"body":"{}"}"#,
        )
        .unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(v4c_reply(&data, 4).strip_prefix("3:::").unwrap()).unwrap();
        assert_eq!(
            reply,
            serde_json::json!({"id": 4, "status": 200, "body": "", "headers": {
                "MS-CV": "a.1.0", "trouter-request": "{\"mstore\":true}",
                "trouter-is-broadcast": "false", "trouter-client": "{\"cd\":0}"
            }})
        );
        let bare = DataFrame::parse(r#"{"id":5,"url":"/v4/f/x/messaging","body":"{}"}"#).unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(v4c_reply(&bare, 5).strip_prefix("3:::").unwrap()).unwrap();
        assert_eq!(
            reply["headers"],
            serde_json::json!({"trouter-client": "{\"cd\":0}"})
        );
        // The socket.io path's stays as it was.
        assert_eq!(socketio_reply(&bare, 5), r#"3:::{"id":5,"status":200}"#);
    }
}

#[cfg(test)]
#[path = "websocket_net_tests.rs"]
mod net_tests;
