// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Owner-only files and folders for what OST keeps on disk (its state,
//! settings and per-account files): folders 0700, files 0600, written
//! atomically so a crash or a second writer never leaves a torn file.

use std::io::Write;
use std::path::{Path, PathBuf};

/// `$XDG_STATE_HOME/ost`, else `~/.local/state/ost`. None without either:
/// OST never falls back to the shared temp folder for its state.
pub fn state_dir() -> Option<PathBuf> {
    state_dir_from(&|n| std::env::var_os(n))
}

/// `$XDG_RUNTIME_DIR/ost` (per-user, cleared at logout), else
/// `state_dir()/run`: never the shared temp folder.
pub fn runtime_dir() -> Option<PathBuf> {
    runtime_dir_from(&|n| std::env::var_os(n))
}

/// The user's home folder from the password database (for a process
/// started without HOME), if it has one.
#[cfg(unix)]
pub fn passwd_home() -> Option<std::ffi::OsString> {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: getpwuid_r fills `pwd` with pointers into `buf`, both owned
    // here and alive while `pw_dir` is read; a null `res` means not found.
    unsafe {
        let mut pwd: libc::passwd = std::mem::zeroed();
        let mut buf = vec![0 as libc::c_char; 16 * 1024];
        let mut res: *mut libc::passwd = std::ptr::null_mut();
        let rc = libc::getpwuid_r(
            libc::getuid(),
            &mut pwd,
            buf.as_mut_ptr(),
            buf.len(),
            &mut res,
        );
        if rc != 0 || res.is_null() || pwd.pw_dir.is_null() {
            return None;
        }
        let dir = std::ffi::CStr::from_ptr(pwd.pw_dir).to_bytes();
        (!dir.is_empty()).then(|| std::ffi::OsStr::from_bytes(dir).to_os_string())
    }
}

type Env<'a> = &'a dyn Fn(&str) -> Option<std::ffi::OsString>;

fn var(env: Env, name: &str) -> Option<PathBuf> {
    env(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn state_dir_from(env: Env) -> Option<PathBuf> {
    var(env, "XDG_STATE_HOME")
        .or_else(|| var(env, "HOME").map(|h| h.join(".local").join("state")))
        .map(|b| b.join("ost"))
}

fn runtime_dir_from(env: Env) -> Option<PathBuf> {
    var(env, "XDG_RUNTIME_DIR")
        .map(|r| r.join("ost"))
        .or_else(|| state_dir_from(env).map(|d| d.join("run")))
}

/// Create `dir` (and any missing parents, owner-only) and make the folder
/// itself owner-only (0700) even if it was there already.
pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir)?.permissions().mode() & 0o777;
        if mode != 0o700 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

/// A place in order for a snapshot of some kept state, taken while its
/// lock is held: later snapshots get later places (see
/// [`write_private_in_order`]).
pub fn next_snapshot() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
}

/// [`write_private`] a snapshot taken at `order` ([`next_snapshot`]),
/// unless a later snapshot of the same file was written already: two
/// writers that took their snapshots in one order and write them in the
/// other leave the newer one, not the older. Failures are logged as `what`.
pub fn write_private_in_order(path: &Path, bytes: &[u8], order: u64, what: &str) {
    static WRITTEN: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, u64>>> =
        std::sync::Mutex::new(None);
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    let written = written.get_or_insert_with(Default::default);
    if written.get(path).is_some_and(|&w| w >= order) {
        return;
    }
    match write_private(path, bytes) {
        Ok(()) => {
            written.insert(path.to_path_buf(), order);
        }
        Err(e) => tracing::debug!("{what} not kept: {e}"),
    }
}

