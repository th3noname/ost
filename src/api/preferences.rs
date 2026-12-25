// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams' personal settings (the `userPersonalSettings` user property, a
//! JSON string): what the client remembers for you across devices, such as
//! the 1:1 chat header's last call choice.

use anyhow::{Context, Result};

use super::client::TeamsClient;

/// The user property holding the settings.
const PROPERTY: &str = "userPersonalSettings";

/// Your settings, `{}` when none are saved.
pub async fn personal_settings(client: &TeamsClient) -> Result<serde_json::Value> {
    let v = super::user_props::user_properties(client).await?;
    Ok(v.get(PROPERTY)
        .and_then(|s| s.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| serde_json::json!({})))
}

/// `patch` merged into `base`, objects key by key (Teams' updateUserPreferences
/// changes only the settings it is given).
pub fn merged(mut base: serde_json::Value, patch: &serde_json::Value) -> serde_json::Value {
    match (base.as_object_mut(), patch.as_object()) {
        (Some(b), Some(p)) => {
            for (k, v) in p {
                let old = b.remove(k).unwrap_or(serde_json::Value::Null);
                b.insert(k.clone(), merged(old, v));
            }
            base
        }
        _ => patch.clone(),
    }
}

/// Change some settings, keeping the rest: `PUT /v1/users/ME/properties?
/// name=userPersonalSettings` with the whole JSON string.
pub async fn update_personal_settings(
    client: &TeamsClient,
    patch: &serde_json::Value,
) -> Result<()> {
    let all = merged(personal_settings(client).await?, patch);
    let url = format!(
        "{}/v1/users/ME/properties?name={PROPERTY}",
        client.chat_service_url()
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ PROPERTY: all.to_string() }),
        )
        .await?;
    Ok(())
}

/// The 1:1 header's call button: video when the last call you placed from
/// it was a video call (`chatSettings.mruChatHeaderCallOption`, default
/// `VOICE_CALL`).
pub fn header_call_is_video(settings: &serde_json::Value) -> bool {
    settings
        .pointer("/chatSettings/mruChatHeaderCallOption")
        .and_then(|v| v.as_str())
        == Some("VIDEO_CALL")
}

/// The patch that remembers the header's call choice, as Teams writes it.
pub fn header_call_patch(video: bool) -> serde_json::Value {
    serde_json::json!({ "chatSettings": { "mruChatHeaderCallOption": if video { "VIDEO_CALL" } else { "VOICE_CALL" } } })
}

/// The `callAccessibilitySettings` user property: live captions' "Always
/// turn on captions" (`startCaptionsAutomatically`) and "Filter profane
/// words" (`profanityFilterEnabled`), with Teams' other calling
/// accessibility settings.
const CALL_ACCESSIBILITY: &str = "callAccessibilitySettings";

/// Teams' defaults for the calling accessibility settings (its
/// `callAccessibilitySettings` reader when none are saved).
pub fn call_accessibility_defaults() -> serde_json::Value {
    serde_json::json!({
        "accessibilityModeEnabled": false,
        "accessibilityModeEnabledV2": false,
        "selectedInterpreters": [],
        "selectedDHHInterpreters": [],
        "startCaptionsAutomatically": false,
        "profanityFilterEnabled": false,
        "signLanguageModeSelection": "SIGNER",
        "showSignerIdentificationToOthers": true,
        "hideCallMonitorOnMinimize": false,
    })
}

/// Your calling accessibility settings (Teams' defaults where unsaved).
pub async fn call_accessibility_settings(client: &TeamsClient) -> Result<serde_json::Value> {
    let v: serde_json::Value = match super::user_props::user_properties(client).await {
        Ok(v) => (*v).clone(),
        // An account that never saved a property has none yet: Teams'
        // defaults (as all_properties).
        Err(e) if format!("{e:#}").contains("UserProperties not found") => serde_json::json!({}),
        Err(e) => return Err(e),
    };
    Ok(call_accessibility_from_properties(&v))
}

/// The settings in a user properties object, over Teams' defaults.
pub fn call_accessibility_from_properties(v: &serde_json::Value) -> serde_json::Value {
    let saved = v
        .get(CALL_ACCESSIBILITY)
        .and_then(|s| s.as_str())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    merged(call_accessibility_defaults(), &saved)
}

/// Change some calling accessibility settings: Teams PUTs the whole object
/// (as its GraphQL cache holds it, `__typename` included).
pub async fn update_call_accessibility_settings(
    client: &TeamsClient,
    patch: &serde_json::Value,
) -> Result<serde_json::Value> {
    let mut all = merged(call_accessibility_settings(client).await?, patch);
    if let Some(o) = all.as_object_mut() {
        o.insert("__typename".into(), "CallAccessibilitySettings".into());
    }
    let url = format!(
        "{}/v1/users/ME/properties?name={CALL_ACCESSIBILITY}",
        client.chat_service_url()
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ CALL_ACCESSIBILITY: all.to_string() }),
        )
        .await?;
    Ok(all)
}

/// Settings kept as user properties whose value is a JSON object in a
/// string (Teams merges the changed keys into the whole object).
pub const JSON_PROPERTIES: [&str; 8] = [
    PROPERTY,
    CALL_ACCESSIBILITY,
    // Settings ▸ Chats and channels ▸ Compose: {enterKeyBehavior
    // "Default" | "CreateNewLine"}, roamed as Teams' Settings writes it
    // (Teams web 2026-12-09).
    "composeUserSettings",
    "simpleCollabUserSettings",
    "suggestedRepliesSettings",
    // Settings ▸ General ▸ Keyboard shortcuts: {shortcutProfile,
    // customShortcuts}.
    "keyboardShortcutsSettings",
    // Settings ▸ Notifications ▸ Calendar: Graph apps' notification
    // settings by app id ({activityGenerationSettings, toastSettings}).
    "userGraphSettings",
    // Settings ▸ Privacy ▸ Manage my work location: Teams' places
    // settings ({autoUpdateLocationPreference "Enabled"/"Disabled",
    // autoLocationFirstEngagement, ...}).
    "placesSettings",
];

/// Settings kept as plain string user properties ("true", "COMFY", …),
/// written as Teams' Settings writes them.
pub const PLAIN_PROPERTIES: [&str; 11] = [
    "messageDensity",
    // Settings ▸ Calls ▸ Viewing incoming calls: "immersive" (Large
    // window, the default) or "minimized" (Small window).
    "callViewMode",
    "readReceiptsEnabled",
    "enableChannelsV2",
    "userEnableSurveysNotification",
    "showInMeetingReport",
    "enablePushToTalk",
    "preferredSkinToneIndex",
    // Settings ▸ Privacy ▸ Optional connected experiences ("true"/"false",
    // on unless "false").
    "controllerConnectedServicesEnabled",
    // A personal account's Settings ▸ Privacy ▸ Manage who can add you to
    // groups / Manage who can call you: "true" is Your contacts, "false"
    // Anyone (Teams free's web client, captured 2026-11-28).
    "disableNonContactAddToGroup",
    "disableNonContactCall",
];

