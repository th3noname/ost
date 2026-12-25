// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The channel and team requests against the local test server
//! (src/test_support.rs): what each sends and how it reads the answers.

use super::*;
use crate::test_support::{MockServer, Reply, Request, signed_in_config};
use serde_json::json;

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";
const CSA: &str = "https://teams.microsoft.com/api/csa/amer/api";
const PROV: &str = "https://teams.microsoft.com/fabric/amer/templates/api";
const UPS: &str = "https://teams.microsoft.com/api/userprofilesvc/amer";
const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const CH: &str = "19:chan@thread.tacv2";
const TEAM: &str = "19:team@thread.tacv2";
const GROUP: &str = "0f0e0d0c-0b0a-0908-0706-050403020100";
const OID1: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const OID2: &str = "aaaaaaaa-0000-0000-0000-000000000002";

/// A signed-in client whose region has the provisioning service, and a
/// token endpoint that mints any audience's token.
fn start() -> (MockServer, TeamsClient) {
    let server = MockServer::start();
    let mut c = signed_in_config();
    let mut g = c.get_region_gtms().expect("regions");
    g["teamsAndChannelsProvisioningService"] = json!(format!("{PROV}/"));
    c.set_region_gtms(g);
    let client = server.sign_in_with(c);
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": "minted", "token_type": "Bearer", "expires_in": 3600}),
    );
    (server, client)
}

fn conv(id: &str) -> String {
    format!("{CHAT}/v1/users/ME/conversations/{}", enc(id))
}

fn thread(id: &str) -> String {
    format!("{CHAT}/v1/threads/{}", enc(id))
}

fn bearer(r: &Request) {
    let h = r.header("authorization").unwrap_or_default();
    assert!(
        h.starts_with("Bearer ") && h.len() > 7,
        "{} {}: {h:?}",
        r.method,
        r.url
    );
}

fn skype(r: &Request) {
    assert_eq!(
        r.header("authentication"),
        Some("skypetoken=test-skype"),
        "{} {}",
        r.method,
        r.url
    );
}

/// The requests other than token mints, in order.
fn sent(server: &MockServer) -> Vec<Request> {
    server
        .requests()
        .into_iter()
        .filter(|r| !r.url.starts_with("https://login.microsoftonline.com/"))
        .collect()
}

fn private_thread() -> serde_json::Value {
    json!({"properties": {"threadSubType": "PrivateChannel", "substrateGroupId": "sub-g", "tenantid": "t1"}})
}

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tokio::test]
async fn properties_are_read_from_the_conversation() {
    let (server, client) = start();
    server.json(
        "GET",
        &conv(CH),
        200,
        json!({"properties": {"alerts": "false", "followAllRc": "1700", "channelNotificationSettings": "{\"allNewPosts\":\"On\"}"}}),
    );
    let p = properties(&client, CH).await.unwrap();
    let state = notify_state_from(&p);
    assert_eq!(state.notify.mode, NotifyMode::Mute);
    assert!(state.follow_all);
    let r = &server.requests_to(&conv(CH))[0];
    skype(r);
    assert_eq!(r.query("view").as_deref(), Some("msnp24Equivalent"));

    // No properties: nothing set.
    server.json("GET", &conv(CH), 200, json!({"id": CH}));
    assert!(properties(&client, CH).await.unwrap().is_null());
    // A refused token and a failure are errors.
    server.json("GET", &conv(CH), 401, json!({}));
    assert!(err(properties(&client, CH).await.unwrap_err()).contains("401 Unauthorized"));
    server.on("GET", &conv(CH), |_| Reply::text(500, "down"));
    let e = err(properties(&client, CH).await.unwrap_err());
    assert!(e.contains("HTTP 500") && e.contains("down"), "{e}");
}

#[tokio::test]
async fn notifications_are_saved_settings_then_alerts() {
    let (server, client) = start();
    server.on("PUT", &conv(CH), |_| Reply::status(200));
    set_notify(&client, CH, &Notify::for_mode(NotifyMode::Mute, None))
        .await
        .unwrap();
    set_notify(
        &client,
        CH,
        &Notify::for_mode(NotifyMode::All, Some("Banner".into())),
    )
    .await
    .unwrap();
    let r = sent(&server);
    assert_eq!(r.len(), 4);
    for x in &r {
        skype(x);
    }
    assert_eq!(
        r[0].query("name").as_deref(),
        Some("channelNotificationSettings")
    );
    assert_eq!(
        r[0].json()["channelNotificationSettings"],
        "{\"allNewPosts\":\"Off\",\"tag\":\"Off\",\"channelTeam\":\"Off\",\"dskNotif\":null}"
    );
    assert_eq!(r[1].query("name").as_deref(), Some("alerts"));
    assert_eq!(r[1].json(), json!({"alerts": "false"}));
    assert_eq!(
        r[2].json()["channelNotificationSettings"],
        "{\"allNewPosts\":\"On\",\"tag\":\"On\",\"channelTeam\":\"On\",\"dskNotif\":\"Banner\"}"
    );
    assert_eq!(r[3].json(), json!({"alerts": "true"}));

    // A refused write stops before alerts.
    server.on("PUT", &conv(CH), |_| Reply::status(403));
    assert!(
        set_notify(&client, CH, &Notify::for_mode(NotifyMode::All, None))
            .await
            .is_err()
    );
    assert_eq!(sent(&server).len(), 5);
}

#[tokio::test]
async fn follow_all_sets_or_clears_follow_all_rc() {
    let (server, client) = start();
    server.on("PUT", &conv(CH), |_| Reply::status(200));
    set_follow_all(&client, CH, Some("1712")).await.unwrap();
    set_follow_all(&client, CH, None).await.unwrap();
    let r = sent(&server);
    assert_eq!(r[0].query("name").as_deref(), Some("followAllRc"));
    assert_eq!(r[0].json(), json!({"followAllRc": "1712"}));
    assert_eq!(r[1].json(), json!({"followAllRc": ""}));
}

#[tokio::test]
async fn chat_notifications_are_saved_in_teams_order() {
    let (server, client) = start();
    let chat = "19:group@thread.v2";
    server.json(
        "GET",
        &conv(chat),
        200,
        json!({"lastMessage": {"id": "0"}, "threadProperties": {"createdat": "1690"}}),
    );
    let c = chat_conversation(&client, chat).await.unwrap();
    assert_eq!(follow_mark(&c), "1690");

    server.on("PUT", &conv(chat), |_| Reply::status(200));
    set_chat_notify(&client, chat, "{\"x\":1}", true, Some("1690"))
        .await
        .unwrap();
    let names: Vec<String> = server
        .requests_to(&conv(chat))
        .iter()
        .filter(|r| r.method == "PUT")
        .map(|r| r.query("name").unwrap_or_default())
        .collect();
    assert_eq!(
        names,
        ["alerts", "conversationNotificationSettings", "followAllRc"]
    );
    let puts: Vec<Request> = server
        .requests_to(&conv(chat))
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    assert_eq!(puts[0].json(), json!({"alerts": "true"}));
    assert_eq!(
        puts[1].json(),
        json!({"conversationNotificationSettings": "{\"x\":1}"})
    );
    assert_eq!(puts[2].json(), json!({"followAllRc": "1690"}));

    // Mute: settings first, alerts last; no followAllRc when unchanged.
    set_chat_notify(&client, chat, "{}", false, None)
        .await
        .unwrap();
    let puts: Vec<Request> = server
        .requests_to(&conv(chat))
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 5);
    assert_eq!(
        puts[3].query("name").as_deref(),
        Some("conversationNotificationSettings")
    );
    assert_eq!(puts[4].json(), json!({"alerts": "false"}));
}

#[tokio::test]
async fn hiding_and_showing_a_channel_write_favorite_and_interest() {
    let (server, client) = start();
    let me = client.self_mri().unwrap();
    let member = format!("{}/members/{}", thread(CH), super::super::path_segment(&me));
    server.on("PUT", &conv(CH), |_| Reply::status(200));
    server.on("PUT", &member, |_| Reply::status(200));

    // Hide General: its favourite, your interest, then favorite.
    set_hidden(&client, CH, true, true).await.unwrap();
    let r = sent(&server);
    assert_eq!(r.len(), 3);
    assert_eq!(r[0].json(), json!({"isGeneralChannelFavorite": "false"}));
    assert_eq!(r[1].url, member);
    skype(&r[1]);
    assert_eq!(r[1].json(), json!({"interest": "NotInterested"}));
    assert_eq!(r[2].json(), json!({"favorite": "false"}));

    // Show General: no favorite write.
    set_hidden(&client, CH, true, false).await.unwrap();
    let r = sent(&server);
    assert_eq!(r.len(), 5);
    assert_eq!(r[3].json(), json!({"isGeneralChannelFavorite": "true"}));
    assert_eq!(r[4].json(), json!({"interest": "Interested"}));

    // Show another channel: interest and favorite.
    set_hidden(&client, CH, false, false).await.unwrap();
    let r = sent(&server);
    assert_eq!(r.len(), 7);
    assert_eq!(r[5].json(), json!({"interest": "Interested"}));
    assert_eq!(r[6].json(), json!({"favorite": "true"}));
}

#[tokio::test]
async fn hiding_a_topic_that_rejects_membership_interest_still_saves_favorite() {
    let (server, client) = start();
    let member = format!("{}/members/", thread(CH));
    server.on("PUT", &conv(CH), |_| Reply::status(200));
    let code = "InvalidMemberUpdateRequest-NotInterested";
    for (status, hide, msg) in [
        (400, true, format!("{code}-Other")),
        (400, true, format!("Other_{code}")),
        (400, false, code.to_owned()),
        (403, true, code.to_owned()),
    ] {
        server.json("PUT", &member, status, json!({"errorDescription": msg}));
        assert!(set_hidden(&client, CH, false, hide).await.is_err(), "{msg}");
    }
    server.json(
        "PUT",
        &member,
        400,
        json!({"errorDescription": format!("Rejected ({code})")}),
    );
    set_hidden(&client, CH, false, true).await.unwrap();
    assert_eq!(sent(&server)[5].json(), json!({"favorite": "false"}));
}

