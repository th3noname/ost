// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A harness run's own config folder (test-harness builds, TASK-1047).
//!
//! OST keeps its settings per device, not per profile: desktop.json and
//! ddv.json in `$XDG_CONFIG_HOME/ost`, and the autostart entry in
//! `$XDG_CONFIG_HOME/autostart`. A harness mode that changes a setting (the
//! theme, a meeting control, the notification corner...) would change it
//! for every profile on the PC and for whoever runs OST there next, and
//! putting it back at the end doesn't cover a crash, a kill or two runs at
//! once.
//!
//! So every harness run (`harness_guard::harness_flags`) starts here, in
//! one place, before any thread: it gets a folder of its own
//! (`OST_HARNESS_CONFIG`, in OST's runtime folder) that starts as a copy of
//! the device's settings, and desktop.json (`OST_HARNESS_SETTINGS`),
//! ddv.json and the autostart entry are read and written there. When the
//! run ends, the device's own config files are compared with how they were
//! at the start; any change is named (`HARNESS-CONFIG-CHANGED:`) and the run
//! fails with [`CHANGED_STATUS`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The exit status of a harness run that changed the device's config.
pub const CHANGED_STATUS: i32 = 6;

/// The device's settings files a run's folder starts with.
const COPIED: &[&str] = &["desktop.json", "ddv.json"];

/// What a file under the device's config held at the start: its length
/// and a hash of its bytes.
type Stamp = (u64, u64);

/// A harness run's own config folder, and the device's config as it was
/// when the run started.
pub struct Isolation {
    /// The run's folder (removed at the end).
    pub dir: PathBuf,
    watched: Vec<PathBuf>,
    before: BTreeMap<PathBuf, Stamp>,
}

/// `$XDG_CONFIG_HOME` (or `~/.config`), whatever a run is given.
pub fn device_config_base() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// What the check watches: OST's config folder and its autostart entry.
fn watched(base: &Path) -> Vec<PathBuf> {
    vec![
        base.join("ost"),
        base.join("autostart").join("ost-desktop.desktop"),
    ]
}

/// Every file under `paths` with its stamp. A watched path that is itself a
/// link (`~/.config/ost` linked to a folder elsewhere) is followed; links
/// further down are not, so a link can't make a cycle.
pub fn snapshot(paths: &[PathBuf]) -> BTreeMap<PathBuf, Stamp> {
    let mut out = BTreeMap::new();
    let mut todo: Vec<(PathBuf, bool)> = paths.iter().map(|p| (p.clone(), true)).collect();
    while let Some((p, root)) = todo.pop() {
        let meta = if root {
            std::fs::metadata(&p)
        } else {
            std::fs::symlink_metadata(&p)
        };
        let Ok(meta) = meta else {
            continue;
        };
        if meta.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                todo.extend(rd.flatten().map(|e| (e.path(), false)));
            }
        } else if let Ok(bytes) = std::fs::read(&p) {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            bytes.hash(&mut h);
            out.insert(p, (meta.len(), h.finish()));
        } else {
            out.insert(p, (meta.len(), 0));
        }
    }
    out
}

/// The files that were added, removed or changed between two snapshots.
pub fn changes(before: &BTreeMap<PathBuf, Stamp>, now: &BTreeMap<PathBuf, Stamp>) -> Vec<String> {
    let mut out = Vec::new();
    for (p, s) in now {
        match before.get(p) {
            None => out.push(format!("{} (added)", p.display())),
            Some(b) if b != s => out.push(format!("{} (changed)", p.display())),
            _ => {}
        }
    }
    for p in before.keys().filter(|p| !now.contains_key(*p)) {
        out.push(format!("{} (removed)", p.display()));
    }
    out
}

/// Make the run's folder under `runtime` (a copy of the device's settings
/// from `base/ost`) and take the snapshot. (A settings file the run was
/// given, `OST_HARNESS_SETTINGS`, is kept by `isolate`; the folder is still
/// made, for ddv.json and the autostart entry.)
pub fn prepare(base: &Path, runtime: &Path, tag: &str) -> std::io::Result<Isolation> {
    let watched = watched(base);
    let before = snapshot(&watched);
    let dir =
        teams_cli::private_files::private_dir(&runtime.join(format!("harness-config-{tag}")))?;
    for name in COPIED {
        if let Ok(bytes) = std::fs::read(base.join("ost").join(name)) {
            write_private(&dir.join(name), &bytes)?;
        }
    }
    Ok(Isolation {
        dir,
        watched,
        before,
    })
}

/// A file only its owner can read, written whole.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)?.write_all(bytes)
}

/// The run's own place for a device config file (`name`: desktop.json,
/// ddv.json, autostart), when this process is an isolated harness run.
pub fn own_path(name: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("OST_HARNESS_CONFIG").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(dir).join(name))
}

/// Set on another account's window that an isolated harness run starts (the
/// account switcher, Add account): that window has no harness flags, but it is
/// part of the run, so it gets a folder of its own too.
pub const CHILD_MARK: &str = "OST_HARNESS_CHILD";

