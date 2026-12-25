// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The sandbox's limits over in-memory pipes (TASK-0657.18): what the
//! parent refuses from a child and when it gives up on one (`converse`),
//! the child's session over its pipes (`child_session`), and what the VM
//! refuses from a plan or its host (`run_vm`).

use super::*;
use std::io::Cursor;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

fn bounds() -> Bounds {
    Bounds {
        max_calls: 10,
        parallel: 2,
        call_timeout: Duration::from_secs(600),
    }
}

fn plan(code: &str, timeout_ms: u64) -> Plan {
    Plan {
        code: code.into(),
        timeout_ms,
        globals: vec![(
            "tools".into(),
            teams_cli::api::knowledge_agent::tools_shim(&["files.read"]),
        )],
        ..Default::default()
    }
}

/// A line as the child writes it.
fn line(msg: &FromChild) -> String {
    format!("{PREFIX}{}\n", serde_json::to_string(msg).unwrap())
}

fn call(id: u32, tool: &str, args: String) -> Call {
    Call {
        call_id: id,
        tool: tool.into(),
        args,
    }
}

/// The parent's ends of a stand-in child's pipes, and the child's.
struct Child {
    reads: BufReader<tokio::io::DuplexStream>,
    writes: tokio::io::DuplexStream,
}

fn pipes() -> (tokio::io::DuplexStream, tokio::io::DuplexStream, Child) {
    let (stdin, child_in) = tokio::io::duplex(1 << 16);
    let (child_out, stdout) = tokio::io::duplex(1 << 16);
    let child = Child {
        reads: BufReader::new(child_in),
        writes: child_out,
    };
    (stdin, stdout, child)
}

impl Child {
    /// The next line the parent sent, parsed.
    async fn read(&mut self) -> Option<ToChild> {
        let mut l = String::new();
        if self.reads.read_line(&mut l).await.ok()? == 0 {
            return None;
        }
        serde_json::from_str(l.trim_end().strip_prefix(PREFIX)?).ok()
    }

    async fn write(&mut self, text: &str) {
        self.writes.write_all(text.as_bytes()).await.unwrap();
    }
}

/// The parent's talk with a stand-in child, whose calls `answer`s (and
/// counts them).
async fn talk(
    stdin: tokio::io::DuplexStream,
    stdout: tokio::io::DuplexStream,
    plan: Plan,
    answered: std::sync::Arc<std::sync::atomic::AtomicUsize>,
) -> (Finish, usize, bool) {
    converse(
        stdin,
        stdout,
        plan,
        bounds(),
        |t: &str| t == "files.read",
        {
            move |c: Call| {
                let answered = answered.clone();
                async move {
                    answered.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if c.args == "\"never\"" {
                        std::future::pending::<()>().await;
                    }
                    CallResult {
                        call_id: c.call_id,
                        success: true,
                        result_json: Some("1".into()),
                        error_json: None,
                    }
                }
            }
        },
    )
    .await
}

#[tokio::test]
async fn a_line_over_the_cap_ends_the_run() {
    let (stdin, stdout, mut child) = pipes();
    let kid = tokio::spawn(async move {
        assert!(matches!(child.read().await, Some(ToChild::Exec(_))));
        // A line one byte past the cap, with no end in sight.
        let chunk = vec![b'a'; 1 << 20];
        let mut left = MAX_LINE + 1;
        while left > 0 {
            let n = left.min(chunk.len());
            if child.writes.write_all(&chunk[..n]).await.is_err() {
                return;
            }
            left -= n;
        }
        // Kept open: the parent gives up on the size alone.
        std::future::pending::<()>().await;
    });
    let (f, calls, _) = talk(stdin, stdout, plan("return 1", 60_000), Default::default()).await;
    assert_eq!(f.message, "The sandbox sent too much at once");
    assert_eq!(f.failure_reason, "sandboxExecution");
    assert!(!f.success);
    assert_eq!(calls, 0);
    kid.abort();
}