#[tokio::test]
async fn hiding_needs_a_signed_in_account() {
    let server = MockServer::start();
    let client = server.sign_in_with(crate::config::Config::default());
    let e = set_hidden(&client, CH, false, true).await.unwrap_err();
    assert!(err(e).contains("Not signed in"));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_standard_channel_is_made_shown_and_recommended() {
    let (server, client) = start();
    let made = "19:new@thread.tacv2";
    let create = format!("{MT}/beta/teams/{}/channels", enc(TEAM));
    server.json("POST", &create, 201, json!({"value": {"objectId": made}}));
    server.on("PUT", &conv(made), |_| Reply::status(200));
    let default = format!("{MT}/beta/teams/{}/setDefaultChannel", enc(made));
    server.on("PUT", &default, |_| Reply::status(204));

    let id = create_channel(
        &client,
        TEAM,
        GROUP,
        "  Plans ",
        "About",
        "Standard",
        "PostReply",
        true,
    )
    .await
    .unwrap();
    assert_eq!(id, made);
    let r = sent(&server);
    assert_eq!(r.len(), 4);
    assert_eq!(r[0].url, create);
    bearer(&r[0]);
    assert_eq!(
        r[0].json(),
        json!({"displayName": "Plans", "description": "About", "groupId": GROUP,
               "channelType": "Standard", "chatModalityType": "PostReply"})
    );
    assert_eq!(r[1].query("name").as_deref(), Some("favorite"));
    assert_eq!(
        r[1].query("requirePermanentJoinedState").as_deref(),
        Some("true")
    );
    assert_eq!(r[1].json(), json!({"favorite": "true"}));
    assert_eq!(r[2].url, default);
    assert_eq!(r[2].header("content-length"), Some("0"));
    bearer(&r[2]);
    assert_eq!(r[3].query("name").as_deref(), Some("lastTimeFavorited"));
    let at: i64 = r[3].json()["lastTimeFavorited"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(at > 1_600_000_000_000);

    // Without Recommend: made and shown only.
    create_channel(
        &client,
        TEAM,
        GROUP,
        "Plans",
        "",
        "Standard",
        "Conversational",
        false,
    )
    .await
    .unwrap();
    assert_eq!(sent(&server).len(), 6);

    // Recommend refused.
    server.on("PUT", &default, |_| Reply::status(403));
    let e = create_channel(
        &client,
        TEAM,
        GROUP,
        "Plans",
        "",
        "Standard",
        "PostReply",
        true,
    )
    .await
    .unwrap_err();
    assert!(err(e).contains("Recommend the channel"));
}

#[tokio::test]
async fn creating_a_channel_reports_names_in_use_and_failures() {
    let (server, client) = start();
    // A bad name never reaches the service.
    let e = create_channel(
        &client,
        TEAM,
        GROUP,
        "_x",
        "",
        "Standard",
        "PostReply",
        false,
    )
    .await
    .unwrap_err();
    assert!(err(e).contains("underscore"));
    assert!(sent(&server).is_empty());

    let create = format!("{MT}/beta/teams/{}/channels", enc(TEAM));
    let call = || {
        create_channel(
            &client,
            TEAM,
            GROUP,
            "Plans",
            "",
            "Standard",
            "PostReply",
            false,
        )
    };
    server.on("POST", &create, |_| Reply::text(409, "conflict"));
    assert!(err(call().await.unwrap_err()).contains("already taken. (409 Conflict)"));
    server.on("POST", &create, |_| {
        Reply::text(400, "Channel name DUPLICATE found")
    });
    assert!(err(call().await.unwrap_err()).contains("already taken"));
    server.on("POST", &create, |_| Reply::text(500, "boom"));
    let e = err(call().await.unwrap_err());
    assert!(
        e.contains("Create channel: 500") && e.contains("boom"),
        "{e}"
    );
    server.json("POST", &create, 200, json!({"value": {}}));
    assert!(err(call().await.unwrap_err()).contains("No channel id"));
    server.on("POST", &create, |_| Reply::text(200, "not json"));
    assert!(err(call().await.unwrap_err()).contains("Create channel"));
}

#[tokio::test]
async fn a_private_channel_is_made_through_provisioning_and_found_by_name() {
    let (server, client) = start();
    let warm = format!("{PROV}/teams/{GROUP}/channelsWarmup");
    let create = format!("{PROV}/teams/{GROUP}/channels?forceSync=false");
    server.on("POST", &warm, |_| Reply::status(200));
    server.json("POST", &create, 200, json!({"status": "ok"}));
    server.json(
        "GET",
        &format!("{CSA}/v1/teams/users/me/teams"),
        200,
        json!([
            {"id": "19:else@thread.tacv2", "displayName": "Else", "channels": [
                {"id": "19:wrong@thread.tacv2", "displayName": "Secret"}]},
            {"id": TEAM, "displayName": "Team", "channels": [
                {"id": "19:other@thread.tacv2", "displayName": "Other"},
                {"id": "19:secret@thread.tacv2", "displayName": "SECRET", "threadSubType": "PrivateChannel"}]}
        ]),
    );
    server.json(
        "GET",
        &format!("{CHAT}/v1/users/ME/properties"),
        200,
        json!({}),
    );
    server.on("PUT", &conv("19:secret@thread.tacv2"), |_| {
        Reply::status(200)
    });

    let id = create_channel(
        &client,
        TEAM,
        GROUP,
        " Secret ",
        "Hush",
        "Private",
        "PostReply",
        true,
    )
    .await
    .unwrap();
    assert_eq!(id, "19:secret@thread.tacv2");
    let w = &server.requests_to(&warm)[0];
    bearer(w);
    assert_eq!(w.header("content-length"), Some("0"));
    let c = &server.requests_to(&create)[0];
    bearer(c);
    let body = c.json();
    assert_eq!(body["spaceThreadId"], TEAM);
    assert_eq!(body["displayName"], "Secret");
    assert_eq!(body["description"], "Hush");
    assert_eq!(body["channelType"], "Private");
    assert_eq!(body["sharedWithParentTeam"], true);
    assert_eq!(body["chatModalityType"], "PostReply");
    assert!(uuid::Uuid::parse_str(body["sessionKey"].as_str().unwrap()).is_ok());
    let fav = &server.requests_to(&conv("19:secret@thread.tacv2"))[0];
    assert_eq!(fav.query("name").as_deref(), Some("favorite"));
    assert_eq!(fav.json(), json!({"favorite": "true"}));
    // Recommend is a standard channel's: nothing set as default.
    assert!(
        server
            .requests()
            .iter()
            .all(|r| !r.url.contains("setDefaultChannel"))
    );
}

#[tokio::test]
async fn a_private_channel_name_in_use_or_failure_is_reported() {
    let (server, client) = start();
    let create = format!("{PROV}/teams/{GROUP}/channels?forceSync=false");
    let call = || {
        create_channel(
            &client,
            TEAM,
            GROUP,
            "Secret",
            "",
            "Shared",
            "PostReply",
            false,
        )
    };
    server.on("POST", &create, |_| Reply::text(409, ""));
    assert!(err(call().await.unwrap_err()).contains("already taken"));
    server.on("POST", &create, |_| Reply::text(400, "name already exists"));
    assert!(err(call().await.unwrap_err()).contains("already taken"));
    server.on("POST", &create, |_| Reply::text(503, "later"));
    let e = err(call().await.unwrap_err());
    assert!(
        e.contains("Create channel: 503") && e.contains("later"),
        "{e}"
    );
    // (The warm-up's own failure doesn't matter: unmatched, it got 404.)
    assert_eq!(
        server
            .requests_to(&format!("{PROV}/teams/{GROUP}/channelsWarmup"))
            .len(),
        3
    );
}

#[tokio::test]
async fn private_channel_members_go_to_its_own_group() {
    let (server, client) = start();
    server.json(
        "GET",
        &format!("{}?view=msnp24Equivalent", thread(CH)),
        200,
        private_thread(),
    );
    let add = format!(
        "{PROV}/teams/{GROUP}/channels/{}/users?forceSync=false",
        enc("OID:sub-g@t1")
    );
    server.json("POST", &add, 200, json!({"multipleStatus": []}));
    let users = vec![
        (format!("8:orgid:{OID1}"), true),
        ("8:orgid:not-a-guid".to_string(), false),
        (format!("8:orgid:{OID2}"), false),
    ];
    add_private_channel_members(&client, GROUP, CH, &users)
        .await
        .unwrap();
    let r = &server.requests_to(&add)[0];
    bearer(r);
    assert_eq!(
        r.json(),
        json!({"users": [{"id": format!("OID:{OID1}@t1"), "role": 2}, {"id": format!("OID:{OID2}@t1"), "role": 1}]})
    );

    // Someone refused.
    server.json(
        "POST",
        &add,
        200,
        json!({"multipleStatus": [{"statusSubCode": 409}, {"statusSubCode": "x"}]}),
    );
    let e = add_private_channel_members(&client, GROUP, CH, &users)
        .await
        .unwrap_err();
    assert!(err(e).contains("Some people couldn't be added (409, \"x\")"));
    // A failed answer.
    server.json("POST", &add, 500, json!({}));
    let e = add_private_channel_members(&client, GROUP, CH, &users)
        .await
        .unwrap_err();
    assert!(err(e).contains("Add channel members: 500"));
}

#[tokio::test]
async fn private_channel_members_need_people_a_team_and_a_private_channel() {
    let (server, client) = start();
    add_private_channel_members(&client, GROUP, CH, &[])
        .await
        .unwrap();
    let one = [(format!("8:orgid:{OID1}"), false)];
    let e = add_private_channel_members(&client, "not-a-group", CH, &one)
        .await
        .unwrap_err();
    assert!(err(e).contains("Not a team"));
    assert!(sent(&server).is_empty());
    server.json(
        "GET",
        &thread(CH),
        200,
        json!({"properties": {"threadSubType": "Space"}}),
    );
    let e = add_private_channel_members(&client, GROUP, CH, &one)
        .await
        .unwrap_err();
    assert!(err(e).contains("Not a private or shared channel"));
}

#[tokio::test]
async fn provisioning_needs_its_regional_endpoint() {
    let server = MockServer::start();
    let client = server.sign_in();
    let e = archive_team(&client, GROUP, false, false)
        .await
        .unwrap_err();
    assert!(err(e).contains("No Teams provisioning endpoint"));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn the_middle_tier_needs_its_regional_endpoint() {
    let server = MockServer::start();
    let mut c = signed_in_config();
    c.set_region_gtms(json!({"chatService": CHAT}));
    let client = server.sign_in_with(c);
    let e = delete_team(&client, TEAM).await.unwrap_err();
    assert!(err(e).contains("No Teams middle-tier endpoint"));
}

#[tokio::test]
async fn channels_and_teams_are_archived_and_restored() {
    let (server, client) = start();
    let ch = format!("{PROV}/teams/{GROUP}/channels/{}", enc(CH));
    server.on("POST", &ch, |_| Reply::status(204));
    archive_channel(&client, GROUP, CH, false, true)
        .await
        .unwrap();
    archive_channel(&client, GROUP, CH, true, true)
        .await
        .unwrap();
    archive_channel(&client, GROUP, CH, false, false)
        .await
        .unwrap();
    let r = server.requests_to(&ch);
    assert_eq!(
        r[0].url,
        format!("{ch}/archive?setSpoSiteReadOnlyForMembers=true")
    );
    assert_eq!(r[1].url, format!("{ch}/unarchive"));
    assert_eq!(r[2].url, format!("{ch}/archive"));
    for x in &r {
        bearer(x);
        assert_eq!(x.header("content-length"), Some("0"));
    }
    server.on("POST", &ch, |_| Reply::status(403));
    assert!(
        err(archive_channel(&client, GROUP, CH, false, false)
            .await
            .unwrap_err())
        .contains("Archive channel")
    );
    assert!(
        err(archive_channel(&client, GROUP, CH, true, false)
            .await
            .unwrap_err())
        .contains("Restore channel")
    );

    let team = format!("{PROV}/groups/{GROUP}");
    server.on("POST", &team, |_| Reply::status(200));
    archive_team(&client, GROUP, false, true).await.unwrap();
    archive_team(&client, GROUP, true, true).await.unwrap();
    let r = server.requests_to(&team);
    assert_eq!(
        r[0].url,
        format!("{team}/archive?setSpoSiteReadOnlyForMembers=true")
    );
    assert_eq!(r[1].url, format!("{team}/unarchive"));
    server.on("POST", &team, |_| Reply::status(500));
    assert!(
        err(archive_team(&client, GROUP, false, false)
            .await
            .unwrap_err())
        .contains("Archive team")
    );
    assert!(
        err(archive_team(&client, GROUP, true, false).await.unwrap_err()).contains("Restore team")
    );
}

#[tokio::test]
async fn membership_changes_answer_the_services_error_code() {
    let (server, client) = start();
    let url = format!("{MT}/beta/teams/{}/members", enc(TEAM));
    let who = format!("8:orgid:{OID1}");
    server.json("PUT", &url, 200, json!({}));
    assert_eq!(
        update_membership(&client, TEAM, GROUP, &who, "Promoted")
            .await
            .unwrap(),
        None
    );
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(
        r.json(),
        json!({"userMri": who, "updateType": "Promoted", "groupId": GROUP})
    );
    for (status, body, code) in [
        (
            400,
            json!({"errorCode": "OperationDeniedAsMemberIsLastAdminInTeam"}),
            "OperationDeniedAsMemberIsLastAdminInTeam",
        ),
        (200, json!({"value": {"errorCode": "Nested"}}), "Nested"),
        (403, json!({"error": {"code": "Forbidden"}}), "Forbidden"),
    ] {
        server.json("PUT", &url, status, body);
        assert_eq!(
            update_membership(&client, TEAM, GROUP, &who, "Left")
                .await
                .unwrap()
                .as_deref(),
            Some(code)
        );
    }
    // An empty code is no code; a failure without one is an error.
    server.json("PUT", &url, 500, json!({"errorCode": ""}));
    let e = err(update_membership(&client, TEAM, GROUP, &who, "Left")
        .await
        .unwrap_err());
    assert!(e.contains("Team membership: 500"), "{e}");

    // Leaving is DemotedAndLeft for yourself.
    server.json("PUT", &url, 200, json!({}));
    assert_eq!(leave_team(&client, TEAM, GROUP).await.unwrap(), None);
    let last = server.requests_to(&url).pop().unwrap().json();
    assert_eq!(last["userMri"], client.self_mri().unwrap());
    assert_eq!(last["updateType"], "DemotedAndLeft");
}

#[tokio::test]
async fn thread_members_come_in_the_services_order_without_bots() {
    let (server, client) = start();
    server.json(
        "GET",
        &format!("{}/members", thread(TEAM)),
        200,
        json!({"members": [
            {"id": "8:orgid:b", "role": "Admin"},
            {"id": "28:bot"},
            {"id": "8:orgid:a"},
            {"role": "User"}
        ]}),
    );
    let got = thread_members_in_order(&client, TEAM, 20).await.unwrap();
    assert_eq!(got, ["8:orgid:b", "8:orgid:a"]);
    let r = &server.requests_to(&thread(TEAM))[0];
    skype(r);
    assert_eq!(
        r.query("selectMemberRoles").as_deref(),
        Some("User|Admin|Guest")
    );
    assert_eq!(r.query("pageSize").as_deref(), Some("20"));

    server.json("GET", &format!("{}/members", thread(TEAM)), 404, json!({}));
    assert!(thread_members_in_order(&client, TEAM, 20).await.is_err());
}

fn message(id: &str, root: &str, from: &str, time: &str) -> serde_json::Value {
    json!({
        "id": id,
        "rootMessageId": root,
        "messagetype": "RichText/Html",
        "content": "<p>hi</p>",
        "from": format!("https://amer.ng.msg.teams.microsoft.com/v1/users/ME/contacts/{from}"),
        "imdisplayname": "Someone",
        "originalarrivaltime": time,
        "composetime": time,
    })
}

#[tokio::test]
async fn channel_people_are_recent_contributors_then_members_named_once() {
    let (server, client) = start();
    let ch = "19:people-popover@thread.tacv2";
    let team = "19:people-team@thread.tacv2";
    server.json(
        "GET",
        &format!("{}/messages", conv(ch)),
        200,
        json!({"messages": [
            message("100", "100", "8:orgid:p1", "2026-01-01T10:00:00.000Z"),
            message("101", "100", "28:bot", "2026-01-01T11:00:00.000Z"),
            message("200", "200", "8:orgid:p2", "2026-01-02T10:00:00.000Z"),
        ]}),
    );
    server.json(
        "GET",
        &format!("{}/members", thread(team)),
        200,
        json!({"members": [{"id": "8:orgid:p1"}, {"id": "8:orgid:m1"}, {"id": "28:x"}]}),
    );
    let profiles = format!("{MT}/beta/users/fetchShortProfile");
    server.json(
        "POST",
        &profiles,
        200,
        json!({"value": [
            {"mri": "8:orgid:P1", "displayName": "Pat"},
            {"mri": "8:orgid:p2", "displayName": "Pia"},
            {"mri": "8:orgid:m1", "displayName": "Max"}
        ]}),
    );
    let got = channel_people(&client, team, ch, false).await.unwrap();
    assert_eq!(
        got,
        [
            ("8:orgid:p2".to_string(), "Pia".to_string()),
            ("8:orgid:p1".to_string(), "Pat".to_string()),
            ("8:orgid:m1".to_string(), "Max".to_string()),
        ]
    );
    let p = &server.requests_to(&profiles)[0];
    bearer(p);
    assert_eq!(p.json(), json!(["8:orgid:p2", "8:orgid:p1", "8:orgid:m1"]));
    let members = &server.requests_to(&thread(team))[0];
    assert_eq!(members.query("pageSize").as_deref(), Some("20"));

    // Kept: asked again, nothing is sent.
    let before = server.requests().len();
    assert_eq!(channel_people(&client, team, ch, false).await.unwrap(), got);
    assert_eq!(server.requests().len(), before);
}

#[tokio::test]
async fn a_private_channels_people_come_from_its_own_roster() {
    let (server, client) = start();
    let ch = "19:people-private@thread.tacv2";
    // No history readable: members only; a failed profile read leaves
    // the names empty.
    server.json(
        "GET",
        &format!("{}/members", thread(ch)),
        200,
        json!({"members": [{"id": "8:orgid:own1"}]}),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        500,
        json!({}),
    );
    let got = channel_people(&client, TEAM, ch, true).await.unwrap();
    assert_eq!(got, [("8:orgid:own1".to_string(), String::new())]);
    assert!(server.requests_to(&thread(TEAM)).is_empty());

    // The roster failing is an error.
    let ch2 = "19:people-private-2@thread.tacv2";
    assert!(channel_people(&client, TEAM, ch2, true).await.is_err());
}

#[tokio::test]
async fn the_team_roster_has_names_titles_and_tags() {
    let (server, client) = start();
    let owner = format!("8:orgid:{OID1}");
    let member = format!("8:orgid:{OID2}");
    let (o, m) = (owner.clone(), member.clone());
    server.on("GET", &format!("{}/members", thread(TEAM)), move |r| {
        match r.query("selectMemberRoles").as_deref() {
            Some("Admin") => Reply::json(200, json!({"members": [{"id": o, "role": "Admin"}]})),
            Some("User|Guest") => Reply::json(
                200,
                json!({"members": [{"id": m, "role": "User"}, {"id": "8:orgid:guest-x", "role": "Guest"}, {"id": "28:bot"}]}),
            ),
            _ => Reply::status(400),
        }
    });
    server.json(
        "POST",
        &format!("{GRAPH}/$batch"),
        200,
        json!({"responses": [
            {"id": "0", "status": 200, "body": {"displayName": "Olga", "jobTitle": "Lead", "officeLocation": "HQ"}},
            {"id": "1", "status": 404, "body": {}}
        ]}),
    );
    let tags = format!(
        "{CSA}/v1/teams/{}/memberTags?tagType=any&action=get",
        super::super::path_segment(TEAM)
    );
    server.json(
        "POST",
        &tags,
        200,
        json!([{"memberId": member.to_uppercase(), "tags": [{"tagName": "Design"}, {"x": 1}]}]),
    );
    let roster = team_roster(&client, TEAM).await.unwrap();
    assert_eq!(roster.len(), 3);
    assert_eq!(
        roster[0],
        RosterMember {
            mri: owner.clone(),
            role: "Admin".into(),
            name: "Olga".into(),
            title: "Lead".into(),
            location: "HQ".into(),
            tags: vec![],
        }
    );
    assert_eq!(roster[1].role, "User");
    assert_eq!(roster[1].name, "");
    assert_eq!(roster[1].tags, ["Design"]);
    assert_eq!(roster[2].role, "Guest");
    let b = &server.requests_to(&format!("{GRAPH}/$batch"))[0];
    assert_eq!(b.header("authorization"), Some("Bearer test-graph"));
    let urls: Vec<String> = b.json()["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["url"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        urls,
        [
            format!("/users/{OID1}?$select=displayName,jobTitle,officeLocation"),
            format!("/users/{OID2}?$select=displayName,jobTitle,officeLocation"),
        ]
    );
    let t = &server.requests_to(&tags)[0];
    bearer(t);
    assert_eq!(
        t.json(),
        json!({"memberIds": [owner, member, "8:orgid:guest-x"]})
    );

    // Either page failing is an error.
    server.on("GET", &format!("{}/members", thread(TEAM)), |_| {
        Reply::status(500)
    });
    assert!(team_roster(&client, TEAM).await.is_err());
}

#[tokio::test]
async fn join_requests_are_read_and_answered() {
    let (server, client) = start();
    let find = format!("{MT}/beta/teams/findJoinRequests");
    server.json(
        "POST",
        &find,
        200,
        json!({"joinRequestsPerTeam": {GROUP: [
            {"user": {"mri": "8:orgid:j1", "displayName": "Jo", "jobTitle": "Dev", "userLocation": "Oslo"},
             "sponsors": [{"displayName": "Sam"}]},
            {"userMri": "8:orgid:j2"},
            {"user": {}}
        ]}}),
    );
    let got = join_requests(&client, GROUP).await.unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0],
        JoinRequest {
            mri: "8:orgid:j1".into(),
            name: "Jo".into(),
            title: "Dev".into(),
            location: "Oslo".into(),
            requested_by: vec!["Sam".into()],
        }
    );
    assert_eq!(got[1].mri, "8:orgid:j2");
    let r = &server.requests_to(&find)[0];
    bearer(r);
    assert_eq!(r.json(), json!({"GroupIdList": [GROUP]}));
    server.json("POST", &find, 500, json!({}));
    assert!(join_requests(&client, GROUP).await.is_err());

    let one = format!("{MT}/beta/teams/joinRequestAdminAction");
    let bulk = format!("{MT}/beta/teams/bulkJoinRequestAdminAction");
    server.on("POST", &one, |_| Reply::status(200));
    server.on("POST", &bulk, |_| Reply::status(200));
    answer_join_requests(&client, GROUP, &["8:orgid:j1".into()], true)
        .await
        .unwrap();
    answer_join_requests(
        &client,
        GROUP,
        &["8:orgid:j1".into(), "8:orgid:j2".into()],
        false,
    )
    .await
    .unwrap();
    let r = &server.requests_to(&one)[0];
    assert_eq!(r.query("silentAction").as_deref(), Some("false"));
    assert_eq!(
        r.json(),
        json!({"GroupId": GROUP, "UserMri": "8:orgid:j1", "ActionType": "Accept"})
    );
    let r = &server.requests_to(&bulk)[0];
    assert_eq!(
        r.json(),
        json!({"GroupId": GROUP, "UserMris": ["8:orgid:j1", "8:orgid:j2"], "ActionType": "Reject"})
    );
    server.on("POST", &one, |_| Reply::status(403));
    let e = answer_join_requests(&client, GROUP, &["8:orgid:j1".into()], true)
        .await
        .unwrap_err();
    assert!(err(e).contains("Join request"));
}

#[tokio::test]
async fn teams_and_channels_are_deleted_where_teams_deletes_them() {
    let (server, client) = start();
    let team = format!("{MT}/beta/teams/{}/delete", enc(TEAM));
    server.on("DELETE", &team, |_| Reply::status(200));
    delete_team(&client, TEAM).await.unwrap();
    bearer(&server.requests_to(&team)[0]);
    server.on("DELETE", &team, |_| Reply::status(404));
    assert!(err(delete_team(&client, TEAM).await.unwrap_err()).contains("Delete team"));

    // A standard channel: the middle tier.
    server.json(
        "GET",
        &thread(CH),
        200,
        json!({"properties": {"threadSubType": "Space"}}),
    );
    let std = format!("{MT}/beta/teams/{}/channels/{}", enc(TEAM), enc(CH));
    server.on("DELETE", &std, |_| Reply::status(204));
    delete_channel(&client, TEAM, GROUP, CH).await.unwrap();
    let t = &server.requests_to(&thread(CH))[0];
    skype(t);
    assert_eq!(t.query("view").as_deref(), Some("msnp24Equivalent"));
    bearer(&server.requests_to(&std)[0]);

    // A private one: its own group at the provisioning service.
    server.json("GET", &thread(CH), 200, private_thread());
    let own = format!(
        "{PROV}/teams/{GROUP}/channels/{}?forceSync=false",
        enc("OID:sub-g@t1")
    );
    server.on("DELETE", &own, |_| Reply::status(200));
    delete_channel(&client, TEAM, GROUP, CH).await.unwrap();
    assert_eq!(server.requests_to(&own).len(), 1);
    assert_eq!(server.requests_to(&std).len(), 1);
    server.on("DELETE", &own, |_| Reply::status(500));
    assert!(
        err(delete_channel(&client, TEAM, GROUP, CH).await.unwrap_err()).contains("Delete channel")
    );
    server.json("GET", &thread(CH), 200, json!({"properties": {}}));
    server.on("DELETE", &std, |_| Reply::status(403));
    assert!(
        err(delete_channel(&client, TEAM, GROUP, CH).await.unwrap_err()).contains("Delete channel")
    );
    // The thread unreadable: nothing deleted.
    server.json("GET", &thread(CH), 404, json!({}));
    let deletes = server
        .requests()
        .iter()
        .filter(|r| r.method == "DELETE")
        .count();
    assert!(delete_channel(&client, TEAM, GROUP, CH).await.is_err());
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|r| r.method == "DELETE")
            .count(),
        deletes
    );
}

