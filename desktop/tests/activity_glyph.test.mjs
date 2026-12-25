// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// An Activity item's badge icon and tone (TASK-0635).
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { glyphFor } from "../qml/activity_glyph.mjs";

const at = (activity_type, activity_subtype) => glyphFor({ activity_type, activity_subtype });

test("mentions are orange, by what was mentioned", () => {
    assert.deepEqual(at("mentionInChat", "person"), { icon: "mention-16", tone: "orange" });
    assert.deepEqual(at("mentionInChat", "everyone"), { icon: "people-16", tone: "orange" });
    assert.deepEqual(at("mentionInChat", "nearby"), { icon: "location-ripple-16", tone: "orange" });
    assert.deepEqual(at("mention", "person"), { icon: "mention-16", tone: "orange" });
    assert.deepEqual(at("mention", "tag"), { icon: "mention-16", tone: "orange" });
    assert.deepEqual(at("mention", "channel"), { icon: "channel-16", tone: "orange" });
    assert.deepEqual(at("mention", "team"), { icon: "people-team-16", tone: "orange" });
    // (Teams' switch falls through to Follow's icon.)
    assert.deepEqual(at("mention", "everyone"), { icon: "channel-16", tone: "brand" });
});

test("calls and urgent messages are orange", () => {
    assert.deepEqual(at("call", "missedCall"), { icon: "call-missed-16", tone: "orange" });
    assert.deepEqual(at("call", "missedMeetingNudge"), { icon: "call-missed-16", tone: "orange" });
    assert.deepEqual(at("call", "voicemail"), { icon: "voicemail-16", tone: "orange" });
    assert.equal(at("call", "x"), null);
    assert.deepEqual(at("priority", ""), { icon: "alert-urgent-16", tone: "orange" });
});

test("membership, follows, replies and the rest take the brand tone", () => {
    assert.deepEqual(at("teamMembershipChange", "addedToTeam"), { icon: "people-add-16", tone: "brand" });
    assert.deepEqual(at("teamMembershipChange", "addedToSharedChannel"), { icon: "people-add-16", tone: "brand" });
    assert.deepEqual(at("teamMembershipChange", "pendingSelfJoinRequest"), { icon: "people-add-16", tone: "brand" });
    assert.deepEqual(at("teamMembershipChange", "teamShareTeamOwnerNotify"), { icon: "channel-share-16", tone: "brand" });
    assert.deepEqual(at("teamMembershipChange", "promotedToTeamAdmin"), { icon: "ribbon-16", tone: "brand" });
    assert.deepEqual(at("teamMembershipChange", "promotedToSharedChannelOwner"), { icon: "ribbon-16", tone: "brand" });
    assert.deepEqual(at("teamMembershipChange", "hostOwnerUnshareTeamOwnerNotify"), { icon: "channel-dismiss-16", tone: "brand" });
    assert.deepEqual(at("follow", "channelNewMessage"), { icon: "channel-16", tone: "brand" });
    assert.deepEqual(at("follow", "channelReplyMessage"), { icon: "arrow-reply-16", tone: "brand" });
    for (const t of ["reply", "replyToReply", "replyInChat"]) assert.deepEqual(at(t, ""), { icon: "arrow-reply-16", tone: "brand" });
    assert.deepEqual(at("dueReminderInChat", ""), { icon: "clock-alarm-16", tone: "brand" });
    assert.deepEqual(at("threadActivity", "messageMoveCompleted"), { icon: "chat-cursor-16", tone: "brand" });
    assert.deepEqual(at("threadActivity", "convertChatCompleted"), null);
    assert.deepEqual(at("thirdParty", ""), { icon: "apps-16", tone: "brand" });
    assert.deepEqual(at("calendar", "x"), { icon: "calendar-ltr-16", tone: "brand" });
});

test("no badge for what Teams draws none for", () => {
    assert.equal(at("msGraph", "x"), null);
    assert.equal(at("somethingNew", ""), null);
    assert.equal(glyphFor(null), null);
});

test("every icon it names is in OST's icon set", () => {
    const names = new Set();
    for (const [t, s] of [["mentionInChat", "person"], ["mentionInChat", "everyone"], ["mentionInChat", "nearby"], ["mention", "channel"], ["mention", "team"],
        ["call", "missedCall"], ["call", "voicemail"], ["priority", ""], ["teamMembershipChange", "addedToTeam"], ["teamMembershipChange", "teamShareTeamOwnerNotify"],
        ["teamMembershipChange", "promotedToTeamAdmin"], ["teamMembershipChange", "channelOwnerUnshareTeamOwnerNotify"], ["follow", ""], ["reply", ""],
        ["threadActivity", "messageMoveCompleted"], ["threadActivity", "convertChatStarted"], ["dueReminder", ""], ["thirdParty", ""], ["calendar", ""]])
        names.add(at(t, s).icon);
    for (const n of names) assert.ok(existsSync(new URL(`../assets/icons/${n}.svg`, import.meta.url)), n);
});
