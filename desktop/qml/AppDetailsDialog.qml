pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' app details dialog (app-details-northstar-dialog), measured on
// winpc 2026-11-09 for Help (scratchpad ab/*-dump.txt; spec
// docs/spec/app-details.md):
// - 899 x 564, radius 8. A 60 px footer ("By using {app}, you agree to the
//   privacy policy, terms of use, and permissions.") is fixed under the
//   scrolling page.
// - The page: the app's tile (64), name (20/28.57 semibold) and developer;
//   "Add" and share for an app you haven't added; a stats row (rating,
//   installs in the last month, Works in, pricing); the short and long
//   descriptions; "Capabilities in Teams"; Reviews (AppSource rating,
//   histogram, the two best reviews); Permissions overview; Details;
//   More like this.
// - Scrolled past the hero, a sticky 80 px header shows the tile (40),
//   name and close, with a brand scroll-progress line under it.
// - Views: All reviews (sort, report), Permissions, and Write a review.
//   Each has a Back button and the app's name over the view's title.
//   Opening an app from More like this adds Back to the main view.
Popup {
    id: root
    // (No meeting's people: an app; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// Teams' Share form for this app (the share button).
    signal shareApp(string appId)
    /// Open the app (offered for apps you have, where the dialog was opened
    /// from the Store or a chat).
    signal openApp(string appId, string name)
    property bool offerOpen: false
    /// Opened from "Add agent" for a conversation ({id, channel}): Add puts
    /// the app there, and Back returns to that Store.
    property var addTo: null
    signal backToStore()
    /// The app was added to `addTo` (the Add's result).
    signal addedTo(var result)
    readonly property var adding: { const a = Backends.appHost.appAddedJson ? JSON.parse(Backends.appHost.appAddedJson) : null; return a && a.app === appId ? a : null }
    modal: true; focus: true
    width: Math.min(899, (parent ? parent.width : 899) - 32)
    height: Math.min(564, (parent ? parent.height : 564) - 32)
    anchors.centerIn: Overlay.overlay
    padding: 0
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.ui.surface }
    Overlay.modal: Rectangle { color: root.ui.hc("#66000000", "#80000000") }

    property string appId: ""
    /// Apps opened before this one from More like this.
    property var history: []
    /// "main", "reviews", "permissions", "write" or "report".
    property string view: "main"
    property bool languagesOpen: false
    property string sort: "recent"
    property int rating: 0

    readonly property var info: { const r = Backends.appHost.appDetailsJson ? JSON.parse(Backends.appHost.appDetailsJson) : null; return r && r.app === appId ? r : null }
    readonly property var d: info && info.details ? info.details : null
    readonly property var revs: { const r = Backends.appHost.appReviewsJson ? JSON.parse(Backends.appHost.appReviewsJson) : null; return r && r.app === appId ? r : null }
    readonly property var similar: { const r = Backends.appHost.appSimilarJson ? JSON.parse(Backends.appHost.appSimilarJson) : null; return r && r.app === appId ? (r.apps || []) : [] }
    readonly property string name: d ? d.name : ""
    /// The window's theme and appHostBackend (Main.qml's ids), named once
    /// so the request code below reads them qualified.
    readonly property Theme ui: theme
    readonly property var host: Backends.appHost
    // ---- A blocked app: Teams' Request access (TASK-0640) ----
    // Teams 26304's app details for an app your org blocks for you (its
    // code and en-us strings; docs/spec/store.md §10): an info bar, Request
    // access, and a page in the dialog for the reason (200 characters at
    // most) and Submit request. Once sent: Requested, and the bar says so;
    // a request already open when the details opened: Request in review.
    readonly property bool blocked: !!d && !!d.blocked && !d.installed
    /// This app's request state, as last answered for it ({busy} while one
    /// goes; {request: {status, …} | null, sent} or {error}). Kept here, so
    /// a late answer for another app can't replace it.
    property var request: null
    /// The request was asked for since this app's details opened.
    property bool requestLoaded: false
    // A denied (or failed) request can be made again, as in Teams.
    readonly property bool requested: root.justRequested || !!request && !!request.request && ["denied", "failed", "rejected"].indexOf(String(request.request.status || "").toLowerCase()) < 0
    readonly property bool requestBusy: !!request && !!request.busy
    /// Sent from this dialog just now (the bar reads "Request sent").
    property bool justRequested: false
    property bool requestFailed: false
    /// A request from the page is on its way.
    property bool submitting: false
    // Teams: Requested once sent from here, Request in review for one
    // already open.
    function requestLabel() { return root.justRequested ? qsTr("Requested") : root.requested ? qsTr("Request in review") : qsTr("Request access") }
    function openRequest() { if (root.requested || root.requestBusy) return; requestReason.text = ""; root.requestFailed = false; root.view = "request"; requestReason.forceActiveFocus() }
    function submitRequest() {
        if (root.requestBusy) return
        root.requestFailed = false
        root.submitting = true
        root.host.requestApp(root.appId, requestReason.text.trim())
    }
    Connections {
        target: root.host
        function onAppRequestJsonChanged() {
            let r = null
            try { r = JSON.parse(root.host.appRequestJson) } catch (e) { return }
            if (!r || r.app !== root.appId) return
            root.request = r
            if (r.busy || !root.submitting) return
            root.submitting = false
            if (r.error || !r.sent) { root.requestFailed = true; return }
            root.justRequested = true
            if (root.view === "request") root.view = "main"
        }
        function onAppDetailsJsonChanged() { if (root.blocked && !root.requestLoaded) { root.requestLoaded = true; root.host.loadAppRequest(root.appId) } }
    }

    /// Back with no history returns to the Store it came from (not when
    /// opened from elsewhere, as a meeting's Apps pane).
    property bool storeBack: true
    function show(id, target) { history = []; addTo = target || null; storeBack = true; load(id); open() }
    function load(id) {
        appId = id; view = "main"; languagesOpen = false; rating = 0; justRequested = false; requestFailed = false; submitting = false; request = null; requestLoaded = false
        Backends.appHost.appDetailsLoad(id)
        Backends.appHost.appReviewsLoad(id, "highest", 2, false)
        Backends.appHost.appSimilarLoad(id)
        mainFlick.contentY = 0
    }
    function addOrOpen() {
        if (root.adding && root.adding.busy) return
        if (root.blocked) { root.openRequest(); return }
        // Teams' Add: for you, and into the conversation it was opened for.
        if (root.addTo) Backends.appHost.addApp(root.appId, root.addTo.id, root.addTo.channel)
        else if (root.d && root.d.installed) { root.openApp(root.appId, root.name); root.close() }
        else Backends.appHost.addApp(root.appId, "", false)
    }
    Connections {
        target: Backends.appHost
        function onAppAddedJsonChanged() {
            const a = root.adding
            if (!a || !a.ok) return
            if (root.addTo && a.conversation === root.addTo.id) { root.close(); root.addedTo(a) }
            else if (!root.addTo) Backends.appHost.appDetailsLoad(root.appId)
        }
    }
    function leaveToStore() { root.close(); root.backToStore() }
    function openSimilar(id) { history = history.concat([appId]); load(id) }
    function back() {
        if (view === "report") { view = "reviews"; return }
        if (view === "request") { view = "main"; return }
        if (view !== "main") {
            const from = view
            view = "main"
            if (from === "reviews") Backends.appHost.appReviewsLoad(appId, "highest", 2, false)
            return
        }
        if (history.length > 0) { const h = history.slice(); const id = h.pop(); history = h; load(id) }
    }
    function showReviews() { view = "reviews"; sort = "recent"; Backends.appHost.appReviewsLoad(appId, sort, 10, false); reviewsFlick.contentY = 0 }
    function sortReviews(s) { sort = s; Backends.appHost.appReviewsLoad(appId, s, 10, false); reviewsFlick.contentY = 0 }
    function showWrite() { view = "write"; rating = 0; reviewTitle.text = ""; reviewBody.text = ""; publicBox.checked = false }
    property var reportReview: null
    property string reportReason: "OffensiveContent"
    function showReport(r) { reportReview = r; reportReason = "OffensiveContent"; reportComment.text = ""; view = "report" }
    function stars(n) { return [qsTr("1 star"), qsTr("2 stars"), qsTr("3 stars"), qsTr("4 stars"), qsTr("5 stars")][n - 1] || qsTr("%1 stars").arg(n) }
    // Teams' "By using <app>, you agree to the privacy policy, terms of use,
    // and permissions." with the parts that are links.
    function agreement(permissionsLink) {
        // An app's own links (its manifest): as attributes, and only ones
        // OST would open (issue #34).
        const link = u => u ? Backends.core.linkHref(String(u)) : ""
        const p = link(root.d && root.d.privacy_url), t = link(root.d && root.d.terms_url)
        return qsTr("By using %1, you agree to the <1>%2</1>, <2>%3</2>, and <3>%4</3>.").arg(root.ui.esc(root.name)).arg(qsTr("privacy policy")).arg(qsTr("terms of use")).arg(qsTr("permissions"))
            .replace("<1>", p ? '<a href="' + p + '">' : "").replace("</1>", p ? "</a>" : "")
            .replace("<2>", t ? '<a href="' + t + '">' : "").replace("</2>", t ? "</a>" : "")
            .replace("<3>", permissionsLink ? '<a href="#permissions">' : "").replace("</3>", permissionsLink ? "</a>" : "")
    }
    // Test hooks.
    function viewForTest(v) { if (v === "reviews") showReviews(); else if (v === "write") showWrite(); else if (v === "request") openRequest(); else view = v }
    function requestStateForTest() { return { blocked: root.blocked, requested: root.requested, justRequested: root.justRequested, failed: root.requestFailed, view: root.view, busy: root.requestBusy } }
    function typeReasonForTest(t) { requestReason.text = t }
    function submitRequestForTest() { root.submitRequest() }
    function scrollForTest(y) { mainFlick.contentY = Math.min(y, Math.max(0, mainFlick.contentHeight - mainFlick.height)) }
    function languagesForTest() { languagesOpen = !languagesOpen }
    function sortMenuForTest() { sortMenu.open() }
    property alias sortMenuForTest_: sortMenu

    onClosed: { view = "main"; history = [] }

    // A text link in the brand link colour.
    component LinkText: Text {
        id: lt
        property string url
        signal activated()
        font.family: root.ui.font; font.pixelSize: 14
        color: root.ui.brandLink
        font.underline: ltHover.hovered
        HoverHandler { id: ltHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { if (lt.url) Backends.core.openExternal(lt.url); lt.activated() } }
        Accessible.role: Accessible.Link
        Accessible.name: text
    }
    // Teams' secondary (outline) button: 31 tall, radius 4, 14/20 semibold.
    component OutlineButton: Rectangle {
        id: ob
        property string label
        signal clicked()
        width: obText.implicitWidth + 32; height: 31.33; radius: 4
        color: obHover.hovered ? root.ui.menuHover : root.ui.surface
        border.width: 0.67; border.color: obHover.hovered ? root.ui.strokeHover : root.ui.stroke
        Text { id: obText; anchors.centerIn: parent; textFormat: Text.PlainText; text: ob.label; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(ob, root.ui.text) }
        HoverHandler { id: obHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ob.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: ob.label
    }
    component IconButton: Rectangle {
        id: ib
        property string icon
        property string tip
        property int glyph: 20
        signal clicked()
        width: 32; height: 31.33; radius: 4
        color: ibHover.hovered ? root.ui.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: ib.icon; size: ib.glyph; color: root.ui.onFill(ib, root.ui.textStrong) }
        HoverHandler { id: ibHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ib.clicked() }
        ToolTip.visible: ibHover.hovered && ib.tip.length > 0
        ToolTip.delay: 500
        ToolTip.text: ib.tip
        Accessible.role: Accessible.Button
        Accessible.name: ib.tip
    }
    // An app tile as Teams draws it: a squircle (corner-shape
    // superellipse(2), radius 50%) on #FAFAFA.
    component AppTile: Item {
        id: at
        property string src
        property color background: root.ui.surface
        Rectangle { anchors.fill: parent; color: root.ui.quoteFill }
        Image {
            anchors.fill: parent
            source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(at.src) }
            sourceSize: Qt.size(at.width * 2, at.height * 2)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            smooth: true
        }
        RoundedCorners { anchors.fill: parent; squircle: true; background: at.background }
    }
    // Five stars, filled up to `value`.
    component StarRow: Row {
        id: sr
        property int value
        property int size: 16
        spacing: 1
        Repeater {
            model: 5
            FluentIcon { required property int index; size: sr.size; name: index < sr.value ? "star-16-filled" : "star-16"; color: root.ui.brand }
        }
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("Rating %1 out of 5").arg(sr.value)
    }
    // The rating summary: big average, counts and the 5..1 histogram.
    component RatingSummary: Item {
        id: rs
        property real barWidth: 157
        width: 30 + barWidth + 2; height: 200
        readonly property var r: root.d ? root.d.rating : null
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 10
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "star-20-filled"; size: 20; color: root.ui.brand }
            Text { textFormat: Text.PlainText; text: rs.r ? rs.r.average : ""; font.family: root.ui.font; font.pixelSize: 28; font.weight: Font.DemiBold; color: root.ui.textStrong; height: 36; verticalAlignment: Text.AlignVCenter }
        }
        Text { y: 40; anchors.horizontalCenter: parent.horizontalCenter; textFormat: Text.PlainText; text: rs.r ? rs.r.count_text + " ratings" : ""; font.family: root.ui.font; font.pixelSize: 10; color: root.ui.textStrong }
        Text { y: 56; anchors.horizontalCenter: parent.horizontalCenter; textFormat: Text.PlainText; text: qsTr("%1 installs in the last month").arg(root.d ? root.d.installs_text : "0"); font.family: root.ui.font; font.pixelSize: 10; color: root.ui.textStrong }
        Repeater {
            model: 5
            Item {
                required property int index
                y: 85 + index * 20; width: rs.width; height: 12
                readonly property int n: rs.r ? rs.r.stars[index] : 0
                Text { x: 0; textFormat: Text.PlainText; text: 5 - parent.index; font.family: root.ui.font; font.pixelSize: 10; color: root.ui.textStrong; height: 12; verticalAlignment: Text.AlignVCenter }
                FluentIcon { x: 7; y: 1; size: 10; name: "star-12-filled"; color: root.ui.brand }
                Rectangle {
                    x: 28; y: 2; width: rs.barWidth; height: 8; radius: 4; color: root.ui.brandTint
                    Rectangle {
                        height: 8; radius: 4; color: root.ui.brand
                        width: rs.r && rs.r.count > 0 ? parent.width * Math.round(parent.parent.n * 100 / rs.r.count) / 100 : 0
                    }
                }
                Accessible.role: Accessible.StaticText
                Accessible.name: root.stars(5 - index) + " " + (rs.r && rs.r.count > 0 ? Math.round(n * 100 / rs.r.count) : 0) + "%"
            }
        }
    }
    // A review as Teams lists it.
    component ReviewItem: Column {
        id: ri
        property var review
        property bool reportable: false
        spacing: 0
        Text {
            width: parent.width
            textFormat: Text.PlainText
            text: ri.review.title || (root.name + " review")
            wrapMode: Text.Wrap
            font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text
            lineHeight: 20; lineHeightMode: Text.FixedHeight
        }
        Item { width: 1; height: 10 }
        Row {
            height: 16; spacing: 8
            StarRow { value: ri.review.rating }
            Rectangle { width: 1; height: 12; y: 2; color: root.ui.stroke }
            Text { textFormat: Text.PlainText; text: ri.review.author; height: 16; verticalAlignment: Text.AlignVCenter; font.family: root.ui.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.ui.textSecondary }
            Rectangle { width: 1; height: 12; y: 2; color: root.ui.stroke }
            Text { textFormat: Text.PlainText; text: ri.review.when; height: 16; verticalAlignment: Text.AlignVCenter; font.family: root.ui.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.ui.textSecondary }
        }
        Item { width: 1; height: 10 }
        Text {
            width: parent.width
            visible: text.length > 0
            textFormat: Text.PlainText
            text: ri.review.content
            wrapMode: Text.Wrap
            font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
            lineHeight: 20; lineHeightMode: Text.FixedHeight
        }
        Column {
            visible: !!ri.review.developer_reply
            width: parent.width
            topPadding: 8
            Text { text: qsTr("Developer Response"); font.family: root.ui.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.ui.textSecondary }
            Text { width: parent.width; textFormat: Text.PlainText; text: ri.review.developer_reply || ""; wrapMode: Text.Wrap; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text }
        }
        Item { width: 1; height: ri.reportable ? 10 : 0 }
        Rectangle {
            id: hcFill1
            visible: ri.reportable
            width: 103; height: 21; radius: 4
            color: rpHover.hovered ? root.ui.menuHover : "transparent"
            Row {
                x: 3; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                FluentIcon { name: "flag-16"; size: 16; color: root.ui.onFill(hcFill1, root.ui.textStrong) }
                Text { text: qsTr("Report review"); font.family: root.ui.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.ui.onFill(hcFill1, root.ui.textStrong) }
            }
            HoverHandler { id: rpHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.showReport(ri.review) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Report review")
        }
    }
    // A sub-view's header: Back, the tile, the app's name and the view.
    component ViewHeader: Rectangle {
        id: vh
        property string subtitle
        width: parent.width; height: 80
        color: root.ui.surface
        IconButton { x: 14; y: 24; icon: "chevron-left-20"; tip: qsTr("Back"); onClicked: root.back() }
        AppTile { x: 56; y: 20; width: 40; height: 40; src: root.d ? root.d.icon : "" }
        Text { x: 106; y: 21; height: 22; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.name; font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
        Text { x: 106; y: 43; textFormat: Text.PlainText; text: vh.subtitle; font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textStrong }
        IconButton { x: 811; y: 24; icon: "dismiss-20"; tip: qsTr("Close"); onClicked: root.close() }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
    }
    // "Powered by Microsoft AppSource | View Terms".
    // Teams' one sentence (app_details_reviews_powered_by), split at its
    // two links.
    component PoweredBy: Row {
        spacing: 0
        readonly property var parts: (/^([^]*)<0>([^]*)<\/0>([^]*)<1>([^]*)<\/1>([^]*)$/.exec(qsTr("Powered by <0>Microsoft AppSource</0> | <1>View Terms</1>")) || ["", "Powered by ", "Microsoft AppSource", " | ", "View Terms", ""]).slice(1)
        Text { textFormat: Text.PlainText; text: parent.parts[0]; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textStrong }
        LinkText { textFormat: Text.PlainText; text: parent.parts[1]; url: "https://appsource.microsoft.com/en-us/?exp=ubp8" }
        Text { textFormat: Text.PlainText; text: parent.parts[2]; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textStrong }
        LinkText { textFormat: Text.PlainText; text: parent.parts[3]; url: "https://learn.microsoft.com/en-us/legal/marketplace/marketplace-terms" }
        Text { visible: text !== ""; textFormat: Text.PlainText; text: parent.parts[4]; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textStrong }
    }

    contentItem: Item {
        clip: true

        // ---- The main view ----
        Item {
            id: mainView
            anchors.fill: parent
            visible: root.view === "main"

            Flickable {
                id: mainFlick
                width: parent.width; height: parent.height - 60
                contentWidth: width
                contentHeight: page.height + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                Item {
                    id: page
                    width: 899
                    height: moreLike.y + moreLike.height
                    readonly property bool canAdd: !!root.d && (!root.d.installed || root.offerOpen || !!root.addTo)
                    readonly property real heroX: root.history.length > 0 || (root.addTo && root.storeBack) ? 88 : 56

                    IconButton { visible: root.history.length > 0 || (!!root.addTo && root.storeBack); x: 56; y: 24; icon: "chevron-left-20"; tip: qsTr("Back"); onClicked: root.history.length > 0 ? root.back() : root.leaveToStore() }
                    AppTile { id: heroTile; x: page.heroX; y: root.history.length > 0 || (root.addTo && root.storeBack) ? 24 : 29; width: 64; height: 64; src: root.d ? root.d.icon : "" }
                    Text {
                        x: page.heroX + 86; y: heroTile.y + 4; height: 29
                        textFormat: Text.PlainText
                        text: root.name
                        font.family: root.ui.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ui.text
                        Accessible.role: Accessible.Heading; Accessible.name: text
                    }
                    Text { x: page.heroX + 86; y: heroTile.y + 33; textFormat: Text.PlainText; text: root.d ? root.d.developer : ""; font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textSecondary }
                    Row {
                        visible: page.canAdd
                        x: page.heroX + 86; y: heroTile.y + 74
                        spacing: 8
                        Rectangle {
                            id: hcFill2
                            height: 32; radius: 4
                            width: root.blocked ? Math.max(96, addLabel.implicitWidth + 24) : 96
                            color: root.blocked && root.requested ? root.ui.pick("#F0F0F0", "#3D3D3D", "#000000") : addHover.hovered ? root.ui.brandHover : root.ui.brandFill
                            Text { id: addLabel; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.blocked ? root.requestLabel() : root.d && root.d.installed && !root.addTo ? qsTr("Open") : qsTr("Add"); opacity: root.adding && root.adding.busy ? 0.6 : 1; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.blocked && root.requested ? root.ui.pick("#BDBDBD", "#5C5C5C", "#3FF23F") : root.ui.onFill(hcFill2, root.ui.textOnBrand) }
                            HoverHandler { id: addHover; cursorShape: root.blocked && root.requested ? Qt.ArrowCursor : Qt.PointingHandCursor }
                            TapHandler { onTapped: root.addOrOpen() }
                            Accessible.role: Accessible.Button; Accessible.name: addLabel.text
                        }
                        IconButton { width: 32; height: 32; icon: "share-20"; tip: qsTr("Share"); onClicked: root.shareApp(root.appId) }
                    }
                    IconButton { x: 811; y: 24; icon: "dismiss-20"; tip: qsTr("Close"); onClicked: root.close() }

                    // A blocked app's bar (Teams' message bar: info, or success
                    // once sent).
                    Rectangle {
                        id: requestBar
                        visible: root.blocked
                        x: 56; y: heroTile.y + 122; width: 771
                        height: Math.max(36, barText.implicitHeight + 16); radius: 4
                        readonly property bool success: root.justRequested
                        color: success ? root.ui.pick("#F1FAF1", "#052505", "#000000") : root.ui.pick("#F5F5F5", "#292929", "#000000")
                        border.width: 0.67; border.color: success ? root.ui.pick("#9FD89F", "#107C10", "#FFFFFF") : root.ui.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
                        FluentIcon { x: 12; y: 10; size: 16; name: requestBar.success ? "checkmark-circle-20-filled" : "info-20-filled"; color: requestBar.success ? root.ui.pick("#107C10", "#54B054", "#FFFFFF") : root.ui.pick("#616161", "#ADADAD", "#FFFFFF") }
                        Text {
                            id: barText
                            x: 36; y: 8; width: parent.width - 48
                            wrapMode: Text.Wrap; textFormat: Text.PlainText
                            text: root.justRequested ? qsTr("Request sent. You’ll be notified when your IT admin has approved or denied it.")
                                : root.requested ? qsTr("Your request is being reviewed. It might take some time for your IT admin to review, but you’ll be notified when it’s approved or denied.")
                                : qsTr("You don't have access to this app. Select Request access then follow your org's guidance on how to get access.")
                            font.family: root.ui.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.ui.text
                        }
                        Accessible.role: Accessible.AlertMessage; Accessible.name: barText.text
                    }
                    Rectangle { id: heroRule; x: 56; y: root.blocked ? requestBar.y + requestBar.height + 16 : page.canAdd ? 180 : 148; width: 771; height: 1; color: root.ui.quoteBorder }

                    // Stats: rating, installs, Works in, pricing.
                    Row {
                        id: stats
                        x: 40; y: heroRule.y + 13
                        readonly property var items: {
                            if (!root.d) return []
                            const out = []
                            if (root.d.rating.count > 0) out.push({ kind: "rating", value: root.d.rating.average, lines: [qsTr("%1 ratings").arg(root.d.rating.count_text)].concat(root.d.reviews_count > 1 ? [qsTr("%1 reviews").arg(root.d.reviews_count_text)] : []) })
                            out.push({ kind: "installs", value: root.d.installs_text, lines: [qsTr("Installs in the last month")] })
                            out.push({ kind: "works", value: qsTr("Works in"), lines: [root.d.works_in] })
                            out.push({ kind: "pricing", value: root.d.pricing_label, lines: [root.d.pricing_sublabel] })
                            return out
                        }
                        visible: items.length >= 3
                        Repeater {
                            model: stats.items
                            Item { id: itemDel1;
                                required property var modelData
                                required property int index
                                width: 201; height: 63
                                Rectangle { visible: parent.index > 0; x: 0; y: 20; width: 1; height: 24; color: root.ui.quoteBorder }
                                Column {
                                    x: 50; width: 100; y: 6
                                    Row {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        spacing: 4
                                        FluentIcon { visible: itemDel1.modelData.kind === "rating"; anchors.verticalCenter: parent.verticalCenter; name: "star-16"; size: 16; color: root.ui.textSecondary }
                                        Text { textFormat: Text.PlainText; text: itemDel1.modelData.value; height: 20; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.textSecondary }
                                    }
                                    Item { width: 1; height: 4 }
                                    Repeater {
                                        model: itemDel1.modelData.lines
                                        Text {
                                            required property string modelData
                                            width: 75; anchors.horizontalCenter: parent.horizontalCenter
                                            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                                            textFormat: Text.PlainText
                                            text: modelData; font.family: root.ui.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: root.ui.textSecondary
                                            lineHeight: 14; lineHeightMode: Text.FixedHeight
                                        }
                                    }
                                }
                                HoverHandler { cursorShape: itemDel1.modelData.kind === "rating" ? Qt.PointingHandCursor : Qt.ArrowCursor }
                                TapHandler { enabled: itemDel1.modelData.kind === "rating"; onTapped: mainFlick.contentY = Math.min(reviewsHead.y - 24, mainFlick.contentHeight - mainFlick.height) }
                                Accessible.role: Accessible.StaticText
                                Accessible.name: modelData.value + " " + modelData.lines.join(" ")
                            }
                        }
                    }

                    Text {
                        id: shortDesc
                        x: 56; y: heroRule.y + 100; width: 771; height: 36
                        verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: root.d ? root.d.short_description : ""
                        font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text
                        Accessible.role: Accessible.Heading; Accessible.name: text
                    }
                    Text {
                        id: longDesc
                        x: 56; y: shortDesc.y + 44; width: 771
                        wrapMode: Text.Wrap
                        textFormat: Text.RichText
                        text: root.d ? root.ui.linkCss(linkColor) + root.d.description : ""
                        font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textStrong
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        linkColor: root.ui.brandLink
                        onLinkActivated: link => Backends.core.openExternal(link)
                    }

                    // Capabilities in Teams.
                    Rectangle {
                        id: caps
                        visible: !!root.d && root.d.capabilities.length > 0
                        x: 56; y: longDesc.y + longDesc.height + 48; width: 771
                        height: visible ? 62 + 1 + capList.height + 16 : 0
                        radius: 12; color: root.ui.quoteFill
                        Text { x: 16; height: 62; verticalAlignment: Text.AlignVCenter; text: qsTr("Capabilities in Teams"); font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
                        Rectangle { x: 16; y: 62; width: parent.width - 32; height: 1; color: root.ui.divider }
                        Column {
                            id: capList
                            x: 18; y: 79; width: parent.width - 36
                            spacing: 16
                            Repeater {
                                model: root.d ? root.d.capabilities : []
                                Item { id: itemDel2;
                                    required property var modelData
                                    width: capList.width; height: 44
                                    FluentIcon { y: 2; name: itemDel2.modelData.icon; size: 20; color: root.ui.textStrong }
                                    Text { x: 32; textFormat: Text.PlainText; text: itemDel2.modelData.title; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text; height: 20 }
                                    Text { x: 32; y: 24; width: parent.width - 32; textFormat: Text.PlainText; text: itemDel2.modelData.description; font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textStrong; height: 20; elide: Text.ElideRight }
                                }
                            }
                        }
                    }

                    // Reviews (only for apps with ratings).
                    Item {
                        id: reviewsHead
                        readonly property bool shown: !!root.d && root.d.rating.count > 0
                        x: 56; y: caps.y + caps.height + 13; width: 771
                        height: shown ? Math.max(rightCol.y + rightCol.height, 302) : 0
                        visible: shown
                        Text { height: 22; text: qsTr("Reviews"); font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
                        PoweredBy { y: 42 }
                        RatingSummary { x: 32; y: 114 }
                        Column {
                            id: rightCol
                            x: 264; y: 82; width: 507
                            spacing: 20
                            readonly property var list: root.revs && root.revs.sort === "highest" ? (root.revs.reviews || []) : []
                            Repeater {
                                model: rightCol.list.slice(0, 2)
                                ReviewItem { required property var modelData; width: rightCol.width; review: modelData }
                            }
                            // Teams' empty state, until reviews come.
                            Column {
                                visible: rightCol.list.length === 0
                                width: rightCol.width
                                spacing: 4
                                Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("Be the first to write a review"); font.family: root.ui.font; font.pixelSize: 14; font.bold: true; color: root.ui.text }
                                Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("Share your experience to help others learn about this app."); font.family: root.ui.font; font.pixelSize: 12; color: root.ui.text }
                                Item { width: 1; height: 8 }
                                OutlineButton { anchors.horizontalCenter: parent.horizontalCenter; label: qsTr("Write a review"); onClicked: root.showWrite() }
                            }
                            Row {
                                visible: rightCol.list.length > 0
                                spacing: 10
                                OutlineButton { label: qsTr("Write a review"); onClicked: root.showWrite() }
                                OutlineButton { label: qsTr("See all reviews"); onClicked: root.showReviews() }
                            }
                        }
                    }

                    // Permissions overview.
                    Item {
                        id: perms
                        x: 56; y: reviewsHead.y + reviewsHead.height + (reviewsHead.shown ? 49 : 13); width: 771
                        visible: !!root.d && root.d.permissions.length > 0
                        height: visible ? 46 + permCards.height : 0
                        Text { height: 26; verticalAlignment: Text.AlignVCenter; text: qsTr("Permissions overview"); font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
                        LinkText { anchors.right: parent.right; height: 20; y: 3; text: qsTr("View detailed permissions"); color: root.ui.brand; onActivated: root.view = "permissions" }
                        Row {
                            id: permCards
                            y: 46; spacing: 20
                            Repeater {
                                model: root.d ? root.d.permissions : []
                                Rectangle { id: rectangleDel1;
                                    required property var modelData
                                    width: 376; height: Math.max(120, 80 + modelData.groups.length * 28 + 12)
                                    radius: 12; color: root.ui.quoteFill
                                    Rectangle {
                                        id: hcFill3
                                        x: 20; y: 20; width: 336; height: 27; radius: 4
                                        color: phHover.hovered ? root.ui.menuHover : "transparent"
                                        Text { x: 1; height: 24; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: rectangleDel1.modelData.title; font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.onFill(hcFill3, root.ui.text) }
                                        FluentIcon { x: 315; y: 6; name: "chevron-right-16"; size: 14; color: root.ui.onFill(hcFill3, root.ui.textStrong) }
                                        HoverHandler { id: phHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: root.view = "permissions" }
                                        Accessible.role: Accessible.Button; Accessible.name: rectangleDel1.modelData.title
                                    }
                                    Rectangle { x: 20; y: 59; width: 336; height: 1; color: root.ui.divider }
                                    Column {
                                        x: 20; y: 80; spacing: 8
                                        Repeater {
                                            model: rectangleDel1.modelData.groups
                                            Row { id: rowDel1;
                                                required property var modelData
                                                spacing: 4
                                                FluentIcon { name: rowDel1.modelData.icon === "ost" ? "" : rowDel1.modelData.icon + "-20"; visible: rowDel1.modelData.icon !== "ost"; size: 20; color: root.ui.text }
                                                Image { visible: rowDel1.modelData.icon === "ost"; source: "../assets/logo.png"; width: 20; height: 20; sourceSize: Qt.size(40, 40) }
                                                Text { textFormat: Text.PlainText; text: rowDel1.modelData.title; height: 20; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Details.
                    Item {
                        id: detailsSec
                        x: 56; y: perms.y + perms.height + 60; width: 771
                        height: langCell.y + langCell.height
                        Text { height: 22; text: qsTr("Details"); font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
                        Column {
                            y: 42; width: 244; spacing: 8
                            visible: !!root.d && !!root.d.developer && !!root.d.developer_url
                            Text { text: qsTr("Created by"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                            LinkText { textFormat: Text.PlainText; text: root.d ? root.d.developer : ""; url: root.d ? root.d.developer_url : "" }
                        }
                        Column {
                            x: 263; y: 42; width: 244; spacing: 8
                            Text { text: qsTr("Version"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                            Text { textFormat: Text.PlainText; text: root.d ? root.d.version : ""; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text }
                        }
                        Column {
                            x: 527; y: 42; width: 244; spacing: 8
                            Text { text: qsTr("Pricing"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                            Text { textFormat: Text.PlainText; text: root.d ? root.d.pricing_details : ""; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text }
                        }
                        Column {
                            id: langCell
                            y: 113; width: 244; spacing: 8
                            visible: !!root.d && root.d.languages.length > 0
                            readonly property var all: root.d ? root.d.languages : []
                            Text { text: qsTr("Languages"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                            Text {
                                width: 244; wrapMode: Text.Wrap
                                textFormat: Text.PlainText
                                text: {
                                    const a = langCell.all
                                    if (a.length <= 1) return a[0] || ""
                                    if (root.languagesOpen) return a.length === 2 ? qsTr("%1 and %2").arg(a[0]).arg(a[1]) : qsTr("%1, and %2").arg(a.slice(0, -1).join(", ")).arg(a[a.length - 1])
                                    return qsTr("%1 and").arg(root.d.language_first)
                                }
                                font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                                lineHeight: 20; lineHeightMode: Text.FixedHeight
                            }
                            Row {
                                visible: langCell.all.length > 1
                                spacing: 0
                                LinkText { textFormat: Text.PlainText; text: root.languagesOpen ? qsTr("See less") : qsTr("%1 more").arg(langCell.all.length - 1); onActivated: root.languagesOpen = !root.languagesOpen }
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: root.languagesOpen ? "chevron-up-16" : "chevron-down-16"; size: 14; color: root.ui.brandLink }
                            }
                        }
                    }

                    // More like this.
                    Item {
                        id: moreLike
                        x: 56; y: detailsSec.y + detailsSec.height + 52; width: 771
                        visible: root.similar.length > 0
                        height: visible ? 42 + Math.ceil(root.similar.length / 2) * 100 - 16 : 0
                        Text { height: 22; text: qsTr("More like this"); font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
                        Grid {
                            y: 42; columns: 2; columnSpacing: 16; rowSpacing: 16
                            Repeater {
                                model: root.similar
                                Rectangle {
                                    id: hcFill4
                                    required property var modelData
                                    width: 378; height: 84; radius: 8
                                    color: mlHover.hovered ? root.ui.menuHover : root.ui.surface
                                    border.width: 0.67; border.color: root.ui.quoteBorder
                                    AppTile { x: 16; y: 16; width: 52; height: 52; src: hcFill4.modelData.icon; background: parent.color }
                                    Text { x: 80; y: 23; width: 282; textFormat: Text.PlainText; text: hcFill4.modelData.name; elide: Text.ElideRight; font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.onFill(hcFill4, root.ui.text) }
                                    Text { x: 80; y: 45; width: 282; textFormat: Text.PlainText; text: hcFill4.modelData.short; elide: Text.ElideRight; font.family: root.ui.font; font.pixelSize: 12; color: root.ui.onFill(hcFill4, root.ui.textSecondary) }
                                    HoverHandler { id: mlHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: root.openSimilar(hcFill4.modelData.id) }
                                    Accessible.role: Accessible.Button; Accessible.name: modelData.name + ", " + modelData.short
                                }
                            }
                        }
                    }
                }
            }

            // The sticky header, once the hero has scrolled away.
            Rectangle {
                width: parent.width; height: 80
                color: root.ui.surface
                visible: mainFlick.contentY > 100
                IconButton { visible: root.history.length > 0 || (!!root.addTo && root.storeBack); x: 56; y: 24; icon: "chevron-left-20"; tip: qsTr("Back"); onClicked: root.history.length > 0 ? root.back() : root.leaveToStore() }
                AppTile { x: root.history.length > 0 || (root.addTo && root.storeBack) ? 98 : 56; y: 20; width: 40; height: 40; src: root.d ? root.d.icon : "" }
                Text { x: root.history.length > 0 || (root.addTo && root.storeBack) ? 148 : 106; y: 29; height: 22; textFormat: Text.PlainText; text: root.name; font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.text }
                Rectangle {
                    id: hcFill5
                    visible: page.canAdd
                    width: root.blocked ? Math.max(96, addLabel2.implicitWidth + 24) : 96; x: 803 - width; y: 24; height: 32; radius: 4
                    color: root.blocked && root.requested ? root.ui.pick("#F0F0F0", "#3D3D3D", "#000000") : addHover2.hovered ? root.ui.brandHover : root.ui.brandFill
                    Text { id: addLabel2; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.blocked ? root.requestLabel() : root.d && root.d.installed && !root.addTo ? qsTr("Open") : qsTr("Add"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.blocked && root.requested ? root.ui.pick("#BDBDBD", "#5C5C5C", "#3FF23F") : root.ui.onFill(hcFill5, root.ui.textOnBrand) }
                    HoverHandler { id: addHover2; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.addOrOpen() }
                }
                IconButton { x: 811; y: 24; icon: "dismiss-20"; tip: qsTr("Close"); onClicked: root.close() }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
                // Teams' scroll progress.
                Rectangle {
                    y: 77; height: 2; color: root.ui.brand
                    width: parent.width * Math.min(1, mainFlick.contentY / Math.max(1, mainFlick.contentHeight - mainFlick.height))
                }
            }

            // Footer: terms and privacy.
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width; height: 60
                color: root.ui.surface
                Rectangle { width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
                Text {
                    x: 56; y: 20; width: parent.width - 112
                    textFormat: Text.StyledText
                    linkColor: root.ui.brandLink
                    text: root.agreement(true)
                    font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                    onLinkActivated: link => {
                        if (link === "#permissions") mainFlick.contentY = Math.min(perms.y - 24, mainFlick.contentHeight - mainFlick.height)
                        else Backends.core.openExternal(link)
                    }
                    HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
            }

            // Loading and failure.
            Text {
                anchors.centerIn: parent
                visible: !root.d
                text: root.info && root.info.error ? qsTr("You can't view this app right now.") : ""
                font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textSecondary
            }
            BusyIndicator { anchors.centerIn: parent; running: !root.d && !(root.info && root.info.error); visible: running }
        }

        // ---- All reviews ----
        Item {
            id: reviewsView
            anchors.fill: parent
            visible: root.view === "reviews"
            ViewHeader { subtitle: qsTr("Reviews") }
            RatingSummary { x: 56; y: 122; barWidth: 221 }
            OutlineButton { x: 122; y: 379; label: qsTr("Write a review"); onClicked: root.showWrite() }
            Text {
                x: 325; y: 102; height: 20
                textFormat: Text.PlainText
                text: root.revs && root.revs.count !== undefined ? qsTr("%n reviews", "", root.revs.count) : ""
                font.family: root.ui.font; font.pixelSize: 14; font.bold: true; color: root.ui.text
            }
            Rectangle {
                id: sortButton
                x: 747; y: 96; width: 96; height: 31.33; radius: 4
                color: sbHover.hovered || sortMenu.opened ? root.ui.menuHover : "transparent"
                Row {
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { name: "arrow-sort-20"; size: 20; color: root.ui.onFill(sortButton, root.ui.textStrong) }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Sort"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(sortButton, root.ui.textStrong) }
                }
                HoverHandler { id: sbHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: sortMenu.open() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Sort")
                MenuPopup {
                    id: sortMenu
                    x: sortButton.width - implicitWidth; y: sortButton.height + 20
                    readonly property var keys: ["recent", "highest", "lowest"]
                    items: [
                        { label: qsTr("Most recent"), icon: "calendar-ltr-20", endCheck: root.sort === "recent" },
                        { label: qsTr("Highest rating"), icon: "star-20", endCheck: root.sort === "highest" },
                        { label: qsTr("Lowest rating"), icon: "star-20", endCheck: root.sort === "lowest" }
                    ]
                    onPicked: i => root.sortReviews(keys[i])
                }
            }
            Rectangle { x: 325; y: 133; width: 504; height: 1; color: root.ui.divider }
            Flickable {
                id: reviewsFlick
                x: 325; y: 152; width: 520; height: parent.height - 152 - 61
                contentHeight: reviewList.height + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                // Teams loads the next page as you reach the end.
                onContentYChanged: if (root.revs && root.revs.more && contentY + height > contentHeight - 200 && !pageTimer.running) { pageTimer.start(); Backends.appHost.appReviewsLoad(root.appId, root.sort, 10, true) }
                Timer { id: pageTimer; interval: 800 }
                Column {
                    id: reviewList
                    width: 504
                    spacing: 36
                    Repeater {
                        model: root.revs && root.revs.sort === root.sort ? (root.revs.reviews || []) : []
                        ReviewItem { required property var modelData; width: reviewList.width; review: modelData; reportable: modelData.author !== "You" }
                    }
                    Text {
                        visible: !!root.revs && root.revs.count === 0
                        text: qsTr("No results found"); font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textSecondary
                    }
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width; height: 61
                color: root.ui.surface
                Rectangle { width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
                PoweredBy { x: 32; y: 21 }
            }
        }

        // ---- Permissions ----
        Item {
            anchors.fill: parent
            visible: root.view === "permissions"
            ViewHeader { subtitle: qsTr("Permissions") }
            Flickable {
                y: 80; width: parent.width; height: parent.height - 80 - 60
                contentHeight: permL2.height + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                Column {
                    id: permL2
                    x: 56; y: 12; width: 771; spacing: 20
                    Repeater {
                        model: root.d ? root.d.permissions : []
                        Rectangle { id: rectangleDel2;
                            required property var modelData
                            width: 771; height: l2Groups.y + l2Groups.height + 36
                            radius: 12; color: root.ui.quoteFill
                            Text { x: 20; y: 20; height: 26; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: rectangleDel2.modelData.title; font.family: root.ui.font; font.pixelSize: 18; font.weight: Font.DemiBold; color: root.ui.text }
                            Rectangle { x: 20; y: 66; width: 731; height: 1; color: root.ui.divider }
                            Column {
                                id: l2Groups
                                x: 44; y: 95; width: 707; spacing: 20
                                Repeater {
                                    model: rectangleDel2.modelData.groups
                                    Column { id: columnDel1;
                                        required property var modelData
                                        width: 707; spacing: 4
                                        Item {
                                            width: 707; height: 24
                                            FluentIcon { visible: columnDel1.modelData.icon !== "ost"; y: 4; name: columnDel1.modelData.icon === "cursor-click" ? "cursor-click-20" : (columnDel1.modelData.icon === "ost" ? "" : columnDel1.modelData.icon + "-16"); size: 16; color: root.ui.textStrong }
                                            Image { visible: columnDel1.modelData.icon === "ost"; y: 4; source: "../assets/logo.png"; width: 16; height: 16; sourceSize: Qt.size(32, 32) }
                                            Text { x: 24; height: 24; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: columnDel1.modelData.title; font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ui.textStrong }
                                        }
                                        Repeater {
                                            model: columnDel1.modelData.items
                                            Text {
                                                required property string modelData
                                                x: 24; width: 683; wrapMode: Text.Wrap
                                                textFormat: Text.PlainText
                                                text: modelData; font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textStrong
                                                lineHeight: 24; lineHeightMode: Text.FixedHeight
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width; height: 60
                color: root.ui.surface
                Rectangle { width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
                Text {
                    x: 56; y: 20
                    textFormat: Text.StyledText; linkColor: root.ui.brandLink
                    text: root.agreement(false)
                    font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                    onLinkActivated: link => Backends.core.openExternal(link)
                }
            }
        }

        // ---- Report review (Teams' reasons, sent to AppSource) ----
        Item {
            anchors.fill: parent
            visible: root.view === "report"
            ViewHeader { subtitle: qsTr("Report review") }
            Column {
                x: 56; y: 104; width: 787
                Text { height: 22; text: qsTr("Provide a reason for reporting this review"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                Item { width: 1; height: 18 }
                Repeater {
                    model: [["OffensiveContent", qsTr("Offensive content")], ["SpamAndAdvertising", qsTr("Spam or advertising")], ["InvalidReview", qsTr("Invalid review")], ["Other", qsTr("Other")]]
                    Column { id: columnDel2;
                        required property var modelData
                        readonly property bool on: root.reportReason === modelData[0]
                        width: 787
                        Item {
                            width: 787; height: 40
                            Rectangle {
                                x: 8; y: 12; width: 16; height: 16; radius: 8
                                color: "transparent"
                                border.width: 0.67; border.color: parent.parent.on ? root.ui.brand : root.ui.textSecondary
                                Rectangle { anchors.centerIn: parent; visible: parent.parent.parent.on; width: 10; height: 10; radius: 5; color: root.ui.brand }
                            }
                            Text { x: 32; height: 40; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: columnDel2.modelData[1]; font.family: root.ui.font; font.pixelSize: 14; color: parent.parent.on ? root.ui.text : root.ui.textSecondary }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.reportReason = columnDel2.modelData[0] }
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: columnDel2.modelData[1]
                            Accessible.checked: parent.on
                        }
                        // The comment box sits under the chosen reason.
                        Rectangle {
                            visible: parent.on
                            width: 787; height: visible ? 120 : 0; radius: 4; color: root.ui.inputFilled; border.color: root.ui.transparentStroke
                            TextArea {
                                anchors.fill: parent
                                placeholderText: qsTr("Add a comment"); placeholderTextColor: root.ui.textTertiary
                                wrapMode: TextArea.Wrap; background: null
                                font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                                text: reportComment.text
                                onTextChanged: if (reportComment.text !== text) reportComment.text = text
                            }
                        }
                        Item { visible: parent.on; width: 1; height: 8 }
                    }
                }
                Item { width: 1; height: 20 }
                Rectangle {
                    id: hcFill6
                    width: 124; height: 31.33; radius: 4
                    color: rsHover.hovered ? root.ui.brandHover : root.ui.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("Submit"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(hcFill6, root.ui.textOnBrand) }
                    HoverHandler { id: rsHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            Backends.appHost.reportAppReview(root.appId, root.reportReview ? root.reportReview.id : "", root.reportReason, reportComment.text)
                            root.view = "reviews"
                        }
                    }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Submit")
                }
            }
            // The comment, kept while the reason changes.
            TextEdit { id: reportComment; visible: false }
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width; height: 61
                color: root.ui.surface
                Rectangle { width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
                PoweredBy { x: 56; y: 21 }
            }
        }

        // ---- Write a review ----
        // ---- Request access (a blocked app; Teams' request detail page) ----
        Item {
            anchors.fill: parent
            visible: root.view === "request"
            ViewHeader { subtitle: root.d ? root.d.developer : "" }
            // "Something went wrong." above the form when the request failed.
            Rectangle {
                id: requestError
                visible: root.requestFailed
                x: 56; y: 96; width: 771; height: 52; radius: 4
                color: root.ui.pick("#FDF3F4", "#3B1F22", "#000000")
                border.width: 0.67; border.color: root.ui.pick("#EEACB2", "#C50F1F", "#FFFFFF")
                FluentIcon { x: 12; y: 10; size: 16; name: "dismiss-circle-20-filled"; color: root.ui.pick("#C50F1F", "#DC626D", "#FFFFFF") }
                Text { x: 36; y: 7; textFormat: Text.PlainText; text: qsTr("Something went wrong."); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                Text { x: 36; y: 27; width: parent.width - 80; elide: Text.ElideRight; textFormat: Text.PlainText; text: qsTr("We couldn't submit your request. Please try again."); font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text }
                IconButton { x: parent.width - 36; y: 10; width: 24; height: 24; icon: "dismiss-20"; tip: qsTr("Close"); onClicked: root.requestFailed = false }
                Accessible.role: Accessible.AlertMessage; Accessible.name: qsTr("We couldn't submit your request. Please try again.")
            }
            Column {
                x: 56; y: root.requestFailed ? 164 : 104; width: 771
                spacing: 8
                Text {
                    width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: qsTr("Submit the request for %1 app").arg(root.name)
                    font.family: root.ui.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight; color: root.ui.text
                    Accessible.role: Accessible.Heading; Accessible.name: text
                }
                Text {
                    width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: qsTr("It will be reviewed by the request approver in your org. You’ll be notified when it’s approved or denied.")
                    font.family: root.ui.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.ui.textStrong
                }
                Item { width: 1; height: 8 }
                Text { textFormat: Text.PlainText; text: qsTr("Reason for requesting access (optional)"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.text }
                Rectangle {
                    width: parent.width; height: 96; radius: 4
                    color: root.ui.inputFilled
                    border.width: requestReason.activeFocus ? 2 : 0.67; border.color: requestReason.activeFocus ? root.ui.brand : root.ui.transparentStroke
                    ScrollView {
                        anchors.fill: parent
                        TextArea {
                            id: requestReason
                            leftPadding: 10; topPadding: 6; rightPadding: 10
                            placeholderText: qsTr("This will help with my work")
                            placeholderTextColor: root.ui.textTertiary
                            wrapMode: TextArea.Wrap
                            enabled: !root.requestBusy
                            background: null
                            font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                            // Teams' box takes 200 characters.
                            onTextChanged: if (length > 200) remove(200, length)
                            Accessible.name: qsTr("Reason for requesting access (optional)")
                            Accessible.description: qsTr("Maximum %1 characters").arg(200)
                        }
                    }
                }
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignRight; textFormat: Text.PlainText
                    text: qsTr("%1/%2").arg(requestReason.length).arg(200)
                    font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textSecondary
                }
                Rectangle {
                    id: submitRequestButton
                    width: submitText.implicitWidth + 24 + (root.requestBusy ? 24 : 0); height: 32; radius: 4
                    color: reqSubmitHover.hovered ? root.ui.brandHover : root.ui.brandFill
                    opacity: root.requestBusy ? 0.8 : 1
                    BusyIndicator { visible: root.requestBusy; running: visible; x: 8; anchors.verticalCenter: parent.verticalCenter; width: 16; height: 16 }
                    Text { id: submitText; x: root.requestBusy ? 32 : 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.requestBusy ? qsTr("Submitting") : qsTr("Submit request"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(submitRequestButton, root.ui.textOnBrand) }
                    HoverHandler { id: reqSubmitHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.submitRequest() }
                    Accessible.role: Accessible.Button; Accessible.name: submitText.text
                }
            }
        }
        Item {
            anchors.fill: parent
            visible: root.view === "write"
            ViewHeader { subtitle: qsTr("Write a review") }
            Flickable {
                y: 80; width: parent.width; height: parent.height - 80 - 61
                contentHeight: 600
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                Item {
                    width: 899; height: 600
                    Row {
                        x: 56; y: 24; spacing: 0
                        Text { text: qsTr("Rating"); font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textSecondary }
                        Text { text: " *"; font.family: root.ui.font; font.pixelSize: 12; color: root.ui.redForeground3 }
                    }
                    Row {
                        x: 56; y: 48; spacing: 1.5
                        Repeater {
                            model: 5
                            Rectangle { id: rectangleDel3;
                                required property int index
                                width: 28; height: 28; radius: 4
                                color: "transparent"
                                FluentIcon { anchors.fill: parent; size: 28; name: rectangleDel3.index < (starHover.hovered ? root.hoverStar : root.rating) ? "star-28-filled" : "star-28"; color: rectangleDel3.index < (starHover.hovered ? root.hoverStar : root.rating) ? root.ui.brand : root.ui.textStrong }
                                HoverHandler { id: starHover; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) root.hoverStar = rectangleDel3.index + 1 }
                                TapHandler { onTapped: root.rating = rectangleDel3.index + 1 }
                                Accessible.role: Accessible.RadioButton
                                Accessible.name: root.stars(index + 1)
                                Accessible.checked: root.rating === index + 1
                            }
                        }
                    }
                    Text { x: 56; y: 96; text: qsTr("Title"); font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textSecondary }
                    Rectangle {
                        x: 56; y: 120; width: 773; height: 32; radius: 4; color: root.ui.inputFilled; border.color: root.ui.transparentStroke
                        TextField {
                            id: reviewTitle
                            anchors.fill: parent; leftPadding: 10
                            placeholderText: qsTr("Give your review a title (optional)")
                            placeholderTextColor: root.ui.textTertiary
                            background: null
                            font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                        }
                    }
                    Text { x: 56; y: 172; text: qsTr("Description"); font.family: root.ui.font; font.pixelSize: 12; color: root.ui.textSecondary }
                    Rectangle {
                        x: 56; y: 196; width: 773; height: 200; radius: 4; color: root.ui.inputFilled; border.color: root.ui.transparentStroke
                        ScrollView {
                            anchors.fill: parent
                            TextArea {
                                id: reviewBody
                                leftPadding: 10; topPadding: 6
                                placeholderText: qsTr("Share your experience with this app (optional)")
                                placeholderTextColor: root.ui.textTertiary
                                wrapMode: TextArea.Wrap
                                background: null
                                font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                            }
                        }
                    }
                    CheckBox {
                        id: publicBox
                        x: 56; y: 404
                        indicator: Rectangle {
                            id: hcFill7
                            x: 8; y: 10; width: 16; height: 16; radius: 2
                            color: publicBox.checked ? root.ui.checkedFill : "transparent"
                            border.width: publicBox.checked ? 0 : 0.67; border.color: root.ui.textSecondary
                            FluentIcon { anchors.centerIn: parent; visible: publicBox.checked; name: "checkmark-12-filled"; size: 12; color: root.ui.onFill(hcFill7, root.ui.textOnBrand) }
                        }
                        contentItem: Column {
                            leftPadding: 32
                            Text { textFormat: Text.PlainText; text: qsTr("Post my review publicly as %1.").arg(Backends.core.userMail || Backends.core.userName); font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textSecondary }
                            Text { leftPadding: 4; text: qsTr("(If unchecked, the review will be posted as Anonymous.)"); font.family: root.ui.font; font.pixelSize: 14; color: root.ui.textSecondary }
                        }
                    }
                    Rectangle {
                        id: hcFill8
                        x: 56; y: 476; width: 124; height: 31.33; radius: 4
                        readonly property bool on: root.rating > 0
                        color: !on ? root.ui.hc(root.ui.bgDisabled, root.ui.hcHighlight) : submitHover.hovered ? root.ui.brandHover : root.ui.checkedFill
                        Text { anchors.centerIn: parent; text: qsTr("Submit"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(hcFill8, parent.on ? root.ui.textOnBrand : root.ui.disabled) }
                        HoverHandler { id: submitHover; cursorShape: parent.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        TapHandler {
                            enabled: parent.on
                            onTapped: {
                                Backends.appHost.postAppReview(root.appId, root.rating, reviewTitle.text, reviewBody.text, !publicBox.checked)
                                root.view = "main"
                            }
                        }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("Submit")
                    }
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width; height: 61
                color: root.ui.surface
                Rectangle { width: parent.width; height: root.ui.tableBorder; color: root.ui.divider }
                PoweredBy { x: 56; y: 21 }
            }
        }
    }
    property int hoverStar: 0

}
