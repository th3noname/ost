// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The chat service, CSA, middle tier and Graph requests of `chat.rs`,
//! driven against the local test server (`crate::test_support`), and the
//! chat list's and names' rules.
//!
//! The module's caches (names, members, the chat list's older slices) are
//! shared by every test in the process: each test uses ids of its own, and
//! everything that reads the chat list takes a turn with `chat_list_turn`.

use super::*;
use crate::config::Config;
use crate::identity::{AccountIdentity, AccountKind};
use crate::test_support::{ME_OID, MockServer, Reply, signed_in_config};
use serde_json::json;
use std::collections::HashMap;

thread_local! {
    /// The folder `kept_names_path` names on this thread (none: nothing is
    /// kept), so no test reads or writes the profile's own chat names.
    pub(super) static KEPT_NAMES_DIR: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

const CHAT_SVC: &str = "https://amer.ng.msg.teams.microsoft.com";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";
const SHORT_PROFILE: &str = "https://teams.microsoft.com/api/mt/amer/beta/users/fetchShortProfile";
const TFL_PROFILES: &str = "https://teams.microsoft.com/api/mt/amer/beta/users/fetchTflProfiles";
const PERSONAL_MT: &str = "https://teams.live.com/api/mt";
const PERSONAL_ME: &str = "8:live:.cid.5310b0b0b0b0b0b";

fn me_mri() -> String {
    format!("8:orgid:{ME_OID}")
}

/// The chat service's thread URL for `id`, as the code builds it.
fn thread_url(id: &str) -> String {
    format!(
        "{CHAT_SVC}/v1/threads/{}?view=msnp24Equivalent",
        super::super::path_segment(id)
    )
}

/// Azure AD's token endpoint, for the middle tier's and the groups
/// service's minted tokens.
fn mock_aad(server: &MockServer, token: &str) {
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": token, "token_type": "Bearer", "expires_in": 3600}),
    );
}

/// fetchShortProfile answering with the records of `people` that were
/// asked for.
fn mock_short_profiles(server: &MockServer, prefix: &str, people: Vec<serde_json::Value>) {
    server.on("POST", prefix, move |req| {
        let asked: Vec<String> = serde_json::from_slice(&req.body).unwrap_or_default();
        let value: Vec<serde_json::Value> = people
            .iter()
            .filter(|p| {
                asked
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(p["mri"].as_str().unwrap_or_default()))
            })
            .cloned()
            .collect();
        Reply::json(200, json!({ "value": value }))
    });
}

fn personal_config() -> Config {
    let mut c = signed_in_config();
    c.set_identity(AccountIdentity {
        kind: AccountKind::Personal,
        mri: PERSONAL_ME.into(),
        object_id: "00000000-0000-0000-0531-0b0b0b0b0b0b".into(),
        tenant_id: None,
        display_name: Some("Pat Personal".into()),
        upn: Some("pat@example.test".into()),
    });
    c.set_region_gtms(json!({
        "chatService": CHAT_SVC,
        "chatServiceAfd": "https://teams.live.com/api/chatsvc/consumer",
        "middleTier": PERSONAL_MT,
    }));
    c
}

fn props(v: serde_json::Value) -> HashMap<String, serde_json::Value> {
    serde_json::from_value(v).unwrap()
}

fn conv(v: serde_json::Value) -> Conversation {
    serde_json::from_value(v).unwrap()
}

fn person(mri: &str, display: &str) -> ChatPerson {
    ChatPerson {
        mri: mri.into(),
        display: display.into(),
        ..Default::default()
    }
}

// -- Pure rules ---------------------------------------------------------

#[test]
fn chats_teams_leaves_out_of_its_list() {
    let none = props(json!({}));
    // An empty one-on-one, not an empty group chat.
    assert!(unlisted(&none, true, true, false));
    assert!(!unlisted(&none, true, false, false));
    assert!(!unlisted(&none, false, true, false));
    assert!(unlisted(
        &props(json!({"threadSubType": "LobbyChat"})),
        false,
        false,
        false
    ));
    // A breakout room's chat (no chat policy) and a meeting chat you left.
    assert!(unlisted(
        &props(json!({"threadType": "meeting"})),
        false,
        false,
        false
    ));
    let meeting = json!({"threadType": "meeting", "meetingChatPolicy": "x"});
    assert!(!unlisted(&props(meeting.clone()), false, false, false));
    let mut left_meeting = meeting.clone();
    left_meeting["lastleaveat"] = json!("200");
    left_meeting["lastjoinat"] = json!(100);
    assert!(unlisted(&props(left_meeting), false, false, false));
    // A group chat you left stays listed.
    let left_group = json!({"threadType": "chat", "lastleaveat": "200"});
    assert!(!unlisted(&props(left_group), false, false, false));
}

#[test]
fn leaving_counts_after_the_last_join_only() {
    assert!(left(&props(
        json!({"lastleaveat": "200", "lastjoinat": "100"})
    )));
    assert!(!left(&props(
        json!({"lastleaveat": 100, "lastjoinat": 200})
    )));
    assert!(left(&props(json!({"lastleaveat": " 5 "}))));
    // No leave, or a zero / unreadable one, isn't leaving.
    assert!(!left(&props(json!({"lastjoinat": "100"}))));
    assert!(!left(&props(json!({"lastleaveat": "0"}))));
    assert!(!left(&props(json!({"lastleaveat": "soon"}))));
}

#[test]
fn a_conversation_is_named_by_its_topic_then_sender_then_id() {
    let topic = conv(json!({"id": "19:a@thread.v2", "threadProperties": {"topic": "Plans"}}));
    assert_eq!(conversation_name(&topic), "Plans");
    assert!(has_topic(&topic));
    let sender = conv(
        json!({"id": "19:b@thread.v2", "threadProperties": {"topic": ""},
        "lastMessage": {"imdisplayname": "Sam Sender"}}),
    );
    assert_eq!(conversation_name(&sender), "Sam Sender");
    assert!(!has_topic(&sender));
    let bare = conv(json!({"id": "19:c@thread.v2", "lastMessage": {"imdisplayname": ""}}));
    assert_eq!(conversation_name(&bare), "19:c@thread.v2");
    assert_eq!(conversation_name(&conv(json!({}))), "[unknown]");
    // Muted: alerts "false" (any case, trimmed, as Teams reads it); "true"
    // is not; anything else says nothing.
    assert_eq!(alerts_muted(Some("false")), Some(true));
    assert_eq!(alerts_muted(Some(" False ")), Some(true));
    assert_eq!(alerts_muted(Some("true")), Some(false));
    assert_eq!(alerts_muted(Some("")), None);
    assert_eq!(alerts_muted(None), None);
}

#[test]
fn group_chats_without_a_name_are_named_after_their_members() {
    let me = "8:orgid:me";
    let people = |names: &[(&str, &str)]| -> Vec<ChatPerson> {
        names.iter().map(|(m, n)| person(m, n)).collect()
    };
    let members = |ids: &[&str]| -> Vec<String> { ids.iter().map(|s| s.to_string()).collect() };
    // Only you.
    assert_eq!(
        generated_title(&members(&["8:ORGID:ME"]), &[], me, "en-us"),
        "Just me"
    );
    // Nobody's name known.
    assert_eq!(
        generated_title(
            &members(&[me, "8:orgid:a"]),
            &people(&[(me, "Me")]),
            me,
            "en-us"
        ),
        "Unknown"
    );
    // Two others: a list in the app language.
    let two = people(&[(me, "Me"), ("8:orgid:b", "Bob"), ("8:orgid:a", "alice")]);
    let ids = members(&[me, "8:orgid:a", "8:orgid:b"]);
    assert_eq!(generated_title(&ids, &two, me, "en-us"), "alice and Bob");
    assert_eq!(generated_title(&ids, &two, me, "de-de"), "alice und Bob");
    // Five others: the first three by name, then "+N" (one more than are
    // left out).
    let five = people(&[
        ("8:orgid:e", "Eve"),
        ("8:orgid:d", "Dan"),
        ("8:orgid:c", "Cat"),
        ("8:orgid:b", "Ben"),
        ("8:orgid:a", "Ann"),
        (me, "Aaron Me"),
    ]);
    let ids = members(&[
        me,
        "8:orgid:a",
        "8:orgid:b",
        "8:orgid:c",
        "8:orgid:d",
        "8:orgid:e",
    ]);
    assert_eq!(
        generated_title(&ids, &five, me, "en-us"),
        "Ann, Ben, Cat, +3"
    );
    // Names too long for 24 characters: as many as fit.
    let long = people(&[
        ("8:orgid:a", "Alexandra Longname"),
        ("8:orgid:b", "Bartholomew X"),
    ]);
    let ids = members(&[me, "8:orgid:a", "8:orgid:b"]);
    assert_eq!(
        generated_title(&ids, &long, me, "en-us"),
        "Alexandra Longname, +2"
    );
    // All fit joined by commas, but not as a list: one fewer and "+2".
    let seven = people(&[
        ("8:orgid:a", "Aaaaaaa"),
        ("8:orgid:b", "Bbbbbbb"),
        ("8:orgid:c", "Ccccccc"),
    ]);
    let ids = members(&[me, "8:orgid:a", "8:orgid:b", "8:orgid:c"]);
    assert_eq!(
        generated_title(&ids, &seven, me, "en-us"),
        "Aaaaaaa, Bbbbbbb, +2"
    );
    // A person known but nameless reads Unknown; given names are used
    // when the display name starts with them.
    let nameless = vec![person("8:orgid:x", "")];
    assert_eq!(
        generated_title(&members(&[me, "8:orgid:x"]), &nameless, me, "en-us"),
        "Unknown"
    );
    let given = vec![ChatPerson {
        mri: "8:orgid:g".into(),
        display: "Gina Given".into(),
        given: "Gina".into(),
        surname: "Given".into(),
    }];
    assert_eq!(
        generated_title(&members(&[me, "8:orgid:g"]), &given, me, "en-us"),
        "Gina"
    );
}

#[test]
fn a_consumption_horizon_gives_its_arrival_time() {
    assert_eq!(
        horizon_arrival("1794226106734;1794226106999;123"),
        1794226106734
    );
    assert_eq!(horizon_arrival("5;0.5;x"), 5);
    assert_eq!(horizon_arrival("1;2"), 0);
    assert_eq!(horizon_arrival("1;;3"), 0);
    assert_eq!(horizon_arrival("a;2;3"), 0);
    assert_eq!(horizon_arrival("1;b;3"), 0);
    assert_eq!(horizon_arrival(""), 0);
}

#[test]
fn backroom_chats_are_named_as_teams_names_them() {
    assert_eq!(backroom_kind(&props(json!({"threadType": "meeting"}))), "");
    let planning = props(json!({"meetingChatType": "Backroom", "meeting": "{\"subject\":\"x\"}"}));
    assert_eq!(backroom_kind(&planning), "meeting");
    let townhall = props(json!({"meetingChatType": "backroom",
        "meeting": {"templateDetails": {"id": crate::calling::live_event::TOWNHALL_TEMPLATE.to_uppercase()}}}));
    assert_eq!(backroom_kind(&townhall), "event");
    let webinar = props(json!({"meetingChatType": "Backroom",
        "meeting": format!("{{\"templateDetails\":{{\"templateId\":\"{}\"}}}}", crate::calling::live_event::WEBINAR_TEMPLATE)}));
    assert_eq!(backroom_kind(&webinar), "event");
    assert_eq!(
        backroom_kind(&props(json!({"meetingChatType": "Backroom"}))),
        "meeting"
    );
    assert_eq!(backroom_title("event", "Launch"), "Event group: Launch");
    assert_eq!(backroom_title("meeting", "Sync"), "Planning group: Sync");
    assert_eq!(backroom_title("", "Sync"), "Sync");
    assert_eq!(notes_name("Test User"), "Test User (You)");
}

#[test]
fn the_list_shows_your_notes_first_and_leaves_system_streams_out() {
    let chat = |id: &str| ChatInfo {
        id: id.into(),
        name: id.into(),
        ..Default::default()
    };
    let chats = vec![
        chat("19:a@thread.v2"),
        chat("48:drafts"),
        chat("48:notes"),
        chat("19:channel@thread.tacv2"),
        chat("19:old@thread.skype"),
        ChatInfo {
            unlisted: true,
            ..chat("19:lobby@thread.v2")
        },
        ChatInfo {
            hidden: true,
            ..chat("19:hidden@thread.v2")
        },
        chat("19:b@unq.gbl.spaces"),
    ];
    let listed: Vec<(String, String)> = listed_chats(chats, "Test User")
        .into_iter()
        .map(|c| (c.id, c.name))
        .collect();
    assert_eq!(
        listed,
        [
            ("48:notes".to_string(), "Test User (You)".to_string()),
            ("19:a@thread.v2".into(), "19:a@thread.v2".into()),
            ("19:b@unq.gbl.spaces".into(), "19:b@unq.gbl.spaces".into()),
        ]
    );
}

