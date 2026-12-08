import QtQuick

// Presence, as Fluent draws it in Teams: the presence icon (available
// check, away clock, busy, do not disturb, out of office, offline,
// unknown) at the badge size, on a white disc that shows through the
// icon's glyph, in Fluent's colours.
Item {
    id: badge
    property string presence: ""
    /// Badge size: Fluent's 6, 10, 12, 16, 20 or 28 px.
    property int total: 10
    readonly property string p: presence.toLowerCase()
    // (Presence.qml's table; "blocked": someone you blocked, Teams free's
    // red blocked badge.)
    readonly property string kind: Presence.kinds[p] || "unknown"
    readonly property color ink: kind === "available" ? theme.hc("#13A10E", "#FFFFFF") : kind === "away" ? theme.hc("#EAA300", "#FFFFFF")
        : (kind === "busy" || kind === "dnd" || kind === "blocked") ? theme.hc("#D13438", "#FFFFFF") : kind === "oof" ? theme.hc("#C239B3", "#FFFFFF") : theme.textSecondary
    visible: presence.length > 0
    width: total; height: total
    Rectangle {
        anchors.centerIn: parent
        width: badge.total; height: width; radius: width / 2
        color: theme.surface
    }
    FluentIcon {
        anchors.fill: parent
        size: badge.total
        name: "presence-" + badge.kind + "-" + (badge.total <= 10 ? 10 : badge.total <= 12 ? 12 : badge.total <= 16 ? 16 : 20)
        color: badge.ink
    }
    Accessible.name: presence
}
