// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Adding, renaming and removing tabs against the local test server
//! (src/test_support.rs): the chat service's thread properties, the middle
//! tier's app lists and Graph's sharing links, as Teams sends them.

use super::*;
use crate::api::client::HttpError;
use crate::test_support::{MockServer, Reply, Request};
use serde_json::{Value, json};

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";

fn enc(s: &str) -> String {
    tabs::encode_uri_component(s)
}

/// The thread's URL on the chat service.
fn thread_url(thread: &str) -> String {
    format!("{CHAT}/v1/threads/{}", enc(thread))
}

/// The URL a tab property is PUT to.
fn property_url(thread: &str, tab: &str) -> String {
    format!("{}/properties?name={}", thread_url(thread), enc(tab))
}

/// A thread whose properties hold `tabs` (each a tab's JSON, stored as a
/// string as the chat service keeps it).
fn serve_tabs(server: &MockServer, thread: &str, tabs: &[Value]) {
    let raw: Vec<String> = tabs.iter().map(Value::to_string).collect();
    serve_raw_tabs(server, thread, &raw);
}

/// [`serve_tabs`] with the properties' text as given (its key order kept).
fn serve_raw_tabs(server: &MockServer, thread: &str, tabs: &[String]) {
    let mut props = serde_json::Map::new();
    for t in tabs {
        let v: Value = serde_json::from_str(t).unwrap();
        let id = v["id"].as_str().unwrap().to_string();
        props.insert(id, Value::String(t.clone()));
    }
    props.insert("topic".into(), json!("A chat"));
    server.json(
        "GET",
        &format!("{}?view=msnp24Equivalent", thread_url(thread)),
        200,
        json!({ "id": thread, "properties": props }),
    );
}

fn accept_puts(server: &MockServer) {
    server.on("PUT", &format!("{CHAT}/v1/"), |_| Reply::status(200));
}

fn puts(server: &MockServer) -> Vec<Request> {
    server
        .requests()
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect()
}

/// The tab property a PUT carries (its single key and value).
fn put_property_value(req: &Request) -> (String, Value) {
    let body = req.json();
    let (k, v) = body.as_object().unwrap().iter().next().unwrap();
    (k.clone(), v.clone())
}

fn tab_json(id: &str, name: &str, order: i64) -> Value {
    json!({
        "id": id,
        "name": name,
        "order": order,
        "definitionId": WEB_APP,
        "directive": "webpage-tab",
        "settings": {"url": "https://example.test/", "websiteUrl": "https://example.test/", "dateAdded": "2026-11-16T10:00:00.000Z"},
    })
}

fn new_tab_id() -> String {
    format!("tab::{}", uuid::Uuid::new_v4())
}

fn status_of(e: &anyhow::Error) -> Option<u16> {
    e.chain()
        .find_map(|c| c.downcast_ref::<HttpError>())
        .map(|h| h.status)
}

#[tokio::test]
async fn thread_properties_come_from_the_thread_or_the_channel_post() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = "19:props-chat@thread.v2";
    server.json(
        "GET",
        &thread_url(thread),
        200,
        json!({"properties": {"topic": "Hello"}}),
    );
    let props = thread_properties(&client, thread).await.unwrap();
    assert_eq!(props["topic"], "Hello");
    let sent = server.requests_to(&thread_url(thread));
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].query("view").as_deref(), Some("msnp24Equivalent"));
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );

    // A channel meeting's tabs live on its post.
    let channel = "19:meet-channel@thread.tacv2";
    let post_url = format!(
        "{CHAT}/v1/users/ME/conversations/{}/messages/1700000000123",
        enc(channel)
    );
    server.json("GET", &post_url, 200, json!({"id": "1700000000123"}));
    let props = thread_properties(&client, &format!("{channel};messageid=1700000000123"))
        .await
        .unwrap();
    // No properties: null.
    assert!(props.is_null());
    assert_eq!(server.requests_to(&post_url).len(), 1);
}

#[tokio::test]
async fn ids_that_are_not_conversations_never_reach_a_url() {
    let server = MockServer::start();
    let client = server.sign_in();
    for bad in ["abc", "19:a/b@thread.v2", "19:x?y", ""] {
        assert!(thread_properties(&client, bad).await.is_err(), "{bad}");
    }
    // A bad tab id is refused too.
    assert!(
        remove_property(&client, "19:ok@thread.v2", "tab::not-a-guid")
            .await
            .is_err()
    );
    assert!(chat_member_upns(&client, "not-a-thread").await.is_err());
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn thread_errors_keep_their_status() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = "19:throttled@thread.v2";
    server.on("GET", &thread_url(thread), |_| {
        Reply::text(429, "quota").header("retry-after", "0")
    });
    let e = thread_properties(&client, thread).await.unwrap_err();
    assert_eq!(status_of(&e), Some(429));
    server.on("GET", &thread_url(thread), |_| Reply::text(500, "boom"));
    let e = add_website(
        &client,
        thread,
        false,
        "Site",
        "https://example.test",
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(status_of(&e), Some(500));
    // Nothing was written.
    assert!(puts(&server).is_empty());
}

#[tokio::test]
async fn removing_a_tab_sets_its_property_to_null_or_empty_on_a_post() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let tab = new_tab_id();
    let thread = "19:remove-chat@thread.v2";
    remove_property(&client, thread, &tab).await.unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].url, property_url(thread, &tab));
    assert_eq!(sent[0].json(), json!({ tab.clone(): null }));
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );

    // A channel meeting's post: cleared with "".
    let channel = "19:meeting-remove@thread.tacv2";
    remove_property(&client, &format!("{channel};messageid=42"), &tab)
        .await
        .unwrap();
    let sent = puts(&server);
    assert_eq!(
        sent[1].url,
        format!(
            "{CHAT}/v1/users/ME/conversations/{}/messages/42/properties?name={}",
            enc(channel),
            enc(&tab)
        )
    );
    assert_eq!(sent[1].json(), json!({ tab: "" }));
}

#[tokio::test]
async fn thread_flags_are_set_true_or_cleared() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let thread = "19:flags@thread.v2";
    let name = "defaultTabHiddenApps::ChannelPageTab";
    put_thread_flag(&client, thread, name, true).await.unwrap();
    put_thread_flag(&client, thread, name, false).await.unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].url, property_url(thread, name));
    assert_eq!(sent[0].json(), json!({ name: true }));
    assert_eq!(sent[1].json(), json!({ name: null }));

    // Only defaultTabHiddenApps:: flags, never on a post.
    assert!(
        put_thread_flag(&client, thread, "topic", true)
            .await
            .is_err()
    );
    assert!(
        put_thread_flag(&client, thread, "defaultTabHiddenApps::a&b", true)
            .await
            .is_err()
    );
    assert!(
        put_thread_flag(&client, &format!("{thread};messageid=5"), name, true)
            .await
            .is_err()
    );
    assert_eq!(puts(&server).len(), 2);
}