#[tokio::test]
async fn recommend_and_hide_all() {
    let (server, client) = start();
    let url = format!("{MT}/beta/teams/{}/setDefaultChannel", enc(CH));
    server.on("PUT", &url, |_| Reply::status(200));
    server.on("DELETE", &url, |_| Reply::status(200));
    recommend_channel(&client, CH, true).await.unwrap();
    recommend_channel(&client, CH, false).await.unwrap();
    let r = server.requests_to(&url);
    assert_eq!(r[0].method, "PUT");
    assert_eq!(r[0].header("content-length"), Some("0"));
    assert_eq!(r[1].method, "DELETE");
    bearer(&r[1]);
    server.on("PUT", &url, |_| Reply::status(403));
    assert!(
        err(recommend_channel(&client, CH, true).await.unwrap_err())
            .contains("Recommend for everyone")
    );

    let hide = format!("{PROV}/team/{}/hide", enc(TEAM));
    server.on("PUT", &hide, |_| Reply::status(200));
    hide_all_channels(&client, TEAM).await.unwrap();
    let h = &server.requests_to(&hide)[0];
    bearer(h);
    assert_eq!(h.header("content-length"), Some("0"));
    server.on("PUT", &hide, |_| Reply::status(500));
    assert!(err(hide_all_channels(&client, TEAM).await.unwrap_err()).contains("Hide all channels"));
}

