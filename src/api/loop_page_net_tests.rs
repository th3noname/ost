// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Loop host's calls against the test server (TASK-0532): its tokens,
//! where pages and compose components are made, their links, access and
//! shared locations, plus the parsers' remaining cases.

use super::*;
use crate::test_support::{ME_OID, MockServer, Reply, TENANT};

const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";

/// Azure AD's token endpoint, minting "minted <resource>" for whatever
/// resource is asked (the same value every time, so the process-wide
/// token caches never hand a test another's token).
fn mint(server: &MockServer) {
    server.on("POST", "https://login.microsoftonline.com/", |req| {
        let scope = url::form_urlencoded::parse(&req.body)
            .find(|(k, _)| k == "scope")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default();
        let resource = scope.split_whitespace().next().unwrap_or_default();
        Reply::json(
            200,
            json!({"access_token": format!("minted {resource}"), "token_type": "Bearer", "expires_in": 3600}),
        )
    });
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn err_text<T: std::fmt::Debug>(r: Result<T>) -> String {
    format!("{:#}", r.expect_err("expected an error"))
}

// ----------------------------------------------------------------- tokens

#[test]
fn token_resources_refuse_ports_schemes_and_take_augloops_root() {
    assert_eq!(
        token_resource(&strings(&["https://x.sharepoint.com:8443/a"])),
        None
    );
    assert_eq!(
        token_resource(&strings(&["ftp://x.sharepoint.com/a"])),
        None
    );
    // Blank scopes are skipped; the same resource twice is one.
    assert_eq!(
        token_resource(&strings(&["  ", "user.read", "Mail.Read"])).as_deref(),
        Some("https://graph.microsoft.com/.default")
    );
    assert_eq!(
        token_resource(&strings(&["https://AugLoop.office.com/x"])).as_deref(),
        Some("https://augloop.office.com/.default")
    );
    assert_eq!(
        token_resource(&strings(&["https://graph.microsoft.com/User.Read"])).as_deref(),
        Some("https://graph.microsoft.com/.default")
    );
    assert_eq!(token_resource(&strings(&[""])), None);
}

#[tokio::test]
async fn loop_tokens_are_minted_kept_and_renewed_when_loop_asks() {
    let server = MockServer::start();
    let _client = server.sign_in();
    server.sequence(
        "POST",
        "https://login.microsoftonline.com/",
        vec![
            Reply::json(200, json!({"access_token": "loop-1", "expires_in": 3600})),
            Reply::json(200, json!({"access_token": "loop-2", "expires_in": 3600})),
        ],
    );
    let scopes = strings(&["https://ostc-lp-token.sharepoint.com/files.readwrite.all"]);
    assert_eq!(
        token(&scopes, false).await.unwrap(),
        ("loop-1".to_string(), false)
    );
    // Kept in memory: no second mint.
    assert_eq!(
        token(&scopes, false).await.unwrap(),
        ("loop-1".to_string(), true)
    );
    let mints = server.requests_to("https://login.microsoftonline.com/");
    assert_eq!(mints.len(), 1);
    let form: HashMap<String, String> = url::form_urlencoded::parse(&mints[0].body)
        .into_owned()
        .collect();
    assert_eq!(
        form["scope"],
        "https://ostc-lp-token.sharepoint.com/.default offline_access"
    );
    assert_eq!(form["grant_type"], "refresh_token");
    assert_eq!(form["refresh_token"], "test-refresh");

    // Loop's forceRefresh mints a new one, which is then the kept one.
    assert_eq!(
        token(&scopes, true).await.unwrap(),
        ("loop-2".to_string(), false)
    );
    assert_eq!(
        token(&scopes, false).await.unwrap(),
        ("loop-2".to_string(), true)
    );
    // Sign-out forgets Loop's tokens: the next one comes from the sign-in's
    // own kept token, not from Loop's memory.
    clear();
    assert_eq!(
        token(&scopes, false).await.unwrap(),
        ("loop-2".to_string(), false)
    );
    assert_eq!(
        server
            .requests_to("https://login.microsoftonline.com/")
            .len(),
        2
    );

    let refused = token(&strings(&["https://evil.example/x"]), false).await;
    assert!(err_text(refused).contains("doesn't give tokens"));
}

// --------------------------------------------------------------- settings

#[test]
fn kinds_name_their_pages_and_settings_categories() {
    let all = [
        (
            "channelPages",
            Kind::ChannelPage,
            "channelPages",
            "channelPages",
        ),
        (
            "meetingNotes",
            Kind::MeetingNotes,
            "meetingNotes",
            "fluidThread",
        ),
        (
            "calendarNotes",
            Kind::CalendarNotes,
            "calendarNotes",
            "calendar",
        ),
        ("compose", Kind::Compose, "compose", "messaging"),
        ("message", Kind::Message, "message", "messaging"),
        ("fluidThread", Kind::ChatNotes, "fluidThread", "fluidThread"),
        ("anything", Kind::ChatNotes, "fluidThread", "fluidThread"),
    ];
    for (s, kind, name, category) in all {
        assert_eq!(Kind::parse(s), kind, "{s}");
        assert_eq!(kind.name(), name);
        assert_eq!(kind.category(), category);
    }
    // A chat's (and a meeting's) notes: Teams' fluidThread defaults.
    for kind in [Kind::ChatNotes, Kind::MeetingNotes] {
        let d = category_defaults(kind);
        assert_eq!(d["sizeLimitValueBytes"], 6291456);
        assert_eq!(d["viewProperties"]["viewType"], "Small");
        assert_eq!(d["startInPostCriticalEnabled"], true);
    }
    // Messaging's settings taken as ECS gives them, a non-object ignored.
    assert_eq!(
        fluid_settings_from(Some(&json!("nope")), None, Kind::Compose),
        json!({})
    );
    assert_eq!(
        fluid_settings_from(
            Some(&json!({"a": 1})),
            Some(&json!({"b": 2})),
            Kind::Message
        ),
        // (In the app both are messaging's own `fluid`, so nothing changes.)
        json!({"a": 1, "b": 2})
    );
}

#[tokio::test]
async fn host_config_names_the_user_host_and_settings() {
    let server = MockServer::start();
    let client = server.sign_in();
    let c = host_config(&client, Kind::ChannelPage);
    assert_eq!(c["kind"], "channelPages");
    assert_eq!(c["user"], json!({"oid": ME_OID, "tid": TENANT}));
    assert_eq!(c["hostName"], HOST_NAME);
    assert_eq!(c["hostAppPlatform"], "Desktop");
    assert_eq!(c["locale"], "en-us");
    assert_eq!(c["sessionId"], crate::api::app_host::session_id());
    assert!(c["audience"].as_str().is_some_and(|a| !a.is_empty()));
    assert_eq!(c["policy"]["connectedExperiences"], true);
    for k in [
        "enableDefaultPolicyValue",
        "allowFluidCollaborate",
        "enableFluidThread",
    ] {
        assert!(c["policy"][k].is_boolean(), "{k}");
    }
    // The page's own view properties, whatever ECS says about messaging.
    assert_eq!(
        c["fluidSettings"]["viewProperties"]["layoutMode"],
        "fixedByHost"
    );
    assert_eq!(
        host_config(&client, Kind::Compose)["kind"],
        json!("compose")
    );
}

// ------------------------------------------------------- where pages go

/// The tenant's SharePoint host as the code finds it (kept process-wide
/// once found, so a test asks it rather than assuming its own).
async fn sp_host(server: &MockServer, client: &TeamsClient) -> String {
    server.json(
        "GET",
        &format!("{GRAPH}/sites/root"),
        200,
        json!({"siteCollection": {"hostname": "contoso.sharepoint.com"}}),
    );
    let host = crate::api::app_host::sharepoint_host(client).await;
    assert!(host.ends_with(".sharepoint.com"), "{host}");
    host
}

fn thread_props(server: &MockServer, folder: Value) {
    server.json(
        "GET",
        &format!("{CHAT}/v1/threads/"),
        200,
        json!({"id": "19:x", "properties": {"channelDocsFolderRelativeUrl": folder}}),
    );
}

#[tokio::test]
async fn a_channel_page_goes_to_the_channels_folder_in_its_library() {
    let server = MockServer::start();
    let client = server.sign_in();
    let host = sp_host(&server, &client).await;
    thread_props(
        &server,
        json!("/sites/OSTTestTeam/Shared Documents/OST test channel"),
    );
    let drive_route = format!("{GRAPH}/sites/{host}:/sites/OSTTestTeam:/drive");
    server.json(
        "GET",
        &drive_route,
        200,
        json!({"id": "b!lib", "webUrl": format!("https://{host}/sites/OSTTestTeam/Shared%20Documents")}),
    );
    let t = channel_page_target(&client, "19:abc123@thread.tacv2")
        .await
        .unwrap();
    assert_eq!(
        t,
        PageTarget {
            site_url: format!("https://{host}/sites/OSTTestTeam"),
            drive_id: "b!lib".into(),
            file_path: "OST test channel".into(),
        }
    );
    let thread = &server.requests_to(&format!("{CHAT}/v1/threads/"))[0];
    assert!(thread.path().contains("abc123"), "{}", thread.url);
    assert_eq!(thread.query("view").as_deref(), Some("msnp24Equivalent"));
    assert_eq!(
        thread.header("authentication"),
        Some("skypetoken=test-skype")
    );
    let drive = &server.requests_to(&drive_route)[0];
    assert_eq!(drive.header("authorization"), Some("Bearer test-graph"));
    assert_eq!(drive.query("$select").as_deref(), Some("id,webUrl"));

    // A channel's compose component goes to the same place.
    assert_eq!(
        compose_target(&client, "19:abc123@thread.tacv2")
            .await
            .unwrap(),
        t
    );
}

#[tokio::test]
async fn a_channel_page_target_says_what_is_missing() {
    let server = MockServer::start();
    let client = server.sign_in();
    let host = sp_host(&server, &client).await;
    let channel = "19:abc123@thread.tacv2";

    assert!(err_text(channel_page_target(&client, "not-a-thread").await).contains("conversation"));

    thread_props(&server, Value::Null);
    assert!(err_text(channel_page_target(&client, channel).await).contains("no files folder"));

    thread_props(&server, json!("/Shared Documents/X"));
    assert!(
        err_text(channel_page_target(&client, channel).await)
            .contains("The channel's files folder")
    );

    thread_props(&server, json!("/sites/T/Shared Documents/C"));
    let drive_route = format!("{GRAPH}/sites/{host}:/sites/T:/drive");
    server.json("GET", &drive_route, 200, json!({"id": "b!lib"}));
    assert!(err_text(channel_page_target(&client, channel).await).contains("The site's library"));

    server.json(
        "GET",
        &drive_route,
        200,
        json!({"webUrl": format!("https://{host}/sites/T/Shared%20Documents")}),
    );
    assert!(err_text(channel_page_target(&client, channel).await).contains("The site's library"));

    server.json(
        "GET",
        &drive_route,
        200,
        json!({"id": "b!lib", "webUrl": format!("https://{host}/sites/T/Other")}),
    );
    assert!(
        err_text(channel_page_target(&client, channel).await)
            .contains("isn't in its site's library")
    );

    server.json("GET", &drive_route, 503, json!({"error": "down"}));
    assert!(err_text(channel_page_target(&client, channel).await).contains("503"));
}

#[tokio::test]
async fn a_chat_compose_component_goes_to_your_chat_files() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/me/drive"),
        200,
        json!({"id": "b!me", "webUrl": "https://contoso-my.sharepoint.com/personal/test_user/Documents"}),
    );
    let t = compose_target(&client, "19:chat@thread.v2").await.unwrap();
    assert_eq!(
        t,
        PageTarget {
            site_url: "https://contoso-my.sharepoint.com/personal/test_user".into(),
            drive_id: "b!me".into(),
            file_path: CHAT_FILES_FOLDER.into(),
        }
    );
    let sent = &server.requests_to(&format!("{GRAPH}/me/drive"))[0];
    assert_eq!(sent.query("$select").as_deref(), Some("id,webUrl"));

    server.json(
        "GET",
        &format!("{GRAPH}/me/drive"),
        200,
        json!({"id": "b!me", "webUrl": "https://contoso.sharepoint.com/sites/x"}),
    );
    assert!(err_text(compose_target(&client, "19:chat@thread.v2").await).contains("Your OneDrive"));
    server.json(
        "GET",
        &format!("{GRAPH}/me/drive"),
        200,
        json!({"webUrl": "https://contoso-my.sharepoint.com/personal/test_user/Documents"}),
    );
    assert!(err_text(compose_target(&client, "19:chat@thread.v2").await).contains("Your OneDrive"));
}