/// Write `bytes` to `path`, readable only by its owner, atomically: a
/// fresh temporary file of its own (`create_new`, 0600: never an existing
/// file whose mode would stay, never another writer's), synced, renamed
/// over `path`, and the folder synced. Missing folders are made 0700.
/// Two writers at once each replace the file whole; neither tears it.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !dir.exists() {
        create_private_dir(dir)?;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let written = opts.open(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return written;
    }
    // (The rename itself survives a crash once the folder is synced.)
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Make an existing file owner-only (an older OST may have written it
/// with the umask's mode). A link is left alone, never followed.
pub fn make_private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::symlink_metadata(path)
            && m.file_type().is_file()
            && m.permissions().mode() & 0o077 != 0
        {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// An exclusive advisory lock (`flock`) on `<file>.lock` next to a file
/// that several OST processes read, change and write back (one per
/// profile): held until dropped. `None` where the file system can't lock;
/// the caller then goes ahead unlocked.
pub struct FileLock {
    _file: std::fs::File,
}

/// [`FileLock::try_exclusive`]'s answer.
pub enum TryLock {
    /// Ours until dropped.
    Locked(FileLock),
    /// Another holder has it.
    Busy,
    /// The lock file can't be opened or locked here.
    Unavailable,
}

impl FileLock {
    /// [`Self::exclusive`] without waiting: [`TryLock::Busy`] while another
    /// open file (another process) holds it.
    pub fn try_exclusive(path: &Path) -> TryLock {
        let Some(file) = Self::open_lock_file(path) else {
            return TryLock::Unavailable;
        };
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            loop {
                // SAFETY: flock on a descriptor this function owns, open
                // for the call; the lock goes with the file when dropped.
                if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                    break;
                }
                let e = std::io::Error::last_os_error();
                match e.kind() {
                    std::io::ErrorKind::Interrupted => continue,
                    std::io::ErrorKind::WouldBlock => return TryLock::Busy,
                    _ => {
                        tracing::warn!("Could not lock {} ({e})", path.display());
                        return TryLock::Unavailable;
                    }
                }
            }
        }
        TryLock::Locked(Self { _file: file })
    }

    /// The `.<name>.lock` sibling of `path`, opened (created 0600, its
    /// folder made private when missing).
    fn open_lock_file(path: &Path) -> Option<std::fs::File> {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let lock = path.with_file_name(format!(".{name}.lock"));
        if let Some(dir) = lock.parent()
            && !dir.as_os_str().is_empty()
            && !dir.exists()
        {
            create_private_dir(dir).ok()?;
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&lock) {
            Ok(f) => Some(f),
            Err(e) => {
                tracing::warn!("Could not lock {} ({e})", path.display());
                None
            }
        }
    }

    /// Lock the file at `path` (its `.<name>.lock` sibling), waiting for
    /// another holder; interrupted waits (EINTR) are retried.
    pub fn exclusive(path: &Path) -> Option<Self> {
        let file = Self::open_lock_file(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            loop {
                // SAFETY: flock on a descriptor this function owns, open
                // for the call; the lock goes with the file when dropped.
                if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
                    break;
                }
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                tracing::warn!("Could not lock {} ({e})", path.display());
                return None;
            }
        }
        Some(Self { _file: file })
    }
}

/// Where OST keeps what it caches: `$XDG_CACHE_HOME`, else `~/.cache`,
/// else `state_dir()/cache`; each only when absolute (an empty or relative
/// value would put account content in the working folder). Never the
/// shared temp folder: None without any of them.
pub fn cache_base() -> Option<PathBuf> {
    cache_base_from(&|n| std::env::var_os(n))
}

fn cache_base_from(env: Env) -> Option<PathBuf> {
    var(env, "XDG_CACHE_HOME")
        .filter(|p| p.is_absolute())
        .or_else(|| {
            var(env, "HOME")
                .filter(|h| h.is_absolute())
                .map(|h| h.join(".cache"))
        })
        .or_else(|| {
            state_dir_from(env)
                .filter(|s| s.is_absolute())
                .map(|s| s.join("cache"))
        })
}

/// The folder of this profile's account content that can't be fetched
/// again (clip recordings, pasted pictures, documents copied to open them,
/// ...): `<cache>/ost/accounts/first` for the first account's profile,
/// `<cache>/ost/accounts/p-<name>` for an added one (a profile name never
/// has a `.` or `/`, and `p-` keeps it from meeting `first`). Not created:
/// [`account_dir`] makes its folders.
pub fn account_root() -> Option<PathBuf> {
    account_root_from(cache_base()?, crate::config::profile().as_deref())
}

fn account_root_from(base: PathBuf, profile: Option<&str>) -> Option<PathBuf> {
    let leaf = match profile {
        None => "first".to_string(),
        Some(p) if crate::config::valid_profile_name(p) => format!("p-{p}"),
        Some(_) => return None,
    };
    Some(base.join("ost").join("accounts").join(leaf))
}