#[tokio::test]
async fn edit_channel_sends_only_the_change() {
    let (server, client) = start();
    let url = format!("{MT}/beta/teams/{}/channels/{}", enc(TEAM), enc(CH));
    server.on("PATCH", &url, |_| Reply::status(200));
    let change = Edit {
        name: Some("Renamed".into()),
        ..Default::default()
    };
    edit(&client, TEAM, CH, &change).await.unwrap();
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(r.json(), json!({"displayName": "Renamed", "csav1": true}));
    let layout = Edit {
        layout: Some("Conversational".into()),
        description: Some("d".into()),
        ..Default::default()
    };
    edit(&client, TEAM, CH, &layout).await.unwrap();
    assert_eq!(
        server.requests_to(&url)[1].json(),
        json!({"description": "d", "chatModalityType": "Conversational", "csav1": true})
    );
    // A bad name is refused before sending.
    let bad = Edit {
        name: Some("a/b".into()),
        ..Default::default()
    };
    assert!(edit(&client, TEAM, CH, &bad).await.is_err());
    assert_eq!(server.requests_to(&url).len(), 2);
    server.on("PATCH", &url, |_| Reply::status(400));
    assert!(err(edit(&client, TEAM, CH, &change).await.unwrap_err()).contains("Edit channel"));
}

#[test]
fn channel_names_follow_teams_rules() {
    assert_eq!(name_error("", false), None);
    assert_eq!(name_error("_x", true), None);
    assert_eq!(name_error("Plans", false), None);
    assert!(name_error("_x", false).unwrap().contains("underscore"));
    assert!(name_error(".x", false).unwrap().contains("underscore"));
    let chars = "We don't support these characters: ~#%&*{}+/\\:<>?|'\"..";
    for n in ["a#b", "a..b", "a?", "it's"] {
        assert_eq!(name_error(n, false).as_deref(), Some(chars), "{n}");
    }
    assert!(
        name_error("end.", false)
            .unwrap()
            .contains("end with a period")
    );
    // (A full address is refused for its characters first.)
    assert_eq!(name_error("see https://x", false).as_deref(), Some(chars));
    for n in ["www.example", "go WWW.x now"] {
        assert!(name_error(n, false).unwrap().contains("Links"), "{n}");
    }
}

#[test]
fn follow_marks_and_analytics_periods() {
    // The newest message's id, else the chat's creation.
    let conv = json!({"lastMessage": {"id": "1712"}, "threadProperties": {"createdat": "1690"}});
    assert_eq!(follow_mark(&conv), "1712");
    assert_eq!(follow_mark(&json!({"lastMessage": {"id": "x"}})), "");
    assert_eq!(analytics_period("LAST_NINETY_DAYS"), "last-ninety-days");
    assert_eq!(analytics_period("last-thirty-days"), "last-thirty-days");
    assert_eq!(analytics_period(""), "last-seven-days");
}

#[tokio::test]
async fn a_channels_email_is_read_or_made_for_members() {
    let (server, client) = start();
    let url = format!("{MT}/beta/channels/{}/email", enc(CH));
    let addr = json!({"emailAddressDetails": {"emailId": "chan@example.test"},
        "allowedSenders": {"allowedSenderType": "domains", "allowedDomains": ["a.test", 3]}});
    server.json("GET", &url, 200, addr.clone());
    let e = email(&client, CH).await.unwrap();
    assert_eq!(
        e,
        Email {
            address: "chan@example.test".into(),
            allowed: "domains".into(),
            domains: vec!["a.test".into()],
        }
    );
    assert!(server.requests_to(&url).iter().all(|r| r.method == "GET"));
    bearer(&server.requests_to(&url)[0]);

    // None yet: made (members only).
    server.json(
        "GET",
        &url,
        200,
        json!({"emailAddressDetails": {"emailId": ""}}),
    );
    server.json(
        "POST",
        &url,
        200,
        json!({"emailAddressDetails": {"emailId": "new@example.test"}}),
    );
    let e = email(&client, CH).await.unwrap();
    assert_eq!(e.address, "new@example.test");
    assert_eq!(e.allowed, "members");
    let post = server
        .requests_to(&url)
        .into_iter()
        .find(|r| r.method == "POST")
        .unwrap();
    assert_eq!(
        post.json(),
        json!({"allowedSenders": {"allowedSenderType": "members"}})
    );
    // Made but without an address.
    server.on("POST", &url, |_| Reply::text(200, ""));
    assert!(err(email(&client, CH).await.unwrap_err()).contains("No email address"));
    // Refused.
    server.json("GET", &url, 403, json!({}));
    assert!(err(email(&client, CH).await.unwrap_err()).contains("Channel email"));
}

#[tokio::test]
async fn email_senders_are_set_and_the_address_removed() {
    let (server, client) = start();
    let url = format!("{MT}/beta/channels/{}/email", enc(CH));
    server.on("PUT", &url, |_| Reply::status(204));
    let domains = vec!["a.test".to_string(), "b.test".to_string()];
    let e = set_email_senders(&client, CH, "domains", &domains)
        .await
        .unwrap();
    assert_eq!(
        e,
        Email {
            address: String::new(),
            allowed: "domains".into(),
            domains: domains.clone(),
        }
    );
    assert_eq!(
        server.requests_to(&url)[0].json(),
        json!({"allowedSenders": {"allowedSenderType": "domains", "allowedDomains": ["a.test", "b.test"]}})
    );
    server.json(
        "PUT",
        &url,
        200,
        json!({"emailAddressDetails": {"emailId": "c@x.test"}, "allowedSenders": {"allowedSenderType": "anyone"}}),
    );
    let e = set_email_senders(&client, CH, "anyone", &domains)
        .await
        .unwrap();
    assert_eq!(
        (e.address.as_str(), e.allowed.as_str()),
        ("c@x.test", "anyone")
    );
    assert_eq!(
        server.requests_to(&url)[1].json(),
        json!({"allowedSenders": {"allowedSenderType": "anyone"}})
    );

    server.on("DELETE", &url, |_| Reply::status(204));
    remove_email(&client, CH).await.unwrap();
    let d = server.requests_to(&url).pop().unwrap();
    assert_eq!(d.method, "DELETE");
    assert!(d.body.is_empty());
    server.on("DELETE", &url, |_| Reply::status(500));
    assert!(remove_email(&client, CH).await.is_err());
}

