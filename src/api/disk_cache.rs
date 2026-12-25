// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! OST's disk cache (`$XDG_CACHE_HOME/ost`): bodies streamed to files
//! without holding them in memory, freshness checks for cached files, a
//! size sweeper that trims the cache's picture and file folders (least
//! recently used first), and a map of fetches in flight that forgets a
//! failed one so it is tried again.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use tokio::io::{AsyncWrite, AsyncWriteExt};

// ---------------------------------------------------------------------------
// Streaming bodies to disk

/// Where a body's chunks come from (an HTTP response, or a test's).
pub trait ChunkSource {
    /// The next chunk; None at the end.
    fn next_chunk(&mut self) -> impl Future<Output = Result<Option<bytes::Bytes>>> + Send;
}

impl ChunkSource for reqwest::Response {
    async fn next_chunk(&mut self) -> Result<Option<bytes::Bytes>> {
        self.chunk().await.context("Download")
    }
}

/// Copy `src` into `out` one chunk at a time: each chunk is written before
/// the next is read, so the body is never held whole. The bytes written.
pub async fn copy_chunks<S, W>(src: &mut S, out: &mut W) -> Result<u64>
where
    S: ChunkSource,
    W: AsyncWrite + Unpin,
{
    let mut n = 0u64;
    while let Some(chunk) = src.next_chunk().await? {
        out.write_all(&chunk).await?;
        n += chunk.len() as u64;
    }
    out.flush().await?;
    Ok(n)
}

/// Stream `src` into `file` (already created at `path`); the file is
/// removed again when the body fails half way.
pub async fn stream_into<S: ChunkSource>(
    src: &mut S,
    file: std::fs::File,
    path: &Path,
) -> Result<u64> {
    let mut out = tokio::fs::File::from_std(file);
    match copy_chunks(src, &mut out).await {
        Ok(n) => {
            out.sync_all().await.ok();
            Ok(n)
        }
        Err(e) => {
            drop(out);
            let _ = std::fs::remove_file(path);
            Err(e)
        }
    }
}

/// Stream `src` to `path`, replacing it only once the whole body is in
/// (a `.part` file beside it until then), so a cached file is never left
/// half written.
pub async fn stream_to_path<S: ChunkSource>(src: &mut S, path: &Path) -> Result<u64> {
    stream_to(src, path, false).await
}

/// [`stream_to_path`] for a file only you can read (a cached copy).
pub async fn stream_to_private<S: ChunkSource>(src: &mut S, path: &Path) -> Result<u64> {
    stream_to(src, path, true).await
}

