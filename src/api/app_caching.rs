//! Teams' app caching for hosted apps (docs/spec/app-host.md "App
//! caching"): which hidden app pages Teams keeps, and for how long.
//!
//! Teams desktop keeps a hidden app's page only when the app opted in
//! (its page registered both TeamsJS `load` and `beforeUnload` handlers,
//! Teams' isAppRegisteredForCaching) and answered `beforeUnload` with
//! `readyToUnload` in time; any other app is unloaded when it's hidden and
//! starts afresh. The limits are Teams' `extensibility` ECS settings, with
//! the defaults burnt into Teams 26334 (config-prod), as its cache
//! management service reads them for the main window's content
//! (`enableAppCachinginMainContent`).

use serde::Serialize;
use serde_json::Value;

/// Teams' default for each setting it reads (config-prod, Teams 26334).
const MAX_SIZE: i64 = 2;
const MAX_SIZE_COPILOT: i64 = 2;
const EXPIRE_MINUTES_MAIN_CONTENT: f64 = 30.0;
const EXPIRE_MINUTES_COPILOT: f64 = 60.0;
const UNLOAD_TIMEOUT_MS: i64 = 15_000;
const NUMBER_OF_REQUESTS: i64 = 10;
const NUMBER_OF_VIOLATIONS: i64 = 2;
const REQUEST_INTERVAL_MINUTES: f64 = 5.0;
const MONITOR_INTERVAL_MINUTES: f64 = 0.2;
/// `appCachingExcludedApps`: never cached.
const EXCLUDED: &[&str] = &[
    "5db56dd0-534d-467b-aeda-d622bee2574a",
    "77be3f72-7c14-415f-992c-3511dd54a4ae",
    "66aeee93-507d-479a-a3ef-8f494af43945",
    "62554c36-4756-4d4e-b8fb-f4b24875ae0c",
];
/// `keepAppInCacheExcludedApps`: unloaded rather than kept.
const KEEP_EXCLUDED: &[&str] = &[
    "66aeee93-507d-479a-a3ef-8f494af43945",
    "77be3f72-7c14-415f-992c-3511dd54a4ae",
    "62554c36-4756-4d4e-b8fb-f4b24875ae0c",
];
/// `appCachingRequestAllowedWhenCached`: the TeamsJS calls a hidden app
/// may still make; Teams ignores any other.
const ALLOWED_WHEN_CACHED: &[&str] = &[
    "appInitialization.appLoaded",
    "appInitialization.expectedFailure",
    "appInitialization.failure",
    "appInitialization.success",
    "readyToUnload",
    "registerHandler",
    "initialize",
    "getConfigSetting",
    "getContext",
    "authentication.getAuthToken",
    "authentication.getUser",
    "settings.getSettings",
    "teams.refreshSiteUrl",
    "files.getCloudStorageFolders",
    "nestedAppAuth.execute",
    "copilot.eligibility.getEligibilityInfo",
];

/// The limits for the main window's hosted apps.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Whether a hidden app may be kept at all.
    pub enabled: bool,
    /// How many hidden apps are kept (the least recently used goes).
    pub max_size: i64,
    /// A hidden app is unloaded this long after it was hidden.
    pub expire_ms: i64,
    /// How long an app has to answer `beforeUnload` with `readyToUnload`.
    pub unload_timeout_ms: i64,
    /// Apps never kept.
    pub excluded: Vec<String>,
    /// The calls a hidden app may still make.
    pub allowed_when_cached: Vec<String>,
    /// A hidden app making this many calls in `request_window_ms` counts
    /// one violation; at `violations` it is unloaded.
    pub requests: i64,
    pub violations: i64,
    pub request_window_ms: i64,
    /// How often Teams audits its kept apps (the calls counted above).
    pub audit_ms: i64,
}

