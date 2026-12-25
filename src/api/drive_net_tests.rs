// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! OneDrive and SharePoint through the test server: what each call asks
//! Graph and SharePoint for, and how it reads the answers.

use super::*;
use crate::test_support::{MockServer, Reply, TENANT, signed_in_config};
use serde_json::{Value, json};

const G: &str = "https://graph.microsoft.com/v1.0";
const BETA: &str = "https://graph.microsoft.com/beta";
/// Your OneDrive's site, as `/me/drive`'s webUrl gives it.
const MY: &str = "https://contoso-my.sharepoint.com/personal/u_contoso_com";
const MY_HOST: &str = "https://contoso-my.sharepoint.com";
const GUID_A: &str = "0a1b2c3d-0000-4000-8000-00000000000a";
const GUID_B: &str = "0a1b2c3d-0000-4000-8000-00000000000b";
const GUID_C: &str = "0a1b2c3d-0000-4000-8000-00000000000c";
const GUID_D: &str = "0a1b2c3d-0000-4000-8000-00000000000d";

/// A client for an account of the test's own: the caches kept by account
/// (your OneDrive's site, minted tokens, libraries) start empty.
fn own_client(server: &MockServer) -> TeamsClient {
    let oid = uuid::Uuid::new_v4().to_string();
    let mut c = signed_in_config();
    c.set_identity(crate::identity::AccountIdentity::work(
        &oid,
        Some(TENANT.into()),
        Some("Test User".into()),
        Some(format!("u-{oid}@contoso.test")),
    ));
    server.sign_in_with(c)
}

/// `/me/drive` answering with your OneDrive at [`MY`], and Azure AD
/// minting SharePoint tokens.
fn my_onedrive(server: &MockServer) {
    server.json(
        "GET",
        &format!("{G}/me/drive?$select=webUrl"),
        200,
        json!({ "webUrl": format!("{MY}/Documents") }),
    );
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({ "access_token": "test-sp", "token_type": "Bearer", "expires_in": 3600 }),
    );
}

fn graph_item(id: &str, name: &str, folder: bool) -> Value {
    let mut v = json!({
        "id": id, "name": name, "size": 12,
        "lastModifiedDateTime": "2026-11-20T10:00:00Z",
        "lastModifiedBy": { "user": { "displayName": "OST Test 1" } },
        "parentReference": { "driveId": "b!d", "id": "01PARENT" },
        "webUrl": format!("{MY}/Documents/{name}"),
    });
    if folder {
        v["folder"] = json!({ "childCount": 2 });
    } else {
        v["file"] = json!({ "mimeType": "text/plain" });
    }
    v
}

fn bearer(r: &crate::test_support::Request) -> Option<&str> {
    r.header("authorization")
}

/// A unique id for things kept in OST's cache.
fn unique_id() -> String {
    format!("T{}", uuid::Uuid::new_v4().simple())
}

fn err_text<T: std::fmt::Debug>(r: Result<T>) -> String {
    format!("{:#}", r.unwrap_err())
}

// ---------------------------------------------------------------------------
// Folders

#[tokio::test]
async fn children_list_folders_first_and_follow_the_next_link() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/me/drive/root/children?$top=200"),
        200,
        json!({
            "value": [graph_item("01B", "beta.txt", false), graph_item("01Z", "Zed", true)],
            "@odata.nextLink": format!("{G}/me/drive/root/children?$skiptoken=P2"),
        }),
    );
    server.json(
        "GET",
        &format!("{G}/me/drive/root/children?$skiptoken=P2"),
        200,
        json!({ "value": [graph_item("01A", "Alpha.docx", false), graph_item("01F", "apps", true), { "name": "no id" }] }),
    );
    let items = children(&client, "", "").await.unwrap();
    assert_eq!(
        items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
        ["apps", "Zed", "Alpha.docx", "beta.txt"]
    );
    assert_eq!(items[2].kind, "docx");
    assert_eq!(items[0].child_count, 2);
    let sent = server.requests_to(&format!("{G}/me/drive/root/children"));
    assert_eq!(sent.len(), 2);
    assert_eq!(bearer(&sent[0]), Some("Bearer test-graph"));
    assert_eq!(sent[0].query("$top").as_deref(), Some("200"));
    assert!(sent[0].query("$select").unwrap().contains("sharepointIds"));
    assert_eq!(sent[1].query("$skiptoken").as_deref(), Some("P2"));
}

#[tokio::test]
async fn children_of_a_library_or_a_folder_go_to_its_drive() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/drives/b!lib/root/children"),
        200,
        json!({ "value": [graph_item("01R", "r.txt", false)] }),
    );
    server.json(
        "GET",
        &format!("{G}/drives/b!lib/items/01F/children"),
        200,
        json!({ "value": [] }),
    );
    server.json(
        "GET",
        &format!("{G}/me/drive/items/01M/children"),
        200,
        json!({ "value": [graph_item("01X", "x.txt", false)] }),
    );
    assert_eq!(children(&client, "b!lib", "").await.unwrap()[0].id, "01R");
    assert!(children(&client, "b!lib", "01F").await.unwrap().is_empty());
    assert_eq!(children(&client, "", "01M").await.unwrap()[0].id, "01X");
    // Ids are checked before anything is asked.
    let before = server.requests().len();
    assert!(children(&client, "b!lib", "../x").await.is_err());
    assert!(children(&client, "a/b", "").await.is_err());
    assert_eq!(server.requests().len(), before);
}

#[tokio::test]
async fn a_failed_folder_listing_is_an_error() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", &format!("{G}/me/drive/root/children"), |_| {
        Reply::text(500, "boom")
    });
    let e = err_text(children(&client, "", "").await);
    assert!(e.contains("HTTP 500"), "{e}");
}

#[tokio::test]
async fn meeting_recordings_are_listed_or_none() {
    let server = MockServer::start();
    let client = server.sign_in();
    // No Recordings folder: none.
    assert!(meetings(&client).await.unwrap().is_empty());
    server.json(
        "GET",
        &format!("{G}/me/drive/root:/Recordings:/children"),
        200,
        json!({ "value": [graph_item("01M1", "Standup.mp4", false)],
                "@odata.nextLink": format!("{G}/me/drive/root:/Recordings:/children?$skiptoken=2") }),
    );
    server.json(
        "GET",
        &format!("{G}/me/drive/root:/Recordings:/children?$skiptoken=2"),
        200,
        json!({ "value": [graph_item("01M2", "Review.mp4", false)] }),
    );
    let got = meetings(&client).await.unwrap();
    assert_eq!(
        got.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        ["01M1", "01M2"]
    );
    server.on(
        "GET",
        &format!("{G}/me/drive/root:/Recordings:/children"),
        |_| Reply::text(403, "denied"),
    );
    assert!(err_text(meetings(&client).await).contains("HTTP 403"));
}

