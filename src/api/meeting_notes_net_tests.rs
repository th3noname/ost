// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Meeting notes' requests against the local test server.

use super::*;
use crate::test_support::{ME_OID, MINTED_TOKEN, MockServer, Reply, TENANT};

const THREADS: &str = "https://amer.ng.msg.teams.microsoft.com/v1/threads/";
const NOTES: &str = "https://teams.microsoft.com/api/mcps/prod/notes/getOrCreateMeetingNotes";

fn meeting() -> Meeting {
    Meeting {
        thread_id: "19:meeting_X@thread.v2".into(),
        organizer: format!("{ME_OID}@{TENANT}"),
        meeting_title: "OST TEST notes".into(),
        meeting_url: "https://teams.microsoft.com/l/meetup-join/x".into(),
        i_cal_uid: "040000008200E0".into(),
    }
}

fn caller() -> CollabCaller {
    CollabCaller {
        user: format!("{ME_OID}@{TENANT}"),
        organizer_upn: "test.user@example.test".into(),
    }
}

/// An expiry just ahead, so a pending answer is asked again after the
/// shortest wait (1 s).
fn soon() -> String {
    jiff::Timestamp::now()
        .checked_add(jiff::SignedDuration::from_millis(200))
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn fill_from_chat_takes_the_threads_meeting() {
    let server = MockServer::start();
    let client = server.sign_in();
    let meeting = json!({
        "subject": "Weekly", "meetingJoinUrl": "https://teams.microsoft.com/l/meetup-join/j",
        "iCalUid": "0400AB", "organizerId": "org-oid", "tenantId": "ten",
    });
    server.json(
        "GET",
        THREADS,
        200,
        json!({"properties": {"meeting": meeting.to_string()}}),
    );
    let mut m = Meeting {
        thread_id: "19:meeting_X@thread.v2".into(),
        ..Default::default()
    };
    fill_from_chat(&client, &mut m).await;
    assert_eq!(m.i_cal_uid, "0400AB");
    assert_eq!(m.organizer, "org-oid@ten");
    assert_eq!(m.meeting_title, "Weekly");
    assert_eq!(m.meeting_url, "https://teams.microsoft.com/l/meetup-join/j");
    let sent = server.requests_to(THREADS);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].path(),
        "/v1/threads/19%3Ameeting_X%40thread.v2",
        "the thread is one path segment"
    );
    assert_eq!(sent[0].query("view").as_deref(), Some("msnp24Equivalent"));
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );

    // What the call already said is kept.
    let mut known = meeting_with_title("Mine");
    known.i_cal_uid = String::new();
    fill_from_chat(&client, &mut known).await;
    assert_eq!(known.meeting_title, "Mine");
    assert_eq!(known.organizer, format!("{ME_OID}@{TENANT}"));
    assert_eq!(known.i_cal_uid, "0400AB");
}

fn meeting_with_title(title: &str) -> Meeting {
    Meeting {
        meeting_title: title.into(),
        ..meeting()
    }
}

#[tokio::test]
async fn fill_from_chat_asks_nothing_when_it_knows_enough() {
    let server = MockServer::start();
    let client = server.sign_in();
    let mut m = meeting();
    fill_from_chat(&client, &mut m).await;
    let mut none = Meeting::default();
    fill_from_chat(&client, &mut none).await;
    assert!(server.requests().is_empty());
    assert_eq!(m, meeting());
}

#[tokio::test]
async fn fill_from_chat_names_an_untitled_meeting_by_its_event() {
    let server = MockServer::start();
    let client = server.sign_in();
    // The thread has no meeting; the calendar event names it.
    server.json("GET", THREADS, 200, json!({"properties": {}}));
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/events",
        200,
        json!({"value": [{"subject": "From the calendar", "body": {"content": "<p/>"}}]}),
    );
    let mut m = meeting_with_title("");
    fill_from_chat(&client, &mut m).await;
    assert_eq!(m.meeting_title, "From the calendar");
    let ev = server.requests_to("https://graph.microsoft.com/v1.0/me/events");
    assert_eq!(
        ev[0].query("$filter").as_deref(),
        Some("iCalUId eq '040000008200E0'")
    );
    assert_eq!(ev[0].header("authorization"), Some("Bearer test-graph"));
}

