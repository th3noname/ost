// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The sandbox Copilot's code-mode plans run in (OneDrive's knowledge
//! agent, TASK-0379; the host side is `teams_cli::api::knowledge_agent`).
//!
//! Teams runs a plan in QuickJS compiled to WebAssembly inside a hidden
//! `sandbox="allow-scripts"` iframe whose CSP forbids every connection
//! (OneDrive chunk 2097). OST runs the same engine (QuickJS, through
//! rquickjs) in a process of its own: `ost-desktop --ka-sandbox`, started
//! with no environment beyond what the loader needs, `/` as its directory
//! and only two pipes. Before it reads a plan the process limits itself
//! (memory, CPU time, no core files, no new files) and installs a seccomp
//! filter: reading its pipe, writing its pipe and stderr, memory without
//! executable pages, futexes, clocks, random bytes and exit. Opening files,
//! sockets, exec, fork and every other system call kill it. Inside, the
//! plan sees plain JavaScript and the globals the host hands it; its only
//! way out is `__hostCall(path, json)`, which leaves as a `toolCallBatch`
//! line and comes back as `toolResults`. The parent treats every line from
//! the child as untrusted: sizes are capped and each call's path must be
//! one the host announced.

use std::future::Future;
use std::io::{BufRead, Read, Write};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// The argument that starts the sandbox process.
pub const CHILD_FLAG: &str = "--ka-sandbox";
/// Each protocol line starts with this (anything else is ignored).
const PREFIX: &str = "OSTKA1 ";
/// The longest protocol line either side accepts.
const MAX_LINE: usize = 64 * 1024 * 1024;
/// The VM's heap and stack, as Teams' `sandbox_init(992 MiB, 1 MiB)`.
const VM_MEMORY: usize = 992 * 1024 * 1024;
const VM_STACK: usize = 1024 * 1024;
/// The largest answer one call hands back (escaped into a protocol line,
/// it stays under MAX_LINE).
const MAX_RESULT_BYTES: usize = 8 * 1024 * 1024;
/// Calls a plan may have waiting at once inside the VM.
const MAX_QUEUED: usize = 1000;

/// A plan for the sandbox.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub code: String,
    /// The `data` variable (JSON).
    pub data_json: String,
    /// `var name = source;` lines before the plan (tools shim, context, …).
    pub globals: Vec<(String, String)>,
    pub timeout_ms: u64,
}

/// One `tools.*` call leaving the VM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Call {
    pub call_id: u32,
    pub tool: String,
    pub args: String,
}

/// A call's answer going back in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CallResult {
    pub call_id: u32,
    pub success: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_json: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_json: Option<String>,
}

/// How the VM finished: the workflow's envelope (`{ok, result|error}`), or
/// the sandbox's own failure.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finish {
    pub success: bool,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub message: String,
    /// Teams' failureReason: workflowCompilation, runTimeout,
    /// sandboxInitialization, sandboxExecution, invalidInput.
    #[serde(default)]
    pub failure_reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ToChild {
    Exec(Plan),
    ToolResults { results: Vec<CallResult> },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum FromChild {
    ToolCallBatch { calls: Vec<Call> },
    Result(Finish),
}

fn fail(message: impl Into<String>, reason: &str) -> Finish {
    Finish {
        success: false,
        result: None,
        message: message.into(),
        failure_reason: reason.into(),
    }
}

fn safe_ident(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_alphabetic() || b[0] == b'_' || b[0] == b'$')
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'$')
}

/// Teams' workflow body (the frame script's `exec`): `data`, the globals,
/// the plan inside an async function, and an envelope that always settles
/// with `{ ok, result | error }`.
fn body(plan: &Plan) -> String {
    let mut globals = String::new();
    for (name, source) in &plan.globals {
        if safe_ident(name) && !source.is_empty() {
            globals.push_str(&format!("var {name}={source};\n"));
        }
    }
    let data = if plan.data_json.trim().is_empty() {
        "[]"
    } else {
        plan.data_json.as_str()
    };
    format!(
        "(async()=>{{\"use strict\";\nvar data={data};\n{globals}try {{\n  var __v = await (async function(){{\n{code}\n}})();\n  var __s;\n  if (__v === null) __s = \"null\";\n  else if (__v === void 0) __s = \"undefined\";\n  else if (typeof __v === \"object\") {{ try {{ __s = JSON.stringify(__v); }} catch(_) {{ __s = String(__v); }} }}\n  else __s = String(__v);\n  return JSON.stringify({{ ok: true, result: __s }});\n}} catch (e) {{\n  var err = (e && typeof e === \"object\")\n    ? {{ code: e.code || \"INTERNAL\", message: e.message || String(e), isExpected: !!e.isExpected,\n        isBadLlmInput: typeof e.isBadLlmInput === \"boolean\" ? e.isBadLlmInput : void 0,\n        qosErrorMessage: e.qosErrorMessage, retriable: !!e.retriable,\n        primitivePath: e.primitivePath, primitiveCallId: e.primitiveCallId,\n        failureOrigin: e.failureOrigin || (e.primitivePath ? \"primitive\" : \"workflow\") }}\n    : {{ code: \"INTERNAL\", message: String(e), isExpected: false, isBadLlmInput: false,\n        qosErrorMessage: \"Code execution failed\", retriable: false, failureOrigin: \"workflow\" }};\n  return JSON.stringify({{ ok: false, error: err }});\n}}\n}})()",
        code = plan.code
    )
}

/// The plan's log() lines (the first 3 and the last 40, each cut at 300
/// characters, as Teams keeps them).
#[derive(Default)]
struct Logs {
    head: Vec<String>,
    tail: std::collections::VecDeque<String>,
    count: usize,
}

impl Logs {
    fn push(&mut self, line: &str) {
        let t: String = line.chars().take(300).collect();
        self.count += 1;
        if self.head.len() < 3 {
            self.head.push(t);
        } else {
            self.tail.push_back(t);
            if self.tail.len() > 40 {
                self.tail.pop_front();
            }
        }
    }
    fn describe(&self) -> String {
        if self.count == 0 {
            return String::new();
        }
        let omitted = self.count - self.head.len() - self.tail.len();
        let mut lines: Vec<String> = self.head.clone();
        if omitted > 0 {
            lines.push(format!("({omitted} more lines)"));
        }
        lines.extend(self.tail.iter().cloned());
        let mut s = lines.join(" | ");
        if s.len() > 3000 {
            s = s.chars().take(3000).collect::<String>() + "...";
        }
        format!(". Its log: {s}")
    }
}

/// The VM's side of the host: calls go out as they are made, answers come
/// back as each call finishes (so a fast call isn't held behind a slow one).
pub trait Host {
    /// Hand new calls to the host (false: it went away).
    fn send(&mut self, calls: Vec<Call>) -> bool;
    /// Wait for the next answers (None: the host went away).
    fn recv(&mut self) -> Option<Vec<CallResult>>;
}