#[test]
fn a_meeting_property_may_be_an_object_and_needs_a_join_link() {
    let m = thread_meeting(
        &json!({"meeting": {"meetingJoinUrl": "https://teams.microsoft.com/l/x",
        "isCancelled": true, "tenantId": "t", "networkId": "n", "scenario": "breakoutRoom"}}),
    )
    .unwrap();
    assert!(m.cancelled);
    assert_eq!(
        (
            m.tenant_id.as_str(),
            m.network_id.as_str(),
            m.scenario.as_str()
        ),
        ("t", "n", "breakoutRoom")
    );
    assert!(m.keys.contains(&"scenario".to_string()));
    assert!(thread_meeting(&json!({"meeting": {"subject": "no link"}})).is_none());
    assert!(thread_meeting(&json!({"meeting": "not json"})).is_none());
    assert!(thread_meeting(&json!({})).is_none());
}

#[test]
fn recordings_and_cards_preview_in_teams_words() {
    let rec = |status: &str| {
        format!(
            r#"<URIObject><RecordingStatus status="{status}"/><RecordingContent contentTypes="Recording,Transcript"/></URIObject>"#
        )
    };
    let cloud = "RichText/Media_CallRecording";
    let local = "RichText/Media_CallLocalRecording";
    assert_eq!(
        list_preview(&rec("Initial"), cloud, None),
        ("Recording has started".into(), true)
    );
    assert_eq!(
        list_preview(&rec("ChunkFinished"), cloud, None),
        ("Recording has stopped".into(), true)
    );
    assert_eq!(
        list_preview(&rec("Success"), cloud, None),
        ("Recording is ready".into(), true)
    );
    assert_eq!(
        list_preview(&rec("Success"), local, None),
        ("Recording has stopped".into(), true)
    );
    assert_eq!(
        list_preview(&rec("Other"), cloud, None),
        (String::new(), true)
    );
    // A cloud recording message that isn't a recording shows nothing; a
    // local one goes by its status.
    let bare = r#"<URIObject><RecordingStatus status="Initial"/></URIObject>"#;
    assert_eq!(list_preview(bare, cloud, None), (String::new(), true));
    assert_eq!(
        list_preview(bare, local, None),
        ("Recording has started".into(), true)
    );
    assert_eq!(
        list_preview("", "RichText/Media_Card", None),
        ("Sent a card".into(), true)
    );
    assert_eq!(
        list_preview("<p>Card text</p>", "RichText/Media_Card", None),
        ("Card text".into(), false)
    );
    assert_eq!(
        list_preview("x", "RichText/Media_CallTranscript", None),
        ("Transcript is available".into(), true)
    );
    assert_eq!(
        list_preview("x", "RichText/Media_Collaborate", None),
        (String::new(), true)
    );
    assert_eq!(
        list_preview("", "RichText/Media_Embed", None),
        ("Loop component".into(), true)
    );
    assert_eq!(
        list_preview(" <img src=\"x\"> ", "RichText/Html", None),
        ("Sent an image".into(), true)
    );
    assert_eq!(
        list_preview("<video src=\"v\"></video>", "RichText/Html", None),
        ("🎥 Video".into(), true)
    );
    let fwd = json!({"forwardTemplateId": "t1"});
    assert_eq!(
        list_preview("", "RichText/Html", Some(&fwd)),
        ("Forwarded a message".into(), true)
    );
    assert_eq!(
        list_preview(
            "",
            "RichText/Html",
            Some(&json!({"forwardTemplateId": null}))
        ),
        (String::new(), false)
    );
    assert_eq!(
        list_preview("<p>a &amp; b</p>", "RichText/Html", None),
        ("a & b".into(), false)
    );
}

#[test]
fn recording_rows_name_who_started_and_stopped_them() {
    let who = "8:orgid:53105310-0000-0000-0000-00000000aaaa";
    super::super::messages::remember_name(who, "Ivy Init");
    let auto = r#"<URIObject><RecordingStatus status="Initial"/><RecordingInitiatorId value="8:orgid:x" isAutoRecording="True"/></URIObject>"#;
    assert_eq!(
        recording_summary(auto, None).unwrap(),
        "Recording started automatically per the organizer's setting."
    );
    let started = format!(
        r#"<URIObject><RecordingStatus status="Initial"/><RecordingInitiatorId value="{who}"/></URIObject>"#
    );
    assert_eq!(
        recording_summary(&started, None).unwrap(),
        "Ivy Init started recording."
    );
    let stopped = format!(
        r#"<URIObject><RecordingStatus status="ChunkFinished"/><RecordingTerminatorId value="{who}"/></URIObject>"#
    );
    assert_eq!(
        recording_summary(&stopped, None).unwrap(),
        "Ivy Init stopped recording. Saving recording…"
    );
    // The organizer from the message when not given; hours only; an
    // unreadable duration is left out.
    let done = format!(
        r#"<URIObject><RecordingStatus status="Success"/><Title>Big &amp; long</Title><RecordingContent duration="01:00:00.250"/><MeetingOrganizerId value="{who}"/></URIObject>"#
    );
    assert_eq!(
        recording_summary(&done, None).unwrap(),
        "Recording · Big & long · 1h · organizer Ivy Init"
    );
    let odd = r#"<URIObject><RecordingContent duration="soon"/></URIObject>"#;
    assert_eq!(recording_summary(odd, Some("")).unwrap(), "Recording");
}

#[test]
fn text_is_escaped_for_teams_html() {
    assert_eq!(
        html_escape(r#"<b>"Tom" & 'Jerry'</b>"#),
        "&lt;b&gt;&quot;Tom&quot; &amp; &#39;Jerry&#39;&lt;/b&gt;"
    );
}

#[test]
fn a_changed_roster_drops_the_members_kept_for_it() {
    let a = "19:roster-a-net0531@thread.v2";
    let b = "19:roster-b-net0531@thread.v2";
    remember_members(a, vec!["8:orgid:x".into()]);
    remember_members(b, vec!["8:orgid:y".into()]);
    note_roster_versions([(a, "1".to_string()), (b, "1".to_string())]);
    // The same versions again: kept.
    note_roster_versions([(a, "1".to_string()), (b, "1".to_string())]);
    assert_eq!(known_member_ids(a), Some(vec!["8:orgid:x".to_string()]));
    // b's roster changed: read again next time.
    note_roster_versions([(a, "1".to_string()), (b, "2".to_string())]);
    assert_eq!(known_member_ids(a), Some(vec!["8:orgid:x".to_string()]));
    assert_eq!(known_member_ids(b), None);
    assert_eq!(known_member_ids("19:never-net0531@thread.v2"), None);
}

#[test]
fn kept_names_live_in_the_folder_given_and_go_on_sign_out() {
    let dir = std::env::temp_dir().join(format!(
        "ost-chat-net-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    // No folder: nothing kept, and forgetting touches nothing.
    assert_eq!(kept_names_path(), None);
    forget_kept_names();
    KEPT_NAMES_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
    let path = kept_names_path().unwrap();
    assert_eq!(path, dir.join("chat-names.json"));
    std::fs::write(&path, b"{}").unwrap();
    forget_kept_names();
    assert!(!path.exists());
    KEPT_NAMES_DIR.with(|d| *d.borrow_mut() = None);
    // A file that isn't kept names, or is unreadable, is ignored.
    let junk = dir.join("junk.json");
    std::fs::write(&junk, b"not json").unwrap();
    load_kept_names(&junk, "8:orgid:x");
    load_kept_names(&dir.join("missing.json"), "8:orgid:x");
    let nobody = dir.join("nobody.json");
    std::fs::write(&nobody, br#"{"me": "", "chats": {"19:kept-junk-net0531@thread.v2": ["1", ["8:orgid:x"]]}, "people": {}}"#).unwrap();
    load_kept_names(&nobody, "");
    assert!(known_title_members("19:kept-junk-net0531@thread.v2").is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

// -- Threads, members and messages --------------------------------------

#[tokio::test]
async fn a_chats_meeting_and_live_call_come_from_its_thread() {
    let server = MockServer::start();
    let client = server.sign_in();
    let id = "19:meeting_live-net0531@thread.v2";
    let future = unix_now() + 3600;
    let live = json!({"status": "Active", "expiration": future, "conversationId": "call-0531",
        "conversationUrl": "https://x/conv", "conversationType": "huddleGroupCall",
        "groupCallInitiator": "8:orgid:init", "groupCallInitiatorDisplayName": "Ina",
        "meetingData": {"meetingCode": "123", "passcode": "p"}});
    let ended = json!({"status": "Ended", "expiration": future, "conversationId": "old"});
    server.json(
        "GET",
        &thread_url(id),
        200,
        json!({"id": id, "properties": {
            "meeting": "{\"subject\":\"Weekly\",\"meetingJoinUrl\":\"https://teams.microsoft.com/l/meetup-join/x\"}",
            "awareness_conversationLiveState:1": live.to_string(),
            "awareness_conversationLiveState:2": ended.to_string(),
        }}),
    );
    let meeting = chat_meeting(&client, id).await.unwrap().unwrap();
    assert_eq!(meeting.subject, "Weekly");
    let call = thread_live_call(&client, id).await.unwrap().unwrap();
    assert_eq!(call.call_id, "call-0531");
    assert_eq!(call.initiator_name, "Ina");
    assert_eq!(call.meeting_data.unwrap()["meetingCode"], "123");
    let sent = server.requests_to(&thread_url(id));
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].method, "GET");
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    assert_eq!(
        sent[0].path(),
        "/v1/threads/19%3Ameeting_live-net0531%40thread.v2"
    );

    // A thread with neither, and one the service refuses.
    let plain = "19:plain-net0531@thread.v2";
    server.json("GET", &thread_url(plain), 200, json!({"id": plain}));
    assert_eq!(chat_meeting(&client, plain).await.unwrap(), None);
    assert_eq!(thread_live_call(&client, plain).await.unwrap(), None);
    let gone = "19:gone-net0531@thread.v2";
    server.json("GET", &thread_url(gone), 500, json!({"message": "boom"}));
    let e = chat_meeting(&client, gone).await.unwrap_err();
    assert!(format!("{e:#}").contains("HTTP 500"), "{e:#}");
    assert!(thread_live_call(&client, gone).await.is_err());
}

#[tokio::test]
async fn external_access_threads_are_read_once_each() {
    let server = MockServer::start();
    let client = server.sign_in();
    let yes = "19:cfet-yes-net0531@thread.v2";
    let no = "19:cfet-no-net0531@thread.v2";
    let str_no = "19:cfet-str-net0531@thread.v2";
    server.json(
        "GET",
        &thread_url(yes),
        200,
        json!({"members": [{"id": "8:orgid:A"}], "properties": {"cfet": "TRUE"}}),
    );
    server.json(
        "GET",
        &thread_url(no),
        200,
        json!({"members": [], "properties": {"cfet": false}}),
    );
    server.json(
        "GET",
        &thread_url(str_no),
        200,
        json!({"properties": {"cfet": "false"}}),
    );
    let chats = vec![
        yes.to_string(),
        no.to_string(),
        str_no.to_string(),
        "19:x_y@unq.gbl.spaces".to_string(),
        "48:notes".to_string(),
        "19:cfet-fails-net0531@thread.v2".to_string(),
    ];
    assert_eq!(cfet_threads(&client, &chats).await, [yes]);
    // Only the group threads were read (the one with no mock failed).
    assert_eq!(server.requests().len(), 4);
    // The members read are kept (lowercase).
    assert_eq!(known_member_ids(yes), Some(vec!["8:orgid:a".to_string()]));
    // Read once a session: no more requests (the failed one is asked again).
    assert_eq!(cfet_threads(&client, &chats).await, [yes]);
    assert_eq!(server.requests().len(), 5);
}

#[tokio::test]
async fn a_chats_members_get_their_names_and_addresses() {
    let server = MockServer::start();
    let client = server.sign_in();
    mock_aad(&server, "test-mt");
    let thread = "19:members-net0531@thread.v2";
    let a = "8:orgid:53100000-0000-0000-0000-0000000000a1";
    let b_oid = "53100000-0000-0000-0000-0000000000b1";
    let b = format!("8:orgid:{b_oid}");
    let c = "8:live:.cid.531c0000c";
    let d = "8:orgid:not-a-guid";
    server.json(
        "GET",
        &thread_url(thread),
        200,
        json!({"members": [{"id": me_mri()}, {"id": a.to_uppercase()}, {"id": b}, {"id": c}, {"id": d}]}),
    );
    mock_short_profiles(
        &server,
        SHORT_PROFILE,
        vec![
            json!({"mri": me_mri(), "displayName": "Test User", "email": "me@example.test"}),
            json!({"mri": a, "displayName": "Ann Alpha", "userPrincipalName": "ann@example.test"}),
        ],
    );
    server.on("POST", TFL_PROFILES, move |req| {
        let body = req.json();
        if body.get("invitersToThreads").is_some() {
            Reply::json(200, json!({"resolvedUsers": [{"mri": "8:live:.cid.531c0000c", "displayName": "Cee",
                "emailsInfo": [{"address": "cee@example.test", "visibility": "Private"}]}]}))
        } else {
            Reply::json(200, json!({"resolvedUsers": [{"skypeId": "live:.cid.531c0000c", "displayName": "Cee Consumer", "emailsInfo": []}]}))
        }
    });
    server.json(
        "GET",
        &format!("https://graph.microsoft.com/v1.0/users/{b_oid}"),
        200,
        json!({"displayName": "Bee Beta", "userPrincipalName": "bee@example.test"}),
    );
    let got = chat_members(&client, thread).await.unwrap();
    let rows: Vec<(String, String, String, bool, bool)> = got
        .iter()
        .map(|m| {
            (
                m.mri.clone(),
                m.name.clone(),
                m.mail.clone(),
                m.me,
                m.mail_private,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                me_mri(),
                "Test User".to_string(),
                "me@example.test".to_string(),
                true,
                false
            ),
            (
                a.to_string(),
                "Ann Alpha".to_string(),
                "ann@example.test".to_string(),
                false,
                false
            ),
            (
                b.clone(),
                "Bee Beta".to_string(),
                "bee@example.test".to_string(),
                false,
                false
            ),
            (
                c.to_string(),
                "Cee Consumer".to_string(),
                "cee@example.test".to_string(),
                false,
                true
            ),
        ]
    );
    // One short profile request for the work members, with the middle
    // tier's token; the consumer asked of fetchTflProfiles, twice (list,
    // then as the chat's inviter).
    let short = server.requests_to(SHORT_PROFILE);
    assert_eq!(short.len(), 1);
    let asked: Vec<String> = serde_json::from_slice(&short[0].body).unwrap();
    assert!(asked.contains(&a.to_string()) && !asked.contains(&c.to_string()));
    assert!(
        short[0]
            .header("authorization")
            .unwrap()
            .starts_with("Bearer ")
    );
    let tfl = server.requests_to(TFL_PROFILES);
    assert_eq!(tfl.len(), 2);
    assert_eq!(tfl[1].json()["invitersToThreads"][c], thread);
    assert_eq!(tfl[1].header("x-ms-client-caller"), Some("chatRequest"));
    let graph = server.requests_to("https://graph.microsoft.com/");
    assert_eq!(graph.len(), 1);
    assert_eq!(
        graph[0].query("$select").as_deref(),
        Some("displayName,mail,userPrincipalName")
    );
    assert_eq!(graph[0].header("authorization"), Some("Bearer test-graph"));

    // A thread that can't be read is an error.
    let e = chat_members(&client, "19:members-gone-net0531@thread.v2")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("HTTP 404"), "{e:#}");
}

#[tokio::test]
async fn a_chats_members_still_list_when_profiles_fail() {
    let server = MockServer::start();
    let client = server.sign_in();
    mock_aad(&server, "test-mt");
    let thread = "19:members-noprofile-net0531@thread.v2";
    server.json(
        "GET",
        &thread_url(thread),
        200,
        json!({"members": [{"id": me_mri()}, {"id": "8:orgid:bogus"}]}),
    );
    server.json("POST", SHORT_PROFILE, 503, json!({}));
    let got = chat_members(&client, thread).await.unwrap();
    // You are listed even with no name; nameless others are not.
    assert_eq!(got.len(), 1);
    assert!(got[0].me && got[0].name.is_empty());
}

#[tokio::test]
async fn messages_are_sent_as_teams_sends_them() {
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:send-net0531@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        super::super::path_segment(chat)
    );
    server.json("POST", &url, 201, json!({"OriginalArrivalTime": 1}));
    send_message_with_client(&client, chat, "a < b & \"c\"")
        .await
        .unwrap();
    send_html_with_client(&client, chat, "<p><b>bold</b> move</p>")
        .await
        .unwrap();
    // Nothing to send: no request.
    send_html_with_client(&client, chat, "   ").await.unwrap();
    send_typing(&client, chat).await.unwrap();
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 3);
    let plain = sent[0].json();
    assert_eq!(plain["content"], "<p>a &lt; b &amp; &quot;c&quot;</p>");
    assert_eq!(plain["messagetype"], "RichText/Html");
    assert_eq!(plain["contenttype"], "text");
    assert_eq!(plain["imdisplayname"], "Test User");
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    let html = sent[1].json();
    assert!(html["content"].as_str().unwrap().contains("bold"), "{html}");
    assert_eq!(html["messagetype"], "RichText/Html");
    let typing = sent[2].json();
    assert_eq!(typing["messagetype"], "Control/Typing");
    assert_eq!(typing["content"], "");
    assert_eq!(typing["contenttype"], "Application/Message");
    assert!(typing.get("imdisplayname").is_none(), "{typing}");

    // A refused send is an error.
    server.json("POST", &url, 403, json!({"errorCode": 403}));
    let e = send_message_with_client(&client, chat, "hi")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("HTTP 403"), "{e}");
}