/// The limits from Teams' settings (`setting` reads one from the
/// `extensibility` namespace; Teams' defaults fill the rest), for a user
/// with or without a Microsoft 365 Copilot licence (Teams keeps apps
/// longer for Copilot users: `appCachingOptimizedForCopilot`).
pub fn limits(setting: impl Fn(&str) -> Option<Value>, copilot: bool) -> Limits {
    // Teams' ECS keys carry an "NS" suffix (its namespaced settings); the
    // plain name is read too.
    let get = |k: &str| setting(&format!("{k}NS")).or_else(|| setting(k));
    let flag = |k: &str, d: bool| get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    let int = |k: &str, d: i64| get(k).and_then(|v| v.as_i64()).unwrap_or(d);
    let num = |k: &str, d: f64| get(k).and_then(|v| v.as_f64()).unwrap_or(d);
    let list = |k: &str, d: &[&str]| -> Vec<String> {
        get(k)
            .and_then(|v| v.as_array().cloned())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_else(|| d.iter().map(|s| s.to_string()).collect())
    };
    let optimized = copilot && flag("appCachingOptimizedForCopilot", true);
    let max_size = if optimized {
        int("appCachingMaxSizeCopilot", MAX_SIZE_COPILOT)
    } else {
        int("appCachingMaxSize", MAX_SIZE)
    };
    let expire_minutes = if optimized {
        num("appCachingExpireMinutesCopilot", EXPIRE_MINUTES_COPILOT)
    } else {
        num(
            "appCachingExpireMinutesMainContent",
            EXPIRE_MINUTES_MAIN_CONTENT,
        )
    };
    let mut excluded = list("appCachingExcludedApps", EXCLUDED);
    if flag("enableKeepAppInCache", true) {
        for a in list("keepAppInCacheExcludedApps", KEEP_EXCLUDED) {
            if !excluded.contains(&a) {
                excluded.push(a);
            }
        }
    }
    Limits {
        enabled: flag("enableAppCaching", true)
            && flag("enableAppCachinginMainContent", true)
            && flag("enableKeepAppInCache", true),
        // (Teams keeps at least one: a size below 1 counts as 1.)
        max_size: max_size.max(1),
        expire_ms: (expire_minutes.max(0.0) * 60_000.0) as i64,
        unload_timeout_ms: int("appCachingUnloadTimeoutMilliseconds", UNLOAD_TIMEOUT_MS).max(0),
        excluded,
        allowed_when_cached: list("appCachingRequestAllowedWhenCached", ALLOWED_WHEN_CACHED),
        requests: int("appCachingNumberOfRequests", NUMBER_OF_REQUESTS).max(1),
        violations: int("appCachingNumberOfViolations", NUMBER_OF_VIOLATIONS).max(1),
        request_window_ms: (num(
            "appCachingMonitorRequestIntervalMinutes",
            REQUEST_INTERVAL_MINUTES,
        )
        .max(0.0)
            * 60_000.0) as i64,
        // (At least a second apart.)
        audit_ms: (num("appCachingMonitorIntervalMinutes", MONITOR_INTERVAL_MINUTES) * 60_000.0)
            .max(1000.0) as i64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn teams_defaults_without_settings() {
        let l = limits(|_| None, false);
        assert!(l.enabled);
        assert_eq!(l.max_size, 2);
        assert_eq!(l.expire_ms, 30 * 60_000);
        assert_eq!(l.unload_timeout_ms, 15_000);
        assert_eq!(
            (l.requests, l.violations, l.request_window_ms),
            (10, 2, 5 * 60_000)
        );
        assert_eq!(l.audit_ms, 12_000);
        assert!(l.allowed_when_cached.iter().any(|f| f == "getContext"));
        assert!(!l.allowed_when_cached.iter().any(|f| f == "executeDeepLink"));
        // Meeting Q&A is never kept.
        assert!(
            l.excluded
                .iter()
                .any(|a| a == "5db56dd0-534d-467b-aeda-d622bee2574a")
        );
    }

    #[test]
    fn copilot_users_keep_apps_longer() {
        let l = limits(|_| None, true);
        assert_eq!(l.max_size, 2);
        assert_eq!(l.expire_ms, 60 * 60_000);
        // Unless the setting is off.
        let off = |k: &str| (k == "appCachingOptimizedForCopilotNS").then(|| json!(false));
        assert_eq!(limits(off, true).expire_ms, 30 * 60_000);
    }

    #[test]
    fn ecs_settings_override_the_defaults() {
        let ecs = |k: &str| match k {
            "appCachingMaxSizeNS" => Some(json!(4)),
            "appCachingExpireMinutesMainContentNS" => Some(json!(0.5)),
            "appCachingUnloadTimeoutMillisecondsNS" => Some(json!(3000)),
            "appCachingExcludedAppsNS" => Some(json!(["app-x"])),
            "keepAppInCacheExcludedAppsNS" => Some(json!([])),
            "appCachingRequestAllowedWhenCachedNS" => Some(json!(["getContext"])),
            _ => None,
        };
        let l = limits(ecs, false);
        assert_eq!(l.max_size, 4);
        assert_eq!(l.expire_ms, 30_000);
        assert_eq!(l.unload_timeout_ms, 3000);
        assert_eq!(l.excluded, vec!["app-x".to_string()]);
        assert_eq!(l.allowed_when_cached, vec!["getContext".to_string()]);
        // A size of 0 keeps one, as Teams does.
        assert_eq!(
            limits(|k| (k == "appCachingMaxSizeNS").then(|| json!(0)), false).max_size,
            1
        );
    }

    #[test]
    fn caching_turned_off() {
        for k in [
            "enableAppCachingNS",
            "enableAppCachinginMainContentNS",
            "enableKeepAppInCacheNS",
        ] {
            assert!(
                !limits(|x| (x == k).then(|| json!(false)), false).enabled,
                "{k}"
            );
        }
    }
}
