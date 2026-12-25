// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A compose box upload's progress: the exact bytes for Remove's stop
//! check, whole percent steps for the card's bar (Codex on #354); a
//! compose picture's failed upload in the log.

use super::{AttachUpload, note_attach_progress};

const MIB: u64 = 1024 * 1024;

#[test]
fn the_stop_check_sees_every_finished_chunk_while_the_bar_moves_in_percent_steps() {
    // A 510 MiB file in the uploader's 5 MiB chunks: after chunk 101 the
    // bar may still show 100 chunks' worth, but the stop check must know
    // the last request may be in flight.
    let total = 510 * MIB;
    let mut u = AttachUpload::default();
    let mut published = 0;
    for chunk in 1..=101u64 {
        if note_attach_progress(&mut u, chunk * 5 * MIB, total) {
            published += 1;
        }
    }
    assert_eq!(u.done, 505 * MIB);
    assert_eq!(u.total, total);
    assert!(published < 101, "the bar moves in whole percent steps");
    assert!(
        !teams_cli::api::files::upload_can_stop(u.total, u.done),
        "the last chunk may be in flight: the upload finishes and is recycled"
    );
    // The bar's own value lags behind (here 100 chunks' worth).
    assert!(u.progress * (total as f64) < (u.done as f64));
    // Early on, a removed upload can still stop.
    let mut early = AttachUpload::default();
    note_attach_progress(&mut early, 5 * MIB, total);
    assert!(teams_cli::api::files::upload_can_stop(
        early.total,
        early.done
    ));
    // A finished upload's bar is full.
    assert!(note_attach_progress(&mut u, total, total));
    assert_eq!(u.progress, 1.0);
    // An empty file is done at once.
    let mut empty = AttachUpload::default();
    assert!(note_attach_progress(&mut empty, 0, 0));
    assert_eq!(empty.progress, 1.0);
}

/// A compose picture that didn't upload leaves a warn line with where it
/// stopped and the failure's code: nothing in the log said why before.
/// The line never carries the picture's file or the service's address.
#[test]
fn a_picture_that_doesnt_upload_is_logged_by_stage_and_code() {
    let src = include_str!("backend_chat.rs");
    let at = src
        .find("    pub(super) fn upload_compose_pictures_or<")
        .unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    for stage in [
        "let mut stage = \"sign-in\";",
        "stage = \"media store\";",
        "stage = \"read\";",
        "stage = \"upload\";",
    ] {
        assert_eq!(body.matches(stage).count(), 1, "{stage}");
    }
    let err = &body[body.find("Err(e) => {").unwrap()..];
    let warn = &err[err.find("tracing::warn!(").unwrap()..];
    let warn = &warn[..warn.find(");").unwrap()];
    assert!(warn.contains("stage,"), "{warn}");
    assert!(
        warn.contains("code = %super::picture_upload_failure_code(&e)")
            || warn.contains("code = %picture_upload_failure_code(&e)"),
        "{warn}"
    );
    assert!(
        !warn.contains("short_error") && !warn.contains("path"),
        "{warn}"
    );
    // The warn line comes before the status and the give-back.
    assert!(err.find("tracing::warn!(").unwrap() < err.find("core_status(").unwrap());
}

/// The code names the failure without its text: an HTTP status, a file
/// error's kind, or "other"; never a path or an address.
#[test]
fn a_failed_uploads_code_carries_no_path_or_address() {
    use super::picture_upload_failure_code as code;
    let http = anyhow::Error::new(teams_cli::api::client::HttpError {
        status: 413,
        url: "https://eu-api.asm.skype.com/v1/objects".into(),
        body: "too large".into(),
        retry_after: None,
    })
    .context("Uploading the picture");
    assert_eq!(code(&http), "http 413");
    let io = anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::NotFound))
        .context("Reading the picture /home/u/.local/share/ost/pasted/p1.png");
    assert_eq!(code(&io), "io NotFound");
    let other = anyhow::anyhow!("No media store address at https://x.example/");
    assert_eq!(code(&other), "other");
    for c in [code(&http), code(&io), code(&other)] {
        assert!(
            !c.contains('/') && !c.contains("http:") && !c.contains("https:"),
            "{c}"
        );
    }
}

/// A connection that was refused is "connect", not a file's error: its
/// chain carries an io::Error as well (ConnectionRefused), and read
/// first that looked like the picture's file was the problem.
#[tokio::test]
async fn a_refused_connection_is_named_as_the_connection_not_the_file() {
    // A local port nobody listens on (bound, then let go).
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let err = reqwest::Client::new()
        .get(format!("http://127.0.0.1:{port}/"))
        .send()
        .await
        .unwrap_err();
    let e = anyhow::Error::new(err).context("Uploading the picture");
    assert!(
        e.chain()
            .any(|c| c.downcast_ref::<std::io::Error>().is_some())
            || e.chain()
                .filter_map(|c| c.source())
                .any(|c| c.downcast_ref::<std::io::Error>().is_some()),
        "the case this is about: an io::Error in the chain"
    );
    assert_eq!(super::picture_upload_failure_code(&e), "connect");
}