async fn stream_to<S: ChunkSource>(src: &mut S, path: &Path, private: bool) -> Result<u64> {
    let dir = path.parent().unwrap_or(Path::new(""));
    let (part, n) = stream_to_part(src, dir, private).await?;
    if let Err(e) = std::fs::rename(&part, path) {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    Ok(n)
}

/// Download `src` into a new owner-only file in `dir` (`.ost-<id>.part`),
/// for the caller to name only once all of it is there. Its path; it's
/// removed when the download fails.
pub async fn stream_to_private_part<S: ChunkSource>(src: &mut S, dir: &Path) -> Result<PathBuf> {
    Ok(stream_to_part(src, dir, true).await?.0)
}

async fn stream_to_part<S: ChunkSource>(
    src: &mut S,
    dir: &Path,
    private: bool,
) -> Result<(PathBuf, u64)> {
    if !dir.as_os_str().is_empty() && !dir.exists() {
        // (A private copy's missing folders are owner-only, 0700.)
        if private {
            crate::private_fs::create_private_dir(dir)?;
        } else {
            std::fs::create_dir_all(dir)?;
        }
    }
    // A short name of its own beside it (the file's own name may already
    // be as long as names can be).
    let part = dir.join(format!(".ost-{}.part", uuid::Uuid::new_v4().simple()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let file = opts.open(&part)?;
    let n = stream_into(src, file, &part).await?;
    Ok((part, n))
}

/// The body's first `limit` bytes (the rest isn't read).
pub async fn read_prefix<S: ChunkSource>(src: &mut S, limit: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    while out.len() < limit {
        let Some(chunk) = src.next_chunk().await? else {
            break;
        };
        let take = chunk.len().min(limit - out.len());
        out.extend_from_slice(&chunk[..take]);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Cached files

/// OST's cache folder: `$XDG_CACHE_HOME/ost` (`~/.cache/ost`).
pub fn base() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|b| b.join("ost"))
}

/// Whether `path` is a non-empty file written less than `max_age` ago.
pub fn fresh(path: &Path, max_age: Duration) -> bool {
    std::fs::metadata(path).is_ok_and(|m| {
        m.is_file()
            && m.len() > 0
            && m.modified()
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .is_some_and(|age| age < max_age)
    })
}

/// Mark a cached file as just used (its access time), so the sweeper
/// keeps it over files not used for longer.
pub fn touch(path: &Path) {
    if let Ok(f) = std::fs::File::options().write(true).open(path) {
        let _ = f.set_times(std::fs::FileTimes::new().set_accessed(SystemTime::now()));
    }
}

/// A short stable tag for a cache file name (a file's version, say).
pub fn tag(s: &str) -> String {
    use sha2::Digest;
    let d = sha2::Sha256::digest(s.as_bytes());
    d[..6].iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// The sweeper

/// The cache's folders that hold only re-fetchable copies whose users
/// look for the file again before using it (pictures, previews, videos):
/// the sweeper trims these and leaves everything else. Not swept: models,
/// recordings, backgrounds; `photos` (the profile pictures OST keeps in
/// memory by file name for the session) and `open` (files opened in a
/// desktop app, which you may have edited there).
pub const SWEPT: &[&str] = &[
    "thumbs",
    "sitelogos",
    "preview",
    "images",
    "videos",
    "card-images",
    "emoticons",
    "custom-emoji",
    "music",
];
/// The size the swept folders are trimmed to.
pub const CAP_BYTES: u64 = 512 * 1024 * 1024;
/// Files newer than this are never swept (they may be in use: a video
/// playing, a file just opened in an app).
pub const MIN_AGE: Duration = Duration::from_secs(60 * 60);
/// How often the sweeper runs (and how long after the start, first).
const FIRST_SWEEP: Duration = Duration::from_secs(2 * 60);
const SWEEP_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// What a sweep did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Swept {
    pub files: usize,
    pub bytes: u64,
    /// The swept folders' size afterwards.
    pub left: u64,
}

struct Entry {
    path: PathBuf,
    size: u64,
    used: SystemTime,
}

fn collect(dir: &Path, out: &mut Vec<Entry>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            collect(&e.path(), out);
        } else if meta.is_file() {
            // Last used: its access time when the file system keeps one
            // later than the last write.
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let used = meta.accessed().map_or(modified, |a| a.max(modified));
            out.push(Entry {
                path: e.path(),
                size: meta.len(),
                used,
            });
        }
    }
}

/// Trim the `subdirs` of `base` to `cap` bytes, removing the least recently
/// used files first and none used within `min_age` of `now`.
pub fn sweep(base: &Path, subdirs: &[&str], cap: u64, min_age: Duration, now: SystemTime) -> Swept {
    let mut all = Vec::new();
    for sub in subdirs {
        collect(&base.join(sub), &mut all);
    }
    let mut total: u64 = all.iter().map(|e| e.size).sum();
    let mut out = Swept::default();
    all.sort_by_key(|e| e.used);
    for e in all {
        if total <= cap {
            break;
        }
        let recent = now.duration_since(e.used).map_or(true, |age| age < min_age);
        if recent {
            // Sorted oldest first: the rest are newer still.
            break;
        }
        if std::fs::remove_file(&e.path).is_ok() {
            total -= e.size;
            out.files += 1;
            out.bytes += e.size;
        }
    }
    // Folders left empty (Open in app keeps one per file).
    for sub in subdirs {
        remove_empty_dirs(&base.join(sub), false);
    }
    out.left = total;
    out
}

fn remove_empty_dirs(dir: &Path, remove_self: bool) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            remove_empty_dirs(&e.path(), true);
        }
    }
    if remove_self {
        // Fails (and is kept) when not empty.
        let _ = std::fs::remove_dir(dir);
    }
}