/// All your user properties, the JSON-string ones parsed (Settings reads
/// these; unsaved settings are absent and take Teams' defaults).
pub async fn all_properties(client: &TeamsClient) -> Result<serde_json::Value> {
    let v = match super::user_props::user_properties(client).await {
        Ok(v) => v,
        // An account that never saved a property has none yet (404,
        // "UserProperties not found"): every setting is at its default.
        Err(e) if format!("{e:#}").contains("UserProperties not found") => {
            return Ok(serde_json::json!({}));
        }
        Err(e) => return Err(e),
    };
    Ok(parsed_properties(&v))
}

/// The properties with JSON-string objects parsed into objects.
pub fn parsed_properties(v: &serde_json::Value) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for (k, x) in v.as_object().into_iter().flatten() {
        let parsed = x
            .as_str()
            .filter(|_| JSON_PROPERTIES.contains(&k.as_str()))
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .unwrap_or_else(|| x.clone());
        out.insert(k.clone(), parsed);
    }
    serde_json::Value::Object(out)
}

/// Change a setting kept in a user property: for a JSON one, `value` is a
/// patch merged into what is saved; for a plain one, the string itself.
/// Returns the property's new value.
pub async fn set_property(
    client: &TeamsClient,
    name: &str,
    value: &serde_json::Value,
) -> Result<serde_json::Value> {
    let saved = if JSON_PROPERTIES.contains(&name) {
        if name == CALL_ACCESSIBILITY {
            return update_call_accessibility_settings(client, value).await;
        }
        let all = all_properties(client).await?;
        let base = all
            .get(name)
            .cloned()
            .filter(|b| b.is_object())
            .unwrap_or_else(|| serde_json::json!({}));
        let next = merged(base, value);
        (next.to_string(), next)
    } else if PLAIN_PROPERTIES.contains(&name) {
        let s = value
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| value.to_string());
        (s.clone(), serde_json::Value::String(s))
    } else {
        anyhow::bail!("Not a setting: {name}");
    };
    let url = format!(
        "{}/v1/users/ME/properties?name={name}",
        client.chat_service_url()
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ name: saved.0 }),
        )
        .await?;
    Ok(saved.1)
}

/// Settings Teams keeps in the middle tier (captured on winpc 2026-11-10):
/// "Set my status to do not disturb when I'm sharing my screen"
/// (`PUT beta/usersettings/allowAutoDndSettings {isEnabled}`, write only;
/// on unless saved off), "Block calls with no caller ID" (`POST
/// beta/usersettings/blockedCallers {blockAnonymousCaller}`, read with GET)
/// and "Automatically identify me in live captions and live transcripts"
/// (`beta/users/{get,update}UserTranscriptMeetingSettings/tenant/{t}/user/{o}`
/// with `attributionSettings.enableSpeakerAttribution`).
pub async fn middle_tier_settings(client: &TeamsClient) -> Result<serde_json::Value> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let get = |path: String| {
        let req = client
            .http()
            .get(format!("{mt}/{path}"))
            .bearer_auth(token.clone());
        async move {
            let r = req.send().await.ok()?;
            if !r.status().is_success() {
                return None;
            }
            r.json::<serde_json::Value>().await.ok()
        }
    };
    let blocked = get("beta/usersettings/blockedCallers".into()).await;
    let transcript = match (client.tenant_id(), client.object_id()) {
        (Some(t), Some(o)) => {
            get(format!(
                "beta/users/getUserTranscriptMeetingSettings/tenant/{t}/user/{o}"
            ))
            .await
        }
        _ => None,
    };
    // End-to-end encrypted calls: your choice (a bare JSON boolean) and
    // whether the tenant lets you choose.
    let e2ee = get(E2EE_SETTING_PATH.into()).await;
    let e2ee_policy =
        super::custom_emoji::effective_policies(client, &["teamsEnhancedEncryptionPolicy"])
            .await
            .ok();
    Ok(serde_json::json!({
        "blockAnonymousCaller": blocked.as_ref().and_then(|b| b["blockAnonymousCaller"].as_bool()).unwrap_or(false),
        "enableSpeakerAttribution": transcript.as_ref().and_then(|t| t.pointer("/attributionSettings/enableSpeakerAttribution")?.as_bool()).unwrap_or(true),
        "useEndToEndEncryption": e2ee.as_ref().and_then(serde_json::Value::as_bool).unwrap_or(false),
        "e2eeAllowedByAdmin": e2ee_policy.as_ref().is_some_and(e2ee_calls_allowed),
    }))
}

/// Where Teams keeps "End-to-end encrypted calls" (Settings ▸ Privacy;
/// `e2eeMiddleTierEndpoint` "/beta" + "/usersettings/useEndToEndEncryption",
/// read from there since `e2eeReadSettingFromBVD` is on): GET answers a bare
/// boolean, PUT takes `{useEndToEndEncryption}`.
pub const E2EE_SETTING_PATH: &str = "beta/usersettings/useEndToEndEncryption";

/// Whether the tenant lets you turn on end-to-end encrypted calls (Teams'
/// `e2eePolicyEnabled`): the effective teamsEnhancedEncryptionPolicy's
/// `callingEndtoEndEncryptionEnabledType` is anything but "Disabled" (its
/// default; "DisabledUserOverride" lets you choose).
pub fn e2ee_calls_allowed(policies: &serde_json::Value) -> bool {
    policies
        .pointer("/teamsEnhancedEncryptionPolicy/value/callingEndtoEndEncryptionEnabledType")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Disabled")
        != "Disabled"
}

/// Whether Teams offers Park Call to you (its callingSupportService's
/// `_isCallParkEnabled && _isEvEnabled`): the effective teamsCallParkPolicy
/// allows it (`allowCallPark`, left out when false) and you're an
/// Enterprise Voice user (`voiceAdminSettings.isEvEnabled`, which needs a
/// Teams Phone licence).
pub fn call_park_allowed(policies: &serde_json::Value, voice_admin: &serde_json::Value) -> bool {
    policies
        .pointer("/teamsCallParkPolicy/value/allowCallPark")
        .and_then(serde_json::Value::as_bool)
        == Some(true)
        && voice_admin
            .pointer("/voiceAdminSettings/value/isEvEnabled")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
}

/// [`call_park_allowed`] for you, read from the middle tier.
pub async fn call_park_available(client: &TeamsClient) -> Result<bool> {
    let policies =
        super::custom_emoji::effective_policies(client, &["teamsCallParkPolicy"]).await?;
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let resp = client
        .http()
        .post(format!("{mt}/beta/users/useraggregatesettings"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "voiceAdminSettings": true }))
        .send()
        .await
        .context("Voice admin settings request")?;
    if !resp.status().is_success() {
        anyhow::bail!(
            "HTTP {} reading voice admin settings",
            resp.status().as_u16()
        );
    }
    let voice: serde_json::Value = resp.json().await.unwrap_or_default();
    Ok(call_park_allowed(&policies, &voice))
}

/// Your "End-to-end encrypted calls" choice (off unless saved on).
pub async fn e2ee_calls_enabled(client: &TeamsClient) -> Result<bool> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let resp = client
        .http()
        .get(format!("{mt}/{E2EE_SETTING_PATH}"))
        .bearer_auth(token)
        .send()
        .await
        .context("E2EE setting")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} reading the E2EE setting", resp.status().as_u16());
    }
    Ok(resp
        .json::<serde_json::Value>()
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false))
}