/// A message of several lines goes with its line breaks (TUI Ctrl+Enter,
/// teams-cli send), escaped once, as the desktop sends it.
#[tokio::test]
async fn a_multi_line_message_keeps_its_line_breaks() {
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:send-lines1074@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        super::super::path_segment(chat)
    );
    server.json("POST", &url, 201, json!({"OriginalArrivalTime": 1}));
    send_message_with_client(&client, chat, "first line\nsecond <b>& more\nthird")
        .await
        .unwrap();
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].json()["content"],
        "<p>first line<br>second &lt;b&gt;&amp; more<br>third</p>"
    );
}

#[tokio::test]
async fn the_command_line_reads_and_sends_through_the_signed_in_profile() {
    let server = MockServer::start();
    server.sign_in();
    let chat = "19:cli-net0531@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        super::super::path_segment(chat)
    );
    server.json("POST", &url, 201, json!({}));
    server.json("GET", &url, 200, json!({"messages": [
        {"id": "2", "messagetype": "RichText/Html", "content": "<p>second</p>", "imdisplayname": "Ann",
         "from": "https://x/contacts/8:orgid:a", "originalarrivaltime": "2026-11-20T10:00:01.000Z"},
    ]}));
    send_message(chat, "from the CLI").await.unwrap();
    read_messages(chat, 10).await.unwrap();
    assert_eq!(
        server.requests_to(&url)[0].json()["content"],
        "<p>from the CLI</p>"
    );
    assert_eq!(server.requests_to(&url)[1].method, "GET");
    // An empty chat reads fine too.
    server.json("GET", &url, 200, json!({"messages": []}));
    read_messages(chat, 10).await.unwrap();
}

#[tokio::test]
async fn a_chats_messages_are_read_back_page_by_page() {
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:read-net0531@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        super::super::path_segment(chat)
    );
    let organizer = "53100000-0000-0000-0000-0000000000f1";
    super::super::messages::remember_name(&format!("8:orgid:{organizer}"), "Org Anizer");
    mock_aad(&server, "test-mt");
    server.json("POST", SHORT_PROFILE, 200, json!({"value": []}));
    let recording = format!(
        r#"<URIObject type="Video.2/CallRecording.1"><RecordingStatus status="Success" code="200"></RecordingStatus><Title>Weekly sync</Title><a href="https://x">Play</a><RecordingContent duration="00:01:05.120" contentTypes="Recording"/><MeetingOrganizerId value="8:orgid:{organizer}" /></URIObject>"#
    );
    let back = format!("{url}?view=msnp24Equivalent&syncState=older0531&startTime=1");
    let first = json!({"messages": [
        {"id": "3", "messagetype": "RichText/Html", "content": "<p>newest</p>", "imdisplayname": "Ann",
         "from": "https://x/contacts/8:orgid:a", "originalarrivaltime": "2026-11-20T10:00:03.000Z"},
        {"id": "2", "messagetype": "RichText/Media_CallRecording", "content": recording,
         "from": "https://x/contacts/8:orgid:a", "originalarrivaltime": "2026-11-20T10:00:02.000Z"},
    ], "_metadata": {"backwardLink": back}});
    let older = json!({"messages": [
        {"id": "1", "messagetype": "Text", "content": "oldest", "imdisplayname": "",
         "from": format!("https://x/contacts/{}", me_mri()), "originalarrivaltime": "2026-11-20T10:00:01.000Z"},
    ], "_metadata": {}});
    server.on("GET", &url, move |req| {
        Reply::json(
            200,
            if req.query("syncState").is_some() {
                older.clone()
            } else {
                first.clone()
            },
        )
    });
    let got = read_messages_data(&client, chat, 3).await.unwrap();
    let rows: Vec<(String, String)> = got
        .iter()
        .map(|m| (m.sender.clone(), m.content.clone()))
        .collect();
    assert_eq!(rows[0], ("Test User".to_string(), "oldest".to_string()));
    assert_eq!(
        rows[1].1,
        "Recording · Weekly sync · 1m 5s · organizer Org Anizer"
    );
    assert!(got[1].html.is_empty() && got[1].flow.is_empty());
    assert_eq!(rows[2], ("Ann".to_string(), "newest".to_string()));
    assert_eq!(got.len(), 3);
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].query("pageSize").as_deref(), Some("3"));
    assert_eq!(sent[0].query("syncState"), None);
    assert_eq!(sent[1].query("syncState").as_deref(), Some("older0531"));

    // A page that isn't JSON is an error.
    server.on("GET", &url, |_| Reply::text(200, "nope"));
    let Err(e) = read_messages_data(&client, chat, 3).await else {
        panic!("a page that isn't JSON was read");
    };
    assert!(
        format!("{e:#}").contains("Failed to parse messages response"),
        "{e:#}"
    );
}

// -- New chats ----------------------------------------------------------

#[tokio::test]
async fn a_group_chat_is_made_and_its_id_read_back() {
    let server = MockServer::start();
    let client = server.sign_in();
    let threads = format!("{CHAT_SVC}/v1/threads");
    server.sequence(
        "POST",
        &threads,
        vec![
            Reply::status(201).header("location", &format!("{threads}/19:new-net0531@thread.v2")),
            Reply::json(201, json!({"id": "19:body-net0531@thread.v2"})),
            Reply::json(201, json!({})),
        ],
    );
    let members = vec![
        me_mri(),
        "8:orgid:53100000-0000-0000-0000-0000000000a2".to_string(),
    ];
    assert_eq!(
        create_group_chat(&client, &members, " Plans ")
            .await
            .unwrap(),
        "19:new-net0531@thread.v2"
    );
    assert_eq!(
        create_group_chat(&client, &members, "").await.unwrap(),
        "19:body-net0531@thread.v2"
    );
    let e = create_group_chat(&client, &members, "").await.unwrap_err();
    assert!(e.to_string().contains("didn't say which chat"), "{e}");
    let sent = server.requests_to(&threads);
    assert_eq!(sent.len(), 3);
    let body = sent[0].json();
    assert_eq!(body["properties"]["topic"], "Plans");
    assert_eq!(body["properties"]["fixedRoster"], "false");
    assert_eq!(body["members"][1]["role"], "Admin");
    assert!(sent[1].json()["properties"].get("topic").is_none());
    // Nobody else: refused before any request.
    assert!(create_group_chat(&client, &[me_mri()], "").await.is_err());
    assert_eq!(server.requests().len(), 3);
}

#[tokio::test]
async fn chat_with_finds_or_makes_the_chat_and_refuses_anyone_else() {
    // teams-cli chat-with (TASK-0822).
    let server = MockServer::start();
    let client = server.sign_in();
    let oid = "53100000-0000-0000-0000-0000000000c4";
    let id = super::super::directory::one_on_one_chat_id(ME_OID, oid);
    let threads = format!("{CHAT_SVC}/v1/threads");
    let posts = |server: &MockServer| {
        server
            .requests_to(&threads)
            .into_iter()
            .filter(|r| r.method == "POST")
            .count()
    };
    // By mail address, before the chat exists: the directory's object id
    // (any case), and the chat is made with them.
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/users/ann%40x.test",
        200,
        json!({"id": oid.to_ascii_uppercase()}),
    );
    server.json("GET", &thread_url(&id), 404, json!({}));
    server.json("POST", &threads, 201, json!({}));
    assert_eq!(chat_with_client(&client, " ann@x.test ").await.unwrap(), id);
    assert_eq!(posts(&server), 1);
    let made = server.requests_to(&threads).pop().unwrap().json();
    assert_eq!(made["members"][1]["id"], format!("8:orgid:{oid}"));
    // Again, by MRI, once it exists: the same id, nothing made.
    server.json("GET", &thread_url(&id), 200, json!({"id": id}));
    let mri = format!("8:orgid:{}", oid.to_ascii_uppercase());
    assert_eq!(chat_with_client(&client, &mri).await.unwrap(), id);
    assert_eq!(posts(&server), 1);
    // Refused before any chat request: yourself, someone the directory
    // doesn't have, a name that's neither an address nor an MRI, and an
    // MRI without an object id.
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/users?$filter",
        200,
        json!({"value": []}),
    );
    let asked = server.requests_to(&threads).len();
    for (who, why) in [
        (me_mri(), "That's you"),
        ("nobody@x.test".to_string(), "Can't find nobody@x.test"),
        ("ann".to_string(), "Give a mail address"),
        ("8:orgid:ann".to_string(), "isn't a work account's MRI"),
    ] {
        let e = chat_with_client(&client, &who).await.unwrap_err();
        assert!(format!("{e:#}").contains(why), "{who}: {e:#}");
    }
    assert_eq!(server.requests_to(&threads).len(), asked);
}

