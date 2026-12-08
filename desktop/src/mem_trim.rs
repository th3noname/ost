//! Giving freed memory back to the system (TASK-0492).
//!
//! glibc's allocator keeps the pages of freed memory for reuse: after a
//! start, a few chat switches or a call, the process holds them though
//! nothing uses them. `trim` hands them back (`malloc_trim`), on a thread
//! of its own so the GUI thread never waits on the allocator's locks. QML
//! asks for it once the app is idle and when the window is hidden.
//!
//! `tune` sets the allocator's limits at start, before any thread exists:
//! - large blocks (decoded pictures, network buffers, message pages) are
//!   always mapped on their own, so freeing one returns it at once (glibc
//!   otherwise raises its 128 KB threshold after each such free, and those
//!   blocks then stay in the heap);
//! - at most 4 arenas, not 8 per core: every thread that allocates gets
//!   an arena, and each keeps its own freed pages.
//!
//! `OST_MALLOC_DEFAULTS=1` keeps glibc's own settings (for comparing).
//! Debug lines under the `ost_mem` target give each trim's effect.
//!
//! `trim_working_set` goes further, once nobody is using OST (its window
//! hidden, or no input for a while): besides the allocator's free pages,
//! it drops from the process the pages of its program and libraries'
//! code and constants (read-only file mappings it never wrote to). They
//! stay in the kernel's page cache, so a page used again comes back with
//! a minor fault, not a read from disk: what Windows does to an idle
//! app's working set (Teams' included), which Linux leaves to memory
//! pressure. At idle that was about 270 MB of OST's resident memory, of
//! which about 60 MB came back within a minute (TASK-0492).

use std::sync::atomic::{AtomicBool, Ordering};

const TARGET: &str = "ost_mem";

/// A trim is running (requests while one runs are dropped).
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The allocator's limits (see the module's notes). Call first thing in
/// `main`, before any thread is started.
pub fn tune() {
    if std::env::var("OST_MALLOC_DEFAULTS").is_ok_and(|v| v == "1") {
        return;
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt only sets glibc's allocator parameters; it is called
    // before any other thread exists.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 * 1024);
        libc::mallopt(libc::M_ARENA_MAX, 4);
    }
}

/// The resident set in MB (/proc/self/statm), or 0.
fn resident_mb() -> f64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/statm") else {
        return 0.0;
    };
    let pages: f64 = s
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    // SAFETY: sysconf only reads a system constant.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as f64;
    pages * page / (1024.0 * 1024.0)
}

/// The allocator's arenas in MB (mallinfo2): in use (chunks, their headers
/// included), free inside them (what fragmentation holds), and blocks
/// mapped on their own. Zeros where glibc's allocator isn't the one.
fn heap_mb() -> (f64, f64, f64) {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: mallinfo2 only reads the allocator's counters (taking
        // each arena's lock).
        let m = unsafe { libc::mallinfo2() };
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        (mb(m.uordblks), mb(m.fordblks), mb(m.hblkhd))
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        (0.0, 0.0, 0.0)
    }
}

/// The allocator's memory in use, MB: its arenas' chunks plus the blocks
/// mapped on their own (decoded pictures and other large buffers), or 0
/// where glibc's allocator isn't the one. The GIF harness check
/// (PerfTest.qml `gifs`, TASK-0575) measures what playing a GIF keeps.
pub fn heap_in_use_mb() -> f64 {
    let (used, _, mapped) = heap_mb();
    used + mapped
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    /// Milliseconds since the last user input, or -1 before the watch
    /// started (src/native.cpp).
    fn ost_ms_since_input() -> i64;
}

/// Milliseconds since the user last used OST (a key, a click, the
/// pointer moving over a window), or -1 when that isn't known.
pub fn ms_since_input() -> i64 {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: reads an atomic and a clock started once on the GUI
        // thread; any thread may call it.
        unsafe { ost_ms_since_input() }
    }
    #[cfg(not(target_os = "linux"))]
    {
        -1
    }
}

/// Whether a mapping from /proc/self/smaps may have its pages dropped:
/// private and read-only (code or constants), of the program itself or a
/// shared library (loaded for the process's life, never unmapped while it
/// runs), with no page of its own (`anon_kb`, `swap_kb`: nothing copied on
/// write, so every page is the file's), not locked, and resident at all.
fn droppable(
    perms: &str,
    path: &str,
    exe: &str,
    anon_kb: u64,
    swap_kb: u64,
    rss_kb: u64,
    locked: bool,
) -> bool {
    matches!(perms, "r--p" | "r-xp")
        && (path == exe || (path.starts_with('/') && is_shared_object(path)))
        && !path.ends_with(" (deleted)")
        && anon_kb == 0
        && swap_kb == 0
        && rss_kb > 0
        && !locked
}

/// A shared library's file name: `lib….so` or `lib….so.<version>`.
fn is_shared_object(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or("");
    name.ends_with(".so") || name.contains(".so.")
}