#[tokio::test]
async fn libraries_come_from_one_batch_and_are_kept_a_while() {
    let server = MockServer::start();
    let client = own_client(&server);
    let (t1, t2) = (GUID_A, GUID_B);
    server.json(
        "GET",
        &format!("{G}/me/joinedTeams"),
        200,
        json!({ "value": [
            { "id": t1, "displayName": "Alpha" },
            { "id": "not a team id!", "displayName": "Odd" },
            { "id": t2, "displayName": "Beta" },
        ]}),
    );
    server.on("POST", &format!("{G}/$batch"), |req| {
        let urls: Vec<String> = req.json()["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["url"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            urls,
            [
                format!("/groups/{GUID_A}/drive?$select=id,name,webUrl"),
                format!("/groups/{GUID_B}/drive?$select=id,name,webUrl"),
            ]
        );
        Reply::json(
            200,
            json!({ "responses": [
                { "id": "1", "status": 404, "body": { "error": {} } },
                { "id": "0", "status": 200, "body": { "id": "b!alpha", "name": "Documents", "webUrl": "https://contoso.sharepoint.com/sites/Alpha/Shared%20Documents" } },
            ]}),
        )
    });
    let libs = libraries(&client).await.unwrap();
    assert_eq!(
        libs,
        [Library {
            drive_id: "b!alpha".into(),
            name: "Documents".into(),
            site: "Alpha".into(),
            web_url: "https://contoso.sharepoint.com/sites/Alpha/Shared%20Documents".into(),
        }]
    );
    let batch = server.requests_to(&format!("{G}/$batch"));
    assert_eq!(batch.len(), 1);
    assert_eq!(bearer(&batch[0]), Some("Bearer test-graph"));
    // Asked again soon: the kept answer.
    assert_eq!(libraries(&client).await.unwrap(), libs);
    assert_eq!(server.requests_to(&format!("{G}/$batch")).len(), 1);
    assert_eq!(server.requests_to(&format!("{G}/me/joinedTeams")).len(), 1);
}

#[tokio::test]
async fn libraries_fail_when_the_teams_cannot_be_read() {
    let server = MockServer::start();
    let client = own_client(&server);
    server.on("GET", &format!("{G}/me/joinedTeams"), |_| {
        Reply::text(503, "busy")
    });
    assert!(err_text(libraries(&client).await).contains("HTTP 503"));
}

// ---------------------------------------------------------------------------
// Favorites

/// A GetFavoriteItems entry.
fn fav_entry(name: &str, ext: &str, sp: Value) -> Value {
    json!({ "file": { "FileName": name, "FileExtension": ext, "SharePointItem": sp,
                      "Visualization": { "Type": "File", "Title": name } } })
}

fn favorites_reply(entries: &[Value]) -> Value {
    json!({ "value": Value::Array(entries.to_vec()).to_string() })
}

#[tokio::test]
async fn favorites_list_with_graphs_items_by_batch_or_address() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    let notes_url = format!("{MY}/Documents/Notes.txt");
    let entries = [
        // Placed by its SharePoint ids (Graph's $batch).
        fav_entry(
            "Plan.docx",
            "docx",
            json!({ "SiteId": GUID_A, "WebId": GUID_B, "ListId": GUID_C, "ListItemId": "5",
                    "UniqueId": GUID_D, "SitePath": "https://contoso.sharepoint.com/sites/team",
                    "FileUrl": "https://contoso.sharepoint.com/sites/team/Shared Documents/Plan.docx" }),
        ),
        // Only an address: Graph's /shares.
        fav_entry(
            "Notes.txt",
            "txt",
            json!({ "UniqueId": "BBBBBBBB-0000-4000-8000-00000000000B", "FileUrl": notes_url }),
        ),
        // Neither: its SharePoint id stands in.
        fav_entry(
            "Gone.txt",
            "txt",
            json!({ "UniqueId": "cccccccc-0000-4000-8000-00000000000c" }),
        ),
    ];
    server.json(
        "GET",
        &format!("{MY}/_api/sp.FavoriteItemCollection.GetFavoriteItems"),
        200,
        favorites_reply(&entries),
    );
    server.on("POST", &format!("{G}/$batch"), |req| {
        let url = req.json()["requests"][0]["url"].as_str().unwrap().to_string();
        assert!(
            url.starts_with(&format!(
                "/sites/contoso.sharepoint.com,{GUID_A},{GUID_B}/lists/{GUID_C}/items/5/driveItem?"
            )),
            "{url}"
        );
        Reply::json(
            200,
            json!({ "responses": [{ "id": "0", "status": 200, "body": graph_item("01PLAN", "Plan.docx", false) }] }),
        )
    });
    server.json(
        "GET",
        &format!("{G}/shares/{}/driveItem", share_id(&notes_url)),
        200,
        graph_item("01NOTES", "Notes.txt", false),
    );
    let favs = favorites(&client).await.unwrap();
    assert_eq!(
        favs.iter()
            .map(|f| (f.id.as_str(), f.name.as_str()))
            .collect::<Vec<_>>(),
        [
            ("01PLAN", "Plan.docx"),
            ("01NOTES", "Notes.txt"),
            ("cccccccc-0000-4000-8000-00000000000c", "Gone.txt")
        ]
    );
    assert_eq!(favs[0].sp_item, GUID_D);
    assert_eq!(favs[0].drive_id, "b!d");
    let listed = server.requests_to(&format!("{MY}/_api/sp.FavoriteItemCollection"));
    assert_eq!(listed[0].query("top").as_deref(), Some("500"));
    assert_eq!(listed[0].header("accept"), Some("application/json"));
    assert_eq!(bearer(&listed[0]), Some("Bearer test-sp"));
    // The token was minted for your OneDrive's host.
    let minted = server.requests_to("https://login.microsoftonline.com/");
    assert!(minted[0].text().contains("contoso-my.sharepoint.com"));
    // The marks every folder shows.
    let ids = favorite_ids(&client).await.unwrap();
    assert_eq!(
        ids,
        [
            "01PLAN",
            GUID_D,
            "01NOTES",
            "bbbbbbbb-0000-4000-8000-00000000000b",
            "cccccccc-0000-4000-8000-00000000000c",
            "cccccccc-0000-4000-8000-00000000000c"
        ]
    );
}

#[tokio::test]
async fn favorite_ids_fetch_the_favorites_when_none_are_kept() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    server.json(
        "GET",
        &format!("{MY}/_api/sp.FavoriteItemCollection.GetFavoriteItems"),
        200,
        json!({ "d": { "GetFavoriteItems": Value::Array(vec![fav_entry("Solo.txt", "txt", json!({ "UniqueId": "ABCDEF01-0000-4000-8000-000000000001" }))]).to_string() } }),
    );
    let ids = favorite_ids(&client).await.unwrap();
    assert_eq!(ids[1], "abcdef01-0000-4000-8000-000000000001");
}

#[tokio::test]
async fn favorites_fail_without_your_onedrive_or_its_list() {
    let server = MockServer::start();
    let client = own_client(&server);
    // No OneDrive address.
    server.json(
        "GET",
        &format!("{G}/me/drive?$select=webUrl"),
        200,
        json!({ "webUrl": "https://elsewhere.example/x" }),
    );
    assert!(err_text(favorites(&client).await).contains("address is unknown"));
    let client = own_client(&server);
    my_onedrive(&server);
    server.on(
        "GET",
        &format!("{MY}/_api/sp.FavoriteItemCollection.GetFavoriteItems"),
        |_| Reply::text(500, "down"),
    );
    let e = err_text(favorites(&client).await);
    assert!(e.contains("Favorites") && e.contains("500"), "{e}");
}

/// The favorites POSTs to your OneDrive's host.
fn favorite_posts(server: &MockServer, action: &str) -> Vec<crate::test_support::Request> {
    server.requests_to(&format!(
        "{MY_HOST}/_api/v2.1/favorites/followedListItems/oneDrive.{action}"
    ))
}

fn accept_favorites(server: &MockServer) {
    server.json(
        "POST",
        &format!("{MY_HOST}/_api/v2.1/favorites/followedListItems/"),
        200,
        json!({}),
    );
}