#[tokio::test]
async fn fill_from_chat_asks_again_after_a_429_and_gives_up_on_errors() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.sequence(
        "GET",
        THREADS,
        vec![
            Reply::status(429),
            Reply::json(
                200,
                json!({"properties": {"meeting": {"subject": "After 429", "meetingJoinUrl": "https://teams.microsoft.com/l/meetup-join/x"}}}),
            ),
        ],
    );
    let mut m = Meeting {
        thread_id: "19:t@thread.v2".into(),
        ..Default::default()
    };
    fill_from_chat(&client, &mut m).await;
    assert_eq!(m.meeting_title, "After 429");
    assert_eq!(server.requests_to(THREADS).len(), 2);

    // Another error: nothing filled, no retry, no calendar lookup without
    // an iCalUid.
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("GET", THREADS, |_| Reply::status(500));
    let mut m = Meeting {
        thread_id: "19:t@thread.v2".into(),
        ..Default::default()
    };
    fill_from_chat(&client, &mut m).await;
    assert_eq!(
        m,
        Meeting {
            thread_id: "19:t@thread.v2".into(),
            ..Default::default()
        }
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn get_or_create_asks_the_notes_service_as_teams() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    server.json(
        "POST",
        NOTES,
        200,
        json!({"resources": [{"type": "Notes", "location": "https://t.sharepoint.com/:fl:/p", "resourceState": "Committed"}]}),
    );
    let got = get_or_create(&meeting()).await.unwrap();
    assert_eq!(got, "https://t.sharepoint.com/:fl:/p");
    let sent = server.requests_to(NOTES);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {MINTED_TOKEN}").as_str())
    );
    assert_eq!(
        sent[0].header("content-type"),
        Some("application/json;charset=UTF-8")
    );
    assert!(sent[0].header("x-ms-correlation-id").is_some());
    assert_eq!(sent[0].json(), request_body(&meeting()));
    // The token was minted for the notes service.
    let mint = server.requests_to("https://login.microsoftonline.com/");
    if let Some(m) = mint.first() {
        assert!(m.text().contains("6bc3b958-689b-49f5-9006-36d165f30e00"));
    }
}

#[tokio::test]
async fn get_or_create_needs_a_meeting() {
    let server = MockServer::start();
    server.sign_in();
    let e = get_or_create(&Meeting::default()).await.unwrap_err();
    assert!(format!("{e:#}").contains("isn't a meeting"));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn get_or_create_waits_out_pending_and_reports_failures() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = calls.clone();
    server.on("POST", NOTES, move |_| {
        if n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Reply::json(
                200,
                json!({"resources": [{"type": "notes", "resourceState": "Pending"}], "expiry": soon()}),
            )
        } else {
            // A link without a state counts as done.
            Reply::json(
                200,
                json!({"resources": [{"type": "notes", "location": "https://t/:fl:/q"}]}),
            )
        }
    });
    assert_eq!(get_or_create(&meeting()).await.unwrap(), "https://t/:fl:/q");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);

    // An error answer.
    server.json("POST", NOTES, 403, json!({"error": "no"}));
    let e = get_or_create(&meeting()).await.unwrap_err();
    assert!(format!("{e:#}").contains("answered 403"), "{e:#}");

    // No link and no state.
    server.json("POST", NOTES, 200, json!({"resources": []}));
    let e = get_or_create(&meeting()).await.unwrap_err();
    assert!(format!("{e:#}").contains("no notes (no link)"), "{e:#}");

    // A state that isn't pending or committed.
    server.json(
        "POST",
        NOTES,
        200,
        json!({"resources": [{"type": "Notes", "resourceState": "Failed"}]}),
    );
    let e = get_or_create(&meeting()).await.unwrap_err();
    assert!(format!("{e:#}").contains("no notes (failed)"), "{e:#}");

    // A reply that isn't JSON.
    server.on("POST", NOTES, |_| Reply::text(200, "nope"));
    assert!(get_or_create(&meeting()).await.is_err());
}

