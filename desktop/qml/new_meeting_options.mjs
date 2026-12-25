// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A new meeting's Options pane (MeetingForm.qml, TASK-1091): the values its
// dropdowns send, as the meeting's options name them (MeetingOptionsDialog's
// AutoAdmittedUsers and AutoRecordAndTranscribeMode), and what the calendar
// says when the new meeting's answer names options that weren't set.
// Node's tests: desktop/tests/new_meeting_options.test.mjs.

/// The first entry of both lists, picked until the person picks a value:
/// it names no value, and while it is picked nothing is sent, so the
/// meeting keeps whatever the organization's policy gives it. Teams'
/// own form reads the made meeting's options and shows those; this pane
/// has no meeting yet to read, so it claims no value (TASK-1091).
export const ORG_DEFAULT = "Organization default";

const LOBBY = {
    "Only organizers and co-organizers": "OrganizerOnly",
    "People who were invited": "InvitedUsers",
    "People in my org": "EveryoneInCompanyExcludingGuests",
    "People in my org and guests": "EveryoneInCompany",
    "Everyone": "Everyone",
};

/// "Who can bypass the lobby?"'s pick as AutoAdmittedUsers' value; ""
/// (nothing to send) for the organization's default.
export function lobbyValue(label) {
    return LOBBY[label] || "";
}

/// "Record and transcribe automatically"'s pick as
/// AutoRecordAndTranscribeMode's value (Teams' own Apply sends
/// AutoRecordingAndTranscription for Record and transcribe, measured
/// 2026-12-24); "" (nothing to send) for the organization's default. "Off"
/// is a pick like any other and is sent.
export function recordValue(label) {
    if (label === "On") return "AutoRecordingAndTranscription";
    if (label === "Off") return "Off";
    return "";
}

/// The options' names as the pane shows them, `tr` the translator
/// (qsTr's strings, passed in).
export function optionLabel(name, tr) {
    if (name === "AutoAdmittedUsers") return tr.lobby;
    if (name === "AutoRecordAndTranscribeMode") return tr.record;
    return name;
}

/// A schedule answer's notice: "" when every option picked was set (or none
/// was picked), else the options not set, by their pane names.
export function notSet(answer, tr) {
    const r = answer && answer.meetingOptions;
    const failed = r && Array.isArray(r.failed) ? r.failed : [];
    return failed.map(n => "\u201c" + optionLabel(n, tr) + "\u201d").join(", ");
}