#[tokio::test]
async fn set_favorite_sends_the_items_sharepoint_ids() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    accept_favorites(&server);
    server.json(
        "GET",
        &format!("{G}/drives/b!d/items/01PLAN?$select=id,webUrl,sharepointIds"),
        200,
        json!({ "id": "01PLAN", "webUrl": "https://contoso.sharepoint.com/sites/team/Shared Documents/Plan.docx",
                "sharepointIds": { "siteId": GUID_A, "webId": GUID_B, "listId": GUID_C, "listItemUniqueId": GUID_D,
                                   "siteUrl": "https://contoso.sharepoint.com/sites/team" } }),
    );
    set_favorite(&client, "b!d", "01PLAN", true).await.unwrap();
    let sent = favorite_posts(&server, "add");
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].json(),
        json!({ "value": [{ "siteId": GUID_A, "webId": GUID_B, "listId": GUID_C, "listItemUniqueId": GUID_D }] })
    );
    assert_eq!(sent[0].header("accept"), Some("application/json"));
    assert_eq!(sent[0].header("content-type"), Some("application/json"));
    assert_eq!(bearer(&sent[0]), Some("Bearer test-sp"));
    set_favorite(&client, "b!d", "01PLAN", false).await.unwrap();
    assert_eq!(favorite_posts(&server, "remove").len(), 1);
}

#[tokio::test]
async fn set_favorite_on_a_row_without_graphs_ids_uses_its_listed_entry() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    accept_favorites(&server);
    let unique = "AAAA0000-0000-4000-8000-0000000000AA";
    server.json(
        "GET",
        &format!("{MY}/_api/sp.FavoriteItemCollection.GetFavoriteItems"),
        200,
        favorites_reply(&[fav_entry(
            "Listed.txt",
            "txt",
            json!({ "SiteId": GUID_A, "WebId": GUID_B, "ListId": GUID_C, "UniqueId": unique,
                    "SitePath": MY, "FileUrl": format!("{MY}/Documents/Listed.txt") }),
        )]),
    );
    // Graph doesn't know the id (it is SharePoint's): 404.
    set_favorite(&client, "", &unique.to_lowercase(), false)
        .await
        .unwrap();
    let sent = favorite_posts(&server, "remove");
    assert_eq!(sent[0].json()["value"][0]["listItemUniqueId"], unique);
    assert_eq!(
        server
            .requests_to(&format!("{G}/me/drive/items/{}", unique.to_lowercase()))
            .len(),
        1
    );
    // An id that can't go into a path, and isn't listed: the id's error.
    let e = err_text(set_favorite(&client, "", "{bad}", true).await);
    assert!(e.contains("Not a drive id"), "{e}");
    // Listed but Graph refused for another reason on a library item: that error.
    server.on("GET", &format!("{G}/drives/b!d/items/01X"), |_| {
        Reply::text(403, "denied")
    });
    let e = err_text(set_favorite(&client, "b!d", "01X", true).await);
    assert!(e.contains("HTTP 403"), "{e}");
    assert!(err_text(set_favorite(&client, "a/b", "01X", true).await).contains("Not a drive id"));
    assert!(favorite_posts(&server, "add").is_empty());
}

#[tokio::test]
async fn a_refused_favorite_is_an_error() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    server.json(
        "GET",
        &format!("{G}/drives/b!d/items/01P?$select=id,webUrl,sharepointIds"),
        200,
        json!({ "id": "01P", "webUrl": format!("{MY}/Documents/P.txt"), "sharepointIds": { "siteUrl": MY } }),
    );
    server.json(
        "POST",
        &format!("{MY_HOST}/_api/v2.1/favorites/followedListItems/"),
        400,
        json!({ "error": { "message": { "value": "Item not found" } } }),
    );
    let e = err_text(set_favorite(&client, "b!d", "01P", true).await);
    assert!(e.contains("Item not found"), "{e}");
    // Without all four ids: its site and address.
    let sent = favorite_posts(&server, "add");
    assert_eq!(
        sent[0].json(),
        json!({ "value": [{ "siteUrl": format!("{MY}/"), "url": format!("{MY}/Documents/P.txt") }] })
    );
}

#[tokio::test]
async fn set_favorite_by_url_sends_the_files_site_and_address() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    accept_favorites(&server);
    let e = err_text(set_favorite_by_url(&client, "not a url", "x", true).await);
    assert!(e.contains("Not a SharePoint address"), "{e}");
    let site = "https://contoso.sharepoint.com/sites/team/";
    let url = "https://contoso.sharepoint.com/sites/team/Shared Documents/a.txt";
    set_favorite_by_url(&client, site, url, true).await.unwrap();
    set_favorite_by_url(&client, site, url, false)
        .await
        .unwrap();
    let add = favorite_posts(&server, "add");
    assert_eq!(
        add[0].json(),
        json!({ "value": [{ "siteUrl": "https://contoso.sharepoint.com/sites/team/", "url": url }] })
    );
    assert_eq!(favorite_posts(&server, "remove").len(), 1);
}

// ---------------------------------------------------------------------------
// Single items

#[tokio::test]
async fn an_item_is_found_by_its_address() {
    let server = MockServer::start();
    let client = server.sign_in();
    let url = "https://contoso.sharepoint.com/sites/team/Shared Documents/x.pptx";
    server.json(
        "GET",
        &format!("{G}/shares/{}/driveItem", share_id(url)),
        200,
        graph_item("01X", "x.pptx", false),
    );
    let it = item_by_url(&client, url).await.unwrap();
    assert_eq!((it.id.as_str(), it.kind.as_str()), ("01X", "pptx"));
    let sent = server.requests_to(&format!("{G}/shares/"));
    assert!(sent[0].query("$select").unwrap().starts_with("id,name"));
    let other = "https://contoso.sharepoint.com/sites/team/none";
    server.json(
        "GET",
        &format!("{G}/shares/{}/driveItem", share_id(other)),
        200,
        json!({}),
    );
    assert!(err_text(item_by_url(&client, other).await).contains("Not a file"));
}

#[tokio::test]
async fn copilot_sources_need_sharepoint_ids() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/drives/b!d/items/01C"),
        200,
        json!({ "name": "Spec.loop", "size": 99, "createdDateTime": "2026-11-23T15:10:12Z",
                "sharepointIds": { "listItemUniqueId": "u1", "listId": "l1", "webId": "w1", "siteId": "s1" } }),
    );
    let v = copilot_source(&client, "b!d", "01C").await.unwrap();
    assert_eq!(v["value"]["uniqueId"], "u1");
    assert_eq!(v["metadata"]["extension"], "loop");
    let sent = server.requests_to(&format!("{G}/drives/b!d/items/01C"));
    assert_eq!(
        sent[0].query("$select").as_deref(),
        Some("id,name,size,createdDateTime,sharepointIds")
    );
    server.json(
        "GET",
        &format!("{G}/drives/b!d/items/01N"),
        200,
        json!({ "name": "x" }),
    );
    assert!(err_text(copilot_source(&client, "b!d", "01N").await).contains("Copilot can't read"));
    assert!(copilot_source(&client, "b!d", "..").await.is_err());
}

#[tokio::test]
async fn your_onedrives_site_is_its_drives_parent() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/me/drive?$select=webUrl"),
        200,
        json!({ "webUrl": format!("{MY}/Documents") }),
    );
    assert_eq!(personal_web_url(&client).await.unwrap(), MY);
    server.json(
        "GET",
        &format!("{G}/me/drive?$select=webUrl"),
        200,
        json!({}),
    );
    assert_eq!(personal_web_url(&client).await.unwrap(), "");
}