#[tokio::test]
async fn get_or_create_gives_up_after_teams_retries() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    server.on("POST", NOTES, |_| {
        Reply::json(
            200,
            json!({"resources": [{"type": "Notes", "resourceState": "Pending"}], "expiry": soon()}),
        )
    });
    let e = get_or_create(&meeting()).await.unwrap_err();
    assert!(format!("{e:#}").contains("no notes (pending)"), "{e:#}");
    // The first ask and Teams' three more.
    assert_eq!(server.requests_to(NOTES).len(), 4);
}

#[tokio::test]
async fn read_notes_reads_the_collab_object() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let base = "https://teams.microsoft.com/api/mcps/emea/collab/readcollabobject/V2/";
    server.json(
        "GET",
        base,
        200,
        json!({"resources": [{"type": "Notes", "location": "https://t/:fl:/n"}]}),
    );
    let got = read_notes("emea", "org", "ten", "0400", "19:m@thread.v2")
        .await
        .unwrap();
    assert_eq!(got, "https://t/:fl:/n");
    let sent = server.requests_to(base);
    assert_eq!(
        sent[0].path(),
        "/api/mcps/emea/collab/readcollabobject/V2/org@ten/0400/19:m@thread.v2"
    );
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {MINTED_TOKEN}").as_str())
    );

    // None yet (404), and a failure.
    server.on("GET", base, |_| Reply::status(404));
    assert_eq!(read_notes("emea", "o", "t", "u", "th").await.unwrap(), "");
    server.on("GET", base, |_| Reply::status(500));
    assert!(read_notes("emea", "o", "t", "u", "th").await.is_err());
    // An answer that isn't JSON reads as none.
    server.on("GET", base, |_| Reply::text(200, "x"));
    assert_eq!(read_notes("emea", "o", "t", "u", "th").await.unwrap(), "");
    // Path characters are refused before anything is sent.
    let before = server.requests().len();
    assert!(read_notes("emea", "o/../x", "t", "u", "th").await.is_err());
    assert!(read_notes("emea", "", "t", "u", "th").await.is_err());
    assert_eq!(server.requests().len(), before);
}

#[tokio::test]
async fn reserve_and_commit_as_teams() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let reserve_url = "https://teams.microsoft.com/api/mcps/us/collab/reserveresource";
    let commit_url = "https://teams.microsoft.com/api/mcps/us/collab/commitresource";
    server.json(
        "POST",
        reserve_url,
        200,
        json!({"isLeader": true, "secret": "s3", "resourceState": "Pending"}),
    );
    let r = reserve("us", &meeting(), &caller(), Host::InMeeting)
        .await
        .unwrap();
    assert!(r.is_leader);
    assert_eq!(r.secret, "s3");
    assert_eq!(r.state, "pending");
    let sent = server.requests_to(reserve_url);
    assert_eq!(
        sent[0].json(),
        reserve_body(&meeting(), &caller(), Host::InMeeting)
    );
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {MINTED_TOKEN}").as_str())
    );

    server.json("PATCH", commit_url, 200, json!({"wasSuccessful": true}));
    commit(
        "us",
        &meeting(),
        &caller(),
        "s3",
        "https://t/:fl:/p",
        Host::InMeeting,
    )
    .await
    .unwrap();
    let sent = server.requests_to(commit_url);
    assert_eq!(sent[0].method, "PATCH");
    assert_eq!(
        sent[0].json(),
        commit_body(
            &meeting(),
            &caller(),
            "s3",
            "https://t/:fl:/p",
            Host::InMeeting
        )
    );

    // (An invitation's notes commit as Teams' calendar details page.)
    server.json("PATCH", commit_url, 200, json!({"wasSuccessful": true}));
    commit(
        "us",
        &meeting(),
        &caller(),
        "s4",
        "https://t/:fl:/q",
        Host::CalendarDetails,
    )
    .await
    .unwrap();
    let sent = server.requests_to(commit_url);
    assert_eq!(
        sent.last().unwrap().json()["metadata"]["hostClient"],
        "TeamsCalendarDetailsPage"
    );

    // A commit the service says failed, one it refused, and an empty answer.
    server.json(
        "PATCH",
        commit_url,
        200,
        json!({"wasSuccessful": false, "statusCode": 6176}),
    );
    let e = commit("us", &meeting(), &caller(), "s", "u", Host::InMeeting)
        .await
        .unwrap_err();
    assert!(
        format!("{e:#}").contains("weren't committed (6176)"),
        "{e:#}"
    );
    server.on("PATCH", commit_url, |_| Reply::status(409));
    let e = commit("us", &meeting(), &caller(), "s", "u", Host::InMeeting)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("answered 409"), "{e:#}");
    server.on("PATCH", commit_url, |_| Reply::status(204));
    commit("us", &meeting(), &caller(), "s", "u", Host::InMeeting)
        .await
        .unwrap();
}

