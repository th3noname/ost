// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Configuration and credential storage

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::auth::{StoredToken, TokenStore};
use crate::identity::{AccountIdentity, tenant_id_from_jwt};

/// Application configuration
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Stored AAD access token (audience: api.spaces.skype.com)
    pub access_token: Option<StoredToken>,
    /// Stored AAD refresh token
    pub refresh_token: Option<String>,
    /// User's tenant ID (from last login)
    pub tenant_id: Option<String>,
    /// Stored Skype token (from authsvc exchange)
    pub skype_token: Option<StoredToken>,
    /// Stored Graph API access token (audience: graph.microsoft.com)
    pub graph_token: Option<StoredToken>,
    /// Stored IC3 token (audience: ic3.teams.office.com)
    pub ic3_token: Option<StoredToken>,
    /// Stored recorder service token (audience: 4580fd1d-e5a3-4f56-9ad1-aab0e3bf8f76)
    pub recorder_token: Option<StoredToken>,
    /// Regional endpoint URLs from authsvc response (JSON stored as string for TOML compat)
    pub region_gtms: Option<String>,
    /// How the stored tokens were signed in: None for the device code (Teams
    /// desktop's client), "teams-web" for the browser sign-in (Teams on the
    /// web's client). Not a secret; kept when signing out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_flow: Option<String>,
    /// When a browser sign-in's refresh token ends (Unix seconds): a
    /// single-page app's lasts 24 hours from sign-in, and redeeming it
    /// doesn't extend it. Until shortly before then the tokens are renewed
    /// over HTTPS; then the web view signs in again silently (TASK-0492).
    /// Not a secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token_ends: Option<u64>,
    /// Teams' authz `licenseDetails` (JSON as a string, like region_gtms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_details: Option<String>,
    /// True when the tokens above live in the desktop keyring instead of
    /// this file; the file then holds no secrets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tokens_in_keyring: bool,
    /// Keep the tokens in this file when there is no keyring (opt-in,
    /// weaker than the keyring; Settings ▸ Accounts or `OST_NO_KEYRING=1`).
    /// Not a secret; kept when signing out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_token_file: bool,
    /// The signed-in account, filled in when its tokens are stored (sign-in
    /// and refresh). Not a secret: it is what the app shows as "you".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<AccountIdentity>,
}

/// A config's debug print names its tokens (redacted: length only) and
/// shows the rest, so it can't put a token in a log.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("access_token", &self.access_token)
            .field(
                "refresh_token",
                &crate::auth::tokens::redacted(&self.refresh_token),
            )
            .field("tenant_id", &self.tenant_id)
            .field("skype_token", &self.skype_token)
            .field("graph_token", &self.graph_token)
            .field("ic3_token", &self.ic3_token)
            .field("recorder_token", &self.recorder_token)
            .field("region_gtms", &self.region_gtms.as_ref().map(|_| "…"))
            .field("auth_flow", &self.auth_flow)
            .field("refresh_token_ends", &self.refresh_token_ends)
            .field(
                "license_details",
                &self.license_details.as_ref().map(|_| "…"),
            )
            .field("tokens_in_keyring", &self.tokens_in_keyring)
            .field("allow_token_file", &self.allow_token_file)
            .field("identity", &self.identity)
            .finish()
    }
}

/// Every secret in [`Config`], stored as one keyring entry.
#[derive(Default, Clone, Serialize, Deserialize)]
struct Secrets {
    access_token: Option<StoredToken>,
    refresh_token: Option<String>,
    skype_token: Option<StoredToken>,
    graph_token: Option<StoredToken>,
    ic3_token: Option<StoredToken>,
    recorder_token: Option<StoredToken>,
}

impl Secrets {
    fn any(&self) -> bool {
        self.access_token.is_some()
            || self.refresh_token.is_some()
            || self.skype_token.is_some()
            || self.graph_token.is_some()
            || self.ic3_token.is_some()
            || self.recorder_token.is_some()
    }

    fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

mod portal_secret;

const KEYRING_SERVICE: &str = "ost";
const KEYRING_ACCOUNT: &str = "teams-tokens";

/// A second account's profile (`OST_PROFILE=name`): its own config folder
/// and keyring entry, so two accounts can be signed in side by side.
pub fn profile() -> Option<String> {
    std::env::var("OST_PROFILE")
        .ok()
        .map(|p| p.trim().to_string())
        .filter(|p| valid_profile_name(p))
}

/// A profile's name: letters, digits, `-` and `_` only (it names a folder
/// and files, so never a path).
pub fn valid_profile_name(p: &str) -> bool {
    !p.is_empty()
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The keyring account the tokens live under ("teams-tokens", or
/// "teams-tokens:{profile}"). In a Flatpak the config folder is the
/// sandbox's own (~/.var/app/{app id}/config) but the desktop keyring is
/// the host's, so the account also carries the app id
/// ("teams-tokens@io.github.RandyNorthrup.ost"): the sandbox's sign-in
/// never replaces an OST installed on the host.
fn keyring_account() -> String {
    let account = match profile() {
        Some(p) => format!("{KEYRING_ACCOUNT}:{p}"),
        None => KEYRING_ACCOUNT.to_string(),
    };
    match std::env::var("FLATPAK_ID")
        .ok()
        .filter(|id| !id.trim().is_empty())
    {
        Some(id) => format!("{account}@{}", id.trim()),
        None => account,
    }
}

/// `OST_NO_KEYRING=1`: don't use the keyring; keep the tokens in the
/// config file (an explicit opt-in for headless machines and CI).
pub fn keyring_disabled() -> bool {
    no_keyring_opt_in(std::env::var_os("OST_NO_KEYRING").as_deref())
}

/// Whether `OST_NO_KEYRING`'s value opts in to the token file: only `1`,
/// `true`, `yes` or `on` (any case). Unset, empty, `0`, `false` and
/// anything else keep the keyring, so `OST_NO_KEYRING=0` never selects
/// the weaker file by accident.
fn no_keyring_opt_in(value: Option<&std::ffi::OsStr>) -> bool {
    value.and_then(|v| v.to_str()).is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// This profile's keyring entry, for signing out. With `OST_NO_KEYRING=1`
/// there is one only while the profile's tokens are in the keyring
/// (another run of the profile without the variable, such as OST or
/// `teams-cli`, moved them there; TASK-0368). Otherwise such a run never
/// contacts the keyring.
fn keyring_entry(tokens_in_keyring: impl FnOnce() -> bool) -> Option<Box<dyn SecretStore>> {
    if keyring_disabled() && !tokens_in_keyring() {
        return None;
    }
    open_secret_store()
}

/// Where this profile's tokens are kept: in OST's Flatpak, a file sealed
/// with the desktop's Secret portal (portal_secret: the sandbox needs no
/// access to the session's Secret Service); otherwise, or when the portal
/// gives no secret, the desktop keyring (Secret Service).
fn open_secret_store() -> Option<Box<dyn SecretStore>> {
    if portal_secret::in_flatpak()
        && let Some(store) = Config::config_dir()
            .ok()
            .and_then(|d| portal_secret::PortalStore::open(&d, &keyring_account()))
    {
        return Some(Box::new(store));
    }
    keyring_store_off_tokio();
    keyring::Entry::new(KEYRING_SERVICE, &keyring_account())
        .ok()
        .map(|e| Box::new(e) as Box<dyn SecretStore>)
}

/// Opens keyring's Secret Service store (its D-Bus connection) on a thread
/// of its own, once. zbus 6 puts a new connection on Tokio when a Tokio
/// runtime is current on the thread that builds it, and the store keeps its
/// connection for the life of the process: built on a Tokio worker, every
/// later keyring call would wait on that runtime's workers, and a call made
/// from one of them could wait on itself. Built where no runtime is current,
/// the connection runs on zbus's own runtime, which each blocking call drives
/// on the calling thread, as zbus 5's async-io did (TASK-0516).
fn keyring_store_off_tokio() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let opened = std::thread::Builder::new()
            .name("keyring-open".into())
            .spawn(|| keyring::Entry::store_status().is_ok())
            .map(|t| t.join().unwrap_or(false));
        if !matches!(opened, Ok(true)) {
            tracing::debug!("the keyring's Secret Service store didn't open");
        }
    });
}

/// This profile's keyring entry, opened on first use: a load or save asks
/// for it only when it needs the keyring. An `OST_NO_KEYRING` run opens it
/// only when the config it just read names the keyring (another run moved
/// the tokens there), so it reads them from there, then puts them back in
/// the file at its next save (TASK-0368).
struct LazyKeyring(std::cell::OnceCell<Option<Box<dyn SecretStore>>>);

impl LazyKeyring {
    fn new() -> Self {
        Self(std::cell::OnceCell::new())
    }

    fn get(&self) -> Option<&dyn SecretStore> {
        self.0.get_or_init(open_secret_store).as_deref()
    }
}

/// Whether the config file at `path` says the tokens are in the keyring.
fn on_disk_in_keyring(path: &std::path::Path) -> bool {
    #[derive(Deserialize)]
    struct Flag {
        #[serde(default)]
        tokens_in_keyring: bool,
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|t| toml::from_str::<Flag>(&t).ok())
        .is_some_and(|f| f.tokens_in_keyring)
}

/// Where the signed-in account's tokens are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenStorage {
    /// The desktop keyring (Secret Service): the default.
    Keyring,
    /// The config file (0600), as the user chose (`OST_NO_KEYRING=1` or
    /// Settings): weaker than the keyring.
    File,
    /// Only this run's memory: there is no working keyring and no opt-in
    /// to the file, so the next start asks to sign in again.
    Memory,
}

