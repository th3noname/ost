// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! WebRTC data channels (RFC 8831) over a call's DTLS session: SCTP
//! (sctp-proto, sans-IO) inside DTLS application data, and DCEP (RFC 8832)
//! to open a named channel. Teams' meeting media processors carry their
//! media control plane on one ("main-channel"; see docs/spec/meeting-video.md).

use bytes::Bytes;
use sctp_proto::{
    Association, AssociationHandle, ClientConfig, DatagramEvent, Endpoint, EndpointConfig, Event,
    PayloadProtocolIdentifier, ServerConfig, StreamEvent, TransportConfig,
};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// DCEP message types (RFC 8832 §5).
const DCEP_OPEN: u8 = 0x03;
const DCEP_ACK: u8 = 0x02;
/// DATA_CHANNEL_RELIABLE: reliable and ordered.
const CHANNEL_RELIABLE: u8 = 0x00;
/// The most SCTP user data we hand DTLS in one record; leaves room for
/// DTLS, UDP/IP and TURN headers under a 1280-byte path MTU.
const SCTP_MTU: u32 = 1200;
/// The receive buffer: as large as any UDP datagram.
const RECV_BUF: usize = 65536;
/// The largest message a peer's fragments are put back together into
/// (WebRTC's usual 64 KiB; the media control plane's messages are small),
/// and all that waits to be put back together at once: past these the
/// fragments are refused, not buffered.
const MAX_MESSAGE: u32 = 64 * 1024;
const MAX_REASSEMBLY: u32 = 1024 * 1024;

/// The associations a peer may open on one channel (WebRTC peers each
/// send INIT, so one is the peer's; the rest allow a restart or two).
/// After the last, new ones are refused before anything is kept for them
/// (the library's own limit is 100,000 and can't be lowered).
const MAX_PEER_ASSOCIATIONS: usize = 4;

/// Counts the associations the peer opened, and refuses new ones once
/// it has opened [`MAX_PEER_ASSOCIATIONS`].
#[derive(Debug, Default)]
struct Admission {
    opened: usize,
}

impl Admission {
    /// The peer opened one more association.
    fn opened(&mut self, endpoint: &mut Endpoint) {
        self.opened += 1;
        if self.opened == MAX_PEER_ASSOCIATIONS {
            tracing::debug!("Data channel: the peer's associations reached the limit; no more");
            endpoint.reject_new_associations();
        }
    }
}

/// The association's limits ([`MAX_MESSAGE`], [`MAX_REASSEMBLY`]), set here
/// rather than left to the library's defaults.
fn transport() -> Arc<TransportConfig> {
    Arc::new(
        TransportConfig::default()
            .with_max_receive_message_size(MAX_MESSAGE)
            .with_max_receive_buffer_size(MAX_REASSEMBLY),
    )
}

fn server_config() -> ServerConfig {
    let mut c = ServerConfig::new();
    c.transport = transport();
    c
}

fn client_config() -> ClientConfig {
    let mut c = ClientConfig::default();
    c.transport = transport();
    c
}

/// What carries the SCTP packets: one DTLS application-data record each.
pub trait Datagrams {
    /// The next record's payload into `buf` (its length), waiting a
    /// little; `Ok(None)` when none came; an error once the session is gone.
    fn recv(&mut self, buf: &mut [u8]) -> std::io::Result<Option<usize>>;
    fn send(&mut self, packet: &[u8]) -> std::io::Result<()>;
}

impl<S: std::io::Read + std::io::Write> Datagrams for openssl::ssl::SslStream<S> {
    fn recv(&mut self, buf: &mut [u8]) -> std::io::Result<Option<usize>> {
        match self.ssl_read(buf) {
            Ok(n) => Ok(Some(n)),
            Err(e) if e.code() == openssl::ssl::ErrorCode::WANT_READ => Ok(None),
            Err(e) if e.code() == openssl::ssl::ErrorCode::ZERO_RETURN => Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionAborted,
                "DTLS session closed",
            )),
            Err(e) => match e.io_error() {
                Some(io) if io.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
                _ => Err(std::io::Error::other(e.to_string())),
            },
        }
    }

    fn send(&mut self, packet: &[u8]) -> std::io::Result<()> {
        self.ssl_write(packet)
            .map(|_| ())
            .map_err(|e| std::io::Error::other(e.to_string()))
    }
}