#[tokio::test]
async fn a_one_on_one_chat_is_found_or_made() {
    let server = MockServer::start();
    let client = server.sign_in();
    let other_oid = "53100000-0000-0000-0000-0000000000c3";
    let other = format!("8:orgid:{other_oid}");
    let id = super::super::directory::one_on_one_chat_id(ME_OID, other_oid);
    let threads = format!("{CHAT_SVC}/v1/threads");
    // It exists: no new thread.
    server.json("GET", &thread_url(&id), 200, json!({"id": id}));
    assert_eq!(
        ensure_one_on_one_chat(&client, &me_mri(), &other)
            .await
            .unwrap(),
        id
    );
    assert!(
        server
            .requests_to(&threads)
            .iter()
            .all(|r| r.method == "GET")
    );
    // It doesn't: made with a fixed, unique roster and its files index.
    server.json("GET", &thread_url(&id), 404, json!({}));
    server.json("POST", &threads, 201, json!({}));
    assert_eq!(
        ensure_one_on_one_chat(&client, &me_mri(), &other)
            .await
            .unwrap(),
        id
    );
    let posts: Vec<_> = server
        .requests_to(&threads)
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert_eq!(posts.len(), 1);
    let body = posts[0].json();
    assert_eq!(body["members"][0]["id"], me_mri());
    assert_eq!(body["members"][1]["id"], other);
    assert_eq!(body["properties"]["uniquerosterthread"], "true");
    assert_eq!(body["properties"]["chatFilesIndexId"], "2");
    // A bot's chat (no files index), whose id the reply names.
    let bot_chat_id = "19:bot-net0531@thread.v2";
    server.json("GET", &thread_url(bot_chat_id), 404, json!({}));
    server.on("POST", &threads, |_| {
        Reply::status(201).header(
            "location",
            "https://amer.ng.msg.teams.microsoft.com/v1/threads/19:made-net0531@thread.v2?x=1",
        )
    });
    assert_eq!(
        ensure_unique_chat(&client, bot_chat_id, &me_mri(), "28:Echo", None)
            .await
            .unwrap(),
        "19:made-net0531@thread.v2"
    );
    let last = server.requests_to(&threads).pop().unwrap().json();
    assert!(last["properties"].get("chatFilesIndexId").is_none());
    assert_eq!(last["members"][1]["id"], "28:echo");
    // Any other error stops it.
    server.json("GET", &thread_url(&id), 500, json!({}));
    assert!(
        ensure_one_on_one_chat(&client, &me_mri(), &other)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_teams_free_chat_is_made_as_a_sticky_thread() {
    let server = MockServer::start();
    let client = server.sign_in();
    let threads = format!("{CHAT_SVC}/v1/threads");
    // Only for Teams free people.
    let e = start_external_chat(&client, &me_mri(), "8:orgid:x")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("Not a Teams free user"));
    assert!(server.requests().is_empty());
    server.json(
        "POST",
        &threads,
        201,
        json!({"id": "19:uni01_net0531@thread.v2"}),
    );
    let other = "8:live:.cid.5310c0ffee";
    assert_eq!(
        start_external_chat(&client, &me_mri(), other)
            .await
            .unwrap(),
        "19:uni01_net0531@thread.v2"
    );
    let sent = server.requests_to(&threads);
    assert_eq!(sent[0].json(), external_chat_body(&me_mri(), other));
    server.json("POST", &threads, 201, json!({"id": "19:x@unq.gbl.spaces"}));
    assert!(
        start_external_chat(&client, &me_mri(), other)
            .await
            .is_err()
    );
}

const GROUPS: &str = "https://teams.live.com/api/groups/v1/threads";
const BUDDIES: &str =
    "https://teams.live.com/api/mt/beta/contacts/buddylist/TflContacts/managebuddies";

#[tokio::test]
async fn a_personal_account_starts_chats_through_teams_free_groups() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    mock_aad(&server, "test-groups");
    let pal = "8:live:.cid.5310ba1";
    server.json(
        "POST",
        GROUPS,
        201,
        json!({"value": {"threadId": "19:uni01_pal0531@thread.v2", "membersStatus": []}}),
    );
    mock_short_profiles(
        &server,
        &format!("{PERSONAL_MT}/beta/users/fetchShortProfile"),
        vec![json!({"mri": pal, "displayName": "Pal Friend"})],
    );
    server.json("POST", BUDDIES, 200, json!({}));
    // A 1:1 chat (ensure_one_on_one_chat goes the same way): a sticky
    // thread, and the person added to your contacts.
    assert_eq!(
        ensure_one_on_one_chat(&client, PERSONAL_ME, pal)
            .await
            .unwrap(),
        "19:uni01_pal0531@thread.v2"
    );
    let made = server.requests_to(GROUPS);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].header("x-ms-client-type"), Some("cdlworker"));
    assert_eq!(made[0].header("authorization"), Some("Bearer test-groups"));
    assert_eq!(made[0].header("x-skypetoken"), Some("test-skype"));
    assert_eq!(
        made[0].json(),
        personal_chat_body(PERSONAL_ME, &[pal.to_string()], "", false).unwrap()
    );
    let buddies = server.requests_to(BUDDIES);
    assert_eq!(buddies.len(), 1);
    assert_eq!(
        buddies[0].json(),
        json!({"add": [{"mri": pal, "displayName": "Pal Friend"}]})
    );
    assert_eq!(
        buddies[0].query("migrationRequested").as_deref(),
        Some("true")
    );
    assert_eq!(
        buddies[0].header("authorization"),
        Some("Bearer test-access")
    );
    // start_external_chat too, for people only.
    assert!(
        start_external_chat(&client, PERSONAL_ME, "28:bot")
            .await
            .is_err()
    );
    assert_eq!(
        start_external_chat(&client, PERSONAL_ME, pal)
            .await
            .unwrap(),
        "19:uni01_pal0531@thread.v2"
    );
    // A group chat: you left out of the others, named, no contact added.
    let work = "8:orgid:53100000-0000-0000-0000-0000000000d4".to_string();
    assert_eq!(
        create_group_chat(
            &client,
            &[PERSONAL_ME.to_uppercase(), pal.into(), work.clone()],
            "Trip"
        )
        .await
        .unwrap(),
        "19:uni01_pal0531@thread.v2"
    );
    let group = server.requests_to(GROUPS).pop().unwrap().json();
    assert_eq!(group["properties"]["topic"], "Trip");
    assert_eq!(group["members"].as_array().unwrap().len(), 3);
    assert_eq!(server.requests_to(BUDDIES).len(), 2);

    // A contact that can't be added doesn't fail the chat.
    server.json("POST", BUDDIES, 500, json!({}));
    assert!(
        start_personal_chat(&client, &[pal.into()], "", false)
            .await
            .is_ok()
    );
    assert!(add_contact(&client, pal).await.is_err());
}

#[tokio::test]
async fn teams_free_refusing_a_chat_is_told_apart() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    mock_aad(&server, "test-groups");
    let pal = "8:live:.cid.5310ba2".to_string();
    server.json(
        "POST",
        GROUPS,
        403,
        json!({"message": "ChatService request failed"}),
    );
    let e = start_personal_chat(&client, std::slice::from_ref(&pal), "", false)
        .await
        .unwrap_err();
    assert!(is_chat_refused(&e));
    // Another failure, or an answer without a chat thread, is not a refusal.
    server.json("POST", GROUPS, 500, json!({}));
    let e = start_personal_chat(&client, std::slice::from_ref(&pal), "", false)
        .await
        .unwrap_err();
    assert!(!is_chat_refused(&e));
    server.json(
        "POST",
        GROUPS,
        200,
        json!({"value": {"threadId": "19:x@unq.gbl.spaces"}}),
    );
    let e = start_personal_chat(&client, std::slice::from_ref(&pal), "", false)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("didn't say which chat"), "{e}");
    // Nobody to chat with: no request.
    let before = server.requests_to(GROUPS).len();
    assert!(start_personal_chat(&client, &[], "", true).await.is_err());
    assert_eq!(server.requests_to(GROUPS).len(), before);
}

// -- Bots ---------------------------------------------------------------

#[tokio::test]
async fn a_bot_conversation_is_blocked_on_its_thread() {
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:botblock-net0531@unq.gbl.spaces";
    let url = format!(
        "{CHAT_SVC}/v1/threads/{}/properties?name=messagingdisabled",
        super::super::path_segment(chat)
    );
    server.json("PUT", &url, 200, json!({}));
    set_messaging_disabled(&client, chat, true).await.unwrap();
    set_messaging_disabled(&client, chat, false).await.unwrap();
    let sent = server.requests_to(&url);
    assert_eq!(sent[0].json(), json!({"messagingdisabled": "true"}));
    assert_eq!(sent[1].json(), json!({"messagingdisabled": "false"}));
    // Not a chat: refused before any request.
    assert!(
        set_messaging_disabled(&client, "48:notes", true)
            .await
            .is_err()
    );
    assert_eq!(server.requests().len(), 2);
    server.json("PUT", &url, 403, json!({}));
    let e = set_messaging_disabled(&client, chat, true)
        .await
        .unwrap_err();
    assert!(
        format!("{e:#}").starts_with("Block bot conversation"),
        "{e:#}"
    );
}

#[tokio::test]
async fn a_bots_chat_is_found_either_way_round() {
    let server = MockServer::start();
    let client = server.sign_in();
    let bot = "531b0700-0000-0000-0000-000000000001";
    let first = format!("19:{ME_OID}_{bot}@unq.gbl.spaces");
    let second = format!("19:{bot}_{ME_OID}@unq.gbl.spaces");
    server.json("GET", &thread_url(&first), 404, json!({}));
    server.json(
        "GET",
        &thread_url(&second),
        200,
        json!({"id": second, "properties": {"messagingdisabled": "true"}}),
    );
    assert_eq!(
        bot_chat(&client, &format!("28:{}", bot.to_uppercase())).await,
        Some((second.clone(), true))
    );
    // The first one, unblocked (as its thread properties say).
    server.json(
        "GET",
        &thread_url(&first),
        200,
        json!({"id": first, "threadProperties": {"messagingdisabled": "false"}}),
    );
    assert_eq!(bot_chat(&client, bot).await, Some((first.clone(), false)));
    // No such chat (a reply without an id, or not JSON).
    server.json("GET", &thread_url(&first), 200, json!({}));
    server.on("GET", &thread_url(&second), |_| Reply::text(200, "nope"));
    assert_eq!(bot_chat(&client, bot).await, None);
    // An id that can't be a bot's: no request.
    let before = server.requests().len();
    assert_eq!(bot_chat(&client, "28:").await, None);
    assert_eq!(bot_chat(&client, &"x".repeat(80)).await, None);
    assert_eq!(server.requests().len(), before);

    // TASK-0893: once the chat list was read, it says which chat exists: the
    // listed one's thread alone is read (for the block), and a bot with no
    // listed chat reads nothing.
    let listed_chat = |id: &str| ChatInfo {
        id: id.into(),
        ..Default::default()
    };
    server.json(
        "GET",
        &thread_url(&second),
        200,
        json!({"id": second, "properties": {"messagingdisabled": "true"}}),
    );
    note_listed(&client, Some(&[listed_chat(&second)]));
    let before = server.requests().len();
    assert_eq!(bot_chat(&client, bot).await, Some((second.clone(), true)));
    let sent: Vec<String> = server.requests()[before..]
        .iter()
        .map(|r| r.url.clone())
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].starts_with(&thread_url(&second)));
    let other = "531b0700-0000-0000-0000-000000000002";
    let before = server.requests().len();
    assert_eq!(bot_chat(&client, other).await, None);
    assert_eq!(server.requests().len(), before);
    // A list read that read only part of the list (an older slice failed):
    // a bot it leaves out is looked up as before (Codex on #764).
    note_listed(&client, None);
    let before = server.requests().len();
    assert_eq!(bot_chat(&client, other).await, None);
    assert_eq!(server.requests().len(), before + 2);
}

// -- Names --------------------------------------------------------------

#[tokio::test]
async fn names_come_from_profiles_then_graph_and_misses_wait() {
    let server = MockServer::start();
    let client = server.sign_in();
    mock_aad(&server, "test-mt");
    let profiled = "53100000-0000-0000-0000-0000000000e1";
    let graphed = "53100000-0000-0000-0000-0000000000e2";
    let unknown = "53100000-0000-0000-0000-0000000000e3";
    mock_short_profiles(
        &server,
        SHORT_PROFILE,
        vec![json!({"mri": format!("8:orgid:{profiled}"), "displayName": "Pro Filed"})],
    );
    server.json(
        "POST",
        "https://graph.microsoft.com/v1.0/$batch",
        200,
        json!({"responses": [
            {"id": "0", "status": 200, "body": {"displayName": "Gra Phed"}},
            {"id": "1", "status": 404, "body": {}},
        ]}),
    );
    let names = people_names(
        &client,
        &[
            format!("8:orgid:{}", profiled.to_uppercase()),
            format!("8:orgid:{graphed}"),
            format!("8:orgid:{unknown}"),
            "28:bot".into(),
        ],
    )
    .await;
    assert_eq!(names.len(), 2);
    assert_eq!(names[&format!("8:orgid:{profiled}")], "Pro Filed");
    assert_eq!(names[&format!("8:orgid:{graphed}")], "Gra Phed");
    let batch = server.requests_to("https://graph.microsoft.com/v1.0/$batch");
    assert_eq!(batch.len(), 1);
    let body = batch[0].json();
    assert_eq!(
        body["requests"][0]["url"],
        format!("/users/{graphed}?$select=displayName")
    );
    assert_eq!(body["requests"][1]["id"], "1");
    assert_eq!(body["requests"].as_array().unwrap().len(), 2);
    // Known now (and the unknown one not asked again for a while).
    let before = server.requests().len();
    assert_eq!(
        user_display_name(&client, graphed).await.as_deref(),
        Some("Gra Phed")
    );
    assert_eq!(
        user_display_name(&client, &format!("8:orgid:{profiled}"))
            .await
            .as_deref(),
        Some("Pro Filed")
    );
    assert_eq!(user_display_name(&client, unknown).await, None);
    assert_eq!(server.requests_to("https://graph.microsoft.com/").len(), 1);
    assert!(server.requests().len() >= before);
}

