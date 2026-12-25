// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The badge on an Activity item's picture (TASK-0635): which Fluent icon,
// in which tone, for the item's activityType / activitySubtype, as Teams
// 26334 picks it (its activity processors' getIcon, then the feed item's
// icon component: regular icons, genericOrange by default, the brand tone
// for the rest). Reactions show their emoticon and app items their app's
// icon instead (ActivityView), so they aren't here. null: no badge (Teams
// draws none for a type it has no icon for).
//
// Teams draws its own two-bubbles reply picture; OST uses Fluent's
// arrow-reply, the nearest in the open icon set.

const ORANGE = "orange", BRAND = "brand";
const g = (icon, tone) => ({ icon: icon, tone: tone });

export function glyphFor(item) {
    const type = String((item && item.activity_type) || "");
    const sub = String((item && item.activity_subtype) || "");
    switch (type) {
    case "mentionInChat": case "mentionInCommunity": case "mentionInSubCommunity": case "communityMention":
        if (sub === "everyone" || sub === "community") return g("people-16", ORANGE);
        if (sub === "nearby") return g("location-ripple-16", ORANGE);
        return g("mention-16", ORANGE);
    case "call":
        if (sub === "missedCall" || sub === "missedMeetingNudge") return g("call-missed-16", ORANGE);
        if (sub === "voicemail") return g("voicemail-16", ORANGE);
        return null;
    case "priority":
        return g("alert-urgent-16", ORANGE);
    case "teamMembershipChange":
        switch (sub) {
        case "addedToTeam": case "pendingSelfJoinRequest": case "pendingOnBehalfOfJoinRequest":
        case "pendingOnBehalfOfJoinRequestMultiple": case "addedToSharedChannel":
            return g("people-add-16", BRAND);
        case "teamShareTeamOwnerNotify": return g("channel-share-16", BRAND);
        case "promotedToTeamAdmin": case "promotedToSharedChannelOwner": return g("ribbon-16", BRAND);
        case "channelOwnerUnshareTeamOwnerNotify": case "teamOwnerUnshareChannelOwnerNotify":
        case "hostOwnerUnshareChannelOwnerNotify": case "hostOwnerUnshareTeamOwnerNotify":
            return g("channel-dismiss-16", BRAND);
        }
        return null;
    case "mention":
        // (A mention of anything else falls through to Follow's icon in
        // Teams' switch, as below.)
        if (sub === "person" || sub === "tag") return g("mention-16", ORANGE);
        if (sub === "channel") return g("channel-16", ORANGE);
        if (sub === "team") return g("people-team-16", ORANGE);
        return g("channel-16", BRAND);
    case "follow":
        return sub === "channelReplyMessage" ? g("arrow-reply-16", BRAND) : g("channel-16", BRAND);
    case "reply": case "replyToReply": case "replyInChat": case "communityReply": case "communityReplyToReply":
        return g("arrow-reply-16", BRAND);
    case "joinInvite":
        return g("people-add-16", BRAND);
    case "threadActivity":
        if (sub === "messageMoveCompleted") return g("chat-cursor-16", BRAND);
        if (sub === "convertChatStarted") return g("lock-closed-16", BRAND);
        return null;
    case "dueReminder": case "dueReminderInChat":
        return g("clock-alarm-16", BRAND);
    case "calendar":
        return g("calendar-ltr-16", BRAND);
    case "thirdParty":
        return g("apps-16", BRAND);
    }
    return null;
}