// ----------------------------------------------------- compose components

#[tokio::test]
async fn a_compose_link_is_sharepoints_organization_link_with_the_nav() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let host = "ostc-lp-link.sharepoint.com";
    let route = format!("https://{host}/_api/v2.1/drives/b!d1/items/01ITEM/createLink");
    server.json(
        "POST",
        &route,
        200,
        json!({"shareId": "share-1", "link": {"webUrl": format!("https://{host}/:fl:/g/E1"),
            "localizedDescription": "People in Contoso with the link can edit"}}),
    );
    let got = compose_link(
        &client,
        "b!d1",
        "01ITEM",
        &format!("https://{host}/:fl:/g/page.loop?nav=abc"),
    )
    .await
    .unwrap();
    assert_eq!(
        got,
        (
            format!("https://{host}/:fl:/g/E1?nav=abc"),
            "People in Contoso with the link can edit".to_string(),
            "share-1".to_string()
        )
    );
    let sent = &server.requests_to(&route)[0];
    assert_eq!(
        sent.json(),
        json!({"type": "edit", "scope": "organization"})
    );
    assert_eq!(
        sent.header("authorization").map(str::to_string),
        Some(format!("Bearer minted https://{host}/.default"))
    );
    assert!(server.requests_to(&format!("{GRAPH}/drives/")).is_empty());
}