/// Something from the channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataEvent {
    /// The channel is open: messages can go.
    Open,
    /// A whole message (binary or text).
    Message(Vec<u8>),
    /// The association or the DTLS session ended.
    Closed,
}

/// Sends messages on an open channel (binary, PPID 53).
#[derive(Clone)]
pub struct DataSender(std::sync::mpsc::Sender<Vec<u8>>);

impl DataSender {
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub(crate) fn for_test(tx: std::sync::mpsc::Sender<Vec<u8>>) -> Self {
        Self(tx)
    }

    /// Queue a message; false once the channel's thread has ended.
    pub fn send(&self, message: Vec<u8>) -> bool {
        self.0.send(message).is_ok()
    }
}

/// Open the data channel `label` on stream `stream_id` (even when we are
/// the DTLS client, odd as its server: RFC 8832 §6) as the SCTP client, on
/// a thread of its own. Messages queued before the channel opens go once
/// it does. A channel the peer opens is acknowledged and read; when we are
/// the DTLS server and the peer opens an even one, our messages go on it,
/// as Teams only takes the DTLS client's (even) channel and ignores the
/// odd one (calling-pluginless `onDataChannel`).
pub fn open<T: Datagrams + Send + 'static>(
    transport: T,
    label: &str,
    stream_id: u16,
) -> (DataSender, tokio::sync::mpsc::UnboundedReceiver<DataEvent>) {
    let (out_tx, out_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let (ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();
    let label = label.to_string();
    let spawned = std::thread::Builder::new()
        .name("ost-sctp".into())
        .spawn(move || {
            if let Err(e) = run(transport, &label, stream_id, &out_rx, &ev_tx) {
                tracing::info!("Data channel {label:?} ended: {e:#}");
            }
            let _ = ev_tx.send(DataEvent::Closed);
        });
    if let Err(e) = spawned {
        tracing::warn!("Data channel thread failed to start: {e}");
    }
    (DataSender(out_tx), ev_rx)
}

/// The DCEP DATA_CHANNEL_OPEN for a reliable, ordered channel.
pub fn dcep_open(label: &str) -> Vec<u8> {
    let label = label.as_bytes();
    let mut m = vec![DCEP_OPEN, CHANNEL_RELIABLE];
    m.extend_from_slice(&0u16.to_be_bytes()); // priority
    m.extend_from_slice(&0u32.to_be_bytes()); // reliability parameter
    m.extend_from_slice(&(label.len() as u16).to_be_bytes());
    m.extend_from_slice(&0u16.to_be_bytes()); // protocol length
    m.extend_from_slice(label);
    m
}

/// The label of a DCEP DATA_CHANNEL_OPEN (RFC 8832 §5.1).
fn dcep_label(open: &[u8]) -> Option<String> {
    let len = u16::from_be_bytes([*open.get(8)?, *open.get(9)?]) as usize;
    let label = open.get(12..12 + len)?;
    Some(String::from_utf8_lossy(label).into_owned())
}

/// Whether our messages move to a channel the peer opened on `theirs`:
/// when ours is odd (we are the DTLS server) and theirs even (the DTLS
/// client's), the one channel Teams reads.
fn takes_peer_stream(ours: u16, theirs: u16) -> bool {
    !ours.is_multiple_of(2) && theirs.is_multiple_of(2)
}

fn run<T: Datagrams>(
    mut transport: T,
    label: &str,
    stream_id: u16,
    out_rx: &std::sync::mpsc::Receiver<Vec<u8>>,
    events: &tokio::sync::mpsc::UnboundedSender<DataEvent>,
) -> anyhow::Result<()> {
    // sctp-proto routes by address; DTLS already ties us to one peer.
    let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5000);
    let mut endpoint_config = EndpointConfig::new();
    endpoint_config.max_payload_size(SCTP_MTU);
    // Both ends may open the association (WebRTC peers each send INIT);
    // whichever comes up first carries the channel.
    let mut endpoint = Endpoint::new(Arc::new(endpoint_config), Some(Arc::new(server_config())));
    let mut assocs: HashMap<AssociationHandle, Association> = HashMap::new();
    let mut admission = Admission::default();
    let (ours, assoc) = endpoint
        .connect(Instant::now(), client_config(), remote)
        .map_err(|e| anyhow::anyhow!("SCTP connect: {e:?}"))?;
    assocs.insert(ours, assoc);
    let mut active: Option<AssociationHandle> = None;
    let mut pending: Vec<Vec<u8>> = Vec::new();
    // Where our messages go: our own stream, or the peer's even one.
    let mut send_stream = stream_id;
    // One buffer for every record (a DTLS record is at most 16 KiB of
    // plaintext; room for any datagram), not a fresh one per read.
    let mut buf = vec![0u8; RECV_BUF];

    loop {
        // In: one DTLS record (waits briefly when there's none).
        if let Some(n) = transport.recv(&mut buf)? {
            let packet = Bytes::copy_from_slice(&buf[..n.min(buf.len())]);
            match endpoint.handle(Instant::now(), remote, None, None, packet) {
                Some((h, DatagramEvent::NewAssociation(a))) => {
                    tracing::debug!("Data channel {label:?}: the peer opened an association");
                    admission.opened(&mut endpoint);
                    assocs.insert(h, a);
                }
                Some((h, DatagramEvent::AssociationEvent(ev))) => {
                    if let Some(a) = assocs.get_mut(&h) {
                        a.handle_event(ev);
                    }
                }
                None => {}
            }
        }
        let now = Instant::now();
        for a in assocs.values_mut() {
            if a.poll_timeout().is_some_and(|t| t <= now) {
                a.handle_timeout(now);
            }
        }

        // Out: what the caller queued.
        loop {
            match out_rx.try_recv() {
                Ok(m) => pending.push(m),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                // The caller is gone: close.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    for (h, a) in assocs.iter_mut() {
                        let _ = a.close();
                        flush(a, &mut transport, *h, &mut endpoint)?;
                    }
                    return Ok(());
                }
            }
        }
        if let Some(a) = active.and_then(|h| assocs.get_mut(&h))
            && !pending.is_empty()
        {
            let mut stream = a.stream(send_stream)?;
            for m in pending.drain(..) {
                let ppi = if m.is_empty() {
                    PayloadProtocolIdentifier::BinaryEmpty
                } else {
                    PayloadProtocolIdentifier::Binary
                };
                let body = if m.is_empty() { vec![0] } else { m };
                stream.write_sctp(&Bytes::from(body), ppi)?;
            }
        }

        let handles: Vec<AssociationHandle> = assocs.keys().copied().collect();
        for h in handles {
            let Some(a) = assocs.get_mut(&h) else {
                continue;
            };
            while let Some(event) = a.poll() {
                match event {
                    Event::Connected if active.is_none() => {
                        let mut stream =
                            a.open_stream(stream_id, PayloadProtocolIdentifier::Dcep)?;
                        stream.write_sctp(
                            &Bytes::from(dcep_open(label)),
                            PayloadProtocolIdentifier::Dcep,
                        )?;
                        // Ordered: data may follow the OPEN at once (RFC 8832 §6).
                        active = Some(h);
                        tracing::info!("Data channel {label:?} opened");
                        let _ = events.send(DataEvent::Open);
                    }
                    Event::HandshakeFailed { reason } | Event::AssociationLost { reason }
                        if active == Some(h) =>
                    {
                        anyhow::bail!("SCTP association: {reason:?}");
                    }
                    Event::Stream(StreamEvent::Readable { id }) if active == Some(h) => {
                        let mut stream = a.stream(id)?;
                        while let Some(chunks) = stream.read_sctp()? {
                            let mut buf = vec![0u8; chunks.len()];
                            let n = chunks.read(&mut buf)?;
                            buf.truncate(n);
                            match chunks.ppi {
                                PayloadProtocolIdentifier::Dcep => match buf.first() {
                                    Some(&DCEP_ACK) => {
                                        tracing::debug!("Data channel {label:?} acknowledged");
                                    }
                                    Some(&DCEP_OPEN) => {
                                        let theirs = dcep_label(&buf).unwrap_or_default();
                                        stream.write_sctp(
                                            &Bytes::from(vec![DCEP_ACK]),
                                            PayloadProtocolIdentifier::Dcep,
                                        )?;
                                        let adopt = takes_peer_stream(send_stream, id);
                                        tracing::info!(
                                            id,
                                            label = %theirs,
                                            adopt,
                                            "Data channel {label:?}: the peer opened a channel"
                                        );
                                        if adopt {
                                            send_stream = id;
                                        }
                                    }
                                    _ => {}
                                },
                                PayloadProtocolIdentifier::BinaryEmpty
                                | PayloadProtocolIdentifier::StringEmpty => {
                                    let _ = events.send(DataEvent::Message(Vec::new()));
                                }
                                _ => {
                                    let _ = events.send(DataEvent::Message(buf));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            // Streams the peer opens are taken (and read above).
            while a.accept_stream().is_some() {}
            flush(a, &mut transport, h, &mut endpoint)?;
        }
        if active.is_some_and(|h| assocs.get(&h).is_none_or(Association::is_closed)) {
            anyhow::bail!("SCTP association closed");
        }
        // An association that ended before coming up is dropped.
        assocs.retain(|h, a| Some(*h) == active || !a.is_closed());
        if assocs.is_empty() {
            anyhow::bail!("SCTP association failed");
        }
    }
}

/// Send what the association has queued, and pass its endpoint events on.
fn flush<T: Datagrams>(
    assoc: &mut Association,
    transport: &mut T,
    handle: AssociationHandle,
    endpoint: &mut Endpoint,
) -> anyhow::Result<()> {
    while let Some(ev) = assoc.poll_endpoint_event() {
        if let Some(back) = endpoint.handle_event(handle, ev) {
            assoc.handle_event(back);
        }
    }
    while let Some(t) = assoc.poll_transmit(Instant::now()) {
        if let sctp_proto::Payload::RawEncode(parts) = t.payload {
            for p in parts {
                transport.send(&p)?;
            }
        }
    }
    Ok(())
}

/// How long `Datagrams::recv` on a DTLS session should wait for a record:
/// short, so queued messages and SCTP timers aren't held up.
pub const RECV_WAIT: Duration = Duration::from_millis(20);

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    /// One end of an in-memory datagram pipe.
    struct Pipe {
        rx: std::sync::mpsc::Receiver<Vec<u8>>,
        tx: std::sync::mpsc::Sender<Vec<u8>>,
    }

    impl Datagrams for Pipe {
        fn recv(&mut self, buf: &mut [u8]) -> std::io::Result<Option<usize>> {
            match self.rx.recv_timeout(Duration::from_millis(5)) {
                Ok(p) => {
                    let n = p.len().min(buf.len());
                    buf[..n].copy_from_slice(&p[..n]);
                    Ok(Some(n))
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(None),
                Err(_) => Err(std::io::ErrorKind::BrokenPipe.into()),
            }
        }
        fn send(&mut self, packet: &[u8]) -> std::io::Result<()> {
            let _ = self.tx.send(packet.to_vec());
            Ok(())
        }
    }

    /// However many associations a peer opens, past the limit the
    /// endpoint refuses them before keeping anything (counted, no clock).
    #[test]
    fn a_peer_opens_at_most_the_limit_of_associations() {
        let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5000);
        let mut config = EndpointConfig::new();
        config.max_payload_size(SCTP_MTU);
        let config = Arc::new(config);
        let mut ours = Endpoint::new(config.clone(), Some(Arc::new(server_config())));
        let mut admission = Admission::default();
        let mut opened = 0;
        for _ in 0..50 {
            // Each INIT from a fresh association of the peer's.
            let mut peer = Endpoint::new(config.clone(), None);
            let (_, mut assoc) = peer
                .connect(Instant::now(), client_config(), remote)
                .unwrap();
            let init = assoc.poll_transmit(Instant::now()).expect("an INIT");
            let sctp_proto::Payload::RawEncode(parts) = init.payload else {
                panic!("not a packet");
            };
            for part in parts {
                if let Some((_, DatagramEvent::NewAssociation(_))) =
                    ours.handle(Instant::now(), remote, None, None, part)
                {
                    opened += 1;
                    admission.opened(&mut ours);
                }
            }
        }
        assert_eq!(opened, MAX_PEER_ASSOCIATIONS);
    }

    #[test]
    fn a_dtls_server_sends_on_the_clients_even_channel() {
        assert!(takes_peer_stream(1, 0));
        assert!(takes_peer_stream(1, 2));
        assert!(!takes_peer_stream(0, 1), "the client keeps its own");
        assert!(!takes_peer_stream(0, 2));
        assert!(!takes_peer_stream(1, 3), "an odd channel isn't Teams'");
        assert_eq!(
            dcep_label(&dcep_open("main-channel")).as_deref(),
            Some("main-channel")
        );
        assert_eq!(dcep_label(&[3, 0]), None);
    }

    /// As the DTLS server (odd stream) our messages move to the channel a
    /// Teams peer opens as the DTLS client (stream 0), which is the only
    /// one it reads; its OPEN is acknowledged.
    #[tokio::test]
    async fn a_dtls_server_answers_on_the_peers_channel() {
        let (a_tx, b_rx) = std::sync::mpsc::channel();
        let (b_tx, a_rx) = std::sync::mpsc::channel();
        let ours = Pipe { rx: a_rx, tx: a_tx };
        let mut theirs = Pipe { rx: b_rx, tx: b_tx };
        let (acked_tx, acked_rx) = std::sync::mpsc::channel::<bool>();

        std::thread::spawn(move || {
            let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5000);
            let mut ep = Endpoint::new(
                Arc::new(EndpointConfig::new()),
                Some(Arc::new(server_config())),
            );
            let mut assoc: Option<(AssociationHandle, sctp_proto::Association)> = None;
            let mut opened = false;
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut buf = vec![0u8; RECV_BUF];
            while Instant::now() < deadline {
                if let Ok(Some(n)) = theirs.recv(&mut buf) {
                    let p = Bytes::copy_from_slice(&buf[..n]);
                    match ep.handle(Instant::now(), remote, None, None, p) {
                        Some((h, DatagramEvent::NewAssociation(a))) => assoc = Some((h, a)),
                        Some((_, DatagramEvent::AssociationEvent(ev))) => {
                            if let Some((_, a)) = assoc.as_mut() {
                                a.handle_event(ev)
                            }
                        }
                        None => {}
                    }
                }
                let Some((h, a)) = assoc.as_mut() else {
                    continue;
                };
                let now = Instant::now();
                if a.poll_timeout().is_some_and(|t| t <= now) {
                    a.handle_timeout(now);
                }
                while let Some(ev) = a.poll() {
                    match ev {
                        Event::Connected if !opened => {
                            opened = true;
                            let mut s = a.open_stream(0, PayloadProtocolIdentifier::Dcep).unwrap();
                            s.write_sctp(
                                &Bytes::from(dcep_open("main-channel")),
                                PayloadProtocolIdentifier::Dcep,
                            )
                            .unwrap();
                            s.write_sctp(
                                &Bytes::from(b"ready".to_vec()),
                                PayloadProtocolIdentifier::Binary,
                            )
                            .unwrap();
                        }
                        Event::Stream(StreamEvent::Readable { id }) => {
                            let mut s = a.stream(id).unwrap();
                            while let Some(c) = s.read_sctp().unwrap() {
                                let mut buf = vec![0u8; c.len()];
                                let n = c.read(&mut buf).unwrap();
                                buf.truncate(n);
                                if c.ppi == PayloadProtocolIdentifier::Dcep {
                                    if buf == [DCEP_ACK] {
                                        let _ = acked_tx.send(id == 0);
                                    }
                                } else {
                                    let reply = format!("got:{id}");
                                    s.write_sctp(
                                        &Bytes::from(reply.into_bytes()),
                                        PayloadProtocolIdentifier::Binary,
                                    )
                                    .unwrap();
                                }
                            }
                        }
                        _ => {}
                    }
                }
                while a.accept_stream().is_some() {}
                flush(a, &mut theirs, *h, &mut ep).unwrap();
            }
        });

        let (sender, mut events) = open(ours, "main-channel", 1);
        async fn next(
            e: &mut tokio::sync::mpsc::UnboundedReceiver<DataEvent>,
        ) -> Option<DataEvent> {
            tokio::time::timeout(Duration::from_secs(5), e.recv())
                .await
                .unwrap()
        }
        assert_eq!(next(&mut events).await, Some(DataEvent::Open));
        assert_eq!(
            next(&mut events).await,
            Some(DataEvent::Message(b"ready".to_vec()))
        );
        assert_eq!(
            acked_rx.recv_timeout(Duration::from_secs(5)),
            Ok(true),
            "the peer's OPEN is acknowledged on its stream"
        );
        sender.send(b"late".to_vec());
        assert_eq!(
            next(&mut events).await,
            Some(DataEvent::Message(b"got:0".to_vec())),
            "our message went on the peer's even channel"
        );
    }

    #[test]
    fn dcep_open_is_rfc_8832() {
        assert_eq!(
            dcep_open("main-channel"),
            [
                &[0x03, 0x00, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0][..],
                b"main-channel"
            ]
            .concat()
        );
    }

    /// Our channel against an sctp-proto server that acknowledges the
    /// OPEN and echoes messages back, as a media processor answers them.
    #[tokio::test]
    async fn opens_a_channel_and_exchanges_messages() {
        let (a_tx, b_rx) = std::sync::mpsc::channel();
        let (b_tx, a_rx) = std::sync::mpsc::channel();
        let ours = Pipe { rx: a_rx, tx: a_tx };
        let mut theirs = Pipe { rx: b_rx, tx: b_tx };

        std::thread::spawn(move || {
            let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5000);
            let mut ep = Endpoint::new(
                Arc::new(EndpointConfig::new()),
                Some(Arc::new(server_config())),
            );
            let mut assoc: Option<(AssociationHandle, sctp_proto::Association)> = None;
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut buf = vec![0u8; RECV_BUF];
            while Instant::now() < deadline {
                if let Ok(Some(n)) = theirs.recv(&mut buf) {
                    let p = Bytes::copy_from_slice(&buf[..n]);
                    match ep.handle(Instant::now(), remote, None, None, p) {
                        Some((h, DatagramEvent::NewAssociation(a))) => assoc = Some((h, a)),
                        Some((_, DatagramEvent::AssociationEvent(ev))) => {
                            if let Some((_, a)) = assoc.as_mut() {
                                a.handle_event(ev)
                            }
                        }
                        None => {}
                    }
                }
                let Some((h, a)) = assoc.as_mut() else {
                    continue;
                };
                let now = Instant::now();
                if a.poll_timeout().is_some_and(|t| t <= now) {
                    a.handle_timeout(now);
                }
                while let Some(ev) = a.poll() {
                    if let Event::Stream(StreamEvent::Readable { id }) = ev {
                        let mut s = a.stream(id).unwrap();
                        while let Some(c) = s.read_sctp().unwrap() {
                            let mut buf = vec![0u8; c.len()];
                            let n = c.read(&mut buf).unwrap();
                            buf.truncate(n);
                            if c.ppi == PayloadProtocolIdentifier::Dcep {
                                assert_eq!(buf, dcep_open("main-channel"));
                                s.write_sctp(
                                    &Bytes::from(vec![DCEP_ACK]),
                                    PayloadProtocolIdentifier::Dcep,
                                )
                                .unwrap();
                            } else {
                                let mut reply = b"echo:".to_vec();
                                reply.extend_from_slice(&buf);
                                s.write_sctp(
                                    &Bytes::from(reply),
                                    PayloadProtocolIdentifier::Binary,
                                )
                                .unwrap();
                            }
                        }
                    }
                }
                let _ = a.accept_stream();
                flush(a, &mut theirs, *h, &mut ep).unwrap();
            }
        });

        let (sender, mut events) = open(ours, "main-channel", 0);
        assert!(
            sender.send(b"syn".to_vec()),
            "queued before the channel opens"
        );
        async fn next(
            e: &mut tokio::sync::mpsc::UnboundedReceiver<DataEvent>,
        ) -> Option<DataEvent> {
            tokio::time::timeout(Duration::from_secs(5), e.recv())
                .await
                .unwrap()
        }
        assert_eq!(next(&mut events).await, Some(DataEvent::Open));
        assert_eq!(
            next(&mut events).await,
            Some(DataEvent::Message(b"echo:syn".to_vec()))
        );
        sender.send(b"sr".to_vec());
        assert_eq!(
            next(&mut events).await,
            Some(DataEvent::Message(b"echo:sr".to_vec()))
        );
    }
}