#[tokio::test]
async fn new_posts_place_is_a_user_property() {
    let (server, client) = start();
    let url = format!("{CHAT}/v1/users/ME/properties");
    server.json("GET", &url, 200, json!({}));
    assert!(new_posts_at_bottom(&client).await.unwrap());
    server.json("GET", &url, 200, json!({"enableChannelsV2": "false"}));
    assert!(!new_posts_at_bottom(&client).await.unwrap());
    server.json("GET", &url, 200, json!({"enableChannelsV2": "true"}));
    assert!(new_posts_at_bottom(&client).await.unwrap());
    server.json("GET", &url, 500, json!({}));
    assert!(new_posts_at_bottom(&client).await.is_err());

    server.on("PUT", &url, |_| Reply::status(200));
    set_new_posts_at_bottom(&client, false).await.unwrap();
    set_new_posts_at_bottom(&client, true).await.unwrap();
    let puts: Vec<Request> = server
        .requests_to(&url)
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    skype(&puts[0]);
    assert_eq!(puts[0].query("name").as_deref(), Some("enableChannelsV2"));
    assert_eq!(puts[0].json(), json!({"enableChannelsV2": "false"}));
    assert_eq!(puts[1].json(), json!({"enableChannelsV2": "true"}));
}

#[tokio::test]
async fn team_settings_are_read_changed_in_place_and_written_whole() {
    let (server, client) = start();
    let settings = "{\"userSettings\":{\"generalChannelSetting\":0,\"createTopic\":true},\"guestSettings\":{}}";
    server.json(
        "GET",
        &thread(TEAM),
        200,
        json!({"properties": {"spaceAdminSettings": settings}}),
    );
    assert_eq!(space_admin_settings(&client, TEAM).await.unwrap(), settings);
    let put = format!("{}/properties", thread(TEAM));
    server.on("PUT", &put, |_| Reply::status(200));

    let got = set_team_settings(
        &client,
        TEAM,
        &json!({"userSettings": {"createTopic": false}, "guestSettings": {"deleteTopic": true}}),
    )
    .await
    .unwrap();
    assert_eq!(
        got,
        "{\"userSettings\":{\"generalChannelSetting\":0,\"createTopic\":false},\"guestSettings\":{\"deleteTopic\":true}}"
    );
    let r = &server.requests_to(&put)[0];
    skype(r);
    assert_eq!(r.query("name").as_deref(), Some("spaceAdminSettings"));
    assert_eq!(r.json(), json!({"spaceAdminSettings": got}));

    set_general_channel_setting(&client, TEAM, 9).await.unwrap();
    assert_eq!(
        server.requests_to(&put)[1].json(),
        json!({"spaceAdminSettings": "{\"userSettings\":{\"generalChannelSetting\":2,\"createTopic\":true},\"guestSettings\":{}}"})
    );

    // A team with none: the setting alone.
    server.json("GET", &thread(TEAM), 200, json!({"properties": {}}));
    assert_eq!(space_admin_settings(&client, TEAM).await.unwrap(), "");
    set_general_channel_setting(&client, TEAM, 1).await.unwrap();
    assert_eq!(
        server.requests_to(&put)[2].json(),
        json!({"spaceAdminSettings": "{\"userSettings\":{\"generalChannelSetting\":1}}"})
    );
    // Settings that aren't JSON aren't overwritten.
    server.json(
        "GET",
        &thread(TEAM),
        200,
        json!({"properties": {"spaceAdminSettings": "{broken"}}),
    );
    assert!(
        set_team_settings(&client, TEAM, &json!({"userSettings": {"x": 1}}))
            .await
            .is_err()
    );
    assert!(set_general_channel_setting(&client, TEAM, 1).await.is_err());
    assert_eq!(server.requests_to(&put).len(), 3);
}

#[test]
fn space_settings_edits_keep_everything_else() {
    // A missing section is added; a missing key added to its section.
    assert_eq!(
        with_space_setting("{\"a\":1}", "guestSettings", "k", &json!(true)).unwrap(),
        "{\"a\":1,\"guestSettings\":{\"k\":true}}"
    );
    assert_eq!(
        with_space_setting("{}", "userSettings", "k", &json!(1)).unwrap(),
        "{\"userSettings\":{\"k\":1}}"
    );
    assert_eq!(
        with_space_setting(
            " { \"userSettings\" : { } } ",
            "userSettings",
            "k",
            &json!("v")
        )
        .unwrap(),
        " { \"userSettings\" : { \"k\":\"v\"} } "
    );
    assert_eq!(
        with_space_setting("", "userSettings", "k", &json!(0)).unwrap(),
        "{\"userSettings\":{\"k\":0}}"
    );
    // Not an object, or a section that isn't one: refused.
    assert!(with_space_setting("[1]", "userSettings", "k", &json!(0)).is_err());
    assert!(with_space_setting("{\"userSettings\":3}", "userSettings", "k", &json!(0)).is_err());
    assert!(with_space_setting("nope", "userSettings", "k", &json!(0)).is_err());
    // General's setting in settings without the key, or not an object.
    assert_eq!(
        with_general_channel_setting("{\"userSettings\":{}}", 2).unwrap(),
        "{\"userSettings\":{\"generalChannelSetting\":2}}"
    );
    assert!(with_general_channel_setting("[]", 1).is_err());
    assert!(with_general_channel_setting("{\"userSettings\":[]}", 1).is_err());
    assert_eq!(
        general_channel_setting("{\"userSettings\":{\"generalChannelSetting\":7}}"),
        2
    );
    assert_eq!(general_channel_setting("nope"), 0);
}

#[tokio::test]
async fn team_details_and_picture() {
    let (server, client) = start();
    let url = format!("{MT}/beta/teams/{}", enc(TEAM));
    server.on("PATCH", &url, |_| Reply::status(200));
    edit_team(&client, TEAM, Some(" New "), None, Some(false))
        .await
        .unwrap();
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(
        r.json(),
        json!({"displayName": "New", "accessType": "Private", "displayNamePrefix": "",
               "displayNameSuffix": "", "validationRequired": false})
    );
    server.on("PATCH", &url, |_| Reply::status(400));
    assert!(
        err(edit_team(&client, TEAM, None, Some("d"), Some(true))
            .await
            .unwrap_err())
        .contains("Edit team")
    );

    let pic = format!("{MT}/beta/teams/{GROUP}/profilepicture");
    server.on("POST", &pic, |_| Reply::status(200));
    set_team_picture(&client, GROUP, TEAM, vec![1, 2, 3])
        .await
        .unwrap();
    let p = &server.requests_to(&pic)[0];
    bearer(p);
    assert_eq!(p.query("threadId").as_deref(), Some(TEAM));
    assert_eq!(p.header("content-type"), Some("application/json"));
    assert_eq!(p.body, [1, 2, 3]);
    server.on("POST", &pic, |_| Reply::status(413));
    assert!(
        err(set_team_picture(&client, GROUP, TEAM, vec![])
            .await
            .unwrap_err())
        .contains("Team picture")
    );
}

#[tokio::test]
async fn the_default_team_picture_is_raw_or_base64() {
    let (server, client) = start();
    let url = format!("{MT}/beta/teams/defaultProfilePicture");
    let png = vec![0x89u8, b'P', b'N', b'G', 0xff, 0x00];
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    server.on("GET", &url, move |_| {
        Reply::text(200, &format!("\"{b64}\"\n"))
    });
    assert_eq!(team_default_picture(&client, "My Team").await.unwrap(), png);
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(r.query("displayName").as_deref(), Some("My Team"));
    assert_eq!(r.query("highResolution").as_deref(), Some("true"));

    let raw = png.clone();
    server.on("GET", &url, move |_| {
        Reply::bytes(200, "image/png", raw.clone())
    });
    assert_eq!(team_default_picture(&client, "My Team").await.unwrap(), png);
    server.on("GET", &url, |_| Reply::status(500));
    assert!(
        err(team_default_picture(&client, "x").await.unwrap_err()).contains("Default team picture")
    );
}

#[tokio::test]
async fn a_teams_join_code_is_read_made_and_removed() {
    let (server, client) = start();
    let url = format!("{MT}/beta/teams/{}/joinCode", enc(TEAM));
    server.on("GET", &url, |_| Reply::text(200, "\"ABC123\""));
    assert_eq!(
        team_join_code(&client, TEAM, reqwest::Method::GET)
            .await
            .unwrap()
            .as_deref(),
        Some("ABC123")
    );
    let g = &server.requests_to(&url)[0];
    bearer(g);
    assert_eq!(g.header("content-type"), None);

    server.json("PUT", &url, 200, json!({"value": {"joinCode": "NEW1"}}));
    assert_eq!(
        team_join_code(&client, TEAM, reqwest::Method::PUT)
            .await
            .unwrap()
            .as_deref(),
        Some("NEW1")
    );
    let p = &server.requests_to(&url)[1];
    assert_eq!(p.header("content-type"), Some("application/json"));
    assert!(p.body.is_empty());

    server.on("DELETE", &url, |_| Reply::status(204));
    assert_eq!(
        team_join_code(&client, TEAM, reqwest::Method::DELETE)
            .await
            .unwrap(),
        None
    );
    server.on("GET", &url, |_| Reply::status(404));
    assert_eq!(
        team_join_code(&client, TEAM, reqwest::Method::GET)
            .await
            .unwrap(),
        None
    );
    server.on("GET", &url, |_| Reply::text(200, "null"));
    assert_eq!(
        team_join_code(&client, TEAM, reqwest::Method::GET)
            .await
            .unwrap(),
        None
    );
    server.on("GET", &url, |_| Reply::text(500, "nope"));
    let e = err(team_join_code(&client, TEAM, reqwest::Method::GET)
        .await
        .unwrap_err());
    assert!(e.contains("Team code: 500") && e.contains("nope"), "{e}");
}

#[tokio::test]
async fn channel_moderation_settings_are_read_and_written() {
    let (server, client) = start();
    server.json(
        "GET",
        &thread(CH),
        200,
        json!({"properties": {"channelSettings": "{\"postPermissions\":1,\"allowReplies\":1,\"allowBotsPost\":0}"}}),
    );
    let s = channel_settings(&client, CH).await.unwrap();
    assert!(s.moderated());
    assert!(!s.replies && s.pins && !s.bots && s.connectors);
    server.json("GET", &thread(CH), 200, json!({"properties": {}}));
    assert_eq!(
        channel_settings(&client, CH).await.unwrap(),
        ChannelSettings::default()
    );

    let put = format!("{}/properties", thread(CH));
    server.on("PUT", &put, |_| Reply::status(200));
    set_channel_settings(&client, CH, &s).await.unwrap();
    let r = &server.requests_to(&put)[0];
    skype(r);
    assert_eq!(r.query("name").as_deref(), Some("channelSettings"));
    assert_eq!(
        r.json(),
        json!({"channelSettings": "{\"allowReplies\":1,\"allowPinPosts\":0,\"allowBotsPost\":0,\"allowConnectorsPost\":1,\"postPermissions\":1}"})
    );
    server.on("PUT", &put, |_| Reply::status(403));
    assert!(set_channel_settings(&client, CH, &s).await.is_err());
}

