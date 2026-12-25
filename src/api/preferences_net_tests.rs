// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Settings requests (user properties and the middle tier's settings)
//! against the local test server.

use super::*;
use crate::test_support::{ME_OID, MockServer, Reply, TENANT};
use serde_json::json;

const PROPS: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/properties";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";

/// Azure AD's answer when the middle-tier token is minted (it's kept
/// across tests, so the tests only check that a bearer token went).
fn mint(server: &MockServer) {
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({ "access_token": "test-mt", "token_type": "Bearer", "expires_in": 3600 }),
    );
}

fn bearer(req: &crate::test_support::Request) {
    let a = req.header("authorization").unwrap_or_default();
    assert!(a.starts_with("Bearer ") && a.len() > 7, "{a}");
}

fn puts(server: &MockServer) -> Vec<crate::test_support::Request> {
    server
        .requests_to(PROPS)
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect()
}

#[tokio::test]
async fn personal_settings_are_read_and_merged_on_save() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        PROPS,
        200,
        json!({ "userPersonalSettings": "{\"chatSettings\":{\"mruChatHeaderCallOption\":\"VIDEO_CALL\",\"other\":1},\"keep\":true}" }),
    );
    server.json("PUT", PROPS, 200, json!({}));
    let s = personal_settings(&client).await.unwrap();
    assert!(header_call_is_video(&s));
    update_personal_settings(&client, &header_call_patch(false))
        .await
        .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].query("name").as_deref(),
        Some("userPersonalSettings")
    );
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    let saved: serde_json::Value =
        serde_json::from_str(sent[0].json()["userPersonalSettings"].as_str().unwrap()).unwrap();
    assert_eq!(
        saved,
        json!({ "chatSettings": { "mruChatHeaderCallOption": "VOICE_CALL", "other": 1 }, "keep": true })
    );

    // None saved, or not JSON: {}.
    server.json(
        "GET",
        PROPS,
        200,
        json!({ "userPersonalSettings": "{oops" }),
    );
    assert_eq!(personal_settings(&client).await.unwrap(), json!({}));
    server.json("GET", PROPS, 200, json!({}));
    assert_eq!(personal_settings(&client).await.unwrap(), json!({}));
    // A failed read stops the save.
    server.json("GET", PROPS, 500, json!({}));
    assert!(update_personal_settings(&client, &json!({})).await.is_err());
    assert_eq!(puts(&server).len(), 1);
}

