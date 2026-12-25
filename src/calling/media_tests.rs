// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The media sessions' send and receive loops between local UDP sockets
//! (no audio devices: the loops get channels in place of the microphone
//! and the speaker).

use super::*;
use std::sync::mpsc;

/// A session's microphone and speaker, as a test hands them in.
#[cfg(feature = "audio")]
type Ends = (mpsc::Receiver<Vec<i16>>, mpsc::SyncSender<Vec<i16>>);

#[cfg(feature = "audio")]
thread_local! {
    /// The microphones and speakers the next sessions started on this
    /// thread take, in order.
    static DEVICES: std::cell::RefCell<std::collections::VecDeque<Ends>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// A session's microphone in a test: no device, maybe the test's channel.
#[cfg(feature = "audio")]
type Mic = (
    Option<audio::AudioCapture>,
    Option<mpsc::Receiver<Vec<i16>>>,
);

/// A session's speaker in a test: no device, maybe the test's channel.
#[cfg(feature = "audio")]
type Speaker = (
    Option<audio::AudioPlayback>,
    Option<mpsc::SyncSender<Vec<i16>>>,
);

/// What a session started in a test takes in place of its devices: the
/// next channels a test queued, else none (silence, nothing played).
#[cfg(feature = "audio")]
pub(super) fn devices() -> (Mic, Speaker) {
    match DEVICES.with(|d| d.borrow_mut().pop_front()) {
        Some((mic, spk)) => ((None, Some(mic)), (None, Some(spk))),
        None => ((None, None), (None, None)),
    }
}

fn material(seed: u8) -> srtp::SrtpKeyingMaterial {
    srtp::SrtpKeyingMaterial {
        master_key: std::array::from_fn(|i| seed.wrapping_add(i as u8)),
        master_salt: std::array::from_fn(|i| seed.wrapping_mul(3).wrapping_add(i as u8)),
        tag: 1,
    }
}

/// SRTP contexts for a sender with key `a` and a receiver with key `b`.
fn contexts() -> (Arc<Mutex<srtp::SrtpContext>>, Arc<Mutex<srtp::SrtpContext>>) {
    let (a, b) = (material(1), material(101));
    (
        Arc::new(Mutex::new(srtp::create_context(&a, &b).unwrap())),
        Arc::new(Mutex::new(srtp::create_context(&b, &a).unwrap())),
    )
}

/// A password for our side's checks, made up at run time (tests keep no
/// fixed keys).
fn pwd() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

async fn socket() -> Arc<UdpSocket> {
    Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap())
}