#[tokio::test]
async fn one_item_and_a_drives_root() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/drives/b!d/items/01I"),
        200,
        graph_item("01I", "i.txt", false),
    );
    server.json(
        "GET",
        &format!("{G}/drives/b!d/items/01E"),
        200,
        json!({ "id": "01E" }),
    );
    server.json(
        "GET",
        &format!("{G}/me/drive/root"),
        200,
        graph_item("01ROOT", "root", true),
    );
    server.json(
        "GET",
        &format!("{G}/drives/b!lib/root"),
        200,
        graph_item("01LROOT", "root", true),
    );
    let it = item(&client, "b!d", "01I").await.unwrap();
    assert_eq!(it.name, "i.txt");
    assert!(
        server.requests_to(&format!("{G}/drives/b!d/items/01I"))[0]
            .query("$select")
            .is_some()
    );
    assert!(err_text(item(&client, "b!d", "01E").await).contains("didn't come back"));
    let r = root(&client, "").await.unwrap();
    assert_eq!((r.id.as_str(), r.name.as_str()), ("01ROOT", ""));
    assert!(r.is_folder);
    assert_eq!(root(&client, "b!lib").await.unwrap().id, "01LROOT");
    assert!(root(&client, "..").await.is_err());
    server.json("GET", &format!("{G}/me/drive/root"), 200, json!({}));
    assert!(err_text(root(&client, "").await).contains("didn't come back"));
}

// ---------------------------------------------------------------------------
// Search and media

#[tokio::test]
async fn media_is_a_graph_search_for_pictures_and_videos() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("POST", &format!("{G}/search/query"), |req| {
        let r = &req.json()["requests"][0];
        assert_eq!(r["entityTypes"], json!(["driveItem"]));
        assert_eq!(r["size"], 100);
        assert!(
            r["query"]["queryString"]
                .as_str()
                .unwrap()
                .contains("filetype:mp4")
        );
        Reply::json(
            200,
            json!({ "value": [{ "hitsContainers": [{ "hits": [
                { "resource": graph_item("01P", "photo.jpg", false) },
                { "resource": { "name": "no id" } },
                { "summary": "no resource" },
            ]}]}]}),
        )
    });
    let got = media(&client).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].kind, "jpg");
    // No hits at all.
    server.json(
        "POST",
        &format!("{G}/search/query"),
        200,
        json!({ "value": [] }),
    );
    assert!(media(&client).await.unwrap().is_empty());
}

#[tokio::test]
async fn photos_come_from_your_onedrives_photo_view() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    server.json(
        "GET",
        &format!("{MY}/_api/v2.1/drives/me/items/root/items"),
        200,
        json!({ "value": [
            { "id": "01IMG", "name": "a.jpg", "driveId": "b!me", "image": { "width": 4032, "height": 3024 },
              "photo": { "takenDateTime": "2026-11-01T09:00:00Z" } },
            { "id": "01VID", "name": "b.mp4", "parentReference": { "driveId": "b!p" },
              "video": { "width": 1920, "height": 1080, "duration": 5000 } },
            { "name": "no id" },
        ]}),
    );
    let got = photos(&client).await.unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].0.drive_id, "b!me");
    assert_eq!(got[0].1["w"], 4032.0);
    assert_eq!(got[0].1["taken"], "2026-11-01T09:00:00Z");
    assert_eq!(got[0].1["video"], false);
    assert_eq!(got[1].0.drive_id, "b!p");
    assert_eq!(got[1].1["duration"], 5000.0);
    assert_eq!(got[1].1["video"], true);
    let sent = server.requests_to(&format!("{MY}/_api/v2.1/drives/me/items/root/items"));
    assert_eq!(bearer(&sent[0]), Some("Bearer test-sp"));
    assert_eq!(sent[0].query("top").as_deref(), Some("100"));
    assert_eq!(
        sent[0].query("orderby").as_deref(),
        Some("photo/takenDateTime desc")
    );
    // The view refused.
    server.on(
        "GET",
        &format!("{MY}/_api/v2.1/drives/me/items/root/items"),
        |_| Reply::text(500, "no"),
    );
    assert!(photos(&client).await.is_err());
}

#[tokio::test]
async fn photos_need_a_sharepoint_onedrive() {
    let server = MockServer::start();
    let client = own_client(&server);
    server.json(
        "GET",
        &format!("{G}/me/drive?$select=webUrl"),
        200,
        json!({ "webUrl": "https://onedrive.example/x/Documents" }),
    );
    assert!(err_text(photos(&client).await).contains("Your OneDrive"));
}

#[tokio::test]
async fn folder_search_asks_for_folders_in_your_onedrive() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    // Nothing typed: nothing asked.
    assert!(
        search_folders(&client, "  ", false, None, &[])
            .await
            .unwrap()
            .is_empty()
    );
    assert!(server.requests_to(&format!("{G}/search/query")).is_empty());
    server.json(
        "POST",
        &format!("{G}/search/query"),
        200,
        json!({ "value": [{ "hitsContainers": [{ "hits": [
            { "resource": {
                "id": "01REC", "name": "Recordings", "webUrl": format!("{MY}/Documents/Recordings"),
                "lastModifiedDateTime": "2026-11-08T23:41:42Z",
                "createdBy": { "user": { "displayName": "OST Test 1" } },
                "parentReference": { "driveId": "b!me", "id": "01ROOT" },
                "listItem": { "fields": { "spWebUrl": MY, "siteTemplateId": "21", "siteTitle": "OST Test 1",
                                          "authorOWSUSER": "u@contoso.com | OST Test 1 | x" } } } },
            { "resource": {
                "id": "01OTH", "name": "Plans", "webUrl": "https://contoso-my.sharepoint.com/personal/c/Documents/Plans",
                "parentReference": { "driveId": "b!c", "id": "01CR" },
                "listItem": { "fields": { "spSiteURL": "https://contoso-my.sharepoint.com/personal/c", "siteTemplateId": 21,
                                          "siteTitle": "Carol", "authorOWSUSER": "c@contoso.com|Carol" } } } },
            { "resource": {
                "id": "01TEAM", "name": "General", "webUrl": "https://contoso.sharepoint.com/sites/t/Shared%20Documents/General",
                "parentReference": { "driveId": "b!t" },
                "listItem": { "fields": { "spWebUrl": "https://contoso.sharepoint.com/sites/t", "siteTemplateId": 64, "siteTitle": "Team T" } } } },
            { "resource": { "name": "no id" } },
        ]}]}]}),
    );
    let hits = search_folders(&client, " Rec ", false, Some(7), &["Carol".to_string()])
        .await
        .unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].location, ["My files"]);
    assert!(hits[0].same_site && hits[0].location_kind.is_empty());
    assert_eq!(hits[0].location_author, "u@contoso.com");
    assert_eq!(hits[0].created_by, "OST Test 1");
    assert!(!hits[0].modified_text.is_empty());
    assert_eq!(hits[1].location, ["Carol's OneDrive"]);
    assert_eq!(hits[1].location_kind, "person");
    assert_eq!(hits[1].location_author, "c@contoso.com");
    assert_eq!(hits[2].location_kind, "site");
    assert_eq!(hits[2].location, ["Team T"]);
    assert!(hits[2].item.is_folder);
    let sent = server.requests_to(&format!("{G}/search/query"));
    let req = &sent[0].json()["requests"][0];
    let q = req["query"]["queryString"].as_str().unwrap();
    assert!(
        q.starts_with(&format!("Rec (path:\"{MY}/Documents\"")),
        "{q}"
    );
    assert!(
        q.contains("ModifiedBy:\"Carol\"") && q.contains("LastModifiedTime>="),
        "{q}"
    );
    assert!(
        req["query"]["queryTemplate"]
            .as_str()
            .unwrap()
            .contains("ContentTypeId:0x0120*")
    );
    assert_eq!(req["size"], 25);
    // Everything you can reach: no path limit.
    search_folders(&client, "Rec", true, None, &[])
        .await
        .unwrap();
    let sent = server.requests_to(&format!("{G}/search/query"));
    assert_eq!(sent[1].json()["requests"][0]["query"]["queryString"], "Rec");
}