#[tokio::test]
async fn call_accessibility_takes_teams_defaults_and_saves_the_whole_object() {
    let server = MockServer::start();
    let client = server.sign_in();
    // A new account has no properties at all.
    server.json(
        "GET",
        PROPS,
        404,
        json!({ "errorCode": 404, "message": "UserProperties not found" }),
    );
    assert_eq!(
        call_accessibility_settings(&client).await.unwrap(),
        call_accessibility_defaults()
    );
    server.json(
        "GET",
        PROPS,
        200,
        json!({ "callAccessibilitySettings": "{\"profanityFilterEnabled\":true}" }),
    );
    server.json("PUT", PROPS, 200, json!({}));
    let all =
        update_call_accessibility_settings(&client, &json!({ "startCaptionsAutomatically": true }))
            .await
            .unwrap();
    assert_eq!(all["startCaptionsAutomatically"], true);
    assert_eq!(all["profanityFilterEnabled"], true);
    assert_eq!(all["__typename"], "CallAccessibilitySettings");
    let sent = puts(&server);
    assert_eq!(
        sent[0].query("name").as_deref(),
        Some("callAccessibilitySettings")
    );
    let saved: serde_json::Value = serde_json::from_str(
        sent[0].json()["callAccessibilitySettings"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(saved, all);
    assert_eq!(saved["signLanguageModeSelection"], "SIGNER");

    // Other errors are errors.
    server.json("GET", PROPS, 503, json!({ "message": "busy" }));
    assert!(call_accessibility_settings(&client).await.is_err());
}

#[tokio::test]
async fn all_properties_and_set_property() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        PROPS,
        200,
        json!({
            "messageDensity": "COMFY",
            "keyboardShortcutsSettings": "{\"shortcutProfile\":\"Teams\"}",
            "placesSettings": "[1,2]",
        }),
    );
    server.json("PUT", PROPS, 200, json!({}));
    let all = all_properties(&client).await.unwrap();
    assert_eq!(all["messageDensity"], "COMFY");
    assert_eq!(all["keyboardShortcutsSettings"]["shortcutProfile"], "Teams");

    // A JSON property: the patch merged into what's saved.
    let v = set_property(
        &client,
        "keyboardShortcutsSettings",
        &json!({ "customShortcuts": { "a": "b" } }),
    )
    .await
    .unwrap();
    assert_eq!(
        v,
        json!({ "shortcutProfile": "Teams", "customShortcuts": { "a": "b" } })
    );
    // One saved as something other than an object starts again.
    let v = set_property(&client, "placesSettings", &json!({ "x": 1 }))
        .await
        .unwrap();
    assert_eq!(v, json!({ "x": 1 }));
    // A plain property: the string, or the value's text.
    assert_eq!(
        set_property(&client, "messageDensity", &json!("COMPACT"))
            .await
            .unwrap(),
        "COMPACT"
    );
    assert_eq!(
        set_property(&client, "readReceiptsEnabled", &json!(false))
            .await
            .unwrap(),
        "false"
    );
    // Call accessibility goes the whole-object way.
    let v = set_property(
        &client,
        "callAccessibilitySettings",
        &json!({ "hideCallMonitorOnMinimize": true }),
    )
    .await
    .unwrap();
    assert_eq!(v["__typename"], "CallAccessibilitySettings");

    let sent = puts(&server);
    let names: Vec<String> = sent.iter().map(|r| r.query("name").unwrap()).collect();
    assert_eq!(
        names,
        [
            "keyboardShortcutsSettings",
            "placesSettings",
            "messageDensity",
            "readReceiptsEnabled",
            "callAccessibilitySettings"
        ]
    );
    assert_eq!(
        sent[0].json()["keyboardShortcutsSettings"],
        json!({ "shortcutProfile": "Teams", "customShortcuts": { "a": "b" } }).to_string()
    );
    assert_eq!(sent[2].json(), json!({ "messageDensity": "COMPACT" }));
    assert_eq!(sent[3].json(), json!({ "readReceiptsEnabled": "false" }));

    // Not a setting: nothing is sent.
    let before = server.requests().len();
    assert!(set_property(&client, "evil", &json!("x")).await.is_err());
    assert_eq!(server.requests().len(), before);

    // No properties yet: {} (and a JSON property starts from {}).
    server.json(
        "GET",
        PROPS,
        404,
        json!({ "message": "UserProperties not found" }),
    );
    assert_eq!(all_properties(&client).await.unwrap(), json!({}));
    assert_eq!(
        set_property(&client, "userGraphSettings", &json!({ "a": 1 }))
            .await
            .unwrap(),
        json!({ "a": 1 })
    );
    server.json("GET", PROPS, 500, json!({}));
    assert!(all_properties(&client).await.is_err());
    server.json("GET", PROPS, 200, json!({}));
    server.json("PUT", PROPS, 403, json!({}));
    assert!(
        set_property(&client, "enablePushToTalk", &json!("true"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn middle_tier_settings_are_read_together() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json(
        "GET",
        &format!("{MT}/beta/usersettings/blockedCallers"),
        200,
        json!({ "blockAnonymousCaller": true }),
    );
    server.json(
        "GET",
        &format!("{MT}/beta/users/getUserTranscriptMeetingSettings/tenant/{TENANT}/user/{ME_OID}"),
        200,
        json!({ "attributionSettings": { "enableSpeakerAttribution": false } }),
    );
    server.json(
        "GET",
        &format!("{MT}/{E2EE_SETTING_PATH}"),
        200,
        json!(true),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/effectivePolicies"),
        200,
        json!({ "teamsEnhancedEncryptionPolicy": { "value": { "callingEndtoEndEncryptionEnabledType": "DisabledUserOverride" } } }),
    );
    let v = middle_tier_settings(&client).await.unwrap();
    assert_eq!(
        v,
        json!({
            "blockAnonymousCaller": true,
            "enableSpeakerAttribution": false,
            "useEndToEndEncryption": true,
            "e2eeAllowedByAdmin": true,
        })
    );
    let pol = server.requests_to(&format!("{MT}/beta/users/effectivePolicies"));
    assert_eq!(pol[0].json(), json!(["teamsEnhancedEncryptionPolicy"]));
    bearer(&pol[0]);
    bearer(&server.requests_to(&format!("{MT}/beta/usersettings/blockedCallers"))[0]);

    // Nothing answers: Teams' defaults.
    server.json("GET", MT, 500, json!({}));
    server.json("POST", MT, 500, json!({}));
    assert_eq!(
        middle_tier_settings(&client).await.unwrap(),
        json!({
            "blockAnonymousCaller": false,
            "enableSpeakerAttribution": true,
            "useEndToEndEncryption": false,
            "e2eeAllowedByAdmin": false,
        })
    );
}

#[tokio::test]
async fn call_park_and_e2ee_reads() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json(
        "POST",
        &format!("{MT}/beta/users/effectivePolicies"),
        200,
        json!({ "teamsCallParkPolicy": { "value": { "allowCallPark": true } } }),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/useraggregatesettings"),
        200,
        json!({ "voiceAdminSettings": { "value": { "isEvEnabled": true } } }),
    );
    assert!(call_park_available(&client).await.unwrap());
    let agg = server.requests_to(&format!("{MT}/beta/users/useraggregatesettings"));
    assert_eq!(agg[0].json(), json!({ "voiceAdminSettings": true }));
    server.json(
        "POST",
        &format!("{MT}/beta/users/useraggregatesettings"),
        502,
        json!({}),
    );
    let err = call_park_available(&client).await.unwrap_err();
    assert!(format!("{err}").contains("502"), "{err}");
    server.json(
        "POST",
        &format!("{MT}/beta/users/effectivePolicies"),
        403,
        json!({ "error": "no" }),
    );
    let err = call_park_available(&client).await.unwrap_err();
    assert!(format!("{err}").contains("effective policies"), "{err}");

    server.sequence(
        "GET",
        &format!("{MT}/{E2EE_SETTING_PATH}"),
        vec![
            Reply::json(200, json!(true)),
            Reply::json(200, json!({ "unexpected": 1 })),
            Reply::status(401),
        ],
    );
    assert!(e2ee_calls_enabled(&client).await.unwrap());
    assert!(!e2ee_calls_enabled(&client).await.unwrap());
    assert!(e2ee_calls_enabled(&client).await.is_err());
}

#[tokio::test]
async fn voice_settings_and_admin_settings() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let me = format!("8:orgid:{ME_OID}");
    server.json(
        "GET",
        &format!("{MT}/beta/usersettings/{me}/voicesettings"),
        200,
        json!({ "callRedirectionSettings": { "unansweredCallSettings": { "delaySeconds": 20 } } }),
    );
    let v = voice_settings(&client).await.unwrap();
    assert_eq!(
        v["callRedirectionSettings"]["unansweredCallSettings"]["delaySeconds"],
        20
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/useraggregatesettings"),
        200,
        json!({ "voiceAdminSettings": { "value": {
            "isEvEnabled": true,
            "ringtoneSettings": { "assignments": { "ringToneAssignments": [{ "type": "Regular", "value": "Bounce" }] } },
            "electedSettings": { "vmCallAnswerRule": "RegularVoicemail" }
        } } }),
    );
    let admin = voice_admin_settings(&client).await.unwrap();
    assert_eq!(admin["isEvEnabled"], true);
    assert_eq!(
        voicemail_settings_of(&admin)["vmCallAnswerRule"],
        "RegularVoicemail"
    );
    let ring = ringtone_settings(&client).await.unwrap();
    assert_eq!(
        ring["assignments"]["ringToneAssignments"][0]["value"],
        "Bounce"
    );

    server.json(
        "GET",
        &format!("{MT}/beta/usersettings/{me}/voicesettings"),
        404,
        json!({}),
    );
    let err = voice_settings(&client).await.unwrap_err();
    assert!(format!("{err}").contains("404"), "{err}");
    server.json(
        "POST",
        &format!("{MT}/beta/users/useraggregatesettings"),
        500,
        json!({}),
    );
    assert!(voice_admin_settings(&client).await.is_err());
    assert!(ringtone_settings(&client).await.is_err());
}

#[tokio::test]
async fn phone_numbers_come_from_the_aggregated_settings() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json(
        "POST",
        &format!("{MT}/beta/users/useraggregatesettings"),
        200,
        json!({ "teamsUserPhoneNumbers": { "value": { "phoneNumbers": [
            { "telephoneNumber": "+14255550100", "assignmentCategory": "Primary" },
            { "telephoneNumber": "+14255550101", "assignmentCategory": "Alternate" }
        ] } } }),
    );
    let n = user_phone_numbers(&client).await.unwrap();
    let sent = &server.requests_to(&format!("{MT}/beta/users/useraggregatesettings"))[0];
    assert_eq!(sent.json(), json!({ "teamsUserPhoneNumbers": true }));
    let lines = crate::calling::phone_lines::lines(&n);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].telephone_number, "+14255550100");
}