#[tokio::test]
async fn a_compose_link_falls_back_to_graph() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let host = "ostc-lp-fallback.sharepoint.com";
    server.json(
        "POST",
        &format!("https://{host}/_api/"),
        500,
        json!({"error": "no"}),
    );
    let graph_route = format!("{GRAPH}/drives/b!d1/items/01ITEM/createLink");
    server.json(
        "POST",
        &graph_route,
        200,
        json!({"id": "perm-1", "link": {"webUrl": "https://x/:fl:/g/E2"}}),
    );
    let got = compose_link(&client, "b!d1", "01ITEM", &format!("https://{host}/p.loop"))
        .await
        .unwrap();
    assert_eq!(
        got,
        (
            "https://x/:fl:/g/E2".to_string(),
            String::new(),
            "perm-1".to_string()
        )
    );
    assert_eq!(server.requests_to(&format!("https://{host}/")).len(), 1);
    let sent = &server.requests_to(&graph_route)[0];
    assert_eq!(
        sent.json(),
        json!({"type": "edit", "scope": "organization"})
    );
    assert_eq!(sent.header("authorization"), Some("Bearer test-graph"));

    // Not SharePoint: Graph straight away; an answer without a link fails.
    server.json("POST", &graph_route, 200, json!({"id": "perm-2"}));
    let before = server.requests().len();
    assert!(
        err_text(compose_link(&client, "b!d1", "01ITEM", "https://example.com/p").await)
            .contains("The component's link")
    );
    assert_eq!(server.requests().len(), before + 1);
    server.json("POST", &graph_route, 403, json!({"error": "denied"}));
    assert!(err_text(compose_link(&client, "b!d1", "01ITEM", "not a link").await).contains("403"));

    // Ids that could change the path are refused before anything goes out.
    let before = server.requests().len();
    assert!(
        err_text(compose_link(&client, "b!d1/../x", "01ITEM", "https://x").await)
            .contains("Not a Loop component")
    );
    assert!(err_text(compose_link(&client, "b!d1", "", "https://x").await).contains("Not a Loop"));
    assert_eq!(server.requests().len(), before);
}