/// This profile's folder in the runtime folder (`<runtime>/accounts/
/// <first|p-name>`, owner-only, made without following a link): what lasts
/// only until the device restarts (a voicemail being played).
pub fn account_runtime_dir() -> std::io::Result<PathBuf> {
    let rt = runtime_dir()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no runtime folder"))?;
    let leaf = account_leaf(crate::config::profile().as_deref())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad profile name"))?;
    private_dirs_below(&rt, &["accounts", &leaf])
}

/// The runtime folder's [`account_runtime_dir`], not made.
pub fn account_runtime_root() -> Option<PathBuf> {
    Some(
        runtime_dir()?
            .join("accounts")
            .join(account_leaf(crate::config::profile().as_deref())?),
    )
}

fn account_leaf(profile: Option<&str>) -> Option<String> {
    account_root_from(PathBuf::new(), profile)
        .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
}

/// A kind's name: lowercase letters, digits and `-` (it names a folder).
fn valid_kind(kind: &str) -> bool {
    !kind.is_empty()
        && kind
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `kind`'s folder in this profile's [`account_root`] (`recordings`,
/// `pasted`, ...), made with [`private_dirs_below_own_link`]: every folder
/// from `<cache>/ost` down is OST's own and owner-only; `<cache>/ost` may
/// be a link the user made to a folder of theirs, nothing below it.
pub fn account_dir(kind: &str) -> std::io::Result<PathBuf> {
    let base = cache_base()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no cache folder"))?;
    account_dir_in(&base, crate::config::profile().as_deref(), kind)
}

fn account_dir_in(base: &Path, profile: Option<&str>, kind: &str) -> std::io::Result<PathBuf> {
    if !valid_kind(kind) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "bad folder name",
        ));
    }
    let root = account_root_from(base.to_path_buf(), profile)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad profile name"))?;
    let leaf = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    private_dirs_below_own_link(base, &["ost", "accounts", &leaf, kind])
}

/// `base/parts[0]/parts[1]/…`, each folder below `base` made if missing and
/// then opened without following a symbolic link (one there is refused:
/// `ELOOP`), checked to be the user's own and made 0700 through its open
/// descriptor, so no link swapped in between is ever followed or changed.
/// `base` itself (`~/.cache`) may be a link the user made; it is made 0700
/// only when OST creates it.
pub fn private_dirs_below(base: &Path, parts: &[&str]) -> std::io::Result<PathBuf> {
    dirs_below(base, parts, false)
}

/// [`private_dirs_below`], where the first folder (`~/.cache/ost`, Qt's
/// `~/.cache/OST`) may also be a link: one the user made in their own
/// folder (moved to another disk, as 0.6.2 and earlier allowed). It is
/// followed, and what it opens to must be a folder of the user's own,
/// made 0700 through its descriptor like the rest; a link from the second
/// folder down is still refused.
pub fn private_dirs_below_own_link(base: &Path, parts: &[&str]) -> std::io::Result<PathBuf> {
    dirs_below(base, parts, true)
}

#[cfg(unix)]
fn dirs_below(base: &Path, parts: &[&str], first_may_link: bool) -> std::io::Result<PathBuf> {
    use std::ffi::CString;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    if !base.exists() {
        create_private_dir(base)?;
    }
    let cpath = |p: &std::ffi::OsStr| {
        CString::new(p.as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "NUL in path"))
    };
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC;
    // SAFETY: open() with a NUL-terminated path; the result is checked
    // before it is owned.
    let fd = unsafe { libc::open(cpath(base.as_os_str())?.as_ptr(), flags) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: a descriptor open() just returned, owned only here.
    let mut dir = unsafe { OwnedFd::from_raw_fd(fd) };
    let mut path = base.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || *part == "." || *part == ".." || part.contains('/') {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "bad folder name",
            ));
        }
        let c = cpath(std::ffi::OsStr::new(part))?;
        // SAFETY: mkdirat/openat on the open folder `dir` with a
        // NUL-terminated name; results checked.
        if unsafe { libc::mkdirat(dir.as_raw_fd(), c.as_ptr(), 0o700) } != 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(e);
            }
        }
        let nofollow = if i == 0 && first_may_link {
            0
        } else {
            libc::O_NOFOLLOW
        };
        // SAFETY: openat on the open folder `dir` with a NUL-terminated
        // name; the result is checked before it is owned.
        let fd = unsafe { libc::openat(dir.as_raw_fd(), c.as_ptr(), flags | nofollow) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: as above.
        let next = unsafe { OwnedFd::from_raw_fd(fd) };
        // SAFETY: libc::stat is plain data; all zeroes is a valid value.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: fstat fills `st`, a zeroed stat owned here.
        if unsafe { libc::fstat(next.as_raw_fd(), &mut st) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: getuid has no preconditions.
        if st.st_uid != unsafe { libc::getuid() } {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "folder isn't ours",
            ));
        }
        // SAFETY: fchmod on the descriptor owned here.
        if st.st_mode & 0o077 != 0 && unsafe { libc::fchmod(next.as_raw_fd(), 0o700) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        path.push(part);
        dir = next;
    }
    Ok(path)
}