#[tokio::test]
async fn moderators_and_owners_are_named_from_graph() {
    let (server, client) = start();
    let members = format!("{}/members", thread(CH));
    server.json(
        "GET",
        &members,
        200,
        json!({"members": [
            {"id": format!("8:orgid:{OID1}")},
            {"id": format!("8:orgid:{OID2}")},
            {"id": "8:orgid:not-a-guid"},
            {"role": "User"}
        ]}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/users/{OID1}"),
        200,
        json!({"displayName": "Mo", "mail": "mo@x.test", "userPrincipalName": "mo@y.test"}),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/users/{OID2}"),
        200,
        json!({"displayName": "Ola", "mail": null, "userPrincipalName": "ola@y.test"}),
    );
    let got = channel_moderators(&client, CH).await.unwrap();
    assert_eq!(got.len(), 3);
    assert_eq!(
        (got[0].name.as_str(), got[0].mail.as_str()),
        ("Mo", "mo@x.test")
    );
    assert_eq!(
        (got[1].name.as_str(), got[1].mail.as_str()),
        ("Ola", "ola@y.test")
    );
    assert_eq!(got[2].mri, "8:orgid:not-a-guid");
    assert_eq!(got[2].name, "");
    let m = &server.requests_to(&members)[0];
    skype(m);
    assert_eq!(m.query("filterOnIsModerator").as_deref(), Some("true"));
    assert_eq!(m.query("pageSize").as_deref(), Some("100"));
    let g = &server.requests_to(&format!("{GRAPH}/users/{OID1}"))[0];
    assert_eq!(g.header("authorization"), Some("Bearer test-graph"));
    assert_eq!(
        g.query("$select").as_deref(),
        Some("displayName,mail,userPrincipalName")
    );
    // Only two Graph reads: the id that isn't a GUID isn't asked for.
    assert_eq!(server.requests_to(GRAPH).len(), 2);

    // Owners: Admin members; a Graph failure leaves the name empty.
    server.json(
        "GET",
        &format!("{}/members", thread(TEAM)),
        200,
        json!({"members": [{"id": format!("8:orgid:{OID1}"), "role": "Admin"}]}),
    );
    server.json("GET", &format!("{GRAPH}/users/{OID1}"), 404, json!({}));
    let owners = team_owners(&client, TEAM).await.unwrap();
    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].name, "");
    let o = &server.requests_to(&format!("{}/members", thread(TEAM)))[0];
    assert_eq!(o.query("selectMemberRoles").as_deref(), Some("Admin"));
    server.json("GET", &members, 500, json!({}));
    assert!(channel_moderators(&client, CH).await.is_err());
}

#[tokio::test]
async fn profile_search_reads_people_with_their_alias() {
    let (server, client) = start();
    let url = format!("{UPS}/api/v1.0/teams/{}/users/profilesearch", enc(TEAM));
    server.json(
        "POST",
        &url,
        200,
        json!([
            {"mri": "8:orgid:z", "displayName": "Zed", "email": "z@x.test", "userPrincipalName": "zed@x.test", "jobTitle": "Eng"},
            {"mri": "8:orgid:y", "userPrincipalName": "noat", "jobTitle": "Ops"},
            {"displayName": "No id"}
        ]),
    );
    let got = search_team_members(&client, TEAM, "ze").await.unwrap();
    assert_eq!(
        got,
        [
            ModerationPerson {
                mri: "8:orgid:z".into(),
                name: "Zed".into(),
                mail: "z@x.test".into(),
                detail: "(ZED) Eng".into(),
            },
            ModerationPerson {
                mri: "8:orgid:y".into(),
                detail: "Ops".into(),
                ..Default::default()
            }
        ]
    );
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(r.header("x-ms-client-type"), Some("web"));
    assert_eq!(r.query("top").as_deref(), Some("100"));
    assert_eq!(r.query("enableGuest").as_deref(), Some("false"));
    assert_eq!(r.query("includeBots").as_deref(), Some("false"));
    assert_eq!(r.json(), json!({"keyword": "ze"}));
    server.json("POST", &url, 429, json!({}));
    assert!(search_team_members(&client, TEAM, "ze").await.is_err());
}

#[tokio::test]
async fn mention_people_are_members_or_search_results_by_name() {
    let (server, client) = start();
    let me = client.self_mri().unwrap();
    let ch = "19:mentions@thread.tacv2";
    assert!(
        err(mention_people(&client, "8:orgid:x", "").await.unwrap_err()).contains("Not a channel")
    );
    server.json(
        "GET",
        &format!("{}/members", thread(ch)),
        200,
        json!({"members": [{"id": me}, {"id": "8:orgid:b"}, {"id": "28:bot"}, {"id": "8:orgid:a"}]}),
    );
    let profiles = format!("{MT}/beta/users/fetchShortProfile");
    server.json(
        "POST",
        &profiles,
        200,
        json!({"value": [
            {"mri": "8:orgid:b", "displayName": "bob", "email": "b@x.test"},
            {"mri": "8:orgid:a", "displayName": "Alice", "emailsInfo": [{"address": "a@x.test"}]},
            {"displayName": "no mri"}
        ]}),
    );
    let got = mention_people(&client, ch, "  ").await.unwrap();
    assert_eq!(
        got,
        [
            json!({"mri": "8:orgid:a", "name": "Alice", "mail": "a@x.test"}),
            json!({"mri": "8:orgid:b", "name": "bob", "mail": "b@x.test"}),
        ]
    );
    assert_eq!(
        server.requests_to(&profiles)[0].json(),
        json!(["8:orgid:b", "8:orgid:a"])
    );
    let m = &server.requests_to(&thread(ch))[0];
    assert_eq!(m.query("pageSize").as_deref(), Some("100"));

    // A failed profile read is an error.
    server.json("POST", &profiles, 500, json!({}));
    assert!(mention_people(&client, ch, "").await.is_err());

    // Typed: the profile search with guests, without you or bots.
    let search = format!("{UPS}/api/v1.0/teams/{}/users/profilesearch", enc(ch));
    let me2 = me.clone();
    server.on("POST", &search, move |_| {
        Reply::json(
            200,
            json!([
                {"mri": me2, "displayName": "Me"},
                {"mri": "28:x", "displayName": "Bot"},
                {"mri": "8:orgid:z", "displayName": "Zed", "email": "z@x.test"},
                {"mri": "8:orgid:y", "displayName": "amy"}
            ]),
        )
    });
    let got = mention_people(&client, ch, " am ").await.unwrap();
    assert_eq!(
        got,
        [
            json!({"mri": "8:orgid:y", "name": "amy", "mail": ""}),
            json!({"mri": "8:orgid:z", "name": "Zed", "mail": "z@x.test"}),
        ]
    );
    let s = &server.requests_to(&search)[0];
    assert_eq!(s.query("top").as_deref(), Some("15"));
    assert_eq!(s.query("enableGuest").as_deref(), Some("true"));
    assert_eq!(s.json(), json!({"keyword": "am"}));
}

#[tokio::test]
async fn mention_people_of_an_empty_roster_ask_nothing_more() {
    let (server, client) = start();
    let me = client.self_mri().unwrap();
    let ch = "19:mentions-empty@thread.skype";
    server.json(
        "GET",
        &format!("{}/members", thread(ch)),
        200,
        json!({"members": [{"id": me}, {"id": "28:bot"}]}),
    );
    assert!(mention_people(&client, ch, "").await.unwrap().is_empty());
    assert!(server.requests_to(MT).is_empty());
}

#[tokio::test]
async fn mention_channels_are_read_from_the_team_thread_and_kept() {
    let (server, client) = start();
    assert!(
        err(mention_channels(&client, "19:x@unq.gbl.spaces", false)
            .await
            .unwrap_err())
        .contains("Not a team")
    );
    let team = "19:mention-team@thread.tacv2";
    let me = client.self_mri().unwrap();
    server.json(
        "GET",
        &thread(team),
        200,
        json!({
            "members": [{"id": me, "role": "Admin"}],
            "properties": {
                "topicThreadTopic": "Main",
                "topics": "[{\"id\":\"19:b\",\"name\":\"B\"},{\"id\":\"19:a\",\"name\":\"A\"},{\"id\":\"19:c\",\"name\":\"C\",\"isdeleted\":true}]",
                "channelCapabilities": "{\"hasOwningTeamAccess\":false}"
            }
        }),
    );
    let v = mention_channels(&client, team, false).await.unwrap();
    assert_eq!(
        v,
        json!({"team": true, "channel": true, "general": "Main",
               "channels": [{"id": "19:a", "name": "A"}, {"id": "19:b", "name": "B"}],
               "owningTeamAccess": false})
    );
    skype(&server.requests_to(&thread(team))[0]);
    // Kept a minute: the second ask sends nothing.
    let again = mention_channels(&client, team, true).await.unwrap();
    assert_eq!(again["channels"], v["channels"]);
    assert_eq!(server.requests_to(&thread(team)).len(), 1);
    // An unreadable thread is an error.
    let other = "19:mention-team-down@thread.tacv2";
    server.json("GET", &thread(other), 503, json!({}));
    assert!(mention_channels(&client, other, false).await.is_err());
}

#[tokio::test]
async fn moderators_are_added_and_removed_in_one_roster_update() {
    let (server, client) = start();
    let url = format!("{}/members", thread(CH));
    server.on("PUT", &url, |_| Reply::status(200));
    set_moderators(&client, CH, &[], &[]).await.unwrap();
    assert!(sent(&server).is_empty());
    set_moderators(&client, CH, &["8:orgid:a".into()], &["8:orgid:b".into()])
        .await
        .unwrap();
    let r = &server.requests_to(&url)[0];
    skype(r);
    assert_eq!(
        r.json(),
        json!({"members": [{"id": "8:orgid:a", "isModerator": true, "expiration": 0},
                           {"id": "8:orgid:b", "isModerator": false}]})
    );
    server.on("PUT", &url, |_| Reply::status(403));
    assert!(
        set_moderators(&client, CH, &["8:orgid:a".into()], &[])
            .await
            .is_err()
    );
}