#[tokio::test]
async fn calls_settings_are_saved_as_teams_saves_them() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let me = format!("8:orgid:{ME_OID}");
    let base = format!("{MT}/beta/usersettings/{me}/");
    server.json("POST", &base, 200, json!({}));
    set_voice_setting(
        &client,
        "redirection",
        &call_redirection_body(false, true, 20),
    )
    .await
    .unwrap();
    set_voice_setting(
        &client,
        "voicemail",
        &json!({ "vmCallAnswerRule": "PromptOnly", "blockOutgoingCallerId": true }),
    )
    .await
    .unwrap();
    let ring = ringtone_body(&json!({}), "Bounce");
    set_voice_setting(&client, "ringtone", &ring).await.unwrap();
    let sent = server.requests_to(&base);
    let paths: Vec<String> = sent.iter().map(|r| r.path()).collect();
    assert_eq!(
        paths,
        [
            format!("/api/mt/amer/beta/usersettings/{me}/callredirectionsettings"),
            format!("/api/mt/amer/beta/usersettings/{me}/voicemailsettings"),
            format!("/api/mt/amer/beta/usersettings/{me}/ringtonesettings"),
        ]
    );
    assert_eq!(sent[0].json(), call_redirection_body(false, true, 20));
    let vm = sent[1].json();
    assert_eq!(vm["vmCallAnswerRule"], "PromptOnly");
    assert!(vm["vmEnabled"].is_null());
    // Only the fields Teams' input takes.
    assert!(vm.get("blockOutgoingCallerId").is_none());
    assert_eq!(vm.as_object().unwrap().len(), 9);
    assert_eq!(sent[2].json(), ring);
    bearer(&sent[0]);

    let before = server.requests().len();
    assert!(
        set_voice_setting(&client, "nope", &json!({}))
            .await
            .is_err()
    );
    assert_eq!(server.requests().len(), before);
    server.json("POST", &base, 400, json!({}));
    let err = set_voice_setting(&client, "ringtone", &ring)
        .await
        .unwrap_err();
    assert!(format!("{err}").contains("400 saving ringtone"), "{err}");
}

