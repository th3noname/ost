// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The chat list's new-items dot (TASK-0608 #4), as Teams 26304's first-run
// rule (useSimpleCollabFreSettings, simpleCollabFreMaxDaysToShowDotAndBadge
// 7): within 7 days of firstTimeOptedInAt, until you open Customize view
// (hasUserVisitedSettings), ··· has a dot and is named "More list options.
// New items to try"; otherwise no dot and "More list options".
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 420
    height: 700

    // What ChatList reads: the theme from Main.qml's context, the backends
    // through the Backends registry.
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
    }

    Ost.ChatList {
        id: list
        anchors.fill: parent
    }

    TestCase {
        name: "ChatListNewItems"
        when: windowShown

        // ··· More list options (its tooltip names it), depth first.
        function moreButton(item) {
            if (item.tip === "More list options")
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = moreButton(item.children[i])
                if (found)
                    return found
            }
            return null
        }
        // Its 6 px round dot.
        function dot(button) {
            for (let i = 0; i < button.children.length; i++) {
                const c = button.children[i]
                if (c.width === 6 && c.height === 6 && c.radius === 3)
                    return c
            }
            return null
        }
        function collab(settings) {
            settingsBackend.settingsJson = JSON.stringify({ props: { simpleCollabUserSettings: settings } })
        }
        function daysAgo(d) {
            return new Date(Date.now() - d * 864e5).toISOString()
        }
        function cleanup() {
            settingsBackend.settingsJson = ""
        }

        function test_first_run_within_7_days_shows_the_dot_and_name() {
            const b = moreButton(list)
            verify(b, "··· More list options")
            verify(dot(b), "its new-items dot")
            collab({ firstTimeOptedInAt: daysAgo(2), hasUserVisitedSettings: false })
            verify(list.newItemsToTry)
            verify(dot(b).visible)
            compare(b.Accessible.name, "More list options. New items to try")
        }
        function test_settings_visited_hides_them() {
            const b = moreButton(list)
            collab({ firstTimeOptedInAt: daysAgo(2), hasUserVisitedSettings: true })
            verify(!list.newItemsToTry)
            verify(!dot(b).visible)
            compare(b.Accessible.name, "More list options")
        }
        function test_after_7_days_no_dot() {
            const b = moreButton(list)
            collab({ firstTimeOptedInAt: daysAgo(8), hasUserVisitedSettings: false })
            verify(!list.newItemsToTry)
            verify(!dot(b).visible)
            compare(b.Accessible.name, "More list options")
        }
        function test_never_opted_in_no_dot() {
            const b = moreButton(list)
            for (const s of [{}, { firstTimeOptedInAt: "0" }, { firstTimeOptedInAt: null }]) {
                collab(s)
                verify(!list.newItemsToTry, JSON.stringify(s))
                verify(!dot(b).visible, JSON.stringify(s))
                compare(b.Accessible.name, "More list options", JSON.stringify(s))
            }
        }
    }
}
