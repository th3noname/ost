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
/// with the umask's mode).
pub fn make_private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::metadata(path)
            && m.is_file()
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

#[cfg(test)]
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