#[tokio::test]
async fn add_member_candidates_are_searched_and_groups_expanded() {
    let (server, client) = start();
    let url = format!("{MT}/beta/users/searchV2");
    server.json(
        "POST",
        &url,
        200,
        json!({"value": [
            {"objectId": OID1, "displayName": "Ann", "userPrincipalName": "ann@x.test", "mri": format!("8:orgid:{OID1}")},
            {"objectId": GROUP, "objectType": "Group", "displayName": "Grp", "mail": "grp@x.test"},
            {"objectId": OID2, "displayName": "Gus", "userPrincipalName": "gus_o.test#EXT#@x.test"},
            {"displayName": "no id"}
        ]}),
    );
    let got = search_add_candidates(&client, "an").await.unwrap();
    assert_eq!(got.len(), 3);
    assert_eq!(got[0].detail, "ANN");
    assert!(got[1].group && got[1].mri.is_empty() && got[1].detail == "grp@x.test");
    assert!(got[2].is_guest);
    assert_eq!(got[2].mri, format!("8:orgid:{OID2}"));
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(r.header("content-type"), Some("text/plain"));
    assert_eq!(r.text(), "an");
    assert_eq!(r.query("source").as_deref(), Some("addToTeam"));
    assert_eq!(r.query("enableGuest").as_deref(), Some("true"));
    server.json("POST", &url, 500, json!({}));
    assert!(search_add_candidates(&client, "an").await.is_err());

    // A group's people.
    assert!(err(group_people(&client, "nope").await.unwrap_err()).contains("Not a group"));
    let members = format!("{GRAPH}/groups/{GROUP}/transitiveMembers/microsoft.graph.user");
    server.json(
        "GET",
        &members,
        200,
        json!({"value": [
            {"id": OID1, "displayName": "Ann", "mail": "ann@x.test", "userPrincipalName": "ann@x.test"},
            {"id": OID2, "displayName": "Gus", "mail": null, "userPrincipalName": "gus#EXT#@x.test"},
            {"displayName": "no id"}
        ]}),
    );
    let got = group_people(&client, GROUP).await.unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0],
        AddCandidate {
            mri: format!("8:orgid:{OID1}"),
            object_id: OID1.into(),
            name: "Ann".into(),
            mail: "ann@x.test".into(),
            detail: "ANN".into(),
            group: false,
            is_guest: false,
        }
    );
    assert_eq!(got[1].mail, "gus#EXT#@x.test");
    assert!(got[1].is_guest);
    let g = &server.requests_to(&members)[0];
    assert_eq!(g.header("authorization"), Some("Bearer test-graph"));
    assert_eq!(g.query("$top").as_deref(), Some("999"));
}

#[tokio::test]
async fn team_members_are_added_with_roles_and_failures_counted() {
    let (server, client) = start();
    let mris = format!("{}/members", thread(TEAM));
    server.json(
        "GET",
        &mris,
        200,
        json!({"members": [{"id": "8:orgid:ABC"}, {"role": "x"}, {"id": "8:orgid:def"}]}),
    );
    assert_eq!(
        team_member_mris(&client, TEAM).await.unwrap(),
        ["8:orgid:abc", "8:orgid:def"]
    );
    assert_eq!(
        server.requests_to(&mris)[0].query("pageSize").as_deref(),
        Some("100")
    );

    let url = format!("{MT}/beta/teams/{}/bulkUpdateRoledMembers", enc(TEAM));
    assert_eq!(
        add_team_members(&client, TEAM, GROUP, &[]).await.unwrap(),
        AddOutcome::default()
    );
    assert!(server.requests_to(&url).is_empty());
    let users = vec![
        ("8:orgid:a".to_string(), 1u8),
        ("8:orgid:b".to_string(), 2u8),
    ];
    server.json(
        "PUT",
        &url,
        200,
        json!({"value": {"erroredMembers": [{"mri": "8:orgid:b"}]}}),
    );
    assert_eq!(
        add_team_members(&client, TEAM, GROUP, &users)
            .await
            .unwrap(),
        AddOutcome {
            added: 1,
            failed: 1
        }
    );
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(r.query("allowAsyncAddition").as_deref(), Some("true"));
    assert_eq!(
        r.json(),
        json!({"users": [{"mri": "8:orgid:a", "role": 1}, {"mri": "8:orgid:b", "role": 2}], "groupId": GROUP})
    );
    server.json("PUT", &url, 200, json!({"erroredMembers": []}));
    assert_eq!(
        add_team_members(&client, TEAM, GROUP, &users)
            .await
            .unwrap(),
        AddOutcome {
            added: 2,
            failed: 0
        }
    );
    server.on("PUT", &url, |_| Reply::text(202, ""));
    assert_eq!(
        add_team_members(&client, TEAM, GROUP, &users)
            .await
            .unwrap()
            .added,
        2
    );
    server.on("PUT", &url, |_| Reply::text(400, "bad users"));
    let e = err(add_team_members(&client, TEAM, GROUP, &users)
        .await
        .unwrap_err());
    assert!(
        e.contains("Add members: 400") && e.contains("bad users"),
        "{e}"
    );
}

#[tokio::test]
async fn guests_are_invited_to_the_team() {
    let (server, client) = start();
    let url = format!(
        "{MT}/beta/teams/{}/{}/inviteAndAddGuest",
        enc(TEAM),
        enc(GROUP)
    );
    server.on("PUT", &url, |_| Reply::status(200));
    invite_guest(&client, TEAM, GROUP, " g@out.test ", " Guest ")
        .await
        .unwrap();
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(
        r.json(),
        json!({"emailAddress": "g@out.test", "displayName": "Guest",
               "enableInviteTeamsNotification": true, "userType": "Guest"})
    );
    server.on("PUT", &url, |_| Reply::status(403));
    assert!(
        err(invite_guest(&client, TEAM, GROUP, "g@out.test", "G")
            .await
            .unwrap_err())
        .contains("Invite guest: 403")
    );
}

#[tokio::test]
async fn analytics_are_asked_for_a_channel_or_the_team() {
    let (server, client) = start();
    let team = format!("{MT}/beta/analytics/teams/{GROUP}");
    let reply = json!({"channels": [{"metrics": {"postMessages": {"value": 3,
        "timeSeries": [{"date": "2026-01-01", "value": 1}, {"date": "2026-01-02", "value": 2}]}}}],
        "startDate": "2026-01-01", "endDate": "2026-01-30", "errorCode": 2});
    server.json("GET", &team, 200, reply);
    let a = analytics(&client, GROUP, Some(CH), "LAST_THIRTY_DAYS")
        .await
        .unwrap();
    assert_eq!(
        (a.start.as_str(), a.end.as_str()),
        ("2026-01-01", "2026-01-30")
    );
    assert_eq!(a.metrics["postMessages"].value, Some(3.0));
    assert_eq!(a.metrics["postMessages"].series.len(), 2);
    let r = &server.requests_to(&team)[0];
    bearer(r);
    assert_eq!(
        r.path(),
        format!(
            "/api/mt/amer/beta/analytics/teams/{GROUP}/channels/{}/summary-timeseries",
            enc(CH)
        )
    );
    assert_eq!(r.header("x-ms-client-caller"), Some("tca-pc"));
    assert_eq!(r.query("timeperiod").as_deref(), Some("last-thirty-days"));
    assert_eq!(r.query("metric").as_deref(), Some("all"));
    assert_eq!(
        r.query("includeTimeseries").as_deref(),
        Some("activeUsers,postMessages,replyMessages,reactions,mentions,meetingsOrganized")
    );

    server.json(
        "GET",
        &team,
        200,
        json!({"teams": {"metrics": {"guests": {"value": 1}}}}),
    );
    let a = analytics(&client, GROUP, None, "whatever").await.unwrap();
    assert_eq!(a.metrics["guests"].value, Some(1.0));
    let r = &server.requests_to(&team)[1];
    assert_eq!(
        r.path(),
        format!("/api/mt/amer/beta/analytics/teams/{GROUP}/summary-timeseries")
    );
    assert_eq!(r.header("x-ms-client-caller"), Some("tca-pt"));
    assert_eq!(r.query("timeperiod").as_deref(), Some("last-seven-days"));
    assert!(r.query("includeTimeseries").unwrap().ends_with(",guests"));

    server.json("GET", &team, 200, json!({"errorCode": 5}));
    assert!(
        err(analytics(&client, GROUP, None, "x").await.unwrap_err()).contains("Analytics error 5")
    );
    server.json("GET", &team, 500, json!({}));
    assert!(err(analytics(&client, GROUP, None, "x").await.unwrap_err()).contains("Analytics"));
}

#[tokio::test]
async fn cross_team_analytics_page_with_the_cursor() {
    let (server, client) = start();
    let url = format!("{MT}/beta/analytics/me/teams/summary-timeseries");
    server.json(
        "GET",
        &url,
        200,
        json!({"teams": [{"id": GROUP, "displayName": "T", "privacy": 1,
            "metrics": {"activeUsers": {"value": 4, "timeSeries": [{"date": "d", "value": 4}]},
                        "postMessages": {"value": 2}}}],
            "paging": {"nextCursor": "next page"}, "startDate": "s", "endDate": "e"}),
    );
    let a = cross_team_analytics(&client, "last-ninety-days", "abc def")
        .await
        .unwrap();
    assert_eq!(a.next, "next page");
    assert_eq!(a.teams[0].privacy, "PRIVATE");
    assert_eq!(a.teams[0].active_users.value, Some(4.0));
    assert_eq!(a.teams[0].posts, Some(2.0));
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(r.header("x-ms-client-caller"), Some("tca-ct"));
    assert_eq!(r.query("nextCursor").as_deref(), Some("abc def"));
    assert_eq!(r.query("timeperiod").as_deref(), Some("last-ninety-days"));
    assert_eq!(r.query("pagesize").as_deref(), Some("40"));
    server.json("GET", &url, 200, json!({"errorCode": "Throttled"}));
    assert!(cross_team_analytics(&client, "x", "").await.is_err());
    server.json("GET", &url, 403, json!({}));
    assert!(cross_team_analytics(&client, "x", "").await.is_err());
}

#[tokio::test]
async fn private_channel_members_come_from_graph() {
    let (server, client) = start();
    assert!(channel_members(&client, "nope", CH).await.is_err());
    assert!(channel_members(&client, GROUP, "x").await.is_err());
    let url = format!("{GRAPH}/teams/{GROUP}/channels/{}/members", enc(CH));
    server.json(
        "GET",
        &url,
        200,
        json!({"value": [
            {"displayName": "Ow", "userId": OID1, "email": "o@x.test", "roles": ["owner"]},
            {"displayName": "Gu", "userId": OID2, "email": "g@x.test", "roles": ["guest"]},
            {"displayName": "Anon"}
        ]}),
    );
    let got = channel_members(&client, GROUP, CH).await.unwrap();
    assert_eq!(
        got[0],
        json!({"name": "Ow", "mri": format!("8:orgid:{OID1}"), "email": "o@x.test", "owner": true, "guest": false})
    );
    assert_eq!(got[1]["guest"], true);
    assert_eq!(got[2]["mri"], serde_json::Value::Null);
    assert_eq!(
        server.requests_to(&url)[0].header("authorization"),
        Some("Bearer test-graph")
    );
    server.json("GET", &url, 403, json!({}));
    assert!(channel_members(&client, GROUP, CH).await.is_err());
}

#[tokio::test]
async fn sharing_with_a_team_owner_sends_invitations() {
    let (server, client) = start();
    server.json("GET", &thread(CH), 200, private_thread());
    assert_eq!(channel_group(&client, CH).await.unwrap(), "OID:sub-g@t1");
    let url = format!("{PROV}/channels/{}/invitations", enc("OID:sub-g@t1"));
    server.json(
        "POST",
        &url,
        200,
        json!({"errors": [{"errorCode": "UserNotOwner"}, {"errorCode": 403}, {"x": 1}]}),
    );
    let got = share_with_team_owner(
        &client,
        CH,
        &[format!("8:orgid:{OID1}"), "8:orgid:bad".into()],
    )
    .await
    .unwrap();
    assert_eq!(got, ["UserNotOwner", "403"]);
    let r = &server.requests_to(&url)[0];
    bearer(r);
    assert_eq!(
        r.json(),
        json!({"channelGroupId": "OID:sub-g@t1", "userPrefixedIds": [format!("OID:{OID1}@t1")]})
    );
    // Nobody valid: not sent.
    assert!(
        err(share_with_team_owner(&client, CH, &["bad".into()])
            .await
            .unwrap_err())
        .contains("Pick a team owner")
    );
    assert_eq!(server.requests_to(&url).len(), 1);
    server.json("POST", &url, 500, json!({}));
    assert!(
        err(
            share_with_team_owner(&client, CH, &[format!("8:orgid:{OID1}")])
                .await
                .unwrap_err()
        )
        .contains("We couldn't send the invite")
    );
    // A standard channel can't be shared.
    server.json("GET", &thread(CH), 200, json!({"properties": {}}));
    assert!(channel_group(&client, CH).await.is_err());
}

