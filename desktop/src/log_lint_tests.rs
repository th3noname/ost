// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What OST writes in its log at info and above (the file people attach
//! to bug reports) carries no account content: no file paths, titles,
//! names, typed text, answers' bodies or links with their query
//! (TASK-0995). A log line gets a length, a file type, a count or an id
//! instead. This test reads every `tracing::info!/warn!/error!` call in
//! both crates and fails on one that formats such a value; the calls
//! reviewed as safe (OST's own files and folders, fixed names, the
//! services' error codes) are counted below, so a new one fails until it's
//! reviewed. (Whitespace is ignored when matching.)

/// What marks a value that can be account content.
const CONTENT: [&str; 14] = [
    ".display()",
    "path=%",
    "%title",
    "title=%",
    "name=%",
    "query=%",
    "%text",
    "text=%",
    "answer=%",
    "body=%",
    "topic={",
    "%url",
    "url=%",
    "$search",
];

/// Reviewed: (file, mark, how many). OST's own state, cache and model
/// paths; fixed file names in Downloads; a Rooms device's or a room
/// remote command's name; the services' error texts and codes; a push's
/// endpoint (no body).
const REVIEWED: &[(&str, &str, usize)] = &[
    ("desktop/src/backend.rs", "%text", 3),
    ("desktop/src/backend.rs", ".display()", 7),
    ("desktop/src/backend.rs", "name=%", 1),
    ("desktop/src/backend.rs", "path=%", 1),
    ("desktop/src/backend_qobject.rs", "%title", 2),
    ("desktop/src/call_waiting.rs", "%text", 1),
    ("desktop/src/launcher_badge.rs", ".display()", 1),
    ("desktop/src/room_remote.rs", "name=%", 1),
    ("desktop/src/timeline_cache.rs", ".display()", 1),
    ("src/api/biometric.rs", "%text", 1),
    ("src/api/biometric.rs", "body=%", 1),
    ("src/api/calendar.rs", "%text", 1),
    ("src/api/calendar.rs", "answer=%", 1),
    ("src/api/meeting_notes.rs", "answer=%", 1),
    ("src/api/outbox.rs", ".display()", 1),
    ("src/auth/oauth.rs", ".display()", 2),
    ("src/calling/outgoing.rs", "body=%", 1),
    ("src/calling/recording.rs", ".display()", 2),
    ("src/calling/sign_detection.rs", ".display()", 3),
    ("src/calling/sign_detection.rs", "path=%", 3),
    ("src/calling/voice_isolation.rs", ".display()", 3),
    ("src/calling/voice_isolation.rs", "path=%", 3),
    ("src/policy.rs", ".display()", 1),
    ("src/private_fs.rs", ".display()", 3),
    ("src/trouter/mod.rs", "url=%", 1),
    // (A kept Trouter endpoint's own file in OST's profile folder, removed
    // at sign-out: fixed names, TASK-0823.)
    ("src/trouter/v4c.rs", ".display()", 1),
];

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Each log call's text, whitespace removed.
fn log_calls(src: &str) -> Vec<String> {
    let mut calls = Vec::new();
    for mac in ["tracing::info!(", "tracing::warn!(", "tracing::error!("] {
        let mut from = 0;
        while let Some(k) = src[from..].find(mac).map(|k| k + from) {
            let mut depth = 1;
            let mut end = k + mac.len();
            for (i, c) in src[end..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    end += i + 1;
                    break;
                }
            }
            calls.push(src[k..end].split_whitespace().collect());
            from = end.max(k + mac.len());
        }
    }
    calls
}

#[test]
fn log_lines_carry_no_account_content() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("desktop/src"), &mut files);
    let mut found = std::collections::BTreeMap::new();
    for f in files {
        let rel = f
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel.contains("test") {
            continue;
        }
        let src = std::fs::read_to_string(&f).unwrap();
        for call in log_calls(&src) {
            for mark in CONTENT {
                let n = call.matches(mark).count();
                if n > 0 {
                    *found.entry((rel.clone(), mark)).or_insert(0) += n;
                }
            }
        }
    }
    let reviewed: std::collections::BTreeMap<(String, &str), usize> = REVIEWED
        .iter()
        .map(|(f, m, n)| ((f.to_string(), *m), *n))
        .collect();
    let new: Vec<_> = found
        .iter()
        .filter(|(k, n)| reviewed.get(*k).is_none_or(|r| *n > r))
        .collect();
    assert!(
        new.is_empty(),
        "log lines that may carry account content (log a length, a file type or an id instead, or review and count it in REVIEWED): {new:?}"
    );
}

/// The check itself: a path, a title and typed text are seen.
#[test]
fn the_check_sees_what_it_looks_for() {
    let src = r#"tracing::info!(path = %p.display(), "saved"); tracing::warn!(%title, q = 1); tracing::info!(
        query = %q,
        "x"
    ); tracing::info!(len = t.len(), "fine");"#;
    let calls = log_calls(src);
    assert_eq!(calls.len(), 4);
    let marked = |c: &String| CONTENT.iter().any(|m| c.contains(m));
    assert_eq!(calls.iter().filter(|c| marked(c)).count(), 3);
}