#[tokio::test]
async fn a_compose_file_is_named_by_its_sharepoint_ids() {
    let server = MockServer::start();
    let client = server.sign_in();
    let route = format!("{GRAPH}/drives/b!d1/items/01ITEM");
    server.json(
        "GET",
        &route,
        200,
        json!({"id": "01ITEM", "name": "Loop paragraph.loop", "sharepointIds": {
            "siteUrl": "https://contoso-my.sharepoint.com/personal/u", "listId": "list-1", "listItemUniqueId": "item-1"}}),
    );
    let (r, name) = compose_file_ref(&client, "b!d1", "01ITEM").await.unwrap();
    assert_eq!(
        (r.site.as_str(), r.list.as_str(), r.item.as_str()),
        (
            "https://contoso-my.sharepoint.com/personal/u",
            "list-1",
            "item-1"
        )
    );
    assert_eq!(name, "Loop paragraph.loop");
    assert_eq!(
        server.requests_to(&route)[0].query("$select").as_deref(),
        Some("id,name,sharepointIds")
    );

    server.json("GET", &route, 200, json!({"id": "01ITEM", "name": "x"}));
    assert!(
        err_text(compose_file_ref(&client, "b!d1", "01ITEM").await)
            .contains("The component's file")
    );
    server.json(
        "GET",
        &route,
        200,
        json!({"sharepointIds": {"siteUrl": "https://x", "listId": "", "listItemUniqueId": "i"}}),
    );
    assert!(
        err_text(compose_file_ref(&client, "b!d1", "01ITEM").await)
            .contains("The component's file")
    );
    assert!(err_text(compose_file_ref(&client, "b!d1", "a b").await).contains("Not a Loop"));
}