#[tokio::test]
async fn my_files_search_needs_your_onedrive() {
    let server = MockServer::start();
    let client = own_client(&server);
    // /me/drive unanswered (404): My files can't be limited.
    let e = err_text(search_folders(&client, "x", false, None, &[]).await);
    assert!(e.contains("address is unknown"), "{e}");
    server.on("POST", &format!("{G}/search/query"), |_| {
        Reply::text(400, "bad")
    });
    assert!(err_text(search_folders(&client, "x", true, None, &[]).await).contains("HTTP 400"));
}

#[tokio::test]
async fn people_search_lists_people_of_your_organization() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/me/people"),
        200,
        json!({ "value": [
            { "id": "p1", "displayName": "Ann", "scoredEmailAddresses": [{ "address": "ann@contoso.com" }],
              "personType": { "class": "Person", "subclass": "OrganizationUser" } },
            { "id": "p2", "displayName": "Guest Gil", "userPrincipalName": "gil@ext.com", "scoredEmailAddresses": [],
              "personType": { "class": "Person", "subclass": "Guest" } },
            { "id": "g1", "displayName": "A group", "personType": { "class": "Group", "subclass": "UnifiedGroup" } },
            { "id": "p3", "displayName": "Contact", "personType": { "class": "Person", "subclass": "PersonalContact" } },
        ]}),
    );
    let got = people_search(&client, "").await.unwrap();
    assert_eq!(
        got,
        [
            json!({ "name": "Ann", "id": "p1", "email": "ann@contoso.com" }),
            json!({ "name": "Guest Gil", "id": "p2", "email": "gil@ext.com" }),
        ]
    );
    people_search(&client, " Ann \"B\" ").await.unwrap();
    let sent = server.requests_to(&format!("{G}/me/people"));
    assert_eq!(sent[0].query("$top").as_deref(), Some("10"));
    assert_eq!(sent[0].query("$search"), None);
    assert_eq!(sent[1].query("$search").as_deref(), Some("\"Ann B\""));
    assert_eq!(sent[1].query("$top").as_deref(), Some("30"));
}

// ---------------------------------------------------------------------------
// Location pictures

#[tokio::test]
async fn a_persons_onedrive_shows_its_author_or_owner() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{G}/users/c%40contoso.com"),
        200,
        json!({ "id": "oid-c", "displayName": "Carol" }),
    );
    let v = location_picture(
        &client,
        "https://contoso-my.sharepoint.com/personal/c/",
        true,
        "c@contoso.com",
    )
    .await
    .unwrap();
    assert_eq!(v, json!({ "oid": "oid-c", "name": "Carol" }));
    assert_eq!(
        server.requests_to(&format!("{G}/users/"))[0]
            .query("$select")
            .as_deref(),
        Some("id,displayName")
    );
    // No author: the drive's owner.
    server.json(
        "GET",
        &format!("{G}/sites/contoso-my.sharepoint.com:/personal/d:/drive"),
        200,
        json!({ "owner": { "user": { "id": "oid-d", "displayName": "Dan" } } }),
    );
    let v = location_picture(
        &client,
        "https://contoso-my.sharepoint.com/personal/d",
        true,
        "",
    )
    .await
    .unwrap();
    assert_eq!(v, json!({ "oid": "oid-d", "name": "Dan" }));
    // An author that looks like a path: the owner too.
    let v = location_picture(
        &client,
        "https://contoso-my.sharepoint.com/personal/d",
        true,
        "a/b",
    )
    .await
    .unwrap();
    assert_eq!(v["name"], "Dan");
}

#[tokio::test]
async fn a_sites_logo_is_fetched_once_and_cached() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    let web = format!("https://contoso.sharepoint.com/sites/{}", unique_id());
    server.on(
        "GET",
        &format!("{MY}/_api/siteiconmanager/getsitelogo"),
        |_| Reply::bytes(200, "image/png", b"PNGDATA".to_vec()),
    );
    let v = location_picture(&client, &format!("{web}/"), false, "")
        .await
        .unwrap();
    let path = v["path"]
        .as_str()
        .unwrap()
        .strip_prefix("file://")
        .unwrap()
        .to_string();
    assert_eq!(std::fs::read(&path).unwrap(), b"PNGDATA");
    assert!(path.contains("/sitelogos/"), "{path}");
    let sent = server.requests_to(&format!("{MY}/_api/siteiconmanager/getsitelogo"));
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].query("siteUrl"), Some(format!("'{web}'")));
    assert_eq!(bearer(&sent[0]), Some("Bearer test-sp"));
    // Again: from the cache.
    let again = location_picture(&client, &web, false, "").await.unwrap();
    assert_eq!(again, v);
    assert_eq!(
        server
            .requests_to(&format!("{MY}/_api/siteiconmanager/getsitelogo"))
            .len(),
        1
    );
    std::fs::remove_file(&path).unwrap();
    // A site with no logo.
    let bare = format!("https://contoso.sharepoint.com/sites/{}", unique_id());
    server.on(
        "GET",
        &format!("{MY}/_api/siteiconmanager/getsitelogo"),
        |_| Reply::bytes(200, "image/png", Vec::new()),
    );
    assert!(err_text(location_picture(&client, &bare, false, "").await).contains("No logo"));
    assert!(!site_logo_file(&bare).unwrap().exists());
}

// ---------------------------------------------------------------------------
// Recycle bin

const SITE: &str = "0a1b2c3d-0000-4000-8000-0000000000ff";

fn my_site_answer(server: &MockServer, site: &str) {
    server.json(
        "GET",
        &format!("{G}/me/drive?$select=sharePointIds"),
        200,
        json!({ "sharePointIds": { "siteId": site } }),
    );
}

#[tokio::test]
async fn the_recycle_bin_lists_every_page_from_graph_beta() {
    let server = MockServer::start();
    let client = server.sign_in();
    my_site_answer(&server, SITE);
    server.json(
        "GET",
        &format!("{BETA}/sites/{SITE}/recycleBin/items?$top=200"),
        200,
        json!({ "value": [
            { "id": "d1", "name": "old.txt", "deletedDateTime": "2026-11-01T00:00:00Z",
              "deletedBy": { "user": { "displayName": "OST Test 1" } }, "deletedFromLocation": "Documents", "size": 42 },
            { "name": "no id" },
        ], "@odata.nextLink": format!("{BETA}/sites/{SITE}/recycleBin/items?$skiptoken=2") }),
    );
    server.json(
        "GET",
        &format!("{BETA}/sites/{SITE}/recycleBin/items?$skiptoken=2"),
        200,
        json!({ "value": [{ "id": "d2", "name": "older.txt" }] }),
    );
    let bin = recycle_bin(&client).await.unwrap();
    assert_eq!(
        bin,
        [
            Deleted {
                id: "d1".into(),
                name: "old.txt".into(),
                deleted: "2026-11-01T00:00:00Z".into(),
                deleted_by: "OST Test 1".into(),
                from: "Documents".into(),
                size: 42,
            },
            Deleted {
                id: "d2".into(),
                name: "older.txt".into(),
                deleted: String::new(),
                deleted_by: String::new(),
                from: String::new(),
                size: 0,
            },
        ]
    );
    let sent = server.requests_to(&format!("{BETA}/sites/"));
    assert_eq!(sent.len(), 2);
    assert_eq!(bearer(&sent[1]), Some("Bearer test-graph"));
}