#[tokio::test]
async fn failed_name_lookups_are_not_repeated_at_once() {
    let server = MockServer::start();
    let client = server.sign_in();
    mock_aad(&server, "test-mt");
    let who = "8:orgid:53100000-0000-0000-0000-0000000000e9".to_string();
    // The middle tier fails twice (asked again after a moment), Graph too.
    server.json("POST", SHORT_PROFILE, 503, json!({}));
    server.json(
        "POST",
        "https://graph.microsoft.com/v1.0/$batch",
        500,
        json!({}),
    );
    let names = people_names(&client, std::slice::from_ref(&who)).await;
    assert!(names.is_empty());
    assert_eq!(server.requests_to(SHORT_PROFILE).len(), 2);
    assert_eq!(server.requests_to("https://graph.microsoft.com/").len(), 1);
    // Right after: not asked for again.
    assert!(
        people_names(&client, std::slice::from_ref(&who))
            .await
            .is_empty()
    );
    assert_eq!(server.requests_to(SHORT_PROFILE).len(), 2);
    assert_eq!(server.requests_to("https://graph.microsoft.com/").len(), 1);
}

// -- Calls --------------------------------------------------------------

fn call_log(id: &str, call: &str) -> serde_json::Value {
    json!({"id": id, "messagetype": "Text", "properties": {"call-log": json!({
        "callDirection": "incoming", "startTime": "2026-11-27T12:00:00Z", "callId": call,
        "callState": "missed", "callType": "twoParty", "userParticipantId": "leg",
        "originatorParticipant": {"id": "8:orgid:caller", "displayName": "Cal Ler"},
        "targetParticipant": {"id": me_mri()},
    }).to_string()}})
}

#[tokio::test]
async fn the_call_history_service_pages_by_continuation_and_keeps_voicemails() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    let url = "https://teams.microsoft.com/api/csa/amer/api/v1/calling/users/me/callhistory";
    let mut with_vm = call_log("11", "c1");
    let kind = with_vm["messagetype"].take();
    with_vm.as_object_mut().unwrap().remove("messagetype");
    with_vm["messageType"] = kind;
    with_vm["properties"]["voicemail"] = json!({
        "messageId": "1796325716697", "voicemailCallId": "c1",
        "voicemailInternetMessageId": "<vm@ic3>", "voicemailGroupType": "M365", "isDeleted": false,
        "startTime": "2026-12-03T19:21:02.8940012Z", "endTime": "2026-12-03T19:21:47.7140012Z"
    });
    let mut deleted_vm = call_log("10", "c2");
    deleted_vm["properties"]["voicemail"] = json!({"messageId": "2", "isDeleted": true});
    let p1 =
        json!({"messages": [with_vm], "_metadata": {"backwardSyncContinuationToken": "page-2"}});
    let p2 = json!({"messages": [deleted_vm], "_metadata": {"backwardSyncContinuationToken": ""}});
    server.on("GET", url, move |req| {
        Reply::json(
            200,
            if req.header("x-ms-continuation").is_some() {
                p2.clone()
            } else {
                p1.clone()
            },
        )
    });
    let calls = call_history_service(&client, 50).await.unwrap();
    assert_eq!(
        calls.iter().map(|c| c.call_id.as_str()).collect::<Vec<_>>(),
        ["c1", "c2"]
    );
    let vm = calls[0].voicemail.as_ref().unwrap();
    assert_eq!(vm.message_id, "1796325716697");
    assert_eq!(vm.internet_message_id, "<vm@ic3>");
    assert_eq!(vm.duration_ms, 44820);
    assert!(
        calls[1].voicemail.is_none(),
        "a deleted voicemail is left out"
    );
    let sent = server.requests_to(url);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].query("pageSize").as_deref(), Some("100"));
    assert_eq!(sent[0].header("x-ms-continuation"), None);
    assert_eq!(sent[1].header("x-ms-continuation"), Some("page-2"));
    // The limit stops the paging.
    assert_eq!(call_history_service(&client, 1).await.unwrap().len(), 1);
    assert_eq!(server.requests_to(url).len(), 3);
    server.json("GET", url, 500, json!({}));
    assert!(call_history_service(&client, 50).await.is_err());
}

#[tokio::test]
async fn the_call_history_is_read_back_page_by_page() {
    let server = MockServer::start();
    let client = server.sign_in();
    let url = format!("{CHAT_SVC}/v1/users/ME/conversations/48:calllogs/messages");
    let p2 = format!("{url}?pageSize=100&syncState=p2");
    let p1_reply = json!({"messages": [call_log("10", "c1")], "_metadata": {"backwardLink": p2}});
    let p2_reply = json!({"messages": [call_log("9", "c2")],
        "_metadata": {"backwardLink": "https://elsewhere.example/v1/users/ME/conversations/48:calllogs/messages?syncState=p3"}});
    server.on("GET", &url, move |req| {
        Reply::json(
            200,
            if req.query("syncState").is_some() {
                p2_reply.clone()
            } else {
                p1_reply.clone()
            },
        )
    });
    let calls = call_history(&client, 50).await.unwrap();
    assert_eq!(
        calls.iter().map(|c| c.call_id.as_str()).collect::<Vec<_>>(),
        ["c1", "c2"]
    );
    assert_eq!(calls[0].peer_name, "Cal Ler");
    assert_eq!(calls[0].message_id, "10");
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].query("pageSize").as_deref(), Some("100"));
    assert_eq!(sent[0].query("view").as_deref(), Some("msnp24Equivalent"));
    assert_eq!(sent[1].query("syncState").as_deref(), Some("p2"));
    // Enough read: no next page.
    assert_eq!(call_history(&client, 1).await.unwrap().len(), 1);
    assert_eq!(server.requests_to(&url).len(), 3);
    // An empty page ends it; an error is one.
    server.json(
        "GET",
        &url,
        200,
        json!({"messages": [], "_metadata": {"backwardLink": format!("{url}?syncState=more")}}),
    );
    assert!(call_history(&client, 50).await.unwrap().is_empty());
    assert_eq!(server.requests_to(&url).len(), 4);
    server.json("GET", &url, 502, json!({}));
    assert!(call_history(&client, 50).await.is_err());
}

#[tokio::test]
async fn a_call_is_removed_from_view_by_its_log() {
    let server = MockServer::start();
    let client = server.sign_in();
    let msg = format!("{CHAT_SVC}/v1/users/ME/conversations/48:calllogs/messages/1234");
    let put = format!("{msg}/properties?name=call-log");
    server.json(
        "GET",
        &msg,
        200,
        json!({"properties": {"call-log": "{\"callId\":\"c-0531\",\"callState\":\"missed\"}"}}),
    );
    server.json("PUT", &put, 200, json!({}));
    remove_call(&client, "1234").await.unwrap();
    let sent = server.requests_to(&put);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, "PUT");
    let log: serde_json::Value =
        serde_json::from_str(sent[0].json()["call-log"].as_str().unwrap()).unwrap();
    assert_eq!(
        log,
        json!({"callId": "c-0531", "callState": "missed", "isDeleted": true})
    );
    // The log as an object works too.
    server.json(
        "GET",
        &msg,
        200,
        json!({"properties": {"call-log": {"callId": "c-obj"}}}),
    );
    remove_call(&client, "1234").await.unwrap();
    let log: serde_json::Value = serde_json::from_str(
        server.requests_to(&put)[1].json()["call-log"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(log["isDeleted"], true);
    // No log, or one that isn't an object.
    server.json("GET", &msg, 200, json!({"properties": {}}));
    assert!(
        remove_call(&client, "1234")
            .await
            .unwrap_err()
            .to_string()
            .contains("No call log")
    );
    server.json("GET", &msg, 200, json!({"properties": {"call-log": "[1]"}}));
    assert!(remove_call(&client, "1234").await.is_err());
    server.json(
        "GET",
        &msg,
        200,
        json!({"properties": {"call-log": "nope"}}),
    );
    assert!(remove_call(&client, "1234").await.is_err());
    // Not a log message id: no request.
    let before = server.requests().len();
    assert!(remove_call(&client, "12a").await.is_err());
    assert!(remove_call(&client, "").await.is_err());
    assert_eq!(server.requests().len(), before);
    assert_eq!(server.requests_to(&put).len(), 2);
}

#[tokio::test]
async fn a_call_is_reported_through_the_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in();
    mock_aad(&server, "test-mt");
    let reports = format!("{MT}/beta/reports");
    server.json("POST", &reports, 200, json!({}));
    report_call(&client, "77", Some("8:orgid:bad"), "spam")
        .await
        .unwrap();
    report_call(&client, "78", None, "").await.unwrap();
    let sent = server.requests_to(&reports);
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].header("x-ms-client-caller"),
        Some("Mutation:reportCall")
    );
    assert!(
        sent[0]
            .header("authorization")
            .unwrap()
            .starts_with("Bearer ")
    );
    let body = sent[0].json();
    assert_eq!(body["reportType"], "Call");
    assert_eq!(body["reportedUsers"], json!(["8:orgid:bad"]));
    assert_eq!(body["messageId"], "77");
    assert_eq!(body["category"], "Security");
    assert_eq!(body["comment"], "spam");
    assert!(
        body["reportTimestamp"]
            .as_str()
            .unwrap()
            .parse::<jiff::Timestamp>()
            .is_ok()
    );
    assert_eq!(sent[1].json()["reportedUsers"], json!([]));
    server.json("POST", &reports, 500, json!({}));
    let e = report_call(&client, "79", None, "").await.unwrap_err();
    assert_eq!(e.to_string(), "Report call: HTTP 500");
}

// -- The chat list ------------------------------------------------------

const CSA: &str = "https://teams.microsoft.com/api/csa/api/v1/teams/users/ME/conversations";
const AGG: &str = "https://chatsvcagg.teams.microsoft.com/api/v2/users/ME/conversations";
const SVC_LIST: &str =
    "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations?view=mychats&pageSize=";
const OLDER1: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations?view=mychats&syncState=net0531a";
const OLDER2: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations?view=mychats&syncState=net0531b&pageSize=5";
const OLDER_FAILS: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations?view=mychats&syncState=net0531x";

const OTHER_OID: &str = "53100000-0000-0000-0000-0000000001a1";
const BOT_OID: &str = "53100000-0000-0000-0000-0000000001b0";
const ANN: &str = "8:orgid:53100000-0000-0000-0000-0000000001a2";
const BEN: &str = "8:orgid:53100000-0000-0000-0000-0000000001a3";
const GROUP: &str = "19:group-net0531@thread.v2";
const NAMED: &str = "19:named-net0531@thread.v2";
const MEETING: &str = "19:meeting_net0531@thread.v2";
const REQUEST: &str = "19:uni01_request-net0531@thread.v2";
const OLD1: &str = "19:old1-net0531@thread.v2";
const OLD2: &str = "19:old2-net0531@thread.v2";

fn one_on_one_id() -> String {
    format!("19:{ME_OID}_{OTHER_OID}@unq.gbl.spaces")
}

fn bot_id() -> String {
    format!("19:{ME_OID}_{BOT_OID}@unq.gbl.spaces")
}