/// Your calling settings, as Settings ▸ Calls reads them (`GET {mt}/beta/
/// usersettings/{mri}/voicesettings`): {callRedirectionSettings, …}.
pub async fn voice_settings(client: &TeamsClient) -> Result<serde_json::Value> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let me = client.self_mri().context("No user id")?;
    let resp = client
        .http()
        .get(format!("{mt}/beta/usersettings/{me}/voicesettings"))
        .bearer_auth(token)
        .send()
        .await
        .context("Voice settings request")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} reading voice settings", resp.status().as_u16());
    }
    resp.json().await.context("Voice settings reply")
}

/// One of your settings from Teams' aggregated settings (`POST
/// {mt}/beta/users/useraggregatesettings {"<name>": true}` → `<name>.value`,
/// Teams' getUserAggregatedSettings).
async fn aggregated_setting(client: &TeamsClient, name: &str) -> Result<serde_json::Value> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let resp = client
        .http()
        .post(format!("{mt}/beta/users/useraggregatesettings"))
        .bearer_auth(token)
        .json(&serde_json::json!({ name: true }))
        .send()
        .await
        .with_context(|| format!("{name} request"))?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} reading {name}", resp.status().as_u16());
    }
    let v: serde_json::Value = resp.json().await.with_context(|| format!("{name} reply"))?;
    Ok(v[name]["value"].clone())
}

/// Your voice admin settings as Teams' voice settings store reads them
/// (the aggregated voiceAdminSettings): ringtoneSettings, electedSettings
/// (the voicemail settings), isEvEnabled, delegationSettings, ….
pub async fn voice_admin_settings(client: &TeamsClient) -> Result<serde_json::Value> {
    aggregated_setting(client, "voiceAdminSettings").await
}

/// Your phone numbers (the aggregated teamsUserPhoneNumbers, as Teams'
/// Calls app reads them): `{phoneNumbers: [{telephoneNumber,
/// assignmentCategory: Primary | Private | Alternate}]}`.
pub async fn user_phone_numbers(client: &TeamsClient) -> Result<serde_json::Value> {
    aggregated_setting(client, "teamsUserPhoneNumbers").await
}

/// Your ringtone settings as Teams reads them (the voice admin settings'
/// ringtoneSettings): {assignments: {ringToneAssignments: [{type, value,
/// associatedEntityId}]}}.
pub async fn ringtone_settings(client: &TeamsClient) -> Result<serde_json::Value> {
    Ok(voice_admin_settings(client).await?["ringtoneSettings"].clone())
}

/// Your voicemail settings as Teams reads them (`getVoicemailSettings`:
/// the voice admin settings' electedSettings): vmCallAnswerRule,
/// vmTransferTarget {objectId, tenantId, type, sipUri, telUri}, ….
pub fn voicemail_settings_of(voice_admin: &serde_json::Value) -> serde_json::Value {
    match voice_admin.get("electedSettings") {
        Some(v) if v.is_object() => v.clone(),
        _ => serde_json::json!({}),
    }
}

/// Teams' voicemail transfer target for a picked person or number
/// (settings-app `rg`): a user (8:orgid:), a call queue or auto attendant
/// (28:) or a phone number (4:); the tenant only when there is an object id.
pub fn voicemail_transfer_target(mri: &str, object_id: &str, tenant_id: &str) -> serde_json::Value {
    let has_oid = !object_id.is_empty();
    let kind = if !has_oid {
        "Pstn"
    } else if mri.starts_with("8:") {
        "User"
    } else {
        "ApplicationEndpoint"
    };
    let opt = |s: &str| {
        if has_oid {
            serde_json::Value::from(s)
        } else {
            serde_json::Value::Null
        }
    };
    serde_json::json!({
        "objectId": opt(object_id),
        "tenantId": opt(tenant_id),
        "type": kind,
        "sipUri": null,
        // Teams strips the first "4:" (so a user's telUri is its MRI).
        "telUri": mri.replacen("4:", "", 1),
    })
}

/// The MRI Teams shows for a saved transfer target.
pub fn voicemail_target_mri(target: &serde_json::Value) -> Option<String> {
    let s = |k: &str| {
        target
            .get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    Some(match target.get("type").and_then(|v| v.as_str())? {
        "Unspecified" | "Pstn" => format!("4:{}", s("telUri")),
        "ApplicationEndpoint" => crate::identity::app_endpoint_mri(&s("objectId")),
        "User" => crate::identity::work_user_mri(&s("objectId")),
        _ => s("objectId"),
    })
}

/// Teams' call redirection body (captured 2026-11-10) from the page's
/// choices: forward everything to voicemail, or ring and then redirect
/// unanswered calls to voicemail (or not) after `delay` seconds.
pub fn call_redirection_body(
    forward_all: bool,
    unanswered_to_voicemail: bool,
    delay: u32,
) -> serde_json::Value {
    let forwarding = if forward_all {
        serde_json::json!({ "isEnabled": true, "forwardingType": "Immediate", "targetType": "Voicemail", "target": null, "delaySeconds": 0 })
    } else {
        serde_json::json!({ "isEnabled": false, "forwardingType": "Simultaneous", "target": null, "delaySeconds": 0 })
    };
    serde_json::json!({
        "callForwardingSettings": forwarding,
        "callGroupDetails": { "callOrder": "simultaneous", "delaySeconds": 0, "targets": [] },
        "unansweredCallSettings": { "isEnabled": !forward_all && unanswered_to_voicemail, "targetType": "Voicemail", "target": null, "delaySeconds": delay, "safeForward": false },
        "favoriteTargets": { "targets": [] },
    })
}

/// Save a Settings ▸ Calls change: "redirection" (a call_redirection_body),
/// "voicemail" (Teams' voicemail settings with only the changed keys set,
/// the rest null) or "ringtone" (ringtone_body).
pub async fn set_voice_setting(
    client: &TeamsClient,
    which: &str,
    body: &serde_json::Value,
) -> Result<()> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let me = client.self_mri().context("No user id")?;
    let (path, body) = match which {
        "redirection" => ("callredirectionsettings", body.clone()),
        "voicemail" => {
            let mut all = serde_json::json!({
                "vmEnabled": null, "vmUseOof": null, "vmUseAutoRepliesForOof": null, "vmUseCalForOof": null,
                "vmCallAnswerRule": null, "vmAudioLang": null, "vmTransferTarget": null,
                "vmDefaultGreetingPromptOverwrite": null, "vmDefaultOofGreetingPromptOverwrite": null,
            });
            // Only Teams' VoicemailSettingsInput fields go (the read has
            // more, such as blockOutgoingCallerId).
            for (k, v) in body.as_object().into_iter().flatten() {
                if all.get(k).is_some() {
                    all[k] = v.clone();
                }
            }
            ("voicemailsettings", all)
        }
        // Teams' ringtones (`{assignments: {ringToneAssignments: [{type,
        // value}]}}`; Ring, the default, isn't listed).
        "ringtone" => ("ringtonesettings", body.clone()),
        _ => anyhow::bail!("Not a calls setting: {which}"),
    };
    let resp = client
        .http()
        .post(format!("{mt}/beta/usersettings/{me}/{path}"))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .context("Calls setting save")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} saving {which}", resp.status().as_u16());
    }
    Ok(())
}