#[tokio::test]
async fn relinking_to_existing_access_uses_the_files_address_and_drops_the_old_link() {
    let server = MockServer::start();
    let client = server.sign_in();
    let item = format!("{GRAPH}/drives/b!d1/items/01ITEM");
    server.json(
        "GET",
        &item,
        200,
        json!({"id": "01ITEM", "webUrl": "https://contoso.sharepoint.com/sites/T/p.loop"}),
    );
    server.on("DELETE", &format!("{item}/permissions/"), |_| {
        Reply::status(204)
    });
    let got = compose_relink(
        &client,
        "b!d1",
        "01ITEM",
        "https://contoso.sharepoint.com/:fl:/s/T/old?nav=n1",
        "aaaa-1111",
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        got,
        (
            "https://contoso.sharepoint.com/sites/T/p.loop?nav=n1".to_string(),
            String::new()
        )
    );
    assert_eq!(
        server.requests_to(&item)[0].query("$select").as_deref(),
        Some("id,webUrl")
    );
    let deleted = server.requests_to(&format!("{item}/permissions/"));
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].method, "DELETE");
    assert!(deleted[0].path().ends_with("/permissions/aaaa-1111"));

    // A failed delete is only logged; an id that isn't one isn't sent.
    server.on("DELETE", &format!("{item}/permissions/"), |_| {
        Reply::status(500)
    });
    assert!(
        compose_relink(&client, "b!d1", "01ITEM", "https://x/c", "bbbb", None)
            .await
            .is_ok()
    );
    compose_relink(&client, "b!d1", "01ITEM", "https://x/c", "x/../y", None)
        .await
        .unwrap();
    compose_relink(&client, "b!d1", "01ITEM", "https://x/c", "", None)
        .await
        .unwrap();
    assert_eq!(server.requests_to(&format!("{item}/permissions/")).len(), 2);

    server.json("GET", &item, 200, json!({"id": "01ITEM"}));
    assert!(
        err_text(compose_relink(&client, "b!d1", "01ITEM", "https://x/c", "", None).await)
            .contains("The component's file")
    );
    assert!(
        err_text(compose_relink(&client, "b!/d1", "01ITEM", "https://x/c", "", None).await)
            .contains("Not a Loop component")
    );
}

#[tokio::test]
async fn relinking_with_a_chosen_link_makes_it_with_sharepoints_sharelink() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let site = "https://ostc-lp-relink.sharepoint.com/sites/T";
    let item = format!("{GRAPH}/drives/b!d1/items/01ITEM");
    server.json(
        "GET",
        &item,
        200,
        json!({"id": "01ITEM", "name": "p.loop", "sharepointIds": {"siteUrl": site, "listId": "{L1}", "listItemUniqueId": "{U1}"}}),
    );
    server.json(
        "POST",
        &format!("{site}/_api/"),
        200,
        json!({"d": {"ShareLink": {"sharingLinkInfo": {"Url": format!("{site}/:fl:/new"), "ShareId": "NEW-ID"}}}}),
    );
    server.on("DELETE", &format!("{item}/permissions/"), |_| {
        Reply::status(204)
    });
    let body = json!({"request": {"createLink": true, "settings": {"linkKind": 2}}});
    let got = compose_relink(
        &client,
        "b!d1",
        "01ITEM",
        "https://x/c?nav=n2",
        "new-id",
        Some(&body),
    )
    .await
    .unwrap();
    assert_eq!(
        got,
        (format!("{site}/:fl:/new?nav=n2"), "NEW-ID".to_string())
    );
    let share = &server.requests_to(&format!("{site}/_api/"))[0];
    assert!(share.url.contains("ShareLink"), "{}", share.url);
    assert_eq!(share.query("@a1").as_deref(), Some("'L1'"));
    assert_eq!(share.query("@a2").as_deref(), Some("'U1'"));
    assert_eq!(share.json(), body);
    assert_eq!(
        share.header("authorization").map(str::to_string),
        Some("Bearer minted https://ostc-lp-relink.sharepoint.com/.default".to_string())
    );
    // The old link was this one (any case): nothing deleted.
    assert!(
        server
            .requests_to(&format!("{item}/permissions/"))
            .is_empty()
    );

    // Another old link goes.
    compose_relink(
        &client,
        "b!d1",
        "01ITEM",
        "https://x/c",
        "OLD-ID",
        Some(&body),
    )
    .await
    .unwrap();
    let deleted = server.requests_to(&format!("{item}/permissions/"));
    assert_eq!(deleted.len(), 1);
    assert!(deleted[0].path().ends_with("/OLD-ID"));
}