#[tokio::test]
async fn renaming_keeps_the_property_and_stores_the_name_encoded() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let thread = "19:rename-chat@thread.v2";
    let tab = new_tab_id();
    let other = new_tab_id();
    serve_tabs(
        &server,
        thread,
        &[
            tab_json(&tab, "Old%20name", 110000),
            tab_json(&other, "Taken", 120000),
        ],
    );
    rename_property(&client, thread, &tab, "New name")
        .await
        .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].url, property_url(thread, &tab));
    let (key, value) = put_property_value(&sent[0]);
    assert_eq!(key, tab);
    // In place: the keys keep their order, only the name changes.
    assert_eq!(
        value.as_str().unwrap(),
        tab_json(&tab, "Old%20name", 110000)
            .to_string()
            .replace("Old%20name", "New%20name")
    );

    // A name another tab has: Teams' error, nothing sent.
    let e = rename_property(&client, thread, &tab, "taken")
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("already have a tab"), "{e}");
    let e = rename_property(&client, thread, &new_tab_id(), "Fresh")
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("No such tab"));
    assert_eq!(puts(&server).len(), 1);
}

#[tokio::test]
async fn settings_rewrite_a_client_tab_in_place_and_a_service_tab_in_teams_shape() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let thread = "19:settings-chan@thread.tacv2";
    let made = new_tab_id();
    let service = new_tab_id();
    serve_tabs(
        &server,
        thread,
        &[
            json!({
                "id": made, "order": 110000, "definitionId": LISTS_APP,
                "directive": "extension-tab", "name": "Untitled%20list", "type": "tab:",
                "settings": {"subtype": "extension", "url": "https://old.example.test/", "dateAdded": "2026-11-16"},
            }),
            json!({
                "id": service, "name": "Notes", "definitionId": "notes-app",
                "directive": "extension-tab", "order": 20000.5, "replyChainId": null,
                "isUnconfigured": true, "settings": {"subtype": ""},
            }),
        ],
    );
    // Not https: refused before anything is read.
    assert!(
        set_settings(
            &client,
            thread,
            &made,
            &json!({"contentUrl": "ftp://x.example.test/"})
        )
        .await
        .is_err()
    );
    assert!(server.requests().is_empty());

    set_settings(
        &client,
        thread,
        &made,
        &json!({
            "contentUrl": "https://contoso.sharepoint.com/list",
            "suggestedDisplayName": "OST test list",
            "entityId": "list-1",
        }),
    )
    .await
    .unwrap();
    set_settings(
        &client,
        thread,
        &service,
        &json!({
            "contentUrl": "https://notes.example.test/s",
            "websiteUrl": "https://notes.example.test/w",
            "entityId": "sec",
            "removeUrl": "https://notes.example.test/r",
        }),
    )
    .await
    .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 2);
    let (_, first) = put_property_value(&sent[0]);
    let first = first.as_str().unwrap();
    assert!(first.contains(r#""name":"OST%20test%20list""#), "{first}");
    assert!(first.contains(r#""url":"https://contoso.sharepoint.com/list""#));
    assert!(first.contains(r#""entityId":"list-1""#));
    assert!(first.contains(r#""dateAdded":"2026-11-16""#));
    let (_, second) = put_property_value(&sent[1]);
    let second: Value = serde_json::from_str(second.as_str().unwrap()).unwrap();
    assert_eq!(second["tabType"], "tab:");
    assert_eq!(second["order"], json!(20000.5));
    assert_eq!(second["replyChainId"], json!(0));
    assert_eq!(second["settings"]["subtype"], "extension");
    assert_eq!(
        second["settings"]["websiteUrl"],
        "https://notes.example.test/w"
    );
    assert_eq!(
        second["settings"]["removeUrl"],
        "https://notes.example.test/r"
    );
    assert!(second.get("isUnconfigured").is_none());

    let e = set_settings(
        &client,
        thread,
        &new_tab_id(),
        &json!({"contentUrl": "https://a.example.test/"}),
    )
    .await
    .unwrap_err();
    assert!(format!("{e}").contains("No such tab"));
}

#[tokio::test]
async fn a_website_tab_is_put_after_the_others_and_announced() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let thread = "19:website-chat@thread.v2";
    serve_tabs(&server, thread, &[tab_json(&new_tab_id(), "Docs", 130000)]);
    let messages = format!("{CHAT}/v1/users/ME/conversations/{}/messages", enc(thread));
    server.on("POST", &messages, |req| {
        let body = req.json();
        assert_eq!(
            body["content"],
            "I added a tab at the top of this chat. Check it out!"
        );
        assert_eq!(body["messagetype"], "Text");
        assert_eq!(body["imdisplayname"], "Test User");
        let files: Value =
            serde_json::from_str(body["properties"]["files"].as_str().unwrap()).unwrap();
        assert_eq!(files[0]["fileName"], "Docs (new)");
        assert_eq!(files[0]["type"], "deeplink");
        Reply::json(201, json!({"OriginalArrivalTime": 1700000000999_i64}))
    });
    let id = add_website(
        &client,
        thread,
        false,
        "  Docs (new) ",
        "https://example.test/docs",
        true,
    )
    .await
    .unwrap();
    assert!(id.starts_with("tab::"));
    let sent = puts(&server);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].url, property_url(thread, &id));
    let (_, first) = put_property_value(&sent[0]);
    let first = first.as_str().unwrap();
    assert!(
        first.starts_with(&format!(
            r#"{{"id":"{id}","order":140000,"definitionId":"com.microsoft.teamspace.tab.web","directive":"webpage-tab","type":"tab:","settings":{{"url":"https://example.test/docs","websiteUrl":"https://example.test/docs","dateAdded":""#
        )),
        "{first}"
    );
    assert!(first.ends_with(r#""name":"Docs (new)"}"#), "{first}");
    let (_, second) = put_property_value(&sent[1]);
    assert_eq!(
        second.as_str().unwrap(),
        format!(
            "{},\"replyChainId\":\"1700000000999\"}}",
            &first[..first.len() - 1]
        )
    );
    assert_eq!(server.requests_to(&messages).len(), 1);
    // Website is now among this session's apps.
    assert!(USED.lock().unwrap().iter().any(|a| a == WEB_APP));
}

#[tokio::test]
async fn a_website_tab_is_checked_before_anything_is_sent() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = "19:website-bad@thread.v2";
    assert!(
        add_website(&client, thread, true, " ", "https://example.test", false)
            .await
            .is_err()
    );
    let long = "x".repeat(129);
    assert!(
        add_website(&client, thread, true, &long, "https://example.test", false)
            .await
            .is_err()
    );
    for url in ["", "ftp://example.test", "https://bad host"] {
        let e = add_website(&client, thread, true, "Site", url, false)
            .await
            .unwrap_err();
        assert!(format!("{e}").contains("valid URL"), "{url}: {e}");
    }
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_channel_meetings_website_tab_is_named_encoded_and_not_announced() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let channel = "19:meeting-site@thread.tacv2";
    let post = format!("{channel};messageid=1700000000001");
    let post_url = format!(
        "{CHAT}/v1/users/ME/conversations/{}/messages/1700000000001",
        enc(channel)
    );
    server.json("GET", &post_url, 200, json!({"properties": {}}));
    let id = add_website(
        &client,
        &post,
        true,
        "Website (Link)",
        "https://example.test",
        true,
    )
    .await
    .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1, "no post, no reply chain");
    assert_eq!(
        sent[0].url,
        format!("{post_url}/properties?name={}", enc(&id))
    );
    let (_, v) = put_property_value(&sent[0]);
    let v = v.as_str().unwrap();
    assert!(v.contains(r#""name":"Website%20(Link)""#), "{v}");
    // The first tab goes after the wall.
    assert!(v.contains(r#""order":110000"#), "{v}");
    assert!(server.requests().iter().all(|r| r.method != "POST"));
}

#[tokio::test]
async fn an_announcement_without_an_id_fails_the_add() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let thread = "19:no-post-id@thread.tacv2";
    serve_tabs(&server, thread, &[]);
    server.json(
        "POST",
        &format!("{CHAT}/v1/users/ME/conversations/"),
        201,
        json!({}),
    );
    let e = add_website(&client, thread, true, "Site", "https://example.test", true)
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("no id"), "{e}");
    // The tab was saved; the reply chain never was.
    assert_eq!(puts(&server).len(), 1);
}

/// An app whose valid domain is `apps.example.test`.
fn serve_app(server: &MockServer, app: &str) {
    server.mint_tokens();
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/definitions/{app}"),
        200,
        json!({"id": app, "validDomains": ["apps.example.test"]}),
    );
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/sites/root",
        200,
        json!({"siteCollection": {"hostname": "contoso.sharepoint.com"}}),
    );
}

#[tokio::test]
async fn an_app_tab_is_saved_as_teams_extension_tab_and_announced() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let app = "0a1b2c3d-app-tab-announced";
    serve_app(&server, app);
    let thread = "19:app-tab@thread.tacv2";
    serve_tabs(
        &server,
        thread,
        &[tab_json(&new_tab_id(), "OST%20Notebook", 110000)],
    );
    server.json(
        "POST",
        &format!("{CHAT}/v1/users/ME/conversations/{}/messages", enc(thread)),
        201,
        json!({"OriginalArrivalTime": 1700000000777_i64}),
    );
    let settings = json!({
        "contentUrl": "https://apps.example.test/tab?x=1",
        "websiteUrl": "https://apps.example.test/web",
        "entityId": "e1",
        "suggestedDisplayName": "OST Notebook",
    });
    let id = add_app_tab(&client, thread, true, app, "Notebook app", &settings, true)
        .await
        .unwrap();
    let defs = server.requests_to(&format!("{MT}/beta/users/apps/definitions/{app}"));
    assert_eq!(defs.len(), 1);
    assert!(
        defs[0]
            .header("authorization")
            .unwrap()
            .starts_with("Bearer ")
    );
    let sent = puts(&server);
    assert_eq!(sent.len(), 2);
    let (_, v) = put_property_value(&sent[0]);
    let v = v.as_str().unwrap();
    assert!(
        v.starts_with(&format!(
            r#"{{"id":"{id}","order":120000,"definitionId":"{app}","directive":"extension-tab","name":"OST%20Notebook (1)","type":"tab:","settings":{{"subtype":"extension","url":"https://apps.example.test/tab?x=1","websiteUrl":"https://apps.example.test/web","entityId":"e1","dateAdded":"#
        )),
        "{v}"
    );
    let (_, chained) = put_property_value(&sent[1]);
    assert!(
        chained
            .as_str()
            .unwrap()
            .ends_with(r#","replyChainId":"1700000000777"}"#)
    );
    let post = server
        .requests()
        .into_iter()
        .find(|r| r.method == "POST" && r.url.contains("/messages"))
        .unwrap();
    assert_eq!(
        post.json()["content"],
        "I added a tab at the top of this channel. Check it out!"
    );
}

#[tokio::test]
async fn an_app_tab_off_the_apps_domains_is_refused() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let app = "0a1b2c3d-app-tab-refused";
    serve_app(&server, app);
    let thread = "19:app-tab-refused@thread.v2";
    serve_tabs(&server, thread, &[]);
    let e = add_app_tab(
        &client,
        thread,
        false,
        app,
        "App",
        &json!({"contentUrl": "https://evil.example.test/tab"}),
        false,
    )
    .await
    .unwrap_err();
    assert!(format!("{e}").contains("valid domains"), "{e}");
    // Not https, or not an app: refused before any request.
    let before = server.requests().len();
    assert!(
        add_app_tab(&client, thread, false, app, "App", &json!({}), false)
            .await
            .is_err()
    );
    assert!(
        add_app_tab(
            &client,
            thread,
            false,
            "a/b",
            "App",
            &json!({"contentUrl": "https://apps.example.test/"}),
            false
        )
        .await
        .is_err()
    );
    assert_eq!(server.requests().len(), before);
    assert!(puts(&server).is_empty());

    // The app's name when the page suggests none; no post without `post`.
    add_app_tab(
        &client,
        thread,
        false,
        app,
        "App name",
        &json!({"contentUrl": "https://apps.example.test/ok", "suggestedDisplayName": "  "}),
        false,
    )
    .await
    .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    let (_, v) = put_property_value(&sent[0]);
    assert!(v.as_str().unwrap().contains(r#""name":"App%20name""#));
}

#[tokio::test]
async fn list_and_page_tabs_are_put_as_teams_makes_them() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let channel = "19:lists-pages@thread.tacv2";
    serve_tabs(
        &server,
        channel,
        &[tab_json(&new_tab_id(), "Untitled%20list", 110000)],
    );

    let list = add_list_tab(&client, channel, true).await.unwrap();
    let page = add_new_page_tab(&client, channel).await.unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].url, property_url(channel, &list));
    let (_, v) = put_property_value(&sent[0]);
    let v: Value = serde_json::from_str(v.as_str().unwrap()).unwrap();
    assert_eq!(v["definitionId"], LISTS_APP);
    assert_eq!(v["name"], "Untitled%20list (1)");
    assert_eq!(v["order"], json!(120000));
    assert_eq!(v["settings"]["url"], list_tab_url(true));

    assert_eq!(sent[1].url, property_url(channel, &page));
    let (_, v) = put_property_value(&sent[1]);
    let v: Value = serde_json::from_str(v.as_str().unwrap()).unwrap();
    assert_eq!(v["definitionId"], PAGES_APP);
    assert_eq!(v["directive"], "channel-page-tab");
    assert_eq!(v["name"], "Untitled%20page");
    assert_eq!(v["settings"]["isTabNameSynced"], false);
    assert_eq!(
        v["settings"]["creatorUserMri"].as_str(),
        client.self_mri().as_deref()
    );
    assert!(v["settings"].get("componentUrl").is_none());
}

#[tokio::test]
async fn a_stand_in_page_is_provisioned_once_with_its_link() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let channel = "19:lie-page@thread.tacv2";
    let existing = new_tab_id();
    serve_tabs(&server, channel, &[tab_json(&existing, "Page", 110000)]);
    let link = "https://contoso.sharepoint.com/:fl:/g/page";
    // Only SharePoint links over https.
    for bad in [
        "https://evil.example.test/x",
        "ftp://contoso.sharepoint.com/x",
        "nope",
    ] {
        assert!(
            provision_lie_page(&client, channel, &new_tab_id(), bad)
                .await
                .is_err()
        );
    }
    assert!(server.requests().is_empty());
    // A tab with that id already: refused.
    let e = provision_lie_page(&client, channel, &existing, link)
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("already there"));

    let tab = new_tab_id();
    provision_lie_page(&client, channel, &tab, link)
        .await
        .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    let (_, v) = put_property_value(&sent[0]);
    let v: Value = serde_json::from_str(v.as_str().unwrap()).unwrap();
    assert_eq!(v["id"], tab.as_str());
    assert_eq!(v["order"], json!(10));
    assert_eq!(v["settings"]["componentUrl"], link);
    assert_eq!(v["settings"]["isTabNameSynced"], false);
    // "Page" is taken: Teams numbers it.
    assert_eq!(v["name"], "Page (1)");
}