#[tokio::test]
async fn restore_and_purge_post_the_ids_to_graph_beta() {
    let server = MockServer::start();
    let client = server.sign_in();
    my_site_answer(&server, SITE);
    server.json(
        "POST",
        &format!("{BETA}/sites/{SITE}/recycleBin/items/"),
        200,
        json!({}),
    );
    let ids = vec![GUID_A.to_string(), GUID_B.to_string()];
    restore(&client, &ids).await.unwrap();
    purge(&client, &ids[..1]).await.unwrap();
    let r = server.requests_to(&format!("{BETA}/sites/{SITE}/recycleBin/items/restore"));
    assert_eq!(r[0].json(), json!({ "ids": [GUID_A, GUID_B] }));
    let p = server.requests_to(&format!("{BETA}/sites/{SITE}/recycleBin/items/delete"));
    assert_eq!(p[0].json(), json!({ "ids": [GUID_A] }));
    // An id that isn't one: nothing is posted.
    let bad = vec!["../x".to_string()];
    assert!(err_text(restore(&client, &bad).await).contains("Not a recycle bin item"));
    assert!(err_text(purge(&client, &bad).await).contains("Not a recycle bin item"));
    assert_eq!(
        server
            .requests_to(&format!("{BETA}/sites/{SITE}/recycleBin/items/"))
            .len(),
        2
    );
}

#[tokio::test]
async fn the_recycle_bin_needs_your_onedrives_site() {
    let server = MockServer::start();
    let client = server.sign_in();
    my_site_answer(&server, "contoso.sharepoint.com,abc");
    assert!(err_text(recycle_bin(&client).await).contains("site is unknown"));
    assert!(restore(&client, &[]).await.is_err());
    assert!(purge(&client, &[]).await.is_err());
    my_site_answer(&server, "");
    assert!(err_text(recycle_bin(&client).await).contains("site is unknown"));
}

// ---------------------------------------------------------------------------
// Channel folders

#[tokio::test]
async fn a_channels_folder_gets_its_sharepoint_address_and_is_kept() {
    let server = MockServer::start();
    let client = server.sign_in();
    let team = uuid::Uuid::new_v4().to_string();
    let team_up = team.to_uppercase();
    let channel = "19:abc_DEF-1@thread.tacv2";
    let folder_url =
        format!("{G}/teams/{team_up}/channels/19%3Aabc_DEF-1%40thread.tacv2/filesFolder");
    server.json(
        "GET",
        &folder_url,
        200,
        json!({ "id": "01CF", "name": "General", "folder": { "childCount": 2 },
                "parentReference": { "driveId": "b!team" },
                "webUrl": "https://contoso.sharepoint.com/sites/t/Shared%20Documents/General" }),
    );
    server.json(
        "GET",
        &format!("{G}/drives/b!team/items/01CF?$select=sharepointIds"),
        200,
        json!({ "sharepointIds": { "siteUrl": "https://contoso.sharepoint.com/sites/t", "listId": "L1", "listItemUniqueId": "U1" } }),
    );
    let f = channel_folder(&client, &team_up, channel).await.unwrap();
    assert_eq!(
        (
            f.id.as_str(),
            f.drive_id.as_str(),
            f.sp_site.as_str(),
            f.sp_list.as_str(),
            f.sp_item.as_str()
        ),
        (
            "01CF",
            "b!team",
            "https://contoso.sharepoint.com/sites/t",
            "L1",
            "U1"
        )
    );
    // (The team's id is asked for as given.)
    assert_eq!(server.requests_to(&format!("{G}/teams/")).len(), 1);
    // Again (any case of the team id): kept, nothing asked.
    let again = channel_folder(&client, &team, channel).await.unwrap();
    assert_eq!(again, f);
    assert_eq!(server.requests_to(&format!("{G}/teams/")).len(), 1);
}

#[tokio::test]
async fn a_channels_folder_is_asked_again_after_a_gateway_timeout() {
    let server = MockServer::start();
    let client = server.sign_in();
    let team = uuid::Uuid::new_v4().to_string();
    let url = format!("{G}/teams/{team}/channels/19%3Ax%40thread.skype/filesFolder");
    server.sequence(
        "GET",
        &url,
        vec![
            Reply::text(504, "timeout"),
            Reply::json(
                200,
                json!({ "id": "01CF", "name": "General", "folder": {},
                        "sharepointIds": { "listItemUniqueId": "U9", "siteUrl": "https://contoso.sharepoint.com/sites/x" } }),
            ),
        ],
    );
    let f = channel_folder(&client, &team, "19:x@thread.skype")
        .await
        .unwrap();
    assert_eq!(f.sp_item, "U9");
    assert_eq!(server.requests_to(&url).len(), 2);
    // Already placed: no second look for its address.
    assert!(server.requests_to(&format!("{G}/drives/")).is_empty());
}

#[tokio::test]
async fn a_channel_folder_needs_a_team_a_channel_and_an_answer() {
    let server = MockServer::start();
    let client = server.sign_in();
    assert!(
        err_text(channel_folder(&client, "not-a-team", "19:a@thread.v2").await)
            .contains("Not a team")
    );
    let team = uuid::Uuid::new_v4().to_string();
    for bad in ["abc", "19:a/b@thread.v2", "19:a b"] {
        assert!(
            err_text(channel_folder(&client, &team, bad).await).contains("Not a channel"),
            "{bad}"
        );
    }
    assert!(server.requests().is_empty());
    server.json(
        "GET",
        &format!("{G}/teams/{team}/channels/"),
        200,
        json!({}),
    );
    assert!(
        err_text(channel_folder(&client, &team, "19:none@thread.v2").await)
            .contains("no files folder")
    );
    let team2 = uuid::Uuid::new_v4().to_string();
    server.on("GET", &format!("{G}/teams/{team2}/"), |_| {
        Reply::text(403, "no")
    });
    assert!(err_text(channel_folder(&client, &team2, "19:c@thread.v2").await).contains("HTTP 403"));
    // A folder whose address can't be looked up keeps what it has.
    let team3 = uuid::Uuid::new_v4().to_string();
    server.json(
        "GET",
        &format!("{G}/teams/{team3}/"),
        200,
        json!({ "id": "01Q", "name": "Q", "folder": {}, "parentReference": { "driveId": "b!q" } }),
    );
    let f = channel_folder(&client, &team3, "19:q@thread.v2")
        .await
        .unwrap();
    assert_eq!((f.id.as_str(), f.sp_item.as_str()), ("01Q", ""));
}