/// The first page of the chat list, with every kind of chat.
fn first_page(back: Option<&str>) -> serde_json::Value {
    let future = unix_now() + 3600;
    let live =
        json!({"status": "Active", "expiration": future, "conversationId": "call-list-0531"});
    let mut page = json!({"conversations": [
        // A one-on-one, muted, unread, its last message someone else's.
        {"id": one_on_one_id(),
         "properties": {"alerts": "false", "consumptionhorizon": "1;2;3", "isemptyconversation": "false"},
         "lastMessage": {"id": "1794000000000", "imdisplayname": "Someone Else", "content": "<p>Hello &amp; welcome to a message that goes on and on for quite a bit longer than eighty characters</p>",
            "messagetype": "RichText/Html", "originalarrivaltime": "2026-11-20T10:00:00.000Z",
            "from": format!("https://x/v1/users/ME/contacts/8:orgid:{OTHER_OID}")}},
        // A group chat without a name, its last message a picture.
        {"id": GROUP, "threadProperties": {"threadType": "chat", "rosterVersion": "7", "createdat": "1700000000000"},
         "lastMessage": {"content": "<img src=\"https://x/p.png\">", "messagetype": "RichText/Html",
            "composetime": "2026-11-19T09:00:00.000Z", "imdisplayname": "Ann Alpha"}},
        // A named group chat you hid, last a forwarded message.
        {"id": NAMED, "threadProperties": {"threadType": "chat", "topic": "Project X", "version": 3, "cfet": "true"},
         "properties": {"historyHiddenTime": "1893456000000"},
         "lastMessage": {"content": "", "messagetype": "RichText/Html", "properties": {"forwardTemplateId": "t"},
            "originalarrivaltime": "2026-11-18T09:00:00.000Z"}},
        // A meeting's planning group with a call going on, joined lately.
        {"id": MEETING, "threadProperties": {"threadType": "meeting", "topic": "Weekly", "meetingChatPolicy": "x",
            "meetingChatType": "Backroom", "isCreator": true, "lastjoinat": "1900000000000",
            "awareness_conversationLiveState:9": live.to_string()}},
        // A lobby chat and a call log stream.
        {"id": "19:lobby-net0531@thread.v2", "threadProperties": {"threadSubType": "LobbyChat"}},
        {"id": "19:stream01_net0531@thread.v2", "threadProperties": {"threadType": "streamofcalllogs"}},
        // A chat request from someone on Teams free.
        {"id": REQUEST, "threadProperties": {"threadType": "chat", "productThreadType": "OneToOneChat"},
         "memberProperties": {"relationshipState": {"inQuarantine": true}},
         "properties": {"addedBy": "8:live:.cid.5310e9"},
         "lastMessage": {"from": "https://x/v1/users/ME/contacts/8:live:.cid.5310e9", "imdisplayname": "Req Uester",
            "content": "<p>hi</p>", "messagetype": "RichText/Html"}},
        // A bot's chat you blocked.
        {"id": bot_id(), "threadProperties": {"messagingdisabled": "TRUE"},
         "lastMessage": {"from": format!("https://x/v1/users/ME/contacts/28:{BOT_OID}"), "imdisplayname": "Bot Name",
            "content": "<p>beep</p>", "messagetype": "RichText/Html"}},
        {"id": "48:notes"},
        {"id": ""},
    ]});
    if let Some(back) = back {
        page["_metadata"] = json!({"backwardLink": back});
    }
    page
}

fn find<'a>(chats: &'a [ChatInfo], id: &str) -> &'a ChatInfo {
    chats
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id} not listed"))
}

pub(super) async fn chat_list_turn() -> tokio::sync::MutexGuard<'static, ()> {
    // Listing chats runs the chat sync, whose state is the process's: take
    // the sync tests' turn so neither sees the other's requests or waits.
    let guard = crate::api::chat_sync::net_tests::turn().await;
    forget_older_in_run();
    guard
}