/// A secret store for the tokens (the keyring; a fake in tests).
trait SecretStore {
    fn get(&self) -> std::result::Result<Option<String>, String>;
    fn set(&self, json: &str) -> std::result::Result<(), String>;
    fn delete(&self) -> std::result::Result<(), String>;
}

impl SecretStore for keyring::Entry {
    fn get(&self) -> std::result::Result<Option<String>, String> {
        match self.get_password() {
            Ok(j) => Ok(Some(j)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn set(&self, json: &str) -> std::result::Result<(), String> {
        self.set_password(json).map_err(|e| e.to_string())
    }
    fn delete(&self) -> std::result::Result<(), String> {
        match self.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Tokens kept in memory only (no keyring, no opt-in), by keyring account
/// (one per profile), so every `Config::load` in this run finds them.
static MEMORY: std::sync::Mutex<Vec<(String, Secrets)>> = std::sync::Mutex::new(Vec::new());
/// Where the last load or save kept the tokens.
static STORAGE: std::sync::Mutex<Option<TokenStorage>> = std::sync::Mutex::new(None);

fn memory_get(account: &str) -> Option<Secrets> {
    MEMORY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(a, _)| a == account)
        .map(|(_, s)| s.clone())
}

fn memory_set(account: &str, secrets: Option<Secrets>) {
    invalidate_cache();
    let mut m = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|(a, _)| a != account);
    if let Some(s) = secrets {
        m.push((account.to_string(), s));
    }
}

fn note_storage(s: TokenStorage) {
    *STORAGE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

/// Where this run keeps the tokens (for Settings): the file when opted
/// in, memory when the keyring didn't work, else the keyring.
pub fn token_storage() -> TokenStorage {
    if keyring_disabled() {
        return TokenStorage::File;
    }
    STORAGE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or(TokenStorage::Keyring)
}

/// What a kept config was read from: the file's modification time, size
/// and inode (a save replaces the file, so its inode changes too), or
/// None when there was no file.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp(Option<(Option<std::time::SystemTime>, u64, u64)>);

impl FileStamp {
    fn of(path: &Path) -> Self {
        Self(fs::metadata(path).ok().map(|m| {
            #[cfg(unix)]
            let inode = std::os::unix::fs::MetadataExt::ino(&m);
            #[cfg(not(unix))]
            let inode = 0;
            (m.modified().ok(), m.len(), inode)
        }))
    }
}

/// One kept config: which profile it is (the file, keyring account and
/// keyring setting) and the file it was read from.
struct Kept {
    path: PathBuf,
    account: String,
    no_keyring: bool,
    stamp: FileStamp,
    config: Arc<Config>,
}

/// The config read last, kept until its file changes or it is invalidated
/// (TASK-0458): `Config::load` used to read config.toml, parse it and ask
/// the keyring (several D-Bus calls) on every call, hundreds of times a
/// minute.
struct ConfigCache {
    kept: std::sync::Mutex<Option<Kept>>,
    /// Bumped by [`ConfigCache::invalidate`]: a read that started before
    /// is not kept.
    generation: AtomicU64,
    /// Reads of the file and the keyring (for the log and tests).
    reads: AtomicU64,
}

static CACHE: ConfigCache = ConfigCache::new();

/// A test's own configuration, in place of the user's file and keyring
/// ([`crate::test_support::MockServer::sign_in`]): [`Config::shared`]
/// returns it and [`Config::save`] replaces it, on this thread only, so a
/// test that signs in, refreshes or signs out never reads or writes the
/// real profile.
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) mod test_config {
    use super::Config;
    use std::cell::RefCell;
    use std::sync::Arc;

    thread_local! {
        static CONFIG: RefCell<Option<Arc<Config>>> = const { RefCell::new(None) };
    }

    pub(crate) fn get() -> Option<Arc<Config>> {
        CONFIG.with(|c| c.borrow().clone())
    }

    /// Whether this thread's process-wide caches (minted tokens, Loop's,
    /// the account's) are kept apart from other threads': always in the
    /// engine's own tests, and with `test-support` only while a test
    /// signed this thread in (no test server: as in a release).
    pub(crate) fn isolated() -> bool {
        cfg!(test) || get().is_some()
    }

    pub(crate) fn set(config: Option<Config>) {
        CONFIG.with(|c| *c.borrow_mut() = config.map(Arc::new));
    }

    /// Replaces this thread's test configuration with `config`; false when
    /// there is none (a real save).
    pub(crate) fn replace(config: &Config) -> bool {
        CONFIG.with(|c| {
            let mut c = c.borrow_mut();
            let on = c.is_some();
            if on {
                *c = Some(Arc::new(config.clone()));
            }
            on
        })
    }
}

/// Forget the kept config: the next load reads the file and the keyring
/// again. Called whenever this run writes a config file or changes where
/// the tokens are.
pub fn invalidate_cache() {
    CACHE.invalidate();
}

/// Invalidates the kept config when dropped (after a write, even a failed
/// one).
struct InvalidateOnDrop;

impl Drop for InvalidateOnDrop {
    fn drop(&mut self) {
        invalidate_cache();
    }
}

impl ConfigCache {
    const fn new() -> Self {
        Self {
            kept: std::sync::Mutex::new(None),
            generation: AtomicU64::new(0),
            reads: AtomicU64::new(0),
        }
    }

    fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        *self.kept.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// The kept config for this profile when its file hasn't changed;
    /// otherwise read it (no lock held meanwhile) and keep it, unless the
    /// file changed while it was read or the cache was invalidated.
    fn load<'s>(
        &self,
        path: &Path,
        store: &dyn Fn() -> Option<&'s dyn SecretStore>,
        no_keyring: bool,
        account: &str,
    ) -> Result<Arc<Config>> {
        let before = FileStamp::of(path);
        let generation = self.generation.load(Ordering::SeqCst);
        if let Some(k) = self.kept.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
            && k.path == path
            && k.account == account
            && k.no_keyring == no_keyring
            && k.stamp == before
        {
            return Ok(k.config.clone());
        }
        let started = std::time::Instant::now();
        let config = Arc::new(Config::load_locked(path, store, no_keyring, account, None)?);
        let n = self.reads.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::debug!(
            target: crate::net::TARGET,
            read = n,
            us = started.elapsed().as_micros() as u64,
            "config read from the file and the keyring"
        );
        // (A load that moved the tokens wrote the file: kept from the next
        // load on, which finds nothing to move.)
        if FileStamp::of(path) == before {
            let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
            if self.generation.load(Ordering::SeqCst) == generation {
                *kept = Some(Kept {
                    path: path.to_path_buf(),
                    account: account.to_string(),
                    no_keyring,
                    stamp: before,
                    config: config.clone(),
                });
            }
        }
        Ok(config)
    }
}

/// Settings ▸ Accounts' "Stay signed in without a keyring": the opt-in to
/// keeping the tokens in the config file (0600) when there is no keyring.
pub fn set_allow_token_file(on: bool) -> Result<()> {
    let mut c = Config::load()?;
    c.allow_token_file = on;
    c.save()
}

impl Config {
    /// The signed-in account. Configs written before it was recorded get it
    /// from their stored access token when they are loaded.
    pub fn identity(&self) -> Option<&AccountIdentity> {
        self.identity.as_ref()
    }

    /// Record the signed-in account. A work account's identity comes from
    /// its access token ([`TokenStore::set_access_token`]); the personal
    /// sign-in (TASK-0292) sets its `8:live:` identity here from the Skype
    /// token, since its access tokens are opaque.
    pub fn set_identity(&mut self, identity: AccountIdentity) {
        if identity.tenant_id.is_some() || identity.is_personal() {
            self.tenant_id = identity.tenant_id.clone();
        }
        self.identity = Some(identity);
    }

    /// The signed-in user's own MRI (`8:orgid:{oid}`, or `8:live:…`).
    pub fn self_mri(&self) -> Option<String> {
        Some(self.identity()?.mri.clone())
    }

    /// The signed-in tenant: the account's, or for configs from before the
    /// identity was recorded, the one recorded at the last sign-in. None
    /// for a personal account.
    pub fn tenant_id(&self) -> Option<String> {
        match self.identity() {
            Some(me) if me.is_personal() => None,
            Some(me) if me.tenant_id.is_some() => me.tenant_id.clone(),
            _ => self.tenant_id.clone(),
        }
    }

    /// The signed-in user's display name.
    pub fn display_name(&self) -> Option<String> {
        self.identity()?.display_name.clone()
    }

    /// The signed-in user's sign-in name (user@domain).
    pub fn user_principal_name(&self) -> Option<String> {
        self.identity()?.upn.clone()
    }

    /// The signed-in user's object id (a work account's Entra `oid`).
    pub fn object_id(&self) -> Option<String> {
        Some(self.identity()?.object_id.clone()).filter(|o| !o.is_empty())
    }

    /// Fill in the identity of a config written before it was recorded,
    /// from its stored (work) access token.
    fn ensure_identity(&mut self) {
        if self.identity.is_none()
            && let Some(me) = self
                .access_token
                .as_ref()
                .and_then(|t| AccountIdentity::from_work_token(&t.token))
        {
            self.set_identity(me);
        }
    }

    /// Get config directory path
    pub fn config_dir() -> Result<PathBuf> {
        let proj_dirs = ProjectDirs::from("com", "teams-cli", "teams-cli")
            .context("Could not determine config directory")?;
        let base = proj_dirs.config_dir().to_path_buf();
        Ok(match profile() {
            Some(p) => base.join("profiles").join(p),
            None => base,
        })
    }

    /// Get config file path
    fn config_path() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join("config.toml"))
    }

