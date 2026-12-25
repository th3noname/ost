// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The event form's requests against the local test server
//! ([`crate::test_support::MockServer`]): Outlook's actions and settings,
//! attachments, OneDrive folders and links, the content service's
//! graphics and the scheduling service's suggestions.

use super::*;
use crate::test_support::{
    ME_OID, MINTED_TOKEN, MockServer, Reply, Request, TENANT, signed_in_web_config,
};

const OWA: &str = "https://outlook.office.com/owa/service.svc";
const GRAPH: &str = "https://graph.microsoft.com/v1.0";

/// A server with a Teams web sign-in (the hosted calendar's brokered
/// token) and a mailbox in Pacific time.
fn outlook() -> MockServer {
    let server = MockServer::start();
    server.sign_in_with(signed_in_web_config());
    server.mint_tokens();
    server.json(
        "GET",
        &format!("{GRAPH}/me/mailboxSettings/timeZone"),
        200,
        json!({ "value": "Pacific Standard Time" }),
    );
    server
}

/// An Outlook action's request JSON: in `X-OWA-UrlPostData` (encoded) or
/// as the body.
fn owa_request(r: &Request) -> Value {
    match r.header("x-owa-urlpostdata").filter(|d| !d.is_empty()) {
        Some(d) => serde_json::from_str(&crate::text::percent_decode(d)).unwrap(),
        None => r.json(),
    }
}

/// The requests for one Outlook action.
fn action(server: &MockServer, name: &str) -> Vec<Request> {
    server.requests_to(&format!("{OWA}?action={name}&"))
}

fn bearer() -> String {
    format!("Bearer {MINTED_TOKEN}")
}