#[tokio::test]
async fn a_new_page_tab_gets_its_link_once_loop_made_the_page() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let channel = "19:page-link@thread.tacv2";
    let tab = new_tab_id();
    serve_raw_tabs(
        &server,
        channel,
        &[format!(
            r#"{{"id":"{tab}","order":110000,"definitionId":"{PAGES_APP}","directive":"channel-page-tab","type":"tab:","settings":{{"isLieChannelPageTab":false,"isTabNameSynced":false,"creatorUserMri":"8:orgid:x","dateAdded":"d"}},"name":"Untitled%20page"}}"#
        )],
    );
    let link = "https://contoso.sharepoint.com/:fl:/g/made";
    assert!(
        set_page_component_url(&client, channel, &tab, "https://example.test/x")
            .await
            .is_err()
    );
    let e = set_page_component_url(&client, channel, &new_tab_id(), link)
        .await
        .unwrap_err();
    assert!(format!("{e}").contains("No such tab"));
    set_page_component_url(&client, channel, &tab, link)
        .await
        .unwrap();
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    let (_, v) = put_property_value(&sent[0]);
    let v = v.as_str().unwrap();
    assert!(
        v.ends_with(&format!(
            r#""settings":{{"isLieChannelPageTab":false,"isTabNameSynced":false,"dateAdded":"d","componentUrl":"{link}"}},"name":"Untitled%20page"}}"#
        )),
        "{v}"
    );
}