    /// Load configuration from disk, and the tokens from the keyring (or
    /// this run's memory, or the file when opted in). A copy of
    /// [`Config::shared`]: the file and the keyring are read again only
    /// when the file changed (or this run saved).
    pub fn load() -> Result<Self> {
        Ok((*Self::shared()?).clone())
    }

    /// The configuration, shared: read from disk and the keyring once,
    /// then kept until config.toml changes on disk (its modification time,
    /// size or inode) or this run saves it or moves its tokens
    /// ([`invalidate_cache`]). No lock is held while the file or the
    /// keyring is read, so a keyring waiting on its unlock prompt doesn't
    /// hold up a caller that finds the config kept.
    pub fn shared() -> Result<Arc<Self>> {
        #[cfg(any(test, feature = "test-support"))]
        if let Some(c) = test_config::get() {
            return Ok(c);
        }
        let path = Self::config_path()?;
        let keyring = LazyKeyring::new();
        CACHE.load(
            &path,
            &|| keyring.get(),
            keyring_disabled(),
            &keyring_account(),
        )
    }

    /// `load_locked` with a given store (tests).
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    fn load_from(
        path: &std::path::Path,
        store: Option<&dyn SecretStore>,
        no_keyring: bool,
        account: &str,
    ) -> Result<Self> {
        Self::load_locked(path, &|| store, no_keyring, account, None)
    }

    /// Loads the config at `path`. Reading needs no lock; moving the tokens
    /// (and finding them gone from the keyring the file names, which a
    /// save in progress elsewhere can show) starts again under the
    /// profile's lock (`lock`), so the file is read again and nothing
    /// another run writes meanwhile is lost. `store` opens the keyring
    /// when this read of the file needs it.
    fn load_locked<'s>(
        path: &std::path::Path,
        store: &dyn Fn() -> Option<&'s dyn SecretStore>,
        no_keyring: bool,
        account: &str,
        lock: Option<&ProfileLock>,
    ) -> Result<Self> {
        if !path.exists() {
            let mut c = Self::default();
            if let Some(s) = memory_get(account) {
                c.apply_secrets(s);
            }
            return Ok(c);
        }

        let content = fs::read_to_string(path).context("Failed to read config file")?;
        let mut config: Self = toml::from_str(&content).context("Failed to parse config file")?;
        if config.tokens_in_keyring {
            // Wherever this run would keep them, the tokens are read from
            // where the config says they are. With OST_NO_KEYRING=1 that is
            // a keyring another run of this profile moved them to: they
            // move back to the file at this run's next save.
            match store().map(|s| s.get()) {
                Some(Ok(Some(json))) => {
                    config.apply_secrets(
                        serde_json::from_str(&json).context("Keyring entry is not valid")?,
                    );
                    // (Said once a run: every load reads them until then.)
                    static SAID: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if no_keyring && !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        tracing::info!(
                            "OST_NO_KEYRING is set, but another run moved this sign-in to the keyring; it goes back to the config file at the next save"
                        );
                    }
                    note_storage(TokenStorage::Keyring);
                }
                Some(Ok(None)) if lock.is_none() => {
                    let lock = ProfileLock::take(path);
                    return Self::load_locked(path, store, no_keyring, account, Some(&lock));
                }
                Some(Ok(None)) if portal_secret::in_flatpak() && !account.is_empty() => {
                    // An OST Flatpak from before the Secret portal kept the
                    // sign-in in the Secret Service, which this sandbox can
                    // no longer reach: say how to remove that copy.
                    tracing::warn!(
                        "{}",
                        portal_secret::earlier_sign_in_note(KEYRING_SERVICE, account)
                    );
                }
                Some(Ok(None)) => {
                    tracing::warn!("Tokens were in the keyring but are gone; sign in again");
                }
                Some(Err(e)) if no_keyring => {
                    tracing::warn!(
                        "The sign-in is in the keyring, which OST_NO_KEYRING=1 can't read ({e}); sign in again"
                    );
                }
                Some(Err(e)) => return Err(anyhow::anyhow!("Could not read the keyring: {e}")),
                None => tracing::warn!("Tokens are in the keyring, but there is no keyring"),
            }
        } else if config.secrets().any() {
            if no_keyring {
                note_storage(TokenStorage::File);
            } else if lock.is_none() {
                let lock = ProfileLock::take(path);
                return Self::load_locked(path, store, no_keyring, account, Some(&lock));
            } else {
                // Tokens in the file: move them to the keyring once it
                // works (OST 0.2.1 and earlier fell back to the file
                // without asking). Without a keyring they stay in the file
                // only if the user opted in; otherwise they last this run
                // and the plaintext copy goes.
                let secrets = config.secrets();
                let mut on_disk = config.clone_settings();
                match store().map(|s| s.set(&secrets.to_json())) {
                    Some(Ok(())) => {
                        on_disk.tokens_in_keyring = true;
                        note_storage(TokenStorage::Keyring);
                        tracing::info!("Moved the sign-in from the config file to the keyring");
                        write_private(path, toml::to_string_pretty(&on_disk)?.as_bytes())?;
                    }
                    _ if config.allow_token_file => note_storage(TokenStorage::File),
                    other => {
                        if let Some(Err(e)) = other {
                            tracing::warn!("Keyring unavailable ({e})");
                        }
                        memory_set(account, Some(secrets));
                        note_storage(TokenStorage::Memory);
                        tracing::warn!(
                            "No keyring: removed the sign-in from the config file; it lasts until OST quits"
                        );
                        write_private(path, toml::to_string_pretty(&on_disk)?.as_bytes())?;
                    }
                }
            }
        } else if let Some(s) = memory_get(account) {
            config.apply_secrets(s);
            note_storage(TokenStorage::Memory);
        }
        config.ensure_identity();
        Ok(config)
    }

    /// Save configuration. Tokens go to the desktop keyring; without a
    /// working keyring they stay in this run's memory (the next start asks
    /// to sign in again), unless the user opted in to keeping them in the
    /// file (`OST_NO_KEYRING=1` or Settings), which is created owner-only
    /// (0600) and replaced atomically.
    pub fn save(&self) -> Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        if test_config::replace(self) {
            return Ok(());
        }
        let dir = Self::config_dir()?;
        create_private_dir(&dir)?;
        let keyring = LazyKeyring::new();
        self.save_with(
            &Self::config_path()?,
            &|| keyring.get(),
            keyring_disabled(),
            &keyring_account(),
        )
    }

    /// `save_with` with a given store (tests).
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    fn save_to(
        &self,
        path: &std::path::Path,
        store: Option<&dyn SecretStore>,
        no_keyring: bool,
        account: &str,
    ) -> Result<()> {
        self.save_with(path, &|| store, no_keyring, account)
    }

    /// Saves the config to `path`, opening the keyring (`store`) only
    /// when this save needs it.
    fn save_with<'s>(
        &self,
        path: &std::path::Path,
        store: &dyn Fn() -> Option<&'s dyn SecretStore>,
        no_keyring: bool,
        account: &str,
    ) -> Result<()> {
        // Under the profile's lock, so another run's move of the tokens
        // can't fall between writing them here and removing the other copy.
        let _lock = ProfileLock::take(path);
        let secrets = self.secrets();
        let mut on_disk = self.clone_settings();
        let to_file = |on_disk: &mut Config, secrets: Secrets| {
            on_disk.apply_secrets(secrets);
            memory_set(account, None);
            note_storage(TokenStorage::File);
        };
        // OST_NO_KEYRING=1 keeps the tokens in the file. A copy another run
        // of this profile put in the keyring goes once the file is written,
        // so they are in one place, the one the config names.
        let drop_keyring_copy = no_keyring && on_disk_in_keyring(path);
        if no_keyring {
            to_file(&mut on_disk, secrets);
        } else if !secrets.any() {
            // Signed out: no keyring entry (or sealed file) is written, and
            // one this profile had goes, so a signed-out profile names no
            // keyring and its loads never ask for one (TASK-0471). The
            // keyring is only opened when the config names it.
            if (self.tokens_in_keyring || on_disk_in_keyring(path))
                && let Some(Err(e)) = store().map(|s| s.delete())
            {
                tracing::warn!("Could not remove the sign-in from the keyring: {e}");
            }
            memory_set(account, None);
        } else {
            match store().map(|s| s.set(&secrets.to_json())) {
                Some(Ok(())) => {
                    on_disk.tokens_in_keyring = true;
                    memory_set(account, None);
                    note_storage(TokenStorage::Keyring);
                }
                other => {
                    let why = match other {
                        Some(Err(e)) => e,
                        _ => "no keyring".into(),
                    };
                    if self.allow_token_file {
                        tracing::warn!(
                            "Keyring unavailable ({why}); keeping the sign-in in the config file, as chosen"
                        );
                        to_file(&mut on_disk, secrets);
                    } else {
                        tracing::warn!(
                            "Keyring unavailable ({why}); keeping the sign-in in memory until OST quits"
                        );
                        memory_set(account, secrets.any().then_some(secrets));
                        note_storage(TokenStorage::Memory);
                    }
                }
            }
        }
        let content = toml::to_string_pretty(&on_disk).context("Failed to serialize config")?;
        write_private(path, content.as_bytes())?;
        if drop_keyring_copy && let Some(Err(e)) = store().map(|s| s.delete()) {
            tracing::warn!("Could not remove the keyring's copy of the sign-in: {e}");
        }
        Ok(())
    }

    fn secrets(&self) -> Secrets {
        Secrets {
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            skype_token: self.skype_token.clone(),
            graph_token: self.graph_token.clone(),
            ic3_token: self.ic3_token.clone(),
            recorder_token: self.recorder_token.clone(),
        }
    }

    fn apply_secrets(&mut self, s: Secrets) {
        self.access_token = s.access_token;
        self.refresh_token = s.refresh_token;
        self.skype_token = s.skype_token;
        self.graph_token = s.graph_token;
        self.ic3_token = s.ic3_token;
        self.recorder_token = s.recorder_token;
    }

    /// Everything except the tokens.
    fn clone_settings(&self) -> Self {
        Self {
            tenant_id: self.tenant_id.clone(),
            region_gtms: self.region_gtms.clone(),
            license_details: self.license_details.clone(),
            auth_flow: self.auth_flow.clone(),
            refresh_token_ends: self.refresh_token_ends,
            identity: self.identity.clone(),
            allow_token_file: self.allow_token_file,
            ..Self::default()
        }
    }

    pub fn get_skype_token(&self) -> Option<StoredToken> {
        self.skype_token.clone()
    }

    pub fn set_skype_token(&mut self, token: String, expires_in: Option<u64>) {
        self.skype_token = Some(StoredToken::new(token, expires_in));
    }

    pub fn set_region_gtms(&mut self, gtms: serde_json::Value) {
        self.region_gtms = Some(gtms.to_string());
    }

    pub fn get_region_gtms(&self) -> Option<serde_json::Value> {
        self.region_gtms
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
    }

    pub fn set_license_details(&mut self, l: serde_json::Value) {
        self.license_details = Some(l.to_string());
    }

    pub fn get_license_details(&self) -> Option<serde_json::Value> {
        self.license_details
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
    }

    pub fn get_graph_token(&self) -> Option<StoredToken> {
        self.graph_token.clone()
    }

    pub fn set_graph_token(&mut self, token: String, expires_in: Option<u64>) {
        self.graph_token = Some(StoredToken::new(token, expires_in));
    }

    pub fn get_ic3_token(&self) -> Option<StoredToken> {
        self.ic3_token.clone()
    }

    pub fn set_ic3_token(&mut self, token: String, expires_in: Option<u64>) {
        self.ic3_token = Some(StoredToken::new(token, expires_in));
    }

    pub fn get_recorder_token(&self) -> Option<StoredToken> {
        self.recorder_token.clone()
    }

    pub fn set_recorder_token(&mut self, token: String, expires_in: Option<u64>) {
        self.recorder_token = Some(StoredToken::new(token, expires_in));
    }
}