/// A file of `bytes` in a folder of its own; removed with the folder.
struct TempFile {
    dir: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl TempFile {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ost-event-form-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Self { dir, path }
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn the_form_reads_outlooks_event_as_its_page_asks() {
    let server = outlook();
    let tz = mailbox_time_zone().await;
    server.json(
        "POST",
        &format!("{OWA}?action=GetCalendarEvent"),
        200,
        json!({ "Body": { "ResponseClass": "Success", "Items": [{
            "DoNotForwardMeeting": true, "IsRoomRequested": true, "HideAttendees": true, "CharmId": 7,
            "ItemId": { "Id": "x", "ChangeKey": "CK1" },
            "InboxReminders": [{ "Id": "r1", "ReminderOffset": 30, "Message": "Bring slides", "SendOption": 2, "IsOrganizerReminder": false }],
            "Attachments": [
                { "AttachmentId": { "Id": "att1" }, "Name": "a.pdf", "Size": 10, "ContentType": "application/pdf" },
                { "AttachmentId": { "Id": "att2" }, "Name": "logo.png", "IsInline": true }
            ],
            "ExtendedProperty": [
                { "ExtendedFieldURI": { "PropertyName": "CopilotManagedEventType" }, "Value": "1" },
                { "ExtendedFieldURI": { "PropertyName": "Intent" }, "Value": "{\"IntentConstraint\":{\"ConstraintType\":\"AND\",\"Constraints\":[{\"FilterType\":\"DayOfWeek\",\"FilterValue\":\"Monday\"},{\"FilterType\":\"TimeOfDay\",\"FilterValue\":\"0..720\"}]},\"Version\":1}" }
            ]
        }] } }),
    );
    let got = outlook_event("AAkALg-x_y").await.unwrap();
    assert_eq!(got["allowForwarding"], false);
    assert_eq!(got["requestResponses"], true);
    assert_eq!(got["hideAttendees"], true);
    assert_eq!(got["rebookRooms"], true);
    assert_eq!(got["charm"], 7);
    assert_eq!(got["changeKey"], "CK1");
    assert_eq!(got["managed"], 1);
    assert_eq!(got["intentWeekdays"], json!(["Monday"]));
    assert_eq!(got["intentTimes"], json!([[0, 720]]));
    assert_eq!(
        got["inboxReminders"],
        json!([{ "id": "r1", "offset": 30, "message": "Bring slides", "sendOption": "AllAttendees", "organizer": false }])
    );
    // Inline pictures aren't the event's attachments.
    assert_eq!(
        got["attachments"],
        json!([{ "id": "att1", "name": "a.pdf", "size": 10, "contentType": "application/pdf" }])
    );

    let sent = action(&server, "GetCalendarEvent");
    assert_eq!(sent.len(), 1);
    let r = &sent[0];
    assert_eq!(r.header("authorization"), Some(bearer().as_str()));
    assert_eq!(r.header("action"), Some("GetCalendarEvent"));
    assert_eq!(r.header("x-owa-actionsource"), Some("GetCalendarEvent"));
    assert_eq!(r.header("x-req-source"), Some("Calendar"));
    assert_eq!(r.header("x-owa-hosted-ux"), Some("true"));
    assert_eq!(r.header("x-tenantid"), Some(TENANT));
    assert_eq!(
        r.header("x-anchormailbox"),
        Some(format!("OID:{ME_OID}@{TENANT}").as_str())
    );
    assert_eq!(r.header("user-agent"), Some(OWA_USER_AGENT));
    let body = owa_request(r);
    assert_eq!(body["__type"], "GetCalendarEventJsonRequest:#Exchange");
    assert_eq!(body["Body"]["EventIds"][0]["Id"], ews_id("AAkALg-x_y"));
    assert_eq!(
        body["Header"]["TimeZoneContext"]["TimeZoneDefinition"]["Id"],
        tz.as_str()
    );
    let props = body["Body"]["ItemShape"]["AdditionalProperties"]
        .as_array()
        .unwrap();
    assert_eq!(props.len(), 4);
    assert!(
        props
            .iter()
            .all(|p| p["PropertySetId"] == COPILOT_PROPERTY_SET)
    );
}

#[tokio::test]
async fn the_form_reads_outlooks_response_messages_and_fails_without_an_item() {
    let server = outlook();
    server.sequence(
        "POST",
        &format!("{OWA}?action=GetCalendarEvent"),
        vec![
            Reply::json(
                200,
                json!({ "Body": { "ResponseMessages": { "Items": [{ "Items": [{ "IsResponseRequested": false }] }] } } }),
            ),
            Reply::json(
                200,
                json!({ "Body": { "ResponseMessages": { "Items": [] } } }),
            ),
        ],
    );
    let got = outlook_event("EV1").await.unwrap();
    // Outlook's defaults where the item says nothing.
    assert_eq!(got["requestResponses"], false);
    assert_eq!(got["allowForwarding"], true);
    assert_eq!(got["managed"], -1);
    assert_eq!(got["charm"], 0);
    assert_eq!(got["inboxReminders"], json!([]));
    let e = outlook_event("EV1").await.unwrap_err();
    assert!(format!("{e:#}").contains("Outlook didn't give the event"));
    // An id that can't go in a request isn't sent.
    assert!(outlook_event("../x").await.is_err());
    assert_eq!(action(&server, "GetCalendarEvent").len(), 2);
}

#[tokio::test]
async fn save_now_sends_one_update_without_telling_attendees() {
    let server = outlook();
    server.sequence(
        "POST",
        &format!("{OWA}?action=UpdateCalendarEvent"),
        vec![
            Reply::json(
                200,
                json!({ "Body": { "ResponseMessages": { "Items": [{ "ResponseCode": "NoError" }] } } }),
            ),
            Reply::json(
                200,
                json!({ "Body": { "ResponseMessages": { "Items": [{ "ResponseCode": "ErrorIrresolvableConflict" }] } } }),
            ),
            Reply::text(200, ""),
        ],
    );
    let e = save_now("EV1", Vec::new()).await.unwrap_err();
    assert!(e.to_string().contains("Nothing to change"));
    assert!(action(&server, "UpdateCalendarEvent").is_empty());

    let update = set_field(
        "InboxReminders",
        inbox_reminders(&[json!({ "offset": 60 })]),
    );
    save_now("EV1", vec![update.clone()]).await.unwrap();
    let sent = action(&server, "UpdateCalendarEvent");
    assert_eq!(sent.len(), 1);
    let b = owa_request(&sent[0]);
    assert_eq!(b["Body"]["EventId"]["Id"], ews_id("EV1"));
    assert_eq!(b["Body"]["ItemChange"]["ItemId"]["Id"], ews_id("EV1"));
    assert_eq!(b["Body"]["ItemChange"]["Updates"], json!([update]));
    assert_eq!(b["Body"]["EventScope"], 0);
    assert_eq!(b["Body"]["ShouldSendUpdateToAttendees"], false);

    let e = save_now("EV1", vec![update.clone()]).await.unwrap_err();
    assert!(e.to_string().contains("ErrorIrresolvableConflict"));
    // An empty answer isn't a save (TASK-0836).
    let e = save_now("EV1", vec![update]).await.unwrap_err();
    assert!(
        e.to_string()
            .contains("Outlook didn't confirm that it could save the event"),
        "{e}"
    );
}

#[tokio::test]
async fn editor_settings_are_read_and_written_as_outlook_options() {
    let server = outlook();
    let options = json!({ "options": [
        { "itemClass": "Proofing", "spellCheckEnabled": false, "grammarEnabled": true, "proofingLocale": "en-gb",
          "createdDateTime": "2026-01-01T00:00:00Z", "feature@odata.type": "x" },
        { "itemClass": "AutoCorrect", "isAutoCorrectEnabled": false, "autoCapitalizeI": true }
    ] });
    server.json(
        "GET",
        "https://outlook.office.com/ows/v1.0/OutlookOptions",
        200,
        options,
    );
    server.json(
        "PATCH",
        "https://outlook.office.com/ows/v1.0/OutlookOptions/",
        200,
        json!({}),
    );
    server.json(
        "POST",
        "https://outlook.office.com/ows/v1.0/OutlookOptions/",
        201,
        json!({}),
    );

    let got = editor_options().await.unwrap();
    assert_eq!(
        got,
        json!({ "autocorrect": false, "capitalizeI": true, "autoCapitalize": true, "spelling": false, "grammar": true, "proofingLocale": "en-gb" })
    );

    set_editor_options(&json!({ "spelling": true, "grammar": true, "autocorrect": true, "autoCapitalize": false, "capitalizeI": true }))
        .await
        .unwrap();
    let sent = server.requests_to("https://outlook.office.com/ows/");
    let lines: Vec<(String, String)> = sent.iter().map(|r| (r.method.clone(), r.path())).collect();
    assert_eq!(
        lines,
        [
            ("GET", "/ows/v1.0/OutlookOptions"),
            ("GET", "/ows/v1.0/OutlookOptions"),
            ("PATCH", "/ows/v1.0/OutlookOptions/Proofing"),
            ("POST", "/ows/v1.0/OutlookOptions/TextPrediction"),
            ("PATCH", "/ows/v1.0/OutlookOptions/AutoCorrect"),
            ("GET", "/ows/v1.0/OutlookOptions"),
        ]
        .map(|(m, p)| (m.to_string(), p.to_string()))
    );
    assert_eq!(sent[0].header("x-outlook-client"), Some("owa"));
    assert_eq!(sent[0].header("authorization"), Some(bearer().as_str()));
    let proofing = sent[2].json();
    assert_eq!(proofing["options"]["spellCheckEnabled"], true);
    // What Outlook's service adds isn't sent back.
    assert!(proofing["options"].get("createdDateTime").is_none());
    assert!(proofing["options"].get("feature@odata.type").is_none());
    // Spelling turned on: Editor's override names it in the locale.
    let over: Value =
        serde_json::from_str(proofing["options"]["overriddenOptions"].as_str().unwrap()).unwrap();
    let pane = &over["sharedUserSettings"]["editorPaneOverriddenSettings"];
    assert_eq!(
        pane,
        &json!([{ "id": SPELLING_ID, "name": "Spelling", "value": "1", "languageId": "en-gb" }])
    );
    let prediction = sent[3].json();
    assert_eq!(prediction["options"]["feature"], 63);
    assert_eq!(prediction["options"]["isTextPredictionEnabled"], false);
    let autocorrect = sent[4].json();
    assert_eq!(autocorrect["options"]["isAutoCorrectEnabled"], true);
    assert_eq!(autocorrect["options"]["isAutoCapitalizationEnabled"], false);
}

#[tokio::test]
async fn editor_settings_fail_with_outlooks_answer() {
    let server = outlook();
    server.on(
        "GET",
        "https://outlook.office.com/ows/v1.0/OutlookOptions",
        |_| Reply::text(503, "busy"),
    );
    let e = editor_options().await.unwrap_err();
    assert!(format!("{e:#}").contains("503"), "{e:#}");
    assert!(set_editor_options(&json!({})).await.is_err());
    // Nothing is written after a failed read.
    assert!(
        server
            .requests()
            .iter()
            .all(|r| r.method == "GET" || r.url.starts_with("https://login."))
    );
}

#[tokio::test]
async fn a_new_category_goes_to_outlooks_master_list() {
    let server = outlook();
    server.sequence(
        "POST",
        &format!("{OWA}?action=UpdateMasterCategoryList"),
        vec![
            Reply::json(200, json!({ "WasSuccessful": true })),
            Reply::json(200, json!({ "WasSuccessful": false })),
        ],
    );
    assert!(add_master_category("   ", 3).await.is_err());
    assert!(action(&server, "UpdateMasterCategoryList").is_empty());

    add_master_category("  Travel ", 30).await.unwrap();
    let sent = action(&server, "UpdateMasterCategoryList");
    let b = owa_request(&sent[0]);
    let added = &b["request"]["AddCategoryList"][0];
    assert_eq!(added["Name"], "Travel");
    // The colour is one of Outlook's presets.
    assert_eq!(added["Color"], 24);
    assert_eq!(added["KeyboardShortcut"], 0);
    assert!(uuid::Uuid::parse_str(added["Id"].as_str().unwrap()).is_ok());
    assert_eq!(b["request"]["RemoveCategoryList"], json!([]));

    let e = add_master_category("Travel", -5).await.unwrap_err();
    assert!(e.to_string().contains("didn't add the category"));
    assert_eq!(
        owa_request(&action(&server, "UpdateMasterCategoryList")[1])["request"]["AddCategoryList"]
            [0]["Color"],
        -1
    );
}

#[tokio::test]
async fn a_file_is_attached_with_outlooks_upload() {
    let server = outlook();
    let file = TempFile::new("notes.txt", b"hello");
    server.sequence(
        "POST",
        &format!("{OWA}/CreateAttachmentFromLocalFile"),
        vec![
            Reply::json(
                200,
                json!({ "Body": { "ResponseMessages": { "Items": [{ "ResponseCode": "NoError",
                    "Attachments": [{ "AttachmentId": { "Id": "A1" }, "Name": "notes.txt", "Size": 0 }] }] } } }),
            ),
            Reply::json(
                200,
                json!({ "ResponseMessages": { "Items": [{ "ResponseCode": "ErrorAttachmentSizeLimitExceeded" }] } }),
            ),
            Reply::text(413, "too large"),
            Reply::json(200, json!({ "ResponseMessages": { "Items": [{}] } })),
        ],
    );
    let got = attach_file("EV1", &file.path).await.unwrap();
    // No size in the answer: the file's own.
    assert_eq!(
        got,
        json!({ "id": "A1", "name": "notes.txt", "size": 5, "contentType": "text/plain" })
    );
    let sent = server.requests_to(&format!("{OWA}/CreateAttachmentFromLocalFile"));
    let r = &sent[0];
    assert_eq!(r.body, b"hello");
    assert_eq!(
        r.header("x-owa-action"),
        Some("CreateAttachmentFromLocalFile")
    );
    assert_eq!(r.header("authorization"), Some(bearer().as_str()));
    assert_eq!(r.header("x-owa-host-app"), Some("teams_desktop"));
    assert_eq!(
        r.header("x-anchormailbox"),
        Some(format!("OID:{ME_OID}@{TENANT}").as_str())
    );
    // encodeURI: the JSON's quotes and braces are escaped, its colons and
    // hashes not.
    let data = r.header("x-owa-urlpostdata").unwrap();
    assert!(data.contains("%22__type%22:%22CreateAttachmentJsonRequest:#Exchange%22"));
    assert!(!data.contains(['"', '{', ' ']));
    let req = owa_request(r);
    let a = &req["Body"]["Attachments"][0];
    assert_eq!(a["Name"], "notes.txt");
    assert_eq!(a["ContentType"], "text/plain");
    assert_eq!(a["Size"], 5);
    assert_eq!(req["Body"]["ParentItemId"]["Id"], ews_id("EV1"));

    let e = attach_file("EV1", &file.path).await.unwrap_err();
    assert!(e.to_string().contains("ErrorAttachmentSizeLimitExceeded"));
    let e = attach_file("EV1", &file.path).await.unwrap_err();
    assert!(e.to_string().contains("413"), "{e}");
    let e = attach_file("EV1", &file.dir.join("missing.pdf"))
        .await
        .unwrap_err();
    assert!(e.to_string().contains("Can't read"));
    // (the missing file isn't sent)
    assert_eq!(
        server
            .requests_to(&format!("{OWA}/CreateAttachmentFromLocalFile"))
            .len(),
        3
    );
    // An answer without a code isn't an attached file (TASK-0836).
    let e = attach_file("EV1", &file.path).await.unwrap_err();
    assert!(
        e.to_string()
            .contains("Outlook didn't confirm that it could attach the file"),
        "{e}"
    );
    assert_eq!(
        server
            .requests_to(&format!("{OWA}/CreateAttachmentFromLocalFile"))
            .len(),
        4
    );
}

#[tokio::test]
async fn an_attachment_is_removed_and_read() {
    let server = outlook();
    server.sequence(
        "POST",
        &format!("{OWA}?action=DeleteAttachment"),
        vec![
            Reply::json(200, json!({ "Body": { "ResponseClass": "Success" } })),
            Reply::json(
                200,
                json!({ "Body": { "ResponseMessages": { "Items": [{ "ResponseCode": "ErrorItemNotFound" }] } } }),
            ),
            Reply::bytes(200, "text/html", b"<html></html>".to_vec()),
        ],
    );
    assert!(delete_attachment("EV1", "").await.is_err());
    assert!(delete_attachment("EV1", "a b").await.is_err());
    assert!(action(&server, "DeleteAttachment").is_empty());
    delete_attachment("EV1", "AAMk+x/y=").await.unwrap();
    let b = owa_request(&action(&server, "DeleteAttachment")[0]);
    assert_eq!(
        b["Body"]["AttachmentIds"],
        json!([{ "Id": "AAMk+x/y=", "RootItemId": ews_id("EV1") }])
    );
    let e = delete_attachment("EV1", "AAMk").await.unwrap_err();
    assert!(e.to_string().contains("ErrorItemNotFound"));
    // A page instead of an answer isn't a removed attachment (TASK-0836).
    let e = delete_attachment("EV1", "AAMk").await.unwrap_err();
    assert!(
        e.to_string()
            .contains("Outlook didn't confirm that it could remove the attachment"),
        "{e}"
    );

    let client = server.sign_in_with(signed_in_web_config());
    server.on(
        "GET",
        &format!("{GRAPH}/me/events/EV1/attachments/"),
        |_| Reply::bytes(200, "application/pdf", b"%PDF".to_vec()),
    );
    let bytes = attachment_bytes(&client, "EV1", "AAMk/abc+d=")
        .await
        .unwrap();
    assert_eq!(bytes, b"%PDF");
    let r = &server.requests_to(&format!("{GRAPH}/me/events/EV1/attachments/"))[0];
    // Outlook's id in its URL-safe form, then encoded as one segment.
    assert_eq!(
        r.path(),
        "/v1.0/me/events/EV1/attachments/AAMk-abc_d%3D/$value"
    );
    assert_eq!(r.header("prefer"), Some("IdType=\"ImmutableId\""));
    assert_eq!(r.header("authorization"), Some("Bearer test-graph"));
    assert!(attachment_bytes(&client, "../x", "A").await.is_err());
}

#[tokio::test]
async fn onedrive_folders_are_listed_by_name_and_created() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/me/drive/root/children"),
        200,
        json!({ "value": [
            { "id": "F2", "name": "zeta", "folder": {} },
            { "id": "X", "name": "file.txt", "file": {} },
            { "id": "F1", "name": "Alpha", "folder": {} }
        ] }),
    );
    server.json(
        "GET",
        &format!("{GRAPH}/me/drive/items/01AB!c-d_e/children"),
        200,
        json!({ "value": [] }),
    );
    let got = drive_folders(&client, "root").await.unwrap();
    assert_eq!(
        got,
        json!({ "folderId": "root", "folders": [{ "id": "F1", "name": "Alpha" }, { "id": "F2", "name": "zeta" }] })
    );
    let r = &server.requests_to(&format!("{GRAPH}/me/drive/root/children"))[0];
    assert_eq!(r.query("$select").as_deref(), Some("id,name,folder"));
    assert_eq!(r.query("$top").as_deref(), Some("999"));
    assert_eq!(
        drive_folders(&client, "01AB!c-d_e").await.unwrap()["folders"],
        json!([])
    );
    assert!(drive_folders(&client, "a/../b").await.is_err());

