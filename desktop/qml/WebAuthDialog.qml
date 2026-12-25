// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtWebEngine
import "web_auth.mjs" as WebAuth

// A page's WebAuthn request (a passkey on a security key) in a web view:
// Qt WebEngine asks for its own UI (webAuthUxRequested, a
// QWebEngineWebAuthUxRequest) and shows none, so without this the page
// waits with nothing on screen (issue #402, TASK-0723). OST's Fluent
// dialog follows the request through its states (web_auth.mjs): insert
// and touch the key, choose an account, enter its PIN (or set a new one),
// or a failure with Try again. Cancel, Close and Escape cancel the request,
// so the page can go on without the key (Microsoft's sign-in offers its
// other ways to sign in). It closes by itself once the request completes
// or the page drops it.
Popup {
    id: root
    // (No meeting's people: a sign-in; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme (its creator passes it in).
    property Theme th
    /// The request being shown: Qt's QWebEngineWebAuthUxRequest, or the
    /// harness's stand-in with the same properties and methods.
    property var request: null
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: Math.min(440, parent ? parent.width - 32 : 440)
    height: content.implicitHeight + 49.33
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    /// The request's state, and the view of it (web_auth.mjs's `view`).
    property string stateName: ""
    property var view: null
    property int chosen: -1
    /// A PIN problem found before sending it ("short", "mismatch").
    property string problem: ""
    /// The request is over (Completed or Cancelled): closing leaves it be.
    property bool over: true
    /// Every call made on the request, for the harness.
    signal called(string method)
    /// Offer the sign-in in the user's own browser (the main sign-in only,
    /// issue #402): a passkey kept in the browser or a password manager,
    /// which Qt's web view can't reach.
    property bool offerBrowser: false
    /// "Use a passkey from your browser or password manager" was chosen:
    /// the request is cancelled and the host starts that sign-in.
    signal browserChosen()
    function useBrowser() {
        root.called("browser")
        root.browserChosen()
        root.close()
    }
    property alias pinField: pinBox.input
    property alias confirmField: confirmBox.input

    // Each state shown, for a test harness build to follow (web_auth.mjs).
    onViewChanged: if (root.view) WebAuth.shown(root)

    // Qt's enums by name (WebEngineWebAuthUxRequest's scoped enums).
    function stateOf(s) {
        const S = WebEngineWebAuthUxRequest.WebAuthUxState
        return ({ [S.NotStarted]: "NotStarted", [S.SelectAccount]: "SelectAccount", [S.CollectPin]: "CollectPin",
                  [S.FinishTokenCollection]: "FinishTokenCollection", [S.RequestFailed]: "RequestFailed",
                  [S.Cancelled]: "Cancelled", [S.Completed]: "Completed" })[s]
            // Qt 6.12's Discovery (7: the request handed over as it starts,
            // before any key answers; QTBUG-145876), which 6.10's enum
            // doesn't name.
            || (s === 7 ? "Discovery" : "")
    }
    function reasonOf(r) {
        const R = WebEngineWebAuthUxRequest.PinEntryReason
        return ({ [R.Set]: "Set", [R.Change]: "Change", [R.Challenge]: "Challenge" })[r] || "Challenge"
    }
    function pinErrorOf(e) {
        const E = WebEngineWebAuthUxRequest.PinEntryError
        return ({ [E.NoError]: "NoError", [E.InternalUvLocked]: "InternalUvLocked", [E.WrongPin]: "WrongPin",
                  [E.TooShort]: "TooShort", [E.InvalidCharacters]: "InvalidCharacters",
                  [E.SameAsCurrentPin]: "SameAsCurrentPin" })[e] || "NoError"
    }
    function failureOf(f) {
        const F = WebEngineWebAuthUxRequest.RequestFailureReason
        return ({ [F.Timeout]: "Timeout", [F.KeyNotRegistered]: "KeyNotRegistered", [F.KeyAlreadyRegistered]: "KeyAlreadyRegistered",
                  [F.SoftPinBlock]: "SoftPinBlock", [F.HardPinBlock]: "HardPinBlock",
                  [F.AuthenticatorRemovedDuringPinEntry]: "AuthenticatorRemovedDuringPinEntry",
                  [F.AuthenticatorMissingResidentKeys]: "AuthenticatorMissingResidentKeys",
                  [F.AuthenticatorMissingUserVerification]: "AuthenticatorMissingUserVerification",
                  [F.AuthenticatorMissingLargeBlob]: "AuthenticatorMissingLargeBlob",
                  [F.NoCommonAlgorithms]: "NoCommonAlgorithms", [F.StorageFull]: "StorageFull",
                  [F.UserConsentDenied]: "UserConsentDenied", [F.WinUserCancelled]: "WinUserCancelled" })[f] || ""
    }

    /// Show `req` (webAuthUxRequested's request), following it until it's over.
    function show(req) {
        if (root.request && root.request !== req) {
            try { root.request.stateChanged.disconnect(root.refresh) } catch (e) {}
        }
        root.request = req
        req.stateChanged.connect(root.refresh)
        root.refresh()
    }
    function refresh() {
        const r = root.request
        if (!r) return
        // (Qt deletes a request that's over: nothing more to show then.)
        let st = -1
        try { st = r.state } catch (e) { root.over = true; root.close(); return }
        root.stateName = root.stateOf(st)
        const p = r.pinRequest
        const pin = root.stateName === "CollectPin" && p
            ? { reason: root.reasonOf(p.reason), error: root.pinErrorOf(p.error), minPinLength: p.minPinLength, remainingAttempts: p.remainingAttempts }
            : null
        root.view = WebAuth.view(root.stateName, pin, root.stateName === "RequestFailed" ? root.failureOf(r.requestFailureReason) : "")
        root.problem = ""
        root.pinField.text = ""; root.confirmField.text = ""
        if (root.stateName === "SelectAccount") root.chosen = (r.userNames || []).length === 1 ? 0 : -1
        root.over = root.view === null
        if (root.over) { root.close(); return }
        if (!root.opened) root.open()
        if (root.view.kind === "pin") root.pinField.forceActiveFocus()
        else Qt.callLater(root.focusFirst)
    }
    // The keyboard starts where the state's choice is: the chosen (or
    // first) account, else the primary button, else Cancel.
    function focusFirst() {
        if (!root.opened || !root.view) return
        if (root.view.kind === "account") {
            const row = accounts.itemAt(Math.max(0, root.chosen))
            if (row) { row.forceActiveFocus(); return }
        }
        if (root.primaryOn) primaryButton.forceActiveFocus()
        else cancelButton.forceActiveFocus()
    }
    function primary() {
        const v = root.view
        if (!v || !root.request) return
        if (v.kind === "pin") {
            root.problem = WebAuth.pinProblem(v, root.pinField.text, root.confirmField.text)
            if (root.problem) return
        }
        const names = root.request.userNames || []
        const call = WebAuth.primaryCall(v, root.chosen >= 0 ? names[root.chosen] : "", root.pinField.text)
        if (!call) return
        root.called(call[0])
        if (call[0] === "setSelectedAccount") root.request.setSelectedAccount(call[1])
        else if (call[0] === "setPin") root.request.setPin(call[1])
        else if (call[0] === "retry") root.request.retry()
    }
    // Cancel, Close or Escape: the page goes on without the key.
    onClosed: {
        if (!root.over && root.request) {
            root.over = true
            root.called("cancel")
            try { root.request.cancel() } catch (e) {}
        }
    }

    readonly property string site: root.request ? (root.request.relyingPartyId || "") : ""
    readonly property string title: {
        const v = root.view
        if (!v) return ""
        switch (v.kind) {
        case "account": return qsTr("Choose an account")
        case "pin": return v.reason === "Set" ? qsTr("Create a PIN for your security key")
                         : v.reason === "Change" ? qsTr("Change your security key's PIN")
                         : qsTr("Enter your security key's PIN")
        case "failed": return qsTr("Something went wrong")
        default: return qsTr("Use your security key")
        }
    }
    readonly property string body: {
        const v = root.view
        if (!v) return ""
        switch (v.kind) {
        case "account": return qsTr("Choose the account to sign in to %1 with.").arg(root.site)
        case "pin": return v.reason === "Challenge" ? qsTr("Enter the PIN for your security key to sign in to %1.").arg(root.site)
                         : v.reason === "Change" ? qsTr("Your security key needs a new PIN. Enter it twice.")
                         : qsTr("Your security key needs a PIN. Enter it twice.")
        case "failed": return root.failureText(v.failure)
        default: return v.touch ? qsTr("Touch your security key again to finish.")
                                : qsTr("Insert your security key and touch it to sign in to %1. Or cancel to choose another way to sign in.").arg(root.site)
        }
    }
    function failureText(f) {
        switch (f) {
        case "Timeout": return qsTr("Your security key didn't respond in time.")
        case "KeyNotRegistered": return qsTr("This security key isn't registered with %1. Try another one.").arg(root.site)
        case "KeyAlreadyRegistered": return qsTr("This security key is already registered with %1.").arg(root.site)
        case "SoftPinBlock": return qsTr("Your security key is locked because the wrong PIN was entered too many times. Remove it, insert it again and try again.")
        case "HardPinBlock": return qsTr("Your security key is locked because the wrong PIN was entered too many times. It has to be reset before it can be used.")
        case "AuthenticatorRemovedDuringPinEntry": return qsTr("Your security key was removed. Insert it and try again.")
        case "AuthenticatorMissingResidentKeys":
        case "AuthenticatorMissingUserVerification":
        case "AuthenticatorMissingLargeBlob":
        case "NoCommonAlgorithms": return qsTr("This security key doesn't support what %1 needs. Try another one.").arg(root.site)
        case "StorageFull": return qsTr("Your security key has no room for another passkey.")
        default: return qsTr("The request was cancelled.")
        }
    }
    readonly property string errorText: {
        const v = root.view
        if (!v || v.kind !== "pin") return ""
        if (root.problem === "short") return qsTr("Use at least %1 characters.").arg(v.minLength)
        if (root.problem === "mismatch") return qsTr("The PINs don't match.")
        switch (v.error) {
        case "WrongPin": return v.attempts >= 0 ? qsTr("That PIN isn't right. %n tries left.", "", v.attempts) : qsTr("That PIN isn't right.")
        case "InternalUvLocked": return qsTr("Your security key couldn't recognize you. Enter its PIN instead.")
        case "TooShort": return qsTr("Use at least %1 characters.").arg(v.minLength)
        case "InvalidCharacters": return qsTr("Your PIN contains characters that can't be used.")
        case "SameAsCurrentPin": return qsTr("Your new PIN has to be different from the current one.")
        default: return ""
        }
    }
    readonly property string primaryText: !root.view ? "" : root.view.primary === "retry" ? qsTr("Try again") : root.view.primary ? qsTr("Continue") : ""
    readonly property bool primaryOn: !root.view ? false : root.view.primary === "account" ? root.chosen >= 0
                                    : root.view.primary === "pin" ? root.pinField.text.length > 0 : root.view.primary === "retry"

    Column {
        id: content
        x: 24.67; y: 24.67; width: root.width - 49.33
        spacing: 12
        Item {
            width: parent.width; height: 31.33
            Text {
                width: parent.width - 40; height: parent.height
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: root.title
                font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Rectangle {
                id: hcFill1
                anchors.right: parent.right; width: 32; height: 31.33; radius: 4
                color: closeHover.hovered ? root.th.menuHover : "transparent"
                border.width: activeFocus ? 2 : 0; border.color: root.th.text
                activeFocusOnTab: true
                Keys.onReturnPressed: root.close()
                Keys.onSpacePressed: root.close()
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill1, root.th.textStrong) }
                HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.close() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Close")
                Accessible.onPressAction: root.close()
            }
        }
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            textFormat: Text.PlainText
            text: root.body
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.text
        }
        // The sign-in in the user's own browser (issue #402), while the
        // page waits for a key or after a failure.
        Text {
            id: browserLink
            visible: root.offerBrowser && !!root.view && (root.view.kind === "key" || root.view.kind === "failed")
            width: Math.min(implicitWidth, parent.width)
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: qsTr("Use a passkey from your browser or password manager")
            font.family: root.th.font; font.pixelSize: 14; font.underline: linkHover.hovered || browserLink.activeFocus
            color: root.th.brand
            activeFocusOnTab: true
            Keys.onReturnPressed: root.useBrowser()
            Keys.onSpacePressed: root.useBrowser()
            HoverHandler { id: linkHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.useBrowser() }
            Accessible.role: Accessible.Link
            Accessible.name: text
            Accessible.onPressAction: root.useBrowser()
            Rectangle {
                visible: browserLink.activeFocus
                anchors.fill: parent; anchors.margins: -2
                radius: 2; color: "transparent"
                border.width: 2; border.color: root.th.text
            }
        }
        // The accounts on the key (SelectAccount): a radio group. Tab
        // reaches each account, Space or Return chooses it, Up and Down
        // move to the one before or after and choose it.
        Column {
            visible: !!root.view && root.view.kind === "account"
            width: parent.width
            Repeater {
                id: accounts
                model: root.request && root.view && root.view.kind === "account" ? (root.request.userNames || []) : []
                delegate: Rectangle {
                    id: accountRow
                    required property string modelData
                    required property int index
                    function choose() { root.chosen = accountRow.index }
                    function step(by) {
                        const next = accounts.itemAt(accountRow.index + by)
                        if (!next) return
                        root.chosen = accountRow.index + by
                        next.forceActiveFocus()
                    }
                    width: parent ? parent.width : 0; height: 36; radius: 4
                    color: rowHover.hovered ? root.th.menuHover : "transparent"
                    border.width: activeFocus ? 2 : 0; border.color: root.th.text
                    activeFocusOnTab: true
                    Keys.onSpacePressed: accountRow.choose()
                    Keys.onReturnPressed: accountRow.choose()
                    Keys.onUpPressed: accountRow.step(-1)
                    Keys.onDownPressed: accountRow.step(1)
                    Rectangle {
                        x: 8; anchors.verticalCenter: parent.verticalCenter
                        width: 16; height: 16; radius: 8
                        color: "transparent"
                        border.color: root.chosen === accountRow.index ? root.th.brandFill : root.th.textSecondary; border.width: 1
                        Rectangle { visible: root.chosen === accountRow.index; anchors.centerIn: parent; width: 8; height: 8; radius: 4; color: root.th.brandFill }
                    }
                    Text {
                        x: 36; width: parent.width - 44; anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: accountRow.modelData
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.text
                    }
                    HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: accountRow.choose() }
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: accountRow.modelData
                    Accessible.checkable: true
                    Accessible.checked: root.chosen === accountRow.index
                    Accessible.onPressAction: accountRow.choose()
                    Accessible.onToggleAction: accountRow.choose()
                }
            }
        }
        // The PIN (CollectPin): one field for the key's PIN, two for a new one.
        component PinBox: Rectangle {
            id: box
            property alias input: input
            property string placeholder
            width: parent ? parent.width : 0; height: 32; radius: 4
            color: root.th.surface
            border.color: root.th.stroke; border.width: 0.67
            Rectangle {
                anchors.bottom: parent.bottom; anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 2; height: input.activeFocus ? 2 : root.th.tableBorder
                color: input.activeFocus ? root.th.brand : root.th.textSecondary
            }
            TextInput {
                id: input
                x: 12; width: parent.width - 24; height: 32
                verticalAlignment: TextInput.AlignVCenter
                echoMode: TextInput.Password
                font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(box, root.th.text)
                selectByMouse: true; clip: true
                activeFocusOnTab: true
                onAccepted: root.primary()
                Accessible.role: Accessible.EditableText
                Accessible.name: box.placeholder
                Accessible.passwordEdit: true
                Text {
                    visible: !input.text.length
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: box.placeholder
                    font: input.font; color: root.th.onFill(box, root.th.textSecondary)
                }
            }
        }
        PinBox {
            id: pinBox
            visible: !!root.view && root.view.kind === "pin"
            placeholder: root.view && root.view.pin === "new" ? qsTr("New PIN") : qsTr("PIN")
        }
        PinBox {
            id: confirmBox
            visible: !!root.view && root.view.pin === "new"
            placeholder: qsTr("Confirm the PIN")
        }
        Text {
            visible: root.errorText.length > 0
            width: parent.width
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: root.errorText
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.danger
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
        }
        Item { width: 1; height: 4 }
        Row {
            anchors.right: parent.right
            spacing: 8
            Rectangle {
                id: cancelButton
                width: 96; height: 31.33; radius: 4
                color: cancelHover.hovered ? root.th.menuHover : root.th.surface
                border.color: activeFocus ? root.th.text : root.th.stroke; border.width: activeFocus ? 2 : 0.67
                activeFocusOnTab: true
                Keys.onReturnPressed: root.close()
                Keys.onSpacePressed: root.close()
                Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(cancelButton, root.th.text) }
                HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.close() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Cancel")
                Accessible.onPressAction: root.close()
            }
            Rectangle {
                id: primaryButton
                visible: root.primaryText.length > 0
                width: Math.max(96, primaryLabel.implicitWidth + 24); height: 31.33; radius: 4
                color: !root.primaryOn ? root.th.bgDisabled : primaryHover.hovered ? root.th.brandHover : root.th.brandFill
                border.width: activeFocus ? 2 : 0; border.color: root.th.text
                // (Off until it can act, as a disabled Fluent button: out of
                // the Tab order, shown as unavailable to screen readers, and
                // its keys and press action do nothing.)
                enabled: root.primaryOn
                activeFocusOnTab: root.primaryOn
                Keys.onReturnPressed: if (root.primaryOn) root.primary()
                Keys.onSpacePressed: if (root.primaryOn) root.primary()
                Text {
                    id: primaryLabel
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: root.primaryText
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: root.th.onFill(primaryButton, root.primaryOn ? root.th.textOnBrand : root.th.disabled)
                }
                HoverHandler { id: primaryHover; cursorShape: root.primaryOn ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: root.primaryOn; onTapped: root.primary() }
                Accessible.role: Accessible.Button
                Accessible.name: root.primaryText
                Accessible.onPressAction: if (root.primaryOn) root.primary()
            }
        }
    }
}