#[cfg(not(unix))]
fn dirs_below(base: &Path, parts: &[&str], _first_may_link: bool) -> std::io::Result<PathBuf> {
    let p = parts.iter().fold(base.to_path_buf(), |p, s| p.join(s));
    create_private_dir(&p)?;
    Ok(p)
}

/// The folders whose files a sent message's device copies may be
/// ([`remove_account_file`]).
pub const ACCOUNT_FILE_KINDS: [&str; 2] = ["recordings", "pasted"];

/// Delete a device copy a message carried (a clip's recording, a pasted
/// picture) when it is a file right in one of this profile's
/// [`ACCOUNT_FILE_KINDS`] folders; anything else is left alone. Whether it
/// went.
pub fn remove_account_file(path: &Path) -> bool {
    account_root().is_some_and(|root| remove_account_file_in(&root, path))
}

fn remove_account_file_in(root: &Path, path: &Path) -> bool {
    ACCOUNT_FILE_KINDS
        .iter()
        .any(|k| remove_file_inside(&root.join(k), path))
}

/// A new file `name` in `dir`, owner-only (0600) and never an existing
/// file or link (`create_new`: a link at that name fails, unfollowed).
pub fn create_private_file(dir: &Path, name: &str) -> std::io::Result<std::fs::File> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "bad file name",
        ));
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(dir.join(name))
}

/// Delete `path` when it is a file right inside `dir` (never a link, never
/// one in a folder below or outside: a path from elsewhere is only read).
/// Whether it went.
pub fn remove_file_inside(dir: &Path, path: &Path) -> bool {
    if path.parent() != Some(dir) || path.file_name().is_none_or(|n| n == "." || n == "..") {
        return false;
    }
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_file() => std::fs::remove_file(path).is_ok(),
        _ => false,
    }
}

/// Delete a folder OST made and all in it; a link in it is removed, never
/// followed (`remove_dir_all`), and a link in its place is removed itself.
/// Missing is fine.
pub fn remove_private_dir(dir: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(m) if m.file_type().is_symlink() => std::fs::remove_file(dir),
        Ok(_) => match std::fs::remove_dir_all(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        },
    }
}