fn share_url(link: &str) -> String {
    format!(
        "https://graph.microsoft.com/v1.0/shares/{}/driveItem",
        share_id(link)
    )
}

#[tokio::test]
async fn a_pasted_loop_link_resolves_to_its_page() {
    let server = MockServer::start();
    let client = server.sign_in();
    let link = "https://contoso.sharepoint.com/:fl:/g/contoso/abc?nav=cz0lMkY";
    server.json(
        "GET",
        &share_url(link),
        200,
        json!({
            "id": "item-1",
            "name": "Plan.loop",
            "webUrl": "https://contoso.sharepoint.com/sites/x/Plan.loop",
            "lastModifiedBy": {"user": {"displayName": "Ada"}},
            "parentReference": {"driveId": "drive-1"},
            "sharepointIds": {"siteUrl": "https://contoso.sharepoint.com/sites/x"},
        }),
    );
    let page = resolve_page_link(&client, &format!("  {link} "))
        .await
        .unwrap();
    assert_eq!(page.name, "Plan");
    assert_eq!(page.edited_by, "Ada");
    assert_eq!(page.drive_id, "drive-1");
    assert_eq!(page.item_id, "item-1");
    assert_eq!(page.site, "https://contoso.sharepoint.com/sites/x");
    assert_eq!(page.nav, "cz0lMkY");
    let sent = server.requests_to(&share_url(link));
    assert_eq!(sent[0].header("authorization"), Some("Bearer test-graph"));
    assert!(sent[0].query("$select").unwrap().contains("sharepointIds"));

    // No site in the answer: the link's host.
    let other = "https://fabrikam.sharepoint.com/:fl:/g/y";
    server.json(
        "GET",
        &share_url(other),
        200,
        json!({"id": "i", "name": "Notes.fluid"}),
    );
    let page = resolve_page_link(&client, other).await.unwrap();
    assert_eq!(page.site, "https://fabrikam.sharepoint.com");
    assert_eq!(page.name, "Notes");
    assert_eq!(page.nav, "");

    // Not a Loop page, not a link, or not found.
    let doc = "https://contoso.sharepoint.com/:w:/g/doc";
    server.json("GET", &share_url(doc), 200, json!({"name": "Report.docx"}));
    let e = resolve_page_link(&client, doc).await.unwrap_err();
    assert!(format!("{e}").contains("isn't a Loop page"));
    assert!(
        resolve_page_link(&client, "ftp://contoso.sharepoint.com/x")
            .await
            .is_err()
    );
    let gone = "https://contoso.sharepoint.com/:fl:/g/gone";
    server.on("GET", &share_url(gone), |_| {
        Reply::text(404, "itemNotFound")
    });
    let e = resolve_page_link(&client, gone).await.unwrap_err();
    assert_eq!(status_of(&e), Some(404));
}

#[tokio::test]
async fn an_existing_page_gets_an_organization_link_and_a_tab() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    accept_puts(&server);
    let link = "https://contoso.sharepoint.com/:fl:/g/contoso/existing?nav=a%2Fb";
    server.json(
        "GET",
        &share_url(link),
        200,
        json!({
            "id": "item 2", "name": "Roadmap.loop",
            "parentReference": {"driveId": "b!drive"},
            "sharepointIds": {"siteUrl": "https://contoso.sharepoint.com/sites/team/"},
        }),
    );
    let create = "https://contoso.sharepoint.com/sites/team/_api/v2.1/drives/b!drive/items/item%202/createLink";
    server.json(
        "POST",
        create,
        200,
        json!({"link": {"webUrl": "https://contoso.sharepoint.com/:fl:/s/team/Edit?e=1"}}),
    );
    let channel = "19:existing-page@thread.tacv2";
    serve_tabs(&server, channel, &[]);
    let id = add_existing_page(&client, channel, link).await.unwrap();
    let made = server.requests_to(create);
    assert_eq!(made.len(), 1);
    assert_eq!(
        made[0].json(),
        json!({"type": "edit", "scope": "organization"})
    );
    assert!(
        made[0]
            .header("authorization")
            .unwrap()
            .starts_with("Bearer ")
    );
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].url, property_url(channel, &id));
    let (_, v) = put_property_value(&sent[0]);
    let v: Value = serde_json::from_str(v.as_str().unwrap()).unwrap();
    assert_eq!(
        v["settings"]["componentUrl"],
        "https://contoso.sharepoint.com/:fl:/s/team/Edit?e=1&nav=a%2Fb"
    );
    assert_eq!(v["settings"]["isTabNameSynced"], true);
    assert_eq!(v["name"], "Roadmap");
    assert_eq!(v["order"], json!(110000));
}

#[tokio::test]
async fn an_existing_page_off_sharepoint_or_without_a_link_is_refused() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    accept_puts(&server);
    let channel = "19:existing-bad@thread.tacv2";
    serve_tabs(&server, channel, &[]);
    // The page's site isn't SharePoint.
    let link = "https://contoso.sharepoint.com/:fl:/g/elsewhere";
    server.json(
        "GET",
        &share_url(link),
        200,
        json!({"id": "i", "name": "A.loop", "sharepointIds": {"siteUrl": "https://evil.example.test/s"}}),
    );
    let e = add_existing_page(&client, channel, link).await.unwrap_err();
    assert!(format!("{e}").contains("isn't a Loop page"));

    // SharePoint refuses the link, or answers without one.
    let link = "https://contoso.sharepoint.com/:fl:/g/refused";
    server.json(
        "GET",
        &share_url(link),
        200,
        json!({"id": "i3", "name": "B.loop", "parentReference": {"driveId": "d3"}}),
    );
    let create = "https://contoso.sharepoint.com/_api/v2.1/drives/d3/items/i3/createLink";
    server.on("POST", create, |_| Reply::text(403, "accessDenied"));
    let e = add_existing_page(&client, channel, link).await.unwrap_err();
    assert!(format!("{e:#}").contains("403"), "{e:#}");
    server.json("POST", create, 200, json!({"link": {}}));
    let e = add_existing_page(&client, channel, link).await.unwrap_err();
    assert!(format!("{e}").contains("Page link"));
    server.json(
        "POST",
        create,
        200,
        json!({"link": {"webUrl": "ftp://plain.example.test/x"}}),
    );
    assert!(add_existing_page(&client, channel, link).await.is_err());
    assert!(puts(&server).is_empty());
}