    server.sequence(
        "POST",
        &format!("{GRAPH}/me/drive/"),
        vec![
            Reply::json(201, json!({ "id": "N1", "name": "Plans" })),
            Reply::json(201, json!({ "id": "N2" })),
            Reply::json(409, json!({ "error": { "code": "nameAlreadyExists" } })),
        ],
    );
    assert_eq!(
        create_drive_folder(&client, "", "Plans").await.unwrap(),
        json!({ "id": "N1", "name": "Plans" })
    );
    assert_eq!(
        create_drive_folder(&client, "F1", "Sub").await.unwrap(),
        json!({ "id": "N2", "name": "Sub" })
    );
    let e = create_drive_folder(&client, "F1", "Sub").await.unwrap_err();
    assert!(format!("{e:#}").contains("409"), "{e:#}");
    assert!(create_drive_folder(&client, "x y", "Sub").await.is_err());
    let made = server.requests_to(&format!("{GRAPH}/me/drive/"));
    let made: Vec<&Request> = made.iter().filter(|r| r.method == "POST").collect();
    assert_eq!(made[0].path(), "/v1.0/me/drive/root/children");
    assert_eq!(made[1].path(), "/v1.0/me/drive/items/F1/children");
    assert_eq!(
        made[0].json(),
        json!({ "name": "Plans", "folder": {}, "@microsoft.graph.conflictBehavior": "fail" })
    );
    assert_eq!(made.len(), 3);
}