/// Waits (up to five seconds) until `done` holds for the stats.
async fn wait_for<S>(stats: &Arc<Mutex<S>>, done: impl Fn(&S) -> bool) {
    for _ in 0..250 {
        if done(&*stats.lock().await) {
            return;
        }
        time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for media");
}

/// `what` within five seconds, or the test fails naming what didn't come
/// (a test that waits for ever would hold CI up for hours).
async fn within<T>(what: &str, f: impl std::future::Future<Output = T>) -> T {
    time::timeout(Duration::from_secs(5), f)
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// Reads what `socket` gets, `each` for every packet, until nothing comes
/// for 100 ms, but for a second at most.
async fn read_until_quiet(socket: &UdpSocket, mut each: impl FnMut(&[u8])) {
    let until = time::Instant::now() + Duration::from_secs(1);
    let mut buf = [0u8; 2048];
    loop {
        let quiet = (time::Instant::now() + Duration::from_millis(100)).min(until);
        let Ok(r) = time::timeout_at(quiet, socket.recv_from(&mut buf)).await else {
            return;
        };
        each(&buf[..r.unwrap().0]);
    }
}

/// Waits (up to five seconds) for a decoded frame for the speaker,
/// letting the receive loop run meanwhile.
async fn next_frame(rx: &mpsc::Receiver<Vec<i16>>) -> Vec<i16> {
    for _ in 0..500 {
        if let Ok(f) = rx.try_recv() {
            return f;
        }
        time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no frame for the speaker");
}

#[tokio::test]
async fn silence_goes_out_every_20_ms_and_plays_as_silence() {
    let (tx_ctx, rx_ctx) = contexts();
    let (a, b) = (socket().await, socket().await);
    let sent = Arc::new(Mutex::new(MediaStats::default()));
    let got = Arc::new(Mutex::new(MediaStats::default()));
    let (spk_tx, spk_rx) = mpsc::sync_channel(64);
    let send = tokio::spawn(send_loop(
        a.clone(),
        b.local_addr().unwrap(),
        tx_ctx,
        0x1234_5678,
        sent.clone(),
        None,
        Arc::new(AtomicBool::new(false)),
    ));
    let recv = tokio::spawn(recv_loop_with_stun(
        b,
        rx_ctx,
        got.clone(),
        pwd(),
        Some(spk_tx),
    ));
    wait_for(&got, |s| s.packets_received >= 3).await;
    send.abort();
    recv.abort();

    let s = got.lock().await;
    assert!(sent.lock().await.packets_sent >= 3);
    // Header and 160 PCMU bytes each.
    assert_eq!(s.bytes_received, s.packets_received * 172);
    // Sequence numbers and timestamps count up from 0 by 1 and 160.
    assert_eq!(u64::from(s.last_seq) + 1, s.packets_received);
    assert_eq!(s.last_timestamp, u32::from(s.last_seq) * 160);
    let frame = next_frame(&spk_rx).await;
    assert_eq!(frame.len(), 160);
    assert!(frame.iter().all(|&x| x == 0), "{frame:?}");
}

#[tokio::test]
async fn microphone_frames_are_sent_as_pcmu_padded_and_muting_sends_silence() {
    let (tx_ctx, rx_ctx) = contexts();
    let (a, b) = (socket().await, socket().await);
    let sent = Arc::new(Mutex::new(MediaStats::default()));
    let got = Arc::new(Mutex::new(MediaStats::default()));
    let (spk_tx, spk_rx) = mpsc::sync_channel(256);
    let (mic_tx, mic_rx) = mpsc::channel::<Vec<i16>>();
    let muted = Arc::new(AtomicBool::new(false));
    let send = tokio::spawn(send_loop(
        a,
        b.local_addr().unwrap(),
        tx_ctx,
        7,
        sent.clone(),
        Some(mic_rx),
        muted.clone(),
    ));
    let recv = tokio::spawn(recv_loop_with_stun(
        b,
        rx_ctx,
        got.clone(),
        pwd(),
        Some(spk_tx),
    ));
    // The first tick drops what built up before the call; then a short
    // frame (80 samples) goes out padded with silence.
    wait_for(&sent, |s| s.packets_sent >= 1).await;
    mic_tx.send(vec![1000; 80]).unwrap();
    let voiced = within("a voiced frame", async {
        loop {
            let f = next_frame(&spk_rx).await;
            if f[0] != 0 {
                break f;
            }
        }
    })
    .await;
    assert_eq!(voiced.len(), 160);
    // μ-law keeps 1000 within its step size.
    assert!(
        voiced[..80].iter().all(|&x| (x - 1000).abs() < 40),
        "{voiced:?}"
    );
    assert!(voiced[80..].iter().all(|&x| x == 0), "{voiced:?}");

    // Muted: the microphone's frames are taken but silence goes out.
    muted.store(true, Ordering::Relaxed);
    for _ in 0..5 {
        mic_tx.send(vec![2000; 160]).unwrap();
    }
    let before = sent.lock().await.packets_sent;
    wait_for(&sent, |s| s.packets_sent >= before + 8).await;
    send.abort();
    // Let the last packets arrive, then look at what played.
    time::sleep(Duration::from_millis(100)).await;
    recv.abort();
    while let Ok(f) = spk_rx.try_recv() {
        assert!(
            f.iter().all(|&x| (x - 2000).abs() > 100),
            "muted audio went out"
        );
    }
}

#[tokio::test]
async fn the_receiver_counts_only_srtp_it_can_decrypt() {
    let (tx_ctx, rx_ctx) = contexts();
    let (a, b) = (socket().await, socket().await);
    let to = b.local_addr().unwrap();
    let got = Arc::new(Mutex::new(MediaStats::default()));
    let ours = pwd();
    // No speaker: packets are counted, nothing is played.
    let recv = tokio::spawn(recv_loop_with_stun(
        b,
        rx_ctx,
        got.clone(),
        ours.clone(),
        None,
    ));
    // STUN, junk and a packet under another key go nowhere. Of the STUN,
    // only a check signed with our password gets an answer, and none of it
    // counts as media.
    a.send_to(&ice::build_stun_binding_request(&[1; 12]), to)
        .await
        .unwrap();
    a.send_to(&ice::build_binding_response(&[2; 12], to, None), to)
        .await
        .unwrap();
    let txn = [3u8; 12];
    let check = ice::build_ice_binding_request(&txn, "a:b", ours.as_bytes(), 1, true, 1);
    a.send_to(&check, to).await.unwrap();
    let mut buf = [0u8; 1500];
    let (n, from) = time::timeout(Duration::from_secs(5), a.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(from, to);
    assert!(ice::is_stun_response(&buf[..n]));
    assert_eq!(ice::get_transaction_id(&buf[..n]), Some(txn));
    assert_eq!(got.lock().await.packets_received, 0);
    a.send_to(&[0x80, 0, 1], to).await.unwrap();
    let other = material(50);
    let mut wrong = srtp::create_context(&other, &other).unwrap();
    let pkt = srtp::protect(&mut wrong, &rtp::encode(0, 1, 160, 9, &[0xFF; 160])).unwrap();
    a.send_to(&pkt, to).await.unwrap();
    for (seq, ts) in [(40u16, 6400u32), (41, 6560)] {
        let pkt = srtp::protect(
            &mut *tx_ctx.lock().await,
            &rtp::encode(0, seq, ts, 9, &[0x7F; 20]),
        )
        .unwrap();
        a.send_to(&pkt, to).await.unwrap();
    }
    wait_for(&got, |s| s.packets_received >= 2).await;
    time::sleep(Duration::from_millis(50)).await;
    recv.abort();
    // Only the check was answered.
    assert!(
        time::timeout(Duration::from_millis(1), a.recv_from(&mut buf))
            .await
            .is_err()
    );
    let s = got.lock().await;
    assert_eq!(s.packets_received, 2);
    assert_eq!(s.bytes_received, 2 * 32);
    assert_eq!((s.last_seq, s.last_timestamp), (41, 6560));
}

#[tokio::test]
async fn during_media_signed_checks_are_answered_and_others_ignored() {
    // Passwords made up at run time (tests keep no fixed keys).
    let (pwd, wrong_pwd) = (
        uuid::Uuid::new_v4().simple().to_string(),
        uuid::Uuid::new_v4().simple().to_string(),
    );
    let (tx_ctx, rx_ctx) = contexts();
    let (peer, b) = (socket().await, socket().await);
    let to = b.local_addr().unwrap();
    let got = Arc::new(Mutex::new(MediaStats::default()));
    let (spk_tx, spk_rx) = mpsc::sync_channel(8);
    let recv = tokio::spawn(recv_loop_with_stun(
        b,
        rx_ctx,
        got.clone(),
        pwd.clone(),
        Some(spk_tx),
    ));
    let mut buf = [0u8; 1500];

    // An unsigned check and a stray response get no answer.
    peer.send_to(&ice::build_stun_binding_request(&[2; 12]), to)
        .await
        .unwrap();
    let stray = ice::build_binding_response(&[3; 12], to, None);
    peer.send_to(&stray, to).await.unwrap();
    // A check signed with the wrong password gets none either.
    let wrong = ice::build_ice_binding_request(&[4; 12], "a:b", wrong_pwd.as_bytes(), 1, true, 1);
    peer.send_to(&wrong, to).await.unwrap();
    // A check signed with our password is answered, to its sender, naming
    // it, signed with our password.
    let txn = [5u8; 12];
    let check = ice::build_ice_binding_request(&txn, "a:b", pwd.as_bytes(), 1, true, 1);
    peer.send_to(&check, to).await.unwrap();
    let (n, from) = time::timeout(Duration::from_secs(5), peer.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(from, to);
    let resp = &buf[..n];
    assert!(ice::is_stun_response(resp));
    assert_eq!(ice::get_transaction_id(resp), Some(txn));
    assert_eq!(
        ice::parse_binding_response(resp),
        Some(peer.local_addr().unwrap())
    );
    assert!(ice::verify_message_integrity(resp, pwd.as_bytes()));
    // Only that one answer came.
    assert!(
        time::timeout(Duration::from_millis(100), peer.recv_from(&mut buf))
            .await
            .is_err()
    );

    // Media still plays, and junk doesn't count.
    peer.send_to(&[0x80; 40], to).await.unwrap();
    let pkt = srtp::protect(
        &mut *tx_ctx.lock().await,
        &rtp::encode(0, 3, 480, 9, &[0xFF; 160]),
    )
    .unwrap();
    peer.send_to(&pkt, to).await.unwrap();
    assert_eq!(next_frame(&spk_rx).await.len(), 160);
    recv.abort();
    let s = got.lock().await;
    assert_eq!(
        (s.packets_received, s.last_seq, s.last_timestamp),
        (1, 3, 480)
    );
}

#[tokio::test]
async fn video_sessions_send_black_keyframes_the_other_side_reassembles() {
    let mat_a = srtp::SdesKeys::Cm(material(7));
    let mat_b = srtp::SdesKeys::Cm(material(77));
    // B first, sending to a socket nobody reads; then A, sending to B.
    let sink = socket().await;
    let b_socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let b_addr = b_socket.local_addr().unwrap();
    let mut b = VideoMediaSession::start_on(b_socket, sink.local_addr().unwrap(), &mat_b, &mat_a)
        .await
        .unwrap();
    let a_socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut a = VideoMediaSession::start_on(a_socket, b_addr, &mat_a, &mat_b)
        .await
        .unwrap();
    wait_for(&b.stats, |s| s.frames_received >= 2).await;
    a.stop().await;
    b.stop().await;
    let (sa, sb) = (a.stats().await, b.stats().await);
    assert!(sa.frames_sent >= 2);
    // Each black keyframe is five packets: PACSI, SPS, PPS, the prefix
    // and the IDR slice.
    assert!(sa.packets_sent >= 5 * sa.frames_sent, "{sa:?}");
    assert!(sb.packets_received >= 5);
    assert!(sb.bytes_received > 0);
    // B sent its own keyframes to the socket nobody reads.
    assert!(sb.packets_sent > 0);
}

#[tokio::test]
async fn the_video_receiver_skips_stun_and_what_it_cannot_decrypt() {
    let (tx_ctx, rx_ctx) = contexts();
    let (a, b) = (socket().await, socket().await);
    let to = b.local_addr().unwrap();
    let got = Arc::new(Mutex::new(VideoStats::default()));
    let recv = tokio::spawn(video_recv_loop(b, rx_ctx, got.clone()));
    a.send_to(&ice::build_stun_binding_request(&[1; 12]), to)
        .await
        .unwrap();
    a.send_to(&[0x80; 30], to).await.unwrap();
    // A frame of the black keyframe, then an RTP packet with an empty
    // payload (a depacketizer error, still a received packet).
    let mut packetizer = video::VideoPacketizer::new(42);
    let packets = packetizer.packetize_frame(&video::generate_black_iframe());
    let mut local = video::VideoDepacketizer::new();
    for p in &packets {
        let d = rtp::decode(p).unwrap();
        let _ = local.depacketize(&d.payload, d.marker);
        let s = srtp::protect(&mut *tx_ctx.lock().await, p).unwrap();
        a.send_to(&s, to).await.unwrap();
    }
    let empty = srtp::protect(
        &mut *tx_ctx.lock().await,
        &rtp::encode(video::PT_H264, 500, 0, 42, &[]),
    )
    .unwrap();
    a.send_to(&empty, to).await.unwrap();
    let n = packets.len() as u64 + 1;
    wait_for(&got, |s| s.packets_received >= n).await;
    time::sleep(Duration::from_millis(50)).await;
    recv.abort();
    let s = got.lock().await;
    assert_eq!(s.packets_received, n);
    assert_eq!(s.frames_received, local.frames_received);
    assert!(s.frames_received >= 1);
}

// ------------------------------------------------- a session over ICE

/// The test's ends of a session's microphone and speaker, for the next
/// session started on this thread.
#[cfg(feature = "audio")]
fn give_devices() -> (mpsc::Sender<Vec<i16>>, mpsc::Receiver<Vec<i16>>) {
    let (mic, mic_rx) = mpsc::channel();
    let (spk_tx, speaker) = mpsc::sync_channel(64);
    DEVICES.with(|d| d.borrow_mut().push_back((mic_rx, spk_tx)));
    (mic, speaker)
}

fn creds(ufrag: &str) -> ice::IceCredentials {
    ice::IceCredentials {
        ufrag: ufrag.into(),
        pwd: pwd(),
    }
}

fn keys(seed: u8) -> srtp::SdesKeys {
    srtp::SdesKeys::Cm(material(seed))
}

fn candidate(addr: SocketAddr, priority: u32) -> ice::IceCandidate {
    ice::IceCandidate {
        foundation: "1".into(),
        component: 1,
        transport: ice::Transport::Udp,
        priority,
        address: addr.ip().to_string(),
        port: addr.port(),
        candidate_type: ice::CandidateType::Host,
        raddr: None,
        rport: None,
    }
}

async fn bound() -> (UdpSocket, SocketAddr) {
    let s = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let a = s.local_addr().unwrap();
    (s, a)
}

/// The next packet on `socket` that isn't STUN, and who sent it (five
/// seconds at most).
async fn next_media(socket: &UdpSocket) -> (Vec<u8>, SocketAddr) {
    let mut buf = [0u8; 2048];
    within("media", async {
        loop {
            let (n, from) = socket.recv_from(&mut buf).await.unwrap();
            if !ice::is_stun_message(&buf[..n]) {
                return (buf[..n].to_vec(), from);
            }
        }
    })
    .await
}

/// The RTP payload of an SRTP packet our side sent.
fn payload(ctx: &mut srtp::SrtpContext, pkt: &[u8]) -> Vec<u8> {
    let rtp = srtp::unprotect(ctx, pkt).unwrap();
    let p = rtp::decode(&rtp).unwrap();
    assert_eq!(p.payload_type, 0, "PCMU");
    p.payload.to_vec()
}

/// Drops what waits on `socket` already.
#[cfg(feature = "audio")]
fn drain(socket: &UdpSocket) {
    let mut buf = [0u8; 2048];
    while socket.try_recv_from(&mut buf).is_ok() {}
}

/// How many packets reach `socket` in the next `ms` milliseconds.
async fn quiet_for(socket: &UdpSocket, ms: u64) -> usize {
    let until = time::Instant::now() + Duration::from_millis(ms);
    let mut buf = [0u8; 2048];
    let mut n = 0;
    while time::timeout_at(until, socket.recv_from(&mut buf))
        .await
        .is_ok()
    {
        n += 1;
    }
    n
}

#[tokio::test]
async fn a_session_checks_its_peer_then_media_goes_both_ways() {
    let (ours, theirs) = (creds("ua"), creds("ub"));
    let (our_keys, their_keys) = (keys(7), keys(77));
    let peer = socket().await;
    let peer_addr = peer.local_addr().unwrap();
    #[cfg(feature = "audio")]
    let (mic, speaker) = give_devices();
    // The peer answers our checks, signed with its password.
    let answering = {
        let (peer, pwd) = (peer.clone(), theirs.pwd.clone());
        tokio::spawn(async move {
            let mut buf = [0u8; 1500];
            let mut answered = 0;
            loop {
                let (n, from) = peer.recv_from(&mut buf).await.unwrap();
                if !ice::is_stun_request(&buf[..n]) {
                    return (answered, buf[..n].to_vec(), from);
                }
                if ice::answer_check(&peer, &buf[..n], from, &pwd).await {
                    answered += 1;
                }
            }
        })
    };
    let (sock, our_addr) = bound().await;
    let mut s = MediaSession::start_with_ice_on(
        sock,
        &[candidate(peer_addr, 100)],
        &ours,
        &theirs,
        &our_keys,
        &their_keys,
    )
    .await
    .unwrap();
    // Media comes to the address that answered, from our socket, under our
    // key: silence while nothing is said.
    let (answered, first, from) = within("media at the peer that answered", answering)
        .await
        .unwrap();
    assert!(answered >= 1);
    assert_eq!(from, our_addr);
    let mut their_ctx = srtp::sdes_context(&their_keys, &our_keys).unwrap();
    assert_eq!(payload(&mut their_ctx, &first), vec![0xFF; 160]);

    // Theirs reaches us, and our speaker.
    let pkt = srtp::protect(&mut their_ctx, &rtp::encode(0, 9, 1440, 5, &[0x7F; 160])).unwrap();
    peer.send_to(&pkt, our_addr).await.unwrap();
    wait_for(&s.stats, |st| st.packets_received >= 1).await;
    #[cfg(feature = "audio")]
    assert_eq!(next_frame(&speaker).await.len(), 160);
    let st = s.stats().await;
    assert_eq!((st.last_seq, st.last_timestamp), (9, 1440));
    assert!(st.packets_sent >= 1);

    // Their check during media, signed with our password, is answered.
    let txn = [9u8; 12];
    let check = ice::build_ice_binding_request(&txn, "ua:ub", ours.pwd.as_bytes(), 1, true, 1);
    peer.send_to(&check, our_addr).await.unwrap();
    let mut buf = [0u8; 2048];
    let n = within("the answer to their check during media", async {
        loop {
            let (n, _) = peer.recv_from(&mut buf).await.unwrap();
            if ice::is_stun_response(&buf[..n]) {
                break n;
            }
        }
    })
    .await;
    assert_eq!(ice::get_transaction_id(&buf[..n]), Some(txn));
    assert!(ice::verify_message_integrity(
        &buf[..n],
        ours.pwd.as_bytes()
    ));

    // Muted, what the microphone says goes out as silence.
    assert!(!s.is_muted());
    s.set_muted(true);
    assert!(s.is_muted());
    #[cfg(feature = "audio")]
    {
        // While muted the microphone says 4000, after it 8000, one frame
        // a tick: nothing said while muted goes out, then or later.
        let (muted_word, spoken) = (rtp::linear_to_ulaw(4000), rtp::linear_to_ulaw(8000));
        let heard = |pkt: &[u8], ctx: &mut srtp::SrtpContext| {
            let p = payload(ctx, pkt);
            assert!(!p.contains(&muted_word), "said while muted went out");
            p
        };
        // From here on, each packet read went out after the change.
        drain(&peer);
        for _ in 0..10 {
            mic.send(vec![4000; 160]).unwrap();
            let (pkt, _) = next_media(&peer).await;
            assert_eq!(heard(&pkt, &mut their_ctx), vec![0xFF; 160]);
        }
        // Two ticks with nothing said take what may still wait: what is
        // left over when unmuting is not what this test is about.
        for _ in 0..2 {
            let (pkt, _) = next_media(&peer).await;
            assert_eq!(heard(&pkt, &mut their_ctx), vec![0xFF; 160]);
        }
        s.set_muted(false);
        let mut unmuted = false;
        for _ in 0..25 {
            mic.send(vec![8000; 160]).unwrap();
            let (pkt, _) = next_media(&peer).await;
            if heard(&pkt, &mut their_ctx) == vec![spoken; 160] {
                unmuted = true;
                break;
            }
        }
        assert!(unmuted, "unmuted, the microphone is heard");
        // Until the end, nothing said while muted comes.
        s.stop().await;
        read_until_quiet(&peer, |pkt| {
            if !ice::is_stun_message(pkt) {
                heard(pkt, &mut their_ctx);
            }
        })
        .await;
    }

    // Stopped, nothing more goes out.
    s.stop().await;
    let sent = s.stats().await.packets_sent;
    quiet_for(&peer, 30).await;
    assert_eq!(quiet_for(&peer, 100).await, 0);
    assert_eq!(s.stats().await.packets_sent, sent);
}

#[tokio::test]
async fn with_no_check_answered_media_goes_to_the_best_ipv4_candidate() {
    let (ours, theirs) = (creds("ua"), creds("ub"));
    let (our_keys, their_keys) = (keys(9), keys(99));
    let (low, best, other) = (socket().await, socket().await, socket().await);
    let (low_addr, best_addr, other_addr) = (
        low.local_addr().unwrap(),
        best.local_addr().unwrap(),
        other.local_addr().unwrap(),
    );
    let v6: SocketAddr = "[::1]:9".parse().unwrap();
    let tcp = ice::IceCandidate {
        transport: ice::Transport::TcpPassive,
        ..candidate(other_addr, 5000)
    };
    let rtcp = ice::IceCandidate {
        component: 2,
        ..candidate(other_addr, 4000)
    };
    let (sock, our_addr) = bound().await;
    // Nobody answers: each is checked, then media goes to the IPv4 one
    // with the highest priority (an IPv6 one ranks higher, but isn't
    // taken).
    let s = MediaSession::start_with_ice_on(
        sock,
        &[
            candidate(low_addr, 10),
            tcp,
            candidate(best_addr, 50),
            rtcp,
            candidate(v6, 1000),
        ],
        &ours,
        &theirs,
        &our_keys,
        &their_keys,
    )
    .await
    .unwrap();
    let (pkt, from) = next_media(&best).await;
    assert_eq!(from, our_addr);
    let mut their_ctx = srtp::sdes_context(&their_keys, &our_keys).unwrap();
    assert_eq!(payload(&mut their_ctx, &pkt), vec![0xFF; 160]);
    // The low one only had our checks; the TCP and RTCP ones nothing.
    read_until_quiet(&low, |pkt| {
        assert!(ice::is_stun_request(pkt), "only checks at the low one");
    })
    .await;
    assert_eq!(quiet_for(&other, 50).await, 0);

    // Dropped, the session sends no more.
    drop(s);
    quiet_for(&best, 30).await;
    assert_eq!(quiet_for(&best, 100).await, 0);
}

#[tokio::test]
async fn with_no_candidate_to_fall_back_to_the_session_doesnt_start() {
    let (ours, theirs) = (creds("ua"), creds("ub"));
    for candidates in [
        vec![],
        // IPv6 only: checked, but never a fallback.
        vec![candidate("[::1]:9".parse().unwrap(), 100)],
    ] {
        let (sock, _) = bound().await;
        let r =
            MediaSession::start_with_ice_on(sock, &candidates, &ours, &theirs, &keys(1), &keys(2))
                .await;
        let Err(e) = r else {
            panic!("started with {candidates:?}");
        };
        assert_eq!(e.to_string(), "No candidate available for fallback");
    }
}