#[tokio::test]
async fn discarding_and_renaming_a_compose_component() {
    let server = MockServer::start();
    let client = server.sign_in();
    let item = format!("{GRAPH}/drives/b!d1/items/01ITEM");
    server.on("DELETE", &item, |_| Reply::status(204));
    compose_discard(&client, "b!d1", "01ITEM").await.unwrap();
    let sent = server.requests_to(&item);
    assert_eq!(
        (sent[0].method.as_str(), sent[0].path()),
        ("DELETE", "/v1.0/drives/b!d1/items/01ITEM".to_string())
    );
    assert!(err_text(compose_discard(&client, "", "01ITEM").await).contains("Not a Loop"));
    server.on("DELETE", &item, |_| Reply::text(404, "gone"));
    assert!(err_text(compose_discard(&client, "b!d1", "01ITEM").await).contains("404"));

    server.on("PATCH", &item, |_| {
        Reply::json(200, json!({"id": "01ITEM"}))
    });
    compose_rename(&client, "b!d1", "01ITEM", "Plan: Q1", "", "Loop paragraph")
        .await
        .unwrap();
    let patch = server
        .requests_to(&item)
        .into_iter()
        .find(|r| r.method == "PATCH")
        .unwrap();
    assert_eq!(patch.json(), json!({"name": "Plan Q1.loop"}));
    assert_eq!(
        patch.query("@microsoft.graph.conflictBehavior").as_deref(),
        Some("rename")
    );
    assert_eq!(patch.header("authorization"), Some("Bearer test-graph"));

    // No name to give: Teams keeps its own, nothing is sent.
    let before = server.requests().len();
    compose_rename(&client, "b!d1", "01ITEM", " ", "", "Loop paragraph")
        .await
        .unwrap();
    assert!(
        err_text(compose_rename(&client, "b!d1", "0 1", "x", "", "y").await).contains("Not a Loop")
    );
    assert_eq!(server.requests().len(), before);
}

#[test]
fn file_names_cut_at_utf16_units_and_keep_other_characters() {
    assert_eq!(js_slice("a😀b", 1), "a");
    assert_eq!(js_slice("a😀b", 2), "a");
    assert_eq!(js_slice("a😀b", 3), "a😀");
    assert_eq!(js_slice("abc", 10), "abc");
    assert_eq!(vti("é_VTI_x_vti"), "évtix_vti");
    assert_eq!(
        compose_file_name("Plan 😀", "", "Loop paragraph").as_deref(),
        Some("Plan 😀.loop")
    );
    // Only forbidden characters: nothing left to name it by.
    assert_eq!(compose_file_name("<>?", "", "x"), None);
    assert_eq!(compose_file_name("LPT1", "", "x"), None);
}

// ------------------------------------------------- the component's header

/// A Loop link's driveItem lookup on Graph (`/shares/u!…/driveItem`).
fn shares(server: &MockServer, item: Value) {
    server.json("GET", &format!("{GRAPH}/shares/"), 200, item);
}