#[tokio::test]
async fn a_uploaded_file_is_shared_by_its_organization_link() {
    let server = MockServer::start();
    let client = server.sign_in();
    let file = TempFile::new("Q4 plan.docx", b"PK..");
    server.on("PUT", &format!("{GRAPH}/me/drive/"), |r| {
        if r.path().contains("/items/bad:") {
            return Reply::json(200, json!({ "name": "no id" }));
        }
        if r.path().contains("/items/nodrive:") {
            return Reply::json(200, json!({ "id": "I9" }));
        }
        Reply::json(
            201,
            json!({ "id": "I1", "name": "Q4 plan 1.docx", "parentReference": { "driveId": "b!D1" } }),
        )
    });
    server.json(
        "POST",
        &format!("{GRAPH}/drives/b!D1/items/I1/createLink"),
        200,
        json!({ "link": { "webUrl": "https://contoso-my.sharepoint.com/:w:/p/u/abc" } }),
    );

    let got = upload_and_share(&client, &file.path, "").await.unwrap();
    assert_eq!(
        got,
        json!({ "url": "https://contoso-my.sharepoint.com/:w:/p/u/abc", "name": "Q4 plan 1.docx" })
    );
    upload_and_share(&client, &file.path, "root").await.unwrap();
    upload_and_share(&client, &file.path, "F1").await.unwrap();
    let puts: Vec<Request> = server
        .requests_to(&format!("{GRAPH}/me/drive/"))
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    let paths: Vec<String> = puts.iter().map(Request::path).collect();
    assert_eq!(
        paths,
        [
            "/v1.0/me/drive/root:/Attachments/Q4%20plan.docx:/content",
            "/v1.0/me/drive/root:/Q4%20plan.docx:/content",
            "/v1.0/me/drive/items/F1:/Q4%20plan.docx:/content",
        ]
    );
    assert_eq!(
        puts[0]
            .query("@microsoft.graph.conflictBehavior")
            .as_deref(),
        Some("rename")
    );
    assert_eq!(puts[0].body, b"PK..");
    assert_eq!(
        puts[0].header("content-type"),
        Some("application/octet-stream")
    );
    let link = &server.requests_to(&format!("{GRAPH}/drives/b!D1/items/I1/createLink"))[0];
    assert_eq!(
        link.json(),
        json!({ "type": "view", "scope": "organization" })
    );

    assert!(upload_and_share(&client, &file.path, "a/b").await.is_err());
    let e = upload_and_share(&client, &file.path, "bad")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("no id"), "{e}");
    let e = upload_and_share(&client, &file.path, "nodrive")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("no drive"), "{e}");
    assert!(
        upload_and_share(&client, &file.dir.join("gone.docx"), "")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn share_links_need_onedrive_ids_and_an_answer() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        &format!("{GRAPH}/drives/b!D/items/I/createLink"),
        200,
        json!({ "link": {} }),
    );
    let e = share_link(&client, "b!D", "I").await.unwrap_err();
    assert!(e.to_string().contains("No link"));
    assert!(share_link(&client, "", "I").await.is_err());
    assert!(share_link(&client, "b!D", "I/../x").await.is_err());
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn graphics_come_from_the_content_service_without_a_token() {
    let server = MockServer::start();
    server.json(
        "GET",
        "https://hubblecontent.osi.office.net/contentsvc/api/pivots?",
        200,
        json!([{ "MicrosoftContents": [
            { "Id": "a", "Glyph": "😄", "Description": "Grinning face" },
            { "Id": "b", "Glyph": "🎉", "Description": "Party popper" }
        ] }]),
    );
    let got = graphics("Emojis", "smile", 500, "Smilies").await.unwrap();
    assert_eq!(got["pivot"], "Emojis");
    assert_eq!(got["search"], "smile");
    assert_eq!(
        got["items"],
        json!([{ "id": "a", "glyph": "😄", "description": "Grinning face" }])
    );
    let r = &server.requests()[0];
    assert_eq!(
        r.query("filter").as_deref(),
        Some("pivotNames/any(p: p eq 'Emojis' )")
    );
    assert_eq!(r.query("search").as_deref(), Some("SMILE"));
    assert_eq!(r.query("top").as_deref(), Some("200"));
    assert_eq!(r.query("app").as_deref(), Some("5"));
    assert_eq!(r.header("authorization"), None);
    assert_eq!(r.header("user-agent"), Some(OWA_USER_AGENT));
    // Other pivots keep every item; the count is at least one.
    let got = graphics("Stickers", "", 0, "Smilies").await.unwrap();
    assert_eq!(got["items"].as_array().unwrap().len(), 2);
    assert_eq!(server.requests()[1].query("top").as_deref(), Some("1"));
    assert!(graphics("Icons", "x", 10, "").await.is_err());
    assert_eq!(server.requests().len(), 2);

    server.on(
        "GET",
        "https://hubblecontent.osi.office.net/contentsvc/api/pivots?",
        |_| Reply::status(500),
    );
    assert!(graphics("Stock Images", "x", 10, "").await.is_err());
}