/// The chat list checks, in order: its older slices are
/// kept (for a day, for the whole process, and on disk for the next start:
/// TASK-0908) once read.
#[tokio::test]
async fn the_chat_list_as_teams_lists_it() {
    let _sync = chat_list_turn().await;
    let dir = std::env::temp_dir().join(format!(
        "ost-chat-list-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    KEPT_NAMES_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));

    // 1. Every endpoint fails: an error.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        server.json("GET", CSA, 500, json!({}));
        server.json("GET", AGG, 503, json!({}));
        server.json("GET", SVC_LIST, 502, json!({}));
        let e = list_chats_data(&client, 30).await.err().unwrap();
        assert!(format!("{e:#}").contains("HTTP 502"), "{e:#}");
    }

    // 2. CSA and the aggregator fail: the chat service answers; an older
    // slice that fails isn't kept.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        server.json("GET", CSA, 500, json!({}));
        server.json("GET", AGG, 503, json!({}));
        server.json(
            "GET",
            SVC_LIST,
            200,
            json!({"conversations": [{"id": "19:fallback-net0531@thread.v2", "threadProperties": {"topic": "Fallback"}}],
                   "_metadata": {"backwardLink": OLDER_FAILS}}),
        );
        server.json("GET", OLDER_FAILS, 500, json!({}));
        let chats = list_chats_data(&client, 30).await.unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].name, "Fallback");
        assert!(chats[0].named && chats[0].is_group);
        let csa = server.requests_to(CSA);
        assert_eq!(csa[0].query("pageSize").as_deref(), Some("30"));
        assert_eq!(csa[0].header("authorization"), Some("Bearer test-skype"));
        assert_eq!(
            csa[0].header("x-ms-client-version"),
            Some("1416/1.0.0.2024050301")
        );
        let agg = server.requests_to(AGG);
        assert_eq!(
            agg[0].header("authentication"),
            Some("skypetoken=test-skype")
        );
        assert_eq!(agg[0].query("view").as_deref(), Some("mychats"));
        assert_eq!(server.requests_to(SVC_LIST).len(), 1);
        let older = server.requests_to(OLDER_FAILS);
        assert_eq!(older.len(), 1);
        assert_eq!(older[0].query("pageSize").as_deref(), Some("200"));
    }

    // 3. The full list from CSA with its older slices.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        mock_aad(&server, "test-mt");
        server.json("GET", CSA, 200, first_page(Some(OLDER1)));
        server.json(
            "GET",
            OLDER1,
            200,
            json!({"conversations": [
                {"id": OLD1, "threadProperties": {"topic": "Old chat"}},
                {"id": OLD2, "threadProperties": {"topic": "Older chat"}},
                {"id": GROUP, "threadProperties": {"threadType": "chat", "rosterVersion": "7"}},
            ], "_metadata": {"backwardLink": OLDER2}}),
        );
        server.json("GET", OLDER2, 200, json!({"conversations": []}));
        // The group chats' members (the unnamed one throttled once).
        server.sequence(
            "GET",
            &thread_url(GROUP),
            vec![
                Reply::json(429, json!({})).header("retry-after", "0.01"),
                Reply::json(
                    200,
                    json!({"members": [{"id": me_mri()}, {"id": ANN}, {"id": BEN}]}),
                ),
            ],
        );
        server.json(
            "GET",
            &thread_url(NAMED),
            200,
            json!({"members": [{"id": me_mri()}, {"id": ANN}]}),
        );
        mock_short_profiles(
            &server,
            SHORT_PROFILE,
            vec![
                json!({"mri": me_mri(), "displayName": "Test User"}),
                json!({"mri": ANN, "displayName": "Ann Alpha", "givenName": "Ann", "surname": "Alpha"}),
                json!({"mri": BEN, "displayName": "Ben Beta", "givenName": "Ben", "surname": "Beta"}),
                json!({"mri": format!("8:orgid:{OTHER_OID}"), "displayName": "Other Person"}),
            ],
        );
        server.json(
            "POST",
            "https://graph.microsoft.com/v1.0/$batch",
            200,
            json!({"responses": [{"id": "0", "status": 404, "body": {}}]}),
        );
        let session = crate::auth::session();
        let chats = list_chats_data(&client, 50).await.unwrap();

        // The pages: CSA, then the older slices (one given with its own
        // page size).
        assert_eq!(server.requests_to(CSA).len(), 1);
        assert!(server.requests_to(AGG).is_empty());
        assert_eq!(
            server.requests_to(OLDER1)[0].query("pageSize").as_deref(),
            Some("200")
        );
        assert_eq!(server.requests_to(OLDER2).len(), 1);
        // Asked again after the throttle.
        assert_eq!(server.requests_to(&thread_url(GROUP)).len(), 2);
        let batch = server.requests_to("https://graph.microsoft.com/v1.0/$batch");
        assert_eq!(batch.len(), 1);
        assert_eq!(
            batch[0].json()["requests"][0]["url"],
            format!("/users/{BOT_OID}?$select=displayName")
        );

        // Not listed: the stream and the id-less conversation.
        assert!(
            chats
                .iter()
                .all(|c| !c.id.contains("stream01") && !c.id.is_empty())
        );
        // Most recent first: the meeting you joined lately.
        assert_eq!(chats[0].id, MEETING);
        let meeting = find(&chats, MEETING);
        assert_eq!(meeting.name, "Planning group: Weekly");
        assert_eq!(
            (meeting.backroom.as_str(), meeting.topic.as_str()),
            ("meeting", "Weekly")
        );
        assert_eq!(
            backroom_of(MEETING),
            Some(("meeting".to_string(), "Weekly".to_string()))
        );
        assert!(meeting.is_creator && meeting.is_group);
        // Yours by the list's isCreator, no alerts or RSVP: not muted, as
        // Teams has it (TASK-0911; Codex on #806).
        assert!(!meeting.muted);
        assert_eq!(meeting.activity_ms, 1900000000000);
        assert_eq!(
            meeting.live_call.as_ref().unwrap().call_id,
            "call-list-0531"
        );
        assert_eq!(meeting.last_message_preview, None);

        let one = find(&chats, &one_on_one_id());
        assert_eq!(one.name, "Other Person");
        assert!(!one.is_group && one.muted && one.unread && !one.empty);
        assert_eq!(one.horizon_ms, 1);
        assert_eq!(one.last_message_sender.as_deref(), Some("Someone Else"));
        assert_eq!(
            one.last_message_time.as_deref(),
            Some("2026-11-20T10:00:00.000Z")
        );
        let preview = one.last_message_preview.as_deref().unwrap();
        assert!(
            preview.starts_with("Hello & welcome")
                && preview.ends_with("...")
                && preview.len() <= 81,
            "{preview}"
        );

        let group = find(&chats, GROUP);
        assert_eq!(group.name, "Ann and Ben");
        assert!(!group.named && group.is_group && !group.alone);
        assert_eq!(group.member_title, "");
        assert!(group.member_names.contains(&"Ann Alpha".to_string()));
        assert!(group.member_names.contains(&"Ben Beta".to_string()));
        // The roster the names came from: every known name is one of them.
        assert!(group.member_count >= group.member_names.len() && group.member_count >= 2);
        assert_eq!(group.last_message_preview.as_deref(), Some("Sent an image"));
        assert!(group.last_message_system);
        assert_eq!(
            group.last_message_time.as_deref(),
            Some("2026-11-19T09:00:00.000Z")
        );
        assert_eq!(group.created_ms, 1700000000000);

        // A named chat's members aren't read at start (TASK-0868): its
        // member line comes once it's opened (below).
        let named = find(&chats, NAMED);
        assert_eq!(named.name, "Project X");
        assert!(named.named && named.hidden && named.cfet);
        assert!(server.requests_to(&thread_url(NAMED)).is_empty());
        assert_eq!(named.member_title, "");
        assert!(named.member_names.is_empty());
        assert_eq!(
            named.last_message_preview.as_deref(),
            Some("Forwarded a message")
        );

        assert!(find(&chats, "19:lobby-net0531@thread.v2").unlisted);

        let request = find(&chats, REQUEST);
        assert!(request.request && !request.is_group);
        assert_eq!(request.name, "Req Uester");
        assert_eq!(request.inviter.as_deref(), Some("8:live:.cid.5310e9"));
        assert_eq!(request.inviter_name.as_deref(), Some("Req Uester"));
        assert!(known_one_on_one_thread(REQUEST));
        assert!(!known_one_on_one_thread(GROUP));

        let bot = find(&chats, &bot_id());
        assert!(bot.bot && bot.messaging_disabled && !bot.is_group);
        assert_eq!(bot.name, "Bot Name");

        // The older slices' chats are listed too, once each.
        assert_eq!(find(&chats, OLD1).name, "Old chat");
        assert_eq!(find(&chats, OLD2).name, "Older chat");
        assert_eq!(chats.iter().filter(|c| c.id == GROUP).count(), 1);

        // Listed as Teams lists them.
        let listed = listed_chats(chats, "Test User");
        assert_eq!(listed[0].id, "48:notes");
        assert_eq!(listed[0].name, "Test User (You)");
        assert!(
            listed
                .iter()
                .all(|c| c.id != NAMED && !c.id.contains("lobby"))
        );

        // The members read for the names are kept on disk (this sign-in's).
        if crate::auth::session() == session {
            let kept: KeptNames =
                serde_json::from_slice(&std::fs::read(dir.join("chat-names.json")).unwrap())
                    .unwrap();
            assert_eq!(kept.me, me_mri());
            assert_eq!(
                kept.chats[GROUP].1,
                [me_mri(), ANN.to_string(), BEN.to_string()]
            );
            assert_eq!(kept.people[ANN].1.display, "Ann Alpha");
        }

        // The named chat opened (its members read, as chat_members does):
        // the next list read shows its member line, and keeps it on disk.
        thread_member_ids(&client, NAMED).await.unwrap();
        let chats = list_chats_data(&client, 50).await.unwrap();
        let named = find(&chats, NAMED);
        assert_eq!(named.member_title, "Ann");
        assert!(named.member_names.contains(&"Ann Alpha".to_string()));
        assert_eq!(server.requests_to(&thread_url(NAMED)).len(), 1);
        if crate::auth::session() == session {
            let kept: KeptNames =
                serde_json::from_slice(&std::fs::read(dir.join("chat-names.json")).unwrap())
                    .unwrap();
            assert_eq!(kept.chats[NAMED].1, [me_mri(), ANN.to_string()]);
        }
    }

    // 4. Read again within ten minutes: the older slices aren't, the kept
    // ones take the first page's copies, and members known for the same
    // roster aren't read again. The command line lists them the same way.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        mock_aad(&server, "test-mt");
        server.json(
            "GET",
            CSA,
            200,
            json!({"conversations": [
                {"id": OLD1, "threadProperties": {"topic": "Old chat renamed"}},
                {"id": GROUP, "threadProperties": {"threadType": "chat", "rosterVersion": "7"}},
            ], "_metadata": {"backwardLink": OLDER1}}),
        );
        mock_short_profiles(&server, SHORT_PROFILE, vec![]);
        let chats = list_chats_data(&client, 50).await.unwrap();
        assert!(server.requests_to(OLDER1).is_empty());
        assert!(server.requests_to(&thread_url(GROUP)).is_empty());
        assert_eq!(find(&chats, OLD1).name, "Old chat renamed");
        assert_eq!(find(&chats, OLD2).name, "Older chat");
        assert_eq!(find(&chats, GROUP).name, "Ann and Ben");
        assert_eq!(chats.iter().filter(|c| c.id == OLD1).count(), 1);

        list_chats(7).await.unwrap();
        assert_eq!(
            server.requests_to(CSA)[1].query("pageSize").as_deref(),
            Some("7")
        );
    }

    // 5. A personal account's list, from Teams free's chat service: a
    // chat with a work user in it is external.
    {
        let server = MockServer::start();
        let client = server.sign_in_with(personal_config());
        let afd = "https://teams.live.com/api/chatsvc/consumer";
        let list = format!("{afd}/v1/users/ME/conversations?view=mychats&pageSize=");
        let mixed = "19:personal-mixed-net0531@thread.v2";
        let wes = "8:orgid:53100000-0000-0000-0000-0000000001f1";
        let kay = "8:live:.cid.5310ca1";
        server.json(
            "GET",
            &list,
            200,
            json!({"conversations": [
                {"id": mixed, "threadProperties": {"threadType": "chat", "rosterVersion": "1"}},
            ]}),
        );
        server.json(
            "GET",
            &format!(
                "{afd}/v1/threads/{}?view=msnp24Equivalent",
                super::super::path_segment(mixed)
            ),
            200,
            json!({"members": [{"id": PERSONAL_ME}, {"id": wes}, {"id": kay}]}),
        );
        mock_short_profiles(
            &server,
            &format!("{PERSONAL_MT}/beta/users/fetchShortProfile"),
            vec![json!({"mri": kay, "displayName": "Kay"})],
        );
        mock_short_profiles(
            &server,
            &format!("{PERSONAL_MT}/beta/users/fetchFederated"),
            vec![json!({"mri": wes, "displayName": "Wes"})],
        );
        let chats = list_chats_data(&client, 20).await.unwrap();
        assert!(server.requests_to(CSA).is_empty());
        let sent = server.requests_to(&list);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].header("ms-ic3-product"), Some("tfl"));
        assert_eq!(sent[0].header("ms-ic3-additional-product"), Some("Sfl"));
        let chat = find(&chats, mixed);
        assert!(chat.external);
        assert_eq!(chat.name, "Kay and Wes");
        let federated = server.requests_to(&format!("{PERSONAL_MT}/beta/users/fetchFederated"));
        assert_eq!(federated[0].header("x-skypetoken"), Some("test-skype"));
        assert_eq!(
            federated[0].header("authorization"),
            Some("Bearer test-access")
        );
    }

    // 7. A cold start with 9 untitled and 5 named group chats (TASK-0868: a
    // first sign-in read every group chat's thread within a minute and the
    // chat service held every call for over two minutes): no named chat's
    // members are read; the untitled ones' are, in the list's order, four
    // at a time with at least TITLE_READ_GAP between. A long wait the
    // service asks for leaves the rest for a later list read.
    {
        use std::sync::{Arc, Mutex};
        let server = MockServer::start();
        let client = server.sign_in();
        mock_aad(&server, "test-mt");
        let untitled: Vec<String> = (0..9)
            .map(|i| format!("19:cold-untitled-{i}-net0868@thread.v2"))
            .collect();
        let named: Vec<String> = (0..5)
            .map(|i| format!("19:cold-named-{i}-net0868@thread.v2"))
            .collect();
        let rows: Vec<serde_json::Value> = untitled
            .iter()
            .map(|id| json!({"id": id, "threadProperties": {"threadType": "chat", "rosterVersion": "1"}}))
            .chain(named.iter().enumerate().map(|(i, id)| {
                json!({"id": id, "threadProperties": {"threadType": "chat", "topic": format!("Cold {i}"), "rosterVersion": "1"}})
            }))
            .collect();
        server.json("GET", CSA, 200, json!({ "conversations": rows }));
        let asked: Arc<Mutex<Vec<(String, std::time::Instant)>>> = Default::default();
        for id in untitled.iter().chain(&named) {
            let (asked, id2) = (asked.clone(), id.clone());
            server.on("GET", &thread_url(id), move |_| {
                asked
                    .lock()
                    .unwrap()
                    .push((id2.clone(), std::time::Instant::now()));
                Reply::json(
                    200,
                    json!({"members": [{"id": me_mri()}, {"id": ANN}, {"id": BEN}]}),
                )
            });
        }
        mock_short_profiles(
            &server,
            SHORT_PROFILE,
            vec![
                json!({"mri": ANN, "displayName": "Ann Alpha", "givenName": "Ann"}),
                json!({"mri": BEN, "displayName": "Ben Beta", "givenName": "Ben"}),
            ],
        );
        let chats = list_chats_data(&client, 50).await.unwrap();
        let asked = asked.lock().unwrap().clone();
        assert!(
            asked.iter().all(|(id, _)| untitled.contains(id)),
            "a named chat's members were read: {asked:?}"
        );
        let order: Vec<&String> = asked.iter().map(|(id, _)| id).collect();
        assert_eq!(order.len(), 9);
        for (n, chunk) in order.chunks(4).enumerate() {
            let mut want: Vec<&String> = untitled[n * 4..(n * 4 + chunk.len())].iter().collect();
            let mut got = chunk.to_vec();
            want.sort();
            got.sort();
            assert_eq!(got, want, "the list's rows in order, four at a time");
        }
        for k in [4, 8] {
            let gap = asked[k].1 - asked[k - 1].1;
            assert!(
                gap >= TITLE_READ_GAP - std::time::Duration::from_millis(20),
                "{gap:?}"
            );
        }
        assert!(!chat_names_left());
        for id in &untitled {
            assert_eq!(find(&chats, id).name, "Ann and Ben");
        }
        for (i, id) in named.iter().enumerate() {
            assert_eq!(find(&chats, id).name, format!("Cold {i}"));
        }

        // The service asks for a long wait at the fifth read: the reads
        // stop there, the rest are left for a later list read.
        let server = MockServer::start();
        let client = server.sign_in();
        mock_aad(&server, "test-mt");
        let later: Vec<String> = (0..9)
            .map(|i| format!("19:cold-later-{i}-net0868@thread.v2"))
            .collect();
        let rows: Vec<serde_json::Value> = later
            .iter()
            .map(|id| json!({"id": id, "threadProperties": {"threadType": "chat", "rosterVersion": "1"}}))
            .collect();
        server.json("GET", CSA, 200, json!({ "conversations": rows }));
        for (i, id) in later.iter().enumerate() {
            if i == 4 {
                server.on("GET", &thread_url(id), |_| {
                    Reply::json(429, json!({})).header("retry-after", "30")
                });
            } else {
                server.json(
                    "GET",
                    &thread_url(id),
                    200,
                    json!({"members": [{"id": me_mri()}, {"id": ANN}, {"id": BEN}]}),
                );
            }
        }
        mock_short_profiles(&server, SHORT_PROFILE, vec![]);
        list_chats_data(&client, 50).await.unwrap();
        // (The throttled one's chunk went out together; nothing after it.)
        for id in &later[..5] {
            assert_eq!(server.requests_to(&thread_url(id)).len(), 1, "{id}");
        }
        assert!(server.requests_to(&thread_url(&later[8])).is_empty());
        assert!(chat_names_left());
    }

    // 8. An untitled chat whose member read finds no members, or that the
    // service refuses (a chat you left), isn't read again at the next list
    // read (TASK-0880: one was read after every list read of a burst); a
    // changed roster, or the TTL passing, reads it again. A server error
    // is asked again at the next list read.
    {
        use std::sync::{Arc, Mutex};
        let server = MockServer::start();
        let client = server.sign_in();
        mock_aad(&server, "test-mt");
        let empty = "19:none-empty-net0880@thread.v2";
        let refused = "19:none-refused-net0880@thread.v2";
        let failing = "19:none-failing-net0880@thread.v2";
        let roster = Arc::new(Mutex::new("1".to_string()));
        let rows_roster = roster.clone();
        server.on("GET", CSA, move |_| {
            let empty_roster = rows_roster.lock().unwrap().clone();
            Reply::json(
                200,
                json!({"conversations": [
                    {"id": empty, "threadProperties": {"threadType": "chat", "rosterVersion": empty_roster}},
                    {"id": refused, "threadProperties": {"threadType": "chat", "rosterVersion": "1"}},
                    {"id": failing, "threadProperties": {"threadType": "chat", "rosterVersion": "1"}},
                ]}),
            )
        });
        server.json("GET", &thread_url(empty), 200, json!({"members": []}));
        server.json("GET", &thread_url(refused), 403, json!({}));
        server.json("GET", &thread_url(failing), 500, json!({}));
        mock_short_profiles(&server, SHORT_PROFILE, vec![]);
        let reads = |id: &str| server.requests_to(&thread_url(id)).len();

        list_chats_data(&client, 50).await.unwrap();
        assert_eq!((reads(empty), reads(refused)), (1, 1));
        let failed = reads(failing);
        assert!(failed >= 1);
        list_chats_data(&client, 50).await.unwrap();
        assert_eq!((reads(empty), reads(refused)), (1, 1), "read again");
        assert!(reads(failing) > failed, "a server error is asked again");

        // The empty chat's roster changes; the refused one's answer is
        // older than the TTL: both are read again, once.
        *roster.lock().unwrap() = "2".to_string();
        {
            let mut missing = TITLE_MEMBERS_MISSING.lock().unwrap();
            let (_, at) = missing
                .as_mut()
                .and_then(|m| m.get_mut(refused))
                .expect("the refused read is kept");
            *at = std::time::Instant::now()
                .checked_sub(TITLE_MISSING_TTL + std::time::Duration::from_secs(1))
                .unwrap();
        }
        list_chats_data(&client, 50).await.unwrap();
        assert_eq!((reads(empty), reads(refused)), (2, 2));
        list_chats_data(&client, 50).await.unwrap();
        assert_eq!((reads(empty), reads(refused)), (2, 2));
    }

    // 9. A start whose chat names are kept on disk (chat-names.json, loaded
    // once as the first list read does) names its untitled and named group
    // chats with no thread read and no short-profile read; only a chat
    // whose roster version changed is read again (TASK-0885: TASK-0849's
    // 2026-12-18 re-measure read all 18 untitled chats at start after a
    // refused refresh token removed the file). (A step of this test: the
    // list's process-wide state, older slices and the chat sync, is this
    // test's.)
    {
        use std::sync::{Arc, Mutex};
        let server = MockServer::start();
        let client = server.sign_in();
        mock_aad(&server, "test-mt");
        let untitled = "19:kept-untitled-net0885@thread.v2";
        let named = "19:kept-named-net0885@thread.v2";
        let cat = "8:orgid:53100000-0000-0000-0000-000000088501";
        let dan = "8:orgid:53100000-0000-0000-0000-000000088502";
        let person = |mri: &str, given: &str| ChatPerson {
            mri: mri.into(),
            display: format!("{given} Kept"),
            given: given.into(),
            surname: "Kept".into(),
        };
        let members = vec![me_mri(), cat.to_string(), dan.to_string()];
        let kept = KeptNames {
            me: me_mri().to_ascii_lowercase(),
            chats: [
                (untitled.to_string(), ("7".to_string(), members.clone())),
                (named.to_string(), ("7".to_string(), members.clone())),
            ]
            .into_iter()
            .collect(),
            // (Everyone in the kept chats, you too, as a list read saves them.)
            people: [
                (cat.to_string(), (unix_now(), person(cat, "Cat"))),
                (dan.to_string(), (unix_now(), person(dan, "Dan"))),
                (
                    me_mri().to_ascii_lowercase(),
                    (unix_now(), person(&me_mri(), "Test")),
                ),
            ]
            .into_iter()
            .collect(),
        };
        let path = dir.join("chat-names.json");
        std::fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();
        // (As the first list read of a start loads it.)
        load_kept_names(&path, &me_mri());

        // (Roster versions are numbers, as the chat service gives them; kept as
        // their text.)
        let untitled_roster = Arc::new(Mutex::new(7u64));
        let rows_roster = untitled_roster.clone();
        server.on("GET", CSA, move |_| {
            let r = *rows_roster.lock().unwrap();
            Reply::json(
                200,
                json!({"conversations": [
                    {"id": untitled, "threadProperties": {"threadType": "chat", "rosterVersion": r}},
                    {"id": named, "threadProperties": {"threadType": "chat", "topic": "Kept named", "rosterVersion": 7}},
                ]}),
            )
        });
        for id in [untitled, named] {
            server.json(
                "GET",
                &thread_url(id),
                200,
                json!({"members": [{"id": me_mri()}, {"id": cat}, {"id": dan}]}),
            );
        }
        mock_short_profiles(&server, SHORT_PROFILE, vec![]);

        let chats = list_chats_data(&client, 50).await.unwrap();
        assert!(server.requests_to(&thread_url(untitled)).is_empty());
        assert!(server.requests_to(&thread_url(named)).is_empty());
        assert!(server.requests_to(SHORT_PROFILE).is_empty());
        assert_eq!(find(&chats, untitled).name, "Cat and Dan");
        assert_eq!(find(&chats, named).name, "Kept named");
        assert!(
            find(&chats, named).member_title.contains("Cat"),
            "{}",
            find(&chats, named).member_title
        );

        // The untitled chat's roster changed: it alone is read again.
        *untitled_roster.lock().unwrap() = 8;
        list_chats_data(&client, 50).await.unwrap();
        assert_eq!(server.requests_to(&thread_url(untitled)).len(), 1);
        assert!(server.requests_to(&thread_url(named)).is_empty());
    }

    // 10–13. `teams-cli chats` prints the list once, so it reads the names a
    // hold left itself (TASK-1031, Codex on #902): after the hold, within
    // its bound; a longer hold isn't waited for; no hold, one read.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        let ids = hold_list(&server, "7", 12, Some(4), false);
        let (chats, left) = chats_to_print(&client, 50, std::time::Duration::from_secs(20))
            .await
            .unwrap();
        assert!(!left);
        for id in &ids {
            assert_eq!(find(&chats, id).name, "Ann and Ben");
        }
        assert_eq!(server.requests_to(CSA).len(), 2, "one more list read");
        assert!(!chat_names_left());
    }
    {
        let server = MockServer::start();
        let client = server.sign_in();
        let ids = hold_list(&server, "8", 12, Some(4), false);
        let started = std::time::Instant::now();
        let (chats, left) = chats_to_print(&client, 50, std::time::Duration::from_secs(2))
            .await
            .unwrap();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
        assert!(left, "the stderr line");
        assert_eq!(server.requests_to(CSA).len(), 1);
        assert_ne!(find(&chats, &ids[4]).name, "Ann and Ben");
    }
    {
        let server = MockServer::start();
        let client = server.sign_in();
        let ids = hold_list(&server, "9", 4, None, false);
        let (chats, left) = chats_to_print(&client, 50, std::time::Duration::from_secs(20))
            .await
            .unwrap();
        assert!(!left);
        assert_eq!(find(&chats, &ids[0]).name, "Ann and Ben");
        assert_eq!(server.requests_to(CSA).len(), 1);
        assert!(!chat_names_left());
    }
    // 13. The list read again fails: the first list comes back, names
    // left (the stderr line), no error.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        let ids = hold_list(&server, "10", 12, Some(4), true);
        let (chats, left) = chats_to_print(&client, 50, std::time::Duration::from_secs(20))
            .await
            .expect("the first list");
        assert!(left, "the stderr line");
        assert!(server.requests_to(CSA).len() >= 2, "read again");
        assert_eq!(find(&chats, &ids[0]).name, "Ann and Ben");
        assert_ne!(find(&chats, &ids[4]).name, "Ann and Ben");
        // (Cleared, not left to other tests' list reads.)
        TITLES_LEFT.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    // 14. The read after the hold keeps its pace past the budget: the
    // budget bounds the wait for the hold, not the read (16 names left, four
    // chunks with TITLE_READ_GAP between, after the wait leaves under a
    // second of it): every name read, none cut off.
    {
        let server = MockServer::start();
        let client = server.sign_in();
        let ids = hold_list(&server, "14", 20, Some(4), false);
        let budget = std::time::Duration::from_millis(5200);
        let started = std::time::Instant::now();
        let (chats, left) = chats_to_print(&client, 50, budget).await.unwrap();
        assert!(!left);
        for id in &ids {
            assert_eq!(find(&chats, id).name, "Ann and Ben");
        }
        assert!(started.elapsed() > budget, "{:?}", started.elapsed());
        assert_eq!(server.requests_to(CSA).len(), 2);
    }

    KEPT_NAMES_DIR.with(|d| *d.borrow_mut() = None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// TASK-0908: the chat list's older slices are kept on disk for the next
/// start of the same account (chat-older.json), brought up to date from the
/// first page as in a run: a warm start reads none of them. Another
/// account's, or ones kept longer than a day, are read again; a sign-out
/// deletes them.
#[tokio::test]
async fn older_slices_are_kept_for_the_next_start_of_the_same_account() {
    // (The list's process-wide state: the list tests' turn.)
    let _sync = crate::api::chat_sync::net_tests::turn().await;
    const OLDER_A: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations?view=mychats&syncState=net0908a";
    const OLDER_B: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations?view=mychats&syncState=net0908b";
    const NEW: &str = "19:new-net0908@thread.v2";
    const OLD: &str = "19:old-net0908@thread.v2";
    let dir = std::env::temp_dir().join(format!(
        "ost-chat-older-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    KEPT_NAMES_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
    let kept = dir.join("chat-older.json");
    let server = MockServer::start();
    let client = server.sign_in();
    mock_aad(&server, "test-mt");
    let first = |old: Option<serde_json::Value>| {
        let mut list =
            vec![json!({"id": NEW, "version": 10, "threadProperties": {"topic": "New chat"}})];
        list.extend(old);
        json!({"conversations": list, "_metadata": {"backwardLink": OLDER_A}})
    };
    server.json("GET", CSA, 200, first(None));
    server.json(
        "GET",
        OLDER_A,
        200,
        json!({"conversations": [{"id": OLD, "version": 5, "threadProperties": {"topic": "Old chat"}}],
               "_metadata": {"backwardLink": OLDER_B}}),
    );
    server.json("GET", OLDER_B, 200, json!({"conversations": []}));
    let named = |chats: &[ChatInfo], id: &str| {
        chats
            .iter()
            .filter(|c| c.id == id)
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
    };
    let older_reads = || server.requests_to(OLDER_A).len();

    // A start with nothing kept: the slices are read, and kept.
    super::forget_older_in_run();
    let chats = list_chats_data(&client, 30).await.unwrap();
    assert_eq!(named(&chats, OLD), ["Old chat"]);
    assert_eq!(older_reads(), 1);
    assert!(kept.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    // The next start: none is read, the old chat still listed.
    super::forget_older_in_run();
    let chats = list_chats_data(&client, 30).await.unwrap();
    assert_eq!(named(&chats, OLD), ["Old chat"]);
    assert_eq!(older_reads(), 1);

    // Renamed while OST was closed: the first page has it, with a new
    // version (TASK-0908's experiment), and the list shows it once, changed.
    super::forget_older_in_run();
    server.json(
        "GET",
        CSA,
        200,
        first(Some(
            json!({"id": OLD, "version": 6, "threadProperties": {"topic": "Old chat, renamed"}}),
        )),
    );
    let chats = list_chats_data(&client, 30).await.unwrap();
    assert_eq!(named(&chats, OLD), ["Old chat, renamed"]);
    assert_eq!(older_reads(), 1);
    // ... and the kept slices were brought up to date on disk too.
    super::forget_older_in_run();
    server.json("GET", CSA, 200, first(None));
    let chats = list_chats_data(&client, 30).await.unwrap();
    assert_eq!(named(&chats, OLD), ["Old chat, renamed"]);
    assert_eq!(older_reads(), 1);

    // Another account's kept slices aren't used: read again.
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    v["mri"] = json!("8:orgid:09080908-0908-0908-0908-090809080908");
    std::fs::write(&kept, v.to_string()).unwrap();
    super::forget_older_in_run();
    list_chats_data(&client, 30).await.unwrap();
    assert_eq!(older_reads(), 2);

    // Kept longer than a day: read again.
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    v["read_at"] = json!(v["read_at"].as_u64().unwrap() - 2 * 24 * 3600);
    std::fs::write(&kept, v.to_string()).unwrap();
    super::forget_older_in_run();
    list_chats_data(&client, 30).await.unwrap();
    assert_eq!(older_reads(), 3);

    // A sign-out deletes them (with the chat names), and this run's.
    crate::api::forget_kept_names();
    assert!(!kept.exists());
    list_chats_data(&client, 30).await.unwrap();
    assert_eq!(older_reads(), 4);

    // A sign-in that ended (its refresh token refused, nothing deleted in
    // this run) and began again after the kept files went: this run's
    // aren't used, they're read again (Codex on #814).
    crate::auth::oauth::sign_out_on_this_thread();
    std::fs::remove_file(&kept).unwrap();
    let client = server.sign_in();
    let chats = list_chats_data(&client, 30).await.unwrap();
    assert_eq!(named(&chats, OLD), ["Old chat"]);
    assert_eq!(older_reads(), 5);
    assert!(kept.exists());

    // A sign-out while a read is under way: what it reads makes its list,
    // but nothing is kept, on disk or in this run (Codex on #814).
    crate::auth::oauth::sign_out_on_this_thread();
    crate::api::forget_kept_names();
    let chats = list_chats_data(&client, 30).await.unwrap();
    assert_eq!(named(&chats, OLD), ["Old chat"]);
    assert_eq!(older_reads(), 6);
    assert!(!kept.exists());
    // (Nor would a list in the new sign-in find them.)
    let client = server.sign_in();
    list_chats_data(&client, 30).await.unwrap();
    assert_eq!(older_reads(), 7);
    assert!(kept.exists());

    super::forget_older_in_run();
    KEPT_NAMES_DIR.with(|d| *d.borrow_mut() = None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `n` untitled group chats of the signed-in user with Ann and Ben, the
/// second four refused first with a `hold` s wait (TASK-1031).
/// With `list_fails_again`, list reads after the first are answered 500.
fn hold_list(
    server: &MockServer,
    tag: &str,
    n: usize,
    hold: Option<u32>,
    list_fails_again: bool,
) -> Vec<String> {
    mock_aad(server, "test-mt");
    let ids: Vec<String> = (0..n)
        .map(|i| format!("19:hold-cli1031-{tag}-{i}@thread.v2"))
        .collect();
    let list = Reply::json(
        200,
        json!({"conversations": ids.iter().map(|id| json!({"id": id,
            "threadProperties": {"threadType": "chat", "rosterVersion": "1"}})).collect::<Vec<_>>()}),
    );
    let mut lists = vec![list];
    if list_fails_again {
        lists.push(Reply::status(500));
    }
    server.sequence("GET", CSA, lists);
    let members = json!({"members": [{"id": me_mri()}, {"id": ANN}, {"id": BEN}]});
    for (i, id) in ids.iter().enumerate() {
        match hold {
            Some(secs) if i / 4 == 1 => {
                server.sequence(
                    "GET",
                    &thread_url(id),
                    vec![
                        Reply::json(429, json!({})).header("retry-after", &secs.to_string()),
                        Reply::json(200, members.clone()),
                    ],
                );
            }
            _ => {
                server.json("GET", &thread_url(id), 200, members.clone());
            }
        }
    }
    mock_short_profiles(
        server,
        SHORT_PROFILE,
        vec![
            json!({"mri": ANN, "displayName": "Ann Alpha", "givenName": "Ann", "surname": "Alpha"}),
            json!({"mri": BEN, "displayName": "Ben Beta", "givenName": "Ben", "surname": "Beta"}),
        ],
    );
    server.json(
        "POST",
        "https://graph.microsoft.com/v1.0/$batch",
        200,
        json!({"responses": []}),
    );
    ids
}

// A quick message (ChatBackend::send_quick_message: a profile card's, the
// title bar's "/chat <person>") that the chat service throttles, or that
// can't reach it, is an error, never "sent": its answer is ok=false and the
// message is kept in the person's card (TASK-1012).
#[tokio::test]
async fn a_quick_message_throttled_or_without_a_network_is_an_error() {
    use crate::api::client::chat_gate;
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:quick-1012@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        super::super::path_segment(chat)
    );
    server.on("POST", &url, |_| {
        Reply::json(429, json!({})).header("retry-after", "3")
    });
    let e = send_message_with_client(&client, chat, "hello")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("HTTP 429"), "{e:#}");
    // While the service holds calls, the next one is refused before it goes.
    let e = send_message_with_client(&client, chat, "hello")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("throttled"), "{e:#}");
    assert_eq!(server.requests_to(&url).len(), 1);
    // (The hold ends here, not in another test given this server's port.)
    tokio::time::sleep(chat_gate::remaining(&url)).await;
    chat_gate::note(&url, 200, None);
    assert_eq!(chat_gate::remaining(&url), std::time::Duration::ZERO);

    // No network: the service can't be reached at all.
    let server = MockServer::start();
    let client = server.sign_in();
    drop(server);
    let e = send_message_with_client(&client, chat, "hello")
        .await
        .unwrap_err();
    assert!(!format!("{e:#}").contains("HTTP "), "{e:#}");
}