/// Teams' calling policy as Settings ▸ Calls and the Calls app use it (the
/// effective teamsCallingPolicy and teamsCallParkPolicy with Teams'
/// defaults, CallingPolicySettingStore), whether you're an Enterprise Voice
/// (Teams Phone) user, and what Teams' callingSupportService works out from
/// them: `pstn` (isPSTNCallingAllowed: the Calls app's dial pad), `park`
/// (isCallParkEnabled: its Parked calls button) and `forwarding`
/// (isForwardingAllowed: its forwarding menu).
pub async fn calling_policy(
    client: &TeamsClient,
    voice_admin: &serde_json::Value,
    cache_dir: &std::path::Path,
) -> serde_json::Value {
    let p = calling_policies(client, cache_dir).await;
    let voice = voice_aggregates(client).await.unwrap_or_default();
    calling_policy_of(&p, voice_admin, &voice)
}

/// Only the meeting policy's call gates ([`meeting_gates_of`]), for when
/// the voice admin settings [`calling_policy`] needs didn't load.
pub async fn meeting_gates(client: &TeamsClient, cache_dir: &std::path::Path) -> serde_json::Value {
    meeting_gates_of(&calling_policies(client, cache_dir).await)
}

/// The effective calling, call park, meeting and meeting branding
/// policies, the meeting policy kept in `cache_dir`
/// ([`with_cached_meeting_policy`]).
async fn calling_policies(client: &TeamsClient, cache_dir: &std::path::Path) -> serde_json::Value {
    let fetched = super::custom_emoji::effective_policies(
        client,
        &[
            "teamsCallingPolicy",
            "teamsCallParkPolicy",
            "teamsMeetingPolicy",
            "teamsMeetingBrandingPolicy",
        ],
    )
    .await
    .ok();
    let file = cache_dir.join(meeting_policy_cache_name(
        crate::config::profile().as_deref(),
    ));
    let account = client.object_id().unwrap_or_default();
    with_cached_meeting_policy(fetched, &file, &account)
}

/// The cached meeting policy's file: each profile keeps its own (as ECS'
/// reply, [`super::ecs::cache_name`]).
pub fn meeting_policy_cache_name(profile: Option<&str>) -> String {
    match profile {
        Some(p) => format!("meeting-policy-{p}.json"),
        None => "meeting-policy.json".to_string(),
    }
}

/// The effective policies with the last meeting policy fetched: one that
/// came back is saved to `file` (owner-only, with the `account` it's
/// for) and used; when the fetch failed, or its reply had no meeting
/// policy, the one saved for this account stands in, as Teams 26304 keeps
/// the policies it had (PoliciesResolversDataProvider's parsePolicies
/// replaces only the namespaces a reply has). Another account's (the
/// profile signed in again as someone else) is never used. With nothing
/// saved there's no meeting policy, and [`calling_policy_of`] falls back
/// as Teams does.
pub fn with_cached_meeting_policy(
    fetched: Option<serde_json::Value>,
    file: &std::path::Path,
    account: &str,
) -> serde_json::Value {
    let mut p = fetched
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    match p.get("teamsMeetingPolicy") {
        Some(m) if m.get("value").is_some_and(serde_json::Value::is_object) => {
            if let Some(dir) = file.parent() {
                let _ = crate::private_fs::create_private_dir(dir);
            }
            let saved = serde_json::json!({ "account": account, "teamsMeetingPolicy": m });
            if let Ok(bytes) = serde_json::to_vec(&saved) {
                let _ = crate::private_fs::write_private(file, &bytes);
            }
        }
        _ => {
            if let Some(saved) = std::fs::read(file)
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .filter(|v| !account.is_empty() && v["account"].as_str() == Some(account))
                .map(|v| v["teamsMeetingPolicy"].clone())
                .filter(|m| m.get("value").is_some_and(serde_json::Value::is_object))
            {
                p["teamsMeetingPolicy"] = saved;
            }
        }
    }
    p
}

/// The meeting policy's call gates, each key read as Teams 26304 reads it
/// when the policy leaves it out (or there's no meeting policy at all: a
/// first run whose fetch failed); see meeting_policy_absent_keys_as_teams.
/// - allowIPVideo (isVideoAllowedByPolicy) and allowMeetingReactions
///   (isMeetingReactionsAllowedByPolicy) are policy settings with no
///   default value that Teams tests for truth: absent, off (the middle
///   tier leaves out the ones turned off, 2026-12-11).
/// - screenSharingMode, ipAudioMode and ipVideoMode come from
///   MeetingPolicySettingsStore, whose defaults fill in an absent one:
///   "EntireScreen" and "EnabledOutgoingIncoming".
///
/// With no meeting policy at all (its fetch failed and none was ever saved
/// for the account) sharing fails closed, "Disabled", until a policy is
/// known: an administrator's sharing restriction can't be bypassed by a
/// failed fetch (Codex security review). Video is already off then.
pub fn meeting_gates_of(policies: &serde_json::Value) -> serde_json::Value {
    let m = policies.pointer("/teamsMeetingPolicy/value");
    let mode = |k: &str| m.and_then(|m| m.get(k)).and_then(|x| x.as_str());
    let flag = |k: &str| {
        m.and_then(|m| m.get(k))
            .and_then(|x| x.as_bool())
            .unwrap_or(false)
    };
    serde_json::json!({
        // Teams' callingSupportService: IP audio off (`ipAudioMode`
        // Disabled) blocks audio and video over IP in meetings
        // (blockAVOverIPInMeetings: no Camera or Mic); IP video needs IP
        // audio and `ipVideoMode` not Disabled.
        "avOverIpBlocked": mode("ipAudioMode") == Some("Disabled"),
        "ipVideoBlocked": mode("ipAudioMode") == Some("Disabled") || mode("ipVideoMode") == Some("Disabled"),
        // Teams' isVideoAllowedByPolicy (meetingPolicy.allowIPVideo): off
        // disables the camera in every call, 1:1 ones too (TASK-0642).
        "videoAllowedByPolicy": flag("allowIPVideo"),
        // Teams' setScreenSharingMode: "EntireScreen", "SingleApplication"
        // (windows only) or "Disabled" (no screens or windows).
        "screenSharingMode": if m.is_some() {
            mode("screenSharingMode").unwrap_or("EntireScreen")
        } else {
            "Disabled"
        },
        // Teams' meetingPolicy.allowMeetingReactions: React in a call
        // without meeting details (an ad hoc group call).
        "allowMeetingReactions": flag("allowMeetingReactions"),
        // Teams' customVideoBackgroundsFilterByPolicy is the setting
        // meetingPolicy.videoFiltersMode (Teams 26334's policy-backed
        // settings; TASK-0721): NoFilters, BlurOnly,
        // BlurAndDefaultBackgrounds or AllFilters; null when the policy
        // has none.
        "videoFiltersMode": mode("videoFiltersMode"),
        // Teams' enableMandatoryBackgroundPolicy is the setting
        // teamsMeetingBrandingPolicy.requireBackgroundEffect (Teams 26334's
        // policy-backed settings; TASK-0934): with ECS
        // enableMandatoryBackground, None is Blur. Absent (no branding
        // policy, or a failed fetch): off.
        "requireBackgroundEffect": policies
            .pointer("/teamsMeetingBrandingPolicy/value/requireBackgroundEffect")
            .and_then(|x| x.as_bool())
            .unwrap_or(false),
    })
}

