use super::*;

#[test]
fn resident_memory_is_read_from_statm() {
    let mb = resident_mb();
    // A test binary with Qt and the engine linked holds a few MB at least.
    assert!(mb > 1.0 && mb < 1024.0 * 1024.0, "{mb}");
}

/// A trim runs on its own thread and lets the next one in when done; a
/// request while one runs is dropped (nothing more is started).
#[test]
fn one_trim_at_a_time() {
    RUNNING.store(true, Ordering::Release);
    trim("dropped");
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        RUNNING.load(Ordering::Acquire),
        "a request while one runs starts nothing"
    );
    RUNNING.store(false, Ordering::Release);

    trim("test");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while RUNNING.load(Ordering::Acquire) {
        assert!(std::time::Instant::now() < end, "the trim never finished");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Memory in use counts large blocks, which glibc maps on their own, as
/// well as its arenas' chunks: a 16 MB buffer shows while it lives.
#[test]
fn heap_in_use_counts_mapped_blocks() {
    let before = heap_in_use_mb();
    let buf = std::hint::black_box(vec![1u8; 16 * 1024 * 1024]);
    let during = heap_in_use_mb();
    drop(buf);
    if cfg!(all(target_os = "linux", target_env = "gnu")) {
        assert!(during - before > 15.0, "{before} -> {during}");
    } else {
        assert_eq!(during, 0.0);
    }
}

/// Only private, read-only mappings of the program or a shared library
/// with no page of their own may be dropped: never anything written to
/// (anonymous or copied-on-write pages), shared, writable, locked, a data
/// file or a deleted file.
#[test]
fn only_clean_read_only_code_and_constants_are_dropped() {
    let exe = "/opt/ost/ost-desktop";
    let lib = "/usr/lib/x86_64-linux-gnu/libQt6Core.so.6.10.2";
    assert!(droppable("r-xp", exe, exe, 0, 0, 4096, false));
    assert!(droppable("r--p", lib, exe, 0, 0, 12, false));
    // Relocated read-only data (RELRO): its pages were written at load.
    assert!(!droppable("r--p", lib, exe, 8, 0, 12, false));
    assert!(!droppable("r--p", lib, exe, 0, 4, 12, false));
    // Writable, shared, locked, not resident.
    assert!(!droppable("rw-p", lib, exe, 0, 0, 12, false));
    assert!(!droppable("r--s", lib, exe, 0, 0, 12, false));
    assert!(!droppable("r-xp", lib, exe, 0, 0, 12, true));
    assert!(!droppable("r-xp", lib, exe, 0, 0, 0, false));
    // Not a library: a mapped data file, fonts, caches, memfds, anonymous
    // memory, a deleted file.
    assert!(!droppable(
        "r--p",
        "/var/cache/fontconfig/x.cache-9",
        exe,
        0,
        0,
        12,
        false
    ));
    assert!(!droppable(
        "r--p",
        "/memfd:JITCode:QtQml (deleted)",
        exe,
        0,
        0,
        12,
        false
    ));
    assert!(!droppable("r--p", "", exe, 0, 0, 12, false));
    assert!(!droppable("r--p", "[vdso]", exe, 0, 0, 12, false));
    assert!(!droppable(
        "r--p",
        "/home/u/.sound/a.ogg",
        exe,
        0,
        0,
        12,
        false
    ));
    assert!(droppable(
        "r-xp",
        "/usr/lib/dri/iris_dri.so",
        exe,
        0,
        0,
        12,
        false
    ));
    assert!(!droppable(
        "r-xp",
        "/usr/lib/libgone.so.1 (deleted)",
        exe,
        0,
        0,
        12,
        false
    ));
}

/// Dropping the code pages of the running test binary and its libraries
/// releases resident memory, and the code still runs afterwards (its
/// pages come back from the page cache).
#[test]
fn dropped_code_pages_come_back_when_used() {
    let dropped = drop_file_pages();
    assert!(dropped >= 0.0);
    if cfg!(target_os = "linux") {
        assert!(
            dropped > 0.1,
            "a running test binary has resident code: {dropped} MB"
        );
    }
    // Code and constants from all over the binary, used again.
    let s: String = (0..1000).map(|i| format!("{i:x}")).collect();
    assert_eq!(s.len(), 2728);
    assert!(resident_mb() > 1.0);
}

/// Without the application's input watch, the time since input isn't
/// known.
#[test]
fn time_since_input_is_unknown_without_the_watch() {
    assert_eq!(ms_since_input(), -1);
}
