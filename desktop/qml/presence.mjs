// Presence values as OST shows them: the presence service's availability
// (Available, AvailableIdle, Away, BeRightBack, Busy, BusyIdle,
// DoNotDisturb, Offline, PresenceUnknown) and activity (InACall,
// InAMeeting, Presenting, OffWork…), in any case. Presence.qml is the one
// place QML maps them (its labels are translated there); Rust's twin is
// teams_cli::api::presence::Kind. `node --test desktop/tests/`.

const table = entries => Object.freeze(Object.assign(Object.create(null), entries));

/// The badge kind by the value in lower case (PresenceBadge's icon, the
/// tray's, the status menu's): available, away, busy, dnd (do not
/// disturb), oof (out of office), offline, blocked (someone you blocked on
/// Teams free); any other value is "unknown".
export const KINDS = table({
    available: "available", availableidle: "available",
    away: "away", berightback: "away",
    busy: "busy", busyidle: "busy", inacall: "busy", inameeting: "busy", inaconferencecall: "busy",
    donotdisturb: "dnd", presenting: "dnd", focusing: "dnd", urgentinterruptionsonly: "dnd",
    outofoffice: "oof",
    offline: "offline",
    blocked: "blocked",
});

export function kind(p) {
    return KINDS[String(p || "").toLowerCase()] || "unknown";
}

/// The status a value is named by (Presence.label): idle is the status
/// itself, a call or meeting is Busy, off work or unknown is Offline.
const STATUS = table({
    available: "Available", availableidle: "Available",
    away: "Away",
    berightback: "BeRightBack",
    busy: "Busy", busyidle: "Busy", inacall: "Busy", inameeting: "Busy",
    donotdisturb: "DoNotDisturb",
    offline: "Offline", offwork: "Offline", presenceunknown: "Offline",
});

/// "Available", "Away", "BeRightBack", "Busy", "DoNotDisturb", "Offline",
/// or "" for a value with no status of its own (Presenting, OutOfOffice…).
export function status(p) {
    return STATUS[String(p || "").toLowerCase()] || "";
}

/// The call activities Teams names on their own (Cast's room list):
/// InACall, InAConferenceCall, InAMeeting, Presenting; "" for others.
const ACTIVITIES = table({
    inacall: "InACall", inaconferencecall: "InAConferenceCall", inameeting: "InAMeeting", presenting: "Presenting",
});

export function activity(a) {
    return ACTIVITIES[String(a || "").toLowerCase()] || "";
}