/// The environment of another account's window started from this process:
/// in an isolated run (`isolated`), not this run's folder (the run removes
/// it at its end, while that window may still be running) but the mark, so
/// that window makes, checks and removes a folder of its own. Unchanged
/// otherwise.
pub fn child_env(cmd: &mut std::process::Command, isolated: bool) {
    if isolated {
        cmd.env_remove("OST_HARNESS_CONFIG");
        cmd.env_remove("OST_HARNESS_SETTINGS");
        cmd.env(CHILD_MARK, "1");
    }
}

/// Whether this process is isolated: a harness run, or a window such a run
/// started ([`CHILD_MARK`]). (Test-harness builds only call this; a release
/// build never isolates and ignores the mark.)
pub fn wanted(harness: bool, mark: Option<std::ffi::OsString>) -> bool {
    harness || mark.is_some_and(|m| m == "1")
}

/// Start a harness run in a folder of its own: called once in `main`,
/// first, while no other thread exists. Nothing when `harness` is false.
/// Without a runtime folder the run is refused: it would write the
/// device's settings.
pub fn isolate(harness: bool) -> Result<Option<Isolation>, String> {
    isolate_in(
        harness,
        device_config_base(),
        own_path("").filter(|d| d.is_dir()),
        || teams_cli::api::harness_guard::set_config_isolated(true),
    )
}

/// [`isolate`] with its inputs given: the device's config base, the folder
/// a run that restarted itself came with (`reuse`), and `mark`, which tells
/// the library this process is isolated. `mark` runs on every path that
/// returns a folder: a window a run started that restarts itself (Save and
/// restart, a sign-out) takes the `reuse` path and is no harness run, so
/// without it ddv.json would go to the device's file (TASK-1047).
fn isolate_in(
    harness: bool,
    base: Option<PathBuf>,
    reuse: Option<PathBuf>,
    mark: impl FnOnce(),
) -> Result<Option<Isolation>, String> {
    if !harness {
        return Ok(None);
    }
    let base = base.ok_or("no config folder (neither XDG_CONFIG_HOME nor HOME)")?;
    // A run that restarted itself (Save and restart) keeps its folder: it
    // came with the environment, and the settings it saved are there.
    let iso = if let Some(dir) = reuse {
        let watched = watched(&base);
        let before = snapshot(&watched);
        Isolation {
            dir,
            watched,
            before,
        }
    } else {
        let runtime = teams_cli::private_files::runtime_dir()
            .map_err(|e| format!("no runtime folder for the run's config: {e}"))?;
        let tag = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let iso =
            prepare(&base, &runtime, &tag).map_err(|e| format!("the run's config folder: {e}"))?;
        // SAFETY: called first thing in `main`, before any other thread exists
        // to read the environment.
        unsafe {
            std::env::set_var("OST_HARNESS_CONFIG", &iso.dir);
            if std::env::var_os("OST_HARNESS_SETTINGS").is_none_or(|p| p.is_empty()) {
                std::env::set_var("OST_HARNESS_SETTINGS", iso.dir.join("desktop.json"));
            }
        }
        iso
    };
    // (The library's files that follow the folder, ddv.json, ask this: a
    // window a run started is no harness run but keeps its config here too.)
    mark();
    Ok(Some(iso))
}

impl Isolation {
    /// At the process's end: the device config files changed since the
    /// run started, each said on stderr as `HARNESS-CONFIG-CHANGED: <file>
    /// (...)`. True when something changed: the run fails.
    ///
    /// `restarting`: the run goes on in a new process (Save and restart)
    /// that takes its own snapshot, so what changed so far is kept in the
    /// run's folder ([`CARRIED`]) for the last process to fail on, and the
    /// folder stays. Otherwise the folder is removed.
    pub fn finish(self, restarting: bool) -> bool {
        let carried = self.dir.join(CARRIED);
        let mut changed: Vec<String> = std::fs::read_to_string(&carried)
            .map(|t| t.lines().map(str::to_string).collect())
            .unwrap_or_default();
        for c in changes(&self.before, &snapshot(&self.watched)) {
            if !changed.contains(&c) {
                changed.push(c);
            }
        }
        for c in &changed {
            eprintln!("HARNESS-CONFIG-CHANGED: {c}: {WHY}");
        }
        if restarting {
            if !changed.is_empty() {
                let _ = write_private(&carried, changed.join("\n").as_bytes());
            }
        } else {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
        !changed.is_empty()
    }
}

/// What a finding says: the comparison can't tell who wrote the file.
pub const WHY: &str = "the device's config changed during this harness run (by it, or by another OST on this PC); \
a harness run must leave it alone (TASK-1047)";

/// The file in the run's folder that carries findings across a restart.
const CARRIED: &str = "config-changed.txt";

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
#[path = "harness_config_tests.rs"]
mod tests;