#[tokio::test]
async fn chat_members_are_listed_by_their_sign_in_names() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = "19:members@thread.v2";
    let url = format!(
        "https://graph.microsoft.com/v1.0/chats/{}/members",
        enc(thread)
    );
    server.json(
        "GET",
        &url,
        200,
        json!({"value": [
            {"email": "a@example.test"},
            {"email": ""},
            {"displayName": "No mail"},
            {"email": "b@example.test"},
        ]}),
    );
    let upns = chat_member_upns(&client, thread).await.unwrap();
    assert_eq!(upns, ["a@example.test", "b@example.test"]);
    let sent = server.requests_to(&url);
    assert_eq!(sent[0].query("$select").as_deref(), Some("email"));
    assert_eq!(sent[0].header("authorization"), Some("Bearer test-graph"));
}

#[tokio::test]
async fn chat_tabs_have_chat_menus_and_their_apps_icons() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let app = "chat-tabs-app-7f3e";
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/definitions/{app}"),
        200,
        json!({
            "largeImageUrl": "https://res.cdn.office.net/icon.png",
            "galleryTabs": [{"configurationUrl": "https://apps.example.test/config?t={theme}", "canUpdateConfiguration": true}],
        }),
    );
    let thread = "19:chat-tabs@thread.v2";
    let ext = new_tab_id();
    let web = new_tab_id();
    serve_tabs(
        &server,
        thread,
        &[
            json!({"id": ext, "name": "Board", "order": 120000, "definitionId": app,
                   "settings": {"url": "https://apps.example.test/b?tid={tid}", "entityId": "e"}, "replyChainId": "1700"}),
            tab_json(&web, "Site%20one", 110000),
        ],
    );
    let tabs = chat_tabs(&client, thread).await.unwrap();
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0].id, web);
    assert_eq!(tabs[0].name, "Site one");
    assert_eq!(tabs[0].kind, Kind::Website);
    assert!(tabs[0].opens_in_browser);
    let keys = |m: &[tabs::MenuItem]| m.iter().map(|i| i.key).collect::<Vec<_>>();
    // A chat's tabs can't move.
    assert!(!keys(&tabs[0].menu).contains(&"moveLeft"));
    assert!(!keys(&tabs[0].context_menu).contains(&"moveRight"));
    assert!(keys(&tabs[0].menu).contains(&"copyLink"));
    let board = &tabs[1];
    assert_eq!(board.kind, Kind::Extension);
    assert_eq!(board.icon, "https://res.cdn.office.net/icon.png");
    assert!(keys(&board.menu).contains(&"updateTab"));
    assert_eq!(
        board.config_url,
        "https://apps.example.test/config?t={theme}"
    );
    assert_eq!(board.conversation, "1700");
    assert_eq!(
        board.content_url,
        format!(
            "https://apps.example.test/b?tid={}",
            crate::test_support::TENANT
        )
    );

    // A channel meeting's tabs keep Move but have no Copy link.
    let channel = "19:meeting-tabs@thread.tacv2";
    let post_url = format!(
        "{CHAT}/v1/users/ME/conversations/{}/messages/99",
        enc(channel)
    );
    server.json(
        "GET",
        &post_url,
        200,
        json!({"properties": {web.clone(): tab_json(&web, "Site", 110000)}}),
    );
    let tabs = chat_tabs(&client, &format!("{channel};messageid=99"))
        .await
        .unwrap();
    assert_eq!(tabs.len(), 1);
    let k = keys(&tabs[0].menu);
    assert!(k.contains(&"moveLeft") && k.contains(&"moveRight"));
    assert!(!k.contains(&"copyLink"));
}

#[tokio::test]
async fn apps_usage_puts_this_sessions_apps_first() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    record_used("usage-session-app-31");
    let url = format!("{MT}/beta/users/apps/usage");
    server.json(
        "GET",
        &url,
        200,
        json!({"value": {"appsMru": [{"appId": "usage-mru-a"}, {"appId": "USAGE-SESSION-APP-31"}, {"appId": "usage-mru-b"}]}}),
    );
    let got = apps_usage(&client).await;
    let pos = |id: &str| got.iter().position(|a| a == id);
    assert!(pos("usage-session-app-31").unwrap() < pos("usage-mru-a").unwrap());
    assert!(pos("usage-mru-a").unwrap() < pos("usage-mru-b").unwrap());
    // (Counted once, whatever the case.)
    assert!(!got.iter().any(|a| a == "USAGE-SESSION-APP-31"));
    let sent = server.requests_to(&url);
    assert!(
        sent[0]
            .header("authorization")
            .unwrap()
            .starts_with("Bearer ")
    );

    // The service failing leaves this session's.
    server.on("GET", &url, |_| Reply::text(503, "down"));
    let got = apps_usage(&client).await;
    assert!(got.contains(&"usage-session-app-31".to_string()));
    assert!(!got.contains(&"usage-mru-a".to_string()));
}

#[tokio::test]
async fn your_apps_come_from_the_aggregated_entitlements() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let url = format!("{MT}/beta/users/apps/aggregatedEntitlements");
    server.json(
        "POST",
        &url,
        200,
        json!({"value": {"userEntitlements": {"user": [
            {"id": "app-1", "state": "Installed"},
            {"id": "app-2"},
            {"state": "Installed"},
        ]}}}),
    );
    let apps = your_apps(&client).await.unwrap();
    assert_eq!(
        apps,
        [
            ("app-1".to_string(), "Installed".to_string()),
            ("app-2".to_string(), String::new())
        ]
    );
    let sent = server.requests_to(&url);
    assert_eq!(sent[0].query("appbarview").as_deref(), Some("userpinned"));
    assert_eq!(sent[0].json(), json!([]));

    server.on("POST", &url, |_| Reply::text(500, "x"));
    assert!(your_apps(&client).await.is_err());
}

#[tokio::test]
async fn conversation_apps_follow_the_continuation_and_are_kept() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let thread = "19:conv-apps-paged@thread.v2";
    let url = format!(
        "{MT}/beta/chats/{}/apps/definitionsv2",
        crate::api::path_segment(thread)
    );
    server.on("GET", &url, |req| match req.header("x-ms-continuation") {
        None => Reply::json(
            200,
            json!({"value": {"appDefinitions": [{"id": "a1"}], "continuationToken": "page-2"}}),
        ),
        Some("page-2") => Reply::json(
            200,
            json!({"value": {"appDefinitions": [{"id": "a2"}, {"id": "a3"}], "continuationToken": ""}}),
        ),
        Some(other) => Reply::text(400, &format!("unexpected continuation {other}")),
    });
    let apps = conversation_apps(&client, thread).await.unwrap();
    let ids: Vec<&str> = apps.iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["a1", "a2", "a3"]);
    assert_eq!(server.requests_to(&url).len(), 2);
    // Kept for the session, and a channel meeting's are its channel's.
    let again = conversation_apps(&client, &format!("{thread};messageid=12"))
        .await
        .unwrap();
    assert_eq!(again.len(), 3);
    assert_eq!(server.requests_to(&url).len(), 2);

    // Errors aren't kept.
    let failing = "19:conv-apps-failing@thread.v2";
    let url = format!(
        "{MT}/beta/chats/{}/apps/definitionsv2",
        crate::api::path_segment(failing)
    );
    server.on("GET", &url, |_| Reply::text(403, "no"));
    let e = conversation_apps(&client, failing).await.unwrap_err();
    assert!(format!("{e:#}").contains("Conversation apps"));
    assert!(conversation_apps(&client, failing).await.is_err());
    assert_eq!(server.requests_to(&url).len(), 2);
    assert!(conversation_apps(&client, "x").await.is_err());
}