#[tokio::test]
async fn calling_policy_combines_the_policies_and_voice_aggregates() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json(
        "POST",
        &format!("{MT}/beta/users/effectivePolicies"),
        200,
        json!({
            "teamsCallingPolicy": { "value": { "allowPrivateCalling": true, "allowCallForwardingToUser": true, "allowVoicemail": "AlwaysEnabled" } },
            "teamsCallParkPolicy": { "value": { "allowCallPark": true } },
        }),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/useraggregatesettings"),
        200,
        json!({
            "tenantVoiceSettings": { "value": { "pstnType": "Online" } },
            "userResourcesSettings": { "value": { "isSfbCloud": true } },
        }),
    );
    let cache = std::env::temp_dir().join(format!("ost-mpol-net-{}", uuid::Uuid::new_v4()));
    let p = calling_policy(&client, &json!({ "isEvEnabled": true }), &cache).await;
    assert_eq!(p["pstn"], true);
    assert_eq!(p["park"], true);
    assert_eq!(p["forwarding"], true);
    assert_eq!(p["allowCallForwardingToUser"], true);
    assert_eq!(p["allowVoicemail"], "AlwaysEnabled");
    let sent = server.requests_to(&format!("{MT}/beta/users/effectivePolicies"));
    assert_eq!(
        sent[0].json(),
        json!([
            "teamsCallingPolicy",
            "teamsCallParkPolicy",
            "teamsMeetingPolicy",
            "teamsMeetingBrandingPolicy"
        ])
    );
    let agg = server.requests_to(&format!("{MT}/beta/users/useraggregatesettings"));
    assert_eq!(
        agg[0].json(),
        json!({ "tenantVoiceSettings": true, "userResourcesSettings": true, "policySettings": true })
    );

    // Both fail: nothing allowed.
    server.json("POST", MT, 500, json!({}));
    let p = calling_policy(&client, &json!({}), &cache).await;
    assert_eq!(p["pstn"], false);
    assert_eq!(p["park"], false);
    assert_eq!(p["forwarding"], false);
    let _ = std::fs::remove_dir_all(&cache);
}