/// Sweep OST's cache now and then, on a thread of its own: a couple of
/// minutes after the start, then every few hours.
pub fn spawn_sweeper() {
    let Some(base) = base() else { return };
    let _ = std::thread::Builder::new()
        .name("ost-cache-sweep".into())
        .spawn(move || {
            std::thread::sleep(FIRST_SWEEP);
            loop {
                let s = sweep(&base, SWEPT, CAP_BYTES, MIN_AGE, SystemTime::now());
                if s.files > 0 {
                    tracing::info!(
                        "cache sweep: removed {} files ({} MB), {} MB left",
                        s.files,
                        s.bytes / 1024 / 1024,
                        s.left / 1024 / 1024
                    );
                }
                std::thread::sleep(SWEEP_EVERY);
            }
        });
}

// ---------------------------------------------------------------------------
// Fetches in flight

/// What [`FetchMap::begin`] tells the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetch {
    /// Fetched: its value.
    Ready(String),
    /// Being fetched, or failed a moment ago: nothing yet.
    Wait,
    /// Not fetched (or its failure is old enough to try again): the caller
    /// fetches it now and reports with [`FetchMap::done`] or
    /// [`FetchMap::failed`].
    Start,
}

#[derive(Debug, Clone)]
enum State {
    Ready(String),
    /// In flight, after this many failures in a row.
    Pending(u32),
    /// Failed at, and how many times in a row.
    Failed(Instant, u32),
}

/// Whether `value` is a local file's URL whose file is gone.
fn swept_away(value: &str) -> bool {
    value
        .strip_prefix("file://")
        .is_some_and(|p| !Path::new(p).exists())
}

/// Things fetched once by key (a picture's address → its file URL). A
/// failed fetch isn't kept as an answer: it is tried again after a pause
/// that doubles with each failure in a row (from [`FetchMap::RETRY`], up to
/// [`FetchMap::RETRY_MAX`]).
#[derive(Debug, Default)]
pub struct FetchMap {
    map: Mutex<HashMap<String, State>>,
}

