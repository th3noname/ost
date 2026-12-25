// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Effects
import QtMultimedia
import "banner_header.mjs" as BannerHeader

// Teams' own notification banners ("custom notifications", its
// notifications-app; measured on winpc 2026-11-15 at Teams' 1x):
//
// - One window, 372 wide, flush with the screen's right (or left) edge and
//   90 px from the bottom (or top) of the work area, in the corner
//   Settings ▸ Notifications ▸ Position on the screen picks. It holds up to
//   three 360-wide cards, 8 apart, 2 in from the window's edge on the
//   screen side and 10 from it on the far side ("BR": the list's right
//   margin 8 plus its 2 padding).
// - Cards are #444791 (colorBrandForegroundOnLightSelected) with white
//   text, radius 8. Comfy cards (Settings ▸ Size) carry a 44 px header (the
//   app's 18 px logo and name in 12 px; More options, React and Dismiss)
//   over the sender's 48 px picture, the title (14/600) and two lines of
//   text; chat messages add a "Send a quick reply" box: 124 tall, 164 with
//   it. Compact cards drop the header: 76 tall, the buttons small on the
//   title's line, a Reply button on hover. A meeting that started is
//   Teams' MSN card: 260 (compact 130) with Join and Message.
//   An incoming call is Teams' calling card: 240 (compact 114).
// - The queue (Teams' NotificationStateContainer): calls, then meetings,
//   then messages, oldest first; three on screen, the oldest nearest the
//   corner. A card leaves after Settings' "Dismiss notifications after"
//   (meetings 20 s), waiting ones after 30 s. Hovering or focusing a card
//   holds it; leaving resumes its time. Hovering in the first 250 ms (the
//   pointer was there when it appeared) holds it only 2 s.
Window {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    title: qsTr("OST notifications")
    // Not the main window's transient: Qt moves a transient to its parent's
    // screen, so a banner followed the main window to another monitor;
    // Teams' toasts stay on the primary one (issue #401). Except on X11 while
    // it holds the keyboard: Qt hands the keyboard straight to a window only
    // from one of its transients, and otherwise asks the window manager, which
    // still counts the main window as active (the banner is override-
    // redirect) and leaves the keyboard nowhere when OST activates its main
    // window (opening a chat from the banner). X11 placement is explicit at
    // every reveal, so the screen stays the primary's.
    property Window host: null
    transientParent: x11 && takesKeys ? host : null
    // Teams' toasts never take the keyboard from the window you type in.
    // The window refuses focus until you ask for it (Ctrl+Alt+T, or a click
    // in Send a quick reply) and refuses again once it lets go: on Wayland
    // the layer surface takes no keys until then (a compositor without a
    // layer shell, which would focus every window it maps, gets the
    // desktop's notifications instead: ost_banner_support); on X11 a banner
    // is a tooltip-type window (override-redirect, never focused by the
    // window manager), shown again as a focusable tool window while it has
    // the keyboard.
    property bool takesKeys: false
    // The keyboard taken by Ctrl+Alt+T (focusNewest), not by a click: on
    // wlroots compositors the banner holds it (an exclusive layer surface)
    // until it lets go: Escape, dismissed, a quick reply sent, OST's main
    // window clicked or opened from the banner, 5 s without a key while no
    // quick reply holds text, or its expiry. A ring shows while it holds it.
    // Never for a banner that came up by itself (TASK-0802).
    property bool byKeyboard: false
    readonly property bool x11: Qt.platform.pluginName === "xcb"
    flags: x11 && !takesKeys
        ? Qt.ToolTip | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
        : Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | (x11 ? Qt.BypassWindowManagerHint : 0) | (takesKeys ? 0 : Qt.WindowDoesNotAcceptFocus)
    // (X11: a window's type changes only as it's mapped again.)
    function remap() { if (x11 && visible) { visible = false; reveal() } }
    // The keyboard left the banners: back to refusing it.
    // (The window no longer active, OST's main window clicked or another
    // application's taking the keyboard, leaves no focus item either.)
    onActiveFocusItemChanged: {
        if (!activeFocusItem && takesKeys) { takesKeys = false; Qt.callLater(remap) }
        root.keyed()
    }
    /// The keyboard given back (Ctrl+Alt+T's hold ends).
    function letGo() {
        keysIdle.stop()
        if (!takesKeys) { byKeyboard = false; return }
        byKeyboard = false
        takesKeys = false
        // (Nothing inside keeps the focus or its ring.)
        root.contentItem.forceActiveFocus()
        Qt.callLater(remap)
    }
    /// A key, or the focus moved, while Ctrl+Alt+T's hold lasts.
    function keyed() { if (byKeyboard && takesKeys) keysIdle.restart() }
    /// Whether a quick reply on screen holds text (someone is writing).
    function replyWritten() {
        const name = qsTr("Send a quick reply")
        var find = function(it) {
            if (!it) return false
            var input = it as TextInput
            if (input && input.Accessible.name === name && input.text.length > 0) return true
            for (var i = 0; i < it.children.length; i++) if (find(it.children[i])) return true
            return false
        }
        return find(root.contentItem)
    }
    // 5 s without a key, no quick reply being written: let go.
    Timer {
        id: keysIdle
        interval: 5000
        onTriggered: { if (root.replyWritten()) restart(); else root.letGo() }
    }
    // (OST's main window opened from the banner: the keyboard goes with it.)
    onOpenChat: letGo()
    onOpenView: letGo()
    onJoinMeeting: letGo()
    onJoinMeetingUrl: letGo()
    onOpenSettings: letGo()
    onAcceptCall: letGo()
    onAcceptWaitingCall: letGo()
    /// Take the keyboard (the flag lifted first), then focus `item`.
    function takeKeys(item) {
        const asked = !takesKeys
        takesKeys = true
        remap()
        keysFor = item
        // (Wayland: the compositor activates the surface only once it has
        // committed its new keyboard interactivity; KWin refused the
        // activation asked for in the same frame. So: a frame, and the
        // activation as it's swapped, which commits the change.)
        if (asked && !x11) { activateOnFrame = true; activateLater.tries = 0; activateLater.restart(); requestUpdate() }
        else Qt.callLater(activateNow)
    }
    property Item keysFor: null
    property bool activateOnFrame: false
    function activateNow() { root.requestActivate(); if (keysFor) keysFor.forceActiveFocus(Qt.ShortcutFocusReason) }
    onFrameSwapped: if (activateOnFrame) { activateOnFrame = false; activateNow(); activateLater.restart() }
    // (The fallback: asked again while the compositor hasn't given it.)
    Timer {
        id: activateLater
        property int tries: 0
        interval: 150
        onTriggered: {
            if (!root.takesKeys || root.activeFocusItem) return
            // (Still refused after three more: back to refusing the keyboard,
            // rather than a surface left waiting to take it.)
            if (++tries > 3) { root.takesKeys = false; root.remap(); return }
            root.activateNow()
            restart()
        }
    }
    color: "transparent"
    width: 372
    height: Math.max(1, stack.height + 4)
    visible: false

    /// "BR", "TR", "BL" or "TL" (Settings ▸ Notifications ▸ Position).
    property string corner: "BR"
    /// Settings ▸ Notifications ▸ Size: Compact.
    property bool compact: false
    readonly property bool leftSide: corner.endsWith("L")
    readonly property color fill: root.th.hc("#444791", "#FFFFFF")
    /// The app's icon and name in the header (Teams' own there).
    readonly property string appName: "OST"
    /// Teams' toast names the account in its header, "<UPN> - <organization>"
    /// cut short (banner_header.mjs, TASK-0725); the app's name without one.
    readonly property string accountLine: BannerHeader.accountLine(String(Backends.core.userMail || ""), String(Backends.core.orgName || ""))

    signal openChat(string chatId, string chatName)
    /// A banner that opens a view rather than a chat ("reminders": Teams'
    /// Reminder due opens Chat ▸ Reminders).
    signal openView(string view)
    signal joinMeeting(string chatId, string chatName)
    signal joinMeetingUrl(string url, string title)
    signal openSettings()
    /// The incoming call's buttons (kind "call").
    signal acceptCall(bool video)
    signal declineCall()
    signal ignoreCall()
    /// A second call ringing over a call (kind "call", `waiting`: Teams'
    /// call waiting toast, the same card).
    signal acceptWaitingCall(bool video)
    signal declineWaitingCall()

    // Toasts by id; ids by priority, oldest first; the ids on screen in
    // Teams' order (held ones first).
    property var toasts: Object.create(null)
    property var order: ({ call: [], high: [], normal: [] })
    property var onScreen: []
    property int rev: 0
    /// A meeting-started banner is on screen (its keys work).
    ListModel { id: shown }

    function priority(t) { return t.kind === "call" ? "call" : t.kind === "msn" ? "high" : "normal" }
    function cardHeight(t) {
        if (!t) return 0
        // Teams' header (who forwarded or transferred the call, the
        // delegator, the queue) adds 36, 50 in the compact toast.
        if (t.kind === "call") return (root.compact ? 114 : 240) + (t.header ? (root.compact ? 50 : 36) : 0)
        if (t.kind === "msn") return root.compact ? 130 : 260
        return root.compact ? 76 : (t.quickReply ? 164 : 124)
    }

    /// Show a banner (Backend::banner_requested's JSON).
    function add(json) {
        const t = typeof json === "string" ? JSON.parse(json) : json
        corner = ["BR", "TR", "BL", "TL"].indexOf(Backends.settings.setting("notificationCorner")) >= 0 ? Backends.settings.setting("notificationCorner") : "BR"
        compact = Backends.settings.setting("notificationSize") === "COMPACT"
        const old = toasts[t.id]
        // An update to a card you're holding is dropped, as in Teams; not a
        // ringing call's end ("Call was answered by …": Teams' updatable
        // call queue toast replaces it whatever the pointer does).
        if (old && old.pinned && !t.answered) return
        t.pinned = false
        t.duration = t.kind === "call" ? 0 : Math.max(1, t.seconds || 5) * 1000
        t.expires = t.kind === "call" ? 0 : Date.now() + 30000
        t.remaining = t.duration
        t.mounted = Date.now()
        toasts[t.id] = t
        if (!old) order[priority(t)].push(t.id)
        regenerate(t.id)
        // Teams' sound for it (Settings ▸ Notifications ▸ Sound).
        if (!t.silent && t.kind !== "call" && t.sound) {
            root.readDevices(); soundLoader.active = true
            var sound = soundLoader.item as MediaPlayer
            sound.stop()
            // (Settings ▸ Devices' speaker as it is now, as Teams switches at
            // once: the setting doesn't notify, so it's read for each sound,
            // and the output is only switched when it changed; TASK-0658.)
            var speaker = root.speakerNow()
            if (speaker && sound.audioOutput.device.description !== speaker.description) sound.audioOutput.device = speaker
            sound.source = "../assets/sounds/" + t.sound + ".mp3"
            sound.play()
        }
    }
    /// Teams' keys for the newest "meeting started" card (Ctrl+Shift+J
    /// joins, Ctrl+Shift+R opens its chat): what its Join and Message do.
    function meetingToastAction(kind) {
        const ids = order.high.filter(id => toasts[id] && toasts[id].kind === "msn")
        const t = ids.length ? toasts[ids[ids.length - 1]] : null
        if (!t) return false
        dismiss(t.id)
        if (kind === "join" && t.joinUrl) joinMeetingUrl(t.joinUrl, t.chatName || "")
        else if (kind === "join") joinMeeting(t.chatId, t.chatName || "")
        else openChat(t.chatId, t.chatName || "")
        return true
    }
    /// Test hook: the sound player, once made.
    function soundForTest() { return soundLoader.item }
    /// Take a banner away (its action ran, it was closed, or it timed out).
    function dismiss(id) {
        forget(id)
        regenerate("")
        // (The card that had the keyboard gone, Escape's too: let go.)
        Qt.callLater(root.keysStillHere)
    }
    function keysStillHere() { if (takesKeys && !holdsFocus(stack)) letGo() }
    function forget(id) {
        delete toasts[id]
        for (const p of ["call", "high", "normal"]) {
            const i = order[p].indexOf(id)
            if (i >= 0) order[p].splice(i, 1)
        }
    }
    function pin(id) {
        const t = toasts[id]
        if (!t || t.pinned) return
        t.pinned = true
        if (t.expires) { t.remaining = Math.max(0, t.expires - Date.now()); t.expires = 0 }
    }
    function unpin(id) {
        const t = toasts[id]
        if (!t || !t.pinned) return
        t.pinned = false
        if (t.kind !== "call") t.expires = Date.now() + t.remaining
        regenerate("")
    }
    // Teams' generateUpdatedActiveState: the held cards up to the last one
    // held stay; the rest of the three slots go by priority, oldest first.
    // A card pushed off screen is gone; one that comes on starts its time.
    function regenerate(updated) {
        const all = order.call.concat(order.high, order.normal)
        let lastHeld = -1
        for (let i = onScreen.length - 1; i >= 0; i--)
            if (toasts[onScreen[i]] && toasts[onScreen[i]].pinned) { lastHeld = i; break }
        const keep = lastHeld < 0 ? [] : onScreen.slice(0, lastHeld + 1).filter(id => toasts[id])
        const rest = all.filter(id => keep.indexOf(id) < 0).slice(0, Math.max(0, 3 - keep.length))
        const next = keep.concat(rest)
        for (const id of onScreen)
            if (next.indexOf(id) < 0 && toasts[id]) forget(id)
        const now = Date.now()
        for (const id of next) {
            const t = toasts[id]
            if ((onScreen.indexOf(id) < 0 || id === updated) && t.kind !== "call") {
                t.expires = now + t.duration; t.remaining = t.duration
            }
        }
        onScreen = next
        // Nearest the corner first: the oldest at the bottom for bottom
        // corners.
        sync(corner.startsWith("B") ? next.slice().reverse() : next)
        rev++
        if (next.length && !visible) reveal()
        else if (!next.length) visible = false
    }
    /// Whether the keyboard's focus is in `item`.
    function holdsFocus(item) {
        for (let it = root.activeFocusItem; it; it = it.parent) if (it === item) return true
        return false
    }
    /// Teams' Move focus to toast (Ctrl+Alt+T): the newest banner on
    /// screen takes the keyboard (Enter opens it, Esc dismisses it, Tab
    /// goes through its buttons); false when none shows.
    function focusNewest() {
        let id = "", at = -1
        for (const k of onScreen) { const t = toasts[k]; if (t && t.mounted > at) { at = t.mounted; id = k } }
        if (!id || !visible) return false
        // (each card's Loader stands at its toast's place in `shown`)
        for (let i = 0; i < cardRepeater.count; i++) {
            const slot = cardRepeater.itemAt(i) as Loader
            const card = slot ? slot.item as Item : null
            if (shown.get(i).tid === id && card) {
                root.byKeyboard = true
                root.takeKeys(card)
                keysIdle.restart()
                return true
            }
        }
        return false
    }
    function sync(ids) {
        for (let i = shown.count - 1; i >= 0; i--)
            if (ids.indexOf(shown.get(i).tid) < 0) shown.remove(i)
        for (let i = 0; i < ids.length; i++) {
            let at = -1
            for (let k = i; k < shown.count; k++) if (shown.get(k).tid === ids[i]) { at = k; break }
            if (at < 0) shown.insert(i, { tid: ids[i] })
            else if (at !== i) shown.move(at, i, 1)
        }
    }
    property bool prepared: false
    function reveal() {
        if (!prepared) { prepared = true; Backends.core.prepareBannerWindow() }
        place()
        visible = true
        place()
    }
    function place() { Backends.core.placeBannerWindow(corner) }
    onHeightChanged: if (visible) place()
    onCornerChanged: if (visible) place()
    // (Wayland: the layer surface takes the keyboard only while this holds.)
    onTakesKeysChanged: {
        if (!takesKeys) { byKeyboard = false; keysIdle.stop() }
        Backends.core.bannerWindowKeys(takesKeys, byKeyboard)
    }
    onByKeyboardChanged: if (takesKeys) Backends.core.bannerWindowKeys(true, byKeyboard)

    Timer {
        interval: 100; repeat: true
        running: { root.rev; return Object.keys(root.toasts).length > 0 }
        onTriggered: {
            const now = Date.now()
            const due = Object.keys(root.toasts).filter(id => {
                var t = root.toasts[id]
                return t && !t.pinned && t.expires && now >= t.expires
            })
            if (due.length) { due.forEach(id => root.forget(id)); root.regenerate(""); Qt.callLater(root.keysStillHere) }
        }
    }

    // (Made for the first sound: a media player starts the media backend
    // when it's made; TASK-0505.)
    Loader {
        id: soundLoader
        active: false
        sourceComponent: Component {
            MediaPlayer {
                // (Made on the speaker chosen now; see add().)
                audioOutput: AudioOutput { Component.onCompleted: { var d = root.speakerNow(); if (d) device = d } }
                onErrorOccurred: (e, msg) => console.warn("BANNER sound error", source, msg)
                onPlayingChanged: if (playing) console.info("BANNER sound", source)
            }
        }
    }
    /// The speaker chosen in Settings ▸ Devices (Teams plays notification
    /// sounds there), else the default.
    // (Read just after the main window's first frame, which Main.qml asks
    // for with readDevices(): reading the devices loads Qt Multimedia's
    // backend, about 90 ms, which the first frame needn't wait for; and
    // before the first sound if that comes sooner. TASK-0492.)
    property MediaDevices outputs: null
    Component { id: outputsMaker; MediaDevices {} }
    function readDevices() {
        if (root.outputs) return
        root.outputs = outputsMaker.createObject(root)
        // (Reading the list is what loads the backend, as on main.)
        root.keepDevices()
        root.outputs.audioOutputsChanged.connect(root.keepDevices)
        console.info("BANNER devices", root.outputList.length)
    }
    // The speakers as last listed, and the default: asking for them again
    // asks the sound server each time (a sound read them twice, 3-5 ms;
    // TASK-0492), so they're kept until they change.
    property var outputList: []
    property var outputDefault: null
    function keepDevices() { root.outputList = root.outputs.audioOutputs; root.outputDefault = root.outputs.defaultAudioOutput }
    function speakerNow() {
        if (!root.outputs) return null
        const want = Backends.settings.setting("speakerDevice")
        return root.outputList.find(d => d.description === want || d.id == want) || root.outputDefault
    }

    Column {
        id: stack
        // (Any other key in a card: Ctrl+Alt+T's hold goes on.)
        Keys.onPressed: event => { root.keyed(); event.accepted = false }
        x: root.leftSide ? 10 : 2
        y: 2
        spacing: 8
        bottomPadding: 8
        Repeater {
            id: cardRepeater
            model: shown
            delegate: Loader {
                id: slot
                required property string tid
                readonly property var toast: { root.rev; return root.toasts[tid] }
                width: 360
                height: root.cardHeight(toast)
                sourceComponent: !toast ? null : toast.kind === "call" ? callCard : toast.kind === "msn" ? msnCard : standardCard
                onLoaded: item.toast = Qt.binding(() => slot.toast)
            }
        }
    }

    // ── shared parts ───────────────────────────────────────────────────

    // A card: hovering or focusing it holds it; a click opens it.
    component Card: Rectangle {
        id: card
        property var toast
        property bool held: hover.hovered || activeFocus
        signal activated()
        width: 360; height: root.cardHeight(toast)
        radius: 8
        color: root.fill
        clip: true
        onHeldChanged: {
            if (!toast) return
            if (held) {
                root.pin(toast.id)
                // The pointer was already there when it appeared: hold it
                // only briefly (Teams' 250 ms / 2 s rule).
                if (Date.now() - toast.mounted < 250) briefHold.restart()
            } else {
                briefHold.stop()
                root.unpin(toast.id)
            }
        }
        Timer { id: briefHold; interval: 2000; onTriggered: if (card.toast) root.unpin(card.toast.id) }
        HoverHandler { id: hover }
        MouseArea {
            anchors.fill: parent; z: -1
            cursorShape: Qt.PointingHandCursor
            onClicked: card.activated()
        }
        activeFocusOnTab: true
        // (The keyboard's ring while it holds the focus: Teams' 2 px
        // strokeFocus2 edge.)
        // (Ctrl+Alt+T's hold: the ring stays while the focus is anywhere in
        // the card, its quick reply too.)
        Rectangle { anchors.fill: parent; z: 50; radius: parent.radius; color: "transparent"; visible: card.activeFocus || (root.byKeyboard && root.takesKeys && root.holdsFocus(card)); border.width: 2; border.color: "white" }
        Keys.onEscapePressed: if (toast) root.dismiss(toast.id)
        Keys.onReturnPressed: card.activated()
        Accessible.role: Accessible.Grouping
        Accessible.name: toast ? [toast.title, toast.subtitle, toast.text].filter(s => s).join(", ") : ""
    }

    // Teams' header (44 px; 42 compact): the app's icon and the account
    // line (the app's name without an account), the urgent badge, then the
    // buttons.
    component Header: Item {
        id: hd
        property bool urgent
        default property alias buttons: buttonRow.data
        width: 360; height: 44
        Image {
            x: 16; y: 13; width: 18; height: 18
            source: "../assets/logo.png"; sourceSize: Qt.size(36, 36)
            smooth: true; fillMode: Image.PreserveAspectFit
        }
        Text {
            id: appTitle
            x: 44; y: 12; height: 20
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: root.accountLine || root.appName
            width: Math.min(implicitWidth, buttonRow.x - x - (hd.urgent ? 24 : 0) - 8); elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: 12
            color: "white"
        }
        UrgentBadge { visible: hd.urgent; x: appTitle.x + appTitle.width + 8; y: 14 }
        Row { id: buttonRow; anchors.right: parent.right; anchors.rightMargin: 8; y: 6.33 }
    }

    // Teams' urgent badge: a red "!" in a 16 px white circle.
    component UrgentBadge: Rectangle {
        id: hcFill1
        width: 16; height: 16; radius: 8
        color: root.th.hc("white", "#000000")
        FluentIcon { anchors.centerIn: parent; name: "important-20-filled"; size: 12; color: root.th.onFill(hcFill1, root.th.hc("#D13438", "#FFFFFF")) }
    }

    // A transparent header button (Fluent's medium 32 x 31.3, small 24 x
    // 23.3), its icon filled on hover.
    component HeadButton: Item {
        id: hb
        property string icon
        property string label
        property bool small: false
        property bool open: false
        property int iconSize: 16
        signal clicked()
        width: small ? 24 : 32; height: small ? 23.33 : 31.33
        FluentIcon {
            anchors.centerIn: parent
            name: hb.icon + ((hbHover.hovered || hb.open) ? "-filled" : "")
            size: hb.iconSize; color: "white"
        }
        HoverHandler { id: hbHover; cursorShape: Qt.PointingHandCursor }
        MouseArea { anchors.fill: parent; onClicked: hb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: hb.clicked()
    }

    // More options ▸ Go to Notification settings.
    component MoreButton: HeadButton {
        id: mb
        icon: "more-horizontal-20"; label: qsTr("More options")
        open: moreMenu.opened
        onClicked: moreMenu.opened ? moreMenu.close() : moreMenu.open()
        Popup {
            id: moreMenu
            // Teams: before the button, level with its top.
            x: -width - 4; y: 0
            padding: 4
            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
            contentItem: Rectangle {
                id: hcFill2
                implicitWidth: settingsText.implicitWidth + 46; implicitHeight: 32
                radius: 4
                color: settingsHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { x: 8; anchors.verticalCenter: parent.verticalCenter; name: "settings-20"; size: 20; color: root.th.onFill(hcFill2, root.th.text) }
                Text {
                    id: settingsText
                    x: 36; anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Go to Notification settings")
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill2, root.th.text)
                }
                HoverHandler { id: settingsHover; cursorShape: Qt.PointingHandCursor }
                MouseArea { anchors.fill: parent; onClicked: { moreMenu.close(); root.openSettings() } }
                Accessible.role: Accessible.MenuItem
                Accessible.name: settingsText.text
            }
        }
    }

    // React: your quick reactions, opening on hover; one reacts and the
    // card shows it, then leaves.
    component ReactButton: HeadButton {
        id: rb
        property var toast
        signal reacted(string key)
        icon: "emoji-20"; label: qsTr("Send reaction")
        open: reactMenu.opened
        onClicked: reactMenu.open()
        HoverHandler { onHoveredChanged: if (hovered) reactMenu.open() }
        Popup {
            id: reactMenu
            // Teams (measured): right under the button, right edges level;
            // 138 x 32 for four reactions.
            x: rb.width - width; y: rb.height
            padding: 0
            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
            contentItem: Row {
                leftPadding: 4.67; rightPadding: 5.33; topPadding: 0.67; height: 32
                Repeater {
                    // With a skin tone set, Like goes in it (Teams' `oa`).
                    model: {
                        let q = ["yes", "heart", "laugh", "surprised"]
                        try { if (Backends.core.quickReactionsJson) q = JSON.parse(Backends.core.quickReactionsJson) } catch (e) {}
                        return q.map(k => k === "yes" && Backends.core.skinTone > 0 ? "yes-tone" + Backends.core.skinTone : k)
                    }
                    delegate: Rectangle {
                        required property var modelData
                        readonly property string key: typeof modelData === "string" ? modelData : (modelData.key || modelData.id || "")
                        width: 32; height: 31.33; radius: 4
                        color: emoHover.hovered ? root.th.menuHover : "transparent"
                        Emoticon { anchors.centerIn: parent; size: 20; key: parent.key }
                        HoverHandler { id: emoHover; cursorShape: Qt.PointingHandCursor }
                        MouseArea { anchors.fill: parent; onClicked: { reactMenu.close(); rb.reacted(parent.key) } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("React with %1").arg(parent.key)
                    }
                }
            }
        }
    }

    // The sender's picture (48 px); Teams' bell for the test banner.
    component Picture: Item {
        id: pic
        property var toast
        property int size: 48
        width: size; height: size
        Avatar {
            visible: !!pic.toast && pic.toast.kind !== "test"
            size: parent.size
            name: pic.toast ? (pic.toast.senderName || pic.toast.title || "?") : "?"
            photoId: pic.toast ? (pic.toast.senderMri || "") : ""
        }
        // A reaction's emoticon on the picture (Teams' toast: 20 px in a
        // white ring at its bottom right, 30 in each way on a 48 px
        // picture; Teams 26334.1703.5459.7547, testpc2, 2026-12-19,
        // TASK-0725).
        Rectangle {
            id: reactionRing
            visible: !!pic.toast && !!pic.toast.reaction
            width: Math.round(pic.size / 2); height: width; radius: width / 2
            x: pic.size * 30 / 48 - (width - pic.size * 20 / 48) / 2; y: x
            color: root.th.hc("white", "#000000")
            Emoticon {
                anchors.centerIn: parent; size: Math.round(pic.size * 20 / 48); named: "large"
                key: reactionRing.visible ? pic.toast.reaction : ""
            }
        }
        // An @mention's red @, an @team mention's red team glyph: 12 px in a
        // 20 px white circle at the same place, ringed in the banner's own
        // colour where it overlaps the picture (Teams 26334, TASK-0725).
        Rectangle {
            id: markRing
            readonly property string kind: pic.toast && !pic.toast.reaction ? (pic.toast.badge || "") : ""
            visible: kind === "mention" || kind === "team"
            readonly property real inner: Math.round(pic.size * 20 / 48)
            width: inner + 4; height: width; radius: width / 2
            x: pic.size * 30 / 48 - 2; y: x
            color: root.fill
            Rectangle {
                id: hcMark
                anchors.centerIn: parent; width: markRing.inner; height: width; radius: width / 2
                color: root.th.hc("white", "#000000")
                FluentIcon {
                    anchors.centerIn: parent; size: Math.round(pic.size * 12 / 48)
                    name: markRing.kind === "team" ? "people-team-16-filled" : "mention-16"
                    color: root.th.onFill(hcMark, root.th.hc("#D13438", "#FFFFFF"))
                }
            }
        }
        Rectangle {
            id: hcFill3
            visible: !!toast && toast.kind === "test"
            anchors.fill: parent; radius: width / 2
            color: root.th.hc("white", "#000000")
            FluentIcon { anchors.centerIn: parent; name: "alert-20"; size: Math.round(parent.width / 2); color: root.th.onFill(hcFill3, root.th.brandFill) }
        }
    }

    // "Send a quick reply" (Fluent's medium input on #383966; Enter sends).
    component QuickReply: Rectangle {
        id: qr
        property var toast
        property alias input: field
        signal sent()
        height: 32; radius: 4
        color: root.th.hc("#383966", "#FFFFFF")
        TextInput {
            id: field
            x: 12.67; width: parent.width - 12.67 - 34; height: parent.height
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.onFill(qr, "white"); selectionColor: root.th.hc("#7579EB", "#1AEBFF"); selectedTextColor: root.th.hc("white", "#000000")
            // (Focus inside the banner never asks for the keyboard by
            // itself: only a click here or Ctrl+Alt+T does.)
            Keys.onReturnPressed: event => { if (!(event.modifiers & Qt.ShiftModifier)) qr.send() }
            Keys.onEnterPressed: qr.send()
            onTextChanged: root.keyed()
            onCursorPositionChanged: root.keyed()
            Text {
                visible: !field.text.length
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Send a quick reply")
                font: field.font; color: root.th.onFill(qr, "white")
            }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Send a quick reply")
        }
        MouseArea {
            anchors.fill: field; cursorShape: Qt.IBeamCursor
            onPressed: mouse => { root.takeKeys(field); mouse.accepted = false }
        }
        HeadButton {
            small: true
            anchors.right: parent.right; anchors.rightMargin: 6.67; anchors.verticalCenter: parent.verticalCenter
            icon: "send-20"; iconSize: 20; label: qsTr("Reply")
            onClicked: qr.send()
        }
        function send() {
            if (!toast || !field.text.trim().length) return
            Backends.chat.bannerReply(toast.chatId, field.text)
            field.text = ""
            qr.sent()
        }
    }

    // ── standard (messages, the test banner) ──────────────────────────

    Component {
        id: standardCard
        Card {
            id: sc
            readonly property bool quick: !!toast && !!toast.quickReply
            property bool replying: false
            property string reaction: ""
            onActivated: {
                if (!toast) return
                if (toast.view) root.openView(toast.view)
                else if (toast.chatId) root.openChat(toast.chatId, toast.chatName || "")
                root.dismiss(toast.id)
            }
            function react(key) {
                Backends.chat.bannerReact(toast.chatId, toast.messageId, key)
                reaction = key
            }

            // Comfy: the header, the picture, title and text, the reply box.
            Header {
                visible: !root.compact
                urgent: !!sc.toast && !!sc.toast.urgent
                MoreButton {}
                ReactButton { visible: sc.quick && !!sc.toast.messageId; toast: sc.toast; onReacted: key => sc.react(key) }
                HeadButton { icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: root.dismiss(sc.toast.id) }
            }
            Picture { visible: !root.compact; x: 16; y: 44; toast: sc.toast }
            Column {
                visible: !root.compact
                x: 76; y: 44; width: 268
                spacing: 0
                Text {
                    width: parent.width; height: 20
                    verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: sc.toast ? sc.toast.title : ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: "white"
                }
                Text {
                    visible: !!sc.toast && !!sc.toast.subtitle
                    width: parent.width; height: 22; bottomPadding: 2
                    verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: sc.toast ? (sc.toast.subtitle || "") : ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14
                    color: "white"
                }
                Text {
                    width: parent.width
                    height: sc.toast && sc.toast.subtitle ? 20 : 40
                    textFormat: Text.PlainText
                    text: sc.toast ? (sc.toast.text || "") : ""
                    wrapMode: sc.toast && sc.toast.subtitle ? Text.NoWrap : Text.Wrap
                    maximumLineCount: sc.toast && sc.toast.subtitle ? 1 : 2
                    elide: Text.ElideRight
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    font.family: root.th.font; font.pixelSize: 14
                    color: "white"
                }
            }
            QuickReply {
                visible: !root.compact && sc.quick
                x: 16; y: 112; width: 328
                toast: sc.toast
                onSent: root.dismiss(sc.toast.id)
            }

            // Compact: the picture, the title with small buttons, one line.
            Picture { visible: root.compact; x: 16; y: 14; toast: sc.toast }
            Item {
                visible: root.compact
                // Replying, the line holds the message (24 tall).
                x: 76; y: 10; width: 272; height: sc.replying ? 24 : 23.33
                UrgentBadge { id: compactUrgent; visible: !!sc.toast && !!sc.toast.urgent; x: 0; anchors.verticalCenter: parent.verticalCenter }
                Text {
                    x: compactUrgent.visible ? 20 : 0
                    width: compactButtons.x - x - 4; height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: sc.toast ? (sc.replying ? (sc.toast.text || "") : sc.toast.title) : ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; font.weight: sc.replying ? Font.Normal : Font.DemiBold
                    color: "white"
                }
                Row {
                    id: compactButtons
                    anchors.right: parent.right; height: parent.height
                    MoreButton { small: true }
                    ReactButton { small: true; visible: sc.quick && !!sc.toast.messageId; toast: sc.toast; onReacted: key => sc.react(key) }
                    HeadButton { small: true; icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: root.dismiss(sc.toast.id) }
                }
            }
            Item {
                visible: root.compact && !sc.replying
                x: 76; y: 33.33; width: 272; height: 24
                Text {
                    width: (replyButton.visible ? replyButton.x - 8 : parent.width) - 4; height: 24
                    verticalAlignment: Text.AlignVCenter
                    // Compact shows where it was said, else the text.
                    textFormat: Text.PlainText
                    text: sc.toast ? (sc.toast.subtitle || sc.toast.text || "") : ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14
                    color: "white"
                }
                // Teams' Reply (small outline button) while the card is held.
                Rectangle {
                    id: replyButton
                    visible: sc.quick && sc.held
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    width: replyRow.implicitWidth + 17.33; height: 23.33; radius: 4
                    color: "transparent"
                    border.width: 1; border.color: replyHover.hovered ? root.th.hc("white", "#1AEBFF") : Qt.rgba(1, 1, 1, 0.2)
                    Row {
                        id: replyRow
                        anchors.centerIn: parent; spacing: 4
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "arrow-reply-20"; size: 20; color: "white" }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Reply"); font.family: root.th.font; font.pixelSize: 12; color: "white" }
                    }
                    HoverHandler { id: replyHover; cursorShape: Qt.PointingHandCursor }
                    MouseArea { anchors.fill: parent; onClicked: { sc.replying = true; root.takeKeys(compactReply.input) } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Reply")
                }
            }
            QuickReply {
                id: compactReply
                visible: root.compact && sc.replying
                x: 76; y: 36; width: 268
                toast: sc.toast
                onSent: root.dismiss(sc.toast.id)
            }

            // Your reaction, shown on the card before it leaves (Teams'
            // 2 s overlay).
            Rectangle {
                id: overlay
                visible: sc.reaction !== ""
                anchors.fill: parent; radius: 8
                color: Qt.rgba(0, 0, 0, 0.4)
                opacity: 0
                Emoticon { id: bigEmoji; anchors.centerIn: parent; size: 60; key: sc.reaction }
                SequentialAnimation {
                    running: overlay.visible
                    PauseAnimation { duration: 314 }
                    ParallelAnimation {
                        NumberAnimation { target: overlay; property: "opacity"; to: 1; duration: 314 }
                        NumberAnimation { target: bigEmoji; property: "size"; to: 80; duration: 314 }
                    }
                    PauseAnimation { duration: 1000 }
                    NumberAnimation { target: bigEmoji; property: "size"; to: 60; duration: 372 }
                    ScriptAction { script: root.dismiss(sc.toast.id) }
                }
            }
        }
    }

    // ── a meeting started (Teams' MSN card) ───────────────────────────

    Component {
        id: msnCard
        Card {
            id: mc
            onActivated: {
                if (!toast) return
                root.openChat(toast.chatId, toast.chatName || "")
                root.dismiss(toast.id)
            }
            function act(id) {
                const t = toast
                root.dismiss(t.id)
                if (id === "join" && t.joinUrl) root.joinMeetingUrl(t.joinUrl, t.chatName || "")
                else if (id === "join") root.joinMeeting(t.chatId, t.chatName || "")
                else root.openChat(t.chatId, t.chatName || "")
            }
            Header {
                visible: !root.compact
                MoreButton {}
                HeadButton { icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: root.dismiss(mc.toast.id) }
            }
            // Comfy: centred picture (80), title, two lines, the actions.
            Picture { visible: !root.compact; x: 140; y: 46; size: 80; toast: mc.toast }
            Text {
                visible: !root.compact
                x: 16; y: 138; width: 328; height: 20
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: mc.toast ? mc.toast.title : ""
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: "white"
            }
            Text {
                visible: !root.compact
                x: 16; y: 158; width: 328; height: 40
                horizontalAlignment: Text.AlignHCenter
                textFormat: Text.PlainText
                text: mc.toast ? (mc.toast.text || "") : ""
                wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                font.family: root.th.font; font.pixelSize: 14
                color: "white"
            }
            Actions { visible: !root.compact; x: 16; y: 210; width: 328; toast: mc.toast; onPicked: id => mc.act(id) }

            // Compact: the picture, title and small buttons, text, actions.
            Picture { visible: root.compact; x: 16; y: 14; toast: mc.toast }
            Item {
                visible: root.compact
                x: 72; y: 12; width: 276; height: 23.33
                Text {
                    width: msnButtons.x - 4; height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: mc.toast ? mc.toast.title : ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: "white"
                }
                Row {
                    id: msnButtons
                    anchors.right: parent.right; height: parent.height
                    MoreButton { small: true }
                    HeadButton { small: true; icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: root.dismiss(mc.toast.id) }
                }
            }
            Text {
                visible: root.compact
                x: 72; y: 37.33; width: 276
                textFormat: Text.PlainText
                text: mc.toast ? (mc.toast.text || "") : ""
                wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                font.family: root.th.font; font.pixelSize: 14
                color: "white"
            }
            Actions { visible: root.compact; x: 16; y: 86; width: 332; toast: mc.toast; onPicked: id => mc.act(id) }
        }
    }

    // The MSN card's buttons: the first white, the rest outlined.
    component Actions: Row {
        id: acts
        property var toast
        signal picked(string id)
        spacing: 8
        readonly property var list: toast && toast.actions ? toast.actions : []
        Repeater {
            model: acts.list
            delegate: Rectangle {
                id: ab
                required property var modelData
                required property int index
                readonly property bool primary: index === 0
                width: (acts.width - acts.spacing * (acts.list.length - 1)) / Math.max(1, acts.list.length)
                height: 32; radius: 4
                color: primary ? (abMouse.pressed ? root.th.hc("#C5CBFA", "#1AEBFF") : abHover.hovered ? root.th.hc("#E8EBFA", "#1AEBFF") : root.th.hc("white", "#000000"))
                               : (abMouse.pressed ? Qt.rgba(0, 0, 0, 0.3) : abHover.hovered ? Qt.rgba(0, 0, 0, 0.1) : "transparent")
                border.width: 1; border.color: "white"
                Row {
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: ab.modelData.id === "join" ? "video-20" : "chat-20"
                        size: 20; color: root.th.onFill(ab, ab.primary ? root.th.hc("#242424", "#FFFFFF") : "white")
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: ab.modelData.label
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: root.th.onFill(ab, ab.primary ? root.th.hc("#242424", "#FFFFFF") : "white")
                    }
                }
                HoverHandler { id: abHover; cursorShape: Qt.PointingHandCursor }
                MouseArea { id: abMouse; anchors.fill: parent; onClicked: acts.picked(ab.modelData.id) }
                Accessible.role: Accessible.Button
                Accessible.name: ab.modelData.label
            }
        }
    }

    // ── an incoming call ──────────────────────────────────────────────

    // Teams' calling card (notifications-app `zt`, measured on winpc
    // 2026-11-15): the caller's picture filling the card, blurred, under
    // dark gradients at the top and bottom ("blurredBackplate"); Teams'
    // header; the picture (80, compact 48), "<name>" and "is calling you"
    // on 16 px lines; Accept with video, Accept with audio and Decline,
    // 102.67 x 32, 8 apart. Comfy 240 tall, compact 114. Dismiss ignores
    // the call: the ringing stops here but the call isn't declined.
    Component {
        id: callCard
        Card {
            id: cc
            color: root.fill
            readonly property string peer: toast ? (toast.title || "") : ""
            // Teams' second line: "is calling you", "… from a group", the
            // private line, a spam verdict, the call's topic (TASK-0606).
            readonly property string line: toast && toast.answered ? toast.answered
                                           : toast && toast.subtitle !== undefined && toast.subtitle !== "" ? toast.subtitle
                                           : (toast && toast.header === undefined ? qsTr("is calling you") : "")
            readonly property var header: toast ? (toast.header || null) : null
            // The header pushes the caller down: 36 (compact 50).
            readonly property real down: header ? (root.compact ? 50 : 36) : 0
            // The backplate: the caller's picture (or initials) covering the
            // card, blurred (Teams' 10 px), inside the card's rounded corners.
            Item {
                id: plateClip
                anchors.fill: parent
                clip: true
                visible: false
                layer.enabled: true
                Avatar {
                    square: true; squareRadius: 0
                    size: 360
                    anchors.verticalCenter: parent.verticalCenter
                    name: cc.peer || "?"
                    photoId: cc.toast ? (cc.toast.senderMri || "") : ""
                }
            }
            Rectangle {
                id: plateMask
                anchors.fill: parent; radius: 8
                visible: false
                layer.enabled: true
            }
            MultiEffect {
                anchors.fill: parent
                source: plateClip
                blurEnabled: true; blur: 1.0; blurMax: 32
                maskEnabled: true; maskSource: plateMask
            }
            Rectangle {
                anchors.fill: parent; radius: 8
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0.7) }
                    GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0) }
                }
            }
            Rectangle {
                anchors.fill: parent; radius: 8
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0) }
                    GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.7) }
                }
            }

            Header {
                visible: !root.compact
                MoreButton {}
                HeadButton { icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: cc.ignore() }
            }
            // Teams' header (notifications-app's calling notification:
            // the person's 36 px picture, 10 before "Forwarded by" over
            // their name in semibold), under the title row.
            Item {
                visible: !!cc.header
                x: 16; y: root.compact ? 12 : 44; width: 328; height: 36
                Avatar {
                    size: 36
                    name: cc.header ? cc.header.name : "?"
                    photoId: cc.header ? (cc.header.mri || "") : ""
                }
                Column {
                    x: 46; width: (root.compact ? headButtons.x : parent.width) - x - 4
                    Text {
                        width: parent.width; height: root.compact ? 16 : 20
                        verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: cc.header ? cc.header.title : ""; elide: Text.ElideRight
                        font.family: root.th.font; font.pixelSize: 14
                        color: "white"
                    }
                    Text {
                        width: parent.width; height: 20
                        verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: cc.header ? cc.header.name : ""; elide: Text.ElideRight
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: "white"
                    }
                }
                // The compact toast's buttons move up to the header.
                Row {
                    id: headButtons
                    visible: root.compact
                    anchors.right: parent.right; anchors.rightMargin: -4
                    height: 23.33
                    MoreButton { small: true }
                    HeadButton { small: true; icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: cc.ignore() }
                }
                Accessible.role: Accessible.StaticText
                Accessible.name: cc.header ? cc.header.title + " " + cc.header.name : ""
            }
            Picture { visible: !root.compact; x: 140; y: 50 + cc.down; size: 80; toast: cc.toast }
            Text {
                visible: !root.compact
                x: 16; y: 142 + cc.down; width: 328; height: 16
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: cc.peer; elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: "white"
            }
            Text {
                visible: !root.compact
                x: 16; y: 158 + cc.down; width: 328; height: 16
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: cc.line  // Teams says it for video calls too
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 14
                color: "white"
            }

            Picture { visible: root.compact; x: 16; y: 14 + cc.down; toast: cc.toast }
            Item {
                visible: root.compact
                x: 74; y: 12 + cc.down; width: 274; height: 23.33
                Text {
                    width: (cc.header ? parent.width : callButtons.x) - 4; height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: cc.peer; elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: "white"
                }
                Row {
                    id: callButtons
                    visible: !cc.header
                    anchors.right: parent.right; height: parent.height
                    MoreButton { small: true }
                    HeadButton { small: true; icon: "dismiss-20"; label: qsTr("Dismiss notification"); onClicked: cc.ignore() }
                }
            }
            Text {
                visible: root.compact
                x: 74; y: 37.33 + cc.down; width: 274; height: 16
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: cc.line  // Teams says it for video calls too
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 14
                color: "white"
            }

            Row {
                visible: !cc.toast || !cc.toast.answered
                x: 16; y: (root.compact ? 70 : 192) + cc.down
                spacing: 8
                // Teams offers no video for a queue's call or a phone call;
                // its buttons share the row (flex-grow), 8 apart.
                readonly property bool video: !cc.toast || cc.toast.videoAllowed !== false
                readonly property real each: (328 - spacing * (video ? 2 : 1)) / (video ? 3 : 2)
                CallButton { visible: parent.video; width: parent.each; icon: "video-filled"; label: qsTr("Accept with video"); onClicked: cc.waiting ? root.acceptWaitingCall(true) : root.acceptCall(true) }
                CallButton { width: parent.each; icon: "call-filled-24"; label: qsTr("Accept with audio"); onClicked: cc.waiting ? root.acceptWaitingCall(false) : root.acceptCall(false) }
                CallButton { width: parent.each; icon: "call-end-filled"; label: qsTr("Decline call"); decline: true; onClicked: cc.waiting ? root.declineWaitingCall() : root.declineCall() }
            }
            readonly property bool waiting: !!toast && !!toast.waiting
            // Ignore: the ringing stops; the call isn't declined.
            function ignore() { root.dismiss(toast.id); root.ignoreCall() }
        }
    }
    // Teams' call buttons: brand (#5B5FC7), Decline red (#D13438).
    component CallButton: Rectangle {
        id: cb
        property string icon
        property string label
        property bool decline: false
        signal clicked()
        width: 102.67; height: 32; radius: 4
        color: decline ? (cbMouse.pressed ? root.th.hc("#A4262C", "#1AEBFF") : cbHover.hovered ? root.th.hc("#BC2F32", "#1AEBFF") : root.th.hc("#D13438", "#000000"))
                       : (cbMouse.pressed ? root.th.hc("#383966", "#1AEBFF") : cbHover.hovered ? root.th.hc("#4F52B2", "#1AEBFF") : root.th.hc("#5B5FC7", "#FFFFFF"))
        FluentIcon { anchors.centerIn: parent; name: cb.icon; size: 20; color: root.th.onFill(cb, "white") }
        HoverHandler { id: cbHover; cursorShape: Qt.PointingHandCursor }
        MouseArea { id: cbMouse; anchors.fill: parent; onClicked: cb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: cb.clicked()
    }
    /// The call card on screen (for the call harness's picture), or null.
    function callCardItem() {
        for (let i = 0; i < stack.children.length; i++) {
            const c = stack.children[i]
            if (c.toast && c.toast.kind === "call" && c.item) return c.item
        }
        return null
    }
}
