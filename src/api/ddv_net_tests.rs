// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Diagnostic Data Viewer's connection and events, against a viewer
//! on this device (a plain-HTTP listener on 127.0.0.1, as the real one
//! is reached), with the viewer's state kept in a test folder.

use super::*;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

thread_local! {
    static STATE_PATH: RefCell<Option<std::path::PathBuf>> = const { RefCell::new(None) };
}

/// Where this thread's test keeps the viewer's state (None: the real
/// place, for every other test).
pub(super) fn state_path() -> Option<std::path::PathBuf> {
    STATE_PATH.with(|p| p.borrow().clone())
}

/// One request the viewer got: method, path, header lines as sent, body.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    headers: Vec<String>,
    body: Vec<u8>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find_map(|h| {
            let (k, v) = h.split_once(':')?;
            (k == name).then(|| v.trim())
        })
    }
}

/// A Diagnostic Data Viewer stand-in: answers every request with `status`.
struct Viewer {
    addr: std::net::SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    status: Arc<AtomicU16>,
}

impl Viewer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let status = Arc::new(AtomicU16::new(200));
        let (s, st) = (seen.clone(), status.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_string();
                let path = parts.next().unwrap_or_default().to_string();
                let mut headers = Vec::new();
                let mut len = 0usize;
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    let h = h.trim_end().to_string();
                    if let Some((k, v)) = h.split_once(':')
                        && k.eq_ignore_ascii_case("content-length")
                    {
                        len = v.trim().parse().unwrap_or(0);
                    }
                    headers.push(h);
                }
                let mut body = vec![0; len];
                let _ = r.read_exact(&mut body);
                s.lock().unwrap().push(Seen {
                    method,
                    path,
                    headers,
                    body,
                });
                let code = st.load(Ordering::SeqCst);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        Self { addr, seen, status }
    }

    fn connection_string(&self) -> String {
        format!("127.0.0.1:{}", self.addr.port())
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// The events posted so far, inflated.
    fn events(&self) -> Vec<Vec<u8>> {
        self.seen()
            .into_iter()
            .filter(|s| s.method == "POST" && !s.body.is_empty())
            .map(|s| {
                let mut out = Vec::new();
                flate2::read::DeflateDecoder::new(&s.body[..])
                    .read_to_end(&mut out)
                    .unwrap();
                out
            })
            .collect()
    }
}