/// Whether [lo, hi) is still exactly a mapping of the file at `path`
/// (/proc/self/map_files names each mapping by its range): smaps was read
/// a moment before, and a library unloaded meanwhile could have left its
/// range to anonymous memory, which MADV_DONTNEED would clear.
#[cfg(target_os = "linux")]
fn still_mapped(lo: usize, hi: usize, path: &str) -> bool {
    std::fs::read_link(format!("/proc/self/map_files/{lo:x}-{hi:x}"))
        .is_ok_and(|p| p.as_os_str() == path)
}

/// Drop the resident pages of the mappings `droppable` allows from this
/// process (they stay in the page cache). Returns the resident memory
/// they held, MB.
fn drop_file_pages() -> f64 {
    #[cfg(target_os = "linux")]
    {
        use std::io::BufRead;
        let exe = std::fs::read_link("/proc/self/exe")
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Ok(f) = std::fs::File::open("/proc/self/smaps") else {
            return 0.0;
        };
        let (mut lo, mut hi) = (0usize, 0usize);
        let (mut perms, mut path) = (String::new(), String::new());
        let (mut anon, mut swap, mut rss) = (0u64, 0u64, 0u64);
        let mut dropped_kb = 0u64;
        let kb = |rest: &str| {
            rest.split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        };
        for line in std::io::BufReader::new(f).lines().map_while(Result::ok) {
            // A mapping's header: "lo-hi perms offset dev inode [path]".
            let mut parts = line.splitn(6, char::is_whitespace);
            let first = parts.next().unwrap_or("");
            if let Some((a, b)) = first.split_once('-')
                && let (Ok(a), Ok(b)) = (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16))
            {
                (lo, hi) = (a, b);
                perms = parts.next().unwrap_or("").to_string();
                path = parts.nth(3).unwrap_or("").trim().to_string();
                (anon, swap, rss) = (0, 0, 0);
                continue;
            }
            let (key, rest) = line.split_once(':').unwrap_or(("", ""));
            match key {
                "Rss" => rss = kb(rest),
                "Anonymous" => anon = kb(rest),
                "Swap" => swap = kb(rest),
                // A mapping's last line: drop it now, while what was read
                // still describes it.
                "VmFlags" => {
                    let locked = rest.split_whitespace().any(|f| f == "lo");
                    if hi > lo
                        && droppable(&perms, &path, &exe, anon, swap, rss, locked)
                        && still_mapped(lo, hi, &path)
                    {
                        // SAFETY: [lo, hi) is a whole mapping this process
                        // has, private, read-only and file-backed with no
                        // page of its own, and it was still that file's
                        // mapping a moment ago (still_mapped): MADV_DONTNEED
                        // only unmaps its pages, which the next access maps
                        // again from the file (page cache). Nothing in it
                        // can change.
                        if unsafe {
                            libc::madvise(lo as *mut libc::c_void, hi - lo, libc::MADV_DONTNEED)
                        } == 0
                        {
                            dropped_kb += rss;
                        }
                    }
                    hi = lo;
                }
                _ => {}
            }
        }
        dropped_kb as f64 / 1024.0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0.0
    }
}

/// Give the working set back to the system, in the background: the
/// allocator's free pages (as `trim`) and the pages of the program's and
/// libraries' code and constants (see the module's notes). For when
/// nobody is using OST.
pub fn trim_working_set(why: &str) {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let why = why.to_owned();
    let spawned = std::thread::Builder::new()
        .name("ost-mem-trim".into())
        .spawn(move || {
            let before = resident_mb();
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            // SAFETY: malloc_trim is thread-safe; it takes each arena's lock.
            unsafe {
                libc::malloc_trim(0);
            }
            let files = drop_file_pages();
            let after = resident_mb();
            tracing::debug!(target: TARGET, why = %why, before_mb = before.round(), after_mb = after.round(), file_pages_mb = files.round(), "working set trim");
            RUNNING.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
    }
}

/// Hand the allocator's free pages back to the system, in the background.
/// `why` names the occasion in the debug line.
pub fn trim(why: &str) {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let why = why.to_owned();
    let spawned = std::thread::Builder::new()
        .name("ost-mem-trim".into())
        .spawn(move || {
            let before = resident_mb();
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            // SAFETY: malloc_trim is thread-safe; it takes each arena's lock.
            unsafe {
                libc::malloc_trim(0);
            }
            let after = resident_mb();
            let (used, free, mapped) = heap_mb();
            tracing::debug!(target: TARGET, why = %why, before_mb = before.round(), after_mb = after.round(), heap_used_mb = used.round(), heap_free_mb = free.round(), mapped_mb = mapped.round(), "trim");
            RUNNING.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
    }
}

#[cfg(test)]
#[path = "mem_trim_tests.rs"]
mod tests;