#[tokio::test]
async fn definitions_are_asked_for_fifty_at_a_time() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let url = format!("{MT}/beta/users/apps/batchedDefinitions");
    server.on("POST", &url, |req| {
        let list: Vec<Value> = req
            .json()
            .as_array()
            .unwrap()
            .iter()
            .map(|i| json!({"id": i.as_str().unwrap().to_uppercase(), "name": i}))
            .collect();
        // The first batch as {"value": [...]}, the second bare.
        if list.len() == 50 {
            Reply::json(200, json!({ "value": list }))
        } else {
            Reply::json(200, Value::Array(list))
        }
    });
    let ids: Vec<String> = (0..51).map(|i| format!("def-{i}")).collect();
    let defs = definitions(&client, &ids).await.unwrap();
    assert_eq!(defs.len(), 51);
    assert_eq!(defs["def-50"]["name"], "def-50");
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].json().as_array().unwrap().len(), 50);
    assert_eq!(sent[1].json(), json!(["def-50"]));

    server.on("POST", &url, |_| Reply::text(500, "x"));
    assert!(definitions(&client, &ids[..1]).await.is_err());
}

/// An app with a group chat and team tab.
fn tab_app(id: &str, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "galleryTabs": [{"scopes": ["groupchat", "team"], "configurationUrl": "https://apps.example.test/{teamSiteDomain}/config"}],
    })
}

fn with_state(mut d: Value, state: &str) -> Value {
    d["state"] = json!(state);
    d
}

/// The Store's collections, ranking and catalog, empty (the run may keep
/// earlier ones: the tests check only that the grid's apps aren't there).
fn serve_empty_store(server: &MockServer) {
    server.json(
        "GET",
        "https://res.cdn.office.net/teamsappdata/",
        200,
        json!({"collectionsList": []}),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/apps/store"),
        200,
        json!({"appCategoriesDictionary": {}}),
    );
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/definitionsv2"),
        200,
        json!({"value": {"appDefinitions": []}}),
    );
}

#[tokio::test]
async fn the_tab_picker_lists_the_conversations_tab_apps_most_recent_first() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let thread = "19:picker-chat@thread.v2";
    let a = "picker-app-a-1d2e";
    let b = "picker-app-b-1d2e";
    server.json(
        "GET",
        &format!(
            "{MT}/beta/chats/{}/apps/definitionsv2",
            crate::api::path_segment(thread)
        ),
        200,
        json!({"value": {"appDefinitions": [
            with_state(tab_app(a, "Alpha"), "Installed"),
            with_state(tab_app(b, "Beta"), "InstalledAndPermanent"),
            with_state(tab_app(PAGES_APP, "Pages"), "Installed"),
            with_state(tab_app("picker-hidden-1d2e", "Hidden"), "InstalledAndHidden"),
            with_state(json!({"id": "picker-bot-1d2e", "bots": [{"scopes": ["groupchat"]}]}), "Installed"),
            with_state(tab_app("picker-none-1d2e", "None"), "None"),
        ]}}),
    );
    // Beta was used last.
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/usage"),
        200,
        json!({"appIds": [b]}),
    );
    serve_empty_store(&server);
    let got = tab_store(&client, IcKind::TabChat, thread, None)
        .await
        .unwrap();
    let ids: Vec<&str> = got.installed.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, [b, a]);
    assert_eq!(got.installed[1].name, "Alpha");
    // Both are installed here (not merged in for consent).
    assert!(got.installed.iter().all(|x| x.installed));
    // The configuration page stays a template.
    assert_eq!(
        got.installed[0].config_url,
        "https://apps.example.test/{teamSiteDomain}/config"
    );
    for c in &got.collections {
        assert!(c.apps.iter().all(|x| x.id != a && x.id != b));
    }
}

#[tokio::test]
async fn a_channels_picker_adds_the_teams_apps_and_recent_ones_for_owners() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let channel = "19:picker-channel@thread.tacv2";
    let team = "19:picker-team@thread.tacv2";
    let planner = "picker-planner-9c";
    let recent = "picker-recent-9c";
    let personal = "picker-personal-9c";
    server.json(
        "GET",
        &format!(
            "{MT}/beta/chats/{}/apps/definitionsv2",
            crate::api::path_segment(channel)
        ),
        200,
        json!({"value": {"appDefinitions": [with_state(tab_app(WEB_APP, "Website"), "InstalledAndPermanent")]}}),
    );
    server.json(
        "GET",
        &format!(
            "{MT}/beta/teams/{}/apps/definitions",
            crate::api::path_segment(team)
        ),
        200,
        json!({"value": [
            {"id": planner, "state": "Installed"},
            {"id": tabs::FILES_APP, "state": "Installed"},
            {"id": "picker-gone-9c", "state": "None"},
        ]}),
    );
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/usage"),
        200,
        json!({"appIds": [recent, personal]}),
    );
    server.on(
        "POST",
        &format!("{MT}/beta/users/apps/batchedDefinitions"),
        move |req| {
            let asked: Vec<String> = req
                .json()
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i.as_str().unwrap().to_string())
                .collect();
            let all = [
                tab_app(planner, "Planner"),
                tab_app(recent, "Recent"),
                json!({"id": personal, "staticTabs": [{"scopes": ["personal"]}]}),
            ];
            Reply::json(
                200,
                Value::Array(
                    all.into_iter()
                        .filter(|d| asked.iter().any(|a| a == d["id"].as_str().unwrap()))
                        .collect(),
                ),
            )
        },
    );
    // You own the team.
    let teams_url = "https://teams.microsoft.com/api/csa/amer/api/v1/teams/users/me/teams";
    server.json(
        "GET",
        teams_url,
        200,
        json!([{"id": team, "displayName": "Team", "memberRoleString": "Admin", "channels": []}]),
    );
    serve_empty_store(&server);
    let got = tab_store(&client, IcKind::TabChannel, channel, Some(team))
        .await
        .unwrap();
    let ids: Vec<&str> = got.installed.iter().map(|a| a.id.as_str()).collect();
    assert!(ids.contains(&planner), "{ids:?}");
    assert!(ids.contains(&WEB_APP), "{ids:?}");
    // A recently used app you may add here (RequireConsent, after the
    // conversation's own); a personal-only one and Files never.
    assert!(ids.contains(&recent), "{ids:?}");
    assert!(!ids.contains(&personal));
    assert!(!ids.contains(&tabs::FILES_APP));
    assert_eq!(server.requests_to(teams_url).len(), 1);

    // A member of a team whose members may not add apps: no recent apps.
    let channel2 = "19:picker-channel-2@thread.tacv2";
    let team2 = "19:picker-team-2@thread.tacv2";
    server.json(
        "GET",
        &format!(
            "{MT}/beta/chats/{}/apps/definitionsv2",
            crate::api::path_segment(channel2)
        ),
        200,
        json!({"value": {"appDefinitions": []}}),
    );
    server.json(
        "GET",
        teams_url,
        200,
        json!([{"id": team2, "displayName": "Team 2", "memberRoleString": "User",
                 "teamSettings": {"installAndUninstallApps": false}, "channels": []}]),
    );
    let got = tab_store(&client, IcKind::TabChannel, channel2, Some(team2))
        .await
        .unwrap();
    assert!(got.installed.iter().all(|a| a.id != recent));
}