impl FetchMap {
    pub const RETRY: Duration = Duration::from_secs(15);
    pub const RETRY_MAX: Duration = Duration::from_secs(30 * 60);

    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, State>> {
        self.map.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The pause after `failures` failures in a row.
    pub fn backoff(failures: u32) -> Duration {
        Self::RETRY
            .saturating_mul(1u32 << failures.saturating_sub(1).min(16))
            .min(Self::RETRY_MAX)
    }

    /// Look `key` up as of `now`; [`Fetch::Start`] marks it in flight. A
    /// value that is a local file (`file://…`) the sweeper has removed since
    /// is fetched again.
    pub fn begin_at(&self, key: &str, now: Instant) -> Fetch {
        let mut m = self.lock();
        let failures = match m.get(key) {
            Some(State::Ready(v)) if !swept_away(v) => return Fetch::Ready(v.clone()),
            Some(State::Ready(_)) => 0,
            Some(State::Pending(_)) => return Fetch::Wait,
            Some(State::Failed(at, n)) => {
                if now.saturating_duration_since(*at) < Self::backoff(*n) {
                    return Fetch::Wait;
                }
                *n
            }
            None => 0,
        };
        m.insert(key.to_string(), State::Pending(failures));
        Fetch::Start
    }

    /// [`FetchMap::begin_at`] now.
    pub fn begin(&self, key: &str) -> Fetch {
        self.begin_at(key, Instant::now())
    }

    /// `key`'s value: fetched, or found on disk.
    pub fn done(&self, key: &str, value: String) {
        self.lock().insert(key.to_string(), State::Ready(value));
    }

    /// The fetch of `key` failed (as of `now`).
    pub fn failed_at(&self, key: &str, now: Instant) {
        let mut m = self.lock();
        let n = match m.get(key) {
            Some(State::Pending(n) | State::Failed(_, n)) => *n,
            _ => 0,
        };
        m.insert(key.to_string(), State::Failed(now, n.saturating_add(1)));
    }

    /// The fetch of `key` failed.
    pub fn failed(&self, key: &str) {
        self.failed_at(key, Instant::now())
    }

    /// Nothing is known of `key` (its fetch didn't happen, and nothing
    /// failed): the next [`FetchMap::begin`] starts it at once.
    pub fn forget(&self, key: &str) {
        self.lock().remove(key);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    const CHUNK: usize = 64 * 1024;

    /// A body of `total` bytes made a chunk at a time (byte i is i % 251),
    /// noting how much of what it made had not been written out yet each
    /// time the next chunk was asked for.
    struct Lazy {
        total: u64,
        made: u64,
        written: Arc<AtomicU64>,
        most_held: u64,
        fail_at: Option<u64>,
    }

    impl ChunkSource for Lazy {
        async fn next_chunk(&mut self) -> Result<Option<bytes::Bytes>> {
            let held = self
                .made
                .saturating_sub(self.written.load(Ordering::SeqCst));
            self.most_held = self.most_held.max(held);
            if self.fail_at.is_some_and(|f| self.made >= f) {
                anyhow::bail!("connection reset");
            }
            if self.made >= self.total {
                return Ok(None);
            }
            let n = (self.total - self.made).min(CHUNK as u64);
            let chunk: Vec<u8> = (self.made..self.made + n)
                .map(|i| (i % 251) as u8)
                .collect();
            self.made += n;
            Ok(Some(chunk.into()))
        }
    }

    /// A writer that keeps nothing, counting what it was given.
    struct Counting(Arc<AtomicU64>);

    impl AsyncWrite for Counting {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            self.0.fetch_add(buf.len() as u64, Ordering::SeqCst);
            std::task::Poll::Ready(Ok(buf.len()))
        }
        fn poll_flush(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
        fn poll_shutdown(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
    }

    fn lazy(total: u64) -> Lazy {
        Lazy {
            total,
            made: 0,
            written: Arc::new(AtomicU64::new(0)),
            most_held: 0,
            fail_at: None,
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ost-disk-cache-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[tokio::test]
    async fn a_large_body_is_written_out_a_chunk_at_a_time() {
        // 256 MiB through: never more than one chunk held.
        let total = 256 * 1024 * 1024;
        let mut src = lazy(total);
        let written = src.written.clone();
        let n = copy_chunks(&mut src, &mut Counting(written.clone()))
            .await
            .unwrap();
        assert_eq!(n, total);
        assert_eq!(written.load(Ordering::SeqCst), total);
        assert!(
            src.most_held <= CHUNK as u64,
            "held {} bytes",
            src.most_held
        );
    }

    #[tokio::test]
    async fn a_streamed_file_has_the_whole_body() {
        let dir = tmp("whole");
        let path = dir.join("big.bin");
        let total = 8 * 1024 * 1024 + 123;
        let mut src = lazy(total);
        assert_eq!(stream_to_path(&mut src, &path).await.unwrap(), total);
        let got = std::fs::read(&path).unwrap();
        assert_eq!(got.len() as u64, total);
        assert!(got.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8));
        // No part file left beside it.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_body_that_breaks_leaves_no_file() {
        let dir = tmp("broken");
        let path = dir.join("cached.jpg");
        std::fs::write(&path, b"old copy").unwrap();
        let mut src = lazy(4 * 1024 * 1024);
        src.fail_at = Some(1024 * 1024);
        assert!(stream_to_path(&mut src, &path).await.is_err());
        // The old copy stays as it was, and no part file is left.
        assert_eq!(std::fs::read(&path).unwrap(), b"old copy");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // A new file that breaks is removed.
        let new = dir.join("new.bin");
        let file = std::fs::File::create(&new).unwrap();
        let mut src = lazy(4 * 1024 * 1024);
        src.fail_at = Some(1024 * 1024);
        assert!(stream_into(&mut src, file, &new).await.is_err());
        assert!(!new.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_file_with_the_longest_name_streams_too() {
        // 250 bytes: as long as most file systems take; the part file
        // beside it has a short name of its own.
        let dir = tmp("long");
        let path = dir.join(format!("{}.mp4", "r".repeat(246)));
        let mut src = lazy(300 * 1024);
        assert_eq!(stream_to_path(&mut src, &path).await.unwrap(), 300 * 1024);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn profile_pictures_and_opened_files_are_never_swept() {
        // Pictures kept by name in memory, and files you may have edited
        // in a desktop app.
        for kept in [
            "photos",
            "open",
            "models",
            "recordings",
            "backgrounds",
            // GIFs on screen reopen their files; the folder keeps to its
            // own cap (emoticons::FUN_MEDIA_DISK_CAP) and never deletes
            // those (Codex on #275).
            "fun-media",
        ] {
            assert!(!SWEPT.contains(&kept), "{kept}");
        }
    }

    #[tokio::test]
    async fn a_prefix_stops_reading_at_its_limit() {
        let mut src = lazy(100 * 1024 * 1024);
        let got = read_prefix(&mut src, 100_000).await.unwrap();
        assert_eq!(got.len(), 100_000);
        // Two chunks read, not the 100 MiB body.
        assert_eq!(src.made, 2 * CHUNK as u64);
    }

    /// An HTTP server on localhost answering one request with `total`
    /// bytes (byte i is i % 251), written as it goes.
    async fn serve(total: u64) -> String {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut req = [0u8; 4096];
            let _ = s.read(&mut req).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
            );
            s.write_all(head.as_bytes()).await.unwrap();
            let mut sent = 0u64;
            while sent < total {
                let n = (total - sent).min(CHUNK as u64);
                let chunk: Vec<u8> = (sent..sent + n).map(|i| (i % 251) as u8).collect();
                if s.write_all(&chunk).await.is_err() {
                    return;
                }
                sent += n;
            }
        });
        format!("http://{addr}/file")
    }

    #[tokio::test]
    async fn an_http_download_streams_to_its_file() {
        let total = 64 * 1024 * 1024;
        let url = serve(total).await;
        let mut resp = reqwest::Client::new().get(&url).send().await.unwrap();
        let dir = tmp("http");
        let path = dir.join("recording.mp4");
        assert_eq!(stream_to_path(&mut resp, &path).await.unwrap(), total);
        let got = std::fs::read(&path).unwrap();
        assert_eq!(got.len() as u64, total);
        assert!(got.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn file_used(path: &Path, size: usize, used: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![0u8; size]).unwrap();
        let f = std::fs::File::options().write(true).open(path).unwrap();
        f.set_times(
            std::fs::FileTimes::new()
                .set_accessed(used)
                .set_modified(used),
        )
        .unwrap();
    }

    #[test]
    fn the_sweeper_removes_the_least_recently_used_first() {
        let base = tmp("sweep");
        let now = SystemTime::now();
        let days = |d: u64| now - Duration::from_secs(d * 24 * 3600);
        file_used(&base.join("thumbs/a.jpg"), 400, days(9));
        file_used(&base.join("images/b.png"), 400, days(7));
        file_used(&base.join("thumbs/c.jpg"), 400, days(5));
        file_used(&base.join("videos/X1/d.mp4"), 400, days(3));
        file_used(&base.join("images/e.png"), 400, days(1));
        // Not a swept folder: never touched, however old.
        file_used(&base.join("models/m.onnx"), 4000, days(30));
        let swept = ["thumbs", "images", "videos"];
        let s = sweep(&base, &swept, 1000, MIN_AGE, now);
        assert_eq!((s.files, s.bytes, s.left), (3, 1200, 800));
        for gone in ["thumbs/a.jpg", "images/b.png", "thumbs/c.jpg"] {
            assert!(!base.join(gone).exists(), "{gone} kept");
        }
        for kept in ["videos/X1/d.mp4", "images/e.png", "models/m.onnx"] {
            assert!(base.join(kept).exists(), "{kept} removed");
        }
        // Under the cap: nothing more goes.
        let s = sweep(&base, &swept, 1000, MIN_AGE, now);
        assert_eq!((s.files, s.left), (0, 800));
        // A lower cap takes the next oldest, and its emptied folder.
        let s = sweep(&base, &swept, 500, MIN_AGE, now);
        assert_eq!((s.files, s.left), (1, 400));
        assert!(!base.join("videos/X1").exists());
        assert!(base.join("videos").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_sweeper_counts_a_read_as_a_use() {
        let base = tmp("sweep-read");
        let now = SystemTime::now();
        let days = |d: u64| now - Duration::from_secs(d * 24 * 3600);
        file_used(&base.join("thumbs/old-but-read.jpg"), 400, days(9));
        file_used(&base.join("thumbs/newer.jpg"), 400, days(5));
        // Read yesterday (its access time), written nine days ago.
        let f = std::fs::File::options()
            .write(true)
            .open(base.join("thumbs/old-but-read.jpg"))
            .unwrap();
        f.set_times(std::fs::FileTimes::new().set_accessed(days(1)))
            .unwrap();
        let s = sweep(&base, &["thumbs"], 500, MIN_AGE, now);
        assert_eq!(s.files, 1);
        assert!(base.join("thumbs/old-but-read.jpg").exists());
        assert!(!base.join("thumbs/newer.jpg").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_sweeper_keeps_files_in_use_even_over_the_cap() {
        let base = tmp("sweep-recent");
        let now = SystemTime::now();
        file_used(
            &base.join("videos/old.mp4"),
            600,
            now - Duration::from_secs(86400),
        );
        file_used(
            &base.join("videos/playing.mp4"),
            600,
            now - Duration::from_secs(60),
        );
        let s = sweep(&base, &["videos"], 100, MIN_AGE, now);
        assert_eq!((s.files, s.left), (1, 600));
        assert!(base.join("videos/playing.mp4").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn freshness_goes_by_the_files_age() {
        let base = tmp("fresh");
        let p = base.join("logo.img");
        assert!(!fresh(&p, Duration::from_secs(60)));
        file_used(&p, 10, SystemTime::now() - Duration::from_secs(120));
        assert!(fresh(&p, Duration::from_secs(600)));
        assert!(!fresh(&p, Duration::from_secs(60)));
        std::fs::write(&p, b"").unwrap();
        assert!(!fresh(&p, Duration::from_secs(600)), "an empty file");
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A fetch that didn't happen (a GIF waiting for room) leaves no
    /// back-off: the next ask starts it at once.
    #[test]
    fn a_forgotten_fetch_starts_again_at_once() {
        let m = FetchMap::new();
        let t0 = Instant::now();
        assert_eq!(m.begin_at("u", t0), Fetch::Start);
        m.failed_at("u", t0);
        assert_eq!(m.begin_at("u", t0), Fetch::Wait);
        m.forget("u");
        assert_eq!(m.begin_at("u", t0), Fetch::Start);
        assert_eq!(m.begin_at("u", t0), Fetch::Wait, "in flight");
    }

    #[test]
    fn a_failed_fetch_is_not_kept_as_its_answer() {
        let m = FetchMap::new();
        let t0 = Instant::now();
        assert_eq!(m.begin_at("u", t0), Fetch::Start);
        // In flight: no second fetch.
        assert_eq!(m.begin_at("u", t0), Fetch::Wait);
        m.failed_at("u", t0);
        // Not straight away again...
        assert_eq!(m.begin_at("u", t0 + Duration::from_secs(1)), Fetch::Wait);
        // ...but after the pause.
        let t1 = t0 + FetchMap::RETRY;
        assert_eq!(m.begin_at("u", t1), Fetch::Start);
        m.failed_at("u", t1);
        // A second failure in a row waits twice as long.
        assert_eq!(FetchMap::backoff(2), FetchMap::RETRY * 2);
        assert_eq!(m.begin_at("u", t1 + FetchMap::RETRY), Fetch::Wait);
        let t2 = t1 + FetchMap::RETRY * 2;
        assert_eq!(m.begin_at("u", t2), Fetch::Start);
        m.done("u", "qrc:/x.png".into());
        assert_eq!(m.begin_at("u", t2), Fetch::Ready("qrc:/x.png".into()));
        // The pause stops growing.
        assert_eq!(FetchMap::backoff(40), FetchMap::RETRY_MAX);
        // Other keys are their own.
        assert_eq!(m.begin_at("v", t0), Fetch::Start);
    }

    #[test]
    fn a_fetched_file_the_sweeper_removed_is_fetched_again() {
        let dir = tmp("fetch-swept");
        let file = dir.join("emoji.png");
        std::fs::write(&file, b"png").unwrap();
        let url = format!("file://{}", file.display());
        let m = FetchMap::new();
        let t0 = Instant::now();
        assert_eq!(m.begin_at("e", t0), Fetch::Start);
        m.done("e", url.clone());
        assert_eq!(m.begin_at("e", t0), Fetch::Ready(url.clone()));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(m.begin_at("e", t0), Fetch::Start);
        assert_eq!(m.begin_at("e", t0), Fetch::Wait);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
#[path = "disk_cache_net_tests.rs"]
mod net_tests;