#[tokio::test]
async fn reserve_waits_while_someone_else_makes_them() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let url = "https://teams.microsoft.com/api/mcps/us/collab/reserveresource";
    server.sequence(
        "POST",
        url,
        vec![
            Reply::json(200, json!({"isLeader": false, "resourceState": "pending"})),
            Reply::json(
                200,
                json!({"isLeader": false, "collab": {"resources": [{"type": "Notes", "location": "https://t/:fl:/made"}]}}),
            ),
        ],
    );
    let r = reserve("", &meeting(), &caller(), Host::InMeeting)
        .await
        .unwrap();
    assert!(!r.is_leader);
    assert_eq!(r.location, "https://t/:fl:/made");
    assert_eq!(server.requests_to(url).len(), 2);

    // Not a scheduled meeting; a refused reserve.
    let e = reserve("us", &Meeting::default(), &caller(), Host::InMeeting)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("Not a scheduled meeting"));
    server.on("POST", url, |_| Reply::status(500));
    assert!(
        reserve("us", &meeting(), &caller(), Host::InMeeting)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn notes_item_reads_the_files_sharepoint_ids() {
    let server = MockServer::start();
    let client = server.sign_in();
    let link = "https://t.sharepoint.com/:fl:/g/n?e=1";
    let id = crate::api::drive::share_id("https://t.sharepoint.com/:fl:/g/n");
    let path = format!("https://graph.microsoft.com/v1.0/shares/{id}/driveItem");
    server.json(
        "GET",
        &path,
        200,
        json!({"name": "N.loop", "sharepointIds": {"siteUrl": "https://t.sharepoint.com/s", "listId": "L", "listItemId": "7"}}),
    );
    let got = notes_item(&client, link).await.unwrap();
    assert_eq!(
        got,
        json!({"site": "https://t.sharepoint.com/s", "list": "L", "item": "7", "name": "N.loop"})
    );
    assert_eq!(
        server.requests_to(&path)[0].query("$select").as_deref(),
        Some("name,sharepointIds,webUrl")
    );
    server.json("GET", &path, 200, json!({"name": "N.loop"}));
    assert!(notes_item(&client, link).await.is_err());
}

#[tokio::test]
async fn delete_test_notes_deletes_only_test_pages() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive/special/meetings/children",
        200,
        json!({"value": [
            {"id": "A1", "name": "OST TEST 212 a.loop", "parentReference": {"driveId": "D1"}},
            {"id": "A2", "name": "OST TEST 212 b.docx", "parentReference": {"driveId": "D1"}},
            {"id": "A3", "name": "Real notes.loop", "parentReference": {"driveId": "D1"}},
            {"id": "A4", "name": "OST TEST 212 c.loop", "parentReference": {"driveId": "D1"}},
        ]}),
    );
    server.on(
        "DELETE",
        "https://graph.microsoft.com/v1.0/drives/D1/items/A1",
        |_| Reply::status(204),
    );
    server.on(
        "DELETE",
        "https://graph.microsoft.com/v1.0/drives/D1/items/A4",
        |_| Reply::status(500),
    );
    let gone = delete_test_notes(&client, "OST TEST 212").await.unwrap();
    assert_eq!(gone, ["OST TEST 212 a.loop"]);
    let deletes: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "DELETE")
        .map(|r| r.path())
        .collect();
    assert_eq!(
        deletes,
        ["/v1.0/drives/D1/items/A1", "/v1.0/drives/D1/items/A4"]
    );
    // Only test notes.
    assert!(delete_test_notes(&client, "Real").await.is_err());
}

