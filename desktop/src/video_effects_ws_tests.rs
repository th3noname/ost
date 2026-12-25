// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The filters app's frame socket end to end: the camera's frame goes to
//! the page, and the page's processed frame comes back into the camera's.

use super::*;
use futures::{SinkExt, StreamExt};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{Error, Message};

/// The filters app's origin in these tests.
const APP: &str = "https://filters.example";

#[tokio::test]
async fn only_the_secret_path_is_served() {
    let url = filter_socket();
    assert!(url.starts_with("ws://127.0.0.1:"), "{url}");
    let (base, _) = url.rsplit_once('/').unwrap();
    match tokio_tungstenite::connect_async(format!("{base}/x")).await {
        Err(Error::Http(r)) => assert_eq!(r.status(), 404),
        other => panic!("{:?}", other.map(|_| ())),
    }
    assert_eq!(filter_socket(), url);
    // Q25: only the filters app's origin.
    assert_eq!(filter_socket_for(APP), url);
    crate::loopback_ws::assert_other_origins_refused(&url).await;
}

/// A camera frame (I420) reaches the page as NV12 with its size and
/// sequence; the page's answer replaces the next camera frame.
#[tokio::test]
async fn frames_go_to_the_page_and_come_back_processed() {
    // (A size no other test uses: the filter path is the process's.)
    let (w, h) = (6u32, 4u32);
    let n = ost_vfx::yuv420_len(w, h).unwrap();
    ost_vfx::filter::set_active(true);
    let mut ws = crate::loopback_ws::connect_as(&filter_socket_for(APP), APP)
        .await
        .unwrap();
    // One connection at a time (Q25).
    assert_eq!(
        crate::loopback_ws::refused_with(&filter_socket(), APP).await,
        409
    );

    // Y 24 bytes of 50, U 6 of 60, V 6 of 70.
    let camera = |y: u8, u: u8, v: u8| {
        let mut f = vec![y; 24];
        f.extend([u; 6]);
        f.extend([v; 6]);
        f
    };
    let mut frame = camera(50, 60, 70);
    ost_vfx::filter::apply(w, h, &mut frame, false);
    let sent = loop {
        let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("a frame within 10 s")
            .unwrap()
            .unwrap();
        if let Message::Binary(b) = m {
            break decode_frame(&b).expect("a whole frame");
        }
    };
    assert_eq!((sent.width, sent.height), (w, h));
    assert!(sent.seq > 0);
    assert_eq!(sent.data.len(), n);
    assert!(sent.data[..24].iter().all(|&y| y == 50));
    // NV12: U and V interleaved.
    assert_eq!(&sent.data[24..28], &[60, 70, 60, 70]);

    let mut processed = vec![9u8; 24];
    processed.extend([1, 2].repeat(6));
    let answer = ost_vfx::filter::Frame {
        width: w,
        height: h,
        seq: sent.seq,
        data: processed,
    };
    ws.send(Message::Binary(encode_frame(&answer).into()))
        .await
        .unwrap();

    // The next camera frame comes out as the page made it.
    let end = std::time::Instant::now() + Duration::from_secs(10);
    let out = loop {
        let mut f = camera(50, 60, 70);
        ost_vfx::filter::apply(w, h, &mut f, false);
        if f[0] == 9 {
            break f;
        }
        assert!(std::time::Instant::now() < end, "no processed frame");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(out, camera(9, 1, 2));
    ost_vfx::filter::set_active(false);
    let _ = ws.close(None).await;
}