/// Run a plan in this process's VM.
pub fn run_vm(
    rt: &rquickjs::Runtime,
    ctx: &rquickjs::Context,
    plan: &Plan,
    host: &mut dyn Host,
) -> Finish {
    use rquickjs::{CatchResultExt, Promise, promise::PromiseState};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    if plan.code.trim().is_empty() {
        return fail("Code must be a non-empty string", "invalidInput");
    }
    let timeout = Duration::from_millis(plan.timeout_ms.max(1));
    let started = Instant::now();
    let deadline = started + timeout;
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    let timed_out = || Instant::now() >= deadline;
    let limit_text = format!("the plan time limit ({}s)", timeout.as_secs());

    ctx.with(|ctx| {
        // (Every promise function the plan left waiting is dropped before
        // the VM is: QuickJS frees a runtime only with no objects left.)
        let pending: Pending = Rc::new(RefCell::new(HashMap::new()));
        let queue: Rc<RefCell<Vec<Call>>> = Rc::new(RefCell::new(Vec::new()));
        let logs: Rc<RefCell<Logs>> = Rc::new(RefCell::new(Logs::default()));
        let finish = (|| -> Finish {
        let host_call = host_call_fn(&ctx, pending.clone(), queue.clone(), logs.clone());
        let Ok(host_call) = host_call else {
            return fail("The sandbox could not start", "sandboxInitialization");
        };
        let log_fn = "(function(){ return function(message){ return __hostCall(\"__log\", JSON.stringify({ message: String(message).slice(0, 300), length: String(message).length })); }; })()";
        if ctx.globals().set("__hostCall", host_call).is_err() || ctx.eval::<(), _>(format!("var log={log_fn};")).is_err() {
            return fail("The sandbox could not start", "sandboxInitialization");
        }

        let mut opts = rquickjs::context::EvalOptions::default();
        opts.global = true;
        opts.strict = false;
        opts.backtrace_barrier = true;
        opts.filename = Some("<sandbox>".into());
        let promise: Promise = match ctx.eval_with_options(body(plan), opts).catch(&ctx) {
            Ok(p) => p,
            Err(e) => {
                if timed_out() {
                    return fail(format!("Workflow stopped at {limit_text} while computing"), "runTimeout");
                }
                let why = match e {
                    rquickjs::CaughtError::Exception(e) => e.message().unwrap_or_default(),
                    other => other.to_string(),
                };
                return fail(why, "workflowCompilation");
            }
        };
        loop {
            // Every queued job, as Teams' runner awaits them. A job that
            // throws stops the drain (rquickjs keeps its exception in the
            // runtime) and the next drain goes on with the rest; a plan
            // past its time limit throws from the interrupt handler.
            while ctx.drain_jobs().is_err() {
                if timed_out() {
                    break;
                }
            }
            if timed_out() {
                return fail(
                    format!(
                        "Workflow stopped at {limit_text}{}. Do less per plan: narrow the data on the server first (search or filter, then read only the matching files), and avoid scanning large file contents in code.",
                        logs.borrow().describe()
                    ),
                    "runTimeout",
                );
            }
            match promise.state() {
                PromiseState::Resolved => {
                    return match promise.result::<String>() {
                        Some(Ok(s)) => Finish { success: true, result: Some(s), message: String::new(), failure_reason: String::new() },
                        _ => fail("Workflow produced no parseable result", "sandboxExecution"),
                    };
                }
                PromiseState::Rejected => {
                    let why = match promise.result::<rquickjs::Value>().map(|r| r.catch(&ctx)) {
                        Some(Err(rquickjs::CaughtError::Exception(e))) => e.message().unwrap_or_default(),
                        Some(Err(other)) => other.to_string(),
                        _ => String::new(),
                    };
                    return fail(format!("Workflow failed: {why}"), "sandboxExecution");
                }
                PromiseState::Pending => {}
            }
            let calls: Vec<Call> = std::mem::take(&mut *queue.borrow_mut());
            if !calls.is_empty() && !host.send(calls) {
                return fail("The sandbox's host went away", "sandboxExecution");
            }
            if pending.borrow().is_empty() {
                return fail("Workflow stalled: awaiting with no outstanding tool calls.", "sandboxExecution");
            }
            let Some(results) = host.recv() else {
                return fail("The sandbox's host went away", "sandboxExecution");
            };
            for r in results {
                let Some((resolve, reject)) = pending.borrow_mut().remove(&r.call_id) else {
                    continue;
                };
                let text = if r.success { r.result_json.unwrap_or_else(|| "null".into()) } else { r.error_json.unwrap_or_else(|| "{}".into()) };
                let value = match ctx.json_parse(text) {
                    Ok(v) => v,
                    Err(_) => {
                        let _ = ctx.catch();
                        let e = rquickjs::Exception::from_message(ctx.clone(), "The call's result was not valid JSON.");
                        let _ = e.map(|e| reject.call::<_, ()>((e,)));
                        continue;
                    }
                };
                let _ = if r.success { resolve.call::<_, ()>((value,)) } else { reject.call::<_, ()>((value,)) };
            }
        }
        })();
        pending.borrow_mut().clear();
        queue.borrow_mut().clear();
        finish
    })
}

type Pending<'js> = std::rc::Rc<
    std::cell::RefCell<
        std::collections::HashMap<u32, (rquickjs::Function<'js>, rquickjs::Function<'js>)>,
    >,
>;

/// `__hostCall(path, json)`: a promise per call, queued for the host
/// (`__log` is kept here, as Teams' frame answers log() itself).
fn host_call_fn<'js>(
    ctx: &rquickjs::Ctx<'js>,
    pending: Pending<'js>,
    queue: std::rc::Rc<std::cell::RefCell<Vec<Call>>>,
    logs: std::rc::Rc<std::cell::RefCell<Logs>>,
) -> rquickjs::Result<rquickjs::Function<'js>> {
    let next = std::cell::Cell::new(0u32);
    rquickjs::Function::new(
        ctx.clone(),
        move |ctx: rquickjs::Ctx<'js>,
              path: String,
              args: String|
              -> rquickjs::Result<rquickjs::Promise<'js>> {
            let (promise, resolve, reject) = ctx.promise()?;
            if path == "__log" {
                let m = serde_json::from_str::<serde_json::Value>(&args)
                    .ok()
                    .and_then(|v| v["message"].as_str().map(str::to_string))
                    .unwrap_or_default();
                logs.borrow_mut().push(&m);
                resolve.call::<_, ()>((rquickjs::Value::new_null(ctx.clone()),))?;
                return Ok(promise);
            }
            if args.len() > teams_cli::api::knowledge_agent::MAX_CALL_INPUT
                || queue.borrow().len() >= MAX_QUEUED
            {
                let e = rquickjs::Exception::from_message(
                    ctx.clone(),
                    "The call's input is too large, or too many calls are waiting.",
                )?;
                reject.call::<_, ()>((e,))?;
                return Ok(promise);
            }
            let id = next.get() + 1;
            next.set(id);
            queue.borrow_mut().push(Call {
                call_id: id,
                tool: path,
                args,
            });
            pending.borrow_mut().insert(id, (resolve, reject));
            Ok(promise)
        },
    )
}