#[tokio::test]
async fn a_chats_recent_unconsented_apps_join_once_its_apps_are_cached() {
    // Teams merges the apps you used lately into a chat's apps only when
    // they come from its cache: a brand-new Meet now's Apps pane first
    // shows the meeting's own apps (Polls, from its chat entitlements), the
    // next time Polly as well.
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let meeting = "19:meeting_picker-cache-5f@thread.v2";
    let empty = "19:picker-cache-empty-5f@thread.v2";
    let polls = "picker-polls-5f";
    let polly = "picker-polly-5f";
    // (The chat without apps of its own still lists Teams' Website.)
    for (thread, defs, entitled) in [
        // (A new meeting chat's definitionsv2 has no state for its
        // preinstalled Polls yet; its chat entitlements do.)
        (
            meeting,
            json!([tab_app(polls, "Polls")]),
            json!({
                "entitlements": [{"id": polls, "state": "Installed"}],
                "definitions": [tab_app(polls, "Polls")],
            }),
        ),
        (
            empty,
            json!([with_state(
                tab_app(WEB_APP, "Website"),
                "InstalledAndPermanent"
            )]),
            json!({"entitlements": [], "definitions": []}),
        ),
    ] {
        server.json(
            "GET",
            &format!(
                "{MT}/beta/chats/{}/apps/definitionsv2",
                crate::api::path_segment(thread)
            ),
            200,
            json!({"value": {"appDefinitions": defs}}),
        );
        server.json(
            "GET",
            &format!(
                "{MT}/beta/chats/{}/apps/chatentitlements",
                crate::api::path_segment(thread)
            ),
            200,
            entitled,
        );
    }
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/usage"),
        200,
        json!({"appIds": [polly]}),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/apps/batchedDefinitions"),
        200,
        json!([tab_app(polly, "Polly")]),
    );
    serve_empty_store(&server);
    let ids =
        |got: &InContext| -> Vec<String> { got.installed.iter().map(|a| a.id.clone()).collect() };
    let first = tab_store(&client, IcKind::TabMeeting, meeting, None)
        .await
        .unwrap();
    assert_eq!(ids(&first), [polls]);
    let again = tab_store(&client, IcKind::TabMeeting, meeting, None)
        .await
        .unwrap();
    // (Most recently used first.)
    assert_eq!(ids(&again), [polly, polls]);
    // A chat with no apps of its own is never cached: Polly never joins.
    for _ in 0..2 {
        let got = tab_store(&client, IcKind::TabChat, empty, None)
            .await
            .unwrap();
        assert!(!ids(&got).iter().any(|i| i == polly), "{:?}", ids(&got));
    }
}

#[tokio::test]
async fn the_pickers_search_asks_the_store() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let url = format!("{MT}/beta/users/apps/search");
    server.json(
        "POST",
        &url,
        200,
        json!({"results": [{"appId": "search-hit-4a"}]}),
    );
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/definitionsv2"),
        200,
        json!({"value": {"appDefinitions": [tab_app("search-hit-4a", "Hit")]}}),
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/apps/store"),
        200,
        json!({"appCategoriesDictionary": {}}),
    );
    let got = tab_store_search(&client, IcKind::TabChat, "hit")
        .await
        .unwrap();
    // (The catalog is kept for the run: what it holds decides the cards.)
    assert!(got.iter().all(|a| a.id == "search-hit-4a"));
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].json()["searchQuery"], "hit");
    assert_eq!(
        sent[0].header("x-ms-client-caller"),
        Some("SearchStoreAppsJob")
    );
}

#[test]
fn ordered_json_keeps_every_kind_of_value() {
    let raw = r#"{"b":true,"a":-1,"n":null,"f":1.5,"u":18446744073709551615,"s":"x","l":[1,{"z":0,"y":1}],"a":2}"#;
    let mut t: ordered::Json = serde_json::from_str(raw).unwrap();
    // A repeated key keeps its last value, at the end.
    assert_eq!(
        serde_json::to_string(&t).unwrap(),
        r#"{"b":true,"n":null,"f":1.5,"u":18446744073709551615,"s":"x","l":[1,{"z":0,"y":1}],"a":2}"#
    );
    t.set("b", None);
    t.set("new", Some(json!("v")));
    assert!(t.get_mut("missing").is_none());
    assert_eq!(
        serde_json::to_string(&t).unwrap(),
        r#"{"n":null,"f":1.5,"u":18446744073709551615,"s":"x","l":[1,{"z":0,"y":1}],"a":2,"new":"v"}"#
    );
    // Not an object: nothing to set.
    let mut plain: ordered::Json = serde_json::from_str("[1]").unwrap();
    assert!(plain.get_mut("a").is_none());
    plain.set("a", Some(json!(1)));
    assert_eq!(serde_json::to_string(&plain).unwrap(), "[1]");
    assert!(serde_json::from_str::<ordered::Json>("{").is_err());
}

#[test]
fn bad_tab_properties_are_refused() {
    assert!(append_reply_chain("not json", "1").is_err());
    assert!(append_reply_chain("{bad}", "1").is_err());
    assert!(updated_property("[", &json!({}), &[]).is_err());
    assert!(page_component_property("{}", "https://x.example.test").is_err());
    assert_eq!(js_number(0.5), "0.5");
    assert_eq!(js_number(1e16), "1e+16");
}

#[tokio::test]
async fn a_channel_calendar_tab_is_saved_as_teams_own_dialog_saves_it() {
    let server = MockServer::start();
    let client = server.sign_in();
    accept_puts(&server);
    let thread = "19:calendar-tab@thread.tacv2";
    serve_tabs(&server, thread, &[]);
    let id = add_app_tab(
        &client,
        thread,
        true,
        CALENDAR_APP,
        "Channel calendar",
        &json!({"suggestedDisplayName": " Channel Calendar "}),
        true,
    )
    .await
    .unwrap();
    // Only the tab: no app definition read, no post.
    let sent = puts(&server);
    assert_eq!(sent.len(), 1);
    let (_, v) = put_property_value(&sent[0]);
    let v = v.as_str().unwrap();
    assert!(
        v.starts_with(&format!(
            r#"{{"id":"{id}","order":110000,"definitionId":"44263ed4-f1ac-4e96-93aa-d24dd50459ea","directive":"extension-tab","name":"Channel%20Calendar","type":"tab:","settings":{{"subtype":"extension","url":"","dateAdded":"#
        )),
        "{v}"
    );
    assert!(
        !server
            .requests()
            .iter()
            .any(|r| r.method == "POST" || r.url.contains("/definitions/"))
    );
    // A name is needed; a chat has none.
    let empty = json!({"suggestedDisplayName": "  "});
    assert!(
        add_app_tab(&client, thread, true, CALENDAR_APP, "", &empty, false)
            .await
            .is_err()
    );
    let chat = json!({"suggestedDisplayName": "Calendar"});
    assert!(
        add_app_tab(
            &client,
            "19:c@thread.v2",
            false,
            CALENDAR_APP,
            "",
            &chat,
            false
        )
        .await
        .is_err()
    );
}