// ---------------------------------------------------------------------------
// Download, upload and changes

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "ost-test-drive-{tag}-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn file_item(id: &str, name: &str) -> DriveItem {
    DriveItem {
        id: id.into(),
        drive_id: "b!d".into(),
        name: name.into(),
        kind: Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase(),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_download_is_saved_under_a_free_name() {
    let server = MockServer::start();
    let client = server.sign_in();
    let dir = temp_dir("download");
    server.on("GET", &format!("{G}/drives/b!d/items/01D/content"), |_| {
        Reply::bytes(200, "text/plain", b"hello drive".to_vec())
    });
    let it = file_item("01D", "report.txt");
    let first = download(&client, &it, &dir).await.unwrap();
    assert_eq!(first, dir.join("report.txt"));
    assert_eq!(std::fs::read(&first).unwrap(), b"hello drive");
    let second = download(&client, &it, &dir).await.unwrap();
    assert_eq!(second, dir.join("report (1).txt"));
    let sent = server.requests_to(&format!("{G}/drives/b!d/items/01D/content"));
    assert_eq!(bearer(&sent[0]), Some("Bearer test-graph"));
    // A folder isn't downloaded; a missing file is an error.
    let mut folder = it.clone();
    folder.is_folder = true;
    assert!(err_text(download(&client, &folder, &dir).await).contains("is a folder"));
    let gone = file_item("01GONE", "gone.txt");
    assert!(err_text(download(&client, &gone, &dir).await).contains("HTTP 404"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_small_upload_is_one_put_with_rename_on_conflict() {
    let server = MockServer::start();
    let client = server.sign_in();
    let dir = temp_dir("upload");
    let path = dir.join("my notes.txt");
    std::fs::write(&path, b"note body").unwrap();
    server.json(
        "PUT",
        &format!("{G}/"),
        201,
        graph_item("01UP", "my notes.txt", false),
    );
    let it = upload(&client, "", "", &path).await.unwrap();
    assert_eq!(it.id, "01UP");
    upload(&client, "b!lib", "", &path).await.unwrap();
    upload(&client, "b!lib", "01F", &path).await.unwrap();
    let sent = server.requests_to(&format!("{G}/"));
    let paths: Vec<String> = sent.iter().map(|r| r.path()).collect();
    assert_eq!(
        paths,
        [
            "/v1.0/me/drive/root:/my%20notes.txt:/content",
            "/v1.0/drives/b!lib/root:/my%20notes.txt:/content",
            "/v1.0/drives/b!lib/items/01F:/my%20notes.txt:/content",
        ]
    );
    assert_eq!(sent[0].body, b"note body");
    assert_eq!(
        sent[0].header("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(bearer(&sent[0]), Some("Bearer test-graph"));
    assert_eq!(
        sent[0]
            .query("@microsoft.graph.conflictBehavior")
            .as_deref(),
        Some("rename")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_large_upload_goes_up_in_a_session() {
    let server = MockServer::start();
    let client = server.sign_in();
    let dir = temp_dir("upload-large");
    let path = dir.join("big.bin");
    let total = 4 * 1024 * 1024 + 10;
    std::fs::write(&path, vec![7u8; total]).unwrap();
    server.json(
        "POST",
        &format!("{G}/me/drive/root:/big.bin:/createUploadSession"),
        200,
        json!({ "uploadUrl": "https://contoso-my.sharepoint.com/upload/session-1" }),
    );
    server.on("PUT", "https://contoso-my.sharepoint.com/upload/", |_| {
        Reply::json(201, graph_item("01BIG", "big.bin", false))
    });
    let it = upload(&client, "", "", &path).await.unwrap();
    assert_eq!(it.id, "01BIG");
    let session = server.requests_to(&format!("{G}/me/drive/root:/big.bin:/createUploadSession"));
    assert_eq!(
        session[0].json(),
        json!({ "item": { "@microsoft.graph.conflictBehavior": "rename" } })
    );
    let put = server.requests_to("https://contoso-my.sharepoint.com/upload/");
    assert_eq!(put.len(), 1);
    assert_eq!(put[0].body.len(), total);
    assert_eq!(
        put[0].header("content-range"),
        Some(format!("bytes 0-{}/{total}", total - 1).as_str())
    );
    // The upload address is pre-authorised: no token goes with it.
    assert_eq!(bearer(&put[0]), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn an_upload_needs_a_readable_file_and_an_item_back() {
    let server = MockServer::start();
    let client = server.sign_in();
    let dir = temp_dir("upload-bad");
    assert!(
        err_text(upload(&client, "", "", &dir.join("missing.txt")).await).contains("Cannot read")
    );
    assert!(err_text(upload(&client, "", "", &dir).await).contains("Not a file"));
    assert!(upload(&client, "", "", Path::new("/")).await.is_err());
    let path = dir.join("a.txt");
    std::fs::write(&path, b"a").unwrap();
    assert!(upload(&client, "a/b", "", &path).await.is_err());
    assert!(upload(&client, "b!d", "..", &path).await.is_err());
    assert!(server.requests().is_empty());
    server.json("PUT", &format!("{G}/"), 200, json!({ "unexpected": true }));
    assert!(err_text(upload(&client, "", "", &path).await).contains("no item"));
    server.on("PUT", &format!("{G}/"), |_| Reply::text(507, "full"));
    assert!(err_text(upload(&client, "", "", &path).await).contains("HTTP 507"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_new_folder_is_posted_to_its_parent() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("POST", &format!("{G}/"), |_| {
        Reply::json(201, graph_item("01NEW", "Plans", true))
    });
    let f = new_folder(&client, "", "", "  Plans ").await.unwrap();
    assert!(f.is_folder);
    new_folder(&client, "b!lib", "", "Plans").await.unwrap();
    new_folder(&client, "b!lib", "01P", "Plans").await.unwrap();
    let sent = server.requests_to(&format!("{G}/"));
    assert_eq!(
        sent.iter().map(|r| r.path()).collect::<Vec<_>>(),
        [
            "/v1.0/me/drive/root/children",
            "/v1.0/drives/b!lib/root/children",
            "/v1.0/drives/b!lib/items/01P/children",
        ]
    );
    assert_eq!(
        sent[0].json(),
        json!({ "name": "Plans", "folder": {}, "@microsoft.graph.conflictBehavior": "rename" })
    );
    for bad in ["", "   ", "a/b", "what?", "x:y"] {
        assert!(
            err_text(new_folder(&client, "", "", bad).await).contains("isn't allowed"),
            "{bad}"
        );
    }
    assert!(new_folder(&client, "..", "", "ok").await.is_err());
    assert_eq!(server.requests().len(), 3);
    server.json("POST", &format!("{G}/"), 201, json!({}));
    assert!(err_text(new_folder(&client, "", "", "x").await).contains("had no item"));
}

#[tokio::test]
async fn delete_and_rename_change_the_item() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("DELETE", &format!("{G}/drives/b!d/items/01A"), |_| {
        Reply::status(204)
    });
    server.on("PATCH", &format!("{G}/me/drive/items/01A"), |_| {
        Reply::json(200, graph_item("01A", "New name.docx", false))
    });
    delete(&client, "b!d", "01A").await.unwrap();
    assert_eq!(
        server.requests_to(&format!("{G}/drives/b!d/items/01A"))[0].method,
        "DELETE"
    );
    assert!(err_text(delete(&client, "b!d", "01MISSING").await).contains("HTTP 404"));
    assert!(delete(&client, "b!d", "..").await.is_err());
    rename(&client, "", "01A", " New name.docx ").await.unwrap();
    let sent = server.requests_to(&format!("{G}/me/drive/items/01A"));
    assert_eq!(sent[0].method, "PATCH");
    assert_eq!(sent[0].json(), json!({ "name": "New name.docx" }));
    for bad in ["", "dot.", "a/b", "<x>"] {
        assert!(
            err_text(rename(&client, "", "01A", bad).await).contains("isn't allowed"),
            "{bad}"
        );
    }
    assert!(!bad_name("Fine name.txt"));
    assert!(err_text(rename(&client, "", "01B", "x.txt").await).contains("HTTP 404"));
}

// ---------------------------------------------------------------------------
// Thumbnails, previews and local copies (in OST's cache: removed after)

#[tokio::test]
async fn a_thumbnail_is_fetched_once_and_kept() {
    let server = MockServer::start();
    let client = server.sign_in();
    let id = unique_id();
    let it = file_item(&id, "pic.png");
    let url = format!("{G}/drives/b!d/items/{id}/thumbnails/0/c320x180/content");
    server.on("GET", &url, |_| {
        Reply::bytes(200, "image/jpeg", b"JPEG".to_vec())
    });
    let path = thumbnail(&client, &it).await.unwrap().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"JPEG");
    assert!(
        path.ends_with(format!("ost/thumbs/{id}-c320x180.jpg")),
        "{}",
        path.display()
    );
    // Again: the kept copy.
    assert_eq!(thumbnail(&client, &it).await.unwrap(), Some(path.clone()));
    assert_eq!(server.requests_to(&url).len(), 1);
    std::fs::remove_file(&path).unwrap();
    // A file with no picture (404, or an empty one): none.
    let none = file_item(&unique_id(), "x.bin");
    assert_eq!(
        thumbnail_sized(&client, &none, "medium").await.unwrap(),
        None
    );
    let empty_id = unique_id();
    let empty = file_item(&empty_id, "e.png");
    server.on("GET", &format!("{G}/drives/b!d/items/{empty_id}/"), |_| {
        Reply::bytes(200, "image/jpeg", Vec::new())
    });
    assert_eq!(thumbnail(&client, &empty).await.unwrap(), None);
    // Sizes are checked before they go into the path.
    assert!(err_text(thumbnail_sized(&client, &it, "../x").await).contains("Not a thumbnail size"));
    let mut bad = it.clone();
    bad.id = "..".into();
    assert!(thumbnail(&client, &bad).await.is_err());
}

#[tokio::test]
async fn previews_by_kind_through_graph() {
    let server = MockServer::start();
    let client = server.sign_in();
    // Nothing to preview: nothing asked.
    let zip = file_item("01Z", "a.zip");
    assert_eq!(preview(&client, &zip).await.unwrap().kind, "none");
    let mut folder = file_item("01F", "a.txt");
    folder.is_folder = true;
    assert_eq!(preview(&client, &folder).await.unwrap().kind, "none");
    assert!(server.requests().is_empty());
    // Text: its start, inline.
    server.on("GET", &format!("{G}/drives/b!d/items/01T/content"), |_| {
        Reply::text(200, "line one\nline two")
    });
    let p = preview(&client, &file_item("01T", "notes.md"))
        .await
        .unwrap();
    assert_eq!(
        p,
        Preview {
            kind: "text".into(),
            text: "line one\nline two".into(),
            path: String::new()
        }
    );
    // An Office file: converted to PDF, saved in the cache.
    let doc_id = unique_id();
    server.on(
        "GET",
        &format!("{G}/drives/b!d/items/{doc_id}/content"),
        |req| {
            assert_eq!(req.query("format").as_deref(), Some("pdf"));
            Reply::bytes(200, "application/pdf", b"%PDF-1.7".to_vec())
        },
    );
    let p = preview(&client, &file_item(&doc_id, "Plan.DOCX"))
        .await
        .unwrap();
    assert_eq!(p.kind, "pdf");
    let path = p.path.strip_prefix("file://").unwrap().to_string();
    assert!(
        path.ends_with(&format!("ost/preview/{doc_id}.pdf")),
        "{path}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"%PDF-1.7");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
    std::fs::remove_file(&path).unwrap();
    // A picture: as it is, by its own extension.
    let img_id = unique_id();
    server.on(
        "GET",
        &format!("{G}/drives/b!d/items/{img_id}/content"),
        |req| {
            assert_eq!(req.query("format"), None);
            Reply::bytes(200, "image/png", b"PNG".to_vec())
        },
    );
    let p = preview(&client, &file_item(&img_id, "shot.PNG"))
        .await
        .unwrap();
    assert_eq!(p.kind, "image");
    let path = p.path.strip_prefix("file://").unwrap().to_string();
    assert!(path.ends_with(&format!("{img_id}.png")), "{path}");
    std::fs::remove_file(&path).unwrap();
    // A file Graph can't give.
    assert!(
        err_text(preview(&client, &file_item("01NONE", "gone.pdf")).await).contains("HTTP 404")
    );
}

#[tokio::test]
async fn open_in_app_saves_a_copy_in_the_cache() {
    let server = MockServer::start();
    let client = server.sign_in();
    let id = unique_id();
    server.on("GET", &format!("{G}/drives/b!d/items/{id}/content"), |_| {
        Reply::bytes(200, "application/octet-stream", b"DOCX".to_vec())
    });
    let it = file_item(&id, "Budget.xlsx");
    let path = local_copy(&client, &it).await.unwrap();
    assert!(
        // (This profile's own folder: TASK-0996.)
        path.ends_with(format!("open/{id}/Budget.xlsx"))
            && path.display().to_string().contains("/ost/accounts/"),
        "{}",
        path.display()
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"DOCX");
    // Only you can read it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
    // Replaced each time, as long as nobody changed it.
    let again = local_copy(&client, &it).await.unwrap();
    assert_eq!(again, path);
    // Saved from its app: kept as it is, the new copy beside it.
    std::fs::write(&path, b"my edits").unwrap();
    let third = local_copy(&client, &it).await.unwrap();
    assert!(
        third.ends_with(format!("open/{id}/Budget (2).xlsx")),
        "{}",
        third.display()
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"my edits");
    assert_eq!(std::fs::read(&third).unwrap(), b"DOCX");
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    let mut folder = it.clone();
    folder.is_folder = true;
    assert!(err_text(local_copy(&client, &folder).await).contains("is a folder"));
    let mut bad = it.clone();
    bad.id = "..".into();
    assert!(local_copy(&client, &bad).await.is_err());
    // Graph refused: no copy.
    let refused = unique_id();
    server.on("GET", &format!("{G}/drives/b!d/items/{refused}/"), |_| {
        Reply::text(403, "no")
    });
    assert!(
        err_text(local_copy(&client, &file_item(&refused, "r.txt")).await).contains("HTTP 403")
    );
    let left = path.parent().unwrap().parent().unwrap().join(&refused);
    let _ = std::fs::remove_dir_all(left);
}

#[tokio::test]
async fn open_in_app_decides_on_the_name_the_copy_gets() {
    let server = MockServer::start();
    let client = server.sign_in();
    let id = unique_id();
    server.on("GET", &format!("{G}/drives/b!d/items/{id}/content"), |_| {
        Reply::bytes(200, "application/octet-stream", b"DATA".to_vec())
    });
    let office = |n: &str| n.to_ascii_lowercase().ends_with(".docx");
    // The item's own name decides, whatever a message called it.
    let other = file_item(&id, "payload.desktop");
    let err = err_text(local_copy_if(&client, &other, office).await);
    assert!(err.contains("payload.desktop"), "{err}");
    // Refused before anything is downloaded.
    assert!(
        server
            .requests_to(&format!("{G}/drives/b!d/items/{id}/content"))
            .is_empty()
    );
    // A path in the name: the file name the copy would get is what counts.
    let tricky = file_item(&id, "Report.docx/../payload.desktop");
    assert!(local_copy_if(&client, &tricky, office).await.is_err());
    // An Office file is copied as before.
    let doc = file_item(&id, "Report.docx");
    let path = local_copy_if(&client, &doc, office).await.unwrap();
    assert!(
        path.ends_with(format!("open/{id}/Report.docx")),
        "{}",
        path.display()
    );
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

// ---------------------------------------------------------------------------
// Home, Shared and People (from your OneDrive's services)

#[tokio::test]
async fn home_shared_and_people_read_your_onedrives_services() {
    let server = MockServer::start();
    let client = own_client(&server);
    my_onedrive(&server);
    let empty = json!({ "value": json!({ "files": [] }).to_string() });
    server.json(
        "GET",
        &format!("{MY}/_api/sp.RecentFileCollection."),
        200,
        empty,
    );
    assert!(recent(&client).await.unwrap().is_empty());
    let asked = server.requests_to(&format!("{MY}/_api/sp.RecentFileCollection."));
    assert_eq!(asked.len(), 2, "DeltaSync and GetRecentFiles");
    assert!(asked.iter().all(|r| bearer(r) == Some("Bearer test-sp")));
    assert!(shared_with_me(&client).await.unwrap().is_empty());
    assert!(by_people(&client).await.unwrap().is_empty());
    assert!(
        !server
            .requests_to(&format!("{MY}/_api/sp.SharedWithMeItemCollection"))
            .is_empty()
    );
    // The recent service down: an error.
    server.on(
        "GET",
        &format!("{MY}/_api/sp.RecentFileCollection.DeltaSync"),
        |_| Reply::text(500, "down"),
    );
    assert!(recent(&client).await.is_err());
    assert!(shared_with_me(&client).await.is_err());
    assert!(by_people(&client).await.is_err());
}