#[tokio::test]
async fn the_page_name_is_its_file_name_without_loop() {
    let server = MockServer::start();
    let client = server.sign_in();
    shares(&server, json!({"id": "01", "name": "Sprint plan.loop"}));
    assert_eq!(
        page_name(&client, "https://contoso.sharepoint.com/:fl:/g/p?nav=x")
            .await
            .unwrap(),
        "Sprint plan"
    );
    shares(&server, json!({"id": "01", "name": "notes.docx"}));
    assert!(
        page_name(&client, "https://contoso.sharepoint.com/p")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn access_reads_the_files_permissions_from_sharepoint() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let host = "ostc-lp-access.sharepoint.com";
    let link = format!("https://{host}/:fl:/g/E3");
    shares(
        &server,
        json!({"id": "01ITEM", "webUrl": format!("https://{host}/p.loop"), "parentReference": {"driveId": "b!d1"}}),
    );
    let perms = format!("https://{host}/_api/v2.1/drives/b!d1/items/01ITEM/permissions");
    server.json(
        "GET",
        &perms,
        200,
        json!({"value": [{"grantedTo": {"user": {"displayName": "OST Test 1", "email": "t1@x.com"}}, "link": {"scope": "anyone"}}]}),
    );
    let v = access(&client, &format!("{link}?nav=abc")).await.unwrap();
    assert_eq!(
        v,
        json!({"personas": [{"name": "OST Test 1", "email": "t1@x.com"}], "groups": [], "scope": "anyone"})
    );
    // The link without its query names the file.
    let lookup = &server.requests_to(&format!("{GRAPH}/shares/"))[0];
    assert_eq!(
        lookup.path(),
        format!(
            "/v1.0/shares/{}/driveItem",
            crate::api::drive::share_id(&link)
        )
    );
    assert_eq!(
        lookup.query("$select").as_deref(),
        Some("id,webUrl,parentReference")
    );
    assert_eq!(
        server.requests_to(&perms)[0]
            .header("authorization")
            .map(str::to_string),
        Some(format!("Bearer minted https://{host}/.default"))
    );

    server.json("GET", &perms, 403, json!({"error": "denied"}));
    assert!(access(&client, &link).await.is_err());
    shares(
        &server,
        json!({"id": "01ITEM", "webUrl": "https://example.com/p", "parentReference": {"driveId": "b!d1"}}),
    );
    assert!(err_text(access(&client, &link).await).contains("The component's site"));
    shares(
        &server,
        json!({"id": "01ITEM", "webUrl": format!("https://{host}/p.loop"), "parentReference": {"driveId": "b!d1/../x"}}),
    );
    assert!(err_text(access(&client, &link).await).contains("The component's file"));
    shares(&server, json!({"id": "01ITEM"}));
    assert!(err_text(access(&client, &link).await).contains("The component's site"));
}

#[tokio::test]
async fn the_link_description_is_the_widest_link_on_the_file() {
    let server = MockServer::start();
    let client = server.sign_in();
    shares(
        &server,
        json!({"id": "01ITEM", "webUrl": "https://x", "parentReference": {"driveId": "b!d1"}}),
    );
    let perms = format!("{GRAPH}/drives/b!d1/items/01ITEM/permissions");
    server.json(
        "GET",
        &perms,
        200,
        json!({"value": [{"link": {"scope": "users", "type": "view"}}, {"link": {"scope": "anonymous", "type": "edit", "localizedDescription": "Anyone with the link can edit"}}]}),
    );
    assert_eq!(
        link_description(&client, "https://contoso.sharepoint.com/:fl:/g/E?nav=1")
            .await
            .unwrap(),
        json!({"description": "Anyone with the link can edit", "scope": "anonymous", "edit": true})
    );
    assert_eq!(
        server.requests_to(&perms)[0].header("authorization"),
        Some("Bearer test-graph")
    );
    shares(
        &server,
        json!({"id": "01/ITEM", "parentReference": {"driveId": "b!d1"}}),
    );
    assert!(
        err_text(link_description(&client, "https://contoso.sharepoint.com/p").await)
            .contains("The component's file")
    );
}

#[test]
fn link_descriptions_rank_every_scope() {
    let one = |scope: &str| {
        link_description_from(
            &json!({"value": [{"link": {"scope": scope, "type": "view"}}, {"roles": ["owner"]}]}),
        )
    };
    assert_eq!(one("existingAccess")["scope"], "existingAccess");
    assert_eq!(one("anyone")["edit"], false);
    let v = link_description_from(&json!({"value": [
        {"link": {"scope": "other"}}, {"link": {"scope": "users"}}, {"link": {"scope": "organization"}}]}));
    assert_eq!(v["scope"], "organization");
    assert_eq!(link_description_from(&json!({})), json!({}));
}

#[test]
fn access_skips_nameless_people_and_ranks_link_scopes() {
    let v = access_from(&json!({"value": [
        {"grantedTo": {"user": {"email": ""}}},
        {"grantedTo": {"user": {"displayName": "Team members"}}},
        {"grantedToIdentities": [{"user": {"displayName": "Team members"}}, {"group": {}}], "link": {"scope": "users"}},
        {"link": {"scope": "anonymous"}}]}));
    assert_eq!(v["personas"], json!([]));
    assert_eq!(v["groups"], json!(["Team members"]));
    assert_eq!(v["scope"], "anonymous");
    assert_eq!(
        access_from(&json!({})),
        json!({"personas": [], "groups": [], "scope": ""})
    );
}

#[test]
fn shared_locations_name_mail_calendar_and_files() {
    let v = shared_locations_from(
        &json!({"sharing_history": [
            {"sharing_reference_url": "https://outlook/m1", "subject": "Mail subject", "participants": [{"display_name": ""}, {"display_name": "A"}]},
            {"sharing_medium": 0, "subject": "no address"},
            {"sharing_medium": 2, "sharing_reference_url": "https://outlook/c1", "subject": "Standup", "teams_name": "T"},
            {"sharing_medium": 6, "file": {"type": "Word", "title": "Doc"}, "sharing_reference_url": "https://x/d.docx"},
            {"sharing_medium": 6, "file": {"type": "Whiteboard", "title": "WB"}},
            {"sharing_medium": 6, "file": {"type": "Excel", "title": "XL"}},
            {"sharing_medium": 6}]}),
        "",
    );
    let p = v["places"].as_array().unwrap();
    let hl: Vec<(&str, &str, &str)> = p
        .iter()
        .map(|x| {
            (
                x["host"].as_str().unwrap(),
                x["location"].as_str().unwrap(),
                x["title"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        hl,
        [
            ("Outlook", "Email", "Mail subject"),
            ("Outlook", "Calendar", "Standup"),
            ("Word", "other", "Doc"),
            ("Whiteboard", "other", "WB"),
            ("other", "other", "XL"),
        ]
    );
    // With no address of yours, nobody is you; nameless people are left out.
    assert_eq!(p[0]["participants"], json!(["A"]));
    assert_eq!(p[0]["self"], "");
    assert_eq!(p[3]["url"], "");
    assert_eq!(
        shared_locations_from(&json!({}), "me@x"),
        json!({"places": []})
    );
}

#[tokio::test]
async fn shared_locations_ask_substrate_for_the_components_file() {
    use base64::Engine as _;
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let drive = format!(
        "b!{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode((0u8..48).collect::<Vec<u8>>())
    );
    shares(
        &server,
        json!({"id": "01ITEM", "parentReference": {"driveId": drive}}),
    );
    let route = "https://substrate.office.com/recommended/api/beta/loop/sharedlocations";
    server.json(
        "GET",
        route,
        200,
        json!({"sharing_history": [{"sharing_medium": 1, "sharing_reference_url": "https://teams/l/1",
            "participants": [{"display_name": "Test User", "smtp": "TEST.USER@example.test"}, {"display_name": "Other", "smtp": "o@x"}]}]}),
    );
    let v = shared_locations(&client, "https://contoso.sharepoint.com/:fl:/g/E?nav=1")
        .await
        .unwrap();
    assert_eq!(
        v,
        json!({"places": [{"host": "Teams", "location": "Chat", "title": "", "url": "https://teams/l/1", "participants": ["Other"], "self": "Test User"}]})
    );
    let sent = &server.requests_to(route)[0];
    let file_id = crate::api::recaps::canonical_recap_id(&drive, "01ITEM");
    assert!(file_id.starts_with("SPO_"));
    assert_eq!(sent.query("fileId"), Some(file_id));
    assert_eq!(sent.header("x-office-application"), Some("300"));
    assert_eq!(sent.header("x-office-platform"), Some("Web"));
    let anchor = format!("OID:{ME_OID}@{TENANT}");
    assert_eq!(sent.header("x-anchormailbox"), Some(anchor.as_str()));
    assert!(
        sent.header("client-request-id")
            .is_some_and(|id| id.len() == 36)
    );
    assert!(
        sent.header("authorization")
            .is_some_and(|a| a.starts_with("Bearer "))
    );
    let lookup = &server.requests_to(&format!("{GRAPH}/shares/"))[0];
    assert_eq!(
        lookup.query("$select").as_deref(),
        Some("id,parentReference")
    );

    server.json("GET", route, 500, json!({}));
    assert!(
        shared_locations(&client, "https://contoso.sharepoint.com/p")
            .await
            .is_err()
    );
    shares(&server, json!({"id": "01ITEM"}));
    assert!(
        err_text(shared_locations(&client, "https://contoso.sharepoint.com/p").await)
            .contains("The component's file")
    );
}
