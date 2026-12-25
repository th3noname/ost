// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtWebEngine
import "sign_in_nav.mjs" as SignInNav

// The browser sign-in's silent renewal page (Main.qml's renewView loads it
// by its address, so Qt WebEngine is loaded only once a web page is first
// shown; TASK-0492).
WebEngineView {
    id: view
    /// OST's shared web profile (Main's webAppsProfile) and the backend.
    required property var webProfile
    required property var backend
    // The shared profile exists once everything is complete (WebApp).
    property bool ready: false
    Component.onCompleted: { profile = view.webProfile.shared(); ready = true }
    url: ready && view.backend.renewPage ? view.backend.renewPage : "about:blank"
    // As SignIn.qml: only the page itself answers the renewal; a
    // frame going to the return address is refused (sign_in_nav.mjs).
    onNavigationRequested: req => {
        if (SignInNav.navigation(req.url.toString(), req.isMainFrame,
                                 u => view.backend.signInReturnAddress(u),
                                 u => view.backend.signInNavigated(u, true)) === "reject")
            req.reject()
    }
    // Its page didn't load (offline, DNS, the renderer gone): the renewal
    // ends there, keeping the sign-in, and is tried again at the next check
    // (TASK-1123). (A navigation replaced, as the return address's refused
    // one, is ERR_ABORTED, -3: not a failure. A page that loads and never
    // answers ends at the backend's time limit.)
    onLoadingChanged: info => {
        if (info.status === WebEngineView.LoadFailedStatus && info.errorCode !== -3
                && view.backend.renewPage && info.url.toString() !== "about:blank")
            view.backend.renewPageFailed(info.errorCode)
    }
    onPermissionRequested: p => p.deny()
}
