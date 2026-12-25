// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Activity feed items Teams words by kind: added to a team by someone,
//! a channel shared with your team, a voicemail, a kind OST doesn't
//! know (shown by its name), and items without a read flag or with no
//! activity object.

use super::*;
use serde_json::json;

fn msg(
    id: &str,
    activity: serde_json::Value,
    isread: Option<serde_json::Value>,
) -> serde_json::Value {
    let mut props = json!({"activity": activity.to_string()});
    if let Some(r) = isread {
        props["isread"] = r;
    }
    json!({"id": id, "properties": props})
}

fn feed(items: Vec<serde_json::Value>) -> Vec<ActivityItem> {
    parse_feed(&json!({ "messages": items }).to_string())
}

fn item<'a>(items: &'a [ActivityItem], id: &str) -> &'a ActivityItem {
    items.iter().find(|i| i.id == id).unwrap()
}

#[test]
fn activity_kinds_are_worded_as_teams_words_them() {
    let at = |n: u32| format!("2026-11-0{n}T00:00:00Z");
    let items = feed(vec![
        msg(
            "added",
            json!({"activityType": "teamMembershipChange", "activitySubtype": "addedToTeam",
                   "sourceUserId": "8:orgid:ann", "sourceUserImDisplayName": "Ann",
                   "sourceThreadTopic": "Design", "activityTimestamp": at(1)}),
            Some(json!(false)),
        ),
        msg(
            "shared",
            json!({"activityType": "teamMembershipChange", "activitySubtype": "teamShareTeamOwnerNotify",
                   "sourceUserImDisplayName": "Bo", "sourceThreadType": "space",
                   "sourceThreadTopic": "Launch", "activityTimestamp": at(2)}),
            Some(json!("true")),
        ),
        msg(
            "vm",
            json!({"activityType": "call", "activitySubtype": "voicemail",
                   "sourceUserImDisplayName": "Cy", "activityTimestamp": at(3)}),
            Some(json!("False")),
        ),
        msg(
            "odd",
            json!({"activityType": "somethingNew", "activitySubtype": "variant",
                   "activityTimestamp": at(4)}),
            None,
        ),
        msg(
            "bare",
            json!({"activityType": "", "activityTimestamp": at(5)}),
            None,
        ),
        // An activity that isn't an object isn't an item.
        json!({"id": "junk", "properties": {"activity": "[1, 2]"}}),
    ]);
    assert_eq!(items.len(), 5, "{items:?}");

    let added = item(&items, "added");
    assert_eq!(added.kind, "addedToTeam");
    assert_eq!(added.title, "Ann added you to Design");
    assert!(added.unread);

    let shared = item(&items, "shared");
    assert_eq!(shared.kind, "teamShare");
    assert_eq!(shared.title, "Bo shared a channel with your team");
    assert_eq!(shared.context, "Launch");
    assert!(!shared.unread, "read (\"true\")");

    let vm = item(&items, "vm");
    assert_eq!(vm.kind, "voicemail");
    assert_eq!(vm.title, "Voicemail from Cy");
    assert!(vm.unread, "\"False\": not read yet");

    let odd = item(&items, "odd");
    assert_eq!(odd.kind, "somethingNew");
    assert_eq!(odd.title, "Someone sent you an update");
    assert!(!odd.unread, "no read flag: read");

    let bare = item(&items, "bare");
    assert_eq!(bare.kind, "activity");
    assert_eq!(bare.title, "Someone sent you an update");

    // Newest first.
    assert_eq!(items[0].id, "bare");
}