/// A meeting's chat whose thread holds `tabs` (TASK-1092).
fn serve_meeting_chat(server: &MockServer, thread: &str, tabs: &[Value]) {
    let mut props = serde_json::Map::new();
    for t in tabs {
        props.insert(
            t["id"].as_str().unwrap().to_string(),
            Value::String(t.to_string()),
        );
    }
    props.insert("threadType".into(), json!("meeting"));
    server.json(
        "GET",
        &format!("{}?view=msnp24Equivalent", thread_url(thread)),
        200,
        json!({ "id": thread, "properties": props }),
    );
}

#[tokio::test]
async fn a_meeting_chats_tabs_include_the_ones_teams_added_in_the_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let polls = "polls-app-1092";
    server.json(
        "GET",
        &format!("{MT}/beta/users/apps/definitions/{polls}"),
        200,
        json!({"staticTabs": [], "galleryTabs": [{"context": ["meetingSidePanel"], "scopes": ["groupchat"],
            "canUpdateConfiguration": true, "configurationUrl": "https://polls.example.test/config"}]}),
    );
    let thread = "19:meeting_mt1092@thread.v2";
    let web = new_tab_id();
    serve_meeting_chat(&server, thread, &[tab_json(&web, "Site", 120000)]);
    let mt_tab = "024acb4f-0000-4000-8000-000000001092";
    let tabs_url = format!("{MT}/beta/chats/{}/tabs", enc(thread));
    server.json(
        "GET",
        &tabs_url,
        200,
        json!({"value": [
            {"id": mt_tab, "appId": polls, "name": "Polls", "order": 110000, "directive": "extension-tab",
             "configuration": {"entityId": "e", "contentUrl": "https://polls.example.test/tab"}},
            {"id": "site-in-mt", "appId": WEB_APP, "name": "Site again", "order": 1, "directive": "webpage-tab"},
        ]}),
    );
    // The thread's tab is given first; the answer has both, in Teams'
    // order (Polls' is the lower).
    let early = std::sync::Arc::new(std::sync::Mutex::new(None::<Vec<String>>));
    let seen = early.clone();
    let tabs = chat_tabs_then(&client, thread, move |t| {
        *seen.lock().unwrap() = Some(t.iter().map(|t| t.name.clone()).collect());
    })
    .await
    .unwrap();
    assert_eq!(
        early.lock().unwrap().clone(),
        Some(vec!["Site".to_string()])
    );
    let names: Vec<&str> = tabs.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Polls", "Site"]);
    let p = &tabs[0];
    assert_eq!(p.id, mt_tab);
    assert_eq!(p.app_id, polls);
    assert_eq!(p.content_url, "https://polls.example.test/tab");
    // Its meeting side panel (the call bar's button).
    assert!(p.meeting_side_panel);
    // Rename isn't offered for it; Remove is.
    let keys = |m: &[tabs::MenuItem]| m.iter().map(|i| i.key).collect::<Vec<_>>();
    assert!(!keys(&p.menu).contains(&"renameTab"), "{:?}", keys(&p.menu));
    assert!(!keys(&p.menu).contains(&"updateTab"), "{:?}", keys(&p.menu));
    assert!(!keys(&p.context_menu).contains(&"updateTab"));
    assert!(p.config_url.is_empty());
    assert!(keys(&p.menu).contains(&"removeTab"), "{:?}", keys(&p.menu));
    assert!(keys(&tabs[1].menu).contains(&"renameTab"));
    let sent = server.requests_to(&tabs_url);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {}", crate::test_support::MINTED_TOKEN).as_str())
    );

    // Removing it deletes it there; the thread's own tab is cleared in the
    // thread.
    server.on("DELETE", &format!("{tabs_url}/"), |_| Reply::status(204));
    accept_puts(&server);
    remove_chat_tab(&client, thread, mt_tab).await.unwrap();
    let deletes: Vec<Request> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "DELETE")
        .collect();
    assert_eq!(deletes.len(), 1);
    assert_eq!(deletes[0].url, format!("{tabs_url}/{mt_tab}"));
    assert!(puts(&server).is_empty());
    remove_chat_tab(&client, thread, &web).await.unwrap();
    let put = puts(&server);
    assert_eq!(put.len(), 1);
    assert_eq!(put_property_value(&put[0]), (web.clone(), Value::Null));
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|r| r.method == "DELETE")
            .count(),
        1
    );
    // A tab id that isn't one never reaches the URL.
    assert!(remove_chat_tab(&client, thread, "../x").await.is_err());
}

#[tokio::test]
async fn a_middle_tier_that_fails_leaves_the_threads_tabs_and_a_plain_chat_doesnt_ask_it() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let thread = "19:meeting_mtfail@thread.v2";
    let web = new_tab_id();
    serve_meeting_chat(&server, thread, &[tab_json(&web, "Site", 120000)]);
    let tabs_url = format!("{MT}/beta/chats/{}/tabs", enc(thread));
    server.json("GET", &tabs_url, 500, json!({}));
    // The thread's tab, shown first, stays, and no error comes.
    let early = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let seen = early.clone();
    let tabs = chat_tabs_then(&client, thread, move |t| {
        seen.lock().unwrap().extend(t.into_iter().map(|t| t.id));
    })
    .await
    .unwrap();
    assert_eq!(*early.lock().unwrap(), std::slice::from_ref(&web));
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs[0].id, web);
    assert_eq!(server.requests_to(&tabs_url).len(), 1);

    // A plain chat's come in one answer: nothing first.
    let plain = "19:plain1092@thread.v2";
    serve_tabs(&server, plain, &[tab_json(&web, "Site", 120000)]);
    let called = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let c = called.clone();
    let tabs = chat_tabs_then(&client, plain, move |_| {
        c.store(true, std::sync::atomic::Ordering::SeqCst)
    })
    .await
    .unwrap();
    assert!(!called.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(tabs.len(), 1);
    assert!(
        server
            .requests_to(&format!("{MT}/beta/chats/{}/tabs", enc(plain)))
            .is_empty()
    );
}

#[tokio::test]
async fn a_refresh_whose_middle_tier_read_fails_keeps_the_tabs_last_read_there() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let thread = "19:meeting_mtkeep@thread.v2";
    let web = new_tab_id();
    serve_meeting_chat(&server, thread, &[tab_json(&web, "Site", 120000)]);
    let mt_tab = "024acb4f-0000-4000-8000-000000002092";
    let tabs_url = format!("{MT}/beta/chats/{}/tabs", enc(thread));
    let polls = json!({"value": [
        {"id": mt_tab, "appId": "polls-keep-1092", "name": "Polls", "order": 110000,
         "directive": "extension-tab", "configuration": {"entityId": "e"}},
    ]});
    // Read, then throttled, unavailable, the token refused, and read again
    // (now without the tab).
    server.sequence(
        "GET",
        &tabs_url,
        vec![
            Reply::json(200, polls),
            Reply::json(429, json!({})),
            Reply::json(503, json!({})),
            Reply::json(401, json!({})),
            Reply::json(200, json!({"value": []})),
        ],
    );
    let names = |tabs: Vec<Tab>| tabs.into_iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(
        names(chat_tabs(&client, thread).await.unwrap()),
        ["Polls", "Site"]
    );
    for status in [429, 503, 401] {
        assert_eq!(
            names(chat_tabs(&client, thread).await.unwrap()),
            ["Polls", "Site"],
            "after a {status}"
        );
    }
    assert_eq!(names(chat_tabs(&client, thread).await.unwrap()), ["Site"]);
    assert_eq!(server.requests_to(&tabs_url).len(), 5);
}
