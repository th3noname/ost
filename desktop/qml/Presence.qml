pragma Singleton
import QtQuick
import "presence.mjs" as P

// Presence as every view shows it: the one place QML turns a presence
// value (availability or activity, any case) into a badge kind or a label
// (presence.mjs holds the tables). Rust's twin is
// teams_cli::api::presence::Kind (the tray's menu, the TUI).
QtObject {
    /// Badge kinds by the value in lower case (a lookup, for delegates):
    /// `Presence.kinds[p.toLowerCase()] || "unknown"`.
    readonly property var kinds: P.KINDS
    /// available, away, busy, dnd, oof, offline, blocked or unknown.
    function kind(p) { return P.kind(p) }

    /// Your settable statuses, as Teams' status menu lists and names them
    /// (the account flyout; the tray's is desktop/src/tray.rs).
    readonly property var statuses: [
        { key: "Available", label: qsTr("Available") },
        { key: "Busy", label: qsTr("Busy") },
        { key: "DoNotDisturb", label: qsTr("Do not disturb") },
        { key: "BeRightBack", label: qsTr("Be right back") },
        { key: "Away", label: qsTr("Appear away") },
        { key: "Offline", label: qsTr("Appear offline") },
    ]

    /// The status as Teams names it on cards, lists and the tray
    /// ("Available", "Be right back", "Offline"…), or "" for a value with
    /// no status of its own (Presenting, OutOfOffice: the caller decides).
    function label(p) {
        switch (P.status(p)) {
        case "Available": return qsTr("Available")
        case "Away": return qsTr("Away")
        case "BeRightBack": return qsTr("Be right back")
        case "Busy": return qsTr("Busy")
        case "DoNotDisturb": return qsTr("Do not disturb")
        case "Offline": return qsTr("Offline")
        }
        return ""
    }

    /// A call activity as Teams names it ("In a call", "In a conference
    /// call", "In a meeting", "Presenting"), or "".
    function activityLabel(a) {
        switch (P.activity(a)) {
        case "InACall": return qsTr("In a call")
        case "InAConferenceCall": return qsTr("In a conference call")
        case "InAMeeting": return qsTr("In a meeting")
        case "Presenting": return qsTr("Presenting")
        }
        return ""
    }
}