fn contains(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

/// The viewer's whole life, in one test: the state is the process's.
#[tokio::test]
async fn connect_stream_events_and_disconnect_as_teams_does() {
    let dir = std::env::temp_dir().join(format!("ost-ddv-test-{}", uuid::Uuid::new_v4()));
    let file = dir.join("ddv.json");
    STATE_PATH.with(|p| *p.borrow_mut() = Some(file.clone()));
    *STATE.lock().unwrap() = None;

    // A saved connection from more than a day ago is over.
    std::fs::create_dir_all(&dir).unwrap();
    let old = DdvState {
        enabled: true,
        connection_string: "127.0.0.1:7070".into(),
        state: "connected".into(),
        connected_at: now_secs() - CONNECTION_LIFETIME_SECS - 10,
    };
    std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();
    let s = state();
    assert_eq!(s.state, "idle");
    assert!(s.enabled);
    assert_eq!(s.connection_string, "127.0.0.1:7070");

    // So is a recent one to an address OST no longer sends to.
    *STATE.lock().unwrap() = Some(DdvState {
        state: "connected".into(),
        connection_string: "10.0.0.1:7070".into(),
        connected_at: now_secs(),
        ..old.clone()
    });
    assert_eq!(state().state, "idle");

    // Enabling keeps the string; the state is saved owner-only.
    set_enabled(true);
    let saved: DdvState = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(saved.enabled);
    assert_eq!(saved.state, "idle");
    assert_eq!(saved.connected_at, 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // Connect: the viewer answers a GET and an empty POST; what was sent
    // before goes after.
    record("Ost.BeforeConnect", serde_json::json!({ "n": 1 }));
    assert!(
        events()
            .iter()
            .any(|e| e["name"] == "Ost.BeforeConnect" && e["data"]["n"] == 1)
    );
    let viewer = Viewer::start();
    let s = connect(&format!("  {}  ", viewer.connection_string()))
        .await
        .unwrap();
    assert_eq!(s.state, "connected");
    assert_eq!(s.connection_string, viewer.connection_string());
    assert!(s.connected_at >= now_secs() - 5);
    let seen = viewer.seen();
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path, "/");
    assert_eq!(seen[1].method, "POST");
    assert!(seen[1].body.is_empty());
    // Title-cased, as Teams' host sends them.
    assert_eq!(seen[1].header("Content-Length"), Some("0"));
    assert_eq!(seen[1].header("App-Name"), Some("ost"));
    assert_eq!(seen[1].header("App-Platform"), Some("Linux.Desktop"));
    assert_eq!(
        seen[1].header("Content-Type"),
        Some("Application/bond-compact-binary")
    );
    assert_eq!(seen[1].header("Cache-Control"), Some("no-cache"));
    assert!(seen[1].header("Machine-Identifier").is_some());
    assert!(
        viewer
            .events()
            .iter()
            .any(|e| contains(e, "Ost.BeforeConnect"))
    );

    // While connected, each event goes to the viewer as it happens.
    record("Ost.WhileConnected", serde_json::json!({ "status": 200 }));
    let mut got = false;
    for _ in 0..200 {
        if viewer
            .events()
            .iter()
            .any(|e| contains(e, "Ost.WhileConnected"))
        {
            got = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(got, "the event reached the viewer");
    let ev = viewer
        .events()
        .into_iter()
        .find(|e| contains(e, "Ost.WhileConnected"))
        .unwrap();
    assert!(contains(&ev, "AppInfo.ClientType"));
    assert!(contains(&ev, "200"));

    // A viewer that refuses: Couldn't connect.
    viewer.status.store(500, Ordering::SeqCst);
    let s = connect(&viewer.connection_string()).await.unwrap();
    assert_eq!(s.state, "failed");
    assert_eq!(s.connected_at, 0);
    // A refused event is an error.
    let err = wire::send(
        &viewer.connection_string(),
        1,
        "Ost.X",
        &serde_json::json!({}),
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("HTTP 500"), "{err}");

    // Plain HTTP to another device is never tried.
    let before = viewer.seen().len();
    let s = connect("10.0.0.1:7070").await.unwrap();
    assert_eq!(s.state, "failed");
    assert_eq!(s.connection_string, "10.0.0.1:7070");
    assert_eq!(viewer.seen().len(), before);
    assert!(
        wire::send("10.0.0.1:7070", 1, "Ost.X", &serde_json::json!({}))
            .await
            .is_err()
    );

    // A viewer that answers the GET but not the POST.
    let half = Viewer::start();
    // (The viewer's address as the app makes it from the connection string.)
    let addr = parse_connection_string(&half.connection_string()).unwrap();
    half.status.store(200, Ordering::SeqCst);
    assert!(wire::handshake(&addr).await.is_ok());
    half.status.store(404, Ordering::SeqCst);
    let err = wire::handshake(&addr).await.unwrap_err();
    assert!(err.to_string().contains("HTTP 404"), "{err}");

    // Nothing listening.
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    assert!(
        wire::handshake(&parse_connection_string(&format!("127.0.0.1:{closed}")).unwrap())
            .await
            .is_err()
    );

    // Off ends it.
    set_enabled(false);
    let s = state();
    assert!(!s.enabled);
    assert_eq!(s.state, "idle");

    *STATE.lock().unwrap() = None;
    STATE_PATH.with(|p| *p.borrow_mut() = None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn records_carry_every_field_as_text() {
    let r = wire::record(
        1_763_550_000_000,
        "Ost.Fields",
        &serde_json::json!({ "text": "hello", "num": 42, "flag": true, "obj": { "a": 1 } }),
    );
    for s in [
        "hello",
        "42",
        "true",
        "{\"a\":1}",
        "AppInfo.Version",
        "o:ost",
        "Linux",
    ] {
        assert!(contains(&r, s), "{s}");
    }
    // Each record numbers itself.
    let a = wire::record(0, "a", &serde_json::json!(null));
    let b = wire::record(0, "a", &serde_json::json!(null));
    assert_ne!(a, b);
    assert_eq!(wire::ticks(0), 621_355_968_000_000_000);
}

// TASK-1047 (Codex on #942): another account's window that an isolated run
// started is no harness run (it gets no harness flags) but is isolated; its
// ddv.json goes to its own folder, never the device's.
#[test]
fn ddv_own_folder_in_a_window_a_run_started() {
    crate::api::harness_guard::harness_run_in_tests(false);
    crate::api::harness_guard::config_isolated_in_tests(true);
    assert_eq!(
        own_folder(Some("/run/user/1/ost-harness-x".into())),
        Some(std::path::PathBuf::from(
            "/run/user/1/ost-harness-x/ddv.json"
        ))
    );
    assert_eq!(own_folder(Some("".into())), None);
    assert_eq!(own_folder(None), None);
}

#[test]
fn ddv_own_folder_only_when_isolated() {
    crate::api::harness_guard::config_isolated_in_tests(false);
    crate::api::harness_guard::harness_run_in_tests(false);
    assert_eq!(own_folder(Some("/run/user/1/ost-harness-x".into())), None);
    // A harness run is isolated, whatever the flag says.
    crate::api::harness_guard::harness_run_in_tests(true);
    assert_eq!(
        own_folder(Some("/run/user/1/ost-harness-x".into())),
        Some(std::path::PathBuf::from(
            "/run/user/1/ost-harness-x/ddv.json"
        ))
    );
}