/// The middle tier's voice aggregates Teams' PSTN check reads
/// (tenantVoiceSettings, userResourcesSettings, policySettings).
async fn voice_aggregates(client: &TeamsClient) -> Result<serde_json::Value> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let resp = client
        .http()
        .post(format!("{mt}/beta/users/useraggregatesettings"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "tenantVoiceSettings": true, "userResourcesSettings": true, "policySettings": true,
        }))
        .send()
        .await
        .context("Voice aggregates request")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} reading voice aggregates", resp.status().as_u16());
    }
    resp.json().await.context("Voice aggregates reply")
}

/// [`calling_policy`] from the effective policies, the voice admin settings
/// (`voiceAdminSettings.value`) and the other voice aggregates
/// ([`voice_aggregates`]' reply).
pub fn calling_policy_of(
    policies: &serde_json::Value,
    voice_admin: &serde_json::Value,
    voice: &serde_json::Value,
) -> serde_json::Value {
    let v = policies
        .pointer("/teamsCallingPolicy/value")
        .cloned()
        .unwrap_or_default();
    let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
    let ev = voice_admin
        .get("isEvEnabled")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let allow_voicemail = v
        .get("allowVoicemail")
        .and_then(|x| x.as_str())
        .unwrap_or("UserOverride");
    // Teams' calculateIsPstnCallingAllowed: a cloud (isSfbCloud) Enterprise
    // Voice user, with Microsoft's calling (pstnType Online), its own
    // trunk (byot) or hybrid voice not turned off; and calling allowed at
    // all (recalculateIsCallingAllowed: allowPrivateCalling).
    let sfb_cloud = voice_admin
        .get("isSfbCloud")
        .or_else(|| voice.pointer("/userResourcesSettings/value/isSfbCloud"))
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let online = voice
        .pointer("/tenantVoiceSettings/value/pstnType")
        .and_then(|x| x.as_str())
        == Some("Online");
    let byot = voice
        .pointer("/policySettings/value/byot/isByotEnabled")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let hybrid_off = super::ecs::setting("calling", "disableCallingForHybridVoice")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let private_calling = b("allowPrivateCalling", false);
    let pstn = private_calling && sfb_cloud && ev && (online || !hybrid_off || byot);
    // Each forwarding target needs PSTN calling too (recalculateIs…Allowed).
    let voicemail = allow_voicemail != "AlwaysDisabled" && pstn;
    let to_user = b("allowCallForwardingToUser", false) && pstn;
    let to_phone = b("allowCallForwardingToPhone", false) && pstn;
    let groups = b("allowCallGroups", false) && pstn;
    let delegation = b("allowDelegation", false) && pstn;
    let mut out = serde_json::json!({
        "ev": ev,
        "pstn": pstn,
        "park": policies.pointer("/teamsCallParkPolicy/value/allowCallPark").and_then(|x| x.as_bool()) == Some(true),
        "forwarding": voicemail || to_user || to_phone || groups || delegation,
        "allowPrivateCalling": private_calling,
        "allowCallGroups": b("allowCallGroups", false),
        "allowDelegation": b("allowDelegation", false),
        "allowCallForwardingToUser": b("allowCallForwardingToUser", false),
        "allowCallForwardingToPhone": b("allowCallForwardingToPhone", false),
        "allowVoicemail": allow_voicemail,
    });
    // With the meeting policy's call gates.
    if let (Some(o), serde_json::Value::Object(g)) =
        (out.as_object_mut(), meeting_gates_of(policies))
    {
        o.extend(g);
    }
    out
}

/// Teams' ringtone settings body with `name` for calls of `kind` ("Regular"
/// for you, "CallGroup" forwarded, "Delegate" delegated), the others kept;
/// Ring (Default) isn't listed.
pub fn ringtone_body_for(current: &serde_json::Value, kind: &str, name: &str) -> serde_json::Value {
    let mut list: Vec<serde_json::Value> = current
        .pointer("/assignments/ringToneAssignments")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter(|a| a["type"].as_str() != Some(kind) && a["value"].as_str() != Some("Ring"))
        .cloned()
        .collect();
    if name != "Ring" {
        list.insert(
            0,
            serde_json::json!({ "type": kind, "value": name, "associatedEntityId": "" }),
        );
    }
    serde_json::json!({ "assignments": { "ringToneAssignments": list } })
}

/// Teams' ringtone settings body with `name` for your own calls ("Regular")
/// and the other call types' choices kept; Ring is left out.
pub fn ringtone_body(current: &serde_json::Value, name: &str) -> serde_json::Value {
    let mut list: Vec<serde_json::Value> = current
        .pointer("/assignments/ringToneAssignments")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter(|a| a["type"].as_str() != Some("Regular") && a["value"].as_str() != Some("Ring"))
        .cloned()
        .collect();
    if name != "Ring" {
        list.insert(
            0,
            serde_json::json!({ "type": "Regular", "value": name, "associatedEntityId": "" }),
        );
    }
    serde_json::json!({ "assignments": { "ringToneAssignments": list } })
}

/// Change one of the middle tier's settings: "allowAutoDnd",
/// "blockAnonymousCaller" or "enableSpeakerAttribution".
pub async fn set_middle_tier_setting(client: &TeamsClient, key: &str, on: bool) -> Result<()> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let http = client.http();
    let req = match key {
        "allowAutoDnd" => http
            .put(format!("{mt}/beta/usersettings/allowAutoDndSettings"))
            .json(&serde_json::json!({ "isEnabled": on })),
        "blockAnonymousCaller" => http
            .post(format!("{mt}/beta/usersettings/blockedCallers"))
            .json(&serde_json::json!({ "blockAnonymousCaller": on })),
        "useEndToEndEncryption" => http
            .put(format!("{mt}/{E2EE_SETTING_PATH}"))
            .json(&serde_json::json!({ "useEndToEndEncryption": on })),
        "enableSpeakerAttribution" => {
            let (t, o) = client
                .tenant_id()
                .zip(client.object_id())
                .context("No tenant or user id")?;
            http.put(format!(
                "{mt}/beta/users/updateUserTranscriptMeetingSettings/tenant/{t}/user/{o}"
            ))
            .json(&serde_json::json!({ "attributionSettings": { "enableSpeakerAttribution": on } }))
        }
        _ => anyhow::bail!("Not a setting: {key}"),
    };
    let resp = req
        .bearer_auth(token)
        .send()
        .await
        .context("Settings request")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} saving {key}", resp.status().as_u16());
    }
    Ok(())
}