/// A fresh VM with Teams' limits.
pub fn new_vm() -> Option<(rquickjs::Runtime, rquickjs::Context)> {
    let rt = rquickjs::Runtime::new().ok()?;
    rt.set_memory_limit(VM_MEMORY);
    rt.set_max_stack_size(VM_STACK);
    let ctx = rquickjs::Context::full(&rt).ok()?;
    Some((rt, ctx))
}

// ---------------------------------------------------------------- child

/// The sandbox process: harden, run one plan, exit.
pub fn child_main() -> ! {
    let code = i32::from(child_run().is_err()) * 3;
    // No atexit handlers, no flushing beyond what was written.
    // SAFETY: _exit only ends the process; nothing after it runs, so no
    // Rust value is left half-used.
    unsafe { libc::_exit(code) }
}

fn write_line(out: &mut impl Write, msg: &FromChild) -> std::io::Result<()> {
    let text = serde_json::to_string(msg).map_err(std::io::Error::other)?;
    out.write_all(PREFIX.as_bytes())?;
    out.write_all(text.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}

fn read_line(input: &mut impl BufRead) -> Option<ToChild> {
    loop {
        let mut buf = Vec::new();
        let n = input
            .by_ref()
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut buf)
            .ok()?;
        if n == 0 || buf.len() > MAX_LINE {
            return None;
        }
        let line = String::from_utf8(buf).ok()?;
        if let Some(rest) = line.trim_end().strip_prefix(PREFIX) {
            return serde_json::from_str(rest).ok();
        }
    }
}

fn child_run() -> Result<(), String> {
    // The VM and the stdio buffers exist before the filter goes on.
    let (rt, ctx) = new_vm().ok_or("vm")?;
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    drop(std::io::stdout().lock());
    harden()?;
    child_session(&rt, &ctx, &mut input, &mut std::io::stdout())
}

/// The hardened child's one plan: read it from `input`, run it with its
/// calls going out on `out` and their answers coming back on `input`, then
/// its result on `out`.
fn child_session(
    rt: &rquickjs::Runtime,
    ctx: &rquickjs::Context,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    let Some(ToChild::Exec(plan)) = read_line(input) else {
        return Err("no plan".into());
    };
    struct Pipes<'a, R: BufRead, W: Write>(&'a mut R, &'a mut W);
    impl<R: BufRead, W: Write> Host for Pipes<'_, R, W> {
        fn send(&mut self, calls: Vec<Call>) -> bool {
            write_line(self.1, &FromChild::ToolCallBatch { calls }).is_ok()
        }
        fn recv(&mut self) -> Option<Vec<CallResult>> {
            match read_line(self.0)? {
                ToChild::ToolResults { results } => Some(results),
                ToChild::Exec(_) => None,
            }
        }
    }
    let finish = run_vm(rt, ctx, &plan, &mut Pipes(input, out));
    write_line(out, &FromChild::Result(finish)).map_err(|e| e.to_string())
}

unsafe extern "C" {
    fn tzset();
}

/// Limits, closed descriptors, the cached time zone, seeded hash keys, then
/// the seccomp filter.
fn harden() -> Result<(), String> {
    // Seed run_vm's HashMap keys before lockdown: glibc's first getrandom uses rt_sigprocmask.
    let _ = std::hash::RandomState::new();
    confine();
    let prog = filter().map_err(|e| e.to_string())?;
    seccompiler::apply_filter_all_threads(&prog).map_err(|e| e.to_string())
}

/// The process's limits: no core files and no file writes, 330 s of CPU
/// (the kernel kills it past 340), 1.5 GiB of data (the VM itself stops
/// at 992 MiB), and no descriptors but stdin, stdout and stderr.
fn confine() {
    let limit = |res, soft: u64, hard: u64| {
        let r = libc::rlimit {
            rlim_cur: soft,
            rlim_max: hard,
        };
        // SAFETY: setrlimit reads the struct only.
        unsafe { libc::setrlimit(res, &r) }
    };
    limit(libc::RLIMIT_CORE, 0, 0);
    limit(libc::RLIMIT_FSIZE, 0, 0);
    limit(libc::RLIMIT_CPU, 330, 340);
    limit(libc::RLIMIT_DATA, 1536 << 20, 1536 << 20);
    // Load the time zone now, while a file can still be opened (below, only
    // stdin, stdout and stderr stay, and RLIMIT_NOFILE leaves no room for
    // /etc/localtime): Date's local time reads it once, and the filter
    // forbids opening files later.
    // SAFETY: tzset and time take no pointers we own beyond a null; tm is
    // plain data (all-zero is a valid value) that localtime_r fills from
    // the live `now`. glibc takes its time-zone lock in tzset and
    // localtime_r, so another thread racing them is not a data race.
    unsafe {
        tzset();
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
    }
    // Nothing but stdin, stdout and stderr stays open.
    // SAFETY: close_range takes three integers and touches no memory. The
    // descriptors it closes belong to nothing in this process: the child
    // runs confine() first thing in main (or in the test constructor),
    // before any Rust value opens one; only stdin, stdout and stderr stay.
    if unsafe { libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) } != 0 {
        for fd in 3..4096 {
            // SAFETY: as above, on kernels without close_range.
            unsafe { libc::close(fd) };
        }
    }
    limit(libc::RLIMIT_NOFILE, 3, 3);
}

/// The seccomp program: an allow list; anything else kills the process.
pub fn filter() -> Result<seccompiler::BpfProgram, seccompiler::BackendError> {
    use seccompiler::{
        SeccompAction, SeccompCmpArgLen as Len, SeccompCmpOp as Op, SeccompCondition as Cond,
        SeccompFilter, SeccompRule, TargetArch,
    };
    use std::collections::BTreeMap;
    let on = |arg: u8, op: Op, v: u64| Cond::new(arg, Len::Dword, op, v);
    let fd_is = |fd: u64| SeccompRule::new(vec![on(0, Op::Eq, fd)?]);
    let no_exec =
        |arg: u8| SeccompRule::new(vec![on(arg, Op::MaskedEq(libc::PROT_EXEC as u64), 0)?]);
    let mut rules: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
    rules.insert(libc::SYS_read, vec![fd_is(0)?]);
    rules.insert(libc::SYS_write, vec![fd_is(1)?, fd_is(2)?]);
    rules.insert(libc::SYS_mmap, vec![no_exec(2)?]);
    rules.insert(libc::SYS_mprotect, vec![no_exec(2)?]);
    for nr in [
        libc::SYS_brk,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_gettimeofday,
        libc::SYS_getrandom,
        libc::SYS_sched_yield,
        libc::SYS_rt_sigreturn,
        libc::SYS_sigaltstack,
        libc::SYS_restart_syscall,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ] {
        rules.insert(nr, vec![]);
    }
    #[cfg(target_arch = "x86_64")]
    let arch = TargetArch::x86_64;
    #[cfg(target_arch = "aarch64")]
    let arch = TargetArch::aarch64;
    SeccompFilter::new(
        rules,
        SeccompAction::KillProcess,
        SeccompAction::Allow,
        arch,
    )?
    .try_into()
}