#[tokio::test]
async fn stock_image_themes_are_their_pivots_themes() {
    let server = MockServer::start();
    server.json(
        "GET",
        "https://hubblecontent.osi.office.net/contentsvc/api/pivots/f8218404-63dd-4670-b0f5-f8b50674f963/themes",
        200,
        json!([
            { "Id": "t1", "Name": "x", "NameWithLocale": "business", "ThumbnailInfo": { "Small": { "Path": "p/s.jpg" } } },
            { "Id": "t2" }
        ]),
    );
    let got = graphics_themes("Stock Images").await.unwrap();
    assert_eq!(
        got,
        json!({ "kind": "Stock Images", "themes": [{ "id": "t1", "name": "Business", "thumb": format!("{HUBBLE_CDN}p/s.jpg") }] })
    );
    assert!(graphics_themes("Stickers").await.is_err());
    // Emojis' themes are asked by their own id (here unanswered).
    assert!(graphics_themes("Emojis").await.is_err());
    let asked: Vec<String> = server.requests().iter().map(Request::path).collect();
    assert_eq!(
        asked,
        [
            "/contentsvc/api/pivots/f8218404-63dd-4670-b0f5-f8b50674f963/themes",
            "/contentsvc/api/pivots/84e04d41-3574-4764-a2d3-c24ae80c75eb/themes"
        ]
    );
}