#[tokio::test]
async fn sharing_with_your_own_team_links_it_and_stopping_unlinks() {
    let (server, client) = start();
    assert!(
        share_with_own_team(&client, CH, "nope", TEAM)
            .await
            .is_err()
    );
    assert!(share_with_own_team(&client, CH, GROUP, "x").await.is_err());
    assert!(stop_sharing_with_team(&client, CH, "nope").await.is_err());
    assert!(sent(&server).is_empty());
    server.json("GET", &thread(CH), 200, private_thread());
    let own = enc("OID:sub-g@t1");
    let link = format!("{PROV}/channels/{own}/linkedTeams");
    server.on("POST", &link, |_| Reply::status(200));
    share_with_own_team(&client, CH, GROUP, TEAM).await.unwrap();
    let r = &server.requests_to(&link)[0];
    bearer(r);
    assert_eq!(r.query("forceSync").as_deref(), Some("false"));
    assert_eq!(r.query("allowAllTeams").as_deref(), Some("true"));
    assert_eq!(
        r.json(),
        json!({"teamPrefixedId": format!("OID:{GROUP}@t1"), "teamThreadId": TEAM})
    );
    server.on("POST", &link, |_| Reply::status(409));
    assert!(
        err(share_with_own_team(&client, CH, GROUP, TEAM)
            .await
            .unwrap_err())
        .contains("Share channel")
    );

    let unlink = format!("{link}/{}", enc(&format!("OID:{GROUP}@t1")));
    server.on("DELETE", &unlink, |_| Reply::status(204));
    stop_sharing_with_team(&client, CH, GROUP).await.unwrap();
    bearer(&server.requests_to(&unlink)[0]);
    server.on("DELETE", &unlink, |_| Reply::status(404));
    assert!(
        err(stop_sharing_with_team(&client, CH, GROUP)
            .await
            .unwrap_err())
        .contains("Remove shared channel from team")
    );
}

#[tokio::test]
async fn shared_with_teams_and_sent_invites_are_read() {
    let (server, client) = start();
    assert!(shared_with_teams(&client, "x").await.is_err());
    let url = format!("{PROV}/channels/internal/{}/sharedWithTeams", enc(CH));
    server.json(
        "GET",
        &url,
        200,
        json!({"linkedTeams": [{"teamThreadId": TEAM, "isHostTeam": true}]}),
    );
    let v = shared_with_teams(&client, CH).await.unwrap();
    assert_eq!(v["linkedTeams"][0]["isHostTeam"], true);
    bearer(&server.requests_to(&url)[0]);
    server.json("GET", &url, 500, json!({}));
    assert!(err(shared_with_teams(&client, CH).await.unwrap_err()).contains("Shared with"));

    server.json("GET", &thread(CH), 200, private_thread());
    let inv = format!("{PROV}/channels/{}/invitations", enc("OID:sub-g@t1"));
    server.json("GET", &inv, 200, json!({"invitations": [{"id": "i1"}]}));
    let v = channel_invitations(&client, CH).await.unwrap();
    assert_eq!(v["invitations"][0]["id"], "i1");
    let r = &server.requests_to(&inv)[0];
    bearer(r);
    assert_eq!(r.header("content-type"), Some("application/json"));
    server.json("GET", &inv, 403, json!({}));
    assert!(err(channel_invitations(&client, CH).await.unwrap_err()).contains("Sent invites"));
}

#[tokio::test]
async fn channel_invitations_are_approved_denied_or_withdrawn() {
    let (server, client) = start();
    for bad in ["", "a/b", "a?b", "a#b"] {
        assert!(
            err(answer_channel_invitation(&client, CH, bad, "approve")
                .await
                .unwrap_err())
            .contains("Not an invitation")
        );
    }
    server.json("GET", &thread(CH), 200, private_thread());
    let base = format!("{PROV}/channels/{}/invitations/inv-1", enc("OID:sub-g@t1"));
    server.on("POST", &base, |_| Reply::status(200));
    server.on("DELETE", &base, |_| Reply::status(200));
    answer_channel_invitation(&client, CH, "inv-1", "approve")
        .await
        .unwrap();
    answer_channel_invitation(&client, CH, "inv-1", "deny")
        .await
        .unwrap();
    answer_channel_invitation(&client, CH, "inv-1", "remove")
        .await
        .unwrap();
    let r = server.requests_to(&base);
    assert_eq!(
        (r[0].method.as_str(), r[0].url.as_str()),
        ("POST", format!("{base}/approve").as_str())
    );
    assert_eq!(r[0].header("content-type"), Some("application/json"));
    assert_eq!(r[1].url, format!("{base}/deny"));
    assert_eq!(
        (r[2].method.as_str(), r[2].url.as_str()),
        ("DELETE", base.as_str())
    );
    bearer(&r[2]);
    assert!(
        err(answer_channel_invitation(&client, CH, "inv-1", "maybe")
            .await
            .unwrap_err())
        .contains("unknown")
    );
    assert_eq!(server.requests_to(&base).len(), 3);
    server.on("POST", &base, |_| Reply::status(410));
    assert!(
        err(answer_channel_invitation(&client, CH, "inv-1", "approve")
            .await
            .unwrap_err())
        .contains("Invitation")
    );
}

#[tokio::test]
async fn invitations_to_your_teams_are_read_accepted_or_declined() {
    let (server, client) = start();
    let list = format!("{PROV}/users/me/invitations");
    server.json(
        "GET",
        &list,
        200,
        json!({"invitations": [{"id": "inv-2", "state": "Sent",
            "channelInvitation": {"channelDisplayName": "Shared", "channelThreadId": "19:s@thread.tacv2",
                                  "channelOrganizationName": "Org", "channelPrefixedId": "OID:g@other-tenant"},
            "inviter": {"decoratedDisplayName": "Ivy (Org)"}, "inviterMri": "8:orgid:ivy",
            "systemExpirationDateTime": "2026-12-31"}]}),
    );
    let got = invitations(&client).await.unwrap();
    assert_eq!(
        got,
        [ChannelInvitation {
            id: "inv-2".into(),
            state: "Sent".into(),
            channel: "Shared".into(),
            channel_thread: "19:s@thread.tacv2".into(),
            organization: "Org".into(),
            channel_tenant: "other-tenant".into(),
            inviter: "Ivy (Org)".into(),
            inviter_mri: "8:orgid:ivy".into(),
            expires: "2026-12-31".into(),
        }]
    );
    let r = &server.requests_to(&list)[0];
    bearer(r);
    assert_eq!(r.header("content-type"), Some("application/json"));
    server.json("GET", &list, 500, json!({}));
    assert!(err(invitations(&client).await.unwrap_err()).contains("Pending invites"));

    assert!(answer_invitation(&client, "a/b", None).await.is_err());
    assert!(
        err(answer_invitation(&client, "inv-2", Some("team"))
            .await
            .unwrap_err())
        .contains("Pick a team")
    );
    let inv = format!("{list}/inv-2");
    server.on("POST", &inv, |_| Reply::status(200));
    answer_invitation(&client, "inv-2", Some(TEAM))
        .await
        .unwrap();
    answer_invitation(&client, "inv-2", None).await.unwrap();
    let r = server.requests_to(&inv);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].url, format!("{inv}/accept"));
    assert_eq!(r[0].json(), json!({"targetTeamThreadMri": TEAM}));
    bearer(&r[0]);
    assert_eq!(r[1].url, format!("{inv}/decline"));
    assert_eq!(r[1].header("content-type"), Some("application/json"));
    server.on("POST", &inv, |_| Reply::status(404));
    assert!(
        err(answer_invitation(&client, "inv-2", None).await.unwrap_err()).contains("Invitation")
    );
}

#[tokio::test]
async fn folding_a_team_saves_its_collapsed_property() {
    let (server, client) = start();
    let url = format!("{}/properties?name=collapsed", conv(TEAM));
    server.json("PUT", &conv(TEAM), 200, json!({}));
    set_team_collapsed(&client, TEAM, true).await.unwrap();
    set_team_collapsed(&client, TEAM, false).await.unwrap();
    let sent = server.requests_to(&conv(TEAM));
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].method, "PUT");
    assert!(sent[0].url.starts_with(&url), "{}", sent[0].url);
    assert_eq!(sent[0].json(), json!({"collapsed": "true"}));
    assert_eq!(sent[1].json(), json!({"collapsed": "false"}));
}

/// A legacy team (GitHub #614): its thread ends in `@thread.skype`. Hide
/// all channels, Leave team and its General's Hide each reach the service
/// for it, and a refusal is an error (the desktop then says so).
#[tokio::test]
async fn a_legacy_teams_hide_all_leave_and_general_hide_reach_the_service() {
    const LEGACY: &str = "19:0123456789abcdef0123456789abcdef@thread.skype";
    let (server, client) = start();

    let hide = format!("{PROV}/team/{}/hide", enc(LEGACY));
    server.on("PUT", &hide, |_| Reply::status(200));
    hide_all_channels(&client, LEGACY).await.unwrap();
    bearer(&server.requests_to(&hide)[0]);
    server.on("PUT", &hide, |_| Reply::status(403));
    assert!(
        err(hide_all_channels(&client, LEGACY).await.unwrap_err()).contains("Hide all channels")
    );

    let members = format!("{MT}/beta/teams/{}/members", enc(LEGACY));
    server.json("PUT", &members, 200, json!({}));
    assert_eq!(leave_team(&client, LEGACY, GROUP).await.unwrap(), None);
    let r = server.requests_to(&members).pop().unwrap().json();
    assert_eq!(r["updateType"], "DemotedAndLeft");
    assert_eq!(r["groupId"], GROUP);

    let me = client.self_mri().unwrap();
    let member = format!(
        "{}/members/{}",
        thread(LEGACY),
        super::super::path_segment(&me)
    );
    server.on("PUT", &conv(LEGACY), |_| Reply::status(200));
    server.on("PUT", &member, |_| Reply::status(200));
    set_hidden(&client, LEGACY, true, true).await.unwrap();
    assert_eq!(
        server.requests_to(&member)[0].json(),
        json!({"interest": "NotInterested"})
    );
    assert!(
        sent(&server)
            .iter()
            .any(|r| r.url.starts_with(&conv(LEGACY))
                && r.json() == json!({"isGeneralChannelFavorite": "false"})),
        "General's favourite written for the legacy team"
    );
}