// ---------------------------------------------------------------- parent

/// How a plan's run ended, seen from the host.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub finish: Finish,
    pub tool_calls: usize,
    pub budget_spent: bool,
    pub exec_ms: i64,
}

/// Limits the host enforces on a run.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub max_calls: usize,
    pub parallel: usize,
    pub call_timeout: Duration,
}

/// The production sandbox process.
pub fn command() -> std::io::Result<tokio::process::Command> {
    let mut c = command_for(std::env::current_exe()?);
    c.arg(CHILD_FLAG);
    Ok(c)
}

/// The sandbox's environment: none of OST's (no tokens, no settings
/// paths), `/` as its directory.
fn command_for(exe: std::path::PathBuf) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(exe);
    c.env_clear().current_dir("/");
    // The loader's path (AppImage) and the time zone, nothing else.
    for k in ["LD_LIBRARY_PATH", "TZ"] {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    c
}

fn error_json(code: &str, message: &str, path: &str) -> String {
    serde_json::json!({ "code": code, "message": message, "isExpected": true, "isBadLlmInput": true, "retriable": false, "primitivePath": path, "failureOrigin": "primitive" }).to_string()
}

/// How the messages for a sandbox that went away by itself start.
const STOPPED: &str = "The sandbox stopped";

/// How a sandbox process ended, for its failure message.
fn exit_text(status: std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    if let Some(code) = status.code() {
        return format!("exit code {code}");
    }
    match status.signal() {
        Some(libc::SIGSYS) => "killed by SIGSYS: a system call the sandbox forbids".into(),
        Some(libc::SIGXCPU) => "killed by SIGXCPU: its CPU time limit".into(),
        Some(libc::SIGSEGV) => "killed by SIGSEGV".into(),
        Some(libc::SIGABRT) => "killed by SIGABRT".into(),
        Some(libc::SIGKILL) => "killed by SIGKILL".into(),
        Some(s) => format!("killed by signal {s}"),
        None => status.to_string(),
    }
}

/// Run `plan` in a sandbox process started from `cmd`: calls whose path
/// `allowed` accepts go to `call` (at most `bounds.parallel` at once).
pub async fn run<F, Fut>(
    mut cmd: tokio::process::Command,
    plan: Plan,
    bounds: Bounds,
    allowed: impl Fn(&str) -> bool,
    call: F,
) -> Run
where
    F: Fn(Call) -> Fut,
    Fut: Future<Output = CallResult>,
{
    let started = Instant::now();
    let tool_calls = 0usize;
    let budget_spent = false;
    let mut child = match cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return Run {
                finish: fail(
                    format!("The sandbox could not start: {e}"),
                    "sandboxInitialization",
                ),
                tool_calls,
                budget_spent,
                exec_ms: 0,
            };
        }
    };
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Run {
            finish: fail("The sandbox could not start", "sandboxInitialization"),
            tool_calls,
            budget_spent,
            exec_ms: 0,
        };
    };
    let (mut finish, tool_calls, budget_spent) =
        converse(stdin, stdout, plan, bounds, allowed, call).await;
    // A child that went away by itself: say how it ended (a crash, the
    // filter, a limit), once it has (it closed its pipe, so it's going).
    if finish.message.starts_with(STOPPED)
        && let Ok(Ok(status)) = tokio::time::timeout(Duration::from_secs(1), child.wait()).await
    {
        finish.message = format!("{} ({})", finish.message, exit_text(status));
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
    Run {
        finish,
        tool_calls,
        budget_spent,
        exec_ms: started.elapsed().as_millis() as i64,
    }
}