#[tokio::test]
async fn a_stock_picture_is_kept_in_a_private_file() {
    let server = MockServer::start();
    server.on("GET", HUBBLE_CDN, |_| {
        Reply::bytes(200, "image/jpeg", b"JPEGDATA".to_vec())
    });
    let e = graphics_file("https://example.com/p.jpg")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("Not a stock picture"));
    let file = graphics_file(&format!("{HUBBLE_CDN}m365content/publish/a b/1.jpg"))
        .await
        .unwrap();
    let kept = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    assert_eq!(kept.unwrap(), b"JPEGDATA");
    let name = file.file_name().unwrap().to_str().unwrap();
    assert!(name.ends_with("-1.jpg"), "{name}");
    assert_eq!(file.parent().unwrap().file_name().unwrap(), "graphics");
    server.on("GET", HUBBLE_CDN, |_| Reply::status(404));
    assert!(graphics_file(&format!("{HUBBLE_CDN}x.png")).await.is_err());
}

#[tokio::test]
async fn time_suggestions_ask_outlooks_scheduling_service() {
    let server = outlook();
    let tz = mailbox_time_zone().await;
    let url = "https://outlook.office.com/SchedulingB2/api/v1.0/me/findmeetingtimes";
    server.sequence(
        "POST",
        url,
        vec![
            Reply::json(
                200,
                json!({ "MeetingTimeSuggestions": [{
                    "Confidence": 100.0, "OrganizerAvailability": "Free",
                    "AttendeeAvailability": [{ "Availability": "Free" }, { "Availability": "Busy" }],
                    "MeetingTimeSlot": { "Start": { "DateTime": "2026-12-01T17:00:00.0000000", "TimeZone": "UTC" },
                                         "End": { "DateTime": "2026-12-01T17:45:00.0000000", "TimeZone": "UTC" } }
                }], "EmptySuggestionsReason": "" }),
            ),
            Reply::json(200, json!({ "EmptySuggestionsReason": "AttendeesUnavailable" })),
            Reply::text(500, "scheduling failed"),
        ],
    );
    let got = find_meeting_times(&json!({
        "attendees": [{ "address": "a@contoso.test" }, { "address": " b@contoso.test ", "optional": true }, { "address": "nobody" }],
        "duration": 45, "from": "2026-12-01T09:00:00", "to": "2026-12-10T09:00:00",
        "query": "Date:2026-12-01..2026-12-06", "existing": true
    }))
    .await
    .unwrap();
    assert_eq!(
        got,
        json!({ "suggestions": [{ "start": "2026-12-01T17:00:00Z", "end": "2026-12-01T17:45:00Z", "available": 2, "total": 3, "confidence": 100.0 }], "reason": "" })
    );
    let sent = server.requests_to(url);
    let r = &sent[0];
    assert_eq!(r.header("authorization"), Some(bearer().as_str()));
    assert_eq!(r.header("x-isupdateevent"), Some("true"));
    assert_eq!(
        r.header("x-findmeetingtimes-appscenario"),
        Some("suggestions")
    );
    assert_eq!(r.header("x-tenantid"), Some(TENANT));
    let b = r.json();
    assert_eq!(
        b["attendees"],
        json!([
            { "EmailAddress": { "address": "a@contoso.test" }, "Type": "required" },
            { "EmailAddress": { "address": "b@contoso.test" }, "Type": "optional" }
        ])
    );
    assert_eq!(b["meetingDuration"], "PT45M");
    assert_eq!(
        b["timeConstraint"]["timeslots"][0]["Start"],
        json!({ "DateTime": "2026-12-01 09:00:00", "TimeZone": tz.as_str() })
    );
    assert_eq!(
        b["constraints"],
        json!({ "queryExpression": "Date:2026-12-01..2026-12-06" })
    );

    // A series: its pattern in the mailbox's zone, no timeslot.
    let got = find_meeting_times(&json!({
        "recurrence": { "pattern": { "type": "weekly", "interval": 1, "daysOfWeek": ["thursday"] }, "range": { "type": "endDate", "startDate": "2026-12-03" } }
    }))
    .await
    .unwrap();
    assert_eq!(got["suggestions"], json!([]));
    assert_eq!(got["reason"], "AttendeesUnavailable");
    let sent = server.requests_to(url);
    let b = sent[1].json();
    assert!(b.get("timeConstraint").is_none());
    assert_eq!(b["meetingDuration"], "PT30M");
    assert_eq!(
        b["constraints"]["patternedRecurrence"]["range"]["recurrenceTimeZone"],
        tz.as_str()
    );
    assert_eq!(sent[1].header("x-isupdateevent"), None);

    let e = find_meeting_times(&json!({})).await.unwrap_err();
    assert!(e.to_string().contains("findmeetingtimes: 500"), "{e}");
}

