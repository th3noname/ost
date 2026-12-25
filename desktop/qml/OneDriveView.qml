pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import com.ost.desktop
import "onedrive_layout.mjs" as Od
import "onedrive_place.mjs" as Place

// The OneDrive app, laid out as Teams desktop's (measured at 1x): a
// 280 px pane with "OneDrive", Create or upload, and the views (Home,
// My files, Shared, Favorites, Libraries, Recycle bin, Browse files by
// People / Meetings / Media);
// the content shows the view's title and a white card with the files
// table (Name, Modified, Modified By, File size, Sharing). Libraries are
// your teams' SharePoint document libraries.
// Narrower than 1024 (a 946 wide window), OneDrive leaves the pane out and
// the files start at the left (onedrive_layout.mjs, TASK-0402).
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The backend's drive_json, parsed: what the backend loaded last, for
    /// whichever OneDrive asked (the main window's or OneDrive's own
    /// window). This view keeps the answers to its own requests.
    property var feed: ({})
    /// What this view shows (the backend's answer to its last request).
    property var driveData: ({})
    /// The place this view asked for last ({view, drive_id, item_id}), and
    /// whether its answer is still to come.
    property var asked: null
    property bool pending: false
    /// The backend serves one OneDrive place at a time, and its reloads
    /// (after an upload, a delete or a column filter) and errors belong to
    /// the place asked for last: the views share who that was
    /// (onedrive_place.mjs).
    readonly property int placeToken: Place.newToken()
    function samePlace(a, b) { return !!a && !!b && a.view === b.view && (a.drive_id || "") === (b.drive_id || "") && (a.item_id || "") === (b.item_id || "") }
    function inUse() { const w = root.Window.window; return visible && !!w && w.visible && w.active }
    /// The column filters this view's place is shown with (Filter by); an
    /// answer for the place with other filters isn't this view's.
    property var wantFilters: []
    function isAnswer(f) { return Place.answers(f, asked, wantFilters) }
    function request(v, d, i) {
        const next = { view: v, drive_id: d || "", item_id: i || "" }
        // The same place again keeps its column filters (another place
        // starts without, as OneDrive's).
        const keep = samePlace(next, asked) ? wantFilters.slice() : []
        // (Another view asked last: the backend's filters may be its.)
        const otherServed = Place.owner() !== 0 && Place.owner() !== placeToken
        asked = next
        wantFilters = keep
        // The backend's answer for this place is in already (the other
        // window's): show it while it loads again (an unchanged answer
        // doesn't come back as a change).
        if (isAnswer(feed || {})) driveData = feed
        pending = true
        Place.asked(placeToken)
        load(v, d || "", i || "")
        // After another view's place the backend has dropped this view's
        // filters, or kept the other view's on the same folder: set this
        // view's (none included; it loads the place again with them).
        if (otherServed && (keep.length || v === "folder")) Backends.files.driveSetFilters(JSON.stringify(keep))
    }
    onFeedChanged: {
        const f = feed || {}
        if (!asked) return
        // (A failure names its place and filters too, so another view's
        // late error never replaces this view's files.)
        if (isAnswer(f)) {
            pending = false
            // A fresh answer for the place shown (from its kept listing,
            // TASK-0470) keeps where you scrolled to.
            const flick = samePlace(driveData, f) && !root.spartan ? perfFlick() : null
            const y = flick ? flick.contentY : 0
            driveData = f
            if (flick && y > 0) Qt.callLater(() => { flick.contentY = Math.min(y, Math.max(0, flick.contentHeight - flick.height)) })
            return
        }
        // Another view's place came in: while this view is the one in use,
        // it asks for its own again.
        if (Place.owner() !== placeToken && inUse()) claim()
    }
    /// The window you turn to asks for its own place again, unless it was
    /// the last to ask, with its column filters (the backend drops them
    /// when it moves to another place).
    function claim() {
        if (!asked || Place.owner() === placeToken) return
        request(asked.view, asked.drive_id, asked.item_id)
        // An open Filter by pane asks for its options again, for this folder.
        filterPane.reload()
    }
    /// Before asking the backend about the place it serves (column
    /// filters), make it this view's.
    function own() { claim() }
    onVisibleChanged: if (visible) claim()
    Connections {
        target: root.Window.window
        function onActiveChanged() { if (root.inUse()) root.claim() }
    }
    /// OneDrive's pane shows from 1024 wide.
    readonly property bool navShown: Od.navShown(width)
    property bool busy: false
    property string userName: ""
    signal load(string view, string driveId, string itemId)
    signal download(string itemJson)
    signal upload(string driveId, string folderId, string paths)
    /// This view's uploads (the host passes it to filesBackend.uploadTo),
    /// so a pop-out's notices stay in the pop-out.
    readonly property string uploadTag: "onedrive-" + Math.floor(Math.random() * 1e9)
    signal newFolder(string driveId, string parentId, string name)
    signal remove(string driveId, string itemId)
    signal favorite(string driveId, string itemId, bool on)
    signal restore(string ids)
    signal purge(string ids)
    readonly property alias fileActions: actions
    /// Browse files by People: the person picked.
    property string person: ""
    /// Their object id (two people can share a name).
    property string personId: ""

    property string view: "recent"
    /// Shared's tab: "with" (With you) or "by" (By you).
    property string sharedTab: "with"
    /// Home's and Shared's filter pills picked (OneDrive's filter ids:
    /// "Word", "Pdf", "Folder", "Fluid", "Hidden", …; none is All), and the
    /// "Filter by name or person" text.
    property var pills: []
    property string nameFilter: ""
    /// OneDrive's own list (Home, Shared, a person's files): Name with the
    /// place line under it, OneDrive's responsive columns, 56 tall rows.
    /// In your OneDrive (My files or one of its folders).
    readonly property bool inMyFiles: view === "folder" && trail.length > 0 && trail[0].name === qsTr("My files")
    readonly property bool spartan: view === "recent" || view === "shared" || (view === "people" && !!person)
    readonly property bool byYou: view === "shared" && sharedTab === "by"
    /// Folders opened from My files or a library: [{name, drive_id, item_id}].
    property var trail: []
    readonly property var here: trail.length ? trail[trail.length - 1] : { name: "", drive_id: "", item_id: "" }
    readonly property var items: view === "people"
        ? ((driveData.people || []).find(p => personId ? p.id === personId : p.name === person) || { items: [] }).items
        : driveData.items || []
    readonly property var deleted: driveData.deleted || []
    // Filter by (TASK-0236): the folder's column filters as the backend
    // applied them ([{field: "Modified"|"Editor", values, labels}]).
    readonly property var filters: view === "folder" ? (driveData.filters || []) : []
    function filterOf(field) { return filters.find(f => f.field === field) || { field: field, values: [], labels: [] } }
    function setFilter(field, values, labels) {
        const out = filters.filter(f => f.field !== field)
        if (values.length) out.push({ field: field, values: values, labels: labels })
        applyFilters(out)
    }
    /// The folder's column filters set to `list` (the backend loads the
    /// place again with them).
    function applyFilters(list) {
        own()
        wantFilters = list
        pending = true
        // (The backend's last answer may be it already: an unchanged
        // answer doesn't come back as a change.)
        if (isAnswer(feed || {})) driveData = feed
        Backends.files.driveSetFilters(JSON.stringify(list))
    }
    function removeFilterValue(field, value) {
        const f = filterOf(field)
        const i = f.values.indexOf(value)
        setFilter(field, f.values.filter((v, j) => j !== i), (f.labels || []).filter((v, j) => j !== i))
    }
    readonly property var people: driveData.people || []
    /// Shared and a person's page list Date shared and Shared by.
    readonly property bool sharedView: view === "shared" || view === "people"
    readonly property var libraries: driveData.libraries || []
    readonly property bool canWrite: view === "folder"
    /// Which list shows the items: the files table, the tiles or the
    /// spartan list (Home, Shared); the others build no rows (TASK-0470).
    readonly property bool tableShown: !spartan && view !== "libraries" && view !== "recycle" && (view !== "people" || !!person)
    readonly property bool tilesShown: listView === "tiles" && view === "folder"
    readonly property bool filesShown: tableShown && !tilesShown
    /// In a subfolder Teams puts the folder's own command bar on the top
    /// line, the trail under it (68 lower) and the list at 144.67.
    readonly property bool sub: view === "folder" && trail.length > 1
    readonly property var hereItem: sub && driveData.here && driveData.here.id === here.item_id ? driveData.here : null

    function open(v) {
        view = v; trail = []; person = ""; personId = ""; selectedIds = []
        pills = []; nameFilter = ""; sharedTab = "with"
        request(v === "myfiles" ? "folder" : v, "", "")
        if (v === "myfiles") { view = "folder"; trail = [{ name: qsTr("My files"), drive_id: "", item_id: "" }] }
    }
    function openFolder(name, driveId, itemId) {
        view = "folder"
        trail = trail.concat([{ name: name, drive_id: driveId, item_id: itemId }])
        request("folder", driveId, itemId)
    }
    function back(i) {
        trail = trail.slice(0, i + 1)
        request("folder", here.drive_id, here.item_id)
    }
    readonly property string title: ({ recent: qsTr("Home"), shared: qsTr("Shared"), libraries: qsTr("Libraries"), favorites: qsTr("Favorites"),
        recycle: qsTr("Recycle bin"), meetings: qsTr("Meetings"), media: qsTr("Media"), people: person || qsTr("People") })[view]
        || (trail.length ? trail[0].name : qsTr("My files"))
    Component.onCompleted: { open("recent"); actions.loadQuickAccess() }

    // Teams' OneDrive list colours.
    readonly property color ink: root.th.pick("#616161", "#D6D6D6", "#FFFFFF")
    readonly property color strong: root.th.pick("#424242", "#D6D6D6")
    readonly property color accent: root.th.pick("#5B5FC7", "#7F85F5")
    readonly property color hairline: root.th.pick("#F0F0F0", "#3D3D3D")
    readonly property color selectedFill: root.th.pick("#E9EAF6", "#2B2C3F", "#000000")
    readonly property var favoriteIds: driveData.favorite_ids || []

    /// Sort ▾ and the column headers (OneDrive's: Type, Name, Modified,
    /// Modified By, File size; folders stay first), and the view switch
    /// (List, Compact List, Tiles). Both last for the session.
    property string sortField: ""
    property bool sortAsc: true
    /// Shared ▸ With you's column menus (OneDrive sorts by Date shared,
    /// newer to older, until another is picked): "name", "shared", "by".
    property string sharedSortField: "shared"
    property bool sharedSortAsc: false
    function sharedSorted(list) {
        if (view !== "shared" || byYou || (sharedSortField === "shared" && !sharedSortAsc)) return list
        const key = it => sharedSortField === "name" ? String(it.title || it.name || "").toLowerCase()
                        : sharedSortField === "by" ? String(it.modified_by || "").toLowerCase() : String(it.shared || "")
        const out = list.map((it, i) => ({ it: it, i: i }))
        out.sort((a, b) => {
            var x = key(a.it), y = key(b.it)
            var c = x === y ? 0 : sharedSortField === "shared" ? (x < y ? -1 : 1) : x.localeCompare(y)
            return (sharedSortAsc ? c : -c) || a.i - b.i
        })
        return out.map(o => o.it)
    }
    property string listView: "list"
    // OneDrive's filter pills (its filterPivots): which rows each keeps, by
    // OneDrive's type for the file (Visualization.Type) or its extension.
    function pillMatches(id, it) {
        const t = it.vis_type || "", k = String(it.kind || "").toLowerCase()
        switch (id) {
        case "Folder": return t === "Folder" || !!it.is_folder
        case "FluidNote": return t === "OneNote" || t === "OneNoteFluid" || t === "FluidNote" || k === "one"
        case "GenericList": return t === "Lists" || t === "SharePointList" || t === "GenericList"
        case "Fluid": return t === "Fluid" || k === "loop"
        case "Image": return t === "Image"
        case "Markdown": return k === "md"
        case "Html": return k === "html" || k === "htm"
        case "Agent": return k === "agent"
        case "Hidden": return !!it.hidden
        default: return t === id
        }
    }
    function filterRows(list) {
        let out = list
        const hiddenOnly = pills.indexOf("Hidden") >= 0
        out = out.filter(it => !!it.hidden === hiddenOnly)
        const types = pills.filter(p => p !== "Hidden")
        if (types.length) out = out.filter(it => types.some(p => pillMatches(p, it)))
        const q = nameFilter.trim().toLowerCase()
        if (q) out = out.filter(it => [it.title || it.name, it.owner, it.modified_by, it.activity && Od.activityInColumn(view, it.activity.type) ? it.activity.text : ""]
                                        .some(x => String(x || "").toLowerCase().indexOf(q) >= 0))
        return out
    }
    function togglePill(id) {
        if (!id) { pills = []; return }
        const i = pills.indexOf(id)
        pills = i >= 0 ? pills.filter(p => p !== id) : pills.concat([id])
    }
    readonly property var shown: {
        // Home and Shared filter first (pills, the filter box); any Sort
        // picked then applies as everywhere.
        const base = spartan && view !== "people" ? sharedSorted(filterRows(items)) : items
        // (Shared ▸ With you sorts by its own column menus only.)
        if (!sortField || view === "shared" && !byYou) return base
        const key = it => sortField === "size" ? (it.is_folder ? it.child_count || 0 : it.size || 0)
                        : sortField === "kind" ? String(it.kind || "") : String(it[sortField] || "").toLowerCase()
        const out = base.slice()
        out.sort((a, b) => {
            if (a.is_folder !== b.is_folder) return a.is_folder ? -1 : 1
            var x = key(a), y = key(b)
            var c = typeof x === "number" ? x - y : x < y ? -1 : x > y ? 1 : 0
            return sortAsc ? c : -c
        })
        return out
    }
    /// OneDrive's responsive columns (onedrive_layout.mjs): the files
    /// table's [DocIcon, Name, Modified, Modified By, File size, Sharing,
    /// Activity] and Home's and Shared's [Name, date, person, Activity] for
    /// a grid `t` wide; 0 for a dropped column.
    function responsiveWidths(t) { return Od.responsiveWidths(t) }
    function spartanWidths(t) { return Od.spartanWidths(t) }
    /// Words of the Name cell's line at narrow widths (OneDrive's).
    readonly property var metaWords: ({ opened: qsTr("Opened %1"), sharedBy: qsTr("Shared by %1"), dateBy: qsTr("%1 by %2"), modifiedBy: qsTr("Modified by %1") })
    /// OneDrive's brand icon "copilot" at 20 px (its type menus' Agent):
    /// the colour Copilot mark in every root.th.
    readonly property string agentIconUrl: "https://res.public.onecdn.static.microsoft/files/sp-client/odsp-media-5cc1cecc/images/copilot/svg/copilot_v2/ic_fluent_copilot_v2_20_color.svg"
    /// Column widths you set (Column settings ▸ Widen / Narrow, or a drag):
    /// Teams keeps them on this device for each library's view, by the
    /// column's name (OneDrive's spcolumnsize-unsaved-{view} in the page's
    /// local storage). OST keeps them in the device setting
    /// "oneDriveColumnWidths" by library.
    property var allColumnWidths: {
        try { return JSON.parse(Backends.settings.setting("oneDriveColumnWidths") || "{}") } catch (e) { return {} }
    }
    readonly property var columnWidths: allColumnWidths[here.drive_id || "me"] || ({})
    function colLabel(k) { return ({ name: "Name", modified: "Modified", modified_by: "Modified By", size: "File size", sharing: "Sharing", activity: "Activity" })[k] || k }
    function setColumnWidth(k, px) {
        const drive = here.drive_id || "me"
        if (!drive) return
        const all = Object.assign({}, allColumnWidths)
        all[drive] = Object.assign({}, all[drive] || {})
        all[drive][colLabel(k)] = String(px)
        allColumnWidths = all
        Backends.settings.setSetting("oneDriveColumnWidths", JSON.stringify(all))
    }
    /// Widen / Narrow: the column's width (whole pixels) ± 32.
    function resizeColumn(k, wider) { setColumnWidth(k, Math.floor(table.w(k)) + (wider ? 32 : -32)) }
    readonly property var sortFields: [{ key: "kind", label: qsTr("Type") }, { key: "name", label: qsTr("Name") }, { key: "modified", label: qsTr("Modified") },
                                       { key: "modified_by", label: qsTr("Modified By") }, { key: "size", label: qsTr("File size") }]
    function sortMenuItems() {
        return sortFields.map(f => ({ label: f.label, checked: sortField === f.key })).concat([{ separator: true },
            { label: qsTr("Ascending"), checked: !!sortField && sortAsc }, { label: qsTr("Descending"), checked: !!sortField && !sortAsc }])
    }
    function pickSort(label) {
        const f = sortFields.find(x => x.label === label)
        if (f) { sortField = f.key; return }
        if (!sortField) sortField = "name"
        sortAsc = label === qsTr("Ascending")
    }
    readonly property var viewItems: [{ label: qsTr("List"), icon: "list-16", checked: listView === "list" },
                                      { label: qsTr("Compact List"), icon: "text-align-left-16", checked: listView === "compact" },
                                      { label: qsTr("Tiles"), icon: "grid-16", checked: listView === "tiles" }]
    function toggleDetails(it) {
        if (details.visible) { details.item = null; details.folder = null; return }
        if (it) details.item = it
        else { details.item = null; details.folder = { name: root.view === "folder" ? root.here.name : root.title, drive_id: root.here.drive_id, item_id: root.here.item_id } }
    }

    /// The rows picked with their selection circles (ids); a reload keeps
    /// those still there, so another folder starts with none.
    property var selectedIds: []
    readonly property var selection: items.filter(i => selectedIds.indexOf(i.id) >= 0)
    onItemsChanged: selectedIds = selectedIds.filter(id => items.some(i => i.id === id))
    function toggle(it) {
        const on = selectedIds.indexOf(it.id) < 0
        selectedIds = on ? selectedIds.concat([it.id]) : selectedIds.filter(i => i !== it.id)
        if (on) actions.prefetchSharing(it)
    }
    function selectOnly(it) { selectedIds = [it.id]; actions.prefetchSharing(it) }
    // The Details pane follows the selected item.
    onSelectionChanged: if (details.item && selection.length === 1 && selection[0].id !== details.item.id) details.item = selection[0]

    // File pictures for Tiles and For you (Graph's "medium"): each answer
    // reaches only the tiles showing that file (ThumbFeed, TASK-0470).
    ThumbFeed { id: thumbFeed; size: "medium" }
    function thumbNow(id) { return thumbFeed.now(id) }
    function watchThumb(it, set) { return thumbFeed.watch(it, set) }
    // --drive-perf-test (TASK-0470): tiles built, thumbnails asked for and
    // the GUI time their answers took; the list or tiles shown; a file's
    // picture.
    property int perfTilesBuilt: 0
    readonly property int perfThumbAsks: thumbFeed.asks
    readonly property real perfThumbGuiMs: thumbFeed.guiMs
    function perfFlick() { return listView === "tiles" && view === "folder" ? tiles : files }
    function perfThumb(id) { return thumbFeed.now(id) }
    // A coloured folder: OneDrive's shades in place of the yellow folder
    // drawing's (front gradient, back, its dark stop).
    function folderSwaps(code) {
        if (!code || code === "0") return ({})
        const c = actions.colorFor(code).shades
        return { "#FFDD57": c[3], "#F7AB40": c[4], "#D48300": c[1], "#C77B00": c[1], "#BA7300": c[2] }
    }
    function badge(kind) {
        const k = String(kind || "").toLowerCase()
        return ["doc", "docx"].indexOf(k) >= 0 ? "ft-docx-20" : ["xls", "xlsx"].indexOf(k) >= 0 ? "ft-xlsx-20"
             : ["ppt", "pptx"].indexOf(k) >= 0 ? "ft-pptx-20" : k === "pdf" ? "ft-pdf-20" : ""
    }
    // OneDrive's file size wording (FileActions.sizeText).
    function size(n) { return actions.sizeText(n) }
    function itemCount(n) { return n === 1 ? qsTr("1 item") : qsTr("%1 items").arg(n || 0) }
    function fileIcon(kind) { return actions.fileIcon(kind) }
    // The selection bar's Open: the file's app icon for Office files,
    // OneDrive's OpenFile glyph otherwise.
    function openIcon(kind) {
        const k = String(kind || "").toLowerCase()
        return ["doc", "docx"].indexOf(k) >= 0 ? "ft-docx-20" : ["xls", "xlsx"].indexOf(k) >= 0 ? "ft-xlsx-20"
             : ["ppt", "pptx"].indexOf(k) >= 0 ? "ft-pptx-20" : k === "pdf" ? "ft-pdf-20" : "open-16"
    }
    // The Activity column's glyph (OneDrive: Edit, Comment, Reply, Share,
    // Accounts, Groupedlist).
    function activityIcon(kind) { return actions.activityIcon(kind) }
    function ago(t) {
        if (!t) return ""
        const d = new Date(t), s = (Date.now() - d) / 1000
        if (s < 60) return qsTr("Just now")
        if (s < 3600) return qsTr("%1 minutes ago").arg(Math.floor(s / 60))
        if (s < 86400) return qsTr("%1 hours ago").arg(Math.floor(s / 3600))
        if (s < 172800) return qsTr("Yesterday")
        return root.th.fmtDate(d, "MMMM d")
    }
    function iconFor(it) {
        if (it.is_folder) return "folder-20-filled"
        if (["png", "jpg", "jpeg", "gif", "bmp", "webp", "heic"].indexOf(it.kind) >= 0) return "image-20"
        return "document-20"
    }

    Rectangle { anchors.fill: parent; color: root.th.pane }

    // The left pane (from 1024 wide, as OneDrive's)
    Item {
        id: pane
        visible: root.navShown
        width: Od.NAV_WIDTH; height: parent.height
        Text {
            x: 24; y: 31
            text: qsTr("OneDrive")
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            color: root.th.text
        }
        Rectangle {
            id: createButton
            x: 16; y: 80; width: 157; height: 32; radius: root.th.radius
            color: cbh.hovered ? root.th.brandHover : root.th.brandFill
            Row {
                anchors.centerIn: parent; spacing: 8
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "add-20"; size: 20; color: root.th.onFill(createButton, "white") }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Create or upload"); color: root.th.onFill(createButton, "white"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
            }
            HoverHandler { id: cbh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: createMenu.open() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Create or upload")
            // Teams' Create or upload (TASK-0638): Folder | Files upload,
            // Folder upload | the new file types (CreateFiles.qml).
            MenuPopup {
                id: createMenu
                y: parent.height + 4
                items: createFiles.items
                // Outside a folder (Home, Shared, ...) it goes into My files, as in Teams.
                onPicked: i => {
                    if (!root.canWrite) root.open("myfiles")
                    createFiles.pick(i)
                }
            }
        }
        Column {
            x: 8; y: 137; width: parent.width - 32
            Repeater {
                model: [
                    { key: "recent", label: qsTr("Home"), icon: "home-20" },
                    { key: "myfiles", label: qsTr("My files"), icon: "folder-20" },
                    { key: "shared", label: qsTr("Shared"), icon: "people-20" },
                    { key: "favorites", label: qsTr("Favorites"), icon: "star-20" },
                    { key: "libraries", label: qsTr("Libraries"), icon: "library-20" },
                    { key: "recycle", label: qsTr("Recycle bin"), icon: "delete-20" }
                ]
                NavRow {}
            }
            Item { width: 1; height: 16 }
            Text { x: 16; height: 36; verticalAlignment: Text.AlignVCenter; text: qsTr("Browse files by"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.text }
            Repeater {
                model: [
                    { key: "people", label: qsTr("People"), icon: "people-20" },
                    { key: "meetings", label: qsTr("Meetings"), icon: "calendar-ltr-20" },
                    { key: "media", label: qsTr("Media"), icon: "image-20" }
                ]
                NavRow {}
            }
            Item { width: 1; height: 16 }
            Text { x: 16; text: qsTr("Quick access"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.text }
            Item { width: 1; height: 6 }
            // Teams' Quick access: pinned libraries, then the ones used
            // lately; the text only while there are none.
            Text {
                visible: actions.quickAccess.length === 0
                x: 16; width: parent.width - 16; wrapMode: Text.Wrap
                text: qsTr("As you open files from shared libraries, they'll appear in this Quick access list.")
                font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textStrong
            }
            Repeater {
                model: actions.quickAccess
                QuickRow {}
            }
        }
    }

    /// A Quick access library: its 20 px tile, the name, and a pin at the
    /// right on hover (solid, and always shown, once pinned).
    component QuickRow: Rectangle {
        id: qr
        required property var modelData
        readonly property bool sel: root.view === "folder" && root.trail.length > 0 && !!modelData.drive_id && root.trail[0].drive_id === modelData.drive_id
        width: parent.width + 16; height: 36; radius: root.th.radius
        color: sel ? root.th.selected : qh.hovered ? root.th.rowHover : "transparent"
        Rectangle { visible: qr.sel; x: -8; width: 3; height: 20; radius: 1.5; anchors.verticalCenter: parent.verticalCenter; color: root.th.brand }
        SiteTile { x: 16; anchors.verticalCenter: parent.verticalCenter; acronym: qr.modelData.acronym; tint: qr.modelData.color }
        Text {
            x: 44; width: parent.width - 44 - 36; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: qr.modelData.label; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: qr.sel ? Font.DemiBold : Font.Normal; color: root.th.onFill(qr, root.th.text)
        }
        HoverHandler { id: qh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: if (qr.modelData.drive_id) { root.trail = []; root.openFolder(qr.modelData.label, qr.modelData.drive_id, "") } }
        Accessible.role: Accessible.Button
        Accessible.name: modelData.label
        Rectangle {
            id: hcFill1
            visible: qh.hovered || qr.modelData.pinned
            x: parent.width - 32; width: 24; height: 24; radius: 4; anchors.verticalCenter: parent.verticalCenter
            color: qph.hovered ? root.th.pick("#E0E0E0", "#3D3D3D", "#1AEBFF") : "transparent"
            FluentIcon { anchors.centerIn: parent; name: qr.modelData.pinned ? "pin-16-filled" : "pin-16"; size: 16; color: root.th.onFill(hcFill1, root.ink) }
            HoverHandler { id: qph; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: actions.pinLibrary(qr.modelData, !qr.modelData.pinned) }
            ToolTip.visible: qph.hovered; ToolTip.delay: 300
            ToolTip.text: (qr.modelData.pinned ? qsTr("Unpin %1 from Quick access") : qsTr("Pin %1 to Quick access")).arg(qr.modelData.label)
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Pin to Quick access")
        }
    }

    component NavRow: Rectangle {
        id: nr
        required property var modelData
        readonly property bool sel: root.view === modelData.key || (modelData.key === "myfiles" && root.view === "folder" && root.trail.length && root.trail[0].name === qsTr("My files"))
            || (modelData.key === "libraries" && root.view === "folder" && root.trail.length && root.trail[0].name !== qsTr("My files")
                && !actions.quickAccess.some(q => q.drive_id && q.drive_id === root.trail[0].drive_id))
        width: parent.width + 16; height: 36; radius: root.th.radius
        color: sel ? root.th.selected : nh.hovered && !modelData.off ? root.th.rowHover : "transparent"
        opacity: modelData.off ? 0.45 : 1
        Rectangle { visible: nr.sel; x: -8; width: 3; height: 20; radius: 1.5; anchors.verticalCenter: parent.verticalCenter; color: root.th.brand }
        FluentIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: nr.sel && nr.modelData.key === "recent" ? "home-20-filled" : nr.sel && nr.modelData.key === "myfiles" ? "folder-20-filled" : nr.modelData.icon; size: 20; color: root.th.onFill(nr, nr.sel ? root.th.text : root.th.textStrong) }
        Text { x: 44; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: nr.modelData.label; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: nr.sel ? Font.DemiBold : Font.Normal; color: root.th.onFill(nr, root.th.text) }
        HoverHandler { id: nh; cursorShape: nr.modelData.off ? Qt.ArrowCursor : Qt.PointingHandCursor }
        TapHandler { enabled: !nr.modelData.off; onTapped: root.open(nr.modelData.key) }
        Accessible.role: Accessible.Button
        Accessible.name: modelData.off ? qsTr("%1 (not available in OST yet)").arg(modelData.label) : modelData.label
    }

    // Content: from 16 right of the pane (of the left edge without it) to
    // 24 short of the right edge, so the card ends 40 from it as
    // OneDrive's does (its 14 px scroll bar and 26).
    Item {
        id: content
        anchors { left: root.navShown ? pane.right : parent.left; leftMargin: Od.CARD_LEFT; right: parent.right; rightMargin: Od.CARD_RIGHT - 16; top: parent.top; bottom: parent.bottom }
        // Files dragged from the desktop onto a folder's list upload there
        // (Teams shows no drop mark of its own: the system's copy cursor).
        DropArea {
            anchors.fill: parent
            enabled: root.canWrite
            onEntered: drag => { if (!drag.hasUrls) drag.accepted = false; else drag.acceptProposedAction() }
            onDropped: drop => { if (drop.hasUrls && root.dropUpload(drop.urls)) drop.acceptProposedAction() }
        }
        // Title, or the folder trail.
        Row {
            visible: (root.selection.length === 0 || root.sub) && root.view !== "recent" && root.view !== "shared"
            x: root.view === "people" && !root.person ? 16 : 4; y: root.sub ? 98 : 30; spacing: 4
            Repeater {
                model: root.view === "folder" ? root.trail : [{ name: root.title }]
                Row {
                    id: crumb
                    required property var modelData
                    required property int index
                    spacing: 4
                    // Teams: the folders above are 400, the one you're in 600,
                    // with a 12 px chevron (#424242) 4 either side.
                    FluentIcon { visible: crumb.index > 0; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: root.strong }
                    Text {
                        textFormat: Text.PlainText
                        text: crumb.modelData.name
                        font.family: root.th.font; font.pixelSize: 18
                        font.weight: crumb.index === (root.view === "folder" ? root.trail.length - 1 : 0) ? Font.DemiBold : Font.Normal
                        color: crumb.index === (root.view === "folder" ? root.trail.length - 1 : 0) ? root.th.text : root.th.textSecondary
                        HoverHandler { cursorShape: root.view === "folder" && crumb.index < root.trail.length - 1 ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        TapHandler { enabled: root.view === "folder" && crumb.index < root.trail.length - 1; onTapped: root.back(crumb.index) }
                    }
                }
            }
        }
        // A subfolder's own commands, with nothing selected: Share, Copy
        // link, Download and Open in OneDrive (Teams' bar, without its card).
        Row {
            id: folderBar
            visible: root.selection.length === 0 && !!root.hereItem
            x: 10; y: 26; spacing: 4
            readonly property var commands: {
                const it = root.hereItem, L = []
                if (!it) return L
                if (it.sp_item) L.push({ label: qsTr("Share"), icon: "share-16" })
                if (it.sp_item || it.web_url) L.push({ label: qsTr("Copy link"), icon: "link-16" })
                if (root.inMyFiles) L.push({ copilot: true })
                if (it.sp_item) L.push({ label: qsTr("Download"), icon: "arrow-download-16" })
                if (it.web_url) L.push({ label: /-my\.sharepoint\.com/.test(it.sp_site || it.web_url) ? qsTr("Open in OneDrive") : qsTr("Open in SharePoint"), icon: "cloud-16" })
                return L
            }
            Repeater {
                model: folderBar.commands
                Item {
                    id: fbCmd
                    required property var modelData
                    width: fbCmd.modelData.copilot ? fbCopilot.width : fbBar.width; height: 32
                    BarCommand { id: fbBar; visible: !fbCmd.modelData.copilot; label: fbCmd.modelData.label || ""; icon: fbCmd.modelData.icon || ""; tip: fbCmd.modelData.label || ""; onClicked: actions.actMany([root.hereItem], fbCmd.modelData.label) }
                    CopilotCommand { id: fbCopilot; visible: !!fbCmd.modelData.copilot && root.copilotAllowed }
                }
            }
        }
        // My files' own header (no folder picked): Copilot ▾ 206 from the
        // title, as OneDrive's command bar starts there.
        CopilotCommand {
            visible: root.copilotAllowed && root.selection.length === 0 && root.view === "folder" && !root.hereItem && root.inMyFiles
            x: 210; y: 26
        }
        // Sort ▾, the view switch and Details at the title's right.
        Row {
            visible: root.selection.length === 0 && root.view === "folder"
            anchors.right: parent.right; anchors.rightMargin: 16 + 6
            y: 26; spacing: 4
            ViewControls {}
        }
        // The Details pane (Teams': 304 wide at the list's right, under the
        // command bar).
        DetailsPane {
            id: details
            visible: !!item || !!folder
            x: card.x + card.width + 2; y: card.y; width: 304; height: root.view === "recent" ? content.height - card.y - 16 : card.height
            item: null
            actions: actions
            onDismissed: { item = null; folder = null }
        }
        // With rows selected, Teams' command bar takes the title's place: a
        // white card (52 tall, radius 12, shadow 8) with the selection's
        // commands from 10 in, and "✕ n selected" at the right.
        FluentSurface {
            id: selBar
            visible: root.selection.length > 0
            x: 0; y: 16; width: parent.width - 16; height: 52
            radius: 12; depth: 8; color: root.th.surface
            readonly property var one: root.selection.length === 1 ? root.selection[0] : null
            readonly property bool fav: !!one && actions.isFavorite(one)
            // One file: Open ▾, Share, Copy link, Delete, ···; one folder: the
            // same without Open; several: Delete, Add to favorites, Download, ···.
            readonly property var commands: {
                const it = one, L = []
                if (it) {
                    if (!it.is_folder) L.push({ label: qsTr("Open"), icon: root.openIcon(it.kind), chevron: true })
                    if (it.sp_item) L.push({ label: qsTr("Share"), icon: "share-16" })
                    if (it.sp_item || it.web_url) L.push({ label: qsTr("Copy link"), icon: "link-16" })
                    if (root.canWrite) L.push({ label: qsTr("Delete"), icon: "delete-16" })
                } else {
                    if (root.canWrite) L.push({ label: qsTr("Delete"), icon: "delete-16" })
                    if (actions.canFavoriteMany(root.selection)) L.push({ label: qsTr("Add to favorites"), icon: "star-16" })
                    L.push({ label: qsTr("Download"), icon: "arrow-download-16" })
                }
                if (more.length) L.push({ label: "", tip: qsTr("More"), icon: "more-horizontal-16" })
                return L
            }
            // ···: the rest of the item's menu (Teams: Add to favorites, Add
            // shortcut, Download, Duplicate, Move to, Copy to, Rename, Open in
            // OneDrive, Version history; several: Duplicate, Move to, Copy to).
            readonly property var more: {
                const it = one, L = []
                const sp = root.selection.every(i => !!i.sp_item)
                if (it) {
                    if (fav || actions.canFavorite(it)) L.push({ label: fav ? qsTr("Remove from favorites") : qsTr("Add to favorites"), icon: "star-16" })
                    L.push({ label: qsTr("Download"), icon: "arrow-download-16" })
                }
                if (root.canWrite && sp) L.push({ label: qsTr("Duplicate"), icon: "add-square-16" })
                if (root.canWrite && sp) L.push({ label: qsTr("Move to"), icon: "folder-arrow-right-16" })
                if (sp) L.push({ label: qsTr("Copy to"), icon: "copy-16" })
                if (it && root.canWrite) L.push({ label: qsTr("Rename"), icon: "rename-16" })
                if (it && it.web_url) L.push({ label: /-my\.sharepoint\.com/.test(it.sp_site || it.web_url) ? qsTr("Open in OneDrive") : qsTr("Open in SharePoint"), icon: "cloud-16" })
                if (it && !it.is_folder && it.sp_item) L.push({ label: qsTr("Version history"), icon: "history-16" })
                return L
            }
            function run(label) {
                openMenu.close(); moreMenu.close()
                // The menus hang under their buttons: Open's from its left
                // (+4), ···'s right edge 4 inside its own.
                if (label === qsTr("Open") && !one) return
                if (label === qsTr("Open")) { openMenu.x = cmdRow.x + cmds.itemAt(0).x + 4; openMenu.items = actions.itemsFor(one)[0].submenu; openMenu.open(); return }
                if (label === "") {
                    const b = cmds.itemAt(commands.length - 1)
                    moreMenu.x = Math.max(0, Math.min(cmdRow.x + b.x + b.width - 4 - 232, width - 232)); moreMenu.open(); return
                }
                actions.actMany(root.selection, label)
            }
            Row {
                id: cmdRow
                x: 10; y: 10; spacing: 4
                Repeater {
                    id: cmds
                    model: selBar.commands
                    BarCommand {
                        required property var modelData
                        label: modelData.label; icon: modelData.icon; chevron: !!modelData.chevron
                        tip: modelData.tip || modelData.label
                        onClicked: selBar.run(modelData.label)
                    }
                }
            }
            MenuPopup {
                id: openMenu
                fabric: true; fabricWidth: 232
                y: 52
                onPicked: i => { actions.item = selBar.one; actions.others = []; actions.act(items[i].label) }
            }
            MenuPopup {
                id: moreMenu
                fabric: true; fabricWidth: 232
                items: selBar.more
                y: 52
                onPicked: i => actions.actMany(root.selection, items[i].label)
            }
            // At the right: Sort ▾, "✕ n selected", a divider, the view switch
            // and Details.
            Row {
                anchors.right: parent.right; anchors.rightMargin: 6
                y: 10; spacing: 4
                BarCommand {
                    label: qsTr("Sort"); icon: "arrow-sort-down-lines-16"; chevron: true; tip: qsTr("Sort all items by")
                    onClicked: { sortMenu2.items = root.sortMenuItems(); sortMenu2.open() }
                    MenuPopup { id: sortMenu2; fabric: true; fabricWidth: 232; y: parent.height + 10; onPicked: i => root.pickSort(items[i].label) }
                }
                Item { width: countPill.width; height: 32
            // "✕ n selected": clears the selection (0.67 #D1D1D1, radius 20).
            Rectangle {
                id: countPill
                y: 0; height: 32; radius: 16
                width: 36.67 + countText.implicitWidth + 14.67
                color: cph.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
                border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                FluentIcon { x: 12.67; y: 10; name: "dismiss-12"; size: 12; color: root.th.onFill(countPill, root.ink) }
                Text { id: countText; x: 36.67; y: 9; textFormat: Text.PlainText; text: qsTr("%1 selected").arg(root.selection.length); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(countPill, root.ink) }
                HoverHandler { id: cph; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.selectedIds = [] }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear selection") + ", " + qsTr("%1 selected").arg(root.selection.length)
            }
                }
                Item { width: 25; height: 32; Rectangle { x: 12; y: 6; width: 1; height: 20; color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000") } }
                ViewControls { inBar: true }
            }
        }
        // Home's For you, Recent's pills and filter box; Shared's tabs and
        // pills (OneDrive's Spartan header).
        // Home scrolls as one page, as OneDrive's does (its main area is the
        // scroller: For you, Recent's pills and the list go up together).
        Flickable {
            id: homePage
            z: -1
            visible: root.view === "recent"
            // (Its scroll bar at the app's right edge, as OneDrive's.)
            anchors { fill: parent; rightMargin: -(Od.CARD_RIGHT - 16) }
            contentWidth: width; contentHeight: card.y + card.height + 16
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            clip: true
            ScrollBar.vertical: ScrollBar { policy: homePage.contentHeight > homePage.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
        }
        SpartanHeader {
            id: spartanHead
            parent: root.view === "recent" ? homePage.contentItem : content
            visible: (root.view === "recent" || root.view === "shared") && root.selection.length === 0; width: card.width
        }
        // People's "Filter by person" (200 x 32 at the right).
        FilterBox {
            visible: root.view === "people" && !root.person
            x: card.width - 202; y: 26; width: 200
            placeholder: qsTr("Filter by person")
        }
        Rectangle {
            id: card
            parent: root.view === "recent" ? homePage.contentItem : content
            x: 0; y: root.sub ? 144.67 : root.view === "recent" ? 360 : root.view === "people" && !root.person ? 88.67 : 76
            // (With Details, OneDrive's pane is 304 wide, 2 from the card,
            // and ends 14 short of where the card ends without it.)
            width: content.width - 16 - (details.visible ? 304 + 2 + 14 : 0)
            height: root.view === "recent" ? Math.max(homePage.height - y - 16, spartanList.fullHeight) : content.height - y - 16
            radius: 4
            border.width: root.spartan ? 0.67 : 0; border.color: root.hairline
            color: root.listView === "tiles" && root.view === "folder" || root.view === "people" && !root.person ? "transparent" : root.th.surface
            clip: true
            // People: who shared files with you, each with their files as
            // chips (OneDrive's People view, measured 2026-11-26): rows 65
            // tall, a 40 px picture at 23 and the name at 79 in a 320 cell,
            // then the chips from 336; a 0.67 rule (5% black) between rows.
            ListView {
                visible: root.view === "people" && !root.person
                anchors.fill: parent
                clip: true
                model: root.people.filter(p => !root.nameFilter.trim() || p.name.toLowerCase().indexOf(root.nameFilter.trim().toLowerCase()) >= 0)
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                delegate: Item {
                    id: prow
                    required property var modelData
                    required property int index
                    width: ListView.view.width; height: 65
                    Rectangle { visible: prow.index > 0; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#0D000000", "#0DFFFFFF", "#FFFFFF") }
                    Rectangle { anchors.fill: parent; color: pph.hovered ? root.th.rowHover : "transparent"; radius: 4 }
                    Avatar { x: 23; y: 12.33; size: 40; name: prow.modelData.name; photoId: prow.modelData.id || "" }
                    Text {
                        x: 79; anchors.verticalCenter: parent.verticalCenter; width: 320 - 79 - 8; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: prow.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(card, root.ink)
                    }
                    FileChips {
                        x: 336; y: 12
                        files: prow.modelData.files || prow.modelData.items || []
                        parentWidth: card.width - 64 - 320 - 8
                        onOpenFile: f => root.openSharedFile(f)
                        onMore: { root.personId = prow.modelData.id || ""; root.person = prow.modelData.name }
                    }
                    HoverHandler { id: pph; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.personId = prow.modelData.id || ""; root.person = prow.modelData.name } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Files from %1").arg(prow.modelData.name)
                }
            }
            // Recycle bin: Name, Date deleted, Deleted by, Original location.
            Item {
                visible: root.view === "recycle"
                anchors.fill: parent
                Row {
                    id: rhead
                    x: 0; y: 13; height: 36
                    Item { width: 77; height: 36 }
                    HeadCell { label: qsTr("Name"); width: Math.max(200, parent.parent.width * 0.3) }
                    HeadCell { label: qsTr("Date deleted"); width: 150 }
                    HeadCell { label: qsTr("Deleted by"); width: 150 }
                    HeadCell { label: qsTr("Original location"); width: 220 }
                }
                ListView {
                    anchors { top: rhead.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
                    clip: true
                    model: root.deleted
                    delegate: Rectangle {
                        id: drow
                        required property var modelData
                        width: ListView.view.width; height: 48
                        color: dh.hovered ? root.th.rowHover : "transparent"
                        Rectangle { x: 16; width: parent.width - 32; height: 1; color: root.th.dividerSoft }
                        Row {
                            height: parent.height
                            Item { width: 77; height: parent.height; FluentIcon { anchors.centerIn: parent; name: "document-20"; size: 20; color: root.th.onFill(drow, root.th.textSecondary) } }
                            Cell { width: Math.max(200, drow.width * 0.3); text: drow.modelData.name; strong: true }
                            Cell { width: 150; text: root.ago(drow.modelData.deleted) }
                            Cell { width: 150; text: drow.modelData.deleted_by }
                            Cell { width: 220; text: drow.modelData.from }
                        }
                        Rectangle {
                            id: hcFill3
                            visible: dh.hovered || dmenu.visible
                            anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                            width: 32; height: 32; radius: root.th.radius
                            color: dmh.hovered ? root.th.hc(root.th.pane, root.th.hcHighlight) : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill3, root.th.textStrong) }
                            HoverHandler { id: dmh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: dmenu.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("More options for %1").arg(drow.modelData.name)
                            MenuPopup {
                                id: dmenu
                                x: -200; y: parent.height; width: 220
                                items: [{ label: qsTr("Restore"), icon: "arrow-upload-20" }, { label: qsTr("Delete permanently"), icon: "delete-20" }]
                                onPicked: i => i === 0 ? root.restore(drow.modelData.id) : root.purge(drow.modelData.id)
                            }
                        }
                        HoverHandler { id: dh }
                        Accessible.role: Accessible.ListItem
                        Accessible.name: qsTr("Deleted %1").arg(modelData.name)
                    }
                }
            }
            // Libraries: cards to open.
            ListView {
                visible: root.view === "libraries"
                anchors.fill: parent; anchors.margins: 8
                model: root.libraries
                delegate: Rectangle {
                    id: hcFill4
                    required property var modelData
                    width: ListView.view.width; height: 52; radius: root.th.radius
                    color: rowLinkHover.hovered ? root.th.rowHover : "transparent"
                    FluentIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: "library-20"; size: 20; color: root.th.onFill(hcFill4, root.th.brand) }
                    Column {
                        x: 52; anchors.verticalCenter: parent.verticalCenter
                        Text { textFormat: Text.PlainText; text: hcFill4.modelData.name; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill4, root.th.text) }
                        Text { textFormat: Text.PlainText; text: hcFill4.modelData.site; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.onFill(hcFill4, root.th.textSecondary) }
                    }
                    HoverHandler { id: rowLinkHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.trail = []; root.openFolder(hcFill4.modelData.site + " · " + hcFill4.modelData.name, hcFill4.modelData.drive_id, "") } }
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.site + " " + modelData.name
                }
            }
            // The files table, as Teams' OneDrive app (OneDrive's own list in
            // a frame): select 56, Type 40, Name, Modified 136, Modified By
            // 136, File size 91, Sharing 81, Activity 119; header and rows
            // 49 tall. A hovered row is #EBEBEB, a selected one #E9EAF6,
            // both inset 8 with radius 8.
            SpartanList { id: spartanList; visible: root.spartan; anchors.fill: parent; pageScroll: root.view === "recent" }
            Item {
                id: table
                visible: root.tableShown
                anchors.fill: parent
                // With the Details pane open the list is narrow (Teams: 555
                // wide): Name and Modified only, rows 63 tall with "Modified
                // by … · size" under the name.
                readonly property bool narrow: width < 640
                // The columns' widths (TASK-0189, measured 2026-11-19): OneDrive's
                // responsive layout over the grid (the width after the 56 px
                // selection column), then the widths you set with Column
                // settings ▸ Widen / Narrow or the header's dividers, never
                // under the responsive one. Activity, the last, fills the rest.
                // The grid can then be wider than the view and scrolls sideways.
                // (The grid: the card less the 56 px selection column and
                // the 15.36 px scroll gutter: 818.64 in a 946 wide window and
                // 804.6 in a 1212 wide one with the pane, as Teams' header
                // measures, so Sharing goes below 912 as in Teams; TASK-0414.)
                readonly property real gutter: 15.36
                readonly property var base: root.responsiveWidths(width - 56 - gutter)
                readonly property var keys: ["name", "modified", "modified_by", "size", "sharing", "activity"]
                readonly property var widths: {
                    const stored = root.view === "folder" ? root.columnWidths : ({})
                    const out = {}
                    let used = 40
                    for (let i = 0; i < keys.length - 1; i++) {
                        const b = base[i + 1]
                        if (!b) { out[keys[i]] = 0; continue }
                        const s = parseFloat(stored[root.colLabel(keys[i])])
                        out[keys[i]] = isNaN(s) ? b : Math.max(s, b)
                        used += out[keys[i]]
                    }
                    const b = base[keys.length]
                    const s = parseFloat(stored[root.colLabel("activity")])
                    // (Once a column has dropped, Teams draws Activity 110
                    // wide and leaves the rest blank: 800 to 908 wide,
                    // 2026-12-01.)
                    out.activity = !b ? 0 : Od.filesExtended(base) ? (isNaN(s) ? 110 : Math.max(s, 110))
                        : Math.max(isNaN(s) ? b : s, width - 56 - gutter - used)
                    return out
                }
                function w(k) { return narrow ? (k === "modified" ? 189.33 : 0) : widths[k] || 0 }
                function shows(k) { return w(k) > 0 }
                readonly property real wName: narrow ? Math.max(120, width - 56 - 40 - 189.33) : widths.name
                readonly property real gridWidth: narrow ? width : 56 + 40 + keys.reduce((a, k) => a + (widths[k] || 0), 0)
                // Narrow (TASK-0414; OneDrive's getListFieldsHandlerOverride):
                // once a column drops, the Name cell gets OneDrive's icon
                // column (the activity's glyph, People when shared), and
                // with File size and Sharing gone a line under the name
                // (the size; "Modified by …" or "… by …" too as Modified By
                // and Modified go), in 63 px rows.
                readonly property var shownWidths: narrow ? [40, wName, 189.33, 0, 0, 0, 0] : base
                readonly property bool extended: Od.filesExtended(shownWidths)
                readonly property string metaLine: Od.filesMetaLine(shownWidths)
                // Filter by's bar (OneDrive's, measured 2026-11-20): 42.67 tall
                // above the header; "Modified:" / "Modified By:" (14,
                // #424242) and a chip per value (24 tall, radius 12, a 24 px
                // picture for a person, 13.33 px text, a 16 px X), 8 apart;
                // a "Clear" pill (22 tall, 1 px border) at the right clears all.
                Item {
                    id: fbar
                    visible: root.filters.length > 0
                    width: parent.width; height: visible ? 42.67 : 0
                    Row {
                        x: 25; y: 10; spacing: 20
                        // chips stop short of the Clear pill
                        width: Math.min(implicitWidth, fbar.width - 25 - clearPill.width - 17 - 12); clip: true
                        Repeater {
                            model: ["Modified", "Editor"].map(f => root.filterOf(f)).filter(f => f.values.length > 0)
                            Row {
                                id: fgroup
                                required property var modelData
                                spacing: 8
                                Text {
                                    y: 2.5
                                    textFormat: Text.PlainText
                                    text: (fgroup.modelData.field === "Modified" ? qsTr("Modified") : qsTr("Modified By")) + ":"
                                    font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                                }
                                Repeater {
                                    model: fgroup.modelData.values
                                    Rectangle {
                                        id: filterChip
                                        required property string modelData
                                        required property int index
                                        readonly property bool person: fgroup.modelData.field === "Editor"
                                        readonly property string label: modelData === "@Me" ? qsTr("[Me]") : ((fgroup.modelData.labels || [])[index] || modelData)
                                        height: 24; radius: 12
                                        width: (person ? 32 : 8) + chipText.implicitWidth + 10 + 16 + 8
                                        color: chiph.hovered ? root.th.rowHover : root.th.surface
                                        Rectangle {
                                            visible: filterChip.person
                                            width: 24; height: 24; radius: 12
                                            color: root.th.pick("#C8C6C4", "#605E5C", "#000000")
                                            FluentIcon { anchors.centerIn: parent; name: "person-16"; size: 16; color: root.th.pick("#FFFFFF", "#D6D6D6", "#FFFFFF") }
                                        }
                                        Text {
                                            id: chipText
                                            x: filterChip.person ? 32 : 8; y: 3
                                            textFormat: Text.PlainText
                                            text: filterChip.label
                                            font.family: root.th.font; font.pixelSize: 13; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                                        }
                                        FluentIcon {
                                            x: chipText.x + chipText.implicitWidth + 10; y: 4
                                            name: "dismiss-12"; size: 16; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                                        }
                                        HoverHandler { id: chiph; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: root.removeFilterValue(fgroup.modelData.field, filterChip.modelData) }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: filterChip.label
                                    }
                                }
                            }
                        }
                    }
                    Rectangle {
                        id: clearPill
                        anchors.right: parent.right; anchors.rightMargin: 17; y: 11
                        height: 22; radius: 12
                        width: 9 + clearText.implicitWidth + 10 + 16 + 8
                        color: clearPillHover.hovered ? root.th.rowHover : "transparent"
                        border.width: 1; border.color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                        Text { id: clearText; x: 9; y: 2; text: qsTr("Clear"); font.family: root.th.font; font.pixelSize: 13; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                        FluentIcon { x: clearText.x + clearText.implicitWidth + 10; y: 3; name: "dismiss-12"; size: 16; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                        HoverHandler { id: clearPillHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.applyFilters([]) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Clear")
                    }
                }
                Item {
                    id: head
                    visible: root.listView !== "tiles" || root.view !== "folder"
                    y: fbar.height
                    x: -files.contentX
                    width: Math.max(parent.width, table.gridWidth); height: 49
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.hairline }
                    HoverHandler { id: headHover }
                    // "Select all rows": on hover, or filled once all are picked.
                    Rectangle {
                        id: hcFill5
                        readonly property bool all: root.items.length > 0 && root.selection.length === root.items.length
                        visible: headHover.hovered || all
                        x: 29; y: 15.5; width: 18; height: 18; radius: 9
                        color: all ? root.accent : root.th.surface
                        border.width: all ? 0 : 1; border.color: root.strong
                        FluentIcon { visible: parent.all; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.th.onFill(hcFill5, "white") }
                        TapHandler { onTapped: root.selectedIds = parent.all ? [] : root.items.map(i => i.id) }
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: qsTr("Select all rows")
                        Accessible.checked: all
                    }
                    Row {
                        id: headRow
                        height: parent.height
                        Item { width: 56; height: 49 }
                        Item { width: 40; height: 49; FluentIcon { x: 13.5; y: 16.17; name: "document-16"; size: 16; color: root.th.onFill(card, root.ink) } }
                        ListHead { label: qsTr("Name"); field: root.view === "folder" ? "name" : ""; col: "name"; width: table.wName }
                        ListHead { label: root.view === "recent" ? qsTr("Opened") : root.sharedView ? qsTr("Date shared") : qsTr("Modified"); field: root.view === "folder" ? "modified" : ""; col: "modified"; width: table.w("modified") }
                        ListHead { visible: table.shows("modified_by"); label: root.sharedView ? qsTr("Shared by") : root.view === "recent" ? qsTr("Owner") : qsTr("Modified By"); field: root.view === "folder" ? "modified_by" : ""; col: "modified_by"; width: table.w("modified_by") }
                        ListHead { visible: table.shows("size"); label: qsTr("File size"); field: root.view === "folder" ? "size" : ""; col: "size"; width: table.w("size") }
                        ListHead { visible: table.shows("sharing"); label: qsTr("Sharing"); col: "sharing"; width: table.w("sharing") }
                        ListHead { visible: table.shows("activity"); label: qsTr("Activity"); width: table.w("activity") }
                    }
                    // The dividers: 16 x 36, 8 down, centred on each column's
                    // right edge (Name … Sharing); a drag sets the column to
                    // its left (not under its responsive width), kept as
                    // Teams keeps it. Hover: a 1 px #605E5C line, 28 tall.
                    Repeater {
                        model: root.view === "folder" && !table.narrow ? ["name", "modified", "modified_by", "size", "sharing"] : []
                        Item {
                            id: divider
                            required property string modelData
                            required property int index
                            visible: table.shows(modelData)
                            readonly property real edge: 96 + table.keys.slice(0, index + 1).reduce((a, k) => a + table.w(k), 0)
                            x: edge - 8; y: 8; width: 16; height: 36
                            Rectangle {
                                visible: dvh.hovered || dvDrag.active
                                anchors.centerIn: parent; width: 1; height: 28
                                color: root.th.pick("#605E5C", "#ADADAD", "#FFFFFF")
                            }
                            HoverHandler { id: dvh; cursorShape: Qt.SizeHorCursor }
                            property real startWidth: 0
                            DragHandler {
                                id: dvDrag
                                target: null
                                xAxis.enabled: true; yAxis.enabled: false
                                cursorShape: Qt.SizeHorCursor
                                onActiveChanged: if (active) divider.startWidth = table.w(divider.modelData)
                                onTranslationChanged: if (active) root.setColumnWidth(divider.modelData, Math.max(table.base[table.keys.indexOf(divider.modelData) + 1], divider.startWidth + translation.x))
                            }
                            Accessible.role: Accessible.Separator
                            Accessible.name: qsTr("Resize %1").arg(root.colLabel(modelData))
                        }
                    }
                }
                ListView {
                    id: files
                    anchors { top: head.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
                    clip: true
                    // (Built only while it is the list shown.)
                    model: root.filesShown ? root.shown : []
                    visible: root.listView !== "tiles" || root.view !== "folder"
                    boundsBehavior: Flickable.StopAtBounds
                    // Wider columns than the view scroll sideways, as Teams' grid.
                    contentWidth: Math.max(width, table.gridWidth)
                    flickableDirection: contentWidth > width ? Flickable.HorizontalAndVerticalFlick : Flickable.VerticalFlick
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
                    delegate: Item {
                        id: frow
                        required property var modelData
                        required property int index
                        readonly property bool sel: root.selectedIds.indexOf(modelData.id) >= 0
                        readonly property bool hot: fh.hovered || actions.item === modelData && actions.menuOpen || root.hoverForTest === index
                        readonly property bool fav: actions.isFavorite(modelData)
                        // Compact List: 34 tall rows, 20 px icons.
                        readonly property bool compact: root.listView === "compact" && !table.metaLine && root.view === "folder"
                        readonly property real ty: compact ? 7.67 : 14
                        // The Name cell's icons at narrow widths: People when
                        // the item is shared, the activity's glyph.
                        readonly property bool sharedMark: table.extended && modelData.sharing === "Shared"
                        readonly property bool activityMark: table.extended && !!modelData.activity
                        readonly property real iconsWidth: sharedMark && activityMark ? 28 : sharedMark || activityMark ? 14 : 0
                        width: Math.max(files.width, table.gridWidth); height: table.metaLine ? Od.FILES_ROW_EXTENDED : compact ? 34 : Od.FILES_ROW
                        Rectangle {
                            id: hcFill6
                            x: 8; width: parent.width - 16; height: parent.height - 1; radius: 8
                            color: frow.sel ? root.selectedFill : frow.hot ? root.th.rowHover : "transparent"
                        }
                        // The selection circle (18, at 29,14): on hover, filled when selected.
                        Rectangle {
                            id: circle
                            visible: frow.hot || frow.sel
                            x: 29; y: (frow.compact ? 34 : 49) / 2 - 9; width: 18; height: 18; radius: 9
                            color: frow.sel ? root.accent : root.th.surface
                            border.width: frow.sel ? 0 : 1; border.color: root.strong
                            FluentIcon { visible: frow.sel; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.th.onFill(circle, "white") }
                            TapHandler { onTapped: root.toggle(frow.modelData) }
                            Accessible.role: Accessible.CheckBox
                            Accessible.name: frow.modelData.name
                            Accessible.checked: frow.sel
                        }
                        FluentIcon {
                            id: rowIcon
                            x: frow.compact ? 66 : 62; y: frow.compact ? 7 : 8; size: frow.compact ? 20 : 32
                            // OneDrive's Shortcuts folder has its own icon
                            // (Fabric's companyfolder).
                            name: frow.modelData.special === "shortcuts" ? (frow.compact ? "ft-companyfolder-20" : "ft-companyfolder-32")
                                : frow.modelData.is_folder ? "ft-folder-32" : root.fileIcon(frow.modelData.kind)
                            swaps: frow.modelData.is_folder && frow.modelData.special !== "shortcuts" ? root.folderSwaps(frow.modelData.folder_color) : ({})
                            IconOverlays { item: frow.modelData; size: rowIcon.size }
                        }
                        // Name: OneDrive's "New" mark, the name, then ···, Share and the star.
                        Item {
                            id: nameCell
                            x: 96; width: table.wName; height: frow.height
                            readonly property bool tools: frow.hot || frow.sel
                            FluentIcon { id: newMark; visible: !!frow.modelData.is_new; x: 12; y: frow.ty; size: 12; width: 7.92; name: "glimmer-12"; color: root.th.onFill([hcFill6, card], root.strong) }
                            Text {
                                id: nameText
                                x: newMark.visible ? 19.92 : 12; y: frow.ty
                                width: Math.min(implicitWidth, nameCell.width - x - 8 - (frow.iconsWidth ? frow.iconsWidth + 28 : 0) - (nameCell.tools || frow.fav ? 101 : 0))
                                elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: frow.modelData.title || frow.modelData.name
                                font.family: root.th.font; font.pixelSize: 14; font.weight: frow.sel ? Font.DemiBold : Font.Normal
                                color: root.th.onFill([hcFill6, card], root.ink)
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: frow.activate() }
                                Accessible.role: Accessible.Link
                                Accessible.name: frow.modelData.title || frow.modelData.name
                            }
                            // Narrow: "0 items", "Modified by OST Test 1 · 0
                            // items" or "November 12 by OST Test 1 · 0 items"
                            // (12 px #5E5E5D, 35.33 down).
                            Text {
                                readonly property string sizeText: frow.modelData.is_folder ? root.itemCount(frow.modelData.child_count) : root.size(frow.modelData.size)
                                readonly property string who: frow.modelData.modified_by || root.userName
                                visible: !!table.metaLine
                                x: 12; y: 35.33; width: nameCell.width - 20 - (frow.iconsWidth ? frow.iconsWidth + 6 : 0)
                                elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: table.metaLine === "size" ? sizeText
                                    : table.metaLine === "modifiedBy" ? qsTr("Modified by %1").arg(who) + " · " + sizeText
                                    : qsTr("%1 by %2").arg(frow.modelData.modified_text || "").arg(who) + " · " + sizeText
                                font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill([hcFill6, card], root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF"))
                            }
                            // The icon column (OneDrive's metaDataCellIcon, 14
                            // wide, 28 with two): People (#424242) left of the
                            // activity's glyph (#5E5E5D), at the cell's foot
                            // (18.67 down in a 49 px row, 37.33 in a 63).
                            Row {
                                visible: frow.iconsWidth > 0
                                x: nameCell.width - 30 - frow.iconsWidth; y: frow.height === Od.FILES_ROW_EXTENDED ? 37.33 : 18.67
                                Item {
                                    visible: frow.sharedMark; width: 14; height: 14
                                    FluentIcon { x: 1; y: 1; size: 12; name: "people-16"; color: root.th.onFill([hcFill6, card], root.strong) }
                                    Accessible.role: Accessible.Graphic
                                    Accessible.name: qsTr("Shared")
                                }
                                Item {
                                    visible: frow.activityMark; width: 14; height: 16
                                    FluentIcon { x: 1; y: 2; size: 12; name: frow.modelData.activity ? root.activityIcon(frow.modelData.activity.kind) : ""; color: root.th.onFill([hcFill6, card], root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")) }
                                    HoverHandler { id: activityMarkHover }
                                    ToolTip.visible: activityMarkHover.hovered
                                    ToolTip.text: qsTr("Activity")
                                    ToolTip.delay: 500
                                    Accessible.role: Accessible.Graphic
                                    Accessible.name: frow.modelData.activity ? frow.modelData.activity.text : ""
                                }
                            }
                            // (A favorite keeps its filled star where the
                            // hover tools put it: OneDrive's hero command
                            // with format "show".)
                            Row {
                                visible: nameCell.tools || frow.fav
                                x: nameText.x + nameText.width + 8; y: frow.ty - 5; spacing: 4.5
                                RowTool {
                                    id: moreButton
                                    opacity: nameCell.tools ? 1 : 0; enabled: nameCell.tools
                                    icon: "more-horizontal-16"; tip: qsTr("More Actions")
                                    onClicked: actions.popup(frow.modelData, moreButton, 0, moreButton.height)
                                }
                                RowTool { visible: !!frow.modelData.sp_item; opacity: nameCell.tools ? 1 : 0; enabled: nameCell.tools; icon: "share-16"; tip: qsTr("Share"); onClicked: { actions.item = frow.modelData; actions.act("Share") } }
                                // (OneDrive's hero star: canFavoriteItem / canUnfavoriteItem.)
                                RowTool {
                                    visible: frow.fav || actions.canFavorite(frow.modelData)
                                    icon: frow.fav ? "star-16-filled" : "star-16"
                                    tip: frow.fav ? qsTr("Remove this item from Favorites") : qsTr("Add this item to Favorites")
                                    onClicked: root.favorite(frow.modelData.drive_id, frow.modelData.id, !frow.fav)
                                }
                            }
                        }
                        Row {
                            x: 96 + table.wName; height: 49
                            RowCell {
                                ty: frow.ty
                                width: table.w("modified"); text: frow.modelData.modified_text || ""
                                tip: frow.modelData.modified_title || ""
                            }
                            RowCell { ty: frow.ty; visible: table.shows("modified_by"); width: table.w("modified_by"); text: root.view === "recent" ? (frow.modelData.owner || "") : root.sharedView ? (frow.modelData.modified_by || "") : frow.modelData.modified_by || root.userName }
                            RowCell { ty: frow.ty; visible: table.shows("size"); width: table.w("size"); text: frow.modelData.is_folder ? root.itemCount(frow.modelData.child_count) : root.size(frow.modelData.size) }
                            Item {
                                visible: table.shows("sharing")
                                width: table.w("sharing"); height: 49
                                clip: true
                                Row {
                                    x: 12; y: frow.ty + 0.67; spacing: 4
                                    FluentIcon { visible: frow.modelData.sharing === "Shared"; y: 2.5; name: "people-16"; size: 14; color: root.th.onFill([hcFill6, card], root.strong) }
                                    // A shortcut's "Owner: …" (OneDrive's ArrowSquareUpRight).
                                    FluentIcon { visible: frow.modelData.special === "shortcut"; y: 2.5; name: "arrow-square-up-right-20"; size: 14; color: root.th.onFill([hcFill6, card], root.strong) }
                                    Text { textFormat: Text.PlainText; text: frow.modelData.sharing; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill([hcFill6, card], root.ink) }
                                }
                            }
                            Item {
                                width: table.w("activity"); height: 49
                                visible: !!frow.modelData.activity && table.shows("activity")
                                FluentIcon {
                                    x: 12; y: frow.ty + 1.83; size: 16; color: root.th.onFill([hcFill6, card], root.strong)
                                    name: frow.modelData.activity && frow.modelData.activity.kind ? root.activityIcon(frow.modelData.activity.kind) : ""
                                }
                                Text {
                                    x: 32; y: 15.83; width: parent.width - 32 - 4; height: 16
                                    elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: frow.modelData.activity ? frow.modelData.activity.text + " " + frow.modelData.activity.time : ""
                                    font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill([hcFill6, card], root.ink)
                                }
                            }
                        }
                        // Right-click: the same menu at the pointer, as Teams.
                        TapHandler {
                            acceptedButtons: Qt.RightButton
                            onTapped: (ev) => actions.popup(frow.modelData, frow, ev.position.x, ev.position.y)
                        }
                        function activate() {
                            if (modelData.remote_id && modelData.is_folder) root.openFolder(modelData.name, modelData.remote_drive_id, modelData.remote_id)
                            else if (modelData.is_folder) root.openFolder(modelData.name, modelData.drive_id, modelData.id)
                            else if (modelData.web_url) Backends.files.openFile(modelData.web_url, modelData.name, JSON.stringify(modelData))
                        }
                        HoverHandler { id: fh; onHoveredChanged: hovered ? rowDwell.restart() : rowDwell.stop() }
                        Timer { id: rowDwell; interval: 250; onTriggered: root.prefetch(frow.modelData) }
                        // A click selects the row alone (Ctrl adds or removes
                        // it); a double click opens it.
                        TapHandler {
                            onTapped: (ev, button) => (point.modifiers & Qt.ControlModifier) ? root.toggle(frow.modelData) : root.selectOnly(frow.modelData)
                            onDoubleTapped: frow.activate()
                        }
                        Accessible.role: Accessible.Row
                        Accessible.name: (modelData.is_folder ? qsTr("Folder %1") : qsTr("File %1")).arg(modelData.name)
                        Accessible.selected: sel
                    }
                }
            }
            // Tiles (OneDrive's): 176 x 171 cells, 8 apart, folders first and
            // files from a new row 40 below; a folder is its 112 x 80 art with
            // the item count (#8F3900) and the name and date under it, a file
            // its 74 x 96 picture with the app's badge and its name. Hover:
            // a white card (radius 12, shadow) with the selection circle.
            // Built as rows (onedrive_layout.mjs) in a list, so only the
            // rows on screen are made, and only in Tiles (TASK-0470).
            ListView {
                id: tiles
                visible: root.tilesShown
                anchors.fill: parent; anchors.leftMargin: 4; anchors.topMargin: 12
                model: root.tilesShown ? Od.tileRows(root.shown, Od.tileColumns(width)) : []
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                footer: Item { width: 1; height: 16 }
                delegate: Item {
                    id: tileBand
                    required property var modelData
                    width: tiles.width; height: modelData.height
                    Row {
                        y: tileBand.modelData.top
                        spacing: Od.TILE_GAP
                        Repeater {
                            model: tileBand.modelData.items
                            Tile {}
                        }
                    }
                }
            }
            // Empty states, as Teams words them.
            Text {
                visible: !root.busy && !root.driveData.error && root.view !== "libraries"
                    && (root.view === "recycle" ? root.deleted.length === 0 : root.view === "people" && !root.person ? root.people.length === 0 : root.spartan ? root.shown.length === 0 : root.items.length === 0)
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: root.spartan && root.items.length > 0 ? qsTr("No results found") : root.byYou ? qsTr("Files you share will show up here") : ({ recent: qsTr("Your recent files will show up here"), shared: qsTr("Files shared with you will show up here"),
                         favorites: qsTr("Your favorite files will show up here"), recycle: qsTr("Your recycle bin is empty"),
                         meetings: qsTr("Files from your meetings will show up here"), media: qsTr("Your photos and videos will show up here"),
                         people: qsTr("Files people share with you will show up here") })[root.view] || qsTr("This folder is empty")
                font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
                color: root.th.onFill(card, root.th.text)
            }
            Text {
                visible: !!root.driveData.error
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: root.driveData.error || ""
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.onFill(card, root.th.danger)
            }
            BusyIndicator { anchors.centerIn: parent; running: root.busy; visible: root.busy }
        }
    }
    // Summarize / Recap: OneDrive's Copilot pane over the files, 400 wide at
    // the right (12 from the top and bottom, 16 from the right, radius 12),
    // the rest of OneDrive under a 40% white veil; a click on it closes the
    // pane (OneDrive's rightPaneOverlay).
    Rectangle {
        id: copilotVeil
        anchors.fill: parent
        z: 19
        visible: odspCopilot.open
        color: root.th.surface; opacity: 0.4
        MouseArea { anchors.fill: parent; hoverEnabled: true; onClicked: odspCopilot.close(); onWheel: w => w.accepted = true }
    }
    OdspCopilotPane {
        id: odspCopilot
        z: 20; width: 400
        anchors { right: parent.right; rightMargin: 16; top: parent.top; topMargin: 12; bottom: parent.bottom; bottomMargin: 12 }
    }

    // ---- OneDrive's Spartan views (Home, Shared, People), measured on
    // winpc 2026-11-26 (TASK-0304, TASK-0320). Coordinates are OneDrive's,
    // from the list card's left edge.

    /// A folder the pointer rests on is listed ahead, so it opens at once
    /// (TASK-0470).
    function prefetch(f) {
        if (!f || !f.is_folder || view !== "folder") return
        if (f.remote_id) Backends.files.drivePrefetch(f.remote_drive_id, f.remote_id)
        else Backends.files.drivePrefetch(f.drive_id, f.id)
    }
    /// Opens a row or chip's file (a folder opens in the app).
    function openSharedFile(f) {
        if (!f) return
        if (f.remote_id && f.is_folder) root.openFolder(f.name, f.remote_drive_id, f.remote_id)
        else if (f.is_folder) root.openFolder(f.name, f.drive_id, f.id)
        else if (f.web_url) Backends.files.openFile(f.web_url, f.name, JSON.stringify(f))
    }
    /// A row's place line opens the folder the file is in.
    function openPlace(f) {
        if (f && f.parent_id && f.drive_id) root.openFolder(f.parent_name || f.location || "", f.drive_id, f.parent_id)
    }
    function showSharedTab(tab) {
        if (sharedTab === tab) return
        sharedTab = tab; pills = []; nameFilter = ""; selectedIds = []
        request(tab === "by" ? "shared_by_you" : "shared", "", "")
    }
    /// The pills: Home's (Word, Excel, PowerPoint, PDF), Shared's with
    /// Folders first; More ▾ holds the rest (OneDrive's filterPivots and
    /// additionalFilterPivots).
    readonly property var pillDefs: {
        const base = [{ id: "Word", label: "Word", icon: "brand-word-20" }, { id: "Excel", label: "Excel", icon: "brand-excel-20" },
                      { id: "PowerPoint", label: "PowerPoint", icon: "brand-powerpoint-20" }, { id: "Pdf", label: "PDF", icon: "ft-pdf-20" }]
        return view === "shared" ? [{ id: "Folder", label: qsTr("Folders"), icon: "ft-folder-20" }].concat(base) : base
    }
    readonly property var morePillDefs: {
        const L = [{ id: "FluidNote", label: "OneNote", icon: "brand-onenote-20" }, { id: "GenericList", label: qsTr("Lists"), icon: "brand-lists-20", aria: qsTr("Filter by Microsoft Lists") },
                   { id: "Video", label: qsTr("Videos"), icon: "ft-video-20" }, { id: "Fluid", label: "Loop", icon: "brand-loop-20" }]
        if (view === "shared") L.push({ id: "Image", label: qsTr("Photos"), icon: "ft-photo-20" })
        L.push({ id: "Whiteboard", label: "Whiteboard", icon: "brand-whiteboard-20" }, { id: "PowerBI", label: "PowerBI", icon: "brand-powerbi-20" },
               { id: "Markdown", label: qsTr("Markdown"), icon: "ft-md-20" }, { id: "Html", label: "HTML", icon: "ft-html-20" })
        // (Home's More lists Agent too: Teams on winpc, 2026-11-30.) Its icon
        // is OneDrive's brand icon "copilot": the colour Copilot mark
        // (odsp-media's copilot_v2 20 px picture) in every theme, high
        // contrast too (TASK-0414); the glyph stands in until it loads.
        L.push({ id: "Agent", label: qsTr("Agent"), icon: "copilot-16", iconUrl: root.agentIconUrl })
        if (view === "shared") L.push({ id: "Hidden", label: qsTr("Hidden"), icon: "eye-off-20", mono: true })
        return L
    }

    component SpartanHeader: Item {
        id: sh
        height: root.view === "recent" ? 342 : 58
        /// The Recent row as laid out (harness --onedrive-narrow-test):
        /// pills and the filter box in the view's coordinates.
        function layoutForTest() {
            const at = it => { var p = it.mapToItem(root, 0, 0); return [Math.round(p.x * 100) / 100, Math.round(p.y * 100) / 100, Math.round(it.width * 100) / 100] }
            const pills = []
            for (let i = 0; i < pillRow.children.length; i++) {
                const c = pillRow.children[i]
                if (c.fullWidth !== undefined) pills.push({ name: c.name, text: c.shownText, shown: c.visible, labeled: c.labeled, chevron: c.chevron, picked: c.picked, at: at(c) })
            }
            return { mode: sh.pillMode, room: Math.round((sh.width - 240 - sh.pillsX) * 100) / 100, labeledRow: Math.round(sh.labeledRowWidth * 100) / 100,
                     iconRow: Math.round(sh.iconRowWidth * 100) / 100, pills: pills, filter: at(filterBox) }
        }
        function openPillMenuForTest() { if (sh.pillMode === "menu") allMenu.open(); else moreFilters.open() }
        function closePillMenusForTest() { allMenu.close(); moreFilters.close() }
        function pillMenuForTest() {
            const m = sh.pillMode === "menu" ? allMenu : moreFilters
            return { items: m.defs.map(d => (d.id ? (root.pills.indexOf(d.id) >= 0 ? "[x] " : "") : (root.pills.length ? "" : "[x] ")) + d.label),
                     open: m.opened, y: m.y, height: m.height,
                     // Agent's icon: the colour Copilot mark's picture, once loaded.
                     agentIcon: (m.defs.find(d => d.id === "Agent") || {}).iconUrl || "", agentPicture: Backends.core.cardImage(root.agentIconUrl) }
        }
        // Home: "For you" (18/600 at 8,29) and its cards from 70.
        Text {
            visible: root.view === "recent" && forYou.count > 0
            x: 8; y: 29; text: qsTr("For you")
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold; color: root.ink
        }
        ForYouStrip { id: forYou; visible: root.view === "recent"; x: 0; y: 70; width: sh.width }
        // Shared: With you | By you (18/600, the picked one underlined 2 px).
        Row {
            visible: root.view === "shared"
            x: 0; y: 25; spacing: 12
            Repeater {
                model: [{ key: "with", label: qsTr("With you") }, { key: "by", label: qsTr("By you") }]
                Item {
                    id: tabItem
                    required property var modelData
                    width: tabText.implicitWidth + 8; height: 34
                    Text {
                        id: tabText
                        x: 4; y: 4; textFormat: Text.PlainText; text: tabItem.modelData.label
                        font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold; color: root.ink
                    }
                    Rectangle {
                        visible: root.sharedTab === tabItem.modelData.key
                        anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: root.accent
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.showSharedTab(tabItem.modelData.key) }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: tabItem.modelData.label
                    Accessible.selected: root.sharedTab === tabItem.modelData.key
                }
            }
        }
        // Home's "Recent" (16/600).
        Text {
            visible: root.view === "recent"
            x: 8; y: 310; height: 32; verticalAlignment: Text.AlignVCenter
            text: qsTr("Recent"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.ink
        }
        // The pills: All (its text), the types (a 20 px brand icon) and More
        // (the filter glyph); round (radius 18), a 0.67 #D1D1D1 rim, picked
        // ones #E9EAF6 with a #5B5FC7 rim; 8 apart. OneDrive fits them to
        // the room left of the filter box (onedrive_layout.mjs): with the
        // types' names while they fit with 20 to spare, their icons alone
        // while those fit with 29, else one "All ▾" pill whose menu picks
        // any type.
        readonly property real pillsX: root.view === "recent" ? 67 : 180
        readonly property real labeledRowWidth: {
            const w = []
            for (let i = 0; i < pillRow.children.length; i++) { const c = pillRow.children[i]; if (c.fullWidth !== undefined) w.push(c.fullWidth) }
            return Od.rowWidth(w)
        }
        readonly property real iconRowWidth: {
            const w = []
            for (let i = 0; i < pillRow.children.length; i++) { const c = pillRow.children[i]; if (c.iconOnlyWidth !== undefined) w.push(c.iconOnlyWidth) }
            return Od.rowWidth(w)
        }
        readonly property string pillMode: Od.pillMode(sh.width - 240 - pillsX, labeledRowWidth, iconRowWidth)
        Row {
            id: pillRow
            visible: !root.byYou
            x: sh.pillsX; y: root.view === "recent" ? 310 : 26
            spacing: Od.PILL_SPACING
            Pill {
                id: allPill
                name: qsTr("All"); mode: sh.pillMode
                chevron: sh.pillMode === "menu"
                shownText: chevron ? root.menuPillText : name
                picked: chevron || root.pills.length === 0
                aria: chevron && root.pills.length ? root.pillAria(root.pills[0]) : qsTr("Filter by All files")
                onClicked: chevron ? allMenu.open() : root.togglePill("")
                PillMenu { id: allMenu; anchor: allPill; radio: true; defs: [{ id: "", label: qsTr("All"), icon: "" }].concat(root.pillDefs, root.morePillDefs) }
            }
            Repeater {
                model: root.pillDefs
                Pill {
                    required property var modelData
                    visible: sh.pillMode !== "menu"
                    name: modelData.label; mode: sh.pillMode
                    icon: modelData.icon; picked: root.pills.indexOf(modelData.id) >= 0
                    aria: root.pillAria(modelData.id)
                    onClicked: root.togglePill(modelData.id)
                }
            }
            Pill {
                id: morePill
                visible: sh.pillMode !== "menu"
                name: qsTr("More"); mode: sh.pillMode; more: true
                icon: "filter-20"; mono: true
                picked: root.morePillDefs.some(d => root.pills.indexOf(d.id) >= 0)
                aria: qsTr("More")
                onClicked: moreFilters.open()
                PillMenu { id: moreFilters; anchor: morePill; defs: root.morePillDefs }
            }
        }
        // "Filter by name or person": 240 x 32 at the card's right edge.
        FilterBox {
            id: filterBox
            visible: !root.byYou
            x: sh.width - width; y: root.view === "recent" ? 310 : 26
            width: 240
            placeholder: qsTr("Filter by name or person")
        }
    }

    component FilterBox: Rectangle {
        id: fb
        property string placeholder
        height: 32; radius: 4
        color: "transparent"
        border.width: 0.67; border.color: fbi.activeFocus ? root.accent : root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
        TextInput {
            id: fbi
            x: 16; width: parent.width - 32 - (clearFb.visible ? 20 : 0); anchors.verticalCenter: parent.verticalCenter
            text: root.nameFilter
            onTextEdited: root.nameFilter = text
            font.family: root.th.font; font.pixelSize: 16; color: root.ink; clip: true
            selectByMouse: true
            Text { visible: !fbi.text; textFormat: Text.PlainText; text: fb.placeholder; font: fbi.font; color: root.th.pick("#707070", "#ADADAD", "#FFFFFF") }
            Accessible.role: Accessible.EditableText
            Accessible.name: fb.placeholder
        }
        FluentIcon {
            id: clearFb
            visible: root.nameFilter.length > 0
            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
            name: "dismiss-16"; size: 16; color: root.strong
            TapHandler { onTapped: root.nameFilter = "" }
        }
    }

    /// A filter pill (OneDrive's filterButton, 32 tall): All is its text
    /// 20.67 in from either side; a type its 20 px icon at 12.67 and, with
    /// names, the name at 39.67; More the filter glyph at 14.67 and "More"
    /// at 43.67; "All ▾" adds a 16 px chevron 7 after the text.
    component Pill: Rectangle {
        id: pill
        /// The pill's name ("All", "Word", …), and the text it shows (the
        /// menu pill shows the type picked).
        property string name: ""
        property string shownText: name
        property string icon: ""
        property bool mono: false
        property bool more: false
        property bool chevron: false
        property bool picked: false
        /// "labels", "icons" or "menu" (SpartanHeader.pillMode).
        property string mode: "icons"
        property string aria: name
        signal clicked()
        readonly property bool labeled: !icon || mode === "labels"
        /// Its width with its name and with its icon alone, as OneDrive
        /// reckons them for the fit (Segoe UI's widths for Teams' names).
        readonly property real fitText: Od.fitTextWidth(name, nameMetrics.advanceWidth)
        readonly property real fullWidth: !icon ? Od.allPillWidth(fitText) : more ? Od.morePillWidth(fitText, true) : Od.typePillWidth(fitText, true)
        readonly property real iconOnlyWidth: !icon ? fullWidth : more ? Od.morePillWidth(0, false) : Od.typePillWidth(0, false)
        TextMetrics { id: nameMetrics; text: pill.name; font: pillText.font }
        width: chevron ? Od.menuPillWidth(pillText.implicitWidth) : !icon ? Od.allPillWidth(pillText.implicitWidth)
             : !labeled ? iconOnlyWidth : more ? Od.morePillWidth(pillText.implicitWidth, true) : Od.typePillWidth(pillText.implicitWidth, true)
        height: 32; radius: 18
        color: picked ? root.selectedFill : pillh.hovered ? root.th.rowHover : "transparent"
        border.width: 0.67; border.color: picked ? root.accent : root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
        FluentIcon { visible: !!pill.icon; x: pill.more ? 14.67 : 12.67; anchors.verticalCenter: parent.verticalCenter; name: pill.icon; size: 20; color: pill.mono ? root.th.onFill(pill, root.ink) : root.th.icon }
        Text {
            id: pillText
            visible: pill.labeled
            x: !pill.icon ? 20.67 : pill.more ? 43.67 : 39.67; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: pill.shownText; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(pill, root.ink)
        }
        FluentIcon { visible: pill.chevron; x: pillText.x + pillText.implicitWidth + 7; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-16"; size: 16; color: root.th.onFill(pill, root.ink) }
        HoverHandler { id: pillh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pill.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: aria
        Accessible.checked: picked
    }
    /// A pill's menu (180 wide, 32 tall items: a check at 6, the icon at 30,
    /// the name at 58): More's types add up; the "All ▾" pill's are picked
    /// one at a time (OneDrive's menuitemradio).
    component PillMenu: Popup {
        id: pm
        property Item anchor
        property var defs: []
        property bool radio: false
        x: 5; y: anchor ? anchor.height + 5 : 0
        // Below the pill, or above it when the window has no room below (as
        // OneDrive's menu opens in a short window); cut to the room there
        // is, its items scroll.
        onAboutToShow: {
            const win = anchor ? anchor.Window.window : null
            if (!win) return
            const p = anchor.mapToItem(null, 0, 0), full = menuItems.height + topPadding + bottomPadding
            const below = win.height - (p.y + anchor.height + 5) - 8, above = p.y - 5 - 8
            const up = full > below && above > below
            height = Math.min(full, up ? above : below)
            y = up ? -(height + 5) : anchor.height + 5
            // Opened above, it shows its last items, as OneDrive's.
            menuFlick.contentY = up ? Math.max(0, full - height) : 0
        }
        width: 180; padding: 4
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 8; radius: 4; color: root.th.surface }
        contentItem: Flickable {
            id: menuFlick
            contentHeight: menuItems.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: menuItems
                spacing: 2
                Repeater {
                    model: pm.defs
                    Rectangle {
                        id: mf
                        required property var modelData
                        readonly property bool on: mf.modelData.id ? root.pills.indexOf(mf.modelData.id) >= 0 : root.pills.length === 0
                        width: 171.33; height: 32; radius: 4
                        color: mfh.hovered ? root.th.rowHover : root.th.surface
                        FluentIcon { visible: mf.on; x: 6; y: 8; name: "checkmark-16"; size: 16; color: root.th.onFill(mf, root.th.textStrong) }
                        FluentIcon { visible: !!mf.modelData.icon && !mfPicture.ready; x: 30; y: 6; name: mf.modelData.icon || "filter-20"; size: 20; color: mf.modelData.mono ? root.th.onFill(mf, root.th.textStrong) : root.th.icon }
                        // A brand picture (Agent's colour Copilot mark).
                        Image {
                            id: mfPicture
                            readonly property bool ready: status === Image.Ready
                            visible: ready
                            x: 30; y: 6; width: 20; height: 20; sourceSize: Qt.size(40, 40); smooth: true
                            source: { Backends.core.emoticonsVersion; return mf.modelData.iconUrl ? Backends.core.cardImage(mf.modelData.iconUrl) : "" }
                        }
                        Text { x: 58; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mf.modelData.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(mf, root.th.pick("#424242", "#D6D6D6", "#FFFFFF")) }
                        HoverHandler { id: mfh; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: {
                                if (pm.radio) { root.pills = mf.modelData.id ? [mf.modelData.id] : []; pm.close() }
                                else root.togglePill(mf.modelData.id)
                            }
                        }
                        Accessible.role: pm.radio ? Accessible.RadioButton : Accessible.CheckBox
                        Accessible.name: mf.modelData.id ? root.pillAria(mf.modelData.id) : qsTr("Filter by All files")
                        Accessible.checked: mf.on
                    }
                }
            }
        }
    }
    /// A pill's accessible name, as OneDrive's ("Filter by Word files",
    /// "Filter by Folders", "Filter by Microsoft Lists", "Hidden").
    function pillAria(id) {
        const d = pillDefs.concat(morePillDefs).find(x => x.id === id)
        if (!d) return qsTr("Filter by All files")
        if (id === "Folder") return qsTr("Filter by Folders")
        if (id === "Hidden") return d.label
        return d.aria || qsTr("Filter by %1 files").arg(d.label)
    }
    /// The "All ▾" pill's text: the type picked, else All.
    readonly property string menuPillText: {
        const d = pills.length ? pillDefs.concat(morePillDefs).find(x => x.id === pills[0]) : null
        return d ? d.label : qsTr("All")
    }

    // For you (OneDrive's RecommendedStrip): 312 x 202 cards 16 apart (354
    // wide from a 1464 px strip), at least 3 and at most 8, scrolling
    // sideways. A card: the app icon (20) and the title (14/600) over a
    // #EBEBEB rule, the badge's glyph in a 24 px #E9EAF6 circle (or the
    // person's picture), the reason (14/20, the person's name 600) and the
    // day (12, #5E5E5D), the button (Open, Summarize, …), and a 113 px
    // picture box (#FAFAFA) with the file's picture or its 40 px icon.
    component ForYouStrip: Flickable {
        id: fy
        readonly property var cards: root.view === "recent" ? (root.driveData.for_you || []) : []
        readonly property real tileWidth: width < 1464 ? 312 : 354
        readonly property int count: cards.length ? Math.min(cards.length, Math.max(3, Math.min(8, Math.floor((width + 16) / (tileWidth + 16))))) : 0
        height: count ? 218 : 0
        contentWidth: tileRow.width; contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ScrollBar.horizontal: ScrollBar { policy: fy.contentWidth > fy.width ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
        Row {
            id: tileRow
            spacing: 16
            Repeater {
                model: fy.cards.slice(0, fy.count)
                ForYouCard { width: fy.tileWidth }
            }
        }
    }

    component ForYouCard: Rectangle {
        id: fc
        required property var modelData
        readonly property var it: modelData.item || ({})
        property string thumb: ""
        property var stopThumb: null
        Component.onCompleted: if (modelData.thumbnail && it.id) stopThumb = root.watchThumb(it, p => fc.thumb = p)
        Component.onDestruction: if (stopThumb) stopThumb()
        height: 202.33; radius: 4
        color: root.th.surface
        border.width: 0.67; border.color: root.hairline
        // The header: icon, title, the rule under them. (A Loop file's is
        // Loop's product logo, brand-icons/product/svg/loop_16x1.svg, as
        // Teams 26304's For you draws it, TASK-0686.)
        readonly property string fileGlyph: root.fileIcon(fc.modelData.kind)
        readonly property bool loopFile: fileGlyph.indexOf("ft-loop") === 0
        FluentIcon { visible: !fc.loopFile; x: 16.67; y: 16.67; size: 20; name: fc.fileGlyph.replace("-32", "-20") }
        Image { visible: fc.loopFile; x: 16.67; y: 16.67; width: 20; height: 20; sourceSize: Qt.size(40, 40); source: "../assets/icons/loop-product-16.svg" }
        Text {
            x: 46.17; y: 16.67; width: parent.width - 46.17 - 16.67; height: 20; verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight; textFormat: Text.PlainText; text: fc.modelData.title
            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.openSharedFile(fc.it) }
        }
        Rectangle { x: 16.67; y: 52.67; width: parent.width - 33.33; height: root.th.tableBorder; color: root.th.pick("#EBEBEB", "#3D3D3D", "#FFFFFF") }
        // The badge: a person's picture, else the reason's glyph.
        Avatar {
            visible: !!fc.modelData.actor_upn
            x: 16.67; y: 72.33; size: 24; name: fc.modelData.actor; photoId: fc.modelData.actor_id || ""
        }
        Rectangle {
            visible: !fc.modelData.actor_upn
            x: 16.67; y: 72.33; width: 24; height: 24; radius: 12
            color: root.selectedFill
            FluentIcon {
                anchors.centerIn: parent; size: 12; color: root.accent
                name: ({ view: "eye-16", edit: "edit-16", comment: "comment-16", reply: "arrow-reply-16", share: "share-16", attach: "attach-20",
                         accounts: "mention-16", trending12: "arrow-trending-20", calendar: "calendar-20", groupedlist: "task-list-ltr-20" })[fc.modelData.icon] || "document-text-16"
            }
        }
        Column {
            x: 48.67; y: 72.33; width: parent.width - 48.67 - 16.67 - 113.33 - 12.67
            Text {
                width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                textFormat: Text.StyledText
                text: (fc.modelData.actor ? "<b>" + root.th.esc(fc.modelData.actor) + "</b> " + root.th.esc(fc.modelData.rest) : root.th.esc(fc.modelData.reason))
                font.family: root.th.font; font.pixelSize: 14; color: root.ink
            }
            Text {
                width: parent.width; height: 20; verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: fc.modelData.time_text || ""
                font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
            }
        }
        // The button (OneDrive's PrimaryButtonProps): an activity link, else
        // Summarize / Recap this meeting when Copilot is on, else Open.
        Rectangle {
            id: fcButton
            readonly property string kind: fc.modelData.nav_url ? fc.modelData.button
                : fc.modelData.summarize && root.copilotOn ? "summarize" : fc.modelData.recap && root.copilotOn ? "recap" : "open"
            readonly property string label: ({ comment: qsTr("Go to comment"), task: qsTr("Go to task"), recording: qsTr("Watch recording"),
                                               summarize: qsTr("Summarize"), recap: qsTr("Recap this meeting") })[kind] || qsTr("Open")
            readonly property bool sparkle: kind === "summarize" || kind === "recap"
            x: 16.67; y: sparkle ? 154 : 155.67
            width: fcRow.implicitWidth + 24; height: sparkle ? 31.33 : 30
            radius: sparkle ? 6 : 4
            color: fcbh.hovered ? root.th.rowHover : root.th.surface
            border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
            Row {
                id: fcRow
                anchors.centerIn: parent; spacing: 4
                FluentIcon { visible: fcButton.sparkle; anchors.verticalCenter: parent.verticalCenter; name: fcButton.kind === "recap" ? "sparkle-20" : "sparkle-20"; size: 20; color: root.th.onFill(fcButton, root.ink) }
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: fcButton.label; font.family: root.th.font; font.pixelSize: fcButton.sparkle ? 13.33 : 14; font.weight: Font.DemiBold; color: root.th.onFill(fcButton, root.ink) }
            }
            HoverHandler { id: fcbh; cursorShape: Qt.PointingHandCursor }
            TapHandler {
                onTapped: {
                    if (fc.modelData.nav_url) Backends.core.openExternal(fc.modelData.nav_url)
                    else if (fcButton.sparkle) root.summarize(fc.modelData, fcButton.kind === "recap" ? "Recap this meeting" : "Summarize \"" + fc.modelData.file_name + "\"")
                    else root.openSharedFile(fc.it)
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: fcButton.label
        }
        // The picture box.
        Rectangle {
            x: parent.width - 16.67 - 113.33; y: 72.33; width: 113.33; height: 113.33; radius: 4
            color: root.th.pick("#FAFAFA", "#1F1F1F", "#000000")
            border.width: 0.67; border.color: root.th.pick("#EBEBEB", "#3D3D3D", "#FFFFFF")
            clip: true
            Image { visible: !!fc.thumb; anchors.fill: parent; anchors.margins: 1; source: fc.thumb; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize: Qt.size(224, 224) }
            FluentIcon { visible: !fc.thumb; anchors.centerIn: parent; size: 40; name: root.fileIcon(fc.modelData.kind) }
        }
        TapHandler { acceptedButtons: Qt.RightButton; onTapped: (ev) => actions.popup(fc.it, fc, ev.position.x, ev.position.y) }
        Accessible.role: Accessible.ListItem
        Accessible.name: fc.modelData.title + ", " + fc.modelData.reason
    }

    /// Plain text for StyledText.
    /// Teams shows Summarize / Recap when Copilot is on for you.
    property bool copilotOn: false
    /// Summarize / Recap this meeting: OneDrive's Copilot pane with the file
    /// and the prompt asked (as Teams' OneDrive does).
    function summarize(card, prompt) { odspCopilot.ask(card.drive_id, card.item_id, card.file_name, prompt) }
    function copilotForTest() { return odspCopilot.stateForTest() }
    function askQuestionForTest() { odspCopilot.askQuestion() }
    function copilotSendForTest(cmd) { odspCopilot.send(cmd) }
    /// Test hooks: open a Shared column's menu (-1 closes), scroll Home.
    signal sharedMenuRequested(int i)
    function homeScrollForTest(y) { homePage.contentY = Math.min(y, Math.max(0, homePage.contentHeight - homePage.height)); return { y: homePage.contentY, h: homePage.contentHeight, view: homePage.height } }

    // The list: a 45 px selection column, then Name (its icon at 8, the
    // name at 56 over the place line), Opened / Date shared, Owner /
    // Shared by, Activity; By you has Name and Modified by (42 : 58, at
    // least 1024 wide). Header 48, rows 56.
    component SpartanList: Item {
        id: sl
        clip: true
        /// Home: the page scrolls, not the list (it is as tall as its rows).
        property bool pageScroll: false
        readonly property real fullHeight: headHeight + root.shown.length * rowHeight + 1
        // (Home's page scrolls and its grid is the card less 7 and the
        // 45 px column: 838 in a 946 wide window, so Activity goes below
        // 781 as in Teams. Shared's list scrolls in its card, which keeps
        // OneDrive's 14 px scroll bar too: 822.68 at 946, Activity going
        // below 796.)
        readonly property real grid: width - (pageScroll ? 7 : 22.33) - 45
        readonly property var w: root.byYou ? [Math.max(grid, 979) * 0.42, Math.max(grid, 979) * 0.58, 0, 0] : root.spartanWidths(grid)
        readonly property real gridWidth: 45 + w.reduce((a, b) => a + b, 0)
        // Narrow (TASK-0414): once a column drops, the rows are 74 tall and
        // the Name cell adds a line for what's gone (OneDrive's
        // NameMetaDataCell): the activity, then the person, then the date
        // and person; with Name alone the header goes (the rows start 4
        // down).
        readonly property bool extended: !root.byYou && Od.spartanExtended(w)
        readonly property bool headHidden: !root.byYou && Od.spartanHeaderHidden(w)
        readonly property string metaLine: root.byYou ? "" : Od.spartanMetaLine(w)
        readonly property real rowHeight: extended ? Od.SPARTAN_ROW_EXTENDED : Od.SPARTAN_ROW
        readonly property real headHeight: headHidden ? 4 : 48
        /// The columns and the first rows' Name cells (harness
        /// --onedrive-fold-test).
        function foldForTest(n) {
            const r2 = x => Math.round(x * 100) / 100
            const rows = []
            const kids = slList.contentItem.children
            for (let i = 0; i < kids.length; i++) {
                const d = kids[i]
                if (d.meta === undefined || !d.modelData) continue
                rows.push({ index: d.index, name: d.modelData.title || d.modelData.name, line: d.hasLine ? (d.meta.text || [d.meta.date, d.meta.person].filter(x => !!x).join(" · ")) : "",
                            glyph: d.glyph, nameY: r2(d.nameY), lineY: d.hasLine ? r2(d.lineY) : null, textRoom: r2(d.textRoom), height: d.height })
            }
            rows.sort((a, b) => a.index - b.index)
            return { width: r2(sl.width), grid: r2(sl.grid), w: sl.w.map(r2), extended: sl.extended, metaLine: sl.metaLine, headHidden: sl.headHidden,
                     rowHeight: sl.rowHeight, rows: rows.slice(0, n || 6) }
        }
        readonly property var heads: root.byYou ? [qsTr("Name"), qsTr("Modified by")]
            : root.view === "recent" ? [qsTr("Name"), qsTr("Opened"), qsTr("Owner"), qsTr("Activity")]
            : [qsTr("Name"), qsTr("Date shared"), qsTr("Shared by"), qsTr("Activity")]
        function colX(i) { let x = 45; for (let k = 0; k < i; k++) x += w[k]; return x }
        Item {
            id: slHead
            x: -slList.contentX; width: Math.max(sl.width, sl.gridWidth); height: sl.headHeight
            visible: !sl.headHidden
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.hairline }
            Repeater {
                model: sl.heads
                Item {
                    id: shc
                    required property string modelData
                    required property int index
                    // Shared ▸ With you: Name, Date shared and Shared by
                    // have OneDrive's sort menus (a chevron; ↑ / ↓ on the
                    // sorted one; Date shared ↓ until another is picked).
                    readonly property string field: root.view === "shared" && !root.byYou ? ["name", "shared", "by", ""][index] : ""
                    readonly property bool sorted: !!field && root.sharedSortField === field
                    visible: sl.w[index] > 0
                    x: sl.colX(index); width: sl.w[index]; height: 48
                    Rectangle { anchors.fill: parent; visible: !!shc.field && shch.hovered && !sharedMenu.opened; color: root.th.rowHover }
                    Row {
                        x: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(implicitWidth, shc.width - 16 - (shc.field ? 40 : 0)); elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: shc.modelData; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink
                        }
                        FluentIcon {
                            visible: shc.sorted; anchors.verticalCenter: parent.verticalCenter
                            name: root.sharedSortAsc ? "arrow-up-12" : "arrow-down-12"; size: 12; color: root.ink
                        }
                        FluentIcon {
                            visible: !!shc.field; anchors.verticalCenter: parent.verticalCenter
                            name: "chevron-down-12"; size: 12; color: root.ink
                        }
                    }
                    HoverHandler { id: shch; enabled: !!shc.field; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !!shc.field; onTapped: sharedMenu.open() }
                    Accessible.role: Accessible.ColumnHeader
                    Accessible.name: shc.sorted ? (root.sharedSortAsc ? qsTr("%1, sorted ascending") : qsTr("%1, sorted descending")).arg(shc.modelData) : shc.modelData
                    // OneDrive's column menu (measured 2026-11-26): 240 wide
                    // at the column's left, items 36 tall (the check at 8,
                    // the words 14 px #424242 at 32): A to Z / Z to A, or
                    // Older to newer / Newer to older.
                    Popup {
                        id: sharedMenu
                        y: 41; width: 240; padding: 4
                        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
                        background: FluentSurface { depth: 8; radius: 4; color: root.th.surface }
                        contentItem: Column {
                            Repeater {
                                model: shc.field === "shared" ? [{ label: qsTr("Older to newer"), asc: true }, { label: qsTr("Newer to older"), asc: false }]
                                                              : [{ label: qsTr("A to Z"), asc: true }, { label: qsTr("Z to A"), asc: false }]
                                Rectangle {
                                    id: smi
                                    required property var modelData
                                    readonly property bool on: shc.sorted && root.sharedSortAsc === modelData.asc
                                    width: 232; height: 36; radius: 4
                                    color: smih.hovered ? root.th.rowHover : root.th.surface
                                    FluentIcon { visible: smi.on; x: 8; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: root.th.onFill(smi, root.th.textStrong) }
                                    Text { x: 32; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: smi.modelData.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(smi, root.th.pick("#424242", "#D6D6D6", "#FFFFFF")) }
                                    HoverHandler { id: smih; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { root.sharedSortField = shc.field; root.sharedSortAsc = smi.modelData.asc; sharedMenu.close() } }
                                    Accessible.role: Accessible.CheckBox
                                    Accessible.name: smi.modelData.label
                                    Accessible.checked: smi.on
                                }
                            }
                        }
                    }
                    Connections { target: root; function onSharedMenuRequested(i) { if (i === shc.index && shc.field) sharedMenu.open(); else sharedMenu.close() } }
                }
            }
        }
        ListView {
            id: slList
            anchors { top: slHead.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
            clip: true
            interactive: !sl.pageScroll
            model: root.spartan ? root.shown : []
            boundsBehavior: Flickable.StopAtBounds
            contentWidth: Math.max(width, sl.gridWidth)
            flickableDirection: contentWidth > width ? Flickable.HorizontalAndVerticalFlick : Flickable.VerticalFlick
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Item {
                id: sr
                required property var modelData
                required property int index
                readonly property bool sel: root.selectedIds.indexOf(modelData.id) >= 0
                readonly property bool hot: srh.hovered || actions.item === modelData && actions.menuOpen
                // The Name cell's line at narrow widths (TASK-0414): the
                // activity in full (OneDrive's message, no day), the person,
                // or the date and person; the activity's glyph in a 14 px
                // column at the cell's right, its words as the tooltip.
                // Measured (Teams' OneDrive window, 700 and 600 wide): the
                // name at 10.33, the place line at 30 and the line at 47
                // (a person's at 9.5, 29.17, 47.83); without a line the name
                // and place sit at 14.83 and 34.5. The texts end 100 short
                // of the cell's right (the 14 px column, 6 apart, then 24).
                readonly property var meta: sl.extended ? Od.spartanMetaText(sl.metaLine, root.view, modelData, root.metaWords) : ({ text: "" })
                readonly property bool hasLine: !!(meta.text || meta.date || meta.person)
                readonly property bool personLine: sl.metaLine !== "activity"
                readonly property bool hasPlace: !!modelData.location
                readonly property real nameY: !sl.extended ? 10 : !hasLine ? (hasPlace ? 14.83 : 27.67) : personLine ? (hasPlace ? 9.5 : 18) : (hasPlace ? 10.33 : 18.83)
                readonly property real placeY: !sl.extended ? 29 : nameY + 19.67
                readonly property real lineY: hasPlace ? (personLine ? 47.83 : 47) : nameY + 19.67
                readonly property real textRoom: sl.extended ? sl.w[0] - 100 : sl.w[0] - 56 - 8
                readonly property string glyph: sl.extended && modelData.activity ? Od.metaGlyph(modelData.activity.kind) : ""
                width: Math.max(slList.width, sl.gridWidth); height: sl.rowHeight
                Rectangle { anchors.fill: parent; anchors.bottomMargin: 0.67; color: sr.sel ? root.selectedFill : sr.hot ? root.th.rowHover : "transparent" }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.hairline }
                Rectangle {
                    id: srCircle
                    visible: sr.hot || sr.sel
                    x: 13.5; y: (sr.height - 18) / 2; width: 18; height: 18; radius: 9
                    color: sr.sel ? root.accent : root.th.surface
                    border.width: sr.sel ? 0 : 1; border.color: root.strong
                    FluentIcon { visible: sr.sel; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.th.onFill(srCircle, "white") }
                    TapHandler { onTapped: root.toggle(sr.modelData) }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: sr.modelData.title || sr.modelData.name
                    Accessible.checked: sr.sel
                }
                // Name: the icon, the name and the place line.
                FluentIcon {
                    x: sl.colX(0) + 8; y: sl.extended ? 20.67 : 11; size: 32
                    name: sr.modelData.is_folder ? "ft-folder-32" : root.fileIcon(sr.modelData.kind)
                    swaps: sr.modelData.is_folder ? root.folderSwaps(sr.modelData.folder_color) : ({})
                }
                Text {
                    id: srName
                    x: sl.colX(0) + 56; y: sr.nameY; height: 19
                    width: Math.min(implicitWidth, sr.textRoom - (sr.hot ? 40 : 0))
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: sr.modelData.title || sr.modelData.name
                    font.family: root.th.font; font.pixelSize: 14; font.weight: sr.sel ? Font.DemiBold : Font.Normal; color: root.ink
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.openSharedFile(sr.modelData) }
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                }
                Text {
                    visible: !!sr.modelData.location
                    x: sl.colX(0) + 56; y: sr.placeY; height: 16
                    width: Math.min(implicitWidth, sr.textRoom); elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: sr.modelData.location || ""
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                    HoverHandler { cursorShape: sr.modelData.parent_id ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    TapHandler { enabled: !!sr.modelData.parent_id; onTapped: root.openPlace(sr.modelData) }
                    Accessible.role: Accessible.Link
                    Accessible.name: qsTr("Location: %1").arg(text)
                }
                // The line for the dropped columns (12 px #5E5E5D, cut with
                // "…"); Home's date and owner with a "·" (#666) between.
                Row {
                    id: srMeta
                    visible: sr.hasLine
                    x: sl.colX(0) + 56; y: sr.lineY; height: 16
                    width: sr.textRoom; clip: true
                    readonly property string single: sr.meta.text || (sr.meta.date && !sr.meta.person ? sr.meta.date : !sr.meta.date ? (sr.meta.person || "") : "")
                    Text {
                        visible: !!srMeta.single
                        width: Math.min(implicitWidth, srMeta.width); elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: srMeta.single
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                    }
                    Text {
                        id: srMetaDate
                        visible: !srMeta.single
                        width: Math.min(implicitWidth, srMeta.width); elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: sr.meta.date || ""
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                    }
                    Text {
                        visible: !srMeta.single
                        leftPadding: 4; rightPadding: 4
                        text: "·"
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#666666", "#ADADAD", "#FFFFFF")
                    }
                    Text {
                        visible: !srMeta.single
                        width: Math.max(0, Math.min(implicitWidth, srMeta.width - srMetaDate.width - 12)); elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: sr.meta.person || ""
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                    }
                    Accessible.role: Accessible.StaticText
                    Accessible.name: srMeta.single || ((sr.meta.date || "") + " · " + (sr.meta.person || ""))
                }
                // The activity's glyph (OneDrive's 12 px icon in a 14 px
                // box, #424242), its words as the tooltip.
                Item {
                    id: srGlyph
                    visible: !!sr.glyph
                    x: sl.colX(0) + sl.w[0] - 38.33; y: sr.personLine && sr.hasLine ? 48.83 : 48; width: 14; height: 14
                    FluentIcon { x: 1; y: 1; size: 12; name: sr.glyph; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                    HoverHandler { id: srGlyphHover }
                    ToolTip.visible: srGlyphHover.hovered && !!sr.modelData.activity
                    ToolTip.text: sr.modelData.activity ? sr.modelData.activity.text : ""
                    ToolTip.delay: 500
                    Accessible.role: Accessible.Graphic
                    Accessible.name: ToolTip.text
                }
                RowTool {
                    id: srMore
                    visible: sr.hot
                    x: srName.x + srName.width + 8; y: sr.nameY - 3
                    icon: "more-horizontal-16"; tip: qsTr("More Actions")
                    onClicked: actions.popup(sr.modelData, srMore, 0, srMore.height)
                }
                // Opened / Date shared (#5E5E5D), Owner / Shared by, or By
                // you's Modified by.
                Text {
                    visible: !root.byYou && sl.w[1] > 0
                    x: sl.colX(1) + 8; anchors.verticalCenter: parent.verticalCenter; width: sl.w[1] - 16; elide: Text.ElideRight
                    // (A date that doesn't fit wraps onto a second line, as
                    // OneDrive's does: "Yesterday at 8:45 / PM".)
                    wrapMode: Text.Wrap; maximumLineCount: 2; lineHeight: 18.67; lineHeightMode: Text.FixedHeight
                    textFormat: Text.PlainText
                    text: sr.modelData.modified_text || ""
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                    HoverHandler { id: srDate }
                    ToolTip.visible: srDate.hovered && !!sr.modelData.modified_title
                    ToolTip.text: sr.modelData.modified_title || ""
                    ToolTip.delay: 500
                }
                Text {
                    readonly property int col: root.byYou ? 1 : 2
                    visible: sl.w[col] > 0
                    x: sl.colX(col) + 8; anchors.verticalCenter: parent.verticalCenter; width: sl.w[col] - 16; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: root.view === "recent" ? (sr.modelData.owner || "") : (sr.modelData.modified_by || "")
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                }
                // Activity: the glyph, the person's name (600) and the rest,
                // two lines (the day falls under them, as OneDrive clips it).
                // (Home's leaves out "You recently opened this" and the like,
                // Shared's a weekly one: OneDrive's activitiesToIgnore.)
                Item {
                    visible: !root.byYou && sl.w[3] > 0 && !!sr.modelData.activity && Od.activityInColumn(root.view, sr.modelData.activity.type)
                    x: sl.colX(3); width: sl.w[3]; height: 56
                    clip: true
                    FluentIcon {
                        x: 18; y: 9.5; size: 16; color: root.strong
                        name: sr.modelData.activity && sr.modelData.activity.kind ? root.activityIcon(sr.modelData.activity.kind) : ""
                    }
                    Text {
                        x: 38; y: 8; width: parent.width - 38 - 10
                        wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                        lineHeight: 19.5; lineHeightMode: Text.FixedHeight
                        textFormat: Text.StyledText
                        readonly property var a: sr.modelData.activity || ({})
                        text: (a.lead ? "<b>" + root.th.esc(a.lead) + "</b> " + root.th.esc(a.rest) : root.th.esc(a.rest || a.text)) + (a.time ? " " + root.th.esc(a.time) : "")
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#5E5E5D", "#ADADAD", "#FFFFFF")
                    }
                }
                HoverHandler { id: srh }
                TapHandler {
                    onTapped: (ev, button) => (point.modifiers & Qt.ControlModifier) ? root.toggle(sr.modelData) : root.selectOnly(sr.modelData)
                    onDoubleTapped: root.openSharedFile(sr.modelData)
                }
                TapHandler {
                    acceptedButtons: Qt.RightButton
                    onTapped: (ev) => actions.popup(sr.modelData, sr, ev.position.x, ev.position.y)
                }
                Accessible.role: Accessible.Row
                Accessible.name: (sr.modelData.is_folder ? qsTr("Folder %1") : qsTr("File %1")).arg(sr.modelData.title || sr.modelData.name)
                Accessible.selected: sel
            }
        }
    }

    // A person's files as chips (OneDrive's filePill): 40 tall (a 1 px
    // clear rim), radius 6, shadow 2, 12 apart; the 16 px icon, the name
    // (12 px) and the activity pill (#F5F5F5: its glyph and day, 10 px).
    // As many fit as OneDrive's own measure allows (characters ×
    // 5.2 px + 64 + the pill), the next one shortened if 8 characters fit,
    // then "+n" for the rest.
    component FileChips: Row {
        id: chips
        property var files: []
        property real parentWidth: 700
        readonly property real cw: 5.2
        signal openFile(var f)
        signal more()
        spacing: 12
        function pillWidth(f) { const d = f.shared_day || ""; return d ? cw * d.length + 32 : 0 }
        readonly property var plan: {
            const t = parentWidth > 0 ? parentWidth : 700
            const name = f => String(f.visual_title || f.title || f.name || "")
            let used = 50, shown = [], i = 0
            for (; i < chips.files.length; i++) {
                const o = Math.min(name(chips.files[i]).length, 50) * cw + 64 + pillWidth(chips.files[i])
                if (used + o > t) break
                used += o; shown.push({ f: chips.files[i], max: 50 * cw })
            }
            if (i < chips.files.length) {
                const left = t - used - 64 - pillWidth(chips.files[i])
                if (left >= cw * Math.min(name(chips.files[i]).length, 8)) { shown.push({ f: chips.files[i], max: left }); i++ }
            }
            return { shown: shown, extra: chips.files.length - i }
        }
        Repeater {
            model: chips.plan.shown
            FluentSurface {
                id: chip
                required property var modelData
                readonly property var f: modelData.f
                depth: chh.hovered ? 4 : 2; radius: 6; color: root.th.surface
                width: chipRow.implicitWidth + 16 + 1.33; height: 41.33
                Row {
                    id: chipRow
                    x: 8.67; anchors.verticalCenter: parent.verticalCenter
                    Item { width: 24; height: 16; anchors.verticalCenter: parent.verticalCenter; FluentIcon { size: 16; name: chip.f.is_folder ? "ft-folder-20" : root.fileIcon(chip.f.kind).replace("-32", "-20") } }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, chip.modelData.max) + 12; rightPadding: 12; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: chip.f.visual_title || chip.f.title || chip.f.name
                        font.family: root.th.font; font.pixelSize: 12; color: root.ink
                    }
                    Rectangle {
                        visible: !!chip.f.shared_day
                        anchors.verticalCenter: parent.verticalCenter
                        width: chipPill.implicitWidth; height: 24; radius: 12
                        color: root.th.pick("#F5F5F5", "#292929", "#000000")
                        Row {
                            id: chipPill
                            anchors.verticalCenter: parent.verticalCenter
                            leftPadding: 4; spacing: 2
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "share-16"; size: 10; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                            Text { rightPadding: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: chip.f.shared_day || ""; font.family: root.th.font; font.pixelSize: 10; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                        }
                    }
                }
                HoverHandler { id: chh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: chips.openFile(chip.f) }
                Accessible.role: Accessible.Button
                Accessible.name: (chip.f.visual_title || chip.f.title || chip.f.name) + " " + chip.f.kind + (chip.f.shared_day ? " " + qsTr("Shared %1").arg(chip.f.shared_day) : "")
            }
        }
        FluentSurface {
            visible: chips.plan.extra > 0
            depth: mh2.hovered ? 4 : 2; radius: 6; color: root.th.surface
            width: 32; height: 41.33
            Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: qsTr("+%1").arg(chips.plan.extra); font.family: root.th.font; font.pixelSize: 12; color: root.ink }
            HoverHandler { id: mh2; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: chips.more() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("See %1 more items").arg(chips.plan.extra)
        }
    }

    // OneDrive's marks on a list icon (its colored-folder icon, measured on
    // testpc1 2026-11-27): a shared folder (anyone besides you, or a
    // shortcut) carries the People glyph in the folder colour's overlay
    // shade (12 px, 5 from the right, 8 from the foot at 32; 7 px bold, 3
    // and 6 at 20); a shortcut carries OneDrive's 12 px shortcut badge (its
    // odsp-media picture) at the corner (4 past it at 20).
    component IconOverlays: Item {
        id: ov
        property var item
        property int size: 32
        anchors.fill: parent
        readonly property bool shortcut: !!item && item.special === "shortcut"
        readonly property bool shared: !!item && item.is_folder && item.special !== "shortcuts" && (shortcut || item.sharing === "Shared")
        FluentIcon {
            visible: ov.shared
            readonly property int glyph: ov.size <= 20 ? 7 : 12
            x: ov.size - (ov.size <= 20 ? 3 : 5) - glyph; y: ov.size - (ov.size <= 20 ? 6 : 8) - glyph
            size: glyph; name: "people-12"
            color: root.th.highContrast ? "#000000" : (root.th.folderColors.find(c => c.code === String(ov.item && ov.item.folder_color ? ov.item.folder_color : "0")) || root.th.folderColors[0]).shades[5]
        }
        Image {
            visible: ov.shortcut
            x: ov.size <= 20 ? ov.size - 8 : ov.size - 12; y: x; width: 12; height: 12
            sourceSize: Qt.size(24, 24); smooth: true
            source: { Backends.core.emoticonsVersion; return visible ? Backends.core.cardImage("https://res.public.onecdn.static.microsoft/files/sp-client/odsp-media-5cc1cecc/images/addtoonedrive/shortcutbadge_12" + (root.th.dark || root.th.highContrast ? "_dark" : "") + ".svg") : "" }
        }
    }
    // OneDrive's Copilot ▾ (measured on testpc1 2026-11-27): 102.8 x 32,
    // radius 4; its Copilot glyph (16, 4 in) in the text colour, Copilot's
    // own colours on hover (OneDrive's odsp-media picture), "Copilot" 14 px
    // #616161 at 30 and a 12 px chevron at 78.8. Its menu (Fabric, 232
    // wide) has Ask a question (ChatSparkle), which opens the Copilot pane
    // for your files.
    /// The organization's policy leaves Copilot on (TASK-0501): else no
    /// Copilot ▾ (Ask a question) and no Summarize.
    readonly property bool copilotAllowed: { try { return JSON.parse(Backends.settings.managedPolicyJson()).copilot !== false } catch (e) { return true } }
    component CopilotCommand: Rectangle {
        id: cc
        width: 102.8; height: 32; radius: 4
        color: menu.opened ? root.th.pick("#EBEBEB", "#3D3D3D", "#1AEBFF") : cch.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
        FluentIcon { visible: !cch.hovered || root.th.highContrast || !coloured.ready; x: 4; y: 8; name: "copilot-16"; size: 16; color: root.th.onFill(cc, root.th.pick("#616161", "#D6D6D6", "#FFFFFF")) }
        Image {
            id: coloured
            readonly property bool ready: status === Image.Ready
            visible: cch.hovered && !root.th.highContrast && ready
            x: 4; y: 8; width: 16; height: 16; sourceSize: Qt.size(32, 32); smooth: true
            source: { Backends.core.emoticonsVersion; return Backends.core.cardImage("https://res.public.onecdn.static.microsoft/files/sp-client/odsp-media-5cc1cecc/images/copilot/svg/copilot_v2/ic_fluent_copilot_v2_16_color.svg") }
        }
        Text { x: 30; y: 9; text: qsTr("Copilot"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(cc, root.th.pick("#616161", "#D6D6D6", "#FFFFFF")) }
        FluentIcon { x: 80.8; y: 10; name: "chevron-down-12"; size: 12; color: root.th.onFill(cc, root.th.pick("#616161", "#D6D6D6", "#FFFFFF")) }
        HoverHandler { id: cch; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: menu.open() }
        MenuPopup {
            id: menu; fabric: true; fabricWidth: 232; x: 4; y: cc.height + 10
            items: [{ label: qsTr("Ask a question"), icon: "chat-sparkle-20" }]
            onPicked: i => odspCopilot.askQuestion()
        }
        Accessible.role: Accessible.ButtonMenu
        Accessible.name: qsTr("Copilot")
    }
    // The view switch and Details (and, on the title line, Sort ▾ first).
    component ViewControls: Row {
        property bool inBar: false
        spacing: 4
        BarCommand {
            visible: !parent.inBar
            label: qsTr("Sort"); icon: "arrow-sort-down-lines-16"; chevron: true; tip: qsTr("Sort all items by")
            onClicked: { sortMenu.items = root.sortMenuItems(); sortMenu.open() }
            MenuPopup { id: sortMenu; fabric: true; fabricWidth: 232; y: parent.height + 10; onPicked: i => root.pickSort(items[i].label) }
        }
        BarCommand {
            icon: root.listView === "tiles" ? "grid-16" : root.listView === "compact" ? "text-align-left-16" : "list-16"
            chevron: true; tip: qsTr("Switch view options")
            onClicked: viewMenu.open()
            MenuPopup {
                id: viewMenu; fabric: true; fabricWidth: 232; y: parent.height + 10
                items: root.viewItems
                onPicked: i => root.listView = ["list", "compact", "tiles"][i]
            }
        }
        BarCommand {
            label: qsTr("Details"); icon: "panel-right-16"; tip: qsTr("Open the details pane")
            pressed: details.visible
            onClicked: root.toggleDetails(root.selection.length === 1 ? root.selection[0] : null)
        }
    }
    component Tile: Item {
        id: tile
        required property var modelData
        readonly property bool sel: root.selectedIds.indexOf(modelData.id) >= 0
        readonly property bool hot: tileHover.hovered || sel
        width: Od.TILE_WIDTH; height: Od.TILE_HEIGHT
        // Its picture: the one that came in, else asked for once the tile
        // has stayed on screen a moment (tiles flown past ask for none).
        property string thumb: ""
        property var stopThumb: null
        Component.onCompleted: {
            root.perfTilesBuilt++
            if (modelData.is_folder) return
            thumb = root.thumbNow(modelData.id)
            if (!thumb) thumbDwell.start()
        }
        Component.onDestruction: if (stopThumb) stopThumb()
        Timer { id: thumbDwell; interval: 120; onTriggered: tile.stopThumb = root.watchThumb(tile.modelData, p => tile.thumb = p) }
        FluentSurface {
            visible: tile.hot
            anchors.fill: parent; radius: 12; depth: 4
            color: tile.sel ? root.selectedFill : root.th.surface
        }
        Rectangle {
            id: hcFill7
            visible: tile.hot
            x: parent.width - 30; y: 12; width: 18; height: 18; radius: 9
            color: tile.sel ? root.accent : root.th.surface
            border.width: tile.sel ? 0 : 1; border.color: root.strong
            FluentIcon { visible: tile.sel; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.th.onFill(hcFill7, "white") }
            TapHandler { onTapped: root.toggle(tile.modelData) }
            Accessible.role: Accessible.CheckBox
            Accessible.name: tile.modelData.name
            Accessible.checked: tile.sel
        }
        // A folder: the art and its count. OneDrive's FolderCover signal
        // (its tiles' bundle, measured beside Teams on testpc1 2026-11-27):
        // a shared folder or a shortcut carries the 16 px People glyph in
        // the count's shade 7 inside the drawing's bottom right corner (the
        // drawing spans 7 to 105 across and ends 78.5 down); a shortcut
        // also the 20 px shortcut badge 10 past that corner; the Shortcuts
        // folder is the blue company folder with its building there and
        // the count in #032F54.
        Item {
            id: cover
            visible: tile.modelData.is_folder
            x: 32; y: 24; width: 112; height: 80
            readonly property bool company: tile.modelData.special === "shortcuts"
            readonly property bool shortcut: tile.modelData.special === "shortcut"
            readonly property bool shared: !company && (shortcut || tile.modelData.sharing === "Shared")
            readonly property color ink: company ? "#032F54" : actions.colorFor(tile.modelData.folder_color).shades[5]
            Item {
                anchors.fill: parent; clip: true
                FluentIcon {
                    x: 0; y: -16; size: 112
                    name: cover.company ? "ft-companyfolder-32" : "ft-folder-32"
                    swaps: cover.company ? ({ "#FAFAFA": "none" }) : root.folderSwaps(tile.modelData.folder_color)
                }
            }
            Text { x: 14; y: 56; textFormat: Text.PlainText; text: tile.modelData.child_count || 0; font.family: root.th.font; font.pixelSize: 14; color: cover.ink }
            FluentIcon {
                visible: cover.shared || cover.company
                x: 82; y: 56; size: 16; name: cover.company ? "building-20" : "people-16"
                color: root.th.highContrast ? "#000000" : cover.ink
            }
            Image {
                visible: cover.shortcut
                x: 95; y: 68.5; width: 20; height: 20
                sourceSize: Qt.size(40, 40); smooth: true
                source: { Backends.core.emoticonsVersion; return visible ? Backends.core.cardImage("https://res.public.onecdn.static.microsoft/files/sp-client/odsp-media-5cc1cecc/images/addtoonedrive/shortcutbadge_20" + (root.th.dark || root.th.highContrast ? "_dark" : "") + ".svg") : "" }
            }
        }
        // A file: its picture (or type icon) with the app's badge.
        Rectangle {
            visible: !tile.modelData.is_folder
            x: 51; y: 16; width: 74; height: 96; radius: 4
            color: root.th.surface
            border.width: 0.67; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
            Image {
                id: thumbImg
                anchors.fill: parent; anchors.margins: 1
                source: tile.thumb
                // Decoded at the tile's size, off the GUI thread.
                sourceSize: Qt.size(144, 192)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
            FluentIcon { visible: !thumbImg.source.toString(); anchors.centerIn: parent; size: 32; name: root.fileIcon(tile.modelData.kind) }
            Rectangle {
                visible: !!root.badge(tile.modelData.kind)
                x: 6; y: parent.height - 30; width: 24; height: 24; radius: 4; color: root.th.hc("white", "#000000")
                border.width: 0.67; border.color: root.th.hc("#E0E0E0", "#FFFFFF")
                FluentIcon { anchors.centerIn: parent; size: 16; name: root.badge(tile.modelData.kind) }
            }
        }
        Text {
            x: 8; y: 117; width: parent.width - 16; height: 30
            horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: tile.modelData.name
            font.family: root.th.font; font.pixelSize: 14; color: root.ink
            font.underline: tile.modelData.is_folder && tileHover.hovered
        }
        Text {
            visible: tile.modelData.is_folder
            x: 8; y: 141; width: parent.width - 16
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: tile.modelData.modified_text || ""
            font.family: root.th.font; font.pixelSize: 14; color: root.ink
        }
        HoverHandler { id: tileHover; cursorShape: Qt.PointingHandCursor; onHoveredChanged: hovered ? tileDwell.restart() : tileDwell.stop() }
        Timer { id: tileDwell; interval: 250; onTriggered: root.prefetch(tile.modelData) }
        TapHandler {
            onTapped: (ev, button) => (point.modifiers & Qt.ControlModifier) ? root.toggle(tile.modelData) : tile.modelData.remote_id && tile.modelData.is_folder ? root.openFolder(tile.modelData.name, tile.modelData.remote_drive_id, tile.modelData.remote_id) : tile.modelData.is_folder ? root.openFolder(tile.modelData.name, tile.modelData.drive_id, tile.modelData.id) : root.selectOnly(tile.modelData)
            onDoubleTapped: if (!tile.modelData.is_folder && tile.modelData.web_url) Backends.files.openFile(tile.modelData.web_url, tile.modelData.name, JSON.stringify(tile.modelData))
        }
        TapHandler { acceptedButtons: Qt.RightButton; onTapped: (ev) => actions.popup(tile.modelData, tile, ev.position.x, ev.position.y) }
        Accessible.role: Accessible.ListItem
        Accessible.name: (modelData.is_folder ? qsTr("Folder %1") : qsTr("File %1")).arg(modelData.name)
        Accessible.selected: sel
    }
    // The table's header cell: 14/600 #616161 at 10.67, 49 tall. A sortable
    // column shows ↑ / ↓ when sorted and a chevron; a click opens its menu
    // (Ascending, Descending).
    // Teams' menus (OneDrive's wording per column, measured 2026-11-19):
    // Name: Ascending / Descending; Modified: Older to newer / Newer to
    // older; Modified By: A to Z / Z to A; File size: Smaller to larger /
    // Larger to smaller; then Column settings ▸ (Widen column, Narrow
    // column), which Sharing has alone and Activity not at all.
    component ListHead: Item {
        id: lh
        property string label
        property string field: ""
        /// The column, for Column settings ▸ (in a folder).
        property string col: ""
        readonly property bool settings: !!col && root.view === "folder" && !table.narrow
        /// Filter by's field ("Modified", "Editor"), in a folder.
        readonly property string filterField: root.view !== "folder" ? "" : field === "modified" ? "Modified" : field === "modified_by" ? "Editor" : ""
        readonly property int filterCount: filterField ? root.filterOf(filterField).values.length : 0
        readonly property bool hasMenu: !!field || settings
        readonly property var sortWords: ({ name: [qsTr("Ascending"), qsTr("Descending")], modified: [qsTr("Older to newer"), qsTr("Newer to older")],
                                            modified_by: [qsTr("A to Z"), qsTr("Z to A")], size: [qsTr("Smaller to larger"), qsTr("Larger to smaller")] })[field] || [qsTr("Ascending"), qsTr("Descending")]
        height: 49
        Row {
            x: 10.67; y: 14.83; spacing: 6
            Text { textFormat: Text.PlainText; text: lh.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink; width: Math.min(implicitWidth, lh.width - 40); elide: Text.ElideRight }
            FluentIcon { visible: !!lh.field && root.sortField === lh.field; y: 3; size: 12; name: root.sortAsc ? "arrow-up-12" : "arrow-down-12"; color: root.th.pick("#605E5C", "#D6D6D6", "#FFFFFF") }
            // A filtered column shows OneDrive's funnel after its name.
            FluentIcon { visible: lh.filterCount > 0; y: 1; size: 16; name: "funnel-16"; color: root.th.pick("#605E5C", "#D6D6D6", "#FFFFFF") }
            FluentIcon { visible: lh.hasMenu; y: 4; size: 10; name: "chevron-down-12"; color: root.th.pick("#605E5C", "#D6D6D6", "#FFFFFF") }
        }
        HoverHandler { enabled: lh.hasMenu; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: lh.hasMenu; onTapped: headMenu.open() }
        function openMenuForTest() { headMenu.open(); return headMenu.items.map(i => i.separator ? "-" : i.label + (i.submenu ? " ▸ " + i.submenu.map(s => s.label).join(", ") : "")) }
        function pickForTest(i, j) { if (j === undefined) headMenu.picked(i); else headMenu.subPicked(i, j); headMenu.close() }
        MenuPopup {
            id: headMenu
            fabric: true; fabricWidth: 232
            x: 2; y: 46
            // Modified and Modified By add Filter by ("Filter by (N)", ticked,
            // once filtered), as OneDrive's column menu.
            items: (lh.field ? [{ label: lh.sortWords[0], checked: root.sortField === lh.field && root.sortAsc }, { label: lh.sortWords[1], checked: root.sortField === lh.field && !root.sortAsc }] : [])
                .concat(lh.filterField ? [{ separator: true }, { label: lh.filterCount ? qsTr("Filter by (%1)", "x.odsp.fb.i:695.columnMenuFilterByWithNumber").arg(lh.filterCount) : qsTr("Filter by"), checked: lh.filterCount > 0 }] : [])
                .concat(lh.field && lh.settings ? [{ separator: true }] : [])
                .concat(lh.settings ? [{ label: qsTr("Column settings"), submenu: [{ label: qsTr("Widen column") }, { label: qsTr("Narrow column") }] }] : [])
            onPicked: i => {
                if (lh.field && i < 2) { root.sortField = lh.field; root.sortAsc = i === 0 }
                else if (lh.filterField && i === 3) filterPane.openFor(lh.filterField, lh.label)
            }
            onSubPicked: (i, j) => root.resizeColumn(lh.col, j === 0)
        }
        Accessible.role: lh.field ? Accessible.Button : Accessible.ColumnHeader
        Accessible.name: root.sortField === field && field ? (root.sortAsc ? qsTr("%1, sorted ascending") : qsTr("%1, sorted descending")).arg(label) : label
    }
    // A row's text cell: 14 px at 12, 14 down; `tip` shows on hover (the
    // Modified column's full date).
    component RowCell: Item {
        property alias text: rt.text
        property string tip: ""
        property real ty: 14
        height: 49
        Text {
            id: rt
            textFormat: Text.PlainText
            x: 12; y: parent.ty; width: parent.width - 20
            elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: 14; color: root.ink
            HoverHandler { id: rth }
            ToolTip.visible: rth.hovered && parent.tip.length > 0
            ToolTip.text: parent.tip
            ToolTip.delay: 500
        }
    }
    // A command bar button: 32 tall, a 16 px glyph at 8, the label (14 px)
    // at 32, an optional 12 px chevron; 8 px either side.
    component BarCommand: Rectangle {
        id: bc
        property bool pressed: false
        property string label
        property string icon
        property string tip
        property bool chevron: false
        signal clicked()
        height: 32; radius: 4
        width: 8 + 16 + (label ? 8 + bcText.implicitWidth : 0) + (chevron ? 4 + 16 : 0) + 8
        color: bc.pressed ? root.th.pick("#EBEBEB", "#3D3D3D", "#1AEBFF") : bch.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
        FluentIcon { x: 8; y: 8; name: bc.icon; size: 16; color: root.th.onFill(bc, bc.icon.startsWith("ft-") ? root.th.hc("#212121", "#FFFFFF") : root.ink) }
        Text { id: bcText; visible: !!bc.label; x: 32; y: 9; textFormat: Text.PlainText; text: bc.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(bc, root.ink) }
        FluentIcon { visible: bc.chevron; x: bcText.x + bcText.implicitWidth + 6; y: 10; name: "chevron-down-12"; size: 12; color: root.th.onFill(bc, root.ink) }
        HoverHandler { id: bch; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: bc.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: bc.tip
    }
    // The 28 px buttons after a hovered row's name (16 px #605E5C glyphs).
    component RowTool: Rectangle {
        id: rtool
        property string icon
        property string tip
        signal clicked()
        width: 28; height: 28; radius: 4
        color: rth2.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
        FluentIcon { anchors.centerIn: parent; name: rtool.icon; size: 16; color: root.th.onFill(rtool, root.th.pick("#605E5C", "#D6D6D6", "#FFFFFF")) }
        HoverHandler { id: rth2; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: rtool.clicked() }
        ToolTip.visible: rth2.hovered
        ToolTip.text: tip
        ToolTip.delay: 500
        Accessible.role: Accessible.Button
        Accessible.name: tip
    }
    component HeadCell: Item {
        id: headCell
        property string label
        height: 36
        Row {
            anchors.verticalCenter: parent.verticalCenter; spacing: 6
            Text { textFormat: Text.PlainText; text: headCell.label; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.textStrong }
        }
    }
    component Cell: Item {
        property alias text: t.text
        property bool strong: false
        height: 48
        Text {
            id: t
            textFormat: Text.PlainText
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 12; elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: root.th.base
            color: parent.strong ? root.th.text : root.th.textStrong
        }
    }

    FileDialog {
        id: uploadPicker
        title: qsTr("Upload files")
        fileMode: FileDialog.OpenFiles
        onAccepted: root.upload(root.here.drive_id, root.here.item_id,
            selectedFiles.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, ""))).join("\n"))
    }
    // Create or upload ▸ Folder upload: a folder and all in it.
    FolderDialog {
        id: folderUploadPicker
        title: qsTr("Upload folder")
        onAccepted: root.upload(root.here.drive_id, root.here.item_id, decodeURIComponent(selectedFolder.toString().replace(/^file:\/\//, "")))
    }
    // Create or upload's new files (TASK-0638).
    CreateFiles {
        id: createFiles
        ui: root.th; filesApi: Backends.files; mainApi: Backends.core
        folder: ({ drive_id: root.here.drive_id, id: root.here.item_id })
        onNewFolder: folderDialog.open()
        onUploadFiles: uploadPicker.open()
        onUploadFolder: folderUploadPicker.open()
        onCreated: root.request(root.view, root.here.drive_id, root.here.item_id)
        onNotice: (state, title, detail) => actions.notice(state, title, detail)
    }
    // The upload's notice under the list, as Teams' ("Uploading <name> to
    // My files" with its bar, then "Uploaded ..."), for uploads here.
    Connections {
        target: Backends.files
        function onDriveUploadProgress(json) {
            let p = null
            try { p = JSON.parse(json) } catch (e) { return }
            if (p.tag !== root.uploadTag) return
            actions.uploadNotice(p, root.uploadPlace(p.folder_id))
        }
    }
    /// Where an upload went, as Teams names it: the folder, or "My files".
    function uploadPlace(folderId) {
        const t = root.trail.find(f => f.item_id === folderId)
        return t && t.name ? t.name : qsTr("My files")
    }
    /// Files dropped on the list upload into the folder shown (Teams'
    /// drag and drop; elsewhere they go into My files, as Create or upload).
    function dropUpload(urls) {
        const paths = urls.map(u => u.toString()).filter(u => u.startsWith("file://"))
            .map(u => decodeURIComponent(u.replace(/^file:\/\//, "")))
        if (!paths.length) return false
        if (!root.canWrite) return false
        root.upload(root.here.drive_id, root.here.item_id, paths.join("\n"))
        return true
    }
    Popup {
        id: folderDialog
        // (No meeting's people: a folder; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        anchors.centerIn: parent
        width: 380; padding: 20; modal: true
        onOpened: { folderName.text = ""; folderName.forceActiveFocus() }
        background: Rectangle { radius: 8; color: root.th.menu; border.color: root.th.dividerSoft }
        contentItem: Column {
            spacing: 14
            Text { text: qsTr("Create a folder"); font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold; color: root.th.text }
            Rectangle {
                width: 340; height: 32; radius: root.th.radius
                color: root.th.input; border.color: folderName.activeFocus ? root.th.brand : root.th.stroke
                TextInput {
                    id: folderName
                    x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                    font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text; clip: true
                    Keys.onReturnPressed: createFolder()
                    function createFolder() {
                        if (!text.trim()) return
                        root.newFolder(root.here.drive_id, root.here.item_id, text.trim()); folderDialog.close()
                    }
                    Text { visible: !folderName.text; text: qsTr("Enter your folder name"); color: root.th.textTertiary; font: folderName.font }
                    Accessible.name: qsTr("Folder name")
                }
            }
            Row {
                spacing: 8
                Rectangle {
                    id: hcFill8
                    width: 90; height: 32; radius: root.th.radius
                    color: root.th.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("Create"); color: root.th.onFill(hcFill8, "white"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
                    TapHandler { onTapped: folderName.createFolder() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Create")
                }
                Rectangle {
                    width: 90; height: 32; radius: root.th.radius
                    color: root.th.input; border.color: root.th.stroke
                    Text { anchors.centerIn: parent; text: qsTr("Cancel"); color: root.th.text; font.family: root.th.font; font.pixelSize: root.th.base }
                    TapHandler { onTapped: folderDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Cancel")
                }
            }
        }
    }
    // The item's More actions (Teams' OneDrive context menu), its
    // dialogs and notices.
    FileActions {
        id: actions
        anchors.fill: content
        favoriteIds: root.driveData.favorite_ids || []
        canWrite: root.canWrite
        folder: root.view === "folder" ? { drive_id: root.here.drive_id, item_id: root.here.item_id } : { drive_id: "-", item_id: "-" }
        // Shared's By you reloads By you's own list.
        onChanged: root.request(root.byYou ? "shared_by_you" : root.view, root.here.drive_id, root.here.item_id)
        onDeleteItem: it => root.remove(it.drive_id, it.id)
        onFavoriteItem: (it, on) => root.favorite(it.drive_id, it.id, on)
        onDownloadItem: it => root.download(JSON.stringify(it))
        onDetailsItem: it => details.item = it
        onPreviewItem: it => viewer.show(it, root.items)
    }

    // Preview: OneDrive's viewer over the whole view.
    FilePreview {
        id: viewer
        anchors.fill: parent
        z: 10
        actions: actions
        favoriteIds: root.favoriteIds
        onFavorite: (it, on) => root.favorite(it.drive_id, it.id, on)
        onDownload: it => root.download(JSON.stringify(it))
        onDetails: it => details.item = it
    }
    function previewForTest() { return viewer.stateForTest() }
    function previewBarForTest() { return viewer.barForTest() }
    function previewHookForTest() { return viewer }
    // Column settings (TASK-0189).
    // Filter by's pane (OneDrive's, measured on winpc 2026-11-20): 340 wide
    // at the right, full height, white with Fluent's panel shadow. Title
    // "Filter by '<column>'" (+ " (N)" with N ticked) 20/600 at 24,20, a
    // 32 px Close 30 from the right; Modified By has a people box
    // ("Enter a name or email address", 290x34 at 25,50) and @Me (a 32 row)
    // before each editor (40 rows, 24 px pictures); Modified lists the
    // dates (32 rows). Apply (80x32) and Clear all (84x32) sit 16 from the
    // bottom; Clear all only unticks, nothing changes until Apply, which
    // closes the pane. A person picked in the box is added, ticked.
    Item {
        id: filterPane
        property string field: ""
        property string title: ""
        property bool open: false
        /// The rows: [{value, label}] (@Me and people the box added first).
        property var options: []
        property var picked: []
        property var pickedLabels: []
        readonly property var current: root.filterOf(field)
        readonly property bool changed: JSON.stringify(picked) !== JSON.stringify(current.values)
        /// The backend's options for this field and this view's folder: an
        /// answer counts only while this view is the one the backend serves
        /// (OneDrive's own window may ask for its folder's meanwhile).
        property var served: ({})
        Connections {
            target: Backends.files
            function onDriveFilterValuesJsonChanged() {
                if (!filterPane.open || Place.owner() !== root.placeToken) return
                try { const v = JSON.parse(Backends.files.driveFilterValuesJson || "{}"); if (v.field === filterPane.field) filterPane.served = v } catch (e) {}
            }
        }
        /// Asks for the options again (taking the backend back).
        function reload() { if (open) { served = {}; Backends.files.driveFilterValues(field) } }
        readonly property var people: {
            try { const v = JSON.parse(Backends.files.driveFilterPeopleJson || "{}"); return v.query === peopleBox.text && peopleBox.text.length ? v.people || [] : [] } catch (e) { return [] }
        }
        property var added: []
        readonly property var rows: (field === "Editor" ? [{ value: "@Me", label: qsTr("@Me", "x.odsp.fb.i:2011.FilterByMeFilterOptionLabel") }] : [])
            .concat((served.values || []).filter(o => !added.some(a => a.value === o.value)))
            .concat(added)
            .concat(current.values.filter(v => v !== "@Me" && !(served.values || []).some(o => o.value === v) && !added.some(a => a.value === v))
                        .map(v => ({ value: v, label: (current.labels || [])[current.values.indexOf(v)] || v })))
        function openFor(f, label) {
            field = f; title = label; added = []
            picked = current.values.slice(); pickedLabels = (current.labels || []).slice()
            peopleBox.text = ""
            root.own()
            served = {}
            open = true
            Backends.files.driveFilterValues(f)
        }
        function toggle(o) {
            const i = picked.indexOf(o.value)
            if (i >= 0) { picked = picked.filter((v, j) => j !== i); pickedLabels = pickedLabels.filter((v, j) => j !== i) }
            else { picked = picked.concat([o.value]); pickedLabels = pickedLabels.concat([o.label]) }
        }
        function apply() { root.setFilter(field, picked, pickedLabels); open = false }
        visible: open
        anchors.fill: parent
        z: 50
        // A click outside closes it (Fluent's light-dismiss panel).
        MouseArea { anchors.fill: parent; onClicked: filterPane.open = false }
        FluentSurface {
            id: panel
            anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
            width: 340
            depth: 64; radius: 0
            color: root.th.surface
            MouseArea { anchors.fill: parent }
            Text {
                x: 24; y: 20; width: 240
                textFormat: Text.PlainText
                text: filterPane.picked.length ? qsTr("Filter by '%1' (%2)", "x.odsp.fb.o:8282.FilterSelectPanelTitleWithNumber").arg(filterPane.title).arg(filterPane.picked.length) : qsTr("Filter by '%1'", "x.odsp.fb.o:8282.FilterSelectPanelTitle").arg(filterPane.title)
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.pick("#616161", "#D6D6D6", "#FFFFFF")
            }
            Rectangle {
                x: 278; y: 18; width: 32; height: 32; radius: 4
                color: closeh.hovered ? root.th.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                HoverHandler { id: closeh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: filterPane.open = false }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Close")
            }
            Rectangle {
                id: boxFrame
                visible: filterPane.field === "Editor"
                x: 25; y: 50; width: 290; height: 34
                color: root.th.surface
                border.width: peopleBox.activeFocus ? 2 : 1
                border.color: peopleBox.activeFocus ? root.accent : root.th.pick("#605E5C", "#ADADAD", "#FFFFFF")
                TextField {
                    id: peopleBox
                    anchors.fill: parent; anchors.margins: 2
                    leftPadding: 6; background: null
                    placeholderText: qsTr("Enter a name or email address")
                    font.family: root.th.font; font.pixelSize: 13
                    onTextEdited: if (text.length) Backends.files.driveFilterPeople(text)
                }
            }
            Column {
                x: 25; y: filterPane.field === "Editor" ? 97 : 49
                width: 290
                Repeater {
                    model: filterPane.rows
                    Item {
                        id: frowItem
                        required property var modelData
                        readonly property bool person: filterPane.field === "Editor" && modelData.value !== "@Me"
                        readonly property bool ticked: filterPane.picked.indexOf(modelData.value) >= 0
                        width: 290; height: person ? 40 : 32
                        Rectangle {
                            id: box
                            x: 8; y: (parent.height - 16) / 2; width: 16; height: 16; radius: 2
                            color: frowItem.ticked ? root.accent : root.th.surface
                            border.width: frowItem.ticked ? 0 : 1; border.color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                            FluentIcon { visible: frowItem.ticked; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.th.onFill(box, "white") }
                        }
                        Avatar { visible: frowItem.person; x: 36; y: 8; size: 24; name: frowItem.modelData.label; colorful: true }
                        Text {
                            x: frowItem.person ? 72 : 32; y: (parent.height - height) / 2
                            textFormat: Text.PlainText
                            text: frowItem.modelData.label
                            font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#616161", "#D6D6D6", "#FFFFFF")
                        }
                        TapHandler { onTapped: filterPane.toggle(frowItem.modelData) }
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: frowItem.modelData.label
                        Accessible.checked: frowItem.ticked
                    }
                }
            }
            // The box's suggestions: 260 wide, 54 rows, 40 px pictures.
            Rectangle {
                visible: filterPane.field === "Editor" && peopleBox.activeFocus && filterPane.people.length > 0
                x: 25; y: 88; width: 260; height: filterPane.people.length * 54
                color: root.th.surface; radius: 4; z: 5
                border.width: 1; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
                Column {
                    Repeater {
                        model: filterPane.people
                        Rectangle {
                            id: sug
                            required property var modelData
                            width: 260; height: 54
                            color: sugh.hovered ? root.th.pick("#F0F0F0", "#3D3D3D", "#1AEBFF") : "transparent"
                            Avatar { x: 12; y: 7; size: 40; name: sug.modelData.name; colorful: true }
                            Text { x: 60; y: 17; textFormat: Text.PlainText; text: sug.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#616161", "#D6D6D6", "#FFFFFF") }
                            HoverHandler { id: sugh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: filterPane.pickPerson(sug.modelData) }
                            Accessible.role: Accessible.Button
                            Accessible.name: sug.modelData.name
                        }
                    }
                }
            }
            Rectangle {
                id: applyBtn
                x: 25; anchors.bottom: parent.bottom; anchors.bottomMargin: 16
                width: 80; height: 32; radius: 4
                readonly property bool on: filterPane.changed
                color: on ? (aph.hovered ? root.th.pick("#4F52B2", "#7579EB") : root.accent) : root.th.surface
                border.width: on ? 0 : 1; border.color: root.th.pick("#EBEBEB", "#3D3D3D", "#FFFFFF")
                Text { anchors.centerIn: parent; text: qsTr("Apply", "x.odsp.fb.o:8282.ApplyFilterButtonLabel"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: applyBtn.on ? root.th.onFill(applyBtn, "white") : root.th.pick("#D1D1D1", "#5C5C5C", "#3FF23F") }
                HoverHandler { id: aph; enabled: applyBtn.on; cursorShape: Qt.PointingHandCursor }
                TapHandler { enabled: applyBtn.on; onTapped: filterPane.apply() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Apply", "x.odsp.fb.o:8282.ApplyFilterButtonLabel")
            }
            Rectangle {
                id: clearBtn
                x: 25 + 80 + 8; anchors.bottom: parent.bottom; anchors.bottomMargin: 16
                width: 84; height: 32; radius: 4
                readonly property bool on: filterPane.picked.length > 0
                color: clh.hovered && on ? root.th.rowHover : root.th.surface
                border.width: 1; border.color: on ? root.th.pick("#D1D1D1", "#666666", "#FFFFFF") : root.th.pick("#EBEBEB", "#3D3D3D", "#FFFFFF")
                Text { anchors.centerIn: parent; text: qsTr("Clear all", "x.odsp.fb.o:8282.ClearAllButtonLabel"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: clearBtn.on ? root.th.pick("#242424", "#FFFFFF", "#FFFFFF") : root.th.pick("#D1D1D1", "#5C5C5C", "#3FF23F") }
                HoverHandler { id: clh; enabled: clearBtn.on; cursorShape: Qt.PointingHandCursor }
                TapHandler { enabled: clearBtn.on; onTapped: { filterPane.picked = []; filterPane.pickedLabels = [] } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear all", "x.odsp.fb.o:8282.ClearAllButtonLabel")
            }
        }
        function pickPerson(p) {
            const o = { value: p.name, label: p.name }
            if (!rows.some(r => r.value === o.value)) added = added.concat([o])
            if (picked.indexOf(o.value) < 0) toggle(o)
            peopleBox.text = ""
        }
    }
    // Filter by (TASK-0236).
    function filterPaneForTest(field) {
        const lh = field === "Modified" ? columnHeadForTest("modified") : columnHeadForTest("modified_by")
        if (lh) lh.pickForTest(3)
        return filterPane.open
    }
    function closeFilterPaneForTest() { filterPane.open = false }
    function filterPaneStateForTest() { return { open: filterPane.open, field: filterPane.field, rows: filterPane.rows, picked: filterPane.picked, changed: filterPane.changed, served: filterPane.served } }
    function filterTickForTest(value) { const o = filterPane.rows.find(r => r.value === value); if (o) filterPane.toggle(o); return filterPane.picked }
    function filterTypeForTest(text) { peopleBox.text = text; Backends.files.driveFilterPeople(text) }
    function filterPickPersonForTest(name) { const p = filterPane.people.find(x => x.name === name); if (p) filterPane.pickPerson(p); return !!p }
    function filterApplyForTest() { filterPane.apply() }
    function filterClearAllForTest() { filterPane.picked = []; filterPane.pickedLabels = [] }
    function filtersForTest() { return { filters: root.filters, shown: root.shown.map(i => i.name) } }

    function columnsForTest() { return { width: table.width, base: table.base.map(x => Math.round(x * 100) / 100), widths: table.widths, grid: table.gridWidth, stored: columnWidths, narrow: table.narrow, extended: table.extended, metaLine: table.metaLine } }
    function columnHeadForTest(col) { for (let i = 0; i < headRow.children.length; i++) { const h = headRow.children[i]; if (h.col === col || (!col && h.label === qsTr("Activity"))) return h } return null }
    function columnMenuForTest(col) { const h = columnHeadForTest(col); return h ? (h.hasMenu ? h.openMenuForTest() : []) : null }
    function columnResizeForTest(col, wider) { resizeColumn(col, wider) }
    function columnDragForTest(col, px) { setColumnWidth(col, Math.max(table.base[table.keys.indexOf(col) + 1], px)) }
    function columnResetForTest() { const all = Object.assign({}, allColumnWidths); delete all[here.drive_id || "me"]; allColumnWidths = all; Backends.settings.setSetting("oneDriveColumnWidths", JSON.stringify(all)) }
    function previewStepForTest(d) { viewer.step(d) }
    function previewCloseForTest() { viewer.close() }

    // Test harness hooks
    /// Home's layout (harness --onedrive-narrow-test): the pane, the card
    /// and the Recent row, in this view's coordinates.
    function homeLayoutForTest() {
        const at = it => { var p = it.mapToItem(root, 0, 0); return [Math.round(p.x * 100) / 100, Math.round(p.y * 100) / 100, Math.round(it.width * 100) / 100] }
        return Object.assign({ width: root.width, nav: pane.visible, card: at(card), shows: (driveData || {}).view || "", asked: asked ? asked.view : "",
                               token: placeToken, served: Place.owner() }, spartanHead.layoutForTest())
    }
    /// Narrow Name cells (harness --onedrive-fold-test): Home's and Shared's
    /// list, or the files table's columns and first rows.
    function foldForTest(n) {
        if (root.spartan) return spartanList.foldForTest(n)
        const r2 = x => Math.round(x * 100) / 100
        return { width: r2(table.width), base: table.base.map(r2), extended: table.extended, metaLine: table.metaLine,
                 rows: items.slice(0, n || 6).map(i => ({ name: i.name, shared: i.sharing === "Shared", activity: i.activity ? i.activity.kind : "" })) }
    }
    function openPillMenuForTest() { spartanHead.openPillMenuForTest() }
    function closePillMenusForTest() { spartanHead.closePillMenusForTest() }
    function pillMenuForTest() { return spartanHead.pillMenuForTest() }
    /// Show row `i` as hovered (grabToImage has no pointer).
    property int hoverForTest: -1
    function selectForTest(names) { selectedIds = items.filter(i => names.indexOf(i.name) >= 0).map(i => i.id); return selectedIds.length }
    function openQuickForTest(label) { const q = actions.quickAccess.find(x => x.label === label); if (q) { root.trail = []; root.openFolder(q.label, q.drive_id, "") } return !!q }
    function folderBarForTest() { return folderBar.visible ? folderBar.commands.map(c => c.label) : [] }
    function folderBarRunForTest(label) { actions.actMany([root.hereItem], label) }
    function barForTest() { return { commands: selBar.commands.map(c => c.label || "···"), more: selBar.more.map(c => c.label), count: root.selection.length } }
    function barRunForTest(label) { selBar.run(label) }
    function setViewForTest(v) { listView = v }
    function sortForTest(f, asc) { sortField = f; sortAsc = asc; return shown.map(i => i.name) }
    function folderDetailsForTest() { selectedIds = []; toggleDetails(null) }
    function detailsForTest() { return details.stateForTest() }
    function detailsScrollForTest(y) { details.scrollForTest(y) }
    function detailsBellForTest() { details.bellForTest() }
    function detailsReloadForTest() { details.load() }
    function detailsCommentForTest(t) { details.commentForTest(t) }
    function detailsDeleteCommentForTest(t) { return details.deleteCommentForTest(t) }
    function detailsCommentsForTest() { return details.commentsForTest() }
    function detailsEditCommentForTest(t, to) { return details.editCommentForTest(t, to) }
    function detailsReplyForTest(t, r) { return details.replyForTest(t, r) }
    function detailsStartEditForTest(t) { return details.startEditForTest(t) }
    function openDetailsForTest(name) { const it = items.find(i => i.name === name); details.item = it || null; return !!it }
    function barCloseForTest() { openMenu.close(); moreMenu.close() }
    function rowsForTest() { return items.map(i => [i.name, i.modified_text, i.modified_title, i.modified_by, i.is_folder ? itemCount(i.child_count) : size(i.size), i.sharing, i.is_new ? "new" : "", i.activity ? i.activity.text + " " + i.activity.time : ""].join(" | ")) }
    function newFolderForTest(name) { root.newFolder(root.here.drive_id, root.here.item_id, name) }
    // Create or upload (TASK-0638).
    function createMenuForTest() { createMenu.open(); return createFiles.items.map(i => i.separator ? "|" : i.label) }
    function closeCreateMenuForTest() { createMenu.close() }
    function createForTest(key) { createMenu.close(); createFiles.act(key) }
    function createFilesForTest() { return createFiles }
    function noticeForTest() { return actions.stateForTest().toast }
    function dropForTest(paths) { return root.dropUpload(paths.map(p => "file://" + p)) }
    function restoreTestFolders() {
        const ids = root.deleted.filter(d => d.name === "OST drive test").map(d => d.id)
        if (ids.length) root.restore(ids[0])
        return ids.length
    }
    function purgeTestFolders() {
        const ids = root.deleted.filter(d => d.name === "OST drive test").map(d => d.id)
        if (ids.length) root.purge(ids.join(","))
        return ids.length
    }
    function deleteForTest(name) {
        const it = root.items.find(i => i.name === name)
        if (it) root.remove(it.drive_id, it.id)
        return !!it
    }
}