#[tokio::test]
async fn middle_tier_switches_are_saved_where_teams_saves_them() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json("PUT", MT, 200, json!({}));
    server.json("POST", &format!("{MT}/beta/usersettings/"), 200, json!({}));
    set_middle_tier_setting(&client, "allowAutoDnd", false)
        .await
        .unwrap();
    set_middle_tier_setting(&client, "blockAnonymousCaller", true)
        .await
        .unwrap();
    set_middle_tier_setting(&client, "useEndToEndEncryption", true)
        .await
        .unwrap();
    set_middle_tier_setting(&client, "enableSpeakerAttribution", false)
        .await
        .unwrap();
    let sent: Vec<_> = server
        .requests_to(MT)
        .into_iter()
        .filter(|r| r.method != "POST" || !r.url.contains("effectivePolicies"))
        .collect();
    let got: Vec<(String, String, serde_json::Value)> = sent
        .iter()
        .map(|r| (r.method.clone(), r.path(), r.json()))
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "PUT".into(),
                "/api/mt/amer/beta/usersettings/allowAutoDndSettings".into(),
                json!({ "isEnabled": false })
            ),
            (
                "POST".into(),
                "/api/mt/amer/beta/usersettings/blockedCallers".into(),
                json!({ "blockAnonymousCaller": true })
            ),
            (
                "PUT".into(),
                format!("/api/mt/amer/{E2EE_SETTING_PATH}"),
                json!({ "useEndToEndEncryption": true })
            ),
            (
                "PUT".into(),
                format!(
                    "/api/mt/amer/beta/users/updateUserTranscriptMeetingSettings/tenant/{TENANT}/user/{ME_OID}"
                ),
                json!({ "attributionSettings": { "enableSpeakerAttribution": false } })
            ),
        ]
    );
    bearer(&sent[0]);

    let before = server.requests().len();
    assert!(
        set_middle_tier_setting(&client, "somethingElse", true)
            .await
            .is_err()
    );
    assert_eq!(server.requests().len(), before);
    server.json("PUT", MT, 403, json!({}));
    let err = set_middle_tier_setting(&client, "allowAutoDnd", true)
        .await
        .unwrap_err();
    assert!(
        format!("{err}").contains("403 saving allowAutoDnd"),
        "{err}"
    );
}

#[tokio::test]
async fn out_of_office_is_read_and_saved() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json(
        "GET",
        &format!("{MT}/beta/users/automaticRepliesSetting"),
        200,
        json!({ "status": "scheduled", "internalReplyMessage": "Away" }),
    );
    let v = automatic_replies(&client).await.unwrap();
    assert_eq!(v["status"], "scheduled");
    server.json(
        "POST",
        &format!("{MT}/beta/users/updateAutomaticRepliesSetting"),
        200,
        json!({}),
    );
    set_automatic_replies(
        &client,
        &json!({ "status": "alwaysEnabled", "internalReplyMessage": "Out" }),
    )
    .await
    .unwrap();
    let sent = server.requests_to(&format!("{MT}/beta/users/updateAutomaticRepliesSetting"));
    assert_eq!(
        sent[0].json(),
        json!({
            "status": "alwaysEnabled",
            "internalReplyMessage": "Out",
            "externalReplyMessage": "",
            "externalAudience": "all",
            "scheduledStartDateTime": "",
            "scheduledEndDateTime": "",
        })
    );
    bearer(&sent[0]);

    server.json(
        "GET",
        &format!("{MT}/beta/users/automaticRepliesSetting"),
        500,
        json!({}),
    );
    assert!(automatic_replies(&client).await.is_err());
    server.json(
        "POST",
        &format!("{MT}/beta/users/updateAutomaticRepliesSetting"),
        400,
        json!({}),
    );
    let err = set_automatic_replies(&client, &json!({}))
        .await
        .unwrap_err();
    assert!(
        format!("{err}").contains("400 saving out of office"),
        "{err}"
    );
}

#[tokio::test]
async fn no_middle_tier_address_is_an_error() {
    let server = MockServer::start();
    let mut c = crate::test_support::signed_in_config();
    c.set_region_gtms(json!({ "chatService": "https://amer.ng.msg.teams.microsoft.com" }));
    let client = server.sign_in_with(c);
    assert!(middle_tier_settings(&client).await.is_err());
    assert!(e2ee_calls_enabled(&client).await.is_err());
    assert!(voice_settings(&client).await.is_err());
    assert!(voice_admin_settings(&client).await.is_err());
    assert!(
        set_voice_setting(&client, "ringtone", &json!({}))
            .await
            .is_err()
    );
    assert!(
        set_middle_tier_setting(&client, "allowAutoDnd", true)
            .await
            .is_err()
    );
    assert!(automatic_replies(&client).await.is_err());
    assert!(set_automatic_replies(&client, &json!({})).await.is_err());
    assert!(server.requests().is_empty());
}