#[tokio::test]
async fn organizer_upn_is_yours_or_graphs() {
    let server = MockServer::start();
    let client = server.sign_in();
    assert_eq!(
        organizer_upn(&client, &format!("{ME_OID}@{TENANT}")).await,
        "test.user@example.test"
    );
    assert_eq!(organizer_upn(&client, "").await, "test.user@example.test");
    assert_eq!(organizer_upn(&client, "not-a-guid@t").await, "");
    let other = "99999999-2222-3333-4444-555555555555";
    let path = format!("https://graph.microsoft.com/v1.0/users/{other}");
    server.json(
        "GET",
        &path,
        200,
        json!({"userPrincipalName": "boss@example.test"}),
    );
    assert_eq!(
        organizer_upn(&client, &format!("{other}@t")).await,
        "boss@example.test"
    );
    assert_eq!(
        server.requests_to(&path)[0].query("$select").as_deref(),
        Some("userPrincipalName")
    );
    server.on("GET", &path, |_| Reply::status(404));
    assert_eq!(organizer_upn(&client, &format!("{other}@t")).await, "");
}

#[tokio::test]
async fn meetings_target_and_edit_link() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive/special/meetings",
        200,
        json!({"id": "F", "name": "Meetings", "parentReference": {"driveId": "b!drive"}}),
    );
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive?",
        200,
        json!({"id": "b!other", "webUrl": "https://t-my.sharepoint.com/personal/u_t_com/Documents"}),
    );
    let t = meetings_target(&client).await.unwrap();
    assert_eq!(
        t,
        Target {
            site_url: "https://t-my.sharepoint.com/personal/u_t_com".into(),
            drive_id: "b!drive".into(),
            file_path: "Meetings".into(),
        }
    );

    let create = "https://t-my.sharepoint.com/personal/u_t_com/_api/v2.1/drives/b!drive/items/01AB/createLink";
    server.json(
        "POST",
        create,
        200,
        json!({"link": {"webUrl": "https://t-my.sharepoint.com/:fl:/p/u/tok"}}),
    );
    let link = edit_link(&client, "b!drive", "01AB").await.unwrap();
    assert_eq!(link, "https://t-my.sharepoint.com/:fl:/p/u/tok");
    let sent = server.requests_to(create);
    assert_eq!(
        sent[0].json(),
        json!({"type": "edit", "scope": "organization"})
    );
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {MINTED_TOKEN}").as_str())
    );
    // Not ids; a refused link; an answer without one.
    assert!(edit_link(&client, "b/d", "01AB").await.is_err());
    assert!(edit_link(&client, "", "01AB").await.is_err());
    server.json("POST", create, 200, json!({}));
    assert!(edit_link(&client, "b!drive", "01AB").await.is_err());
    server.on("POST", create, |_| Reply::status(403));
    assert!(edit_link(&client, "b!drive", "01AB").await.is_err());
}

#[tokio::test]
async fn meetings_target_falls_back_to_the_drive() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive/special/meetings",
        200,
        json!({}),
    );
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive?",
        200,
        json!({"id": "b!own", "webUrl": "https://t-my.sharepoint.com/personal/u/Documents"}),
    );
    let t = meetings_target(&client).await.unwrap();
    assert_eq!(t.drive_id, "b!own");
    assert_eq!(t.file_path, "Meetings");
    // No OneDrive site.
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive?",
        200,
        json!({"id": "b!own", "webUrl": "https://t.sharepoint.com/sites/x"}),
    );
    assert!(meetings_target(&client).await.is_err());
    // No drive id.
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/drive?",
        200,
        json!({"webUrl": "https://t-my.sharepoint.com/personal/u/Documents"}),
    );
    assert!(meetings_target(&client).await.is_err());
}