/// Your out of office automatic replies, as Teams' Settings ▸ General ▸
/// Out of office reads them (`GET {mt}/beta/users/automaticRepliesSetting`):
/// {status: disabled | alwaysEnabled | scheduled, internalReplyMessage,
/// externalReplyMessage, externalAudience: none | contactsOnly | all,
/// scheduledStartDateTime, scheduledEndDateTime}.
pub async fn automatic_replies(client: &TeamsClient) -> Result<serde_json::Value> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let resp = client
        .http()
        .get(format!("{mt}/beta/users/automaticRepliesSetting"))
        .bearer_auth(token)
        .send()
        .await
        .context("Out of office request")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} reading out of office", resp.status().as_u16());
    }
    resp.json().await.context("Out of office reply")
}

/// Save them as Teams' Save does (captured on winpc 2026-11-10): `POST
/// {mt}/beta/users/updateAutomaticRepliesSetting` with all six fields.
pub async fn set_automatic_replies(
    client: &TeamsClient,
    setting: &serde_json::Value,
) -> Result<()> {
    let mt = client.middle_tier_url().context("No middle-tier address")?;
    let token = super::directory::middle_tier_token().await?;
    let body = automatic_replies_body(setting);
    let resp = client
        .http()
        .post(format!("{mt}/beta/users/updateAutomaticRepliesSetting"))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .context("Out of office save")?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} saving out of office", resp.status().as_u16());
    }
    Ok(())
}