/// The talk with a started sandbox over its pipes (`stdin`, `stdout`):
/// the plan out, its calls checked and run, their answers back, until its
/// result, a refusal or the time limit. With how many calls ran and
/// whether the budget ran out.
async fn converse<F, Fut>(
    mut stdin: impl tokio::io::AsyncWrite + Unpin,
    stdout: impl tokio::io::AsyncRead + Unpin + Send + 'static,
    plan: Plan,
    bounds: Bounds,
    allowed: impl Fn(&str) -> bool,
    call: F,
) -> (Finish, usize, bool)
where
    F: Fn(Call) -> Fut,
    Fut: Future<Output = CallResult>,
{
    use futures::StreamExt;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

    let mut tool_calls = 0usize;
    let mut budget_spent = false;
    let total = Duration::from_millis(plan.timeout_ms) + Duration::from_secs(5);
    let limit_secs = plan.timeout_ms / 1000;
    // Lines from the child, read in a task of their own (a read can't be
    // dropped halfway), each already checked for size and the prefix.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Result<FromChild, Finish>>(8);
    let reader = tokio::spawn(async move {
        let mut reader = BufReader::new(stdout);
        let mut noise = 0;
        loop {
            let mut buf = Vec::new();
            let n = (&mut reader)
                .take(MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut buf)
                .await
                .unwrap_or(0);
            let msg = if n == 0 {
                Err(fail(format!("{STOPPED} unexpectedly"), "sandboxExecution"))
            } else if buf.len() > MAX_LINE {
                Err(fail(
                    "The sandbox sent too much at once",
                    "sandboxExecution",
                ))
            } else {
                let line = String::from_utf8_lossy(&buf);
                let line = line.trim_end();
                // (Anywhere in the line: a test harness may print before it.)
                match line.find(PREFIX).map(|i| &line[i + PREFIX.len()..]) {
                    Some(rest) => serde_json::from_str::<FromChild>(rest).map_err(|_| {
                        fail("The sandbox sent an unreadable message", "sandboxExecution")
                    }),
                    None => {
                        noise += 1;
                        if noise <= 64 {
                            continue;
                        }
                        Err(fail(
                            "The sandbox sent unexpected output",
                            "sandboxExecution",
                        ))
                    }
                }
            };
            let end = msg.is_err() || matches!(msg, Ok(FromChild::Result(_)));
            if tx.send(msg).await.is_err() || end {
                return;
            }
        }
    });
    let send = |msg: ToChild| {
        format!(
            "{PREFIX}{}\n",
            serde_json::to_string(&msg).unwrap_or_default()
        )
    };
    let refused = |c: &Call, code: &str, message: String| CallResult {
        call_id: c.call_id,
        success: false,
        result_json: None,
        error_json: Some(error_json(
            code,
            &message,
            &c.tool.chars().take(64).collect::<String>(),
        )),
    };
    // A call that ran: its answer, or a timeout, and never more than the
    // child takes in one line (an answer past the cap is a size error).
    let start = |c: Call| {
        let (id, tool) = (c.call_id, c.tool.clone());
        let fut = call(c);
        async move {
            let r = match tokio::time::timeout(bounds.call_timeout, fut).await {
                Ok(r) => CallResult { call_id: id, ..r },
                Err(_) => CallResult {
                    call_id: id,
                    success: false,
                    result_json: None,
                    error_json: Some(error_json("TIMEOUT", "The call took too long.", &tool)),
                },
            };
            let size = r.result_json.as_ref().map_or(0, String::len)
                + r.error_json.as_ref().map_or(0, String::len);
            if size > MAX_RESULT_BYTES {
                return CallResult {
                    call_id: id,
                    success: false,
                    result_json: None,
                    error_json: Some(error_json(
                        "OUTPUT_TOO_LARGE",
                        &format!(
                            "The result ({} MB) is too large to load into the workflow. Request fewer or smaller items per call (for files.read, fewer files).",
                            size >> 20
                        ),
                        &tool,
                    )),
                };
            }
            r
        }
    };

    let work = async {
        stdin
            .write_all(send(ToChild::Exec(plan)).as_bytes())
            .await
            .map_err(|_| {
                fail(
                    format!("{STOPPED} before the plan ran"),
                    "sandboxInitialization",
                )
            })?;
        let mut waiting: std::collections::VecDeque<Call> = std::collections::VecDeque::new();
        let mut running = futures::stream::FuturesUnordered::new();
        loop {
            while running.len() < bounds.parallel.max(1) {
                let Some(c) = waiting.pop_front() else { break };
                running.push(start(c));
            }
            // Answers go back one by one as calls finish, in that order.
            let reply = tokio::select! {
                msg = rx.recv() => match msg {
                    None => return Err(fail(format!("{STOPPED} unexpectedly"), "sandboxExecution")),
                    Some(Err(f)) => return Err(f),
                    Some(Ok(FromChild::Result(f))) => return Ok(f),
                    Some(Ok(FromChild::ToolCallBatch { calls })) => {
                        let mut now = Vec::new();
                        for c in calls {
                            if !allowed(&c.tool) {
                                now.push(refused(&c, "TOOL_NOT_ALLOWED", format!("Tool not available: {}", c.tool.chars().take(64).collect::<String>())));
                            } else if c.args.len() > teams_cli::api::knowledge_agent::MAX_CALL_INPUT {
                                now.push(refused(&c, "INVALID_INPUT", "The call's input is too large.".into()));
                            } else if tool_calls >= bounds.max_calls {
                                budget_spent = true;
                                now.push(refused(&c, "FUEL_EXHAUSTED", format!("Tool-call budget exhausted: this run already made {0} of {0} allowed tool calls. STOP CALLING TOOLS NOW and return what you have; batch reads instead of calling per item.", bounds.max_calls)));
                            } else {
                                tool_calls += 1;
                                waiting.push_back(c);
                            }
                        }
                        now
                    }
                },
                Some(r) = running.next(), if !running.is_empty() => vec![r],
            };
            if !reply.is_empty() {
                stdin
                    .write_all(send(ToChild::ToolResults { results: reply }).as_bytes())
                    .await
                    .map_err(|_| fail(format!("{STOPPED} unexpectedly"), "sandboxExecution"))?;
            }
        }
    };
    let finish = match tokio::time::timeout(total, work).await {
        Ok(Ok(f)) => f,
        Ok(Err(f)) => f,
        Err(_) => fail(
            format!("Workflow stopped at the plan time limit ({limit_secs}s)"),
            "runTimeout",
        ),
    };
    reader.abort();
    (finish, tool_calls, budget_spent)
}