#[tokio::test]
async fn a_child_gone_before_the_plan_ends_the_run_at_once() {
    let (stdin, stdout, child) = pipes();
    drop(child);
    let (f, calls, _) = talk(stdin, stdout, plan("return 1", 60_000), Default::default()).await;
    assert_eq!(f.message, "The sandbox stopped before the plan ran");
    assert_eq!(f.failure_reason, "sandboxInitialization");
    assert_eq!(calls, 0);
}

#[tokio::test]
async fn a_child_gone_in_the_middle_of_a_call_ends_the_run() {
    let (stdin, stdout, mut child) = pipes();
    let answered = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let kid = tokio::spawn(async move {
        assert!(matches!(child.read().await, Some(ToChild::Exec(_))));
        let batch = FromChild::ToolCallBatch {
            calls: vec![call(1, "files.read", "\"never\"".into())],
        };
        child.write(&line(&batch)).await;
        // The call is running when the child goes.
        tokio::time::sleep(Duration::from_millis(50)).await;
        drop(child);
    });
    let (f, calls, _) = talk(stdin, stdout, plan("return 1", 60_000), answered.clone()).await;
    assert_eq!(f.message, "The sandbox stopped unexpectedly");
    assert_eq!(f.failure_reason, "sandboxExecution");
    assert_eq!(calls, 1);
    assert_eq!(answered.load(std::sync::atomic::Ordering::SeqCst), 1);
    kid.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_silent_child_is_given_up_at_the_time_limit() {
    let (stdin, stdout, mut child) = pipes();
    let kid = tokio::spawn(async move {
        assert!(matches!(child.read().await, Some(ToChild::Exec(_))));
        // Says nothing more, and doesn't go.
        std::future::pending::<()>().await;
        drop(child);
    });
    let begun = tokio::time::Instant::now();
    let (f, ..) = talk(stdin, stdout, plan("return 1", 2_000), Default::default()).await;
    assert_eq!(f.message, "Workflow stopped at the plan time limit (2s)");
    assert_eq!(f.failure_reason, "runTimeout");
    // The plan's limit and five seconds for the sandbox itself.
    let waited = begun.elapsed();
    assert!(
        waited >= Duration::from_secs(7) && waited < Duration::from_secs(8),
        "{waited:?}"
    );
    kid.abort();
}

#[tokio::test]
async fn a_call_too_large_or_not_announced_is_refused_without_running() {
    let (stdin, stdout, mut child) = pipes();
    let answered = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let big = "x".repeat(teams_cli::api::knowledge_agent::MAX_CALL_INPUT + 1);
    let kid = tokio::spawn(async move {
        assert!(matches!(child.read().await, Some(ToChild::Exec(_))));
        let batch = FromChild::ToolCallBatch {
            calls: vec![
                call(1, "files.read", big),
                call(2, "mail.send", "{}".into()),
            ],
        };
        child.write(&line(&batch)).await;
        let Some(ToChild::ToolResults { results }) = child.read().await else {
            panic!("no answers");
        };
        let done = FromChild::Result(Finish {
            success: true,
            result: Some("{\"ok\":true}".into()),
            message: String::new(),
            failure_reason: String::new(),
        });
        child.write(&line(&done)).await;
        results
    });
    let (f, calls, budget) = talk(stdin, stdout, plan("return 1", 60_000), answered.clone()).await;
    assert!(f.success, "{f:?}");
    assert_eq!((calls, budget), (0, false));
    assert_eq!(answered.load(std::sync::atomic::Ordering::SeqCst), 0);
    let results = kid.await.unwrap();
    let codes: Vec<(u32, bool, String)> = results
        .iter()
        .map(|r| {
            let e: serde_json::Value =
                serde_json::from_str(r.error_json.as_deref().unwrap()).unwrap();
            (
                r.call_id,
                r.success,
                e["code"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        codes,
        [
            (1, false, "INVALID_INPUT".to_string()),
            (2, false, "TOOL_NOT_ALLOWED".to_string())
        ]
    );
}

/// What a child wrote, line by line, parsed.
fn written(out: &[u8]) -> Vec<FromChild> {
    String::from_utf8_lossy(out)
        .lines()
        .map(|l| serde_json::from_str(l.strip_prefix(PREFIX).unwrap()).unwrap())
        .collect()
}

fn to_child(msg: &ToChild) -> String {
    format!("{PREFIX}{}\n", serde_json::to_string(msg).unwrap())
}

#[test]
fn the_child_runs_its_plan_over_its_pipes() {
    let input = format!(
        "noise before the plan\n{}{}",
        to_child(&ToChild::Exec(plan(
            "var r = await tools.files.read({ id: 7 }); return r + 1;",
            10_000
        ))),
        to_child(&ToChild::ToolResults {
            results: vec![CallResult {
                call_id: 1,
                success: true,
                result_json: Some("41".into()),
                error_json: None,
            }]
        }),
    );
    let (rt, ctx) = new_vm().unwrap();
    let mut out = Vec::new();
    child_session(&rt, &ctx, &mut Cursor::new(input), &mut out).unwrap();
    let lines = written(&out);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let FromChild::ToolCallBatch { calls } = &lines[0] else {
        panic!("{:?}", lines[0]);
    };
    assert_eq!(calls, &[call(1, "files.read", "{\"id\":7}".into())]);
    let FromChild::Result(f) = &lines[1] else {
        panic!("{:?}", lines[1]);
    };
    assert!(f.success, "{f:?}");
    assert_eq!(f.result.as_deref(), Some(r#"{"ok":true,"result":"42"}"#));
}

#[test]
fn the_child_ends_without_a_plan_and_a_second_plan_ends_the_first() {
    let (rt, ctx) = new_vm().unwrap();
    // Answers before any plan: nothing runs, nothing is written.
    let answers = to_child(&ToChild::ToolResults { results: vec![] });
    let mut out = Vec::new();
    let e = child_session(&rt, &ctx, &mut Cursor::new(answers), &mut out).unwrap_err();
    assert_eq!(e, "no plan");
    assert!(out.is_empty());
    assert_eq!(
        child_session(&rt, &ctx, &mut Cursor::new(""), &mut out).unwrap_err(),
        "no plan"
    );

    // A plan where its call's answers should be: the host is gone.
    let p = plan("return await tools.files.read({});", 10_000);
    let input = format!(
        "{}{}",
        to_child(&ToChild::Exec(p.clone())),
        to_child(&ToChild::Exec(p))
    );
    let mut out = Vec::new();
    child_session(&rt, &ctx, &mut Cursor::new(input), &mut out).unwrap();
    let lines = written(&out);
    let FromChild::Result(f) = lines.last().unwrap() else {
        panic!("{lines:?}");
    };
    assert_eq!(f.message, "The sandbox's host went away");
    assert_eq!(f.failure_reason, "sandboxExecution");
}

/// A host with answers ready, one batch per wait, and the calls it got.
struct Scripted {
    answers: std::collections::VecDeque<Vec<CallResult>>,
    calls: Vec<Call>,
}

impl Host for Scripted {
    fn send(&mut self, calls: Vec<Call>) -> bool {
        self.calls.extend(calls);
        true
    }
    fn recv(&mut self) -> Option<Vec<CallResult>> {
        self.answers.pop_front()
    }
}

fn answer(id: u32, json: &str) -> CallResult {
    CallResult {
        call_id: id,
        success: true,
        result_json: Some(json.into()),
        error_json: None,
    }
}

fn vm(code: &str, timeout_ms: u64, host: &mut dyn Host) -> Finish {
    let (rt, ctx) = new_vm().unwrap();
    run_vm(&rt, &ctx, &plan(code, timeout_ms), host)
}

#[test]
fn an_answer_for_no_call_is_skipped_and_one_that_isnt_json_is_refused() {
    let mut host = Scripted {
        answers: [
            // For a call the plan never made.
            vec![answer(99, "\"stray\"")],
            vec![answer(1, "{not json")],
        ]
        .into(),
        calls: Vec::new(),
    };
    let f = vm(
        "try { return await tools.files.read({}); } catch (e) { return 'refused: ' + e.message; }",
        10_000,
        &mut host,
    );
    assert!(f.success, "{f:?}");
    assert_eq!(
        f.result.as_deref(),
        Some(r#"{"ok":true,"result":"refused: The call's result was not valid JSON."}"#)
    );
    assert_eq!(host.calls.len(), 1);
}

#[test]
fn a_call_too_large_is_refused_in_the_vm() {
    let mut host = Scripted {
        answers: Default::default(),
        calls: Vec::new(),
    };
    let max = teams_cli::api::knowledge_agent::MAX_CALL_INPUT;
    let code = format!(
        "try {{ await __hostCall('files.read', 'x'.repeat({})); return 'ran'; }} catch (e) {{ return e.message; }}",
        max + 1
    );
    let f = vm(&code, 10_000, &mut host);
    assert_eq!(
        f.result.as_deref(),
        Some(
            r#"{"ok":true,"result":"The call's input is too large, or too many calls are waiting."}"#
        )
    );
    assert!(host.calls.is_empty(), "nothing left the VM");
}

#[test]
fn a_call_past_the_vms_queue_is_refused() {
    let mut host = Scripted {
        answers: Default::default(),
        calls: Vec::new(),
    };
    // The queue holds MAX_QUEUED calls; the next is refused at once.
    let code = format!(
        "for (var i = 0; i < {MAX_QUEUED}; i++) tools.files.read({{}}); \
         try {{ await tools.files.read({{}}); return 'ran'; }} catch (e) {{ return e.message; }}"
    );
    let f = vm(&code, 10_000, &mut host);
    assert_eq!(
        f.result.as_deref(),
        Some(
            r#"{"ok":true,"result":"The call's input is too large, or too many calls are waiting."}"#
        )
    );
}

#[test]
fn a_plan_past_its_time_names_its_log_first_and_last_lines() {
    let mut host = Scripted {
        answers: Default::default(),
        calls: Vec::new(),
    };
    // Past its first await, so the plan runs as a job.
    let code = "await 0; for (var i = 0; i < 50; i++) log('line ' + i); \
                log('y'.repeat(400)); \
                while (true) {}";
    let f = vm(code, 1_000, &mut host);
    assert_eq!(f.failure_reason, "runTimeout");
    assert!(
        f.message
            .starts_with("Workflow stopped at the plan time limit (1s). Its log: "),
        "{}",
        f.message
    );
    let (_, log) = f.message.split_once(". Its log: ").expect(&f.message);
    let parts: Vec<&str> = log
        .split_once(". Do less per plan")
        .expect(log)
        .0
        .split(" | ")
        .collect();
    // The first three, how many in between, then the last 40.
    assert_eq!(
        &parts[..4],
        ["line 0", "line 1", "line 2", "(8 more lines)"]
    );
    assert_eq!(parts[4], "line 11");
    assert_eq!(parts[parts.len() - 2], "line 49");
    // Each cut at 300 characters.
    assert_eq!(parts[parts.len() - 1], "y".repeat(300));
    assert_eq!(parts.len(), 4 + 40);
}

#[test]
fn a_long_log_is_cut_at_3000_characters_in_the_message() {
    let mut host = Scripted {
        answers: Default::default(),
        calls: Vec::new(),
    };
    // 50 lines of 300: what is kept is far past 3000 characters.
    let code = "await 0; for (var i = 0; i < 50; i++) log(String(i % 10).repeat(300)); \
                while (true) {}";
    let f = vm(code, 1_000, &mut host);
    assert_eq!(f.failure_reason, "runTimeout");
    let (_, log) = f.message.split_once(". Its log: ").expect(&f.message);
    let log = log.split_once(". Do less per plan").expect(log).0;
    assert_eq!(log.chars().count(), 3000 + 3, "{log}");
    assert!(log.ends_with("..."));
    assert!(log.starts_with(&"0".repeat(300)));
}
