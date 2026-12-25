// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// The in-app "meeting started" card, as Teams' call keys reach it
// (TASK-0620, CallKeys.qml): Ctrl+Shift+J runs the newest card's Join,
// Ctrl+Shift+R its Message.
QtObject {
    /// The in-app banners showing the cards (Main.qml's).
    property NotificationBanners banners: null
    /// Run the newest card's Join ("join") or Message ("chat"): true when
    /// a card took it, false with no card (or no banners).
    function take(kind: string): bool {
        return banners !== null && banners.meetingToastAction(kind)
    }
}