/// The run as the knowledge agent's result takes it.
pub fn plan_end(f: &Finish) -> teams_cli::api::knowledge_agent::PlanEnd {
    use teams_cli::api::knowledge_agent::PlanEnd;
    if !f.success {
        let code = match f.failure_reason.as_str() {
            "workflowCompilation" | "invalidInput" => "INVALID_INPUT",
            "runTimeout" => "TIMEOUT",
            _ => "INTERNAL",
        };
        let hint = if f.failure_reason == "workflowCompilation" {
            " HINT: your workflow must be plain JavaScript (ES2020), NOT TypeScript. Remove all type syntax."
        } else {
            ""
        };
        return PlanEnd::Failed {
            code: code.into(),
            message: format!("{}{hint}", f.message),
            retriable: code == "TIMEOUT",
        };
    }
    let env: serde_json::Value = f
        .result
        .as_deref()
        .and_then(|r| serde_json::from_str(r).ok())
        .unwrap_or_default();
    if env["ok"].as_bool() == Some(true) {
        return PlanEnd::Returned(env["result"].as_str().unwrap_or("undefined").to_string());
    }
    let e = &env["error"];
    PlanEnd::Failed {
        code: e["code"].as_str().unwrap_or("INTERNAL").to_string(),
        message: e["message"]
            .as_str()
            .unwrap_or("Workflow error")
            .to_string(),
        retriable: e["retriable"].as_bool().unwrap_or(false),
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    fn plan(code: &str) -> Plan {
        Plan {
            code: code.into(),
            data_json: "[]".into(),
            globals: vec![],
            timeout_ms: 5_000,
        }
    }

    /// Run in this process's VM with a host that answers `tools.echo`.
    /// A host in this process: it answers one call at a time, the newest
    /// first (so completion order differs from call order); `echo` gives
    /// back its input, `slow`/`fast` their names, anything else an error.
    struct TestHost(std::collections::VecDeque<Call>);
    impl Host for TestHost {
        fn send(&mut self, calls: Vec<Call>) -> bool {
            self.0.extend(calls);
            true
        }
        fn recv(&mut self) -> Option<Vec<CallResult>> {
            let c = self.0.pop_back()?;
            let ok = |j: String| CallResult {
                call_id: c.call_id,
                success: true,
                result_json: Some(j),
                error_json: None,
            };
            Some(vec![match c.tool.as_str() {
                "echo" => ok(c.args.clone()),
                "slow" | "fast" => ok(format!("\"{}\"", c.tool)),
                _ => CallResult {
                    call_id: c.call_id,
                    success: false,
                    result_json: None,
                    error_json: Some(r#"{"code":"TOOL_NOT_ALLOWED","message":"no"}"#.into()),
                },
            }])
        }
    }

    /// Run in this process's VM.
    fn vm(p: &Plan) -> Finish {
        let (rt, ctx) = new_vm().unwrap();
        run_vm(&rt, &ctx, p, &mut TestHost(Default::default()))
    }

    #[test]
    fn answers_settle_as_they_finish() {
        // The fast call's answer comes first, so it wins the race.
        let mut p = plan("return await Promise.race([tools.slow({}), tools.fast({})]);");
        p.globals = vec![(
            "tools".into(),
            teams_cli::api::knowledge_agent::tools_shim(&["slow", "fast"]),
        )];
        assert_eq!(returned(&vm(&p)), "fast");
    }

    fn returned(f: &Finish) -> String {
        match plan_end(f) {
            teams_cli::api::knowledge_agent::PlanEnd::Returned(s) => s,
            other => panic!("not returned: {other:?} {f:?}"),
        }
    }

    fn failed(f: &Finish) -> (String, String) {
        match plan_end(f) {
            teams_cli::api::knowledge_agent::PlanEnd::Failed { code, message, .. } => {
                (code, message)
            }
            other => panic!("not failed: {other:?}"),
        }
    }

    #[test]
    fn plans_return_and_call_tools() {
        assert_eq!(returned(&vm(&plan("return 1 + 2;"))), "3");
        assert_eq!(
            returned(&vm(&plan("return { a: [1, 'x'] };"))),
            r#"{"a":[1,"x"]}"#
        );
        let mut p = plan(
            "const r = await Promise.all([tools.echo({ n: 1 }), tools.echo({ n: 2 })]); log('done'); return r.map(x => x.n);",
        );
        p.globals = vec![(
            "tools".into(),
            teams_cli::api::knowledge_agent::tools_shim(&["echo"]),
        )];
        assert_eq!(returned(&vm(&p)), "[1,2]");
        let mut p = plan("return data.length + context.k;");
        p.data_json = "[1,2,3]".into();
        p.globals = vec![("context".into(), r#"{"k":10}"#.into())];
        assert_eq!(returned(&vm(&p)), "13");
    }

    #[test]
    fn errors_reach_the_plan() {
        let mut p = plan("try { await tools.nope({}); } catch (e) { return e.code; }");
        p.globals = vec![(
            "tools".into(),
            teams_cli::api::knowledge_agent::tools_shim(&["nope"]),
        )];
        assert_eq!(returned(&vm(&p)), "TOOL_NOT_ALLOWED");
        let (code, msg) = failed(&vm(&plan(
            "throw Object.assign(new Error('bad'), { code: 'INVALID_INPUT' });",
        )));
        assert_eq!((code.as_str(), msg.as_str()), ("INVALID_INPUT", "bad"));
        let (code, msg) = failed(&vm(&plan("let x: string = 1; return x;")));
        assert_eq!(code, "INVALID_INPUT");
        assert!(msg.contains("NOT TypeScript"), "{msg}");
        assert_eq!(
            failed(&vm(&plan("await new Promise(() => {}); return 1;"))).1,
            "Workflow stalled: awaiting with no outstanding tool calls."
        );
    }

    #[test]
    fn no_way_out_of_the_vm() {
        // No network, files, modules or host objects exist in the VM.
        let probe = "return [typeof fetch, typeof XMLHttpRequest, typeof require, typeof process, typeof std, typeof os, typeof Deno, typeof WebAssembly, typeof importScripts, typeof window, typeof document, typeof console].join(',');";
        assert_eq!(
            returned(&vm(&plan(probe))),
            "undefined,undefined,undefined,undefined,undefined,undefined,undefined,undefined,undefined,undefined,undefined,undefined"
        );
        let r = returned(&vm(&plan(
            "try { await import('std'); return 'loaded'; } catch (e) { return 'blocked'; }",
        )));
        assert_eq!(r, "blocked");
        let r = returned(&vm(&plan(
            "try { return typeof (new Function('return this'))().fetch; } catch (e) { return 'blocked'; }",
        )));
        assert_eq!(r, "undefined");
    }

    #[test]
    fn limits_hold() {
        let mut p = plan("while (true) {}");
        p.timeout_ms = 300;
        let t = Instant::now();
        let f = vm(&p);
        assert_eq!(f.failure_reason, "runTimeout");
        assert!(t.elapsed() < Duration::from_secs(5));
        // A runaway regex is stopped by the same deadline.
        let mut p = plan("return /(a+)+$/.test('a'.repeat(40) + 'b');");
        p.timeout_ms = 300;
        assert_eq!(vm(&p).failure_reason, "runTimeout");
        // Memory past the VM's limit fails the plan instead of the process.
        let f = vm(&plan(
            "const a = []; for (;;) a.push('x'.repeat(1 << 20) + a.length); return 1;",
        ));
        assert!(
            !f.success || failed(&f).1.to_lowercase().contains("memory"),
            "{f:?}"
        );
        let (_, msg) = failed(&vm(&plan("function f() { return f() + 1; } return f();")));
        assert!(msg.to_lowercase().contains("stack"), "{msg}");
    }

    #[test]
    fn filter_builds() {
        assert!(!filter().unwrap().is_empty());
    }

    // The process tests run this test binary again as the sandbox.
    const CHILD_ENV: &str = "OST_KA_SANDBOX_TEST";

    // The child takes over in a constructor, before libtest's main runs,
    // so it hardens the way `ost-desktop --ka-sandbox` does: on the
    // process's only thread, before anything else starts. (Run as a libtest
    // test, it hardened on a worker thread while libtest's main thread could
    // still be finishing pthread_create; TSYNC put the filter on that thread
    // too, and the rt_sigprocmask pthread_create ends with killed the whole
    // child with SIGSYS whenever a loaded machine held the main thread back
    // that long, TASK-0419.)
    // SAFETY (link_section): .init_array holds pointers to `extern "C"
    // fn()` constructors, which is this static's type; the loader calls it
    // once, before main, on the only thread.
    #[used]
    #[unsafe(link_section = ".init_array")]
    static SANDBOX_CHILD: extern "C" fn() = sandbox_child_main;

    /// A child run that got past the constructor: nothing to do (the
    /// parent then sees no report and fails).
    #[test]
    fn sandbox_child() {}

    extern "C" fn sandbox_child_main() {
        match std::env::var(CHILD_ENV).as_deref() {
            Ok("run") => child_main(),
            Ok("env") => {
                // What the sandbox inherits: its environment and descriptors,
                // after its own limits.
                confine();
                let vars: Vec<String> = std::env::vars_os()
                    .map(|(k, _)| k.to_string_lossy().into_owned())
                    .collect();
                let open: Vec<i32> = (3..1024)
                    // SAFETY: F_GETFD only reads a descriptor's flags.
                    .filter(|fd| unsafe { libc::fcntl(*fd, libc::F_GETFD) } != -1)
                    .collect();
                let lim = |r| {
                    let mut l = libc::rlimit {
                        rlim_cur: 0,
                        rlim_max: 0,
                    };
                    // SAFETY: getrlimit fills the live local struct.
                    unsafe { libc::getrlimit(r, &mut l) };
                    l.rlim_max
                };
                let report = serde_json::json!({ "vars": vars, "fds": open, "cpu": lim(libc::RLIMIT_CPU), "data": lim(libc::RLIMIT_DATA), "core": lim(libc::RLIMIT_CORE), "fsize": lim(libc::RLIMIT_FSIZE), "cwd": std::env::current_dir().ok() });
                let _ = writeln!(std::io::stdout(), "{PREFIX}{report}");
                // SAFETY: as in child_main.
                unsafe { libc::_exit(0) }
            }
            Ok("hang") => loop {
                // A child that never answers: the parent's clock must end it.
                std::thread::sleep(Duration::from_secs(60));
            },
            Ok(probe) => {
                // Harden, then try what the filter forbids.
                let _ = new_vm();
                if probe == "wait" {
                    // A second thread for TSYNC to cover, started and parked
                    // (only futexes from here on) before the filter goes on.
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(());
                        loop {
                            std::thread::park();
                        }
                    });
                    let _ = rx.recv();
                }
                harden().unwrap();
                let survived = match probe {
                    // SAFETY: socket takes integers only (the descriptor
                    // is left open; the process exits next).
                    "socket" => (unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) }) >= 0,
                    "open" => std::fs::File::open("/etc/hostname").is_ok(),
                    "exec" => std::process::Command::new("/bin/true").status().is_ok(),
                    // A 32-bit (int 0x80) getpid: another arch in the
                    // filter's arch check.
                    #[cfg(target_arch = "x86_64")]
                    "i386" => {
                        let r: i64;
                        // SAFETY: int 0x80 with eax 20 is the 32-bit getpid,
                        // which takes no arguments and touches no memory;
                        // rax is the only register it changes.
                        unsafe {
                            std::arch::asm!("int 0x80", inlateout("rax") 20i64 => r, options(nostack))
                        };
                        r >= 0
                    }
                    // An x32 getpid: x86_64's arch with bit 30 set in the number.
                    #[cfg(target_arch = "x86_64")]
                    // SAFETY: getpid takes no arguments.
                    "x32" => (unsafe { libc::syscall(0x4000_0000 | libc::SYS_getpid) }) >= 0,
                    // Takes its plan, then opens a socket mid-run.
                    "forbidden" => {
                        let mut line = String::new();
                        let _ = std::io::stdin().read_line(&mut line);
                        // SAFETY: as for "socket".
                        (unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) }) >= 0
                    }
                    // Hardened and waiting, for the parent to look at it.
                    "wait" => {
                        let mut b = [0u8; 1];
                        let _ = std::io::stdin().read(&mut b);
                        true
                    }
                    _ => true,
                };
                let _ = writeln!(std::io::stdout(), "{PREFIX}survived {survived}");
                // SAFETY: as in child_main.
                unsafe { libc::_exit(0) }
            }
            Err(_) => {}
        }
    }

    #[test]
    fn filter_checks_the_arch_first() {
        // seccompiler's program starts by loading seccomp_data.arch and
        // killing the process unless it is this build's arch, so a 32-bit
        // (i386) call can't take another table past the filter; x32 calls
        // carry bit 30 in their number and match nothing allowed.
        let prog = filter().unwrap();
        #[cfg(target_arch = "x86_64")]
        let audit = 0xC000_003Eu32;
        #[cfg(target_arch = "aarch64")]
        let audit = 0xC000_00B7u32;
        assert_eq!(
            (prog[0].code, prog[0].k),
            ((libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16, 4)
        );
        assert_eq!(
            (prog[1].code, prog[1].k),
            ((libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16, audit)
        );
        assert_eq!(
            (prog[2].code, prog[2].k),
            (
                (libc::BPF_RET | libc::BPF_K) as u16,
                libc::SECCOMP_RET_KILL_PROCESS
            )
        );
    }

    #[test]
    fn hardened_child_has_no_new_privs_and_a_filter() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "ka_sandbox::tests::sandbox_child",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_ENV, "wait")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Every thread of it is filtered (TSYNC); the thread that set it
        // up (the process's only one in production) has no_new_privs.
        let tasks = format!("/proc/{}/task", child.id());
        let read = || -> Vec<String> {
            std::fs::read_dir(&tasks)
                .map(|d| {
                    d.flatten()
                        .filter_map(|e| std::fs::read_to_string(e.path().join("status")).ok())
                        .collect()
                })
                .unwrap_or_default()
        };
        let field = |text: &str, k: &str| {
            text.lines()
                .find(|l| l.starts_with(k))
                .map(|l| l[k.len()..].trim().to_string())
                .unwrap_or_default()
        };
        // (The test may itself run under a filter, so its own count is the
        // baseline: the child must have one more, on every thread.)
        let own: u32 = field(
            &std::fs::read_to_string("/proc/self/status").unwrap_or_default(),
            "Seccomp_filters:",
        )
        .parse()
        .unwrap_or(0);
        let filtered = |x: &String| {
            field(x, "Seccomp:") == "2"
                && field(x, "Seccomp_filters:").parse::<u32>().unwrap_or(0) > own
        };
        let t = Instant::now();
        let mut all = read();
        while t.elapsed() < Duration::from_secs(10) && (all.is_empty() || !all.iter().all(filtered))
        {
            std::thread::sleep(Duration::from_millis(50));
            all = read();
        }
        drop(child.stdin.take());
        let _ = child.wait();
        assert!(!all.is_empty());
        assert!(all.iter().all(filtered), "every thread filtered: {all:?}");
        assert!(
            all.iter().all(|x| field(x, "NoNewPrivs:") == "1"),
            "no_new_privs: {all:?}"
        );
    }

    fn child_cmd(mode: &str) -> tokio::process::Command {
        let mut c = tokio::process::Command::new(std::env::current_exe().unwrap());
        c.args([
            "--exact",
            "ka_sandbox::tests::sandbox_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, mode);
        c
    }

    /// The production command's environment, run as this test binary.
    fn sandboxed_test_cmd(mode: &str) -> tokio::process::Command {
        let mut c = command_for(std::env::current_exe().unwrap());
        c.args([
            "--exact",
            "ka_sandbox::tests::sandbox_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, mode);
        c
    }

    #[tokio::test]
    async fn sandbox_inherits_no_secrets_and_only_its_pipes() {
        // OST's own environment stays behind. (No canary is set for this:
        // std::env::set_var races every other test thread's getenv. This
        // process always has variables of its own, PATH and cargo's.)
        assert!(
            std::env::vars_os().any(|(k, _)| !["LD_LIBRARY_PATH", "TZ", CHILD_ENV]
                .contains(&k.to_string_lossy().as_ref())),
            "the test process has variables to leave behind"
        );
        let out = sandboxed_test_cmd("env")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .output()
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let at = text.find(PREFIX).expect("report");
        let r: serde_json::Value =
            serde_json::from_str(text[at + PREFIX.len()..].lines().next().unwrap()).unwrap();
        let vars: Vec<&str> = r["vars"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(
            vars.iter()
                .all(|v| ["LD_LIBRARY_PATH", "TZ", CHILD_ENV].contains(v)),
            "{vars:?}"
        );
        assert_eq!(
            r["fds"],
            serde_json::json!([]),
            "only stdin/stdout/stderr stay open"
        );
        assert_eq!(r["cpu"], 340);
        assert_eq!(r["data"], 1536u64 << 20);
        assert_eq!(r["core"], 0);
        assert_eq!(r["fsize"], 0);
        assert_eq!(r["cwd"], "/");
    }

    #[tokio::test]
    async fn a_silent_sandbox_is_killed_at_the_deadline() {
        let mut p = plan("return 1;");
        p.timeout_ms = 200;
        let t = Instant::now();
        let run = run(
            child_cmd("hang"),
            p,
            bounds(),
            |_| true,
            |c: Call| async move {
                CallResult {
                    call_id: c.call_id,
                    success: true,
                    result_json: None,
                    error_json: None,
                }
            },
        )
        .await;
        assert_eq!(run.finish.failure_reason, "runTimeout");
        assert!(t.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn huge_lines_are_refused() {
        // A child line past MAX_LINE is not parsed (read_line caps it).
        let big = format!("{PREFIX}{}\n", "x".repeat(MAX_LINE + 10));
        assert!(read_line(&mut std::io::Cursor::new(big.into_bytes())).is_none());
    }

    #[test]
    fn plans_reach_only_announced_reads() {
        use teams_cli::api::knowledge_agent::side_effect;
        // Teams' writes, shares, sends and anything else never reach a call.
        for p in [
            "email.send",
            "files.delete",
            "files.share",
            "files.unshare",
            "files.move",
            "files.copy",
            "files.rename",
            "files.createFolder",
            "lists.createItems",
            "sites.create",
            "navigate.toUrl",
            "automation.workflows.createOrUpdate",
            "output.createFile",
            "agent.askUserQuestion",
            "__log",
        ] {
            assert_eq!(side_effect(p), None, "{p}");
        }
        for p in teams_cli::api::knowledge_agent::eligible_paths() {
            assert_eq!(side_effect(p), Some("read"), "{p}");
        }
    }

    fn bounds() -> Bounds {
        Bounds {
            max_calls: 3,
            parallel: 2,
            call_timeout: Duration::from_secs(5),
        }
    }

    #[tokio::test]
    async fn plan_runs_in_the_sandbox_process() {
        let mut p = plan(
            "let n = 0; for (const i of [1,2,3,4,5]) { try { n += (await tools.files.read({ i })).i; } catch (e) { n += 100; } } try { await tools.email.send({}); } catch (e) { return n + ':' + e.code; }",
        );
        p.globals = vec![(
            "tools".into(),
            teams_cli::api::knowledge_agent::tools_shim(&["files.read", "email.send"]),
        )];
        let run = run(
            child_cmd("run"),
            p,
            bounds(),
            |t| t == "files.read",
            |c: Call| async move {
                CallResult {
                    call_id: c.call_id,
                    success: true,
                    result_json: Some(c.args),
                    error_json: None,
                }
            },
        )
        .await;
        // Three calls ran; the budget refused two; email.send was never announced.
        assert_eq!(returned(&run.finish), "206:TOOL_NOT_ALLOWED");
        assert_eq!(run.tool_calls, 3);
        assert!(run.budget_spent);
    }

    #[tokio::test]
    async fn oversized_answers_become_errors() {
        let mut p = plan(
            "try { await tools.files.read({}); return 'loaded'; } catch (e) { return e.code; }",
        );
        p.globals = vec![(
            "tools".into(),
            teams_cli::api::knowledge_agent::tools_shim(&["files.read"]),
        )];
        let run = run(
            child_cmd("run"),
            p,
            bounds(),
            |_| true,
            |c: Call| async move {
                let big = format!("\"{}\"", "x".repeat(MAX_RESULT_BYTES + 1));
                CallResult {
                    call_id: c.call_id,
                    success: true,
                    result_json: Some(big),
                    error_json: None,
                }
            },
        )
        .await;
        assert_eq!(returned(&run.finish), "OUTPUT_TOO_LARGE");
    }

    #[tokio::test]
    async fn sandbox_process_times_out() {
        let mut p = plan("while (true) {}");
        p.timeout_ms = 500;
        let run = run(
            child_cmd("run"),
            p,
            bounds(),
            |_| true,
            |c: Call| async move {
                CallResult {
                    call_id: c.call_id,
                    success: true,
                    result_json: None,
                    error_json: None,
                }
            },
        )
        .await;
        assert_eq!(run.finish.failure_reason, "runTimeout", "{:?}", run.finish);
    }

    #[tokio::test]
    async fn a_sandbox_that_dies_says_how() {
        // A child the filter kills mid-run: a crash, not a timeout, and the
        // message names the signal.
        let run = run(
            child_cmd("forbidden"),
            plan("return 1;"),
            bounds(),
            |_| true,
            |c: Call| async move {
                CallResult {
                    call_id: c.call_id,
                    success: true,
                    result_json: None,
                    error_json: None,
                }
            },
        )
        .await;
        assert_eq!(run.finish.failure_reason, "sandboxExecution");
        assert_eq!(
            run.finish.message,
            "The sandbox stopped unexpectedly (killed by SIGSYS: a system call the sandbox forbids)"
        );
    }

    #[test]
    fn filter_kills_forbidden_calls() {
        use std::os::unix::process::ExitStatusExt;
        #[cfg(target_arch = "x86_64")]
        let probes = ["socket", "open", "exec", "i386", "x32"];
        #[cfg(not(target_arch = "x86_64"))]
        let probes = ["socket", "open", "exec"];
        for probe in probes {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "ka_sandbox::tests::sandbox_child",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(CHILD_ENV, probe)
                .stdin(std::process::Stdio::null())
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(!text.contains("survived"), "{probe}: {text}");
            assert_eq!(
                out.status.signal(),
                Some(libc::SIGSYS),
                "{probe}: {:?}",
                out.status
            );
        }
    }
}

#[cfg(test)]
#[path = "ka_sandbox_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "ka_sandbox_vm_tests.rs"]
mod vm_tests;

#[cfg(test)]
#[path = "ka_sandbox_pipe_tests.rs"]
mod pipe_tests;