impl TokenStore for Config {
    fn get_access_token(&self) -> Option<StoredToken> {
        self.access_token.clone()
    }

    fn set_access_token(&mut self, token: String, expires_in: Option<u64>) {
        // The account's identity (and the tenant calling needs) comes from
        // a work account's access token each time it is stored, so both a
        // fresh login and a refresh keep it current. A personal account's
        // opaque token leaves the identity its sign-in recorded.
        match AccountIdentity::from_work_token(&token) {
            Some(me) => self.set_identity(me),
            None => {
                if let Some(tid) = tenant_id_from_jwt(&token) {
                    self.tenant_id = Some(tid);
                }
            }
        }
        self.access_token = Some(StoredToken::new(token, expires_in));
    }

    fn get_refresh_token(&self) -> Option<String> {
        self.refresh_token.clone()
    }

    fn set_refresh_token(&mut self, token: String) {
        self.refresh_token = Some(token);
    }

    fn clear_tokens(&mut self) {
        // With OST_NO_KEYRING=1 the keyring is only touched when this
        // profile's tokens are there (another run moved them).
        if let Some(entry) = keyring_entry(|| {
            self.tokens_in_keyring || Self::config_path().is_ok_and(|p| on_disk_in_keyring(&p))
        }) && let Err(e) = entry.delete()
        {
            tracing::warn!("Could not remove tokens from the keyring: {e}");
        }
        memory_set(&keyring_account(), None);
        invalidate_cache();
        self.forget_account();
    }
}

impl Config {
    /// Forget the signed-in account: its tokens and what came with them
    /// (tenant, regional endpoints, license details). Settings stay, such
    /// as `auth_flow`, so signing out doesn't change how this profile
    /// signs in.
    fn forget_account(&mut self) {
        self.tokens_in_keyring = false;
        self.access_token = None;
        self.refresh_token = None;
        self.refresh_token_ends = None;
        self.skype_token = None;
        self.graph_token = None;
        self.ic3_token = None;
        self.recorder_token = None;
        self.tenant_id = None;
        self.identity = None;
        self.region_gtms = None;
        self.license_details = None;
    }
}

/// Write a file readable only by its owner, atomically and without a
/// window in which it is readable by others: a fresh temporary file
/// created 0600 (never an existing one, whose mode would stay), synced,
/// then renamed over the old file. The kept config is read again after
/// (whatever the file: the config, its sealed tokens, the accounts).
fn write_private(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let _fresh = InvalidateOnDrop;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.toml");
    let tmp = path.with_file_name(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).context("Failed to write config file")?;
    let written = f
        .write_all(bytes)
        .and_then(|_| f.sync_all())
        .context("Failed to write config file")
        .and_then(|_| fs::rename(&tmp, path).context("Failed to replace config file"));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// A profile's lock, held while its tokens move between the keyring and
/// the config file (a save, or a load that moves them): runs of the same
/// profile with and without `OST_NO_KEYRING` take turns, so neither removes
/// the copy the other just made (TASK-0368). An advisory `flock` on
/// `.config.toml.lock` next to the config (`private_fs::FileLock`: a wait
/// cut short by a signal waits again), released when dropped; without one
/// (an unsupported file system) the move goes ahead unlocked.
struct ProfileLock {
    _lock: Option<crate::private_fs::FileLock>,
}

impl ProfileLock {
    fn take(config: &std::path::Path) -> Self {
        Self {
            _lock: crate::private_fs::FileLock::exclusive(config),
        }
    }
}

/// The config folder, made owner-only (0700).
fn create_private_dir(dir: &std::path::Path) -> Result<()> {
    crate::private_fs::create_private_dir(dir).context("Failed to create config directory")
}

/// An account signed in on this device (Teams' "Accounts and orgs" list):
/// each lives in its own profile, with its own tokens and windows.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Account {
    /// The profile ("" for the first account, else `OST_PROFILE`).
    pub profile: String,
    pub upn: String,
    pub name: String,
    #[serde(default)]
    pub object_id: String,
    /// The account's last presence, as its window last saw it.
    #[serde(default)]
    pub availability: String,
    /// Its organisation's name (Teams' Accounts and orgs list).
    #[serde(default)]
    pub org: String,
    /// Work or personal: Teams runs one personal account next to any
    /// number of work accounts.
    #[serde(default)]
    pub kind: crate::identity::AccountKind,
}

/// The personal account already signed in on this device in another
/// profile than `me`, if any: Teams desktop takes only one ("Multiple
/// personal accounts aren't supported in Teams yet.").
pub fn other_personal_account<'a>(list: &'a [Account], me: &str) -> Option<&'a Account> {
    list.iter().find(|a| {
        a.profile != me && a.kind == crate::identity::AccountKind::Personal && !a.upn.is_empty()
    })
}

fn accounts_path() -> Result<PathBuf> {
    let proj_dirs = ProjectDirs::from("com", "teams-cli", "teams-cli")
        .context("Could not determine config directory")?;
    Ok(proj_dirs.config_dir().join("accounts.json"))
}