/// Teams' save body, in its order, from what the page holds.
pub fn automatic_replies_body(v: &serde_json::Value) -> serde_json::Value {
    let s = |k: &str, d: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or(d).to_string();
    serde_json::json!({
        "status": s("status", "disabled"),
        "internalReplyMessage": s("internalReplyMessage", ""),
        "externalReplyMessage": s("externalReplyMessage", ""),
        "externalAudience": s("externalAudience", "all"),
        "scheduledStartDateTime": s("scheduledStartDateTime", ""),
        "scheduledEndDateTime": s("scheduledEndDateTime", ""),
    })
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn call_park_needs_the_policy_and_enterprise_voice() {
        let policy = |on: bool| serde_json::json!({ "teamsCallParkPolicy": { "value": { "allowCallPark": on, "parkTimeoutSeconds": 300 } } });
        let no_ev =
            serde_json::json!({ "voiceAdminSettings": { "value": { "accountType": "User" } } });
        let ev = serde_json::json!({ "voiceAdminSettings": { "value": { "isEvEnabled": true } } });
        assert!(!call_park_allowed(&policy(true), &no_ev));
        assert!(call_park_allowed(&policy(true), &ev));
        assert!(!call_park_allowed(&policy(false), &ev));
        assert!(!call_park_allowed(
            &serde_json::json!({ "teamsCallParkPolicy": { "value": {} } }),
            &ev
        ));
    }

    /// Each meeting-policy key the call gates on, left out of a policy the
    /// way Teams 26304 reads it (the middle tier leaves out switches turned
    /// off: OST-TEST-0642 temp with Video conferencing and Reactions off,
    /// 2026-12-11).
    #[test]
    fn meeting_policy_absent_keys_as_teams() {
        let admin = serde_json::json!({ "accountType": "User" });
        let voice = serde_json::json!({});
        // A policy that leaves out every key below.
        let p = calling_policy_of(
            &serde_json::json!({ "teamsMeetingPolicy": { "value": { "allowPowerPointSharing": true } } }),
            &admin,
            &voice,
        );
        // allowIPVideo: async-entry's policies mappings give
        // `isVideoAllowedByPolicy:{name:"meetingPolicy.allowIPVideo"}` no
        // defaultValue (PolicyProvider.mapPoliciesToSettings sets it
        // undefined); unified-bar's useNetworkRoamingPolicy passes
        // `allowIPVideo:D||Y` (D the setting, Y anonymous) and the camera's
        // disabled reason (`$5`) reads `!l` as
        // "calling_video_disabled_by_admin". Absent: off.
        assert_eq!(p["videoAllowedByPolicy"].as_bool(), Some(false));
        // allowMeetingReactions: `isMeetingReactionsAllowedByPolicy:{name:
        // "meetingPolicy.allowMeetingReactions"}`, no defaultValue;
        // useMeetingReactionsEnabled (module 104370) takes
        // `X!=null?!!re:$?!0:!!R` (R the setting) for a call without
        // meeting details. Absent: off.
        assert_eq!(p["allowMeetingReactions"].as_bool(), Some(false));
        // screenSharingMode: ScreenSharingService.setScreenSharingMode
        // (527114) reads MeetingPolicySettingsStore, whose _defaultValues
        // have `screenSharingMode:"EntireScreen"` merged under the policy;
        // isDesktopSharingAvailable is `screenSharingMode===xm`
        // ("EntireScreen") and isAppSharingAvailable `!==wF` ("Disabled").
        // Absent: EntireScreen, screens and windows.
        assert_eq!(p["screenSharingMode"].as_str(), Some("EntireScreen"));
        // ipAudioMode and ipVideoMode: recalculateIPAudioVideoModes reads
        // the same store, whose _defaultValues have both
        // "EnabledOutgoingIncoming". Absent: audio and video over IP on.
        assert_eq!(
            (
                p["avOverIpBlocked"].as_bool(),
                p["ipVideoBlocked"].as_bool()
            ),
            (Some(false), Some(false))
        );
        // No meeting policy at all (a first run whose fetch failed, nothing
        // saved): as an empty one, except that sharing fails closed until a
        // policy is known (Codex security review).
        assert_eq!(
            meeting_gates_of(&serde_json::json!({})),
            serde_json::json!({ "avOverIpBlocked": false, "ipVideoBlocked": false,
                "videoAllowedByPolicy": false, "screenSharingMode": "Disabled", "allowMeetingReactions": false,
                "videoFiltersMode": null, "requireBackgroundEffect": false })
        );
        assert_eq!(
            meeting_gates_of(&serde_json::json!({ "teamsMeetingPolicy": { "value": {} } }))["screenSharingMode"],
            "EntireScreen"
        );
        // The video filters mode, as the policy has it (TASK-0721).
        assert_eq!(
            meeting_gates_of(
                &serde_json::json!({ "teamsMeetingPolicy": { "value": { "videoFiltersMode": "BlurOnly" } } })
            )["videoFiltersMode"],
            "BlurOnly"
        );
        // The branding policy's required background effect (TASK-0934):
        // on, off, and absent (no branding policy at all).
        let blur = |p: serde_json::Value| meeting_gates_of(&p)["requireBackgroundEffect"].as_bool();
        assert_eq!(
            blur(
                serde_json::json!({ "teamsMeetingBrandingPolicy": { "value": { "requireBackgroundEffect": true } } })
            ),
            Some(true)
        );
        assert_eq!(
            blur(
                serde_json::json!({ "teamsMeetingBrandingPolicy": { "value": { "requireBackgroundEffect": false } } })
            ),
            Some(false)
        );
        assert_eq!(
            blur(serde_json::json!({ "teamsMeetingPolicy": { "value": {} } })),
            Some(false)
        );
    }

    /// The meeting policy's three states: fetched (used, and saved), a
    /// failed fetch with one saved (the saved one), and a failed fetch with
    /// nothing saved (none: Teams' fallback, meeting_policy_absent_keys_as_teams).
    #[test]
    fn the_last_meeting_policy_stands_in_when_its_fetch_fails() {
        let dir = std::env::temp_dir().join(format!("ost-mpol-test-{}", uuid::Uuid::new_v4()));
        let file = dir.join(meeting_policy_cache_name(Some("t3")));
        assert_eq!(meeting_policy_cache_name(None), "meeting-policy.json");
        let policy = |video: bool, share: &str| {
            serde_json::json!({ "teamsMeetingPolicy": { "value": {
                "allowIPVideo": video, "screenSharingMode": share, "allowMeetingReactions": true } } })
        };
        let gates = |p: &serde_json::Value| {
            let g = meeting_gates_of(p);
            (
                g["videoAllowedByPolicy"].as_bool(),
                g["screenSharingMode"].as_str().map(str::to_string),
                g["allowMeetingReactions"].as_bool(),
            )
        };
        let fallback = (Some(false), Some("Disabled".to_string()), Some(false));
        // No cache, the fetch failed: no meeting policy, the fail-closed
        // fallback (no video, no sharing, no reactions).
        let p = with_cached_meeting_policy(None, &file, "a");
        assert!(p.get("teamsMeetingPolicy").is_none());
        assert_eq!(gates(&p), fallback);
        assert!(!file.exists());
        // Fetched: used and saved (owner-only).
        let p = with_cached_meeting_policy(Some(policy(true, "SingleApplication")), &file, "a");
        assert_eq!(
            gates(&p),
            (Some(true), Some("SingleApplication".into()), Some(true))
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        // The fetch failed, or came back without a meeting policy: the
        // saved one, with the rest of the reply kept.
        assert_eq!(
            gates(&with_cached_meeting_policy(None, &file, "a")),
            (Some(true), Some("SingleApplication".into()), Some(true))
        );
        let other =
            serde_json::json!({ "teamsCallParkPolicy": { "value": { "allowCallPark": true } } });
        let p = with_cached_meeting_policy(Some(other), &file, "a");
        assert_eq!(
            p.pointer("/teamsCallParkPolicy/value/allowCallPark"),
            Some(&serde_json::json!(true))
        );
        assert_eq!(gates(&p).1.as_deref(), Some("SingleApplication"));
        // The next fetch refreshes it.
        with_cached_meeting_policy(Some(policy(false, "Disabled")), &file, "a");
        assert_eq!(
            gates(&with_cached_meeting_policy(None, &file, "a")),
            (Some(false), Some("Disabled".into()), Some(true))
        );
        // Another account signed in to the same profile never gets it,
        // nor does an unknown one.
        assert_eq!(
            gates(&with_cached_meeting_policy(None, &file, "b")),
            fallback
        );
        assert_eq!(
            gates(&with_cached_meeting_policy(None, &file, "")),
            fallback
        );
        // A saved file that isn't a policy is ignored.
        std::fs::write(&file, b"[]").unwrap();
        assert_eq!(
            gates(&with_cached_meeting_policy(None, &file, "a")),
            fallback
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn calls_app_controls_follow_teams_policy_checks() {
        // ost-test1 on 2026-11-27: a Teams Phone (trial) user in a tenant
        // with its own trunk, calling and call park allowed.
        let policies = serde_json::json!({
            "teamsCallingPolicy": { "value": { "allowPrivateCalling": true, "allowCallForwardingToUser": true, "allowCallForwardingToPhone": true, "allowVoicemail": "UserOverride" } },
            "teamsCallParkPolicy": { "value": { "allowCallPark": true } },
        });
        let admin =
            serde_json::json!({ "accountType": "User", "isEvEnabled": true, "isSfbCloud": true });
        let voice = serde_json::json!({
            "policySettings": { "value": { "byot": { "isByotEnabled": true } } },
            "tenantVoiceSettings": { "value": { "pstnType": "OnPrem" } },
        });
        let p = calling_policy_of(&policies, &admin, &voice);
        assert_eq!(
            (
                p["ev"].as_bool(),
                p["pstn"].as_bool(),
                p["park"].as_bool(),
                p["forwarding"].as_bool()
            ),
            (Some(true), Some(true), Some(true), Some(true))
        );
        // No Teams Phone licence: no dial pad, and nothing to forward to.
        let no_ev = serde_json::json!({ "isEvEnabled": false, "isSfbCloud": true });
        let p = calling_policy_of(&policies, &no_ev, &voice);
        assert_eq!(
            (p["pstn"].as_bool(), p["forwarding"].as_bool()),
            (Some(false), Some(false))
        );
        // No meeting policy: audio and video over IP allowed.
        assert_eq!(
            (
                p["avOverIpBlocked"].as_bool(),
                p["ipVideoBlocked"].as_bool()
            ),
            (Some(false), Some(false))
        );
        // Teams' blockAVOverIPInMeetings: IP audio off blocks both; IP
        // video off only video.
        let audio_off = serde_json::json!({ "teamsMeetingPolicy": { "value": { "ipAudioMode": "Disabled", "ipVideoMode": "EnabledOutgoingIncoming" } } });
        let p = calling_policy_of(&audio_off, &admin, &voice);
        assert_eq!(
            (
                p["avOverIpBlocked"].as_bool(),
                p["ipVideoBlocked"].as_bool()
            ),
            (Some(true), Some(true))
        );
        // No meeting policy: the fail-closed fallback (video, sharing and
        // reactions off; meeting_policy_absent_keys_as_teams).
        let p = calling_policy_of(&policies, &admin, &voice);
        assert_eq!(
            (
                p["videoAllowedByPolicy"].as_bool(),
                p["screenSharingMode"].as_str(),
                p["allowMeetingReactions"].as_bool()
            ),
            (Some(false), Some("Disabled"), Some(false))
        );
        // The policy's allowIPVideo, screenSharingMode and
        // allowMeetingReactions (Teams' meetingPolicy.*), when it says.
        let gated = serde_json::json!({ "teamsMeetingPolicy": { "value": {
            "allowIPVideo": false, "screenSharingMode": "SingleApplication", "allowMeetingReactions": false } } });
        let p = calling_policy_of(&gated, &admin, &voice);
        assert_eq!(
            (
                p["videoAllowedByPolicy"].as_bool(),
                p["screenSharingMode"].as_str(),
                p["allowMeetingReactions"].as_bool()
            ),
            (Some(false), Some("SingleApplication"), Some(false))
        );
        let video_off = serde_json::json!({ "teamsMeetingPolicy": { "value": { "ipAudioMode": "EnabledOutgoingIncoming", "ipVideoMode": "Disabled" } } });
        let p = calling_policy_of(&video_off, &admin, &voice);
        assert_eq!(
            (
                p["avOverIpBlocked"].as_bool(),
                p["ipVideoBlocked"].as_bool()
            ),
            (Some(false), Some(true))
        );
        // Calling turned off by policy turns PSTN calling off too.
        let off = serde_json::json!({ "teamsCallingPolicy": { "value": { "allowPrivateCalling": false } } });
        assert_eq!(
            calling_policy_of(&off, &admin, &voice)["pstn"].as_bool(),
            Some(false)
        );
        // Not a cloud user (isSfbCloud from userResourcesSettings when the
        // voice admin settings leave it out).
        let admin2 = serde_json::json!({ "isEvEnabled": true });
        let onprem =
            serde_json::json!({ "userResourcesSettings": { "value": { "isSfbCloud": false } } });
        assert_eq!(
            calling_policy_of(&policies, &admin2, &onprem)["pstn"].as_bool(),
            Some(false)
        );
        // No park policy read: Teams' default (off).
        assert_eq!(
            calling_policy_of(&serde_json::json!({}), &admin, &voice)["park"].as_bool(),
            Some(false)
        );
    }

    #[test]
    fn e2ee_calls_follow_the_encryption_policy() {
        let p = |t: &str| serde_json::json!({ "teamsEnhancedEncryptionPolicy": { "value": { "callingEndtoEndEncryptionEnabledType": t } } });
        assert!(!e2ee_calls_allowed(&p("Disabled")));
        assert!(e2ee_calls_allowed(&p("DisabledUserOverride")));
        // No policy read: Teams' default (Disabled).
        assert!(!e2ee_calls_allowed(&serde_json::json!({})));
    }

    #[test]
    fn call_redirection_bodies_are_teams() {
        // As Teams sent them on winpc (2026-11-10).
        assert_eq!(
            call_redirection_body(true, true, 20),
            serde_json::from_str::<serde_json::Value>(r#"{"callForwardingSettings":{"delaySeconds":0,"forwardingType":"Immediate","isEnabled":true,"target":null,"targetType":"Voicemail"},"callGroupDetails":{"callOrder":"simultaneous","delaySeconds":0,"targets":[]},"favoriteTargets":{"targets":[]},"unansweredCallSettings":{"delaySeconds":20,"isEnabled":false,"safeForward":false,"target":null,"targetType":"Voicemail"}}"#).unwrap()
        );
        let off = call_redirection_body(false, true, 5);
        assert_eq!(
            off["callForwardingSettings"]["forwardingType"],
            "Simultaneous"
        );
        assert_eq!(off["unansweredCallSettings"]["isEnabled"], true);
        assert_eq!(off["unansweredCallSettings"]["delaySeconds"], 5);
    }

    #[test]
    fn ringtone_bodies_are_teams() {
        // Teams' body for Bop (captured 2026-11-15); other call types kept,
        // Ring (the default) left out.
        let current = serde_json::json!({ "assignments": { "ringToneAssignments": [
            { "type": "Regular", "value": "Bubbles", "associatedEntityId": "" },
            { "type": "CallQueue", "value": "Plink", "associatedEntityId": "" } ] } });
        let b = ringtone_body(&current, "Bop");
        assert_eq!(
            b["assignments"]["ringToneAssignments"][0],
            serde_json::json!({ "type": "Regular", "value": "Bop", "associatedEntityId": "" })
        );
        assert_eq!(
            b["assignments"]["ringToneAssignments"][1]["type"],
            "CallQueue"
        );
        let ring = ringtone_body(&serde_json::Value::Null, "Ring");
        assert_eq!(
            ring,
            serde_json::json!({ "assignments": { "ringToneAssignments": [] } })
        );
    }

    #[test]
    fn out_of_office_bodies_are_teams() {
        // As Teams saved "OST test 82" (2026-11-10).
        let b = automatic_replies_body(&serde_json::json!({
            "status": "scheduled", "internalReplyMessage": "OST test 82 out of office",
            "scheduledStartDateTime": "2026-11-10T08:00:00.000Z", "scheduledEndDateTime": "2026-11-11T08:00:00.000Z",
        }));
        assert_eq!(
            b,
            serde_json::from_str::<serde_json::Value>(r#"{"externalAudience":"all","externalReplyMessage":"","internalReplyMessage":"OST test 82 out of office","scheduledEndDateTime":"2026-11-11T08:00:00.000Z","scheduledStartDateTime":"2026-11-10T08:00:00.000Z","status":"scheduled"}"#).unwrap()
        );
    }

    #[test]
    fn json_properties_are_parsed_and_plain_ones_kept() {
        // As ost-test1's properties read on 2026-11-10.
        let raw = serde_json::json!({
            "messageDensity": "COMFY",
            "readReceiptsEnabled": "true",
            "simpleCollabUserSettings": "{\"hasUserEnabledShowTimeStamps\":false}",
            "userPersonalSettings": "{\"chatSettings\":{\"mruChatHeaderCallOption\":\"VOICE_CALL\"}}",
            "favorites": "{\"48:notes\":1}",
            // Teams' Enter setting, as Teams web PUT it (2026-12-09).
            "composeUserSettings": "{\"enterKeyBehavior\":\"CreateNewLine\"}",
        });
        let p = parsed_properties(&raw);
        assert_eq!(
            p["composeUserSettings"]["enterKeyBehavior"],
            "CreateNewLine"
        );
        assert_eq!(p["messageDensity"], "COMFY");
        assert_eq!(
            p["simpleCollabUserSettings"]["hasUserEnabledShowTimeStamps"],
            false
        );
        assert_eq!(
            p["userPersonalSettings"]["chatSettings"]["mruChatHeaderCallOption"],
            "VOICE_CALL"
        );
        // Not a settings object: left as the string.
        assert!(p["favorites"].is_string());
    }

    #[test]
    fn the_call_choice_merges_into_the_other_settings() {
        // As ost-test1's settings were before any call.
        let before = serde_json::json!({"messagingSettings": {"hasUserSeenFollowUnfollowPostReplyChannel": true}});
        assert!(!header_call_is_video(&before));
        let after = merged(before, &header_call_patch(true));
        assert!(header_call_is_video(&after));
        assert_eq!(
            after["messagingSettings"]["hasUserSeenFollowUnfollowPostReplyChannel"],
            true
        );
        let back = merged(after, &header_call_patch(false));
        assert_eq!(
            back["chatSettings"]["mruChatHeaderCallOption"],
            "VOICE_CALL"
        );
        assert_eq!(back.as_object().unwrap().len(), 2);
    }

    #[test]
    fn accessibility_settings_over_teams_defaults() {
        // As ost-test1's property was after toggling Filter profane words.
        let props = serde_json::json!({"callAccessibilitySettings": "{\"accessibilityModeEnabled\":false,\"startCaptionsAutomatically\":false,\"profanityFilterEnabled\":true,\"signLanguageModeSelection\":\"SIGNER\",\"__typename\":\"CallAccessibilitySettings\"}"});
        let s = call_accessibility_from_properties(&props);
        assert_eq!(s["profanityFilterEnabled"], true);
        assert_eq!(s["showSignerIdentificationToOthers"], true);
        assert_eq!(s["selectedInterpreters"], serde_json::json!([]));
        let none = call_accessibility_from_properties(&serde_json::json!({}));
        assert_eq!(none, call_accessibility_defaults());
    }
}

#[cfg(test)]
#[path = "preferences_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "preferences_more_tests.rs"]
mod more_tests;