/// Delete the files right inside `dir` that OST named (`ours`), older than
/// `older_than` and that nothing still needs (`keep`): earlier versions'
/// leftovers. Links, folders and other names are left alone; `dir` itself
/// must be a real folder. How many went (counts, not names, are logged).
pub fn sweep_files(
    dir: &Path,
    ours: &dyn Fn(&str) -> bool,
    keep: &dyn Fn(&Path) -> bool,
    older_than: std::time::Duration,
) -> usize {
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_dir()) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let now = std::time::SystemTime::now();
    let mut gone = 0;
    for e in entries.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        if !ft.is_file() || !ours(name) {
            continue;
        }
        let path = e.path();
        let old = std::fs::symlink_metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age >= older_than));
        if old && !keep(&path) && remove_file_inside(dir, &path) {
            gone += 1;
        }
    }
    gone
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ost-private-fs-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[cfg(unix)]
    fn mode(p: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    // TASK-0707 (Codex on #486): snapshots written out of order leave the
    // newer one.
    #[test]
    fn an_older_snapshot_never_overwrites_a_newer_one() {
        let d = dir("order");
        let f = d.join("kept.json");
        let (older, newer) = (next_snapshot(), next_snapshot());
        write_private_in_order(&f, b"newer", newer, "test");
        write_private_in_order(&f, b"older", older, "test");
        assert_eq!(std::fs::read(&f).unwrap(), b"newer");
        let latest = next_snapshot();
        write_private_in_order(&f, b"latest", latest, "test");
        assert_eq!(std::fs::read(&f).unwrap(), b"latest");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    #[cfg(unix)]
    fn files_are_0600_in_0700_folders_and_replace_older_modes() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("modes");
        let f = d.join("sub").join("state.json");
        write_private(&f, b"{}").unwrap();
        assert_eq!(mode(&f), 0o600);
        assert_eq!(mode(&d.join("sub")), 0o700);
        // An older file written 0644 becomes 0600 when written again.
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&f, b"[]").unwrap();
        assert_eq!(mode(&f), 0o600);
        assert_eq!(std::fs::read(&f).unwrap(), b"[]");
        // An existing folder is made owner-only.
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        create_private_dir(&d).unwrap();
        assert_eq!(mode(&d), 0o700);
        // make_private fixes a file left 0644.
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        make_private(&f);
        assert_eq!(mode(&f), 0o600);
        // No temporary files are left behind.
        assert_eq!(std::fs::read_dir(d.join("sub")).unwrap().count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn concurrent_writers_never_tear_the_file() {
        let d = dir("concurrent");
        let f = d.join("x.json");
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let f = f.clone();
                std::thread::spawn(move || {
                    for i in 0..40 {
                        let body = serde_json::to_vec(&vec![t * 1000 + i; 500]).unwrap();
                        write_private(&f, &body).unwrap();
                        let back: Vec<u32> =
                            serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
                        assert_eq!(back.len(), 500);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_lock_is_exclusive() {
        let d = dir("lock");
        let f = d.join("accounts.json");
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let f = f.clone();
                let counter = counter.clone();
                std::thread::spawn(move || {
                    for _ in 0..20 {
                        // flock locks are per open file: each thread's own
                        // open shuts the others out like another process.
                        let _l = FileLock::exclusive(&f).expect("lock");
                        let n: u32 = std::fs::read_to_string(&f)
                            .ok()
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        write_private(&f, (n + 1).to_string().as_bytes()).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "80");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn the_home_folder_comes_from_the_password_database() {
        let home = passwd_home().expect("the test user has a home");
        assert!(std::path::Path::new(&home).is_absolute());
    }

    #[test]
    fn no_temp_folder_fallback() {
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |n: &str| {
                vars.iter()
                    .find(|(k, _)| *k == n)
                    .map(|(_, v)| std::ffi::OsString::from(v))
            }
        };
        let none = env(&[]);
        assert_eq!(state_dir_from(&none), None);
        assert_eq!(runtime_dir_from(&none), None);
        let home = env(&[("HOME", "/home/u"), ("XDG_STATE_HOME", "")]);
        assert_eq!(
            state_dir_from(&home),
            Some(PathBuf::from("/home/u/.local/state/ost"))
        );
        assert_eq!(
            runtime_dir_from(&home),
            Some(PathBuf::from("/home/u/.local/state/ost/run"))
        );
        let xdg = env(&[("XDG_STATE_HOME", "/s"), ("XDG_RUNTIME_DIR", "/run/user/1")]);
        assert_eq!(state_dir_from(&xdg), Some(PathBuf::from("/s/ost")));
        assert_eq!(
            runtime_dir_from(&xdg),
            Some(PathBuf::from("/run/user/1/ost"))
        );
    }
}

#[cfg(all(test, unix))]
#[path = "private_fs_edge_tests.rs"]
mod edge_tests;

#[cfg(all(test, unix))]
#[cfg_attr(ost_coverage, coverage(off))]
mod account_dir_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ost-account-dir-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn mode(p: &Path) -> u32 {
        std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777
    }

    fn env<'a>(
        pairs: &'a [(&'a str, &'a str)],
    ) -> impl Fn(&str) -> Option<std::ffi::OsString> + 'a {
        move |n| {
            pairs
                .iter()
                .find(|(k, _)| *k == n)
                .map(|(_, v)| std::ffi::OsString::from(v))
        }
    }

    #[test]
    fn the_cache_base_is_never_relative_or_the_temp_folder() {
        assert_eq!(
            cache_base_from(&env(&[("XDG_CACHE_HOME", "/c"), ("HOME", "/h")])),
            Some("/c".into())
        );
        // Empty or relative: the next one.
        assert_eq!(
            cache_base_from(&env(&[("XDG_CACHE_HOME", ""), ("HOME", "/h")])),
            Some("/h/.cache".into())
        );
        assert_eq!(
            cache_base_from(&env(&[("XDG_CACHE_HOME", "rel"), ("HOME", "/h")])),
            Some("/h/.cache".into())
        );
        assert_eq!(
            cache_base_from(&env(&[("XDG_STATE_HOME", "/s")])),
            Some("/s/ost/cache".into())
        );
        assert_eq!(cache_base_from(&env(&[("HOME", "rel")])), None);
        assert_eq!(cache_base_from(&env(&[])), None);
    }

    #[test]
    fn each_profile_has_its_own_folder() {
        let b = PathBuf::from("/c");
        assert_eq!(
            account_root_from(b.clone(), None),
            Some("/c/ost/accounts/first".into())
        );
        assert_eq!(
            account_root_from(b.clone(), Some("work")),
            Some("/c/ost/accounts/p-work".into())
        );
        // A profile named "first" doesn't meet the first account's.
        assert_eq!(
            account_root_from(b.clone(), Some("first")),
            Some("/c/ost/accounts/p-first".into())
        );
        assert_eq!(account_root_from(b, Some("../x")), None);
    }

    #[test]
    fn its_folders_are_made_owner_only_and_old_open_ones_closed() {
        let base = tmp("modes");
        // An earlier version's ~/.cache/ost with the umask's rights.
        std::fs::create_dir(base.join("ost")).unwrap();
        std::fs::set_permissions(base.join("ost"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let d = account_dir_in(&base, Some("work"), "pasted").unwrap();
        assert_eq!(d, base.join("ost/accounts/p-work/pasted"));
        for p in [
            "ost",
            "ost/accounts",
            "ost/accounts/p-work",
            "ost/accounts/p-work/pasted",
        ] {
            assert_eq!(mode(&base.join(p)), 0o700, "{p}");
        }
        assert!(account_dir_in(&base, None, "../x").is_err());
        assert!(account_dir_in(&base, None, "Pasted").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_link_on_the_way_is_refused_and_its_target_left_alone() {
        let base = tmp("link");
        let elsewhere = tmp("elsewhere");
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::create_dir_all(base.join("ost")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, base.join("ost/accounts")).unwrap();
        assert!(account_dir_in(&base, None, "pasted").is_err());
        // Nothing made or changed through it.
        assert_eq!(mode(&elsewhere), 0o755);
        assert!(!elsewhere.join("first").exists());
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }

    /// `~/.cache/ost` moved to another disk and linked: still used, as in
    /// 0.6.2; only that first folder may be a link.
    #[test]
    fn the_users_own_link_for_the_ost_folder_is_followed() {
        let base = tmp("ostlink");
        let disk = tmp("disk");
        std::fs::set_permissions(&disk, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&disk, base.join("ost")).unwrap();
        let d = account_dir_in(&base, None, "pasted").unwrap();
        assert_eq!(d, base.join("ost/accounts/first/pasted"));
        assert!(disk.join("accounts/first/pasted").is_dir());
        assert_eq!(mode(&disk), 0o700);
        assert_eq!(mode(&disk.join("accounts/first/pasted")), 0o700);
        // A link to a file, or one dangling: refused.
        let f = tmp("ostfile");
        let base2 = tmp("ostlink2");
        std::fs::write(f.join("x"), b"x").unwrap();
        std::os::unix::fs::symlink(f.join("x"), base2.join("ost")).unwrap();
        assert!(account_dir_in(&base2, None, "pasted").is_err());
        let base3 = tmp("ostlink3");
        std::os::unix::fs::symlink(base3.join("none"), base3.join("ost")).unwrap();
        assert!(account_dir_in(&base3, None, "pasted").is_err());
        // Strict where no link is expected.
        assert!(private_dirs_below(&base, &["ost", "accounts"]).is_err());
        for p in [&base, &disk, &f, &base2, &base3] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn a_new_file_is_owner_only_and_never_over_a_link() {
        let d = tmp("file");
        let target = d.join("target");
        std::fs::write(&target, b"keep").unwrap();
        std::os::unix::fs::symlink(&target, d.join("x.png")).unwrap();
        assert!(create_private_file(&d, "x.png").is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"keep");
        create_private_file(&d, "y.png").unwrap();
        assert_eq!(mode(&d.join("y.png")), 0o600);
        assert!(create_private_file(&d, "../z").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_a_file_right_inside_is_removed() {
        let d = tmp("inside");
        let out = tmp("outside");
        std::fs::write(d.join("a.png"), b"").unwrap();
        std::fs::write(out.join("b.png"), b"").unwrap();
        std::fs::create_dir(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/c.png"), b"").unwrap();
        std::os::unix::fs::symlink(out.join("b.png"), d.join("link.png")).unwrap();
        assert!(!remove_file_inside(&d, &out.join("b.png")));
        assert!(!remove_file_inside(&d, &d.join("sub/c.png")));
        assert!(!remove_file_inside(&d, &d.join("sub/../a.png")));
        assert!(!remove_file_inside(&d, &d.join("link.png")));
        assert!(out.join("b.png").exists() && d.join("sub/c.png").exists());
        assert!(remove_file_inside(&d, &d.join("a.png")));
        assert!(!d.join("a.png").exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn a_sent_messages_copy_goes_only_from_this_profiles_folders() {
        let base = tmp("acct-file");
        let root = base.join("ost/accounts/p-work");
        let other = base.join("ost/accounts/first/pasted");
        for d in [
            root.join("pasted"),
            root.join("recordings"),
            other.clone(),
            base.join("dl"),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        for f in [
            root.join("pasted/a.png"),
            root.join("recordings/clip-1.mp4"),
            other.join("b.png"),
            base.join("dl/c.png"),
        ] {
            std::fs::write(f, b"").unwrap();
        }
        assert!(remove_account_file_in(&root, &root.join("pasted/a.png")));
        assert!(remove_account_file_in(
            &root,
            &root.join("recordings/clip-1.mp4")
        ));
        // Another profile's, the user's own, one reached through `..`.
        assert!(!remove_account_file_in(&root, &other.join("b.png")));
        assert!(!remove_account_file_in(&root, &base.join("dl/c.png")));
        assert!(!remove_account_file_in(
            &root,
            &root.join("pasted/../../first/pasted/b.png")
        ));
        assert!(other.join("b.png").exists() && base.join("dl/c.png").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn removing_a_folder_never_follows_a_link_in_it() {
        let d = tmp("rm");
        let out = tmp("rm-out");
        std::fs::write(out.join("theirs"), b"").unwrap();
        std::os::unix::fs::symlink(&out, d.join("link")).unwrap();
        remove_private_dir(&d).unwrap();
        assert!(!d.exists());
        assert!(out.join("theirs").exists());
        // A link in the folder's place goes itself.
        let l = tmp("rm-l").join("l");
        std::os::unix::fs::symlink(&out, &l).unwrap();
        remove_private_dir(&l).unwrap();
        assert!(out.join("theirs").exists());
        remove_private_dir(&d).unwrap();
        let _ = std::fs::remove_dir_all(&out);
        let _ = std::fs::remove_dir_all(l.parent().unwrap());
    }

    #[test]
    fn the_sweep_takes_only_ours_old_and_unneeded() {
        let d = tmp("sweep");
        let out = tmp("sweep-out");
        for n in ["clip-1.mp4", "clip-2.mp4", "notes.txt"] {
            std::fs::write(d.join(n), b"").unwrap();
        }
        std::fs::write(out.join("clip-9.mp4"), b"").unwrap();
        std::os::unix::fs::symlink(out.join("clip-9.mp4"), d.join("clip-3.mp4")).unwrap();
        std::fs::create_dir(d.join("clip-4.mp4")).unwrap();
        let ours = |n: &str| n.starts_with("clip-") && n.ends_with(".mp4");
        let named = d.join("clip-2.mp4");
        let keep = |p: &Path| p == named;
        // Not old enough: nothing.
        assert_eq!(
            sweep_files(&d, &ours, &keep, std::time::Duration::from_secs(3600)),
            0
        );
        assert_eq!(sweep_files(&d, &ours, &keep, std::time::Duration::ZERO), 1);
        assert!(!d.join("clip-1.mp4").exists());
        // Kept: the named one, another name, the link and its target, a folder.
        assert!(d.join("clip-2.mp4").exists() && d.join("notes.txt").exists());
        assert!(d.join("clip-3.mp4").symlink_metadata().is_ok() && out.join("clip-9.mp4").exists());
        assert!(d.join("clip-4.mp4").is_dir());
        // A link in the folder's place: nothing.
        let l = tmp("sweep-l").join("l");
        std::os::unix::fs::symlink(&out, &l).unwrap();
        assert_eq!(
            sweep_files(&l, &|_| true, &|_| false, std::time::Duration::ZERO),
            0
        );
        assert!(out.join("clip-9.mp4").exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&out);
        let _ = std::fs::remove_dir_all(l.parent().unwrap());
    }
}