/// Every account signed in on this device, the first one first.
pub fn accounts() -> Vec<Account> {
    accounts_path()
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// The list with `a` recorded (by profile), the first profile first.
pub fn with_account(mut list: Vec<Account>, a: Account) -> Vec<Account> {
    match list.iter_mut().find(|x| x.profile == a.profile) {
        Some(x) => *x = a,
        None => list.push(a),
    }
    list.sort_by_key(|x| !x.profile.is_empty());
    list
}

/// Records this profile's account (at sign-in and as its presence
/// changes); `None` removes it (signed out).
pub fn record_account(a: Option<Account>) -> Result<()> {
    let me = profile().unwrap_or_default();
    let path = accounts_path()?;
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    // Each account's OST reads, changes and writes the one list: they take
    // turns, so none drops another's change.
    let _turn = crate::private_fs::FileLock::exclusive(&path);
    let list: Vec<Account> = accounts()
        .into_iter()
        .filter(|x| x.profile != me || a.is_some())
        .collect();
    let list = match a {
        Some(a) => with_account(list, Account { profile: me, ..a }),
        None => list,
    };
    write_private(&path, serde_json::to_string_pretty(&list)?.as_bytes())
}

/// A profile name for the next account ("account2", "account3", …) that
/// no account or profile folder uses yet.
pub fn new_profile_name(list: &[Account], taken: &[String]) -> String {
    (2..)
        .map(|n| format!("account{n}"))
        .find(|p| !list.iter().any(|a| &a.profile == p) && !taken.contains(p))
        .expect("a free name")
}

/// Remove this profile's keyring entry for good (an added account's
/// profile being removed: signing out leaves an empty entry behind).
pub fn delete_profile_secrets() {
    // (with OST_NO_KEYRING=1, only when another run put the tokens there)
    if let Some(entry) =
        keyring_entry(|| Config::config_path().is_ok_and(|p| on_disk_in_keyring(&p)))
        && let Err(e) = entry.delete()
    {
        tracing::warn!("Could not remove the keyring entry: {e}");
    }
    memory_set(&keyring_account(), None);
}

/// A profile's config folder ("" is the first account's). A name that
/// isn't a profile's (from an edited accounts.json: `..`, a path) is
/// refused, so nothing outside the profiles folder is read or removed.
pub fn profile_dir(profile: &str) -> Result<PathBuf> {
    anyhow::ensure!(
        profile.is_empty() || valid_profile_name(profile),
        "Not a profile name"
    );
    let base = ProjectDirs::from("com", "teams-cli", "teams-cli")
        .context("Could not determine config directory")?
        .config_dir()
        .to_path_buf();
    Ok(if profile.is_empty() {
        base
    } else {
        base.join("profiles").join(profile)
    })
}

/// What each account's window last published for Teams' "Activity in
/// other accounts and orgs" (its missed count and recent activity and
/// chats), read by the other accounts' windows.
pub fn hub_summary(profile: &str) -> Option<serde_json::Value> {
    let text = fs::read_to_string(profile_dir(profile).ok()?.join("hub.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// The desktop's chat list as last shown, kept for its next start
/// (`chat-list.json` in this profile's config folder; TASK-0491).
pub fn kept_chat_list_path() -> Option<PathBuf> {
    // (A start first clears what was set aside too long ago: TASK-0886.)
    crate::auth::kept_aside::at_start();
    Config::config_dir().ok().map(|d| d.join("chat-list.json"))
}

/// The files "Activity in other accounts and orgs" is read from: the
/// device's accounts, the pinned orgs and every account's summary. A
/// window checks when they last changed before reading them again.
pub fn hub_files() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [accounts_path(), hub_pins_path()]
        .into_iter()
        .flatten()
        .collect();
    out.extend(
        accounts()
            .iter()
            .filter_map(|a| profile_dir(&a.profile).ok())
            .map(|d| d.join("hub.json")),
    );
    out
}

/// Publish this account's summary (written only when it changed).
pub fn write_hub_summary(json: &str) -> Result<()> {
    let path = Config::config_dir()?.join("hub.json");
    if fs::read_to_string(&path).is_ok_and(|old| old == json) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    write_private(&path, json.as_bytes())
}

/// Teams lets at most two orgs be pinned to the app bar (its hub's
/// pinningDisabled at two pinned tenants).
pub const MAX_PINNED_ORGS: usize = 2;

fn hub_pins_path() -> Result<PathBuf> {
    let proj_dirs = ProjectDirs::from("com", "teams-cli", "teams-cli")
        .context("Could not determine config directory")?;
    Ok(proj_dirs.config_dir().join("hub-pins.json"))
}

/// The orgs pinned to the app bar from "Activity in other accounts and
/// orgs" ("Pin this org"), in the order they were pinned: each account's
/// address, lower-case (each OST account is one org). One list for the
/// device, as Teams keeps it for its one app.
pub fn hub_pins() -> Vec<String> {
    hub_pins_path()
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// The list with `upn` pinned (added at the end, at most
/// MAX_PINNED_ORGS) or unpinned.
pub fn with_hub_pin(mut list: Vec<String>, upn: &str, on: bool) -> Vec<String> {
    let upn = upn.to_lowercase();
    list.retain(|u| u != &upn);
    if on && !upn.is_empty() && list.len() < MAX_PINNED_ORGS {
        list.push(upn);
    }
    list
}

/// Pin or unpin an account's org.
pub fn set_hub_pin(upn: &str, on: bool) -> Result<()> {
    let path = hub_pins_path()?;
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    // (Every account's OST changes the one list: one at a time.)
    let _turn = crate::private_fs::FileLock::exclusive(&path);
    let list = with_hub_pin(hub_pins(), upn, on);
    write_private(&path, serde_json::to_string_pretty(&list)?.as_bytes())
}

/// The profile folders that already exist.
pub fn profile_folders() -> Vec<String> {
    ProjectDirs::from("com", "teams-cli", "teams-cli")
        .and_then(|d| fs::read_dir(d.config_dir().join("profiles")).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

/// The note a sign-out leaves for the desktop app's next start (in the
/// profile's config folder): wipe this profile's web storage (the embedded
/// pages' Microsoft session, cookies and site data) before Qt WebEngine
/// opens it.
pub const WEB_WIPE_MARKER: &str = "wipe-web-storage";

/// Where this profile's [`WEB_WIPE_MARKER`] goes.
pub fn web_wipe_marker() -> Option<PathBuf> {
    Config::config_dir().ok().map(|d| d.join(WEB_WIPE_MARKER))
}

/// Leave the [`WEB_WIPE_MARKER`] in this config folder.
pub fn write_web_wipe_marker_in(dir: &std::path::Path) -> std::io::Result<PathBuf> {
    crate::private_fs::create_private_dir(dir)?;
    let marker = dir.join(WEB_WIPE_MARKER);
    crate::private_fs::write_private(&marker, b"")?;
    Ok(marker)
}

/// Ask the desktop app to wipe this profile's web storage at its next
/// start (`teams-cli logout`, as the desktop's own sign-out does).
pub fn request_web_storage_wipe() -> Result<PathBuf> {
    Ok(write_web_wipe_marker_in(&Config::config_dir()?)?)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod web_wipe_marker_tests {
    use super::*;

    #[test]
    fn the_marker_lands_in_the_config_folder_it_is_given() {
        let dir = std::env::temp_dir().join(format!(
            "ost-wipe-marker-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let nested = dir.join("profiles").join("test3");
        let marker = write_web_wipe_marker_in(&nested).unwrap();
        assert_eq!(marker, nested.join("wipe-web-storage"));
        assert!(marker.is_file());
        // Again (a second logout) is fine.
        write_web_wipe_marker_in(&nested).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_marker_is_per_profile() {
        let m = web_wipe_marker().expect("a config folder");
        assert!(m.ends_with(WEB_WIPE_MARKER));
        assert_eq!(m.parent(), Config::config_dir().ok().as_deref());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod account_tests {
    use super::*;

    #[test]
    fn accounts_keep_one_per_profile_first_account_first() {
        let a = Account {
            profile: "account2".into(),
            upn: "b@x".into(),
            ..Default::default()
        };
        let first = Account {
            profile: String::new(),
            upn: "a@x".into(),
            ..Default::default()
        };
        let list = with_account(with_account(vec![], a.clone()), first.clone());
        assert_eq!(list[0].upn, "a@x");
        let again = with_account(
            list,
            Account {
                availability: "Busy".into(),
                ..a
            },
        );
        assert_eq!(again.len(), 2);
        assert_eq!(again[1].availability, "Busy");
        assert_eq!(new_profile_name(&again, &["account3".into()]), "account4");
    }

    #[test]
    fn only_one_personal_account_next_to_work_accounts() {
        use crate::identity::AccountKind;
        let work = Account {
            profile: String::new(),
            upn: "ost-test2@x".into(),
            ..Default::default()
        };
        let personal = Account {
            profile: "account2".into(),
            upn: "ost-personal2-0238@outlook.com".into(),
            kind: AccountKind::Personal,
            ..Default::default()
        };
        let list = vec![work, personal];
        // A new profile (account3) signing in a personal account meets the
        // one in account2; account2 itself (signing in again) doesn't.
        assert_eq!(
            other_personal_account(&list, "account3").map(|a| a.profile.as_str()),
            Some("account2")
        );
        assert!(other_personal_account(&list, "account2").is_none());
        // Accounts recorded before the kind was kept are work accounts.
        let old: Account =
            serde_json::from_str(r#"{"profile":"","upn":"a@x","name":"A"}"#).unwrap();
        assert_eq!(old.kind, AccountKind::Work);
    }

    #[test]
    fn pinned_orgs_keep_their_order_up_to_two() {
        let l = with_hub_pin(vec![], "B@x", true);
        let l = with_hub_pin(l, "a@x", true);
        assert_eq!(l, ["b@x", "a@x"]);
        // A third waits (Teams disables Pin this org at two).
        assert_eq!(with_hub_pin(l.clone(), "c@x", true), ["b@x", "a@x"]);
        assert_eq!(with_hub_pin(l, "b@x", false), ["a@x"]);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tenant_id_tests {
    use super::*;
    use base64::Engine;

    fn jwt_with(payload: &str) -> String {
        let enc = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        format!(
            "{}.{}.sig",
            enc.encode(b"{\"alg\":\"none\"}"),
            enc.encode(payload)
        )
    }

    #[test]
    fn reads_tid_claim() {
        let t = jwt_with(r#"{"tid":"2716d134-5614-4856-a48d-2002edd9a570","oid":"x"}"#);
        assert_eq!(
            tenant_id_from_jwt(&t).as_deref(),
            Some("2716d134-5614-4856-a48d-2002edd9a570")
        );
    }

    #[test]
    fn rejects_missing_or_malformed_tid() {
        assert_eq!(tenant_id_from_jwt(&jwt_with(r#"{"oid":"x"}"#)), None);
        assert_eq!(
            tenant_id_from_jwt(&jwt_with(r#"{"tid":"../../etc"}"#)),
            None
        );
        assert_eq!(tenant_id_from_jwt("not-a-jwt"), None);
    }

    #[test]
    fn identity_comes_from_the_access_token_once() {
        let mut c = Config::default();
        assert_eq!(c.display_name(), None);
        assert_eq!(c.self_mri(), None);
        c.set_access_token(
            jwt_with(
                r#"{"name":"OST Test 1","oid":"4287e791-1b98-4963-8b94-281c50472683","upn":"t1@x.com"}"#,
            ),
            Some(3600),
        );
        assert_eq!(c.display_name().as_deref(), Some("OST Test 1"));
        assert_eq!(c.user_principal_name().as_deref(), Some("t1@x.com"));
        assert_eq!(
            c.object_id().as_deref(),
            Some("4287e791-1b98-4963-8b94-281c50472683")
        );
        assert_eq!(
            c.self_mri().as_deref(),
            Some("8:orgid:4287e791-1b98-4963-8b94-281c50472683")
        );
        // A refresh brings the new name.
        c.set_access_token(
            jwt_with(r#"{"name":"OST One","oid":"4287e791-1b98-4963-8b94-281c50472683"}"#),
            None,
        );
        assert_eq!(c.display_name().as_deref(), Some("OST One"));
        // A token without an object id (a personal account's opaque one)
        // keeps the identity its sign-in recorded.
        c.set_access_token("opaque".into(), None);
        assert_eq!(c.display_name().as_deref(), Some("OST One"));
    }

    #[test]
    fn old_configs_get_their_identity_and_keep_it_on_disk() {
        let mut c = Config {
            access_token: Some(StoredToken::new(
                jwt_with(
                    r#"{"oid":"4287e791-1b98-4963-8b94-281c50472683","tid":"09a28c80-30f0-4c4d-98ba-0f7f8d19b780"}"#,
                ),
                Some(3600),
            )),
            ..Default::default()
        };
        assert_eq!(c.identity(), None);
        c.ensure_identity();
        assert_eq!(
            c.tenant_id().as_deref(),
            Some("09a28c80-30f0-4c4d-98ba-0f7f8d19b780")
        );
        let on_disk = toml::to_string_pretty(&c.clone_settings()).unwrap();
        let back: Config = toml::from_str(&on_disk).unwrap();
        assert_eq!(back.identity(), c.identity());
        assert!(back.access_token.is_none());
    }

    #[test]
    fn personal_accounts_have_no_tenant() {
        let mut c = Config {
            tenant_id: Some("09a28c80-30f0-4c4d-98ba-0f7f8d19b780".into()),
            ..Default::default()
        };
        c.set_identity(AccountIdentity {
            kind: crate::identity::AccountKind::Personal,
            mri: "8:live:.cid.0123456789abcdef".into(),
            object_id: String::new(),
            tenant_id: None,
            display_name: Some("P".into()),
            upn: None,
        });
        assert_eq!(c.tenant_id(), None);
        assert_eq!(c.object_id(), None);
        assert_eq!(
            c.self_mri().as_deref(),
            Some("8:live:.cid.0123456789abcdef")
        );
    }

    #[test]
    fn set_access_token_records_tenant() {
        let mut c = Config::default();
        c.set_access_token(
            jwt_with(r#"{"tid":"09a28c80-30f0-4c4d-98ba-0f7f8d19b780"}"#),
            Some(3600),
        );
        assert_eq!(
            c.tenant_id.as_deref(),
            Some("09a28c80-30f0-4c4d-98ba-0f7f8d19b780")
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod sign_out_tests {
    use super::*;

    /// TASK-1123: a refused refresh token signs the profile out
    /// (end_stored_sign_in: clear_tokens, then forget_account). The config
    /// it leaves must still say a browser sign-in whose renewal is due, or
    /// the desktop's ten-minute check never tries a silent renewal again
    /// after one whose page didn't load (offline at wake-up): its sign-in
    /// method stays, and its end goes (none is due).
    #[test]
    fn a_refused_sign_in_still_renews_at_the_next_check() {
        let now = 1_800_000_000;
        for (flow, personal) in [
            (crate::auth::TEAMS_WEB_FLOW, false),
            (crate::auth::TEAMS_LIVE_FLOW, true),
        ] {
            let mut c = Config {
                refresh_token: Some("refresh".into()),
                auth_flow: Some(flow.into()),
                // (Ends in 20 hours: not due before the refusal.)
                refresh_token_ends: Some(now + 20 * 3600),
                ..Config::default()
            };
            assert!(!crate::auth::oauth::renewal_due_in(&c, now));
            c.forget_account();
            // (As saved and read back at the next check.)
            let back: Config =
                toml::from_str(&toml::to_string_pretty(&c.clone_settings()).unwrap()).unwrap();
            assert_eq!(
                crate::auth::oauth::browser_session_of(&back),
                Some(personal),
                "{flow}"
            );
            assert!(crate::auth::oauth::renewal_due_in(&back, now), "{flow}");
        }
    }

    #[test]
    fn signing_out_keeps_settings_and_forgets_the_account() {
        let mut c = Config {
            access_token: Some(StoredToken::new("aad".into(), Some(3600))),
            refresh_token: Some("refresh".into()),
            tenant_id: Some("09a28c80-30f0-4c4d-98ba-0f7f8d19b780".into()),
            skype_token: Some(StoredToken::new("skype".into(), Some(3600))),
            graph_token: Some(StoredToken::new("graph".into(), Some(3600))),
            ic3_token: Some(StoredToken::new("ic3".into(), Some(3600))),
            recorder_token: Some(StoredToken::new("recorder".into(), Some(3600))),
            region_gtms: Some("{}".into()),
            auth_flow: Some(crate::auth::TEAMS_WEB_FLOW.into()),
            refresh_token_ends: Some(1_800_000_000),
            license_details: Some("{}".into()),
            tokens_in_keyring: true,
            allow_token_file: false,
            identity: AccountIdentity::from_work_token(
                "x.eyJvaWQiOiI0Mjg3ZTc5MS0xYjk4LTQ5NjMtOGI5NC0yODFjNTA0NzI2ODMifQ.s",
            ),
        };
        assert!(c.identity().is_some());
        c.forget_account();
        assert!(c.secrets().refresh_token.is_none() && c.get_access_token().is_none());
        assert!(
            c.skype_token.is_none()
                && c.graph_token.is_none()
                && c.ic3_token.is_none()
                && c.recorder_token.is_none()
        );
        assert!(c.tenant_id.is_none() && c.region_gtms.is_none() && c.license_details.is_none());
        assert!(c.identity().is_none());
        assert!(!c.tokens_in_keyring);
        assert!(c.refresh_token_ends.is_none());

        // config.toml as save() writes it: the sign-in method stays, so the
        // next sign-in refreshes with the same client.
        let on_disk = toml::to_string_pretty(&c.clone_settings()).unwrap();
        assert_eq!(on_disk.trim(), "auth_flow = \"teams-web\"");
        let back: Config = toml::from_str(&on_disk).unwrap();
        assert_eq!(back.auth_flow.as_deref(), Some(crate::auth::TEAMS_WEB_FLOW));
        assert_eq!(
            crate::auth::AuthConfig::for_flow(back.auth_flow.as_deref()).client_id,
            crate::auth::spa::CLIENT_ID
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod storage_tests {
    use super::*;
    use std::cell::RefCell;

    /// Only an explicit yes opts in to the token file: `OST_NO_KEYRING=0`,
    /// an empty value or a typo keeps the keyring.
    #[test]
    fn only_an_explicit_yes_in_ost_no_keyring_selects_the_token_file() {
        use std::ffi::OsStr;
        for on in ["1", "true", "TRUE", "yes", "Yes", "on", " 1 "] {
            assert!(no_keyring_opt_in(Some(OsStr::new(on))), "{on:?}");
        }
        assert!(!no_keyring_opt_in(None), "unset");
        for off in [
            "", " ", "0", "00", "false", "no", "off", "2", "y", "enable", "-1",
        ] {
            assert!(!no_keyring_opt_in(Some(OsStr::new(off))), "{off:?}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            assert!(!no_keyring_opt_in(Some(OsStr::from_bytes(b"\xff1"))));
        }
    }

    /// A keyring that works, or one that refuses every call.
    struct FakeStore {
        working: bool,
        value: RefCell<Option<String>>,
        /// How many times it was read.
        gets: std::cell::Cell<usize>,
    }

    impl FakeStore {
        fn new(working: bool) -> Self {
            Self {
                working,
                value: RefCell::new(None),
                gets: std::cell::Cell::new(0),
            }
        }
    }

    impl SecretStore for FakeStore {
        fn get(&self) -> std::result::Result<Option<String>, String> {
            self.gets.set(self.gets.get() + 1);
            if !self.working {
                return Err("no Secret Service".into());
            }
            Ok(self.value.borrow().clone())
        }
        fn set(&self, json: &str) -> std::result::Result<(), String> {
            if !self.working {
                return Err("no Secret Service".into());
            }
            *self.value.borrow_mut() = Some(json.to_string());
            Ok(())
        }
        fn delete(&self) -> std::result::Result<(), String> {
            *self.value.borrow_mut() = None;
            Ok(())
        }
    }

    fn signed_in() -> Config {
        Config {
            access_token: Some(StoredToken::new("aad-secret".into(), Some(3600))),
            refresh_token: Some("refresh-secret".into()),
            skype_token: Some(StoredToken::new("skype-secret".into(), Some(3600))),
            region_gtms: Some("{}".into()),
            ..Default::default()
        }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ost-config-test-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&d).unwrap();
        d.join("config.toml")
    }

    fn on_disk(path: &std::path::Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// A profile signed in with its tokens in a (fake) keyring, and a
    /// cache of its own (tests run side by side; the process' cache is
    /// shared).
    fn kept_profile(name: &str) -> (PathBuf, String, FakeStore, ConfigCache) {
        let path = dir(name);
        let account = format!("test-{name}-{}", uuid::Uuid::new_v4());
        let store = FakeStore::new(true);
        signed_in()
            .save_to(&path, Some(&store), false, &account)
            .unwrap();
        (path, account, store, ConfigCache::new())
    }

    /// The config says the tokens are in the keyring, but they're gone
    /// (removed by hand, another keyring): signed out, read once more under
    /// the profile's lock in case another run was moving them.
    #[test]
    fn tokens_gone_from_the_keyring_read_as_signed_out() {
        let (path, account, store, _) = kept_profile("gone");
        store.delete().unwrap();
        let c = Config::load_from(&path, Some(&store), false, &account).unwrap();
        assert!(c.refresh_token.is_none() && c.access_token.is_none());
        assert_eq!(store.gets.get(), 2);
    }

    /// A keyring that can't be read is an error, unless this run keeps
    /// out of keyrings (then it's signed out).
    #[test]
    fn a_keyring_that_cant_be_read_fails_the_load() {
        let (path, account, _, _) = kept_profile("broken");
        let broken = FakeStore::new(false);
        let e = Config::load_from(&path, Some(&broken), false, &account).unwrap_err();
        assert!(e.to_string().contains("Could not read the keyring"));
        let c = Config::load_from(&path, Some(&broken), true, &account).unwrap();
        assert!(c.refresh_token.is_none());
    }

    /// TASK-0458: the config is read from the file and the keyring once,
    /// then kept while the file stays as it was.
    #[test]
    fn a_kept_config_is_not_read_again() {
        let (path, account, store, cache) = kept_profile("kept");
        let first = cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        let again = cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert_eq!(store.gets.get(), 1, "the keyring was read again");
        assert!(Arc::ptr_eq(&first, &again));
        assert_eq!(again.refresh_token.as_deref(), Some("refresh-secret"));
        // Another profile (keyring account) isn't served this one's.
        let other = format!("{account}-other");
        let theirs = cache.load(&path, &|| Some(&store), false, &other).unwrap();
        assert_eq!(store.gets.get(), 2);
        assert!(!Arc::ptr_eq(&first, &theirs));
    }

    /// A save (here or by another run) replaces the file, so the next load
    /// reads the new one.
    #[test]
    fn a_changed_file_is_read_again() {
        let (path, account, store, cache) = kept_profile("changed");
        let first = cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        let mut next = (*first).clone();
        next.refresh_token = Some("rotated-secret".into());
        next.tenant_id = Some("new-tenant".into());
        next.save_to(&path, Some(&store), false, &account).unwrap();
        let back = cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert_eq!(store.gets.get(), 2);
        assert_eq!(back.refresh_token.as_deref(), Some("rotated-secret"));
        assert_eq!(back.tenant_id.as_deref(), Some("new-tenant"));
        // A file written in place (same inode) with other contents counts
        // too: its size or time changed.
        let text = on_disk(&path).replace("new-tenant", "other-tenant-id");
        fs::write(&path, text).unwrap();
        let back = cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert_eq!(back.tenant_id.as_deref(), Some("other-tenant-id"));
        // Signed out elsewhere: the file goes.
        fs::remove_file(&path).unwrap();
        memory_set(&account, None);
        let gone = cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert!(gone.refresh_token.is_none());
    }

    /// Invalidating forgets the kept config; a read that was under way
    /// when it was invalidated isn't kept either.
    #[test]
    fn an_invalidated_config_is_read_again() {
        let (path, account, store, cache) = kept_profile("invalidated");
        cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        cache.invalidate();
        cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert_eq!(store.gets.get(), 2);
        // Invalidated while the keyring was being read: not kept.
        cache.invalidate();
        let opening = || {
            cache.invalidate();
            Some(&store as &dyn SecretStore)
        };
        cache.load(&path, &opening, false, &account).unwrap();
        cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert_eq!(store.gets.get(), 4, "a read under way was kept");
        cache
            .load(&path, &|| Some(&store), false, &account)
            .unwrap();
        assert_eq!(store.gets.get(), 4);
    }

    /// Writing any config file through write_private (a save) forgets the
    /// process' kept config.
    #[test]
    fn a_write_invalidates_the_process_cache() {
        let before = CACHE.generation.load(Ordering::SeqCst);
        let (path, account, store, _) = kept_profile("write");
        signed_in()
            .save_to(&path, Some(&store), false, &account)
            .unwrap();
        assert!(CACHE.generation.load(Ordering::SeqCst) > before);
    }

    #[test]
    fn without_a_keyring_tokens_stay_in_memory_not_on_disk() {
        let path = dir("memory");
        let account = format!("test-memory-{}", uuid::Uuid::new_v4());
        let broken = FakeStore::new(false);
        signed_in()
            .save_to(&path, Some(&broken), false, &account)
            .unwrap();
        let text = on_disk(&path);
        assert!(!text.contains("secret"), "a token in the file");
        assert!(!text.contains("tokens_in_keyring"));
        // This run still has them.
        let back = Config::load_from(&path, Some(&broken), false, &account).unwrap();
        assert_eq!(back.refresh_token.as_deref(), Some("refresh-secret"));
        // A new run (memory gone) asks to sign in again.
        memory_set(&account, None);
        let fresh = Config::load_from(&path, Some(&broken), false, &account).unwrap();
        assert!(fresh.refresh_token.is_none() && fresh.access_token.is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    /// A personal account's sign-in (TASK-0292): its tokens go to the
    /// keyring like a work account's, the file keeps only who it is and how
    /// it signed in, and a debug print of the config holds no token.
    #[test]
    fn a_personal_accounts_tokens_stay_out_of_the_file_and_debug_prints() {
        let path = dir("personal");
        let account = format!("test-personal-{}", uuid::Uuid::new_v4());
        let store = FakeStore::new(true);
        let me = AccountIdentity::from_personal_id_token(&format!(
            "x.{}.y",
            base64::Engine::encode(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                r#"{"oid":"00000000-0000-0000-0ca2-738c364862c6","name":"OST Personal 2","preferred_username":"p2@outlook.com"}"#
            )
        ))
        .unwrap();
        let mut c = Config {
            access_token: Some(StoredToken::new("mt-jwe-secret".into(), Some(28799))),
            refresh_token: Some("M.C540-msa-refresh-secret".into()),
            skype_token: Some(StoredToken::new("skype-jwt-secret".into(), Some(28799))),
            graph_token: Some(StoredToken::new("EwB-graph-secret".into(), Some(3600))),
            region_gtms: Some(r#"{"presenceUPS":"https://teams.live.com/ups/global"}"#.into()),
            auth_flow: Some(crate::auth::TEAMS_LIVE_FLOW.into()),
            ..Default::default()
        };
        c.set_identity(me.with_skype_id("live:.cid.ca2738c364862c6"));
        let debug = format!("{c:?}");
        assert!(
            !debug.contains("secret"),
            "a token in the debug print: {debug}"
        );
        assert!(debug.contains("redacted") && debug.contains("teams-live"));
        c.save_to(&path, Some(&store), false, &account).unwrap();
        let text = on_disk(&path);
        assert!(!text.contains("secret"), "a token in the file: {text}");
        assert!(text.contains("tokens_in_keyring = true"));
        assert!(text.contains("live:.cid.ca2738c364862c6") && text.contains("teams-live"));
        let back = Config::load_from(&path, Some(&store), false, &account).unwrap();
        assert_eq!(
            back.refresh_token.as_deref(),
            Some("M.C540-msa-refresh-secret")
        );
        assert_eq!(back.skype_token.unwrap().token, "skype-jwt-secret");
    }

    #[test]
    fn with_a_keyring_the_file_holds_no_secrets() {
        let path = dir("keyring");
        let account = format!("test-keyring-{}", uuid::Uuid::new_v4());
        let store = FakeStore::new(true);
        signed_in()
            .save_to(&path, Some(&store), false, &account)
            .unwrap();
        let text = on_disk(&path);
        assert!(!text.contains("secret") && text.contains("tokens_in_keyring = true"));
        assert!(
            store
                .value
                .borrow()
                .as_deref()
                .unwrap()
                .contains("refresh-secret")
        );
        let back = Config::load_from(&path, Some(&store), false, &account).unwrap();
        assert_eq!(back.skype_token.unwrap().token, "skype-secret");
    }

    #[test]
    fn the_file_holds_tokens_only_when_opted_in() {
        let path = dir("optin");
        let account = format!("test-optin-{}", uuid::Uuid::new_v4());
        // OST_NO_KEYRING=1.
        signed_in().save_to(&path, None, true, &account).unwrap();
        assert!(on_disk(&path).contains("refresh-secret"));
        let back = Config::load_from(&path, None, true, &account).unwrap();
        assert_eq!(back.refresh_token.as_deref(), Some("refresh-secret"));
        // The setting, with a keyring that doesn't work.
        let path = dir("optin-setting");
        let mut c = signed_in();
        c.allow_token_file = true;
        c.save_to(&path, Some(&FakeStore::new(false)), false, &account)
            .unwrap();
        let text = on_disk(&path);
        assert!(text.contains("refresh-secret") && text.contains("allow_token_file = true"));
        // The opt-in is a fallback: a working keyring still gets them.
        let keyring_path = dir("optin-keyring");
        c.save_to(&keyring_path, Some(&FakeStore::new(true)), false, &account)
            .unwrap();
        assert!(!on_disk(&keyring_path).contains("secret"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn plaintext_tokens_move_to_the_keyring_once_it_works() {
        let path = dir("migrate");
        let account = format!("test-migrate-{}", uuid::Uuid::new_v4());
        // A file from OST 0.2.1, written when the keyring wasn't there.
        signed_in().save_to(&path, None, true, &account).unwrap();
        assert!(on_disk(&path).contains("refresh-secret"));
        let store = FakeStore::new(true);
        let c = Config::load_from(&path, Some(&store), false, &account).unwrap();
        assert_eq!(c.refresh_token.as_deref(), Some("refresh-secret"));
        let text = on_disk(&path);
        assert!(
            !text.contains("secret") && text.contains("tokens_in_keyring = true"),
            "the file still holds a token"
        );
        assert!(
            store
                .value
                .borrow()
                .as_deref()
                .unwrap()
                .contains("refresh-secret")
        );
        // Still no keyring: the plaintext copy goes all the same.
        let path = dir("migrate-nokeyring");
        signed_in().save_to(&path, None, true, &account).unwrap();
        let c = Config::load_from(&path, Some(&FakeStore::new(false)), false, &account).unwrap();
        assert_eq!(c.refresh_token.as_deref(), Some("refresh-secret"));
        assert!(!on_disk(&path).contains("secret"));
        memory_set(&account, None);
    }

    #[test]
    fn no_keyring_runs_find_tokens_another_run_moved_to_the_keyring() {
        // TASK-0368: OST signed in with OST_NO_KEYRING=1 keeps its tokens in
        // the file; a run of the same profile without the variable (another
        // OST, `teams-cli`) moves them to the keyring. The OST_NO_KEYRING run
        // then found none ("Token expired and no refresh token").
        let path = dir("mixed");
        let account = format!("test-mixed-{}", uuid::Uuid::new_v4());
        let keyring = FakeStore::new(true);
        signed_in().save_to(&path, None, true, &account).unwrap();
        assert!(on_disk(&path).contains("refresh-secret") && !on_disk_in_keyring(&path));
        let other = Config::load_from(&path, Some(&keyring), false, &account).unwrap();
        assert_eq!(other.refresh_token.as_deref(), Some("refresh-secret"));
        assert!(!on_disk(&path).contains("secret") && on_disk_in_keyring(&path));

        // The OST_NO_KEYRING run still has its sign-in, from the keyring
        // the config names.
        let mut c = Config::load_from(&path, Some(&keyring), true, &account).unwrap();
        assert_eq!(c.refresh_token.as_deref(), Some("refresh-secret"));
        assert_eq!(c.skype_token.as_ref().unwrap().token, "skype-secret");

        // Its next refresh goes to the file it was asked to use, the
        // keyring copy goes, and the config says where they are.
        c.set_refresh_token("refresh-rotated".into());
        c.save_to(&path, Some(&keyring), true, &account).unwrap();
        let text = on_disk(&path);
        assert!(text.contains("refresh-rotated") && !on_disk_in_keyring(&path));
        assert!(
            keyring.value.borrow().is_none(),
            "a second copy in the keyring"
        );

        // Restarts: with the variable (no keyring handed over, as the
        // config says file) and without it (back to the keyring).
        let again = Config::load_from(&path, None, true, &account).unwrap();
        assert_eq!(again.refresh_token.as_deref(), Some("refresh-rotated"));
        let k = Config::load_from(&path, Some(&keyring), false, &account).unwrap();
        assert_eq!(k.refresh_token.as_deref(), Some("refresh-rotated"));
        assert!(on_disk_in_keyring(&path) && !on_disk(&path).contains("secret"));
    }

    #[test]
    fn no_keyring_runs_sign_in_again_when_the_keyring_cant_be_read() {
        // The config says keyring, but this OST_NO_KEYRING run can't reach
        // one: signed out (not an error), and the next sign-in goes to the
        // file with the flag gone.
        let path = dir("mixed-nokeyring");
        let account = format!("test-mixed-nokeyring-{}", uuid::Uuid::new_v4());
        signed_in()
            .save_to(&path, Some(&FakeStore::new(true)), false, &account)
            .unwrap();
        let broken = FakeStore::new(false);
        let c = Config::load_from(&path, Some(&broken), true, &account).unwrap();
        assert!(c.refresh_token.is_none() && c.access_token.is_none());
        let c = Config::load_from(&path, None, true, &account).unwrap();
        assert!(c.refresh_token.is_none());
        signed_in()
            .save_to(&path, Some(&broken), true, &account)
            .unwrap();
        assert!(on_disk(&path).contains("refresh-secret") && !on_disk_in_keyring(&path));
        let back = Config::load_from(&path, None, true, &account).unwrap();
        assert_eq!(back.refresh_token.as_deref(), Some("refresh-secret"));
    }

    #[test]
    fn no_keyring_runs_open_the_keyring_only_when_the_config_they_read_names_it() {
        // The keyring is chosen from the same read of the file that the
        // tokens come from, not from an earlier look at it.
        let path = dir("lazy");
        let account = format!("test-lazy-{}", uuid::Uuid::new_v4());
        let keyring = FakeStore::new(true);
        let opened = std::cell::Cell::new(0);
        let store = || {
            opened.set(opened.get() + 1);
            Some(&keyring as &dyn SecretStore)
        };
        signed_in()
            .save_with(&path, &store, true, &account)
            .unwrap();
        let c = Config::load_locked(&path, &store, true, &account, None).unwrap();
        assert_eq!(c.refresh_token.as_deref(), Some("refresh-secret"));
        assert_eq!(opened.get(), 0, "an OST_NO_KEYRING run opened the keyring");
        Config::load_from(&path, Some(&keyring), false, &account).unwrap();
        let c = Config::load_locked(&path, &store, true, &account, None).unwrap();
        assert_eq!(c.refresh_token.as_deref(), Some("refresh-secret"));
        assert_eq!(opened.get(), 1);
    }

    #[test]
    fn moving_the_tokens_waits_for_the_profiles_lock() {
        // Another run's save holds the profile's lock: this run's move of
        // the file's tokens waits for it, then reads the file again.
        let path = dir("lock");
        let account = format!("test-lock-{}", uuid::Uuid::new_v4());
        signed_in().save_to(&path, None, true, &account).unwrap();
        let lock = ProfileLock::take(&path);
        let (p, a) = (path.clone(), account.clone());
        let mover = std::thread::spawn(move || {
            Config::load_from(&p, None, false, &a)
                .unwrap()
                .refresh_token
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(
            on_disk(&path).contains("refresh-secret"),
            "moved while another run held the lock"
        );
        drop(lock);
        assert_eq!(mover.join().unwrap().as_deref(), Some("refresh-secret"));
        assert!(!on_disk(&path).contains("secret"));
        memory_set(&account, None);
    }

    #[test]
    fn signing_out_forgets_the_memory_copy() {
        let path = dir("signout");
        let account = format!("test-signout-{}", uuid::Uuid::new_v4());
        let broken = FakeStore::new(false);
        signed_in()
            .save_to(&path, Some(&broken), false, &account)
            .unwrap();
        let mut c = Config::load_from(&path, Some(&broken), false, &account).unwrap();
        c.forget_account();
        c.save_to(&path, Some(&broken), false, &account).unwrap();
        assert!(memory_get(&account).is_none());
        let back = Config::load_from(&path, Some(&broken), false, &account).unwrap();
        assert!(back.refresh_token.is_none());
    }

    /// TASK-0471 (review H3.3): saving a signed-out config removes the
    /// keyring entry instead of writing an empty one, and the file no
    /// longer names the keyring, so the next load doesn't ask it.
    #[test]
    fn a_save_without_tokens_deletes_the_keyring_entry() {
        let (path, account, store, _) = kept_profile("empty");
        assert!(store.value.borrow().is_some());
        let mut c = Config::load_from(&path, Some(&store), false, &account).unwrap();
        assert!(c.tokens_in_keyring);
        c.forget_account();
        c.save_to(&path, Some(&store), false, &account).unwrap();
        assert!(store.value.borrow().is_none(), "an entry was left");
        assert!(!on_disk(&path).contains("tokens_in_keyring"));
        let reads = store.gets.get();
        let back = Config::load_from(&path, Some(&store), false, &account).unwrap();
        assert!(back.refresh_token.is_none() && !back.tokens_in_keyring);
        assert_eq!(store.gets.get(), reads, "the keyring was asked");
        // Saving again (settings only) doesn't create one either.
        back.save_to(&path, Some(&store), false, &account).unwrap();
        assert!(store.value.borrow().is_none());
        // Nor does a profile that never signed in (Settings saved first).
        let fresh = dir("fresh");
        let other = FakeStore::new(true);
        Config::default()
            .save_to(&fresh, Some(&other), false, &account)
            .unwrap();
        assert!(other.value.borrow().is_none());
    }

    #[test]
    fn profile_folders_are_only_named_by_profile_names() {
        assert!(profile_dir("").is_ok());
        assert!(profile_dir("test2").unwrap().ends_with("profiles/test2"));
        for bad in ["..", "../x", "a/b", ".hidden", "x y", "/etc"] {
            assert!(profile_dir(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
#[path = "config_more_tests.rs"]
mod more_tests;