#[test]
fn files_become_data_addresses() {
    let file = TempFile::new("s.png", &[0x89, b'P', b'N', b'G']);
    assert_eq!(
        file_data_uri(&file.path, "image/png").unwrap(),
        "data:image/png;base64,iVBORw=="
    );
    assert!(file_data_uri(&file.dir.join("none.png"), "image/png").is_err());
}

#[test]
fn file_icons_and_types_are_outlooks() {
    let icon = |n: &str| {
        file_type_icon(n)
            .rsplit('/')
            .next()
            .unwrap()
            .trim_end_matches(".png")
            .to_string()
    };
    for (name, kind) in [
        ("a.DOCX", "docx"),
        ("a.dotm", "dotx"),
        ("a.xlsb", "xlsx"),
        ("a.xltx", "xltx"),
        ("a.pps", "pptx"),
        ("a.potx", "potx"),
        ("a.ppsx", "ppsx"),
        ("a.pdf", "pdf"),
        ("a.log", "txt"),
        ("a.rtf", "rtf"),
        ("a.csv", "csv"),
        ("a.onetoc", "one"),
        ("a.vsdx", "vsdx"),
        ("a.mpp", "mpp"),
        ("a.pub", "pub"),
        ("a.fluid", "loop"),
        ("a.tgz", "zip"),
        ("a.heic", "photo"),
        ("a.svg", "vector"),
        ("a.flac", "audio"),
        ("a.webm", "video"),
        ("a.mht", "html"),
        ("a.xml", "xml"),
        ("a.rs", "code"),
        ("a.msg", "email"),
        ("a.msi", "exe"),
        ("a.url", "link"),
        ("README", "genericfile"),
    ] {
        assert_eq!(icon(name), kind, "{name}");
    }
    assert!(file_type_icon("a.pdf").starts_with("https://res.public.onecdn.static.microsoft/"));
    for (name, mime) in [
        ("a.txt", "text/plain"),
        ("a.PDF", "application/pdf"),
        ("a.png", "image/png"),
        ("a.jpeg", "image/jpeg"),
        ("a.gif", "image/gif"),
        ("a.zip", "application/zip"),
        ("a.csv", "text/csv"),
        ("a.htm", "text/html"),
        ("a.bin", "application/octet-stream"),
    ] {
        assert_eq!(mime_of(name), mime, "{name}");
    }
    assert!(mime_of("a.docx").contains("wordprocessingml"));
    assert!(mime_of("a.xlsx").contains("spreadsheetml"));
    assert!(mime_of("a.pptx").contains("presentationml"));
}

#[test]
fn email_reminders_are_saved_as_outlooks() {
    let got = inbox_reminders(&[
        json!({ "id": "R1", "offset": 1440, "message": "Tomorrow", "sendOption": "AllAttendees" }),
        json!({ "id": "", "sendOption": "Someone" }),
    ]);
    assert_eq!(
        got,
        json!([
            { "__typename": "InboxReminder", "ReminderOffset": 1440, "Message": "Tomorrow", "IsOrganizerReminder": true,
              "SendOption": "AllAttendees", "OccurrenceChange": "None", "Id": "R1" },
            { "__typename": "InboxReminder", "ReminderOffset": 15, "Message": "", "IsOrganizerReminder": true,
              "SendOption": "User", "OccurrenceChange": "None" }
        ])
    );
}
