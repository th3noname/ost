// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Shapes
import com.ost.desktop
import "local_date.mjs" as LocalDate
import "html_attr.mjs" as HtmlAttr
import "command_bar.mjs" as CommandBar
import "online_default.mjs" as OnlineDefault
import "rsvp_day.mjs" as RsvpDay
import "series_start.mjs" as SeriesStart
import "body_colors.mjs" as BodyColors
import "meeting_join.mjs" as MeetingJoin
import "activity_meeting.mjs" as ActivityMeeting
import "series_kept.mjs" as SeriesKept
import "new_meeting_options.mjs" as PaneOptions

// Teams' own scheduling form ("calv2": New meeting, a channel meeting, the
// organizer's meeting details) and the attendee's event page, measured in
// Teams on the web as ost-test1 (2026-11-17, CSS px at 1x):
// - the header, 61 tall with a divider: a 32 x 32 brand calendar tile at
//   20, the title 18/700 at 60, then the tabs (56 tall, 14 px, the picked
//   one 600 with a 3 px brand line under it): Details, Scheduling
//   Assistant (an existing meeting: Chat, Details, Scheduling Assistant);
//   at the right Save / Send (or Join) 96 x 32 brand, then
//   Close 96 x 32 white with a #D1D1D1 border, both 14/600, 8 apart, 8 in;
// - the command bar, 40 tall with a divider: "Show as: Busy ▾",
//   "Category: None ▾" (greyed with a channel), "…"; an existing meeting
//   you organise starts with "✕ Cancel meeting" (brand 14/600) and "Copy
//   link"; an invitation's: Accept, Tentative, Decline, RSVP with
//   note (a series asks This event / All events in the series first);
// - the fields from x 74, 1037 wide, their 20 px icons in 32 x 32 boxes at
//   32: the title (34 tall), the attendees (50, "+ Optional" at the right),
//   Facilitator (38, white with a #D1D1D1 border, a switch), the dates and
//   times (32: date 134, time 100 with a ▾, →, end date, end time, the
//   duration 14/500, All day), Suggested times (attendees only), the
//   repeat (154, "Does not repeat ▾"), the channel ("Add channel"), the
//   location (50, with "Online meeting" and its switch), the details (a
//   rich editor with Teams' toolbar) and "Add an agenda" (44), 14 apart
//   (the attendees 4 above Facilitator); inputs #F5F5F5, radius 4, a 2 px
//   brand line under the focused one;
// - the Options pane at the right (lobby bypass, record automatically,
//   More options), Tracking for an existing meeting (organizer, then the
//   attendees grouped by their response).
Item {
    id: root
    property string mode: "new"
    property var event: ({})
    /// That day's events around this one, for the RSVP popover's day view
    /// (the calendar sets them when it shows the page beside Activity).
    property var dayEvents: []
    /// The window's theme, typed (one context lookup for what reads it
    /// through root: the RSVP popover).
    readonly property Theme th: theme
    property var detail: ({})
    property var teams: []
    property var people: []
    property var me: ({})
    property var freeBusy: ({})
    signal searchPeople(string query)
    signal availabilityWanted(var mails)
    signal submit(var form)
    signal closed()
    /// scope: "" (an event that doesn't repeat), "occurrence", "following"
    /// or "series".
    signal cancelMeeting(string note, string scope)
    signal respond(string response, bool sendResponse, string note, bool series)
    /// Add to calendar (a team calendar's meeting, Teams' AddToMyCalendar).
    signal addToCalendar()
    /// Forward meeting's Forward: the people ([{address, name}]) and the
    /// optional note.
    signal forwardMeeting(var people, string note)
    signal join()
    signal openChat()
    /// A picture opened from a tab (an invitation's Shared): the image
    /// viewer, as a chat's Shared tab opens it.
    signal openImages(var list, int index, var message)
    /// The meeting's chat at a message (an invitation's Shared: Go to chat).
    signal openChatAt(string thread, string messageId)
    signal copyLink()
    /// A command of Outlook's event form the calendar carries out for the
    /// event (CalendarView.tileAct's: "owa:Forward", "owa:Duplicate",
    /// "owa:Print", "owa:Save as .ics", "owa:Propose new time",
    /// "owa:Breakout rooms", "copy", "charm:<n>", "showAs:<v>", "cat:<name>",
    /// "private", "reminder:<min>", "patch:<json>", "delete", "apps",
    /// "options", "popout").
    signal command(string act)
    /// The page bar's commands (its buttons, its menus and what it folds
    /// under …): sent as command(act), or held in commandLogForTest while a
    /// test has it set (barFoldTestForTest: nothing reaches the server).
    property var commandLogForTest: null
    function barCommand(act) {
        if (root.commandLogForTest) root.commandLogForTest.push(act)
        else root.command(act)
    }
    /// Test hook (--cal-bar-fold-test): with the bar folded, a pick from its
    /// … does what the bar's own button or menu does: Print (a plain item),
    /// the first category under Categories and Private (submenus). Each
    /// is run both ways with the commands held and the form's categories
    /// and privacy put back after. {fold, folded, cases: [{name, bar, fold,
    /// same}]} (same: the commands and the form's state match, and there
    /// was a command).
    function barFoldTestForTest() {
        var cases = []
        function run(name, viaBar, viaFold) {
            var cats = root.eventCategories.slice(), sens = root.sensitivity
            var out = []
            for (var k = 0; k < 2; k++) {
                root.commandLogForTest = []
                if (k === 0) viaBar(); else viaFold()
                out.push({ log: root.commandLogForTest.slice(), cats: root.eventCategories.slice(), sens: root.sensitivity })
                root.eventCategories = cats
                root.sensitivity = sens
            }
            root.commandLogForTest = null
            cases.push({ name: name, bar: out[0], fold: out[1], same: JSON.stringify(out[0]) === JSON.stringify(out[1]) && out[0].log.length > 0 })
        }
        var f = obMoreMenu.foldedItems
        var at = it => f.findIndex(x => x.item === it)
        if (at(obPrint) >= 0) run("print", () => obPrint.clicked(), () => obMoreMenu.picked(at(obPrint)))
        if (at(obCats) >= 0 && (root.categories || []).length) run("categories", () => obCatsMenu.picked(0), () => obMoreMenu.subPicked(at(obCats), 0))
        if (at(obPrivate) >= 0) run("private", () => obPrivateMenu.picked(0), () => obMoreMenu.subPicked(at(obPrivate), 0))
        return JSON.stringify({ fold: obLeft.fold, folded: f.map(x => x.label), cases: cases })
    }
    /// Copilot with a prompt (a Prepare chip, Add a room); "" opens it.
    signal copilotPrompt(string label)

    // ── what the calendar gives Outlook's form ──────────────────────
    /// The charms (CalendarView.charms: [id, name, icon, label]) and this
    /// event's charm id.
    property var charms: []
    property int charm: 0
    /// A Copilot licence: the Copilot button, the Prepare card, Add a room.
    property bool copilot: false
    /// Your master categories ([{name, color}]) and their tag colours.
    property var categories: []
    property var categoryTagOf: null

    // ── the form's state ────────────────────────────────────────────
    property string editingId: ""
    property var required: []          // [{address, name}]
    property var optional: []
    property bool showOptional: false
    property date startAt: new Date()
    /// An update's old time ({start, end} in ms), from the Activity item
    /// that opened the page beside the feed (its link's context,
    /// notification.data.oldTime, as Teams 26334 reads it: cal38); null
    /// otherwise.
    property var previousTime: null
    /// An invitation's page beside Activity: Teams' details column
    /// (inviteFields), not the form's fields (TASK-0913).
    readonly property bool inviteLayout: teamsPage && readOnly && !outlookPage && existing
    /// Hide meeting info folds the place row away and Show meeting info
    /// brings it back; the description stays (Teams 26334, cal40).
    property bool meetingInfoShown: true
    // ── An invitation's notes (Add an agenda; TASK-0936) ──
    /// The backend's notes requests (call_notes_request) and its replies.
    readonly property var notesBackend: backend
    /// The organizer the meeting's collab object files its notes under:
    /// the join link's (their own tenant), else the one Graph named in yours.
    readonly property string notesOrganizer: MeetingJoin.joinOrganizer(event.join_url)
        || (organizerOid ? organizerOid + "@" + (notesBackend.tenantId() || "") : "")
    /// Whether the meeting's notes can be read and made (a Teams meeting
    /// whose chat, organizer and calendar id are known); otherwise no row.
    readonly property bool notesPossible: online && !!meetingThread && !!notesOrganizer && !!event.ical_uid
    /// Their state and race rules (InviteNotes.qml, tst_invite_notes.qml).
    InviteNotes {
        id: invNotes
        backend: root.notesBackend
        meeting: ({ threadId: root.meetingThread, organizer: root.notesOrganizer, title: root.event.subject || "",
                    joinUrl: root.event.join_url || "", iCalUid: root.event.ical_uid || "" })
        possible: root.notesPossible
        active: root.inviteLayout
    }
    /// Teams' time-change banner (cal34): the new time, then the old one
    /// struck through, while they differ.
    /// (An all-day event's by its days: the page's first and last, the
    /// old range's floating dates, its end exclusive.)
    readonly property bool timeChanged: inviteLayout && !!previousTime && !isNaN(previousTime.start) && !isNaN(previousTime.end)
        && (allDay ? !ActivityMeeting.sameDays(previousDays, currentDays)
                   : previousTime.start !== startAt.getTime() || previousTime.end !== endAt.getTime())
    readonly property var currentDays: ({ first: new Date(startAt.getFullYear(), startAt.getMonth(), startAt.getDate()),
                                          last: new Date(endAt.getFullYear(), endAt.getMonth(), endAt.getDate()) })
    readonly property var previousDays: previousTime ? ActivityMeeting.allDayDays(previousTime.start, previousTime.end) : null
    /// An all-day range as the banner words it: "Friday, December 18, 2026"
    /// (" - " and its last day when there are more).
    function dayRange(first, last) {
        const day = d => theme.fmtDate(d, "dddd, MMMM d, yyyy")
        return first.toDateString() === last.toDateString() ? day(first) : day(first) + " - " + day(last)
    }
    function bannerNew() { return allDay ? dayRange(currentDays.first, currentDays.last) : rangeText(startAt.getTime(), endAt.getTime()) }
    function bannerOld() { return allDay ? dayRange(previousDays.first, previousDays.last) : rangeText(previousTime.start, previousTime.end) }
    /// A time range as the banner words it: "Friday, December 18, 2026
    /// 9:30 PM - 10:00 PM" (the end's day too when it's another).
    function rangeText(s, e) {
        const a = new Date(s), b = new Date(e)
        const day = d => theme.fmtDate(d, "dddd, MMMM d, yyyy")
        return day(a) + " " + fmtTime(a) + " - " + (a.toDateString() === b.toDateString() ? "" : day(b) + " ") + fmtTime(b)
    }
    property date endAt: new Date()
    property bool allDay: false
    property var recurrence: null      // {unit, interval, days, start, end, patternType, …}
    /// What says a series' kept repeat as its save would send it
    /// (CalendarView, through the calendar backend; TASK-1065): an object
    /// whose keptRepeatText(kept, recurrence as the form sends it, start)
    /// gives the words, "" for none.
    property var keptRepeatSource: null
    property string location: ""
    /// Teams' location chips (a channel meeting's page lists each place,
    /// its own "Microsoft Teams Meeting" too): [{name, address, room}],
    /// a room with its mailbox (one of the meeting's resources). `location`
    /// is their names joined by "; ".
    property var places: []
    function setPlaces(list) { places = list; location = list.map(p => p.name).join("; ") }
    /// The page lists its places as chips and sends them (your channel
    /// meeting's page, Teams' team event form).
    readonly property bool placesListed: existing && !!channel && !outlookPage
    /// Outlook's page lists the meeting's places as chips (Teams 26304 on
    /// testpc2 as OST Test 2, 2026-12-17, cal30): a room's with its circle
    /// and free/busy ("Available"), any other place's with its name, each
    /// with a remove x.
    readonly property var outlookRooms: outlookPage ? places.filter(p => p.room) : []
    property bool online: true
    /// Outlook's "Add online meeting to all meetings" (true, false, or
    /// null when unknown): a new event's Teams meeting follows the people
    /// invited while it's on (online_default.mjs, TASK-1016).
    property var onlineByDefault: null
    /// The Teams meeting switch was changed by hand: it no longer follows
    /// the people invited.
    property bool onlineExplicit: false
    readonly property int invitedCount: required.length + optional.length
    // (The people invited, the channel taken off, or Outlook's setting read
    // only after the form opened: online_default.mjs's follow.)
    onInvitedCountChanged: followOnline("invites")
    onChannelChanged: followOnline("channel")
    onOnlineByDefaultChanged: followOnline("byDefault")
    function followOnline(what) {
        online = OnlineDefault.follow({ loading: loading, mode: mode, channel: channel, personal: root.personalAccount, virtualAppointment: virtualAppointment,
            byDefault: onlineByDefault, explicit: onlineExplicit, invited: invitedCount, joinUrl: (event && event.join_url) || "", online: online }, what)
    }
    property var channel: null         // {teamId, teamName, channelId, channelName}
    /// A new event's calendars (Outlook's form shows the picker with two or
    /// more calendars ticked: Teams, 2026-12-09): [{id, name, color}], the
    /// default first ("" its id); `targetCalendar` the one picked.
    property var targetCalendars: []
    property string targetCalendar: ""
    property string mailbox: ""
    property bool personalInvites: false
    /// Signed in with a personal (Microsoft) account: its events are
    /// always online.
    readonly property bool personalAccount: backend.personalAccount
    property bool facilitator: false
    property string showAs: "Busy"
    /// The Options pane's two lists start at "Organization default", which
    /// names no value and sends nothing (TASK-1091).
    property string lobbyBypass: PaneOptions.ORG_DEFAULT
    property string recordAuto: PaneOptions.ORG_DEFAULT
    /// The Options pane's picks, by the meeting option's name (TASK-1091):
    /// each value picked is set on the new meeting once it's made; going
    /// back to "Organization default" takes the pick away.
    property var optionPicks: ({})
    /// The options a new meeting can have set: a Teams meeting's (a
    /// channel's and a personal account's always are).
    readonly property bool meetingOptionsOffered: !!channel || root.personalAccount || online
    /// A virtual appointment's Who can present and Meeting chat: not set
    /// on the meeting yet, so not offered (TASK-1091).
    readonly property bool vaOptionsSettable: false
    function pickOption(name, value) {
        const p = Object.assign({}, optionPicks)
        if (value) p[name] = value
        else delete p[name]
        optionPicks = p
    }
    property bool dirty: false
    /// Calendar ▸ New ▸ Virtual appointment (Teams' template, measured
    /// 2026-11-19): "Virtual appointment" heads the form, a notice bar,
    /// the external guests (name and email, both required) under the
    /// title, and the attendees are "within my organization".
    property bool virtualAppointment: false
    property var guests: [{ name: "", email: "" }]
    property bool noticeClosed: false
    property string vaPresenters: "Only organizers and co-organizers"
    property string vaChat: "In-meeting only"
    readonly property bool guestsReady: guests.every(g => g.name.trim().length > 0 && /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(g.email.trim()))
    property bool loading: false
    property string tab: "Details"
    property bool paneOpen: true
    /// Outlook's page narrower than 1000 (the event window at 90 % of a
    /// calendar under 1110 wide): Tracking opens over the details card
    /// instead of beside it, closed until asked for.
    property bool narrowPane: false
    readonly property bool paneShown: width >= 1000 ? paneOpen : narrowPane
    function togglePane() { if (width >= 1000 || !outlookPage) paneOpen = !paneOpen; else narrowPane = !narrowPane }
    property var collapsedTeams: ({})

    /// The page's tabs ([key, label]): Teams for personal use has none of
    /// its own; a new meeting Details and Scheduling Assistant; a
    /// meeting's page Chat too; a channel meeting's its meeting tabs: your
    /// own Chat, Details, Scheduling Assistant, Recap, Attendance, Meeting
    /// Whiteboard, Breakout rooms, Q&A (winpc as ost-test1, 2026-11-29),
    /// one read from its team's calendar Chat, Details, Recap, Meeting
    /// Whiteboard, Q&A (testpc2 as OST Test 2).
    /// The tabs added with "+" come after them, in their order (keyed by
    /// their ids). Move left / Move right reorder them for as long as the
    /// page is open (tabOrder).
    readonly property var tabNames: {
        const stored = storedTabNames
        if (!tabOrder.length) return stored
        const keys = stored.map(n => n[0])
        return tabOrder.filter(k => keys.indexOf(k) >= 0).map(k => stored[keys.indexOf(k)])
            .concat(stored.filter(n => tabOrder.indexOf(n[0]) < 0))
    }
    readonly property var storedTabNames: (root.personalAccount ? [["Details", qsTr("Details")]]
        : !existing ? [["Details", qsTr("Details")], ["Scheduling Assistant", qsTr("Scheduling Assistant")]]
        // (An invitation's page beside Activity, Teams 26304 on testpc2,
        // cal32: Chat, Shared, Details, Recap, Meeting Whiteboard, then +1
        // with Q&A and Add a tab.)
        : inviteTabs ? [["Chat", qsTr("Chat")], ["Shared", qsTr("Shared")], ["Details", qsTr("Details")], ["Recap", qsTr("Recap")],
                        ["Meeting Whiteboard", qsTr("Meeting Whiteboard")], ["Q&A", qsTr("Q&A")]]
        : meetingTabs && readOnly ? [["Chat", qsTr("Chat")], ["Details", qsTr("Details")], ["Recap", qsTr("Recap")], ["Meeting Whiteboard", qsTr("Meeting Whiteboard")], ["Q&A", qsTr("Q&A")]]
        : [["Chat", qsTr("Chat")], ["Details", qsTr("Details")], ["Scheduling Assistant", qsTr("Scheduling Assistant")]]
            .concat(meetingTabs ? [["Recap", qsTr("Recap")], ["Attendance", qsTr("Attendance")], ["Meeting Whiteboard", qsTr("Meeting Whiteboard")],
                                   ["Breakout rooms", qsTr("Breakout rooms")], ["Q&A", qsTr("Q&A")]] : []))
        .concat(meetingTabs || inviteTabs ? addedTabs.map(t => [t.id, t.name]) : [])
    readonly property bool meetingTabs: existing && !!channel && !outlookPage && !!event.join_url
    /// An invitation's page beside Activity (a Teams meeting someone else
    /// set up): the meeting's tabs, from its chat (meetingThread).
    readonly property bool inviteTabs: teamsPage && readOnly && !channel && !!event.join_url && !!meetingThread && !backend.personalAccount
    /// A channel meeting's added tabs (Teams' "+" keeps them on the
    /// meeting's channel post: api::tab_add::meeting_post), as
    /// api::tab_add::chat_tabs lists them.
    property var addedTabs: []
    /// Where they live: "<channel>;messageid=<post>".
    /// (An invitation's: the meeting's chat.)
    readonly property string tabHome: meetingTabs && !!event.channel_id && !!event.channel_message_id ? event.channel_id + ";messageid=" + event.channel_message_id
        : inviteTabs ? meetingThread : ""
    /// Teams' "+" (Add a tab) after the tabs: the organizer's page, and an
    /// invitation's beside Activity (cal32).
    readonly property bool canAddTab: !!tabHome && (!readOnly || inviteTabs) && !backend.personalAccount
    /// "+" picked: Teams' Add a tab picker for the meeting (CalendarView
    /// opens it).
    signal addTabRequested(string home)
    function loadAddedTabs() { if (tabHome) calendarCall("meetingTabs", { home: tabHome }) }
    // (An invitation's chat is known once its detail is read.)
    onTabHomeChanged: if (inviteTabs) loadAddedTabs()
    /// The tab "+" just added: it opens once listed, as Teams opens it.
    property string pendingAddedTab: ""
    onAddedTabsChanged: {
        // Teams' tab list takes its tabs afresh when they change (one
        // added, renamed or removed): moves made here are gone.
        tabOrder = []
        if (pendingAddedTab && addedTabs.some(t => t.id === pendingAddedTab)) { const id = pendingAddedTab; pendingAddedTab = ""; openTab(id) }
    }
    /// The page's tab keys as moved with Move left / Move right, [] for
    /// the stored order. Teams keeps a move in its tab list only: nothing
    /// is sent (its reorder asks for the tab on the channel's own thread,
    /// which doesn't hold it) and the post's property keeps its order, so
    /// the page opened again (here or in Teams) shows the stored order
    /// (winpc as ost-test1, 2026-11-29).
    property var tabOrder: []
    /// Move left / Move right for the tab `key`: {left, right}, the index
    /// each moves it to, null when off (api::tab_add::meeting_tab_moves).
    function tabMoves(key) {
        const keys = tabNames.map(n => n[0])
        try { return JSON.parse(backend.meetingTabMoves(keys.length, JSON.stringify(tabRow.fit), keys.indexOf(tab), keys.indexOf(key))) }
        catch (e) { return { left: null, right: null } }
    }
    function moveAddedTab(t, right) {
        const keys = tabNames.map(n => n[0])
        const from = keys.indexOf(t.id)
        const m = tabMoves(t.id)
        const to = right ? m.right : m.left
        if (from < 0 || to === null || to === undefined) return
        keys.splice(to, 0, keys.splice(from, 1)[0])
        tabOrder = keys
    }
    function addedTab(key) { return addedTabs.find(t => t.id === key) || null }
    /// An added tab with a page of its own (an app's), shown in the page.
    readonly property var hostedAddedTab: { const t = addedTab(tab); return t && !t.opens_in_browser && t.content_template ? t : null }
    // A website tab opens in the browser (Teams: "This site will be added
    // as a tab and open in a browser window."); the open tab stays.
    function openTab(t) {
        const added = addedTab(t)
        if (added && added.opens_in_browser) { if (added.website_url) backend.openExternal(added.website_url); return }
        if (t === "Chat") root.openChat(); else root.tab = t
    }
    /// An added tab's menu entry picked (its context menu's keys).
    function addedTabAction(key, t) {
        if (!t) return
        if (key === "renameTab" || key === "removeTab")
            meetingTabDialog.start(key === "renameTab" ? "rename" : "remove", t, tabHome, addedTabs.filter(x => x.id !== t.id).map(x => x.name))
        else if (key === "aboutTab") meetingTabAbout.start(t)
        else if (key === "goToWebsite" && t.website_url) backend.openExternal(t.website_url)
        else if (key === "reloadTab" && hostedTabPage.item) hostedTabPage.item.reload()
        // Settings: the app's configuration page again (Teams' updateTab),
        // saved on the meeting's post.
        else if (key === "updateTab") updateTabRequested(t, tabHome)
        else if (key === "moveLeft" || key === "moveRight") moveAddedTab(t, key === "moveRight")
        // (A meeting chat's tab: its link, as a chat's Copy link to tab.)
        else if (key === "copyLink" && inviteTabs) appHostBackend.copyTabLink("", tabHome, JSON.stringify(t))
    }
    signal updateTabRequested(var tab, string home)
    /// The meeting channel's team thread (its General channel's id): the
    /// team an added app tab's page sees.
    readonly property string teamThread: {
        if (!meetingThread) return ""
        const teams = chatBackend.teamsJson ? JSON.parse(chatBackend.teamsJson) : []
        const t = teams.find(t => (t.channels || []).some(c => c.id === meetingThread))
        return t ? (t.thread_id || "") : ""
    }
    /// An added tab's menu as the page offers it: its context menu
    /// without what the page can't do here (Expand tab, Device
    /// permissions); a right click on it in the row has Move left and
    /// Move right as Teams turns them on there, under "+N" they're left
    /// out (Teams' row menu has them; its overflow menu doesn't).
    function addedTabEntries(t) {
        return withMoves(t, (t.context_menu || []).filter(e => ["expandTab", "devicePermissions", "popOut"].indexOf(e.key) < 0))
    }
    function addedTabMenuItems(t) { return menuItemsOf(addedTabEntries(t)) }
    function addedTabOverflowEntries(t) {
        return (t.context_menu || []).filter(e => ["expandTab", "devicePermissions", "popOut", "moveLeft", "moveRight"].indexOf(e.key) < 0)
    }
    function addedTabOverflowItems(t) { return menuItemsOf(addedTabOverflowEntries(t)) }
    /// The open tab's chevron menu: its full menu (Reload tab too).
    function addedTabChevronEntries(t) {
        return withMoves(t, (t.menu || []).filter(e => ["expandTab", "devicePermissions", "popOut"].indexOf(e.key) < 0))
    }
    function addedTabChevronItems(t) { return menuItemsOf(addedTabChevronEntries(t)) }
    /// Whether the open tab `t` shows its chevron (without asking where
    /// it can move, which depends on the row).
    function addedTabHasChevron(t) { return (t.menu || []).some(e => ["expandTab", "devicePermissions", "popOut"].indexOf(e.key) < 0) }
    /// Move left / Move right on or off by the tab's place.
    function withMoves(t, entries) {
        if (!entries.some(e => e.key === "moveLeft" || e.key === "moveRight")) return entries
        const m = tabMoves(t.id)
        return entries.map(e => e.key === "moveLeft" ? Object.assign({}, e, { enabled: m.left !== null })
                              : e.key === "moveRight" ? Object.assign({}, e, { enabled: m.right !== null }) : e)
    }
    function menuItemsOf(entries) {
        const icons = { renameTab: "edit-20", aboutTab: "info-20", removeTab: "delete-20", goToWebsite: "globe-20", reloadTab: "arrow-clockwise-20", expandTab: "arrow-maximize-20", updateTab: "settings-20",
                        moveLeft: "arrow-left-20", moveRight: "arrow-right-20" }
        return entries.map(e => e.key === "divider" ? { separator: true } : { label: e.label, icon: icons[e.key] || "", enabled: e.enabled })
    }
    Connections {
        target: appHostBackend
        enabled: !!root.tabHome
        // A tab added, renamed or removed here: the post's tabs read again.
        function onChannelTabResultChanged() {
            const r = JSON.parse(appHostBackend.channelTabResult || "{}")
            const mine = r.op === "add" ? r.conversation === root.tabHome : root.addedTabs.some(t => t.id === r.tab)
            if (!mine || !r.ok) return
            if (r.op === "add") root.pendingAddedTab = r.tab
            if (r.op === "remove" && root.tab === r.tab) root.tab = "Details"
            root.loadAddedTabs()
        }
    }
    readonly property bool existing: mode !== "new"
    /// Your own event's page (not a channel meeting) is Outlook's event
    /// form on Teams desktop (winpc, 2026-11-23/24, CSS px): a 48 px title
    /// bar "<subject> - Event instance" (Meeting, Event series) with Open
    /// in new window and Close 48 x 48; on #FAFAFA the command bar card (16
    /// in, 8 under the bar, 40 tall, radius 8) and Copilot's round button;
    /// 10 under it the info bar, the Prepare card, the fields' card and the
    /// body's card, 813 wide (radius 8, 8 apart); the Tracking pane a 351
    /// wide card 16 from the right edge, level with the info bar (the
    /// details are in docs/spec/calendar.md and the parts below). An
    /// invitation's page (someone else's event) is Outlook's reading form:
    /// "<subject> - Meeting - Calendar", the answers in the command bar,
    /// the fields read-only. A channel meeting in your calendar that you
    /// were invited to is an invitation like any other (Teams desktop on
    /// testpc2 as OST Test 2, 2026-11-29: Calendar ▸ View event opens
    /// Outlook's reading form); your own channel meeting and one read from
    /// its team's calendar are Teams' channel event page.
    readonly property bool outlookPage: existing && !teamsPage && (!channel || (mode === "view" && !teamCalendarEvent))
    /// Shown in Teams 26334's window over the calendar (CalendarView,
    /// TASK-0739): the title strip is #EBEBEB with no line under it.
    property bool windowed: false
    /// New ▸ Channel meeting's form (Teams 26334's New meeting window):
    /// its bar is Show as ▾, "Category: None ▾" and … (TASK-0758).
    property bool channelForm: false
    /// Teams' own meeting page in place of Outlook's form: Activity shows
    /// a Calendar item's meeting so (Teams 26304 on testpc2 as OST Test 2,
    /// 2026-12-11: the calendar icon, the subject, Chat / Shared / Details;
    /// Remove from calendar on a canceled one, Copy link, Forward, Show
    /// as; the Tracking pane), the calendar's own View event Outlook's.
    property bool teamsPage: false
    /// Back in the calendar from its own window: not popped out, and not
    /// Teams' page any more (that's Activity's).
    function backFromPopOut() { root.poppedOut = false; root.teamsPage = false }
    /// A channel meeting read from its team's calendar (not in yours: the
    /// Meetings pane's): Teams' channel event page, Add to calendar and
    /// Copy link in place of the answers.
    readonly property bool teamCalendarEvent: String(event.calendar_id || "").startsWith("group:")
    /// A channel meeting someone else set up (an invitation, or read from
    /// its team's calendar): Teams' page has Copy link and Forward.
    readonly property bool forwardable: readOnly && (teamCalendarEvent || !!channel || teamsPage)
    /// Who set the meeting up: a channel meeting's person (its
    /// SkypeTeamsProperties' uid, from the detail), not the team Graph
    /// names; your own page, you.
    readonly property string organizerName: (detail && detail.teams_organizer && detail.teams_organizer.name) || event.organizer || (mode === "edit" ? me.name : "") || ""
    /// An invitation you have answered: the answer Outlook's reading form
    /// shows in place of the answers ("" until you answer).
    readonly property string outlookAnswer: ({ accepted: qsTr("Accepted"), tentativelyAccepted: qsTr("Tentative"), declined: qsTr("Declined") })[event.response] || ""
    readonly property bool outlookRead: outlookPage && readOnly
    readonly property bool outlookEdit: outlookPage && !readOnly
    readonly property bool readOnly: mode === "view"
    /// Outlook's personal settings of the event (Graph): the reminder
    /// (minutes, -1 off), whether answers are asked for and the attendee
    /// list hidden; saved as they change, as Outlook's form does.
    property int reminder: 15
    property bool responseRequested: true
    property bool hideAttendees: false
    property string sensitivity: "normal"
    property var eventCategories: []
    /// A category's colour tag for the menus (the calendar's categoryTagOf).
    function categoryTag(color) { return categoryTagOf ? categoryTagOf(color) : undefined }
    /// The Prepare card's second row of chips (More suggestions).
    property bool moreSuggestions: false
    /// The time row's panel (Start date, times, All day, Recurring).
    property bool timeOpen: false
    /// The body's formatting toolbar (Show formatting options).
    property bool formatOpen: false
    /// Tracking's attendee order (Sort A to Z / Z to A) and search.
    property int trackSort: 0
    property string trackQuery: ""
    property bool trackSearching: false
    readonly property bool hasInvitees: required.length + optional.length > 0 || !!channel
    readonly property bool isSeries: ["occurrence", "exception", "seriesMaster"].indexOf(event.event_type || "") >= 0
    // Which events of your series the page edits, as Outlook's form does
    // (Teams' event page, winpc 2026-11-23): "occurrence" (This event,
    // "You're editing one event in the series."), "following" (This and
    // all following events: the repeat from this event's date, attendees
    // only in the series) or "series" (All events in the series).
    property string scope: ""
    readonly property bool seriesScoped: existing && isSeries && mode === "edit"
    readonly property bool attendeesLocked: seriesScoped && scope === "following"
    /// The repeat can change for the series or this and the following
    /// events, never back to "Does not repeat" (Outlook's series form has
    /// only Repeat every … with an end date).
    readonly property bool repeatEditable: !readOnly && (!seriesScoped || scope !== "occurrence")
    function setScope(s) {
        const unchanged = !recurrenceEdited
        scope = s
        if (!unchanged) return
        const was = loading; loading = true
        const series = detail && detail.recurrence ? fromGraph(detail.recurrence, startAt) : recurrence
        recurrence = scopedRecurrence(series); recurrenceAtLoad = recurrenceKey(recurrence)
        loading = was
    }
    /// This and all following events: the series' repeat, effective from
    /// this event's date.
    function scopedRecurrence(r) {
        if (!r || scope !== "following") return r
        // (This and following: the series' own rule from this event's day,
        // still the one read, so a moved Start date keeps it; TASK-1015,
        // TASK-1065.)
        const f = makeRecurrence(r.unit, r.interval, r.days, dayStart(startAt), r.end)
        SeriesKept.keepRead(r, f, false)
        return f
    }
    /// It was sent as a meeting (attendees or a Teams meeting), not saved as
    /// an appointment.
    readonly property bool wasMeeting: existing && (event.is_meeting === true || !!event.join_url || !!event.channel_id
        || (event.attendees || []).some(a => a.kind !== "resource" && (a.address || "").toLowerCase() !== (event.organizer_address || "").toLowerCase()))
    // The primary button, as Teams' event page (Outlook's form, its
    // ComposeSendSaveButton; measured on winpc 2026-11-23) shows it:
    // - a new event: Save, Send once it has attendees;
    // - your event: nothing (a Teams meeting: Join) until something
    //   changes, then Send for a meeting (also once its attendees are
    //   gone) or an appointment given attendees, Save for an appointment.
    readonly property string primaryKind: mode === "view" ? "join"
        : !existing ? (hasInvitees || virtualAppointment ? "send" : "save")
        : dirty || outlookChanged ? (wasMeeting || hasInvitees ? "send" : "save")
        : event.join_url ? "join" : ""
    readonly property string primaryLabel: ({ join: qsTr("Join"), send: qsTr("Send"), save: qsTr("Save") })[primaryKind] || ""
    // A virtual appointment sends once it has a title and its guests.
    readonly property bool primaryEnabled: primaryKind === "join" ? !!event.join_url
        : virtualAppointment && !existing ? guestsReady && titleInput.text.trim().length > 0 : !!primaryKind
    readonly property int durationMin: Math.max(0, Math.round((endAt - startAt) / 60000))
    /// Outlook's show-as names (its form's menu): Out of office, not Away.
    readonly property var outlookShowAs: ({ Free: qsTr("Free"), WorkingElsewhere: qsTr("Working elsewhere"), Tentative: qsTr("Tentative"), Busy: qsTr("Busy"), Oof: qsTr("Out of office") })
    readonly property var showAsLabels: ({ Free: qsTr("Free"), WorkingElsewhere: qsTr("Working elsewhere"), Tentative: qsTr("Tentative"), Busy: qsTr("Busy"), Oof: qsTr("Away") })

    onRequiredChanged: { if (!loading) { dirty = true; availabilityWanted(allMails()) } if (timeOpen) suggestTimer.restart() }
    onOptionalChanged: { if (!loading) { dirty = true; availabilityWanted(allMails()) } if (timeOpen) suggestTimer.restart() }
    onDetailChanged: if (existing && detail && detail.body_html !== undefined) {
        loading = true
        // A Loop component in the body (Outlook's embedded Loop link)
        // shows as its card under the text, as Outlook's form shows it.
        let html = detail.body_html || ""
        if (outlookEdit) {
            const m = /<a\b[^>]*data-loopstyle="embedded"[^>]*>[\s\S]*?<\/a>/i.exec(html)
            const hrefValue = m ? HtmlAttr.tagAttr((/^<a\b[^>]*>/i.exec(m[0]) || [""])[0], "href") : null
            const href = hrefValue ? [null, hrefValue] : null
            if (href) {
                bodyLoop = { key: "evloop" + Date.now().toString(36), url: href[1].replace(/&amp;/g, "&"), title: m[0].replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim(), description: "", linking: false, existing: true }
                html = html.replace(m[0], "")
            }
        }
        meetingInfoShown = true
        Qt.callLater(invNotes.read)
        setBody(html); bodyAtLoad = bodyHtml()
        // A series' repeat (an occurrence shows its series').
        if (detail.recurrence && !dirty) { recurrence = scopedRecurrence(fromGraph(detail.recurrence, startAt)); recurrenceAtLoad = recurrenceKey(recurrence) }
        if (detail.reminder !== undefined) reminder = detail.reminder
        if (detail.response_requested !== undefined) responseRequested = detail.response_requested
        if (detail.hide_attendees !== undefined) hideAttendees = detail.hide_attendees
        loading = false
    }
    /// The repeat as the form opened it (an update sends it to the series
    /// only when it changed, as Outlook's Edit series does).
    property string recurrenceAtLoad: ""
    function recurrenceKey(r) { return r ? JSON.stringify([r.unit, r.interval, r.days, fmtDate(r.start), r.end ? fmtDate(r.end) : ""]) : "" }
    readonly property bool recurrenceEdited: existing && recurrenceKey(recurrence) !== recurrenceAtLoad
    /// The attendees, title, times and place as the form opened them.
    property string attendeesAtLoad: ""
    property var atLoad: ({})
    function attendeeKey() {
        const k = l => l.map(p => (p.address || "").toLowerCase()).sort()
        return JSON.stringify([k(required), k(optional)])
    }
    /// Outlook's "Send update" prompt: only the attendees changed (the
    /// title, times, place and repeat as they were), and there were and
    /// still are attendees.
    function asksAudience() {
        return existing && attendeesAtLoad !== JSON.stringify([[], []]) && required.length + optional.length > 0
            && attendeeKey() !== attendeesAtLoad && titleInput.text.trim() === atLoad.subject
            && startAt.getTime() === atLoad.start && endAt.getTime() === atLoad.end && location === atLoad.location && !recurrenceEdited
    }
    /// The details as the form opened them (an update sends the body only
    /// when it changed).
    property string bodyAtLoad: ""

    // Links in the details as Teams' event page draws them (Outlook's
    // editor, measured 2026-11-23): the browser's #0000EE in light, #BA7CFF
    // in dark and in high contrast (whose event page is dark), underlined;
    // on an invitation's page beside Activity #0000EE / #E49FFF / #FFFF01
    // (cal34, cal41).
    // Qt's rich text would draw #0000FF, so a style sheet goes ahead of the
    // HTML, and bodyHtml() takes the colour out again so the saved body
    // keeps its links as they came.
    readonly property color bodyLink: inviteLayout ? theme.pick("#0000EE", "#E49FFF", "#FFFF01") : theme.pick("#0000EE", "#BA7CFF", "#BA7CFF")
    // Outlook's event page's cards in Teams 26334's themes (TASK-0812):
    // #292929 on its #1F1F1F page in Dark and High contrast, without High
    // contrast's white outline; in High contrast the Tracking pane and the
    // body's card black.
    readonly property color pageCard: theme.pick(theme.surface, "#292929", "#292929")
    readonly property color pageCardHcBlack: theme.pick(theme.surface, "#292929", "#000000")
    property string bodyLinkSet: ""
    /// A read-only body as it came (its own colours), drawn again when the
    /// theme changes.
    property string bodyAsSent: ""
    function setBody(html) {
        bodyLinkSet = bodyLink.toString()
        bodyAsSent = readOnly ? String(html || "") : ""
        html = keepBodyParts(String(html || ""))
        // A body's own colours adapted as Teams adapts a received body: in
        // Dark its text and backgrounds together (Teams' meeting template's
        // #242424 lightened, a white paper with black text made dark with
        // light text), in High contrast white on black with yellow links; a
        // body you edit keeps its own (TASK-0829).
        if (readOnly && (root.th.dark || root.th.highContrast)) html = BodyColors.adaptBody(html, root.th.highContrast ? "contrast" : "dark", root.th.text.toString())
        // (Qt imports only what lies between fragment markers, which would
        // leave the style sheet out; a browser ignores them.)
        editor.text = html ? "<style>a { color: " + bodyLinkSet + "; }</style>" + html.replace(/<!--(Start|End)Fragment-->/g, "") : ""
    }
    /// Body parts Qt's rich text can't keep as Outlook wrote them, kept
    /// aside and put back by bodyHtml(): a OneDrive file's link (Outlook's
    /// read-only link entity: the file-type icon, the #FAFAFA chip, its
    /// classes), by the link's address; a picture kept as a data address
    /// (an inserted stock image or sticker, its alt text and max-width), by
    /// that address, shown fitted into the body's 729 px as Outlook's
    /// max-width does.
    property var bodyLinks: ({})
    property var bodyPictures: ({})
    property var bodyLinkIds: ({})
    /// The body's spelling marks (Teams' Editor session, one document for
    /// the page; from the body's first focus).
    readonly property string bodyDoc: "eventbody-" + Math.random().toString(36).slice(2)
    property bool spellingOn: false
    property var bodyCritiques: []
    function checkBodySpelling() { if (spellingOn && outlookEdit && !readOnly) chatBackend.editorSetText(bodyDoc, editor.getText(0, editor.length)) }
    Connections {
        target: chatBackend
        function onEditorCritiques(doc, json) { if (doc === root.bodyDoc) root.bodyCritiques = JSON.parse(json).filter(c => !c.category || c.category === "Spelling") }
    }
    Component.onDestruction: chatBackend.editorClose(bodyDoc)
    function keepBodyParts(html) {
        // (html_attr.mjs: attributes read by their whole name, so a
        // data-src or data-href marker never stands in for src or href.)
        const r = HtmlAttr.keepBodyParts(String(html || ""), linkChip, dataImageSize)
        bodyLinkIds = r.ids
        bodyLinks = r.links; bodyPictures = r.pictures
        // The sanitizer runs again on what these edits made: nothing edited
        // here after the engine's pass can add markup (TASK-0582).
        return backend.safeRichHtml(r.html)
    }
    function unescapeHtml(s) { return String(s).replace(/&quot;/g, "\"").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&") }
    /// A file link as the editor shows it: just its address, the icon 16 px
    /// (Qt draws the width attribute, Outlook its style's) and the name on
    /// the chip's #FAFAFA (Qt would turn the entity's id into a named
    /// anchor that splits the link). Outlook sets the icon in the middle
    /// and its text stays where it is on the line (its Aptos 12pt line
    /// grows 0.53 below): the icon here is centred on the line without
    /// making it taller (on the baseline it would push the text down; Qt
    /// sizes a middle picture by the x-height of its own font, so a large
    /// one keeps it inside the line).
    readonly property string linkChip: theme.pick("#FAFAFA", "#292929", "#000000")
    function fileLinkShown(a) { return HtmlAttr.fileLinkShown(a, linkChip) }
    /// A data: picture's size from its PNG, GIF or JPEG header.
    function dataImageSize(u) {
        const m = /^data:image\/(png|jpe?g|gif);base64,([A-Za-z0-9+/=]+)/i.exec(u)
        if (!m) return null
        let b64 = m[2].slice(0, 262144)
        b64 = b64.slice(0, b64.length - b64.length % 4)
        let b
        try { b = Qt.atob(b64) } catch (e) { return null }
        const at = i => b.charCodeAt(i) & 255
        const kind = m[1].toLowerCase()
        if (kind === "png") return b.length > 24 ? [(at(16) << 24 | at(17) << 16 | at(18) << 8 | at(19)) >>> 0, (at(20) << 24 | at(21) << 16 | at(22) << 8 | at(23)) >>> 0] : null
        if (kind === "gif") return b.length > 10 ? [at(6) | at(7) << 8, at(8) | at(9) << 8] : null
        for (let i = 2; i + 9 < b.length;) {
            if (at(i) !== 0xFF) { i++; continue }
            const mk = at(i + 1)
            if (mk >= 0xC0 && mk <= 0xCF && mk !== 0xC4 && mk !== 0xC8 && mk !== 0xCC) return [at(i + 7) << 8 | at(i + 8), at(i + 5) << 8 | at(i + 6)]
            if (mk === 0xD8 || mk === 0x01 || (mk >= 0xD0 && mk <= 0xD7)) { i += 2; continue }
            i += 2 + (at(i + 2) << 8 | at(i + 3))
        }
        return null
    }
    function regexEscape(s) { return String(s).replace(/[.*+?^${}()|[\]\\]/g, "\\$&") }
    onBodyLinkChanged: if (bodyLinkSet && editor.length > 0) { const was = loading; loading = true; setBody(readOnly && bodyAsSent ? bodyAsSent : bodyHtml()); loading = was }
    // (Dark to High contrast keeps the links' colour but not the card's.)
    onPageCardHcBlackChanged: if (readOnly && bodyAsSent && editor.length > 0) { const was = loading; loading = true; setBody(bodyAsSent); loading = was }

    // (and the rooms', whose chips show their free/busy)
    function allMails() { return required.concat(optional).concat(places.filter(p => p.room)).map(p => (p.address || "").toLowerCase()).filter(m => m) }
    function fmtTime(d) { return theme.fmtTime(d, "h:mm AP") }
    function fmtDate(d) { return theme.fmtDate(d, "M/d/yyyy") }
    // Teams' scheduling form duration: "1d 2h 30m" (its calendar_meeting_
    // duration_in_* strings), read as "1 day 2 hours 30 minutes".
    function durLabel(min) {
        const d = Math.floor(min / 1440), h = Math.floor(min % 1440 / 60), m = min % 60
        return [d ? qsTr("%1d", "calendar:k1fh6unlv").arg(d) : "", h ? qsTr("%1h", "calendar:k4xp2r11v").arg(h) : "",
                m || !d && !h ? qsTr("%1m", "calendar:kdur9xdkr").arg(m) : ""].filter(t => t).join(" ")
    }
    // Outlook's suggestion length: "30 min", "1 hr", "1 hr 30 min".
    function durLabelLong(min) {
        const h = Math.floor(min / 60), m = min % 60
        return [h ? qsTr("%1 hr").arg(h) : "", m || !h ? qsTr("%1 min").arg(m) : ""].filter(t => t).join(" ")
    }
    function durSpoken(min) {
        const d = Math.floor(min / 1440), h = Math.floor(min % 1440 / 60), m = min % 60
        return [d ? qsTr("%n days", "calendar:kaltotpef_mf", d) : "", h ? qsTr("%n hours", "calendar:kbbf4ppcb_mf", h) : "",
                m || !d && !h ? qsTr("%n minutes", "calendar:k7zo3w10z_mf", m) : ""].filter(t => t).join(" ")
    }
    function nextSlot() {
        const s = new Date(); s.setSeconds(0, 0)
        s.setMinutes(s.getMinutes() < 30 ? 30 : 60)
        return s
    }
    function markDirty() { if (!loading) dirty = true }

    // ── opening ─────────────────────────────────────────────────────
    function reset() {
        loading = true
        editingId = ""; required = []; optional = []; showOptional = false; targetCalendar = ""
        allDay = false; recurrence = null; location = ""; online = true; onlineExplicit = false
        channel = null; personalInvites = false; facilitator = false; personalMeeting = null; personalDraft++; personalOptionsPending = false
        // (New ▸ Channel meeting's own window mustn't carry into the next
        // form, a Virtual appointment's, Codex.)
        channelForm = false
        showAs = "Busy"; tab = "Details"; dirty = false
        lobbyBypass = PaneOptions.ORG_DEFAULT; recordAuto = PaneOptions.ORG_DEFAULT; optionPicks = ({})
        reminder = 15; sensitivity = "normal"; eventCategories = []
        virtualAppointment = false; guests = [{ name: "", email: "" }]; noticeClosed = false
        titleInput.text = ""; editor.text = ""; peopleInput.text = ""; optionalInput.text = ""
        channelInput.text = ""; locationInput.text = ""; places = []
        addedTabs = []; pendingAddedTab = ""
        invNotes.reset()
        startSeen = new Date(startAt)
        loading = false
    }
    function openNew(start, attendees, chan) {
        reset()
        loading = true
        mode = "new"; event = ({}); detail = ({})
        const s = start ? new Date(start) : nextSlot()
        startAt = s; endAt = new Date(s.getTime() + 30 * 60000)
        required = (attendees || []).filter(a => a && a.address).map(a => ({ address: a.address, name: a.name || a.address }))
        channel = chan || null
        // (A channel's meeting and a personal account's are always online;
        // a new event otherwise has a Teams meeting once someone is
        // invited, as Teams' New event form: TASK-1016.)
        online = channel || root.personalAccount ? true : OnlineDefault.atOpen({ byDefault: onlineByDefault, invited: invitedCount })
        loading = false
        if (required.length) availabilityWanted(allMails())
        titleInput.forceActiveFocus()
    }
    /// New ▸ Virtual appointment: Teams' template's options (Who can
    /// present: only organizers and co-organizers; no automatic recording;
    /// in-meeting chat). Its recording starts at the organization's default
    /// like any new meeting's: "Off" would claim a value that isn't sent
    /// (TASK-1091).
    function openVirtualAppointment(start) {
        openNew(start, [], null)
        virtualAppointment = true
        online = true
        targetCalendar = ""; targetCalendars = []
    }
    function openEvent(ev, asOrganizer, withScope) {
        reset()
        loading = true
        event = ev || ({}); detail = ({})
        mode = asOrganizer ? "edit" : "view"
        scope = !isSeries ? "" : withScope ? withScope : event.event_type === "seriesMaster" ? "series" : "occurrence"
        editingId = ev.id || ""
        titleInput.text = ev.subject || ""
        startAt = new Date(ev.start_utc); endAt = new Date(ev.end_utc)
        allDay = !!ev.is_all_day
        // (An all-day event's dates are its own days, whatever offset they
        // carry: not the day before in the Americas.)
        if (allDay) { startAt = LocalDate.allDayDate(ev.start_utc); endAt = LocalDate.addDays(LocalDate.allDayDate(ev.end_utc), -1) }
        const atts = (ev.attendees || []).filter(a => a.kind !== "resource" && [ev.organizer_address, ev.group_address].every(x => (a.address || "").toLowerCase() !== (x || "").toLowerCase()))
        required = atts.filter(a => a.kind !== "optional").map(a => ({ address: a.address, name: a.name || a.address, response: a.response }))
        optional = atts.filter(a => a.kind === "optional").map(a => ({ address: a.address, name: a.name || a.address, response: a.response }))
        showOptional = optional.length > 0
        online = !!ev.join_url
        channel = ev.channel_id ? { teamId: ev.team_id || "", teamName: ev.team_name || "", channelId: ev.channel_id, channelName: ev.channel_name || "" } : null
        // (A channel meeting's page keeps its "Microsoft Teams Meeting" as a
        // chip, as Teams' form does; Outlook's form hides it.)
        // (Teams' own page beside Activity's feed lists any meeting's places
        // as chips too.)
        if (ev.channel_id || root.teamsPage) setPlaces(placesOf(ev.location, ev.attendees))
        // (Outlook's page: its places as chips too, its own "Microsoft Teams
        // Meeting" still hidden; the place's text stays as sent until a chip
        // changes, though a room named apart from it adds a chip.)
        else {
            setPlaces(placesOf(ev.location, ev.attendees).filter(p => p.room || !(online && p.name === "Microsoft Teams Meeting")))
            location = (ev.location && !(online && ev.location === "Microsoft Teams Meeting")) ? ev.location : ""
        }
        roomsKnown = (ev.attendees || []).length > 0; removedPlaces = []
        recurrence = scopedRecurrence(fromGraph(ev.recurrence, startAt))
        recurrenceAtLoad = recurrenceKey(recurrence)
        attendeesAtLoad = attendeeKey()
        atLoad = { subject: titleInput.text.trim(), start: startAt.getTime(), end: endAt.getTime(), location: location }
        showAs = ({ free: "Free", tentative: "Tentative", busy: "Busy", oof: "Oof", workingElsewhere: "WorkingElsewhere" })[ev.show_as] || "Busy"
        sensitivity = ev.sensitivity || "normal"
        eventCategories = (ev.categories || []).slice()
        reminder = 15; responseRequested = ev.response_requested !== false; hideAttendees = false
        timeOpen = false; formatOpen = false; moreSuggestions = false; trackSort = 0; trackQuery = ""; trackSearching = false
        outlookInfo = ({}); outlookAtLoad = ({}); allowForwarding = true; rebookRooms = false; copilotReschedule = false
        acceptDays = defaultAcceptDays(); acceptWeekdays = [1, 2, 3, 4, 5]; acceptTimes = [[0, 720], [720, 780], [780, 1440]]; emailReminders = []; attachments = []
        docLinks = []; timeSuggestions = []; suggestionsKey = ""; facilitatorOn = null; sidePane = ""; bodyLoop = null; spellingOn = false; bodyCritiques = []
        paneOpen = true; narrowPane = false
        dirty = false
        // Outlook's form opens with the title focused (its brand line).
        if (outlookEdit) Qt.callLater(() => titleInput.forceActiveFocus())
        // (Otherwise the form itself: Esc must reach it, not the grid
        // under it.)
        else Qt.callLater(() => root.forceActiveFocus())
        loading = false
        availabilityWanted(allMails())
        loadAddedTabs()
    }
    /// The event's Show as from its detail (a team calendar's meeting is
    /// listed without it), unless edited.
    function takeShowAs(v) {
        const was = loading; loading = true
        showAs = ({ free: "Free", tentative: "Tentative", busy: "Busy", oof: "Oof", workingElsewhere: "WorkingElsewhere" })[v] || showAs
        loading = was
    }
    /// The invitees from the event's detail, for a page that opened without
    /// them (your channel meeting read from its team's calendar): its
    /// people as the form edits them, so an update keeps them.
    function takeAttendees(list) {
        // The rooms among its places, even after edits (until they are
        // known, an update keeps every room the meeting has); a read-only
        // page's Tracking lists them too.
        if (channel) mergeRooms(list)
        if (mode !== "edit" || dirty) return
        loading = true
        if (required.length + optional.length > 0) { loading = false; return }
        const atts = (list || []).filter(a => a.kind !== "resource" && [event.organizer_address, event.group_address].every(x => (a.address || "").toLowerCase() !== (x || "").toLowerCase()))
        required = atts.filter(a => a.kind !== "optional").map(a => ({ address: a.address, name: a.name || a.address, response: a.response }))
        optional = atts.filter(a => a.kind === "optional").map(a => ({ address: a.address, name: a.name || a.address, response: a.response }))
        showOptional = optional.length > 0
        attendeesAtLoad = attendeeKey()
        loading = false
        availabilityWanted(allMails())
    }
    /// Whether the page knows the meeting's rooms (its resources): a page
    /// opened from your calendar does; one read from its team's calendar
    /// once its detail is in. Until then an update sends no room list, so
    /// the rooms stay booked.
    property bool roomsKnown: false
    /// The chips removed while the rooms weren't known (their names).
    property var removedPlaces: []
    /// The meeting's rooms on the chips the page has (edited or not): each
    /// on its own chip or the first plain chip of its name, else a chip of
    /// its own.
    function mergeRooms(list) {
        const was = loading; loading = true
        const lc = x => String(x || "").trim().toLowerCase()
        const out = places.map(p => Object.assign({}, p))
        for (const r of (list || []).filter(a => a.kind === "resource" && a.address)) {
            const known = out.find(p => lc(p.address) === lc(r.address))
            if (known) { known.response = r.response || known.response || ""; continue }
            const p = out.find(p => !p.room && (lc(p.name) === lc(r.name) || lc(p.name) === lc(r.address)))
            if (p) { p.address = r.address; p.room = true; p.response = r.response || "" }
            // (its chip removed meanwhile: the room comes off)
            else if (removedPlaces.indexOf(lc(r.name)) < 0 && removedPlaces.indexOf(lc(r.address)) < 0)
                out.push({ name: r.name || r.address, address: r.address, room: true, response: r.response || "" })
        }
        setPlaces(out)
        if (!dirty) atLoad = Object.assign({}, atLoad, { location: location })
        roomsKnown = true
        loading = was
    }
    /// The chips of an event's place: its names (the place split at ";"),
    /// each of its rooms (resources) on the first name that is the room's
    /// name or address (Teams' form, winpc 2026-11-29: the room's chip, the
    /// other names alike plain places), then any room it doesn't name.
    function placesOf(loc, attendees) {
        const lc = x => String(x || "").trim().toLowerCase()
        const list = String(loc || "").split(";").map(n => n.trim()).filter(n => n).map(n => ({ name: n, address: "", room: false }))
        for (const r of (attendees || []).filter(a => a.kind === "resource" && a.address)) {
            const p = list.find(p => !p.room && (lc(p.name) === lc(r.name) || lc(p.name) === lc(r.address)))
            if (p) { p.address = r.address; p.room = true; p.response = r.response || "" }
            else list.push({ name: r.name || r.address, address: r.address, room: true, response: r.response || "" })
        }
        return list
    }
    /// The event turns out to be all day (a team calendar's meeting is
    /// listed without it): all day on its own dates, keeping any edits
    /// already made (their times too).
    function markAllDay(startFloating, endFloating) {
        if (allDay) return
        const was = loading; loading = true
        event = Object.assign({}, event, { is_all_day: true, start_utc: startFloating, end_utc: endFloating })
        allDay = true
        if (!dirty) {
            startAt = LocalDate.allDayDate(startFloating); endAt = LocalDate.addDays(LocalDate.allDayDate(endFloating), -1)
            atLoad = Object.assign({}, atLoad, { start: startAt.getTime(), end: endAt.getTime() })
        }
        loading = was
    }
    function dayStart(d) { return new Date(d.getFullYear(), d.getMonth(), d.getDate()) }

    // ── recurrence ──────────────────────────────────────────────────
    // Graph's day names (daysOfWeek), and the ones shown.
    readonly property var dayNames: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
    readonly property var dayLabels: [qsTr("Sunday"), qsTr("Monday"), qsTr("Tuesday"), qsTr("Wednesday"), qsTr("Thursday"), qsTr("Friday"), qsTr("Saturday")]
    readonly property var monthLabels: [qsTr("January"), qsTr("February"), qsTr("March"), qsTr("April"), qsTr("May"), qsTr("June"), qsTr("July"), qsTr("August"), qsTr("September"), qsTr("October"), qsTr("November"), qsTr("December")]
    function fromGraph(r, s) {
        if (!r || !r.pattern) return null
        const p = r.pattern, rg = r.range || {}
        const unit = ({ daily: "day", weekly: "week", absoluteMonthly: "month", relativeMonthly: "month", absoluteYearly: "year", relativeYearly: "year" })[p.type] || "week"
        // Graph writes "monday"; any case is read, and a date with a time
        // after it ("2026-11-27T00:00:00") by its date.
        const days = (p.daysOfWeek || []).map(d => dayNames.map(n => n.toLowerCase()).indexOf(String(d).toLowerCase())).filter(i => i >= 0)
        const parse = t => { if (!t || t.startsWith("0001")) return null; var a = String(t).slice(0, 10).split("-"); return new Date(+a[0], +a[1] - 1, +a[2]) }
        const read = makeRecurrence(unit, p.interval || 1, days.length ? days : [s.getDay()], parse(rg.startDate) || dayStart(s), rg.type === "endDate" ? parse(rg.endDate) : null)
        // (As read: the form shows "the fourth Thursday" as a day of the
        // month and "12 times" as no end; while its unit and weekdays stay,
        // an update sends the series' own rule, TASK-1065.)
        read.read = true
        read.graph = r
        return read
    }
    /// The repeat changed to these values (the Set recurrence dialog, the
    /// time panel's pickers): a series' rule as read stays while its unit and
    /// weekdays do, marked with what changed (TASK-1065); a new unit or
    /// weekday is a new rule, the form's.
    function repeatTo(unit, interval, days, start, end) {
        return SeriesKept.marked(recurrence, makeRecurrence(unit, interval, days, start, end))
    }
    /// A repeat as the form sends it.
    function sentRecurrence(r) {
        return r ? { patternType: r.patternType, daily: r.daily, weekly: r.weekly, monthly: r.monthly, yearly: r.yearly, range: { startDate: r.start, endDate: r.end } } : null
    }
    function makeRecurrence(unit, interval, days, start, end) {
        const r = { unit: unit, interval: Math.max(1, interval), days: days.slice().sort(), start: start, end: end }
        if (unit === "day") { r.patternType = 1; r.daily = { interval: r.interval } }
        else if (unit === "week") { r.patternType = 2; r.weekly = { interval: r.interval, daysOfTheWeek: r.days } }
        else if (unit === "month") { r.patternType = 3; r.monthly = { interval: r.interval, dayOfMonth: start.getDate() } }
        else { r.patternType = 5; r.yearly = { interval: r.interval, month: start.getMonth() + 1, dayOfMonth: start.getDate() } }
        r.range = { startDate: start, endDate: end }
        return r
    }
    // Teams' weekday list: "Monday, Tuesday and Thursday".
    function daysText(days) {
        const names = days.slice().sort().map(i => dayLabels[i])
        if (names.length <= 1) return names[0] || dayLabels[0]
        const head = names.slice(0, -1).reduce((a, b) => qsTr("%1, %2", "calendar:knwjgmlv").arg(a).arg(b))
        return qsTr("%1 and %2", "calendar:k4zyer6mh").arg(head).arg(names[names.length - 1])
    }
    // Teams' recurrence summary (its calendar meeting_recurrence_new_
    // summary_pattern_* sentences): every day of the week weekly is daily,
    // Monday to Friday weekly is "every Monday through Friday", a yearly
    // one names no start.
    function summary(r) {
        if (!r) return qsTr("Does not repeat")
        // (A series' rule as read: Teams' words for the rule a save sends,
        // not the form's lossy reading of it; TASK-1065.)
        const kept = keptRepeatSource ? SeriesKept.keptArgs(r) : null
        const said = kept ? keptRepeatSource.keptRepeatText(kept, sentRecurrence(r), startAt) : ""
        if (said) return said
        const n = r.interval, s = fmtDate(r.start), e = r.end ? fmtDate(r.end) : ""
        const d = r.days.slice().sort()
        if (r.unit === "day" || r.unit === "week" && n === 1 && d.length === 7)
            return e ? qsTr("Occurs every %n days starting %1 until %2", "calendar:k6iew97jq_mf", n).arg(s).arg(e)
                     : qsTr("Occurs every %n days starting %1", "calendar:k46d649ty_mf", n).arg(s)
        if (r.unit === "week" && n === 1 && d.join() === "1,2,3,4,5")
            return e ? qsTr("Occurs every Monday through Friday until %1").arg(e) : qsTr("Occurs every Monday through Friday")
        if (r.unit === "week")
            return e ? qsTr("Occurs every %n weeks on %1 starting %2 until %3", "calendar:k6ebbtba8_mf", n).arg(daysText(d)).arg(s).arg(e)
                     : qsTr("Occurs every %n weeks on %1 starting %2", "calendar:k5i6xu768_mf", n).arg(daysText(d)).arg(s)
        if (r.unit === "month")
            return e ? qsTr("Occurs every %n months on day %1 starting %2 until %3", "calendar:kcfcx7stk_mf", n).arg(r.start.getDate()).arg(s).arg(e)
                     : qsTr("Occurs every %n months on day %1 starting %2", "calendar:kdvq913fc_mf", n).arg(r.start.getDate()).arg(s)
        return e ? qsTr("Occurs every year on day %1 of %2 until %3").arg(r.start.getDate()).arg(monthLabels[r.start.getMonth()]).arg(e)
                 : qsTr("Occurs every year on day %1 of %2").arg(r.start.getDate()).arg(monthLabels[r.start.getMonth()])
    }

    // ── the form, as submit() sends it ──────────────────────────────
    function bodyHtml() {
        if (editor.getText(0, editor.length).trim().length === 0) return ""
        let html = editor.getFormattedText(0, editor.length)
        const m = /<body[^>]*>([\s\S]*)<\/body>/i.exec(html)
        html = (m ? m[1] : html).replace(/<!--(Start|End)Fragment-->/g, "").trim()
        // The link colour setBody() gave the links (Qt writes it on each
        // link's span).
        const c = (bodyLinkSet || bodyLink.toString()).toLowerCase()
        html = html.replace(/(<a [^>]*><span style="(?:[^"]*?[\s;])?)color:(#[0-9a-f]{6});/gi, (all, head, col) => col.toLowerCase() === c ? head : all)
        // File links and kept pictures as Outlook wrote them (Qt splits a
        // link around its icon: each part is an <a> of the same address).
        for (const href in bodyLinks) {
            const zw = "(?:\u200B|&#8203;|&#x200[bB];)?"
            const a = "<a href=\"" + regexEscape(theme.esc(href)) + "\"[^>]*>[\\s\\S]*?</a>"
            // (and any of its name Qt left outside the link, still on the
            // chip's colour)
            const rest = "(?:<span style=\"[^\"]*background-color:" + regexEscape(linkChip.toLowerCase()) + ";[^\"]*\">[^<]*</span>)*"
            html = html.replace(new RegExp(zw + "(?:" + a + ")+" + rest + zw, "i"), bodyLinks[href].replace(/\$/g, "$$$$"))
        }
        for (const href in bodyLinkIds)
            html = html.replace(new RegExp("<a href=\"" + regexEscape(theme.esc(href)) + "\""), m => m + " id=\"" + bodyLinkIds[href] + "\"")
        for (const src in bodyPictures) {
            const re = new RegExp("<img\\b[^>]*\\ssrc=\"" + regexEscape(theme.esc(src)) + "\"[^>]*>", "g")
            html = html.replace(re, bodyPictures[src].replace(/\$/g, "$$$$"))
        }
        // The body's Loop component: Outlook's embedded Loop link.
        if (bodyLoop && bodyLoop.url && html.indexOf(bodyLoop.url) < 0)
            html += "<a href=\"" + theme.esc(bodyLoop.url) + "\" class=\"OWAAutoLink none\" data-loopstyle=\"embedded\" style=\"display: block;\">"
                  + theme.esc(bodyLoop.title || titleInput.text.trim()) + "</a>"
        return html
    }
    function form(send, audience) {
        let s = new Date(startAt), e = new Date(endAt)
        if (allDay) { s = dayStart(startAt); e = dayStart(endAt); e.setDate(e.getDate() + 1) }
        return {
            subject: titleInput.text.trim(),
            start: s, end: e, allDay: allDay,
            attendees: required.map(p => ({ address: p.address, name: p.name, type: "Required" }))
                .concat(optional.map(p => ({ address: p.address, name: p.name, type: "Optional" }))),
            location: location,
            locations: placesListed ? places.map(p => p.name) : null,
            // (Outlook's page sends its rooms too: one whose chip was
            // removed comes off the meeting.)
            rooms: (placesListed || outlookPage) && roomsKnown ? places.filter(p => p.room).map(p => p.address) : null,
            bodyHtml: bodyHtml(),
            bodyChanged: bodyHtml() !== bodyAtLoad,
            recurrenceChanged: recurrenceEdited,
            recurrenceKept: SeriesKept.flags(recurrence, recurrenceEdited).recurrenceKept,
            recurrenceRangeSet: SeriesKept.flags(recurrence, recurrenceEdited).recurrenceRangeSet,
            recurrenceIntervalSet: SeriesKept.flags(recurrence, recurrenceEdited).recurrenceIntervalSet,
            recurrenceStartSet: SeriesKept.flags(recurrence, recurrenceEdited).recurrenceStartSet,
            targetAudience: audience || 0,
            scope: seriesScoped ? scope : "",
            online: channel || root.personalAccount ? true : online,
            channel: channel,
            recurrence: sentRecurrence(recurrence),
            showAs: showAs,
            send: send,
            editingId: editingId,
            sendPersonalInvites: personalInvites,
            calendarId: mode === "new" ? targetCalendar : "",
            // (An existing event's are saved as they're picked.)
            // (New ▸ Channel meeting's form has Category ▾ too, TASK-0758.)
            categories: mode === "new" && (!channel || channelForm) ? eventCategories : [],
            reminder: mode === "new" && !channel ? reminder : 15,
            isPrivate: mode === "new" && !channel && sensitivity === "private",
            // (The Options pane's picks, a new meeting's only.)
            meetingOptions: mode === "new" && meetingOptionsOffered ? optionPicks : ({}),
            templateId: virtualAppointment ? "firstparty_e514e598-fba6-4e1f-b8b3-138dd3bca748" : "",
            outlook: outlookPage ? outlookDiff : ({}),
            guests: virtualAppointment ? guests.map(g => ({ displayName: g.name.trim(), emailAddress: g.email.trim() })) : [],
            schedulingEvent: personalMeeting
        }
    }
    function primaryAction() {
        if (primaryKind === "join") { if (event.join_url) root.join(); return }
        if (!primaryEnabled) return
        // A new repeat for a series asks first (Outlook's "Edit series");
        // this and all following events are sent as they are.
        if (existing && isSeries && recurrenceEdited && scope !== "following") { editSeriesDialog.open(); return }
        sendNow()
    }
    function sendNow() {
        if (asksAudience()) { audienceDialog.open(); return }
        submit(form(primaryKind !== "save", 0))
    }
    Shortcut { sequence: "Ctrl+S"; enabled: root.visible && !root.readOnly; onActivated: root.primaryAction() }
    // Teams' event form keys (Teams on the web, 2026-12-09): Ctrl+Enter
    // sends a meeting (nothing while the button is an appointment's Save);
    // Esc closes the form, asking "Discard event" first once something
    // changed. (Esc as a key the form's fields pass up, not a Shortcut:
    // a menu or dialog open over the form keeps its own Esc.)
    Shortcut { sequences: ["Ctrl+Return", "Ctrl+Enter"]; enabled: root.visible && !root.readOnly && root.primaryKind === "send" && root.primaryEnabled; onActivated: root.primaryAction() }
    Keys.onEscapePressed: e => { if (!discardDialog.visible) { root.requestClose(); e.accepted = true } }
    function requestClose() {
        if (!root.readOnly && (root.dirty || root.outlookChanged)) discardDialog.open()
        else root.closed()
    }
    /// The harness's view of the close (--cal-window-close): the window's
    /// Close as a tap on it, Discard event shown, and its OK.
    function stripCloseForTest() { obCloseTap.tapped(null, Qt.LeftButton) }
    function discardShownForTest() { return discardDialog.visible }
    function discardOkForTest() { discardDialog.ok() }
    /// Leave the form for something else (another Activity item while it
    /// shows there): "Discard event" first when it holds changes; on OK it
    /// closes, then `then` runs.
    property var discardThen: null
    function confirmLeave(then) {
        if (!root.readOnly && (root.dirty || root.outlookChanged)) { discardThen = then; discardDialog.open() }
        else then()
    }
    // Discard event (Outlook's, DiscardEventDialog): Cancel and Escape
    // drop the deferred destination; OK closes the form, then takes it.
    DiscardEventDialog {
        id: discardDialog
        th: theme
        onDismissed: root.discardThen = null
        onDiscarded: { const then = root.discardThen; root.discardThen = null; root.closed(); if (then) then() }
    }

    // ── people ──────────────────────────────────────────────────────
    function addPerson(p, opt) {
        const mail = (p.address || p.mail || "").trim()
        if (!mail) return
        const all = required.concat(optional)
        if (all.some(x => (x.address || "").toLowerCase() === mail.toLowerCase())) return
        const entry = { address: mail, name: p.name || mail }
        if (opt) optional = optional.concat([entry]); else required = required.concat([entry])
    }
    function suggestionsFor(text, forwarding) {
        const t = (text || "").trim().toLowerCase()
        if (t.length < 2) return []
        const taken = (forwarding ? forwardDialog.people : required.concat(optional)).map(p => (p.address || "").toLowerCase())
        return (people || []).filter(p => p.mail && taken.indexOf(p.mail.toLowerCase()) < 0).slice(0, 8)
    }
    function alias(mail) { return "(" + ((mail || "").split("@")[0] || "").toUpperCase() + ")" }
    function availability(mail) { return freeBusy[(mail || "").toLowerCase()] || "" }
    /// A chip's free/busy as Teams' form shows it (its scheduling form's
    /// getStatus, read from Teams' calendar bundle on winpc 2026-11-29):
    /// on the organizer's page of a meeting whose times haven't changed, an
    /// invitee (a room too) who accepted it shows Free, and one who answered
    /// Tentative and is Tentative then shows Free (the meeting itself is
    /// what makes them busy); otherwise their free/busy for the meeting's
    /// time. (A booked room accepts, so its chip reads Free.)
    function chipAvailability(p) {
        const a = availability(p && p.address)
        if (!a || mode !== "edit" || outlookPage || startAt.getTime() !== atLoad.start || endAt.getTime() !== atLoad.end) return a
        const r = p.response || ""
        return r === "accepted" || (r === "tentativelyAccepted" && a === "Tentative") ? "Free" : a
    }
    function availabilityText(a) { return ({ Free: qsTr("Free"), Busy: qsTr("Busy"), Tentative: qsTr("Tentative"), Oof: qsTr("Away"), WorkingElsewhere: qsTr("Working elsewhere"), Unknown: qsTr("Unknown") })[a] || "" }
    /// A room chip's free/busy on Outlook's page: the room's at the
    /// meeting's time, Free while the times are as sent and the room has
    /// accepted (the meeting is what books it; Teams 26304 reads the
    /// organizer's booked room "Available").
    function outlookRoomAvailability(p) {
        const a = availability(p && p.address)
        if (!a || startAt.getTime() !== atLoad.start || endAt.getTime() !== atLoad.end) return a
        return (p.response || "") === "accepted" ? "Free" : a
    }
    /// Outlook's place chips as its place field draws them: the place, a
    /// room's free/busy ("Available" when free), the chip's width (a room's
    /// text at 41, a place's at 15; then 8, the 20 px x and 11), and its
    /// remove.
    readonly property var outlookPlaceChips: (outlookPage ? places : []).map(p => {
        var a = p.room ? outlookRoomAvailability(p) : ""
        var status = a === "Free" ? qsTr("Available") : availabilityText(a)
        var text = p.room ? Math.max(oChipName.advanceWidth(p.name || ""), oChipSub.advanceWidth(status)) : oChipName.advanceWidth(p.name || "")
        return { name: p.name, room: !!p.room, status: status, free: a === "Free", color: a && a !== "Free" ? availabilityColor(a) : "",
                 width: (p.room ? 41 : 15) + Math.ceil(text) + 8 + 20 + 11,
                 // (Not a room while this and following events are edited: that
                 // update keeps the meeting's rooms.)
                 remove: p.room && attendeesLocked ? null : () => removePlace(places.indexOf(p)) }
    })
    function availabilityColor(a) { return a === "Free" ? theme.hc(outlookPage ? "#107C10" : "#237B4B", "#3FF23F") : a === "Busy" || a === "Oof" ? theme.hc("#C4314B", "#FFFFFF") : a === "Tentative" ? theme.hc("#8764B8", "#FFFFFF") : theme.textSecondary }

    // ── times ───────────────────────────────────────────────────────
    function parseTime(t, base) {
        const m = /^\s*(\d{1,2})(?::(\d{2}))?\s*([ap])?/i.exec(t || "")
        if (!m) return null
        let h = +m[1] % 24, min = +(m[2] || 0)
        if (m[3]) { h = h % 12; if (m[3].toLowerCase() === "p") h += 12 }
        if (min > 59) return null
        const d = new Date(base); d.setHours(h, min, 0, 0)
        return d
    }
    function setStart(d) {
        const len = endAt - startAt
        startAt = d; endAt = new Date(d.getTime() + Math.max(0, len))
        markDirty()
    }
    function setEnd(d) {
        endAt = d < startAt ? new Date(startAt) : d
        markDirty()
    }

    // (In Teams 26334's window: #1F1F1F in dark and high contrast.)
    Rectangle { anchors.fill: parent; color: root.outlookPage ? theme.pick("#FAFAFA", root.windowed ? "#1F1F1F" : "#141414", root.windowed ? "#1F1F1F" : "#000000") : theme.surface }

    // ── header ──────────────────────────────────────────────────────
    Item {
        id: header
        width: parent.width; height: root.outlookPage ? 48 : 61
        // Outlook's title bar: "<subject> - Event instance" 14 #616161 at
        // 16, Close 48 x 48 at the right, a #D1D1D1 line under it.
        Rectangle {
            visible: root.outlookPage
            // (theme.surface outside the window: #FFFFFF, #1F1F1F, #000000.)
            anchors.fill: parent; color: theme.pick(root.windowed ? "#EBEBEB" : "#FFFFFF", root.windowed ? "#000000" : "#1F1F1F", "#000000")
            Text {
                x: 16; anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 16 - 56; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: (root.event.subject || qsTr("(No title)")) + " - " + (root.outlookRead ? qsTr("Meeting - Calendar") : root.scope === "occurrence" ? qsTr("Event instance") : root.scope === "series" ? qsTr("Event series") : qsTr("Meeting"))
                font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
            }
            // Open in new window (Outlook's form pops itself out).
            Rectangle {
                id: obPop
                anchors.right: parent.right; anchors.rightMargin: 48; width: 48; height: 48
                visible: !root.poppedOut
                color: obPopHover.hovered ? theme.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "open-20"; size: 20; color: theme.onFill(obPop, theme.textStrong) }
                HoverHandler { id: obPopHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.command("popout") }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Open in new window")
            }
            Rectangle {
                id: obClose
                anchors.right: parent.right; width: 48; height: 48
                color: obCloseHover.hovered ? theme.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.onFill(obClose, theme.textStrong) }
                HoverHandler { id: obCloseHover; cursorShape: Qt.PointingHandCursor }
                // (As Esc: Discard event first when something changed, TASK-0739.)
                TapHandler { id: obCloseTap; onTapped: root.requestClose() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Close")
            }
            Rectangle { visible: !root.windowed; anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: theme.stroke }
        }
        Rectangle {
            id: hcFill1
            visible: !root.outlookPage
            x: 20; y: 14; width: 32; height: 32; radius: 4
            color: theme.brandFill
            FluentIcon { anchors.centerIn: parent; name: "calendar-20"; size: 20; color: theme.onFill(hcFill1, "white") }
        }
        Text {
            id: titleText
            visible: !root.outlookPage
            x: 60; anchors.verticalCenter: parent.verticalCenter
            // (Beside Activity Teams keeps the whole title while the
            // picked tab, +N and Add a tab fit after it: cal34's 448 of a
            // 1112 px page.)
            width: Math.min(implicitWidth, root.teamsPage ? Math.max(0, headerButtons.x - 60 - 2 - 160) : root.width * 0.35)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.mode === "new" ? (root.virtualAppointment ? qsTr("Virtual appointment") : qsTr("New meeting")) : (root.event.subject || qsTr("(No title)"))
            font.family: theme.font; font.pixelSize: 18; font.weight: Font.Bold
            color: theme.text
        }
        // The tabs (Teams' form, measured on winpc 2026-11-29: each tab
        // its name 14/20 with 8 either side, 56.33 tall from 2 down, 6
        // after the title; the picked one 600 with a 3 px brand line; your
        // channel meeting's page has Chat, Details, Scheduling Assistant,
        // Recap, Attendance, Meeting Whiteboard, Breakout rooms and Q&A;
        // those that don't fit before the buttons go under "+N").
        FontMetrics { id: tabFont; font.family: theme.font; font.pixelSize: 14 }
        FontMetrics { id: tabFontSel; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
        Row {
            id: tabRow
            visible: !root.outlookPage
            // (2 after the title beside Activity, cal34; 6 on Teams' own form.)
            x: titleText.x + titleText.width + (root.teamsPage ? 2 : 6); height: parent.height
            readonly property var fit: {
                const names = root.tabNames
                const sel = Math.max(0, names.map(n => n[0]).indexOf(root.tab))
                const selAdded = root.addedTab(root.tab)
                const chevron = selAdded && root.addedTabHasChevron(selAdded) ? 18 : 0
                const w = names.map((n, i) => (i === sel ? tabFontSel : tabFont).advanceWidth(n[1]) + 16 + (i === sel ? chevron : 0))
                const avail = headerButtons.x - tabRow.x - 10 - (root.canAddTab ? 32 : 0)
                if (w.reduce((a, b) => a + b, 0) <= avail) return names.map((n, i) => i)
                let budget = avail - tabFont.advanceWidth("+" + names.length) - 4 - w[sel]
                const shown = [sel]
                for (let i = 0; i < names.length; i++) {
                    if (i === sel) continue
                    if (w[i] > budget) break
                    budget -= w[i]; shown.push(i)
                }
                return shown.sort((a, b) => a - b)
            }
            readonly property var hidden: root.tabNames.map((n, i) => i).filter(i => fit.indexOf(i) < 0)
            Repeater {
                model: tabRow.fit.map(i => root.tabNames[i])
                Item {
                    id: tabItem
                    required property var modelData
                    readonly property bool on: root.tab === modelData[0]
                    // The open added tab shows its chevron (Teams'
                    // tab-item-chevron: 14 px, 4 after the name; Home's tab
                    // on "Design review" was 72.5 wide, winpc 2026-11-29),
                    // which opens its menu.
                    readonly property bool menuable: on && !!added && root.addedTabHasChevron(added)
                    width: tabLabel.implicitWidth + 16 + (menuable ? 18 : 0); height: 56.33; y: 2
                    FluentIcon {
                        visible: tabItem.menuable
                        x: tabLabel.x + tabLabel.implicitWidth + 4 + 1; anchors.verticalCenter: tabLabel.verticalCenter
                        name: "chevron-down-12"; size: 12; color: addedTabChevronMenu.opened && addedTabChevronMenu.tab === tabItem.added ? theme.brand : theme.text
                    }
                    Text {
                        id: tabLabel
                        x: 8; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: tabItem.modelData[1]
                        font.family: theme.font; font.pixelSize: 14; font.weight: tabItem.on ? Font.DemiBold : Font.Normal
                        color: tabItem.on || tabHover.hovered ? theme.text : theme.textStrong
                    }
                    Rectangle { visible: tabItem.on; x: 8; y: parent.height - 3; width: tabLabel.implicitWidth + (tabItem.menuable ? 18 : 0); height: 3; radius: 1.5; color: theme.brand }
                    HoverHandler { id: tabHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            if (tabItem.menuable) { addedTabChevronMenu.tab = tabItem.added; addedTabChevronMenu.parent = tabItem; addedTabChevronMenu.x = 0; addedTabChevronMenu.y = tabItem.height; addedTabChevronMenu.open(); return }
                            root.openTab(tabItem.modelData[0])
                        }
                    }
                    // An added tab's menu on a right click (Open in
                    // browser, Rename, Settings, About this tab, Move left,
                    // Move right, Remove); on the open tab its chevron's
                    // (Teams' tab list shows the open tab's submenu there).
                    readonly property var added: root.addedTab(modelData[0])
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        enabled: !!tabItem.added
                        onTapped: (ev) => {
                            const m = tabItem.menuable ? addedTabChevronMenu : addedTabMenu
                            m.tab = tabItem.added; m.parent = tabItem; m.x = ev.position.x; m.y = ev.position.y; m.open()
                        }
                    }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData[1]
                    Accessible.selected: on
                }
            }
            // "+N" (Teams' tab-overflow-button: 14 px #616161, padding 0 2).
            Item {
                id: tabMore
                visible: tabRow.hidden.length > 0
                y: 2; width: tabMoreText.implicitWidth + 4; height: 56.33
                Text { id: tabMoreText; x: 2; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: "+" + tabRow.hidden.length; font.family: theme.font; font.pixelSize: 14; color: tabMoreHover.hovered ? theme.text : theme.textSecondary }
                HoverHandler { id: tabMoreHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: tabMoreMenu.open() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("%1 more tabs.").arg(tabRow.hidden.length)
                // (An added tab has its menu beside its row: Teams'
                // tab-item-with-submenu, the name then a chevron.)
                MenuPopup {
                    id: tabMoreMenu
                    x: 5; y: parent.height + 5
                    items: tabRow.hidden.map(i => {
                        var t = root.addedTab(root.tabNames[i][0])
                        var m = t ? root.addedTabOverflowItems(t) : []
                        return m.length ? { label: root.tabNames[i][1], submenu: m, split: true } : { label: root.tabNames[i][1] }
                    })
                    onPicked: k => root.openTab(root.tabNames[tabRow.hidden[k]][0])
                    onSubPicked: (k, sub) => { const t = root.addedTab(root.tabNames[tabRow.hidden[k]][0]); if (t) root.addedTabAction(root.addedTabOverflowEntries(t)[sub].key, t) }
                }
            }
            // "+" (Teams' add-tab-button after the tabs and "+N", measured on
            // winpc 2026-11-29 on a channel meeting's page: 32 wide, the 20
            // px AddSquare in #424242, hovered the filled glyph in brand;
            // "Add a tab"): Teams' Add a tab picker for the meeting.
            Item {
                id: addTabButton
                visible: root.canAddTab
                y: 2; width: 32; height: 56.33
                FluentIcon {
                    anchors.centerIn: parent
                    name: addTabHover.hovered ? "add-square-20-filled" : "add-square-20"; size: 20
                    color: addTabHover.hovered ? theme.brand : theme.textStrong
                }
                HoverHandler { id: addTabHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.addTabRequested(root.tabHome) }
                ToolTip.visible: addTabHover.hovered
                ToolTip.delay: 500
                ToolTip.text: qsTr("Add a tab")
                Accessible.role: Accessible.PageTab
                Accessible.name: qsTr("Add a tab")
            }
            MenuPopup {
                id: addedTabMenu
                property var tab: null
                items: tab ? root.addedTabMenuItems(tab) : []
                onPicked: i => root.addedTabAction(root.addedTabEntries(addedTabMenu.tab)[i].key, addedTabMenu.tab)
            }
            // The open tab's chevron menu: its menu with Reload tab first
            // (Teams' chevron on "Home": Reload tab, Open in browser,
            // Rename, Settings, About this tab, Move left, Move right,
            // Remove; Move left off in second place, Move right off when
            // last or last before "+N").
            MenuPopup {
                id: addedTabChevronMenu
                property var tab: null
                items: tab ? root.addedTabChevronItems(tab) : []
                onPicked: i => root.addedTabAction(root.addedTabChevronEntries(addedTabChevronMenu.tab)[i].key, addedTabChevronMenu.tab)
            }
        }
        Row {
            id: headerButtons
            visible: !root.outlookPage
            anchors.right: parent.right; anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            FormButton {
                visible: !!root.primaryKind && (root.primaryKind !== "join" || (!!root.event.join_url && !(root.teamsPage && root.event.is_cancelled)))
                primary: true; label: root.primaryLabel; enabledState: root.primaryEnabled
                // (Join without its camera on the page beside Activity: cal32.)
                icon: root.teamsPage && root.primaryKind === "join" ? "" : ({ join: "video-20", send: "send-20", save: "save-20" })[root.primaryKind] || ""
                onClicked: root.primaryAction()
            }
            // (In a window of its own the window closes it: Teams 26334's
            // New meeting window has Save only, TASK-0758. Teams' page
            // beside Activity's feed has no Close either: Open meeting
            // details in new window, its open icon.)
            FormButton { visible: !root.poppedOut && !root.teamsPage; label: qsTr("Close"); onClicked: root.closed() }
            BarButton {
                id: teamsPop
                visible: root.teamsPage && !root.poppedOut
                anchors.verticalCenter: parent.verticalCenter
                icon: "open-20"; tip: qsTr("Open meeting details in new window")
                onClicked: root.command("popout")
            }
        }
        Rectangle { visible: !root.outlookPage; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.dividerSoft }
    }

    // ── command bar ─────────────────────────────────────────────────
    Item {
        id: bar
        // (Teams for personal use's New meeting form has no command bar:
        // no Show as or Category.)
        readonly property bool personalNew: backend.personalAccount && !root.existing && !root.outlookPage
        visible: !personalNew
        anchors.top: header.bottom; anchors.topMargin: root.outlookPage ? 8 : 0
        x: root.outlookPage ? 16 : 0
        width: root.outlookPage ? (root.windowed && root.paneOpen ? root.width - 32 : root.width - 16 - 68) : optionsPane.visible && root.paneOpen ? optionsPane.x : parent.width; height: personalNew ? 0 : root.outlookPage ? 40 : 41
        // Outlook's command bar: a white card, radius 8, padding 4 8; its
        // buttons 31 tall (20 px glyph, 14 px #424242 label, a 12 px ▾).
        // Outlook's command bar (Teams' event page, winpc 2026-11-24):
        // - your one-off event: Event | Series, Cancel, Share ▾,
        //   Duplicate | Busy ▾, Reminder ▾, Categories ▾, Private ▾ |
        //   (a Teams meeting: Apps |) Print (and … with Breakout rooms);
        // - your series: Cancel (▾ on one event: This event / This and all
        //   following / All events), the rest as above; one event and
        //   this and following keep Private greyed, this and following
        //   the show-as, reminder and category menus too;
        // - an invitation: Accept, Decline, Follow, RSVP with note,
        //   Propose new time, More options ▾ | Delete, Share ▾, Duplicate
        //   | show as ▾, Reminder ▾, Categories ▾, Private ▾ | Apps |
        //   Print, … (Save as .ics);
        // dividers 12.67 wide (a 16 px #D1D1D1 line), buttons 4 apart.
        FluentSurface {
            visible: root.outlookPage
            anchors.fill: parent; depth: 4; radius: 8; color: root.pageCard; borderColor: "transparent"
            Row {
                id: obLeft
                x: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                // Too narrow for all of it, the bar's last items go under
                // its "…", as Outlook's command bar folds them: Print, Apps,
                // Private, Categories, Reminder, Busy, Duplicate, Share
                // (CommandBar.barFold, from the items' own widths; the "…"
                // kept at the end). Items say `shown`; folded ones hide.
                readonly property real room: parent.width - obRight.width - 24
                readonly property int fold: {
                    let w = -spacing
                    for (const c of children) if (c.shown === true) w += c.width + spacing
                    if (w <= room) return 0
                    const gap = x => x.shown ? x.width + spacing : 0
                    return CommandBar.barFold(w, room - (obMore.shown ? 0 : obMore.width + spacing),
                        [gap(obPrint), gap(obApps) + gap(obAppsSep), gap(obPrivate), gap(obCats), gap(obReminder), gap(obShowAs) + gap(obSepB), gap(obDup), gap(obShare) + gap(obSepA)])
                }
                // An answered invitation: one menu with your answer
                // (Teams' event page on testpc2 as OST Test 2, 2026-11-29:
                // "✓ Accepted ▾", 112 wide; its menu the other answers, then
                // RSVP with note and Propose new time).
                OutlookBarButton {
                    id: obAnswer
                    shown: root.outlookRead && !!root.outlookAnswer
                    icon: ({ accepted: "checkmark-20", tentativelyAccepted: "question-20", declined: "dismiss-20" })[root.event.response] || ""
                    iconColor: ({ accepted: theme.hc("#498205", "#3FF23F"), tentativelyAccepted: theme.textStrong, declined: theme.hc("#A4262C", "#FFFFFF") })[root.event.response] || theme.textStrong
                    label: root.outlookAnswer; chevron: true
                    onClicked: obAnswerMenu.open()
                    MenuPopup {
                        id: obAnswerMenu
                        y: obAnswer.height + 1
                        readonly property var answers: [
                            { r: "Accept", key: "accepted", label: qsTr("Accept"), icon: "checkmark-20", iconColor: theme.hc("#498205", "#3FF23F") },
                            { r: "Decline", key: "declined", label: qsTr("Decline"), icon: "dismiss-20", iconColor: theme.hc("#A4262C", "#FFFFFF") },
                            { r: "Follow", key: "following", label: qsTr("Follow"), icon: "calendar-eye-20", iconColor: theme.hc("#881798", "#FFFFFF") },
                            { r: "Tentative", key: "tentativelyAccepted", label: qsTr("Tentative"), icon: "question-20", iconColor: theme.hc("#0078D4", "#FFFFFF") }
                        ].filter(a => a.key !== root.event.response)
                        items: answers.map(a => ({ label: a.label, icon: a.icon, iconColor: a.iconColor }))
                            .concat([{ label: qsTr("RSVP with note"), icon: "note-20" }])
                            .concat(root.event.allow_new_time_proposals !== false ? [{ label: qsTr("Propose new time"), icon: "calendar-clock-20" }] : [])
                        onPicked: i => {
                            if (i < answers.length) {
                                const r = answers[i].r
                                if (root.isSeries) { seriesMenu.response = r; seriesMenu.parent = obAnswer; seriesMenu.y = obAnswer.height + 4; seriesMenu.open() }
                                else root.respond(r, true, "", false)
                            } else if (i === answers.length) rsvpDialog.openFor()
                            else root.barCommand("owa:Propose new time")
                        }
                    }
                }
                // An invitation's answers.
                Repeater {
                    model: root.outlookRead && !root.outlookAnswer ? [
                        { r: "Accept", t: qsTr("Accept"), icon: "checkmark-20", c: theme.hc("#498205", "#3FF23F") },
                        { r: "Decline", t: qsTr("Decline"), icon: "dismiss-20", c: theme.hc("#A4262C", "#FFFFFF") },
                        { r: "Follow", t: qsTr("Follow"), icon: "calendar-eye-20", c: theme.hc("#881798", "#FFFFFF") }
                    ] : []
                    OutlookBarButton {
                        id: rsvpBtn2
                        required property var modelData
                        icon: modelData.icon; iconColor: modelData.c; label: modelData.t
                        onClicked: {
                            if (root.isSeries) { seriesMenu.response = modelData.r; seriesMenu.parent = rsvpBtn2; seriesMenu.y = rsvpBtn2.height + 4; seriesMenu.open() }
                            else root.respond(modelData.r, true, "", false)
                        }
                    }
                }
                OutlookBarButton { shown: root.outlookRead && !root.outlookAnswer; icon: "note-20"; accessible: qsTr("RSVP with note"); onClicked: rsvpDialog.openFor() }
                OutlookBarButton { shown: root.outlookRead && !root.outlookAnswer && root.event.allow_new_time_proposals !== false; icon: "calendar-clock-20"; accessible: qsTr("Propose new time"); onClicked: root.barCommand("owa:Propose new time") }
                OutlookBarButton {
                    id: obRespMore
                    shown: root.outlookRead && !root.outlookAnswer
                    icon: "chevron-down-20"; accessible: qsTr("More options")
                    onClicked: obRespMoreMenu.open()
                    MenuPopup {
                        id: obRespMoreMenu
                        y: obRespMore.height + 1
                        items: [{ label: qsTr("Tentative"), icon: "question-circle-20" }]
                        onPicked: i => { if (root.isSeries) { seriesMenu.response = "Tentative"; seriesMenu.parent = obRespMore; seriesMenu.y = obRespMore.height + 4; seriesMenu.open() } else root.respond("Tentative", true, "", false) }
                    }
                }
                ObSep { shown: root.outlookRead }
                OutlookBarButton { shown: root.outlookRead; icon: "delete-20"; accessible: qsTr("Delete"); onClicked: root.barCommand("delete") }
                // Your one-off event: Event | Series.
                OutlookBarButton {
                    shown: root.outlookEdit && !root.isSeries
                    radio: true; checked: !root.recurrence; icon: "calendar-empty-20-filled"; label: qsTr("Event")
                    onClicked: if (root.recurrence) { root.recurrence = null; root.markDirty() }
                }
                OutlookBarButton {
                    shown: root.outlookEdit && !root.isSeries
                    radio: true; checked: !!root.recurrence; icon: "arrow-repeat-all-20"; label: qsTr("Series")
                    onClicked: if (!root.recurrence) { root.recurrence = root.defaultSeries(); root.markDirty(); root.timeOpen = true }
                }
                ObSep { shown: root.outlookEdit && !root.isSeries }
                OutlookBarButton {
                    id: obCancel
                    shown: root.outlookEdit
                    icon: "calendar-cancel-20"; iconColor: theme.pick("#A4262C", "#DC5F63", "#DC5F63"); label: qsTr("Cancel")
                    chevron: root.seriesScoped && root.scope === "occurrence"
                    onClicked: { if (chevron) pageCancelMenu2.open(); else root.openCancel(root.seriesScoped ? root.scope : "") }
                    MenuPopup {
                        id: pageCancelMenu2
                        y: obCancel.height + 1
                        items: [{ label: qsTr("This event") }, { label: qsTr("This and all following events") }, { label: qsTr("All events in the series") }]
                        onPicked: i => root.openCancel(["occurrence", "following", "series"][i])
                    }
                }
                OutlookBarButton {
                    id: obShare
                    folded: obLeft.fold > 7
                    // (#3595DE in Dark and High contrast: Teams 26304, cal30b.)
                    icon: "arrow-forward-20"; iconColor: theme.pick("#0078D4", "#3595DE", "#3595DE"); chevron: true; accessible: qsTr("Share")
                    onClicked: obShareMenu.open()
                    MenuPopup {
                        id: obShareMenu
                        y: obShare.height + 1
                        items: [{ label: qsTr("Forward this event"), icon: "arrow-forward-20", iconColor: theme.hc("#0078D4", "#FFFFFF") }]
                            .concat(root.event.join_url ? [{ label: qsTr("Copy join link"), icon: "link-20" }] : [])
                        onPicked: i => root.barCommand(i === 0 ? "owa:Forward" : "copy")
                    }
                }
                OutlookBarButton { id: obDup; folded: obLeft.fold > 6; icon: "square-multiple-20"; accessible: qsTr("Duplicate event"); onClicked: root.barCommand("owa:Duplicate") }
                ObSep { id: obSepA; folded: obLeft.fold > 7 }
                // Busy ▾ (show as), Reminder ▾, Categories ▾, Private ▾:
                // saved as they're picked, as Outlook does.
                OutlookBarButton {
                    id: obShowAs
                    folded: obLeft.fold > 5
                    icon: "calendar-pattern-20"; label: root.outlookShowAs[root.showAs] || qsTr("Busy"); chevron: true
                    enabledState: root.personalEditable
                    onClicked: obShowAsMenu.open()
                    MenuPopup {
                        id: obShowAsMenu
                        y: obShowAs.height + 1
                        radioColumn: true; radioLabelX: 26
                        items: ["Free", "WorkingElsewhere", "Tentative", "Busy", "Oof"].map(k => ({ label: root.outlookShowAs[k], checked: root.showAs === k }))
                        onPicked: i => { const k = ["Free", "WorkingElsewhere", "Tentative", "Busy", "Oof"][i]; root.showAs = k; root.barCommand("showAs:" + ({ Free: "free", WorkingElsewhere: "workingElsewhere", Tentative: "tentative", Busy: "busy", Oof: "oof" })[k]) }
                    }
                }
                OutlookBarButton {
                    id: obReminder
                    folded: obLeft.fold > 4
                    icon: "clock-alarm-20"; chevron: true; enabledState: root.personalEditable
                    accessible: qsTr("Reminder, %1 selected").arg(root.reminderLabel(root.reminder))
                    onClicked: obReminderMenu.open()
                    MenuPopup {
                        id: obReminderMenu
                        y: obReminder.height + 1
                        radioColumn: true; radioLabelX: 26
                        items: root.reminderChoices.map(m => ({ label: root.reminderLabel(m), checked: root.reminder === m }))
                            .concat([{ separator: true }, { label: root.emailReminders.length ? qsTr("Edit email reminder") : qsTr("Add email reminder") }])
                        onPicked: i => {
                            if (i < root.reminderChoices.length) { root.reminder = root.reminderChoices[i]; root.barCommand("reminder:" + root.reminder) }
                            else emailReminderDialog.openFor(root.emailReminders)
                        }
                    }
                }
                OutlookBarButton {
                    id: obCats
                    folded: obLeft.fold > 3
                    icon: "tag-20"; chevron: true; enabledState: root.personalEditable; accessible: qsTr("Categories")
                    onClicked: obCatsMenu.open()
                    MenuPopup {
                        id: obCatsMenu
                        y: obCats.height + 1
                        radioColumn: true; radioLabelX: 50
                        items: (root.categories || []).map(c => ({ label: c.name, tag: root.categoryTag(c.color), checked: root.eventCategories.indexOf(c.name) >= 0, persist: true }))
                            .concat([{ separator: true }, { label: qsTr("New category") }])
                        onPicked: i => {
                            const c = (root.categories || [])[i]
                            if (!c) { newCategoryDialog.openNew(); return }
                            const l = root.eventCategories.slice(), k = l.indexOf(c.name)
                            if (k >= 0) l.splice(k, 1); else l.push(c.name)
                            root.eventCategories = l
                            root.barCommand("cat:" + c.name)
                        }
                    }
                }
                OutlookBarButton {
                    id: obPrivate
                    folded: obLeft.fold > 2
                    icon: root.sensitivity === "private" ? "lock-closed-20" : "lock-open-20"; chevron: true
                    enabledState: root.personalEditable && root.scope !== "occurrence"
                    accessible: root.sensitivity === "private" ? qsTr("Private") : qsTr("Not private")
                    onClicked: obPrivateMenu.open()
                    MenuPopup {
                        id: obPrivateMenu
                        y: obPrivate.height + 1
                        radioColumn: true; radioLabelX: 26
                        items: [{ label: qsTr("Private"), checked: root.sensitivity === "private" }, { label: qsTr("Not private"), checked: root.sensitivity !== "private" }]
                        onPicked: i => { const s = i === 0 ? "private" : "normal"; if (s !== root.sensitivity) { root.sensitivity = s; root.barCommand("private") } }
                    }
                }
                ObSep { id: obSepB; folded: obLeft.fold > 5 }
                // A Teams meeting's Apps (its meeting apps) and divider.
                OutlookBarButton { id: obApps; shown: !!root.event.join_url; folded: obLeft.fold > 1; icon: "app-folder-20"; accessible: qsTr("Apps"); onClicked: root.barCommand("apps") }
                ObSep { id: obAppsSep; shown: !!root.event.join_url; folded: obLeft.fold > 1 }
                OutlookBarButton { id: obPrint; folded: obLeft.fold > 0; icon: "print-20"; accessible: qsTr("Print"); onClicked: root.barCommand("owa:Print") }
                // (Answered, the bar has room for Save as .ics; otherwise
                // it waits under ···.)
                OutlookBarButton { shown: root.outlookRead && !!root.outlookAnswer; icon: "arrow-download-20"; accessible: qsTr("Save as .ics"); onClicked: root.barCommand("owa:Save as .ics") }
                OutlookBarButton {
                    id: obMore
                    shown: (root.outlookRead && !root.outlookAnswer) || (!root.outlookRead && !!root.event.join_url)
                    visible: shown || obLeft.fold > 0
                    icon: "more-horizontal-20"; accessible: qsTr("More options")
                    onClicked: obMoreMenu.open()
                    MenuPopup {
                        id: obMoreMenu
                        y: obMore.height + 1
                        // What the bar folded, first, in its order (a menu
                        // as its submenu), then the "…"'s own.
                        readonly property var foldedItems: [
                            { item: obShare, label: qsTr("Share"), icon: "arrow-forward-20", menu: obShareMenu },
                            { item: obDup, label: qsTr("Duplicate event"), icon: "square-multiple-20", cmd: "owa:Duplicate" },
                            { item: obShowAs, label: obShowAs.label, icon: "calendar-pattern-20", menu: obShowAsMenu },
                            { item: obReminder, label: qsTr("Reminder"), icon: "clock-alarm-20", menu: obReminderMenu },
                            { item: obCats, label: qsTr("Categories"), icon: "tag-20", menu: obCatsMenu },
                            { item: obPrivate, label: obPrivate.accessible, icon: obPrivate.icon, menu: obPrivateMenu },
                            { item: obApps, label: qsTr("Apps"), icon: "app-folder-20", cmd: "apps" },
                            { item: obPrint, label: qsTr("Print"), icon: "print-20", cmd: "owa:Print" }
                        ].filter(f => f.item.shown && f.item.folded)
                        items: foldedItems.map(f => f.menu ? { label: f.label, icon: f.icon, submenu: f.menu.items, enabled: f.item.enabledState } : { label: f.label, icon: f.icon, enabled: f.item.enabledState })
                            .concat(!obMore.shown ? [] : root.outlookRead ? [{ label: qsTr("Save as .ics"), icon: "arrow-download-20" }] : [{ label: qsTr("Breakout rooms"), icon: "people-community-20" }])
                        onPicked: i => {
                            if (i < foldedItems.length) { if (foldedItems[i].cmd) root.barCommand(foldedItems[i].cmd) }
                            else root.barCommand(root.outlookRead ? "owa:Save as .ics" : "owa:Breakout rooms")
                        }
                        onSubPicked: (i, j) => { if (foldedItems[i] && foldedItems[i].menu) foldedItems[i].menu.picked(j) }
                    }
                }
            }
            Row {
                id: obRight
                anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                OutlookBarButton {
                    visible: root.outlookEdit && (root.primaryKind === "send" || root.primaryKind === "save")
                    primary: true; strong: true; icon: root.primaryKind === "save" ? "save-20" : "send-20"; label: root.primaryLabel
                    onClicked: root.primaryAction()
                }
                OutlookBarButton { visible: !!root.event.join_url; outlined: true; strong: true; icon: "video-20"; label: qsTr("Join"); onClicked: root.join() }
                OutlookBarButton { visible: !!root.event.join_url; outlined: true; strong: true; icon: "chat-20"; label: qsTr("Chat"); accessible: qsTr("Chat with participants"); onClicked: root.openChat() }
            }
        }
        Row {
            visible: !root.outlookPage
            x: 24; height: 40
            // Organizer of an existing meeting.
            // (Your series' page: Cancel ▾ This event / This and all
            // following events / All events in the series, as Teams'.)
            BarButton2 {
                id: cancelBarBtn
                visible: root.mode === "edit"
                icon: "dismiss-20"; label: qsTr("Cancel meeting"); strong: true
                chevron: root.seriesScoped && !root.channel
                onClicked: {
                    if (root.channel) cancelDialog.open()
                    else if (root.seriesScoped) pageCancelMenu.open()
                    else root.openCancel("")
                }
                MenuPopup {
                    id: pageCancelMenu
                    y: cancelBarBtn.height
                    items: [{ label: qsTr("This event") }, { label: qsTr("This and all following events") }, { label: qsTr("All events in the series") }]
                    onPicked: i => root.openCancel(["occurrence", "following", "series"][i])
                }
            }
            // (Your channel meeting's page, Teams desktop on testpc1 as
            // ost-test1, 2026-11-27: Cancel meeting, a line, Copy link,
            // Show as greyed, ···.)
            Rectangle { visible: root.mode === "edit"; width: 1; height: 20; y: 10; color: theme.divider }
            // An invitation on Teams' page (an Activity item's meeting): RSVP ▾
            // first, brand, then a line (Teams 26304.1215.5447.8183 on testpc2
            // as OST Test 2, 2026-12-15: RSVP ▾ | Copy link, Forward, Show as).
            BarButton2 {
                id: rsvpBarBtn
                visible: root.teamsPage && root.readOnly && !!root.event.id && !root.event.is_organizer && !root.event.is_cancelled && !root.teamCalendarEvent
                icon: "arrow-reply-20"; label: qsTr("RSVP"); strong: true; chevron: true
                onClicked: rsvpPop.openFor(rsvpBarBtn)
            }
            Rectangle { visible: rsvpBarBtn.visible; width: 1; height: 20; y: 10; color: root.th.divider }
            // A canceled meeting you were invited to, on Teams' page: Remove
            // from calendar (its trash icon, brand), then a line.
            BarButton2 {
                visible: root.teamsPage && root.readOnly && !!root.event.is_cancelled
                icon: "delete-20"; label: qsTr("Remove from calendar"); strong: true
                onClicked: root.command("remove")
            }
            // A team calendar's meeting (Teams' channel event page: Add to
            // calendar, a line, Copy link, Forward, Show as greyed).
            BarButton2 {
                visible: root.readOnly && root.teamCalendarEvent
                icon: "add-20"; iconColor: theme.brand; label: qsTr("Add to calendar"); strong: true
                onClicked: root.addToCalendar()
            }
            // (Also the line after Remove from calendar on Teams' page.)
            Rectangle { visible: root.readOnly && (root.teamCalendarEvent || (root.teamsPage && !!root.event.is_cancelled)); width: 1; height: 20; y: 10; color: theme.divider }
            BarButton2 { visible: (root.mode === "edit" || root.forwardable) && !!root.event.join_url; icon: "link-20"; label: qsTr("Copy link"); onClicked: root.copyLink() }
            // A channel meeting you're invited to or read from its team's
            // calendar: Forward (Teams desktop on testpc2 as OST Test 2,
            // 2026-11-27: "→ Forward" after Copy link; Forward meeting).
            BarButton2 { visible: root.forwardable; icon: "arrow-right-20"; label: qsTr("Forward"); onClicked: forwardDialog.openFor() }
            BarButton2 {
                id: showAsBtn
                label: qsTr("Show as: %1").arg(root.showAsLabels[root.showAs] || qsTr("Busy")); chevron: true
                // (Teams' page beside Activity lets an invitation's show-as
                // change, saved at once as Outlook's form does: Teams 26304 on
                // testpc2, 2026-12-16, "Show as: Tentative ▾" then Category.)
                enabledState: (!root.readOnly && !(root.existing && root.channel)) || (root.teamsPage && root.readOnly && !!root.event.id && !root.event.is_cancelled)
                onClicked: showAsMenu.open()
                MenuPopup {
                    id: showAsMenu
                    y: showAsBtn.height
                    items: ["Free", "WorkingElsewhere", "Tentative", "Busy", "Oof"].map(k => ({ label: root.showAsLabels[k], checked: root.showAs === k }))
                    onPicked: i => {
                        const k = ["Free", "WorkingElsewhere", "Tentative", "Busy", "Oof"][i]
                        root.showAs = k
                        if (root.teamsPage && root.readOnly) root.barCommand("showAs:" + ({ Free: "free", WorkingElsewhere: "workingElsewhere", Tentative: "tentative", Busy: "busy", Oof: "oof" })[k])
                        else root.markDirty()
                    }
                }
            }
            // Category ▾ after Show as on Teams' page beside Activity (its
            // categories, saved at once).
            BarButton2 {
                id: pageCategoryBtn
                visible: root.teamsPage && root.readOnly && !!root.event.id && !root.event.is_cancelled
                label: qsTr("Category: %1").arg(root.eventCategories.length ? root.eventCategories.join(", ") : qsTr("None")); chevron: true
                accessible: qsTr("Categories") + (root.eventCategories.length ? ", " + root.eventCategories.join(", ") : "")
                onClicked: pageCategoryMenu.open()
                MenuPopup {
                    id: pageCategoryMenu
                    y: pageCategoryBtn.height
                    items: (root.categories || []).map(c => ({ label: c.name, tag: root.categoryTag(c.color), checked: root.eventCategories.indexOf(c.name) >= 0, persist: true }))
                    onPicked: i => {
                        const c = (root.categories || [])[i]
                        if (!c) return
                        const l = root.eventCategories.slice(), k = l.indexOf(c.name)
                        if (k >= 0) l.splice(k, 1); else l.push(c.name)
                        root.eventCategories = l
                        root.barCommand("cat:" + c.name)
                    }
                }
            }
            // A new event's Reminder ▾, Categories ▾ and Private ▾ (Teams'
            // New event, Outlook's form: the alarm, tag and lock icons with
            // a chevron after Busy ▾, 2026-12-09); sent with the event.
            BarButton2 {
                id: newReminderBtn
                visible: root.mode === "new" && !root.channel && !root.channelForm
                icon: "clock-alarm-20"; label: ""; chevron: true
                accessible: qsTr("Reminder, %1 selected").arg(root.reminderLabel(root.reminder))
                onClicked: newReminderMenu.open()
                MenuPopup {
                    id: newReminderMenu
                    y: newReminderBtn.height
                    items: root.reminderChoices.map(m => ({ label: root.reminderLabel(m), checked: root.reminder === m }))
                    onPicked: i => { root.reminder = root.reminderChoices[i]; root.markDirty() }
                }
            }
            BarButton2 {
                id: categoryBtn
                visible: root.mode === "new" && (!root.channel || root.channelForm)
                icon: root.channelForm ? "" : "tag-20"; chevron: true
                label: root.channelForm ? qsTr("Category: %1").arg(root.eventCategories.length ? root.eventCategories.join(", ") : qsTr("None")) : ""
                accessible: qsTr("Categories") + (root.eventCategories.length ? ", " + root.eventCategories.join(", ") : "")
                onClicked: categoryMenu.open()
                MenuPopup {
                    id: categoryMenu
                    y: categoryBtn.height
                    items: (root.categories || []).map(c => ({ label: c.name, tag: root.categoryTag(c.color), checked: root.eventCategories.indexOf(c.name) >= 0, persist: true }))
                    onPicked: i => {
                        const c = (root.categories || [])[i]
                        if (!c) return
                        const l = root.eventCategories.slice(), k = l.indexOf(c.name)
                        if (k >= 0) l.splice(k, 1); else l.push(c.name)
                        root.eventCategories = l; root.markDirty()
                    }
                }
            }
            BarButton2 {
                id: newPrivateBtn
                visible: root.mode === "new" && !root.channel && !root.channelForm
                icon: root.sensitivity === "private" ? "lock-closed-20" : "lock-open-20"; label: ""; chevron: true
                accessible: root.sensitivity === "private" ? qsTr("Private") : qsTr("Not private")
                onClicked: newPrivateMenu.open()
                MenuPopup {
                    id: newPrivateMenu
                    y: newPrivateBtn.height
                    items: [{ label: qsTr("Private"), checked: root.sensitivity === "private" }, { label: qsTr("Not private"), checked: root.sensitivity !== "private" }]
                    onPicked: i => { root.sensitivity = i === 0 ? "private" : "normal"; root.markDirty() }
                }
            }
            BarButton2 { visible: !root.readOnly; icon: "more-horizontal-20"; label: ""; accessible: qsTr("Meeting options"); onClicked: { root.paneOpen = true } }
        }
        // (An invitation's page beside Activity: Teams' 1 px rgba(37, 36,
        // 35, 0.14) in every theme, cal41.)
        Rectangle { visible: !root.outlookPage; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.inviteLayout ? Qt.rgba(37 / 255, 36 / 255, 35 / 255, 0.14) : root.th.dividerSoft }
    }
    // Copilot's 44 px round button right of the command bar (white, the
    // depth-16 shadow, its 24 px logo).
    FluentSurface {
        id: obCopilot
        visible: root.outlookPage && root.copilot
        x: root.width - 60; y: header.height + 6; width: 44; height: 44
        depth: 4; radius: 22; color: obCopilotHover.hovered ? theme.rowHover : theme.surface
        Image { anchors.centerIn: parent; width: 24; height: 24; sourceSize: Qt.size(48, 48); source: "../assets/icons/copilot-color-48.svg" }
        HoverHandler { id: obCopilotHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.copilotPrompt("") }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Chat with Copilot")
    }
    /// Outlook keeps the show-as, reminder and category menus greyed when
    /// editing this and the following events.
    readonly property bool personalEditable: !(seriesScoped && scope === "following")
    property bool poppedOut: false
    readonly property var reminderChoices: [-1, 0, 5, 15, 30, 60, 120, 720, 1440, 10080]
    function reminderLabel(m) {
        const l = { "-1": qsTr("Don't remind me"), "0": qsTr("At time of event"), "5": qsTr("5 minutes before"), "15": qsTr("15 minutes before"),
            "30": qsTr("30 minutes before"), "60": qsTr("1 hour before"), "120": qsTr("2 hours before"), "720": qsTr("12 hours before"),
            "1440": qsTr("1 day before"), "10080": qsTr("1 week before") }[String(m)]
        return l || qsTr("%1 minutes before").arg(m)
    }
    /// Series on a one-off event: weekly on its weekday, until the last
    /// such weekday within six months (Outlook's default).
    function defaultSeries() {
        const d = SeriesStart.defaultSeries(startAt)
        return makeRecurrence(d.unit, 1, d.days, d.start, d.end)
    }
    MenuPopup {
        id: seriesMenu
        property string response: ""
        // (What the RSVP popover chose: Notify organizer and its email.
        // Back to sending, with no note, once it closes.)
        property bool send: true
        property string note: ""
        items: [{ label: qsTr("This event") }, { label: qsTr("All events in the series") }]
        onPicked: i => root.respond(seriesMenu.response, seriesMenu.send, seriesMenu.note, i === 1)
        // (After the pick: the menu closes, then reports it.)
        onClosed: Qt.callLater(function () { seriesMenu.send = true; seriesMenu.note = "" })
    }

    // ── the fields ──────────────────────────────────────────────────
    Flickable {
        id: scroller
        visible: root.tab === "Details"
        anchors { top: bar.bottom; bottom: parent.bottom; left: parent.left; topMargin: root.outlookPage ? 10 : 0; leftMargin: root.outlookPage ? 16 : 0 }
        width: root.outlookPage ? (optionsPane.visible && root.paneOpen && root.width >= 1000 ? optionsPane.x - 32 : root.width - 32) : optionsPane.visible && root.paneOpen ? optionsPane.x : parent.width
        contentHeight: root.outlookPage ? ofields.height + 16 : root.inviteLayout ? inviteFields.y + inviteFields.height + 40 : fields.height + 60
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // (Outlook's fields: the icons 18 into the card, the inputs from
        // 52 to 22 before its edge.)
        readonly property real fieldW: root.outlookPage ? width - 74 : Math.max(320, Math.min(1037, width - 74 - 32))
        // Outlook's white cards behind the fields: from the title on.

        // An invitation's page beside Activity (Teams 26334, cal34, cal40
        // and cal41; TASK-0913): 16 under the command bar (17 under its
        // 1 px line) the time (or its time-change banner), the place, Hide
        // meeting info, then the description; no fields. (High contrast's
        // page sits 1 px further right and down.)
        Column {
            id: inviteFields
            visible: root.inviteLayout
            x: root.th.highContrast ? 1 : 0; y: root.th.highContrast ? 17 : 16
            width: parent.width
            Item {
                id: timeRow
                width: parent.width; height: root.timeChanged ? timeBanner.height : timePlain.height + 4
                // Teams' time-change banner (26334, cal34): #FFFEF5 /
                // #4C4400 / black, a 1 px #FDE300 / #FDEA3D / white edge,
                // radius 3, from 32 in (the row's icon inside it, 16 px,
                // 11 in); the new time 14/500 45 in, the old one struck
                // through 20 after it on the same line, wrapping where it
                // must, both #817400 / #FEEE66 / white; 6 above, 6 below,
                // 20 a line.
                Rectangle {
                    id: timeBanner
                    visible: root.timeChanged
                    x: 32; width: Math.min(647.5, parent.width - 32 - 16); height: bannerText.lineCount * 20 + 12
                    radius: 3; color: root.th.pick("#FFFEF5", "#4C4400", "#000000")
                    border.width: 1; border.color: root.th.pick("#FDE300", "#FDEA3D", "#FFFFFF")
                    readonly property color ink: root.th.pick("#817400", "#FEEE66", "#FFFFFF")
                    FluentIcon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "calendar-ltr-16"; size: 16; color: timeBanner.ink }
                    TextMetrics { id: bannerGap; font: bannerText.font; text: "\u00a0" }
                    Text {
                        id: bannerText
                        x: 45; y: 6; width: timeBanner.width - 45 - 38
                        wrapMode: Text.Wrap; textFormat: Text.StyledText
                        text: root.timeChanged ? root.th.esc(root.bannerNew())
                                                 + "&nbsp;".repeat(Math.max(1, Math.round(20 / Math.max(1, bannerGap.advanceWidth))))
                                                 + "<s>" + root.th.esc(root.bannerOld()) + "</s>" : ""
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Medium; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: timeBanner.ink
                        Accessible.name: root.timeChanged ? qsTr("%1, previously %2").arg(root.bannerNew()).arg(root.bannerOld()) : ""
                    }
                }
                // (Unchanged: the row without its box, 3 down: a 16 px
                // calendar 42 in, or while the meeting info is hidden Teams'
                // 20 px info glyph 40 in; the time 14/500 #616161 / #ADADAD /
                // white 73 in.)
                FluentIcon { id: timeIcon; visible: !root.timeChanged; x: root.meetingInfoShown ? 42 : 40; y: root.meetingInfoShown ? 5 : 3
                             name: root.meetingInfoShown ? "calendar-ltr-16" : "info-20"; size: root.meetingInfoShown ? 16 : 20; color: root.th.textSecondary }
                Text {
                    id: timePlain
                    visible: !root.timeChanged
                    x: 73; y: 3; width: Math.min(647.5, parent.width - 32 - 16) - 41
                    wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: root.bannerNew()
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Medium; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary
                }
            }
            // The place, 17 under the time and folded away by Hide meeting
            // info: the 20 px pin 40 in (cal41: 14 x 16), its name 14/500
            // #616161 / #ADADAD / white 73 in. (The page's places: the
            // location and any booked room it doesn't name, placesOf().)
            Item {
                id: placeRow
                visible: !!root.location && root.meetingInfoShown
                width: parent.width; height: visible ? 41 : 0
                FluentIcon { x: 40; y: 20; name: "location-20"; size: 20; color: root.th.textSecondary }
                Text {
                    x: 73; y: 20; height: 20; width: Math.min(647.5, parent.width - 32 - 16) - 41; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                    textFormat: Text.PlainText; text: root.location
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Medium; color: root.th.textSecondary
                }
            }
            // Hide meeting info, 22 under the row above, 64 in (Show meeting
            // info, folded, 32 in): 32 tall, a 1 px #D1D1D1 / #5C5C5C edge
            // (2 px white in High contrast), radius 4; its label 14/600
            // #5B5FC7 / #9399F5 / #00EBFF 15 in, a chevron after it, 11 to
            // the edge (High contrast: 22 in, 18 to the edge).
            Item {
                id: toggleRow
                visible: !!root.location
                width: parent.width; height: visible ? 54 : 0
                Rectangle {
                    id: infoToggle
                    x: root.meetingInfoShown ? 64 : 32; y: 22; height: 32; width: infoLabel.x + infoLabel.implicitWidth + 4 + 20 + (root.th.highContrast ? 18 : 11); radius: 4
                    color: infoHover.hovered ? root.th.rowHover : "transparent"
                    border.width: root.th.highContrast ? 2 : 1; border.color: root.th.pick("#D1D1D1", "#5C5C5C", "#FFFFFF")
                    readonly property color ink: root.th.pick("#5B5FC7", "#9399F5", "#00EBFF")
                    function toggle() { root.meetingInfoShown = !root.meetingInfoShown }
                    Text { id: infoLabel; x: root.th.highContrast ? 22 : 15; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText
                           text: root.meetingInfoShown ? qsTr("Hide meeting info") : qsTr("Show meeting info")
                           font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: infoToggle.ink }
                    // (The chevron 9 x 5, 11 after the label, centred on it: cal42.)
                    FluentIcon { x: infoLabel.x + infoLabel.implicitWidth + 8; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: 1
                                 name: root.meetingInfoShown ? "chevron-up-16" : "chevron-down-16"; size: 14; color: infoToggle.ink }
                    HoverHandler { id: infoHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: infoToggle.toggle() }
                    activeFocusOnTab: true
                    Keys.onSpacePressed: infoToggle.toggle()
                    Keys.onReturnPressed: infoToggle.toggle()
                    Keys.onEnterPressed: infoToggle.toggle()
                    Accessible.role: Accessible.Button
                    Accessible.name: infoLabel.text
                    Accessible.onPressAction: infoToggle.toggle()
                }
            }
            // The description: Teams' indented bullet list glyph (cal42; drawn
            // for OST, assets/NOTICE.md), 20 px in a 32 px box 32 in, 15 under
            // the button; the body 84 in, 595.5 wide (to the banner's
            // right edge), 14.67/500 #616161 / #ADADAD / white.
            Item {
                width: parent.width; height: Math.max(32, inviteBody.height + 5) + 15
                FluentIcon { x: 38; y: 21; name: "text-bullet-list-indent-20"; size: 20; color: root.th.textSecondary }
                Item { id: inviteBody; x: 84; y: 20; width: Math.min(647.5, parent.width - 32 - 16) - 52; height: editor.contentHeight }
            }
            // Add an agenda (Teams 26334, cal41; TASK-0936), a Teams meeting's:
            // 31 under the description's text a button 44 tall from 74 in to
            // the banner's right edge, radius 4, #F5F5F5 / #3D3D3D / #1AEBFF
            // (High contrast with a 1 px white edge), its label 14/400
            // #242424 / white / white 13 in; Fluent's notepad (#424242 /
            // #D6D6D6 / white) in a 32 px box 32 in, 3 down. Once the meeting
            // has started it says Add meeting notes. Anyone invited may press
            // it while the meeting has no notes (Teams'
            // fluid-calendar-meeting-notes: enableParticipantAddNotesFromCalendar):
            // it makes the meeting's Loop notes and shows them here.
            Item {
                id: agendaRow
                visible: root.notesPossible && invNotes.phase !== "creating" && invNotes.phase !== "ready"
                width: parent.width; height: visible ? 75 + (notesNote.visible ? notesNote.height + 8 : 0) : 0
                FluentIcon { x: 38; y: 40; name: "notepad-20"; size: 20; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                Rectangle {
                    id: agendaButton
                    readonly property string label: root.startAt.getTime() <= Date.now() ? qsTr("Add meeting notes", "calendar:kakrraw3h") : qsTr("Add an agenda")
                    readonly property bool busy: invNotes.phase === "reserving" || invNotes.phase === "waiting"
                    x: 74; y: 31; width: Math.min(647.5, parent.width - 32 - 16) - 42; height: 44; radius: 4
                    color: root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF")
                    border.width: root.th.highContrast ? 1 : 0; border.color: "#FFFFFF"
                    Text {
                        x: 13; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText
                        // (While they're being made: Teams' own words.)
                        text: agendaButton.busy ? qsTr("We're still adding an agenda and notes to the invite...", "calendar:kj03cs5o") : agendaButton.label
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#242424", "#FFFFFF", "#FFFFFF")
                    }
                    HoverHandler { cursorShape: agendaButton.busy ? Qt.ArrowCursor : Qt.PointingHandCursor }
                    TapHandler { onTapped: invNotes.add() }
                    activeFocusOnTab: true
                    Keys.onSpacePressed: invNotes.add()
                    Keys.onReturnPressed: invNotes.add()
                    Keys.onEnterPressed: invNotes.add()
                    Accessible.role: Accessible.Button
                    Accessible.name: label
                    Accessible.onPressAction: invNotes.add()
                }
                Text {
                    id: notesNote
                    visible: invNotes.phase === "error"
                    x: 74; y: 31 + 44 + 8; width: agendaButton.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: qsTr("We couldn't add an agenda and notes.", "calendar:kbvjrlp4m")
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary
                }
            }
            // The meeting's notes once made (or made already), as Teams 26334
            // shows them (cal44): a Loop component card in the button's place
            // (74 in, to the banner's edge, 3 higher, 533 tall: the page's
            // name and Shared locations, Copy component, See who has access
            // over its 481 px frame), the notepad where it was.
            Item {
                id: notesRow
                visible: invNotes.phase === "creating" || invNotes.phase === "ready"
                width: parent.width; height: visible ? 28 + notesCard.height + (commitNote.visible ? commitNote.height + 8 : 0) : 0
                FluentIcon { x: 38; y: 40; name: "notepad-20"; size: 20; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                LoopCard {
                    id: notesCard
                    x: 74; y: 28; width: Math.min(647.5, parent.width - 32 - 16) - 42
                    mode: "notes"
                    // (Kept while the Details tab is away: the page made here
                    // isn't made again when it's back, Codex on #843.)
                    live: invNotes.phase === "creating" || invNotes.phase === "ready"
                    loopKey: invNotes.gen + ":" + (invNotes.create ? "made" : invNotes.url)
                    notesCreate: invNotes.create
                    componentUrl: invNotes.url
                    name: invNotes.title || root.event.subject || ""
                    onCreated: info => invNotes.created((info || {}).componentUrl || "", info)
                    onPageFailed: m => invNotes.pageFailed(m)
                }
                // The page made but not yet given to the meeting: Teams' error
                // words and Try again (the same page's commit asked again).
                Row {
                    id: commitNote
                    visible: invNotes.commitFailed
                    x: 74; y: 28 + notesCard.height + 8; spacing: 8
                    Text { textFormat: Text.PlainText; text: qsTr("We couldn't add an agenda and notes.", "calendar:kbvjrlp4m"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                    Text {
                        id: commitRetry
                        textFormat: Text.PlainText; text: qsTr("Try again"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.brandLink
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: invNotes.retryCommit() }
                        activeFocusOnTab: true
                        Keys.onSpacePressed: invNotes.retryCommit()
                        Keys.onReturnPressed: invNotes.retryCommit()
                        Accessible.role: Accessible.Button; Accessible.name: text; Accessible.onPressAction: invNotes.retryCommit()
                    }
                }
            }
        }

        Column {
            id: fields
            visible: !root.outlookPage && !root.inviteLayout
            y: 22
            width: parent.width
            spacing: 14

            // A virtual appointment's notice bar (Teams: 1 px #D1D1D1
            // border, radius 4, info glyph, 12/18 text, Learn more,
            // dismiss).
            Item {
                visible: root.virtualAppointment && !root.noticeClosed
                x: 32; width: scroller.fieldW + 42; height: visible ? noticeText.implicitHeight + 10 : 0
                Rectangle {
                    anchors.fill: parent; radius: 4; color: "transparent"; border.width: 1; border.color: theme.divider
                    FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "info-20"; size: 20; color: theme.text }
                    Text {
                        id: noticeText
                        x: 46; y: 5; width: parent.width - 46 - 44; wrapMode: Text.Wrap; textFormat: Text.StyledText
                        text: qsTr("External guests will receive a tailored invitation for this scheduled online meeting. They will join from a mobile or web browser and experience a virtual lobby before the appointment begins.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2209737\">" + qsTr("Learn more") + "</a>"
                        linkColor: theme.brand; onLinkActivated: l => backend.openExternal(l)
                        font.family: theme.font; font.pixelSize: 12; lineHeight: 18; lineHeightMode: Text.FixedHeight; color: theme.text
                    }
                    Rectangle {
                        anchors.right: parent.right; anchors.rightMargin: 0; anchors.verticalCenter: parent.verticalCenter
                        width: 32; height: 30; radius: 4; color: noticeX.hovered ? theme.hover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.text }
                        HoverHandler { id: noticeX; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.noticeClosed = true }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("Dismiss notice bar")
                    }
                }
            }

            // A free personal account's limits (Teams for personal use's
            // New meeting form, measured on teams.live.com 2026-11-28):
            // "With your current Teams plan, you get up to 60 minutes per
            // meeting with up to 100 participants. Learn more".
            Item {
                visible: backend.personalAccount
                x: 32; width: scroller.fieldW + 42; height: visible ? 36 : 0
                Rectangle {
                    height: 36; width: parent.width
                    radius: 4; color: theme.inputFilled
                    FluentIcon { x: 13; anchors.verticalCenter: parent.verticalCenter; name: "info-20"; size: 20; color: theme.textSecondary }
                    Row {
                        x: 41; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                        Text {
                            textFormat: Text.PlainText
                            text: qsTr("With your current Teams plan, you get up to %1 minutes per meeting with up to %2 participants.").arg(backend.meetingMinutesLimit).arg(backend.meetingPeopleLimit)
                            font.family: theme.font; font.pixelSize: 14; color: theme.text
                        }
                        LinkButton { label: qsTr("Learn more"); onClicked: backend.openExternal("https://support.microsoft.com/office/do-i-need-a-subscription-to-use-teams-472099be-81c0-46a0-ae29-59ab4536dd05") }
                    }
                }
            }

            // Your series: which events the page edits (Outlook's info bar
            // on Teams' event page, measured on winpc 2026-11-23: 36 tall,
            // the info glyph 13 in, 14 px #616161 text 41 in).
            Item {
                visible: root.seriesScoped
                x: root.outlookPage ? 0 : 32; width: root.outlookPage ? scroller.width : scroller.fieldW + 42; height: visible ? (root.outlookPage ? 36 + 8 : 36) : 0
                Rectangle {
                    height: 36; width: parent.width
                    radius: 4; color: theme.inputFilled; border.width: root.outlookPage ? 0.67 : 0; border.color: theme.stroke
                    FluentIcon { x: 13; anchors.verticalCenter: parent.verticalCenter; name: "info-20"; size: 20; color: theme.textSecondary }
                    Row {
                        x: 41; anchors.verticalCenter: parent.verticalCenter; spacing: 12
                        Text {
                            text: root.scope === "following" ? qsTr("You're editing this and all following events in the series.")
                                : root.scope === "series" ? qsTr("You're editing the series.") : qsTr("You're editing one event in the series.")
                            font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                        }
                        LinkButton { visible: root.scope === "occurrence" && !root.outlookPage; label: qsTr("Edit series"); onClicked: root.setScope("series") }
                        // (A channel meeting's series edits as a whole or one event, as Teams'
                        // team events do: no "this and all following".)
                        LinkButton { visible: root.scope === "occurrence" && !root.outlookPage && !root.channel; label: qsTr("Edit this and all following events"); onClicked: root.setScope("following") }
                        // (Outlook: 23 tall outlined buttons, 12 px, 11 apart.)
                        Row {
                            visible: root.scope === "occurrence" && root.outlookPage
                            anchors.verticalCenter: parent.verticalCenter; spacing: 11
                            InfoBarButton { label: qsTr("Edit series"); onClicked: root.setScope("series") }
                            InfoBarButton { label: qsTr("Edit this and all following events"); onClicked: root.setScope("following") }
                        }
                    }
                }
            }

            // A new event's calendar (with two or more ticked): its colour's
            // dot and "Calendar (you@…) ▾" (298 wide, 40 tall, 14 #242424),
            // as Outlook's form.
            Item {
                id: calendarRow
                readonly property var picked: root.targetCalendars.find(c => c.id === root.targetCalendar) || root.targetCalendars[0] || null
                visible: root.mode === "new" && !root.channel && root.targetCalendars.length > 1
                x: root.outlookPage ? 0 : 32; width: 400; height: visible ? 40 : 0
                Rectangle { x: 14; anchors.verticalCenter: parent.verticalCenter; width: 12; height: 12; radius: 6; color: calendarRow.picked && calendarRow.picked.color ? calendarRow.picked.color : theme.brand }
                Rectangle {
                    id: calPick
                    x: 52; width: 298; height: 40; color: cpH.hovered ? theme.rowHover : "transparent"; radius: 4
                    Text {
                        x: 12; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 40; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: calendarRow.picked ? qsTr("%1 (%2)").arg(calendarRow.picked.name).arg(root.mailbox) : ""
                        font.family: theme.font; font.pixelSize: 14; color: theme.text
                    }
                    FluentIcon { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.textStrong }
                    HoverHandler { id: cpH; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: calPickMenu.open() }
                    Accessible.role: Accessible.ComboBox
                    Accessible.name: calendarRow.picked ? qsTr("%1 (%2)").arg(calendarRow.picked.name).arg(root.mailbox) : ""
                    MenuPopup {
                        id: calPickMenu
                        y: parent.height + 2
                        items: root.targetCalendars.map(c => ({ label: qsTr("%1 (%2)").arg(c.name).arg(root.mailbox), checked: c.id === (calendarRow.picked ? calendarRow.picked.id : "") }))
                        onPicked: i => { root.targetCalendar = root.targetCalendars[i].id; root.markDirty() }
                    }
                }
            }

            // Title
            FieldRow {
                id: titleRow
                icon: "edit-20"; height: root.outlookPage ? 40 : 34
                FieldBox {
                    id: titleBox
                    width: scroller.fieldW; height: 34
                    focused: titleInput.activeFocus
                    TextInput {
                        id: titleInput
                        // (Outlook's form: in its title row, 16 px.)
                        parent: root.outlookEdit ? oTitleSlot : titleBox
                        x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                        readOnly: root.readOnly
                        font.family: theme.font; font.pixelSize: root.outlookEdit ? 16 : 14; color: theme.text
                        clip: true; selectByMouse: true
                        onTextEdited: root.markDirty()
                        Accessible.name: qsTr("Add title")
                        Text { visible: !titleInput.text; text: qsTr("Add title"); color: theme.textSecondary; font: titleInput.font }
                    }
                }
            }

            // A virtual appointment's external guests: "External guest name *"
            // and "Email *" (316 x 31 each, 9 apart) per guest, then "+ Add
            // additional external guest".
            Column {
                visible: root.virtualAppointment
                width: parent.width; spacing: 8
                Repeater {
                    model: root.virtualAppointment ? root.guests.length : 0
                    FieldRow {
                        id: guestRow
                        required property int index
                        icon: index === 0 ? "clipboard-20" : ""; height: 31
                        Repeater {
                            model: [["name", qsTr("External guest name") + " *"], ["email", qsTr("Email", "calendar:k35rkn32l") + " *"]]
                            FieldBox {
                                id: guestBox
                                required property var modelData
                                required property int index
                                x: index * ((scroller.fieldW - 9.3) / 2 + 9.3); width: (scroller.fieldW - 9.3) / 2; height: 31
                                focused: guestInput.activeFocus
                                TextInput {
                                    id: guestInput
                                    x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                                    font.family: theme.font; font.pixelSize: 14; color: theme.text; clip: true; selectByMouse: true
                                    text: (root.guests[guestRow.index] || {})[guestBox.modelData[0]] || ""
                                    onTextEdited: {
                                        const g = root.guests.slice()
                                        g[guestRow.index] = Object.assign({}, g[guestRow.index], { [guestBox.modelData[0]]: text })
                                        root.guests = g; root.markDirty()
                                    }
                                    Accessible.name: guestBox.modelData[1]
                                    Text { visible: !guestInput.text; textFormat: Text.PlainText; text: guestBox.modelData[1]; color: theme.textSecondary; font: guestInput.font }
                                }
                            }
                        }
                    }
                }
                FieldRow {
                    height: 31
                    Rectangle {
                        x: 3; width: addGuestRow.implicitWidth + 24; height: 31; radius: 4
                        color: addGuestHover.hovered ? theme.hover : "transparent"
                        Row {
                            id: addGuestRow
                            x: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "add-20"; size: 18; color: theme.text }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add additional external guest"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                        }
                        HoverHandler { id: addGuestHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.guests = root.guests.concat([{ name: "", email: "" }]) }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("Add additional external guest")
                    }
                }
            }

            // Attendees (and the organizer line on an invitation)
            // (Teams' form, measured on winpc 2026-11-29: the required and
            // the optional people each in a 50 tall box, 4 apart; a person
            // a 34 tall white pill (radius 15) in a 44 cell, 8 in and 5
            // down; the optional box starts with "Optional:" (14/500
            // #616161, 11 in) and has no hint of its own. A channel meeting
            // read from its team's calendar has no attendee field at all:
            // Tracking lists the people.)
            Column {
                id: attendeeField
                visible: !(root.readOnly && root.teamCalendarEvent)
                width: parent.width
                spacing: 4
                FieldRow {
                    icon: "person-add-20"; height: Math.max(50, reqFlow.height + 6)
                    FieldBox {
                        width: scroller.fieldW; height: parent.height
                        focused: peopleInput.activeFocus
                        Flow {
                            id: reqFlow
                            x: 0; y: 2; width: parent.width - (root.readOnly ? 8 : 92)
                            Repeater {
                                model: root.required
                                FieldPersonChip {
                                    required property var modelData
                                    required property int index
                                    name: modelData.name; mail: modelData.address
                                    status: root.availabilityText(root.chipAvailability(modelData))
                                    statusColor: root.availabilityColor(root.chipAvailability(modelData))
                                    removable: !root.readOnly && !root.attendeesLocked
                                    onRemove: root.required = root.required.filter((_, j) => j !== index)
                                }
                            }
                            TextInput {
                                id: peopleInput
                                visible: !root.readOnly && !root.attendeesLocked
                                width: Math.max(160, reqFlow.width - reqFlow.rowEnd); height: 44
                                verticalAlignment: TextInput.AlignVCenter
                                leftPadding: 12
                                font.family: theme.font; font.pixelSize: 14; color: theme.text
                                clip: true; selectByMouse: true
                                onTextEdited: { if (text.trim().length >= 2) root.searchPeople(text.trim()); suggest.target = peopleInput; suggest.optionalField = false }
                                Keys.onReturnPressed: suggest.pickFirst(peopleInput, false)
                                Keys.onEnterPressed: suggest.pickFirst(peopleInput, false)
                                Keys.onPressed: e => { if (e.key === Qt.Key_Backspace && !text && root.required.length) { root.required = root.required.slice(0, -1); e.accepted = true } }
                                Accessible.name: qsTr("Add required attendees")
                                Text { visible: !peopleInput.text && root.required.length === 0; anchors.verticalCenter: parent.verticalCenter; x: 12; text: root.virtualAppointment ? qsTr("Add attendees within my organization") : qsTr("Add required attendees"); color: theme.textSecondary; font: peopleInput.font }
                            }
                            Text {
                                visible: root.readOnly
                                leftPadding: 12
                                height: 44; verticalAlignment: Text.AlignVCenter
                                textFormat: Text.PlainText
                                text: [root.organizerName].concat(root.required.map(p => p.name)).filter(n => n).join("; ")
                                font.family: theme.font; font.pixelSize: 14; color: theme.text
                            }
                            // Where the last row of chips ends (the input
                            // fills the rest of it).
                            property real rowEnd: 0
                            onPositioningComplete: rowEnd = root.rowEndIn(reqFlow, peopleInput)
                        }
                        LinkButton {
                            // (no optional attendees in Teams for personal use's form)
                            visible: !root.readOnly && !root.showOptional && !root.attendeesLocked && !backend.personalAccount
                            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                            label: "+ " + qsTr("Optional", "calendar:k3udpyy3u")
                            onClicked: { root.showOptional = true; optionalInput.forceActiveFocus() }
                        }
                    }
                }
                FieldRow {
                    visible: root.showOptional
                    icon: ""; height: Math.max(50, optFlow.height + 6)
                    FieldBox {
                        width: scroller.fieldW; height: parent.height
                        focused: optionalInput.activeFocus
                        Flow {
                            id: optFlow
                            x: 0; y: 2; width: parent.width - 8
                            property real rowEnd: 0
                            onPositioningComplete: rowEnd = root.rowEndIn(optFlow, optionalInput)
                            Item {
                                width: optLabel.implicitWidth + 14; height: 44
                                Text { id: optLabel; x: 11; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Optional:"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.Medium; color: theme.textSecondary }
                            }
                            Repeater {
                                model: root.optional
                                FieldPersonChip {
                                    required property var modelData
                                    required property int index
                                    name: modelData.name; mail: modelData.address
                                    status: root.availabilityText(root.chipAvailability(modelData))
                                    statusColor: root.availabilityColor(root.chipAvailability(modelData))
                                    removable: !root.readOnly && !root.attendeesLocked
                                    onRemove: root.optional = root.optional.filter((_, j) => j !== index)
                                }
                            }
                            TextInput {
                                id: optionalInput
                                visible: !root.readOnly && !root.attendeesLocked
                                width: Math.max(160, optFlow.width - optFlow.rowEnd); height: 44
                                verticalAlignment: TextInput.AlignVCenter
                                leftPadding: 12
                                font.family: theme.font; font.pixelSize: 14; color: theme.text
                                clip: true; selectByMouse: true
                                onTextEdited: { if (text.trim().length >= 2) root.searchPeople(text.trim()); suggest.target = optionalInput; suggest.optionalField = true }
                                Keys.onReturnPressed: suggest.pickFirst(optionalInput, true)
                                Keys.onEnterPressed: suggest.pickFirst(optionalInput, true)
                                Keys.onPressed: e => { if (e.key === Qt.Key_Backspace && !text && root.optional.length) { root.optional = root.optional.slice(0, -1); e.accepted = true } }
                                Accessible.name: qsTr("Add optional attendees")
                            }
                        }
                    }
                }
                // This and all following events: the attendees change only
                // in the series (Outlook's form: 14 px #616161, "Open series").
                FieldRow {
                    visible: root.attendeesLocked
                    icon: ""; height: 20
                    Row {
                        x: 8; spacing: 4
                        Text { text: qsTr("You can only change attendees by editing the series."); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                        LinkButton { label: qsTr("Open series"); onClicked: root.setScope("series") }
                    }
                }
                // Facilitator (not with a channel, not on an invitation;
                // Teams for personal use has none)
                FieldRow {
                    // (Copilot's: Teams 26334 shows it only with Copilot.)
                    visible: !root.channel && !root.readOnly && !root.existing && !root.virtualAppointment && !backend.personalAccount && root.copilot
                    icon: ""; height: 38
                    Rectangle {
                        width: scroller.fieldW; height: 38; radius: 4
                        color: theme.surface; border.color: theme.stroke
                        Rectangle { x: 11; anchors.verticalCenter: parent.verticalCenter; width: 20; height: 20; radius: 4; color: theme.hc("#8764B8", "#FFFFFF")
                            FluentIcon { anchors.centerIn: parent; name: "sparkle-20-filled"; size: 14; color: "white" } }
                        Text { x: 41; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Facilitator"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.Medium; color: theme.text }
                        SwitchBox { anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter; on: root.facilitator; accessible: qsTr("Facilitator"); onToggled: { root.facilitator = !root.facilitator; root.markDirty() } }
                    }
                }
            }

            // Dates and times
            Column {
                width: parent.width
                spacing: 6
                // (A narrow window wraps the row: the duration and All day go
                // on a second line instead of past the form's edge, 800 px.)
                FieldRow {
                    icon: "clock-20"; height: root.readOnly ? 32 : timeFlow.height
                    Text {
                        visible: root.readOnly
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: root.allDay ? theme.fmtDate(root.startAt, "ddd M/d/yyyy") + "  " + qsTr("All day")
                            : theme.fmtDate(root.startAt, "ddd M/d/yyyy") + " " + root.fmtTime(root.startAt) + " - " + root.fmtTime(root.endAt)
                        font.family: theme.font; font.pixelSize: 14; color: theme.text
                    }
                    Flow {
                        id: timeFlow
                        visible: !root.readOnly
                        width: parent.width
                        spacing: 10
                        DatePickerField {
                            id: startDate
                            width: 134; height: 32
                            filled: true; format: "M/d/yyyy"
                            date: root.startAt
                            onPicked: d => { const n = new Date(root.startAt); n.setFullYear(d.getFullYear(), d.getMonth(), d.getDate()); root.setStart(n) }
                            Accessible.name: qsTr("Start date")
                        }
                        TimeBox {
                            id: startTime
                            visible: !root.allDay
                            value: root.startAt
                            accessible: qsTr("Start time")
                            onOpenList: timeList.show(startTime, false)
                            onTyped: t => { const d = root.parseTime(t, root.startAt); if (d) root.setStart(d) }
                        }
                        Item {
                            width: 20; height: 32
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "arrow-right-20"; size: 20; color: theme.textSecondary }
                        }
                        DatePickerField {
                            id: endDate
                            width: 134; height: 32
                            filled: true; format: "M/d/yyyy"
                            date: root.endAt
                            minDate: root.startAt
                            onPicked: d => { const n = new Date(root.endAt); n.setFullYear(d.getFullYear(), d.getMonth(), d.getDate()); root.setEnd(n) }
                            Accessible.name: qsTr("End date")
                        }
                        TimeBox {
                            id: endTime
                            visible: !root.allDay
                            value: root.endAt
                            accessible: qsTr("End time")
                            onOpenList: timeList.show(endTime, true)
                            onTyped: t => { const d = root.parseTime(t, root.endAt); if (d) root.setEnd(d) }
                        }
                        Text {
                            visible: !root.allDay
                            height: 32; verticalAlignment: Text.AlignVCenter
                            textFormat: Text.PlainText
                            text: root.durLabel(root.durationMin)
                            font.family: theme.font; font.pixelSize: 14; font.weight: Font.Medium; color: theme.textSecondary
                            Accessible.name: qsTr("Meeting duration %1").arg(root.durSpoken(root.durationMin))
                        }
                        Row {
                            height: 32
                            spacing: 8
                            SwitchBox { anchors.verticalCenter: parent.verticalCenter; on: root.allDay; outline: true; accessible: qsTr("All day"); onToggled: { root.allDay = !root.allDay; root.markDirty() } }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("All day"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.Medium; color: theme.textSecondary }
                        }
                    }
                }
                // Suggested times (with attendees).
                Row {
                    visible: !root.readOnly && !root.allDay && root.required.length + root.optional.length > 0
                    x: 74; spacing: 8
                    Text { text: qsTr("Suggested:"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                    Repeater {
                        model: [0, -30, 30]
                        Text {
                            id: sugg
                            required property int modelData
                            readonly property date s: new Date(root.startAt.getTime() + modelData * 60000)
                            readonly property date e: new Date(s.getTime() + Math.max(30, root.durationMin) * 60000)
                            textFormat: Text.PlainText
                            text: root.fmtTime(s) + "-" + root.fmtTime(e)
                            font.family: theme.font; font.pixelSize: 12; color: theme.brandLink
                            font.underline: suggHover.hovered
                            HoverHandler { id: suggHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { root.startAt = sugg.s; root.endAt = sugg.e; root.markDirty() } }
                            Accessible.role: Accessible.Button
                            Accessible.name: text
                        }
                    }
                }
            }

            // Repeat
            FieldRow {
                icon: "arrow-sync-20"; height: 32
                visible: !root.readOnly || !!root.recurrence
                Rectangle {
                    id: repeatBox
                    width: repeatLabel.implicitWidth + 50; height: 32; radius: 4
                    color: !root.repeatEditable ? "transparent" : repeatHover.hovered ? theme.pick("#EBEBEB", "#1F1F1F", "#000000") : theme.inputFilled
                    border.color: repeatMenu.opened ? theme.brand : "transparent"
                    Text {
                        id: repeatLabel
                        x: 12; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: root.summary(root.recurrence)
                        font.family: theme.font; font.pixelSize: 14; color: theme.onFill(repeatBox, theme.text)
                    }
                    FluentIcon { visible: root.repeatEditable; x: repeatLabel.x + repeatLabel.implicitWidth + 8; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: theme.onFill(repeatBox, theme.textSecondary) }
                    HoverHandler { id: repeatHover; enabled: root.repeatEditable; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: root.repeatEditable; onTapped: repeatMenu.open() }
                    Accessible.role: Accessible.ComboBox
                    Accessible.name: qsTr("Recurrence")
                    // Your series keeps a repeat: Outlook's series form has
                    // no "Does not repeat" (winpc, 2026-11-23).
                    MenuPopup {
                        id: repeatMenu
                        y: repeatBox.height + 2
                        rowHeight: 34
                        items: [qsTr("Does not repeat"), qsTr("Every weekday (Mon - Fri)"), qsTr("Daily"), qsTr("Weekly"), qsTr("Monthly"), qsTr("Yearly"), qsTr("Custom")]
                            .slice(root.seriesScoped ? 1 : 0).map(l => ({ label: l }))
                        onPicked: i => root.pickRepeat(root.seriesScoped ? i + 1 : i)
                    }
                }
            }

            // Channel
            FieldRow {
                icon: "channel-20"; height: 32
                // (no channels in Teams for personal use)
                visible: (!root.readOnly || !!root.channel) && !root.virtualAppointment && !backend.personalAccount
                FieldBox {
                    id: channelBox
                    width: scroller.fieldW; height: 32
                    focused: channelInput.activeFocus
                    Row {
                        visible: !!root.channel
                        x: 12; anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        opacity: root.existing ? 0.55 : 1
                        Avatar { anchors.verticalCenter: parent.verticalCenter; size: 20; square: true; squareRadius: 4; name: root.channel ? root.channel.teamName : ""; photoId: root.channel && root.channel.teamId ? "team:" + root.channel.teamId : "" }
                        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.channel ? root.channel.teamName : ""; font.family: theme.font; font.pixelSize: 14; color: theme.text }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: theme.textSecondary }
                        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.channel ? root.channel.channelName : ""; font.family: theme.font; font.pixelSize: 14; color: theme.text }
                    }
                    TextInput {
                        id: channelInput
                        visible: !root.channel
                        x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                        font.family: theme.font; font.pixelSize: 14; color: theme.text
                        clip: true; selectByMouse: true
                        onTextEdited: channelPicker.show()
                        onActiveFocusChanged: if (activeFocus) channelPicker.show()
                        Keys.onReturnPressed: channelPicker.pickFirst()
                        Keys.onEnterPressed: channelPicker.pickFirst()
                        Accessible.name: qsTr("Add channel")
                        Text { visible: !channelInput.text; text: qsTr("Add channel"); color: theme.textSecondary; font: channelInput.font }
                    }
                    // Clear the channel (not once the meeting is sent).
                    Item {
                        visible: !!root.channel && !root.existing
                        x: parent.width - 296; width: 24; height: parent.height
                        FluentIcon { anchors.centerIn: parent; name: "dismiss-12"; size: 12; color: theme.textSecondary }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { root.channel = null; root.markDirty() } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Remove channel")
                    }
                    Row {
                        visible: !!root.channel
                        anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                        spacing: 12
                        opacity: root.existing ? 0.55 : 1
                        SwitchBox { anchors.verticalCenter: parent.verticalCenter; on: root.personalInvites; outline: true; accessible: qsTr("Send personal invites"); onToggled: if (!root.existing) { root.personalInvites = !root.personalInvites; root.markDirty() } }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Send personal invites"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "info-16"; size: 16; color: theme.textSecondary
                            Accessible.role: Accessible.StaticText
                            Accessible.name: qsTr("Meeting invitations will be added to the personal calendars of all channel members.") }
                    }
                }
            }

            // Location and Online meeting
            // (Teams' form, a channel meeting's page measured on winpc
            // 2026-11-29: each place a white chip, 32 tall, radius 4, in a
            // 42 cell 8 in and 5 down, the cells wrapping 45 apart: the
            // place's 20 px pin in 32, the name 12/16 #424242 one in and,
            // under it, "Unknown" 10/16 semibold (a room: its free/busy),
            // then a 30 wide ✕ (12 px); the field 2 taller than its rows;
            // "Add location" after the chips, filling the row.)
            FieldRow {
                icon: "location-20"; height: locArea.height
                // (A team calendar's page, read only, writes the place as a
                // line of text: Teams on testpc2, 2026-11-29.)
                FieldBox {
                    id: locArea
                    // (A room's chip can be removed only where its removal is sent: a
                    // channel meeting's page; elsewhere the update keeps the booking.)
                    function chipRemovable(room) { return removable && (root.placesListed || !room) }
                    width: scroller.fieldW; height: root.readOnly ? 32 : Math.max(50, layout.rows * 45 + 2)
                    color: root.readOnly ? "transparent" : theme.inputFilled
                    focused: locationInput.activeFocus
                    readonly property bool removable: !root.readOnly
                    FontMetrics { id: locName; font.family: theme.font; font.pixelSize: 12 }
                    FontMetrics { id: locSub; font.family: theme.font; font.pixelSize: 10; font.weight: Font.DemiBold }
                    function chipWidth(p) { return 34 + Math.ceil(Math.max(locName.advanceWidth(p.name), locSub.advanceWidth(root.placeStatus(p)))) + (removable ? 30 : 8) }
                    // The chips' cells and the input's, row by row.
                    // (A new meeting's Online meeting switch sits at the
                    // right of the first row: the chips and the input keep
                    // clear of it.)
                    readonly property var layout: {
                        const w = width - (onlineRow.visible ? onlineRow.width + 24 : 0), cells = []
                        let x = 0, y = 0
                        for (const p of root.places) {
                            const cw = chipWidth(p) + 10
                            if (x > 0 && x + cw > w) { x = 0; y += 45 }
                            cells.push({ x: x, y: y, w: cw - 10 })
                            x += cw
                        }
                        let iw = w - x
                        if (!root.readOnly && x > 0 && iw < 160) { x = 0; y += 45; iw = w }
                        return { cells: cells, input: { x: x, y: y, w: iw }, rows: y / 45 + 1 }
                    }
                    Text {
                        visible: root.readOnly && root.places.length > 0
                        anchors.verticalCenter: parent.verticalCenter; width: parent.width; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: root.location; font.family: theme.font; font.pixelSize: 14; color: theme.text
                    }
                    Repeater {
                        model: root.readOnly ? [] : root.places
                        Rectangle {
                            id: locChip
                            required property var modelData
                            required property int index
                            readonly property var cell: locArea.layout.cells[index] || { x: 0, y: 0, w: 0 }
                            x: cell.x + 8; y: cell.y + 5; width: cell.w; height: 32; radius: 4
                            color: theme.surface
                            FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: locChip.modelData.room ? "conference-room-20" : "location-20"; size: 20; color: theme.textStrong }
                            Text { x: 33; y: 1; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: locChip.modelData.name; font.family: theme.font; font.pixelSize: 12; color: theme.textStrong }
                            Text { x: 33; y: 15; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.placeStatus(locChip.modelData); font.family: theme.font; font.pixelSize: 10; font.weight: Font.DemiBold
                                   color: locChip.modelData.room ? root.availabilityColor(root.chipAvailability(locChip.modelData)) : theme.textStrong }
                            Item {
                                // (A room goes only where its removal is sent: a
                                // channel meeting's page; elsewhere the update keeps
                                // the booking, so the chip stays.)
                                visible: locArea.chipRemovable(locChip.modelData.room)
                                anchors.right: parent.right; width: 30; height: parent.height
                                FluentIcon { anchors.centerIn: parent; name: "dismiss-12"; size: 12; color: theme.text }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: root.removePlace(locChip.index) }
                                Accessible.role: Accessible.Button
                                Accessible.name: locChip.modelData.room ? qsTr("Remove %1, availability %2").arg(locChip.modelData.name).arg(root.placeStatus(locChip.modelData)) : qsTr("Remove %1").arg(locChip.modelData.name)
                            }
                            Accessible.role: Accessible.StaticText
                            Accessible.name: locChip.modelData.name
                        }
                    }
                    Item {
                        id: locSlot
                        x: locArea.layout.input.x; y: locArea.layout.input.y + 6.33
                        width: locArea.layout.input.w; height: 30
                    }
                    TextInput {
                        id: locationInput
                        // (Outlook's form: its location field, after
                        // the place.)
                        parent: root.outlookEdit ? oLocSlot : locSlot
                        visible: !root.readOnly
                        anchors.verticalCenter: parent.verticalCenter
                        x: root.outlookEdit ? 0 : 12
                        width: root.outlookEdit ? Math.max(0, oLocSlot.width - oLocRow.chipsWidth) : Math.max(0, locSlot.width - 12)
                        font.family: theme.font; font.pixelSize: 14; color: theme.text
                        clip: true; selectByMouse: true
                        Keys.onReturnPressed: root.commitLocation()
                        Keys.onEnterPressed: root.commitLocation()
                        Keys.onPressed: e => {
                            if (e.key !== Qt.Key_Backspace || text) return
                            // (Its last chip; a room's only where the page sends its
                            // rooms: a channel meeting's and Outlook's.)
                            if (root.places.length && (root.placesListed || (root.outlookPage && !root.attendeesLocked) || !root.places[root.places.length - 1].room)) { root.removePlace(root.places.length - 1); e.accepted = true }
                        }
                        onActiveFocusChanged: if (!activeFocus && text.trim()) root.commitLocation()
                        Accessible.name: qsTr("Add location")
                        Text { visible: !locationInput.text && !root.location && !root.outlookPage; text: qsTr("Add location"); color: theme.textSecondary; font: locationInput.font }
                    }
                    Text {
                        visible: root.readOnly && root.places.length === 0
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("No location added")
                        font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                    }
                    Row {
                        // (A personal account's meetings are always online.)
                        id: onlineRow
                        visible: !root.channel && !root.readOnly && !root.virtualAppointment && !backend.personalAccount
                        anchors.right: parent.right; anchors.rightMargin: 12; y: 25 - height / 2
                        spacing: 12
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Online meeting"); font.family: theme.font; font.pixelSize: 14; color: theme.textStrong }
                        SwitchBox { anchors.verticalCenter: parent.verticalCenter; on: root.online; accessible: qsTr("Online meeting"); onToggled: { root.online = !root.online; root.onlineExplicit = true; root.markDirty() } }
                    }
                }
            }

            // Meeting options (Teams for personal use's New meeting form,
            // teams.live.com 2026-11-29): a bordered "Meeting options"
            // button (32 tall, radius 4, 14/600, padding 12) and "Manage
            // meeting access and participation." (12) after it, by the
            // options glyph. It opens Teams' Meeting options dialog for the
            // meeting, made then (personalMeetingOptions).
            FieldRow {
                visible: backend.personalAccount && !root.readOnly && !root.existing
                icon: "options-20"; height: visible ? 32 : 0
                Row {
                    spacing: 8
                    Rectangle {
                        id: personalOptionsButton
                        width: poLabel.implicitWidth + 24; height: 32; radius: 4
                        color: poHover.hovered ? theme.rowHover : theme.surface
                        border.color: theme.stroke; border.width: 1
                        Text { id: poLabel; anchors.centerIn: parent; text: qsTr("Meeting options"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                        HoverHandler { id: poHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.openPersonalOptions() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Meeting options")
                        Accessible.onPressAction: root.openPersonalOptions()
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Manage meeting access and participation.")
                        font.family: theme.font; font.pixelSize: 12; color: theme.text
                    }
                }
            }

            // Details
            FieldRow {
                icon: "text-description-20"; height: detailsBox.height
                Rectangle {
                    id: detailsBox
                    width: scroller.fieldW
                    height: (root.readOnly ? 0 : fmtBar.height) + Math.max(83, editor.contentHeight + 24)
                    radius: 4
                    color: theme.inputFilled
                    // (A narrow window wraps the formatting buttons onto a
                    // second line instead of past the box's edge, 800 px.)
                    Flow {
                        id: fmtBar
                        // (Outlook's form: above its attachments toolbar.)
                        parent: root.outlookEdit ? oFmtSlot : detailsBox
                        visible: !root.readOnly
                        width: parent ? parent.width : 0
                        FmtButton { icon: "fmt-bold"; tip: qsTr("Bold"); onClicked: root.wrapSelection("<b>", "</b>") }
                        FmtButton { icon: "fmt-italic"; tip: qsTr("Italic"); onClicked: root.wrapSelection("<i>", "</i>") }
                        FmtButton { icon: "fmt-underline"; tip: qsTr("Underline"); onClicked: root.wrapSelection("<u>", "</u>") }
                        FmtButton { icon: "fmt-strike"; tip: qsTr("Strikethrough"); onClicked: root.wrapSelection("<s>", "</s>") }
                        FmtSep {}
                        FmtButton { icon: "fmt-highlight"; tip: qsTr("Text highlight color"); onClicked: root.wrapSelection("<span style=\"background-color:#FFF100\">", "</span>") }
                        FmtButton { icon: "fmt-font-color"; tip: qsTr("Font color"); onClicked: root.wrapSelection("<span style=\"color:#C4314B\">", "</span>") }
                        FmtButton { icon: "fmt-font-size"; tip: qsTr("Font size"); onClicked: root.wrapSelection("<span style=\"font-size:18px\">", "</span>") }
                        Item {
                            id: styleBtn
                            width: 100; height: 32
                            Rectangle { anchors.fill: parent; radius: 4; color: styleHover.hovered ? theme.rowHover : "transparent" }
                            Text { x: 11; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Paragraph"); font.family: theme.font; font.pixelSize: 12; color: theme.textStrong }
                            FluentIcon { x: 79; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 10; color: theme.textStrong }
                            HoverHandler { id: styleHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: styleMenu.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Rich style")
                            MenuPopup {
                                id: styleMenu
                                y: styleBtn.height
                                items: [{ label: qsTr("Paragraph") }, { label: qsTr("Heading 1") }, { label: qsTr("Heading 2") }, { label: qsTr("Heading 3") }]
                                onPicked: i => { if (i > 0) root.wrapSelection("<h" + i + ">", "</h" + i + ">") }
                            }
                        }
                        FmtSep {}
                        FmtButton { icon: "fmt-outdent"; tip: qsTr("Decrease indent"); onClicked: root.wrapSelection("", "") }
                        FmtButton { icon: "fmt-indent"; tip: qsTr("Increase indent"); onClicked: root.wrapSelection("<blockquote style=\"margin-left:40px\">", "</blockquote>") }
                        FmtButton { icon: "fmt-bullets"; tip: qsTr("Bulleted list"); onClicked: root.wrapSelection("<ul><li>", "</li></ul>") }
                        FmtButton { icon: "fmt-numbers"; tip: qsTr("Numbered list"); onClicked: root.wrapSelection("<ol><li>", "</li></ol>") }
                        FmtSep {}
                        FmtButton { icon: "fmt-quote"; tip: qsTr("Quote"); onClicked: root.wrapSelection("<blockquote>", "</blockquote>") }
                        FmtButton { icon: "fmt-link"; tip: qsTr("Insert link"); onClicked: root.insertLink() }
                        FmtButton { icon: "fmt-rule"; tip: qsTr("Insert horizontal rule"); onClicked: { editor.insert(editor.cursorPosition, "<hr/>"); root.markDirty() } }
                        FmtButton { icon: "fmt-table"; tip: qsTr("Insert table"); onClicked: { editor.insert(editor.cursorPosition, "<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\"><tr><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td>&nbsp;</td><td>&nbsp;</td></tr></table>"); root.markDirty() } }
                        FmtSep {}
                        FmtButton { icon: "fmt-undo"; tip: qsTr("Undo typing"); enabledState: editor.canUndo; onClicked: editor.undo() }
                        FmtButton { icon: "fmt-redo"; tip: qsTr("Repeat typing"); enabledState: editor.canRedo; onClicked: editor.redo() }
                    }
                    TextEdit {
                        id: editor
                        // Outlook's form: in its body card (black text; an
                        // invitation's #616161, read-only).
                        parent: root.outlookEdit ? oBodySlot : root.outlookRead ? oReadBody : root.inviteLayout ? inviteBody : detailsBox
                        x: root.outlookPage || root.inviteLayout ? 0 : 12; y: root.outlookPage || root.inviteLayout ? 0 : fmtBar.visible ? fmtBar.height + 12 : 12
                        width: parent.width - (root.outlookPage || root.inviteLayout ? 0 : 24)
                        textFormat: TextEdit.RichText
                        wrapMode: TextEdit.Wrap
                        readOnly: root.readOnly
                        selectByMouse: true
                        font.family: theme.font; font.pixelSize: root.inviteLayout ? 14.67 : 14; font.weight: root.inviteLayout ? Font.Medium : Font.Normal
                        color: root.outlookEdit ? theme.pick("#000000", "#FFFFFF", "#FFFFFF") : root.outlookRead || root.inviteLayout ? theme.textSecondary : theme.text
                        onTextChanged: { root.markDirty(); root.checkBodySpelling() }
                        onActiveFocusChanged: if (activeFocus && root.outlookEdit && !root.spellingOn) { root.spellingOn = true; root.checkBodySpelling() }
                        onLinkActivated: link => backend.openExternal(link)
                        // Outlook's body marks misspelt words as the browser's
                        // spellchecker does once the body is first focused
                        // (Teams desktop on winpc, 2026-11-24: a wavy #FF0000
                        // line, a 6 px period 2.67 high and 1.33 thick, its
                        // centre below the word's baseline as Chromium puts
                        // it, 2.33 at 150 %, also on a line a file link makes
                        // taller; no card on a click). OST finds them with
                        // Teams' Editor.
                        RichText { id: bodyRich }
                        Repeater {
                            model: root.spellingOn ? root.bodyCritiques : []
                            Item {
                                id: bsq
                                required property var modelData
                                readonly property rect a: { editor.text; editor.width; return editor.positionToRectangle(modelData.start) }
                                readonly property rect b: { editor.text; editor.width; return editor.positionToRectangle(modelData.start + modelData.length) }
                                // The wave's centre below the line's top.
                                readonly property real mid: { editor.text; editor.width; const m = JSON.parse(bodyRich.spellingMarkLines(JSON.stringify([modelData.start])))[0]; return typeof m === "number" ? m : a.height - 0.33 }
                                z: 1
                                x: a.x; y: a.y + mid - 1.67
                                width: Math.max(1, (b.y === a.y ? b.x : editor.width) - a.x); height: 3.34
                                Canvas {
                                    anchors.fill: parent
                                    onWidthChanged: requestPaint()
                                    onPaint: {
                                        const ctx = getContext("2d")
                                        ctx.reset()
                                        ctx.strokeStyle = "#FF0000"
                                        ctx.lineWidth = 1.33
                                        ctx.beginPath()
                                        for (let x = 0; x <= width; x += 0.5) {
                                            const y = 1.67 + 1.33 * Math.sin(2 * Math.PI * x / 6)
                                            if (x === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
                                        }
                                        ctx.stroke()
                                    }
                                }
                            }
                        }
                        Keys.onPressed: e => {
                            if (e.modifiers & Qt.ControlModifier) {
                                if (e.key === Qt.Key_B) { root.wrapSelection("<b>", "</b>"); e.accepted = true }
                                else if (e.key === Qt.Key_I) { root.wrapSelection("<i>", "</i>"); e.accepted = true }
                                else if (e.key === Qt.Key_U) { root.wrapSelection("<u>", "</u>"); e.accepted = true }
                                else if (e.key === Qt.Key_K) { root.insertLink(); e.accepted = true }
                            }
                        }
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Type details for this new meeting")
                        Text { visible: editor.length === 0 && !root.readOnly && !root.outlookPage; text: qsTr("Type details for this new meeting"); color: theme.textSecondary; font: editor.font }
                        HoverHandler { cursorShape: hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor; property string hoveredLink: editor.hoveredLink }
                    }
                }
            }

            // Add an agenda (not in Teams for personal use's form)
            FieldRow {
                visible: !root.readOnly && !backend.personalAccount
                icon: "clipboard-task-list-20"; height: 44
                Rectangle {
                    id: agendaBox
                    width: scroller.fieldW; height: 44; radius: 4
                    color: agendaHover.hovered ? theme.pick("#EBEBEB", "#1F1F1F", "#000000") : theme.inputFilled
                    Text { x: 13; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add an agenda"); font.family: theme.font; font.pixelSize: 14; color: theme.onFill(agendaBox, theme.text) }
                    HoverHandler { id: agendaHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { editor.forceActiveFocus(); if (editor.length === 0) { editor.insert(0, "<b>" + qsTr("Agenda") + "</b><ul><li></li></ul>"); root.markDirty() } } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Add an agenda")
                }
            }
        }

        // ── Outlook's event form (your event's page, an invitation's) ──
        // Teams desktop on winpc, 2026-11-24 (CSS px, the page 1212 wide):
        // white cards 813 wide, 8 apart, radius 8, the depth-2 shadow; the
        // field rows 40 tall and 12 apart (12 inside the card), their 20 px
        // #616161 glyphs 18 in, 10 down; the fields from 52 (texts at 64),
        // ending 22 before the card's edge (an invitation's 12), each edit
        // row with a 0.67 #616161 line under it (the focused title a 2 px
        // brand one).
        Column {
            id: ofields
            visible: root.outlookPage
            width: parent.width
            spacing: 8
            readonly property real fieldEnd: width - (root.outlookRead ? 12 : 22)

            // Your series: which events the page edits (36 tall, #F5F5F5,
            // a 0.67 #D1D1D1 edge; the glyph 13 in, the text 41 in, Edit
            // series / Edit this and all following events 12 after it).
            Rectangle {
                visible: root.seriesScoped
                width: parent.width; height: visible ? 36 : 0
                radius: 4; color: theme.inputFilled; border.width: 0.67; border.color: theme.stroke
                FluentIcon { x: 13; y: 8; name: "info-20"; size: 20; color: theme.textSecondary }
                Row {
                    x: 41; height: parent.height; spacing: 12
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.scope === "following" ? qsTr("You're editing this and all following events in the series.")
                            : root.scope === "series" ? qsTr("You're editing the series.") : qsTr("You're editing one event in the series.")
                        font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                    }
                    Row {
                        visible: root.scope === "occurrence"
                        anchors.verticalCenter: parent.verticalCenter; spacing: 11
                        InfoBarButton { label: qsTr("Edit series"); onClicked: root.setScope("series") }
                        InfoBarButton { label: qsTr("Edit this and all following events"); onClicked: root.setScope("following") }
                    }
                }
            }

            // Prepare for your meeting (Copilot): the calendar-sparkle glyph,
            // "Prepare for your meeting" 14 #242424 at 52,23; "Chat with
            // Copilot to get ready" 12 #616161 at 55 (a series: Show
            // insights, 40 tall); then Copilot's chat glyph and three chips
            // 208.32 x 24 (radius 8, a 0.67 #D1D1D1 edge, 12 px), 216.33
            // apart from 80, More suggestions (▾) at 733 opening three more
            // 30 under them; 12 under the chips the card ends.
            FluentSurface {
                id: prepCard
                visible: root.copilot
                width: parent.width; height: visible ? prepChips.y + prepChips.height + 12 : 0
                depth: 2; radius: 8; color: root.pageCard; borderColor: "transparent"
                readonly property bool insights: false
                readonly property var chips: root.outlookRead
                    ? [qsTr("Talking points"), qsTr("Meeting outcomes"), qsTr("Why attend?"), qsTr("What will be covered?"), qsTr("Suggest a question"), qsTr("Prep me for this")]
                    : [qsTr("Talking points"), qsTr("Identify concerns"), qsTr("What will be covered?"), qsTr("Suggest a question"), qsTr("Meeting outcomes"), qsTr("Prep me for this")]
                FluentIcon { x: 18; y: 22.33; name: "calendar-sparkle-20"; size: 20; color: theme.textSecondary }
                Text { x: 52; y: 23; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Prepare for your meeting"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
                Text {
                    visible: !prepCard.insights
                    x: 52; y: 55; height: 16; verticalAlignment: Text.AlignVCenter
                    text: qsTr("Chat with Copilot to get ready"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary
                }
                Rectangle {
                    id: insightsBtn
                    visible: prepCard.insights
                    x: 52; y: 55; width: parent.width - 64; height: 40; radius: 4
                    color: insightsHover.hovered ? theme.rowHover : "transparent"
                    FluentIcon { x: 13; y: 14; name: "chevron-down-12"; size: 12; color: theme.onFill(insightsBtn, theme.text) }
                    Text { x: 31; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Show insights"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.onFill(insightsBtn, theme.text) }
                    HoverHandler { id: insightsHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.copilotPrompt("Prep me for this") }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Show insights for this meeting")
                }
                Item {
                    id: prepChips
                    x: 52; y: prepCard.insights ? 107 : 83
                    width: parent.width - 64; height: root.moreSuggestions ? 54 : 24
                    FluentIcon { name: "chat-20-filled"; size: 20; color: theme.brand }
                    Repeater {
                        model: prepCard.chips
                        Rectangle {
                            id: chip
                            required property string modelData
                            required property int index
                            visible: index < 3 || root.moreSuggestions
                            x: 28 + (index % 3) * 216.33; y: Math.floor(index / 3) * 30
                            width: 208.32; height: 24; radius: 8
                            color: chipHover.hovered ? theme.rowHover : theme.surface
                            border.width: 0.67; border.color: theme.stroke
                            Text {
                                x: 8.67; width: parent.width - 17.33; anchors.verticalCenter: parent.verticalCenter
                                horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: chip.modelData; font.family: theme.font; font.pixelSize: 12; color: theme.onFill(chip, theme.text)
                            }
                            HoverHandler { id: chipHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.copilotPrompt(chip.modelData) }
                            Accessible.role: Accessible.Button
                            Accessible.name: chip.modelData
                        }
                    }
                    Rectangle {
                        id: moreChips
                        x: 681; width: 29.33; height: 24; radius: 4
                        color: moreChipsHover.hovered ? theme.rowHover : "transparent"
                        FluentIcon { x: 8.67; y: 6; name: root.moreSuggestions ? "chevron-up-20" : "chevron-down-12"; size: 12; color: theme.onFill(moreChips, root.moreSuggestions ? theme.brand : theme.textStrong) }
                        HoverHandler { id: moreChipsHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.moreSuggestions = !root.moreSuggestions }
                        Accessible.role: Accessible.Button
                        Accessible.name: root.moreSuggestions ? qsTr("Less suggestions") : qsTr("More suggestions")
                    }
                }
            }

            // The fields' card.
            FluentSurface {
                id: formCard
                width: parent.width; height: formRows.y + formRows.height + 12
                depth: 2; radius: 8; color: root.pageCard; borderColor: "transparent"
                Column {
                    id: formRows
                    y: 12; width: parent.width
                    spacing: 12

                    // The charm (32 x 32 at 12.5, radius 4, a 0.67 #C7C7C7
                    // edge; the charm 24 px brand, none: a 14 px glyph) and
                    // the title (739 x 40, 16 px, its text 12 in); an
                    // invitation's title 16 px #616161 with Sensitivity
                    // (greyed) at the right.
                    Item {
                        width: parent.width; height: 40
                        Rectangle {
                            id: charmBtn
                            x: 12.5; y: 4; width: 32; height: 32; radius: 4
                            color: charmHover.hovered && root.outlookEdit ? theme.rowHover : "transparent"
                            border.width: 0.67; border.color: theme.pick("#C7C7C7", "#5C5C5C", "#FFFFFF")
                            readonly property var c: root.charm > 0 ? (root.charms || []).find(x => x[0] === root.charm) : null
                            FluentIcon { anchors.centerIn: parent; name: charmBtn.c ? charmBtn.c[2] : "symbols-20"; size: charmBtn.c ? 24 : 14; color: theme.onFill(charmBtn, theme.brand) }
                            HoverHandler { id: charmHover; enabled: root.outlookEdit; cursorShape: Qt.PointingHandCursor }
                            TapHandler { enabled: root.outlookEdit; onTapped: charmPop.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: charmBtn.c ? qsTr("Select an event charm button, %1 icon selected").arg(charmBtn.c[3]) : qsTr("Select an event charm")
                            Popup {
                                id: charmPop
                                y: charmBtn.height + 4
                                padding: 4; width: 454; height: 112
                                closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
                                background: FluentSurface { depth: 16; radius: 4 }
                                contentItem: Grid {
                                    columns: 12; spacing: 4
                                    Repeater {
                                        model: root.charms
                                        Rectangle {
                                            id: cpCell
                                            required property var modelData
                                            width: 32; height: 32; radius: 2
                                            color: root.charm === modelData[0] ? theme.pick("#DCDFFA", "#2F2F4A", "#1AEBFF") : cpHover.hovered ? theme.rowHover : "transparent"
                                            FluentIcon { anchors.centerIn: parent; name: cpCell.modelData[2] || "prohibited-20"; size: 17; color: theme.onFill(cpCell, theme.textSecondary) }
                                            HoverHandler { id: cpHover; cursorShape: Qt.PointingHandCursor }
                                            TapHandler { onTapped: { root.charm = cpCell.modelData[0]; charmPop.close(); root.command("charm:" + cpCell.modelData[0]) } }
                                            Accessible.role: Accessible.Button
                                            Accessible.name: qsTr("%1 icon").arg(cpCell.modelData[3])
                                        }
                                    }
                                }
                            }
                        }
                        Item { id: oTitleSlot; visible: root.outlookEdit; x: 52; width: ofields.fieldEnd - 52; height: 40 }
                        Text {
                            visible: root.outlookRead
                            x: 52; y: 9; height: 22; width: ofields.fieldEnd - 52 - 103.91 - 8; elide: Text.ElideRight
                            verticalAlignment: Text.AlignVCenter
                            textFormat: Text.PlainText
                            text: root.event.subject || ""
                            font.family: theme.font; font.pixelSize: 16; color: theme.textSecondary
                        }
                        Item {
                            visible: root.outlookRead
                            x: ofields.fieldEnd - 103.91; y: 4; width: 103.91; height: 32
                            FluentIcon { x: 6.67; anchors.verticalCenter: parent.verticalCenter; name: "shield-20"; size: 20; color: theme.text }
                            Text { x: 32.67; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Sensitivity"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.disabled }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Sensitivity")
                        }
                        Rectangle {
                            visible: root.outlookEdit
                            x: 52; y: titleInput.activeFocus ? 39 : 39.67; width: ofields.fieldEnd - 52; height: titleInput.activeFocus ? 2 : 1
                            color: titleInput.activeFocus ? theme.brand : theme.textSecondary
                        }
                    }

                    // Attendees: 28 px pictures in pills (34 tall, a 0.67
                    // #D1D1D1 edge, the name 12 px 40.67 in, ✕ after it), 4
                    // apart from 64; Tracking (92.6) and Response options ▾
                    // (49.33) at the right. An invitation: the names, the
                    // organizer first, "; " between them. This and following:
                    // the names, then "You can only change attendees by
                    // editing the series." with Open series.
                    Item {
                        id: oAttRow
                        width: parent.width
                        height: root.outlookRead ? 40 : root.attendeesLocked ? 51.33 : Math.max(40, oAttFlow.height + 6)
                        readonly property real trackX: ofields.fieldEnd - (root.outlookEdit && !root.attendeesLocked ? 49.33 + 4 : 0) - 92.6
                        FluentIcon { x: 18; y: 10; name: "people-20"; size: 20; color: theme.textSecondary }
                        Flow {
                            id: oAttFlow
                            visible: root.outlookEdit && !root.attendeesLocked
                            x: 64; y: 1; width: oAttRow.trackX - 8 - 64
                            spacing: 4
                            Repeater {
                                model: root.required.concat(root.optional)
                                OutlookChip {
                                    required property var modelData
                                    required property int index
                                    name: modelData.name || modelData.address
                                    address: modelData.address || ""
                                    onRemove: {
                                        if (index < root.required.length) root.required = root.required.filter((_, j) => j !== index)
                                        else { const k = index - root.required.length; root.optional = root.optional.filter((_, j) => j !== k) }
                                    }
                                }
                            }
                            TextInput {
                                id: oPeople
                                width: 120; height: 34
                                verticalAlignment: TextInput.AlignVCenter
                                font.family: theme.font; font.pixelSize: 14; color: theme.text
                                clip: true; selectByMouse: true
                                onTextEdited: { if (text.trim().length >= 2) root.searchPeople(text.trim()); suggest.target = oPeople; suggest.optionalField = false }
                                Keys.onReturnPressed: suggest.pickFirst(oPeople, false)
                                Keys.onEnterPressed: suggest.pickFirst(oPeople, false)
                                Keys.onPressed: e => { if (e.key === Qt.Key_Backspace && !text && root.required.length) { root.required = root.required.slice(0, -1); e.accepted = true } }
                                Accessible.name: qsTr("Invite required attendees")
                                Text { visible: !oPeople.text && root.required.length + root.optional.length === 0; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Invite required attendees"); color: theme.textSecondary; font: oPeople.font }
                            }
                        }
                        Text {
                            visible: root.outlookRead || root.attendeesLocked
                            x: 64; y: root.outlookRead ? 10.67 : 0; height: 18.67; width: oAttRow.trackX - 8 - 64
                            verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: (root.outlookRead ? [root.event.organizer] : []).concat(root.required.concat(root.optional).map(p => p.name || p.address)).filter(n => n).join("; ")
                            font.family: theme.font; font.pixelSize: 14; color: theme.textStrong
                        }
                        Row {
                            visible: root.attendeesLocked
                            x: 64; y: 28.67; spacing: 4
                            Text { text: qsTr("You can only change attendees by editing the series."); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                            LinkButton { label: qsTr("Open series"); onClicked: root.setScope("series") }
                        }
                        OutlookFieldButton {
                            x: oAttRow.trackX; y: root.attendeesLocked ? 4.33 : 4.33
                            icon: "people-list-20"; label: qsTr("Tracking")
                            onClicked: root.togglePane()
                        }
                        OutlookFieldButton {
                            id: respOpts
                            visible: root.outlookEdit && !root.attendeesLocked
                            x: ofields.fieldEnd - 49.33; y: 4
                            icon: "people-settings-20"; chevron: true; accessible: qsTr("Response options")
                            onClicked: respMenu2.open()
                            OutlookSwitchMenu {
                                id: respMenu2
                                y: respOpts.height + 1
                                // (Sent with Send, as Outlook's form does:
                                // CalendarIsResponseRequested,
                                // DoNotForwardMeeting, HideAttendees.)
                                rows: [{ label: qsTr("Request responses"), on: root.responseRequested },
                                       { label: qsTr("Allow forwarding"), on: root.allowForwarding },
                                       { label: qsTr("Hide attendee list"), on: root.hideAttendees }]
                                tail: qsTr("Add optional attendees")
                                onToggled: i => {
                                    if (i === 0) root.responseRequested = !root.responseRequested
                                    else if (i === 1) root.allowForwarding = !root.allowForwarding
                                    else root.hideAttendees = !root.hideAttendees
                                }
                                onTailPicked: { root.showOptional = true; oPeople.forceActiveFocus() }
                            }
                        }
                        Rectangle { visible: root.outlookEdit; x: 52; y: parent.height - 0.33; width: ofields.fieldEnd - 52; height: 1; color: theme.textSecondary }
                    }

                    // The time: one line (a series: Outlook's sentence),
                    // 14 px #616161 at 64 (an invitation's at 52), opening
                    // the time panel; Show all instances (one event of a
                    // series) and Scheduler at the right.
                    Item {
                        id: oTimeRow
                        width: parent.width; height: 40
                        FluentIcon { x: 18; y: 10; name: "clock-20"; size: 20; color: theme.textSecondary }
                        Text {
                            x: root.outlookRead ? 52 : 64; y: root.outlookRead ? 10 : 10.67; height: root.outlookRead ? 20 : 18.67
                            width: (root.seriesScoped && root.scope === "occurrence" ? showAllBtn.x : schedBtn.x) - 8 - x
                            verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: root.timeLine()
                            font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                            HoverHandler { enabled: root.outlookEdit; cursorShape: Qt.PointingHandCursor }
                            TapHandler { enabled: root.outlookEdit; onTapped: root.timeOpen = !root.timeOpen }
                        }
                        OutlookFieldButton {
                            id: showAllBtn
                            visible: root.outlookEdit && root.seriesScoped && root.scope === "occurrence"
                            x: schedBtn.x - 4 - width; y: 4.33
                            icon: "document-text-20"; label: qsTr("Show all instances")
                            onClicked: root.command("owa:Show all instances")
                        }
                        OutlookFieldButton {
                            id: schedBtn
                            x: ofields.fieldEnd - width; y: 4.33
                            icon: "calendar-search-20"; label: qsTr("Scheduler")
                            onClicked: root.command("owa:Scheduler")
                        }
                        Rectangle { visible: root.outlookEdit; x: 52; y: 39.67; width: ofields.fieldEnd - 52; height: 1; color: theme.textSecondary }
                    }

                    // If conflicts arise, let Copilot reschedule this event:
                    // a 40 x 20 switch at 64 (greyed on one event, a one-off
                    // and before a series is sent), the label at 112,
                    // Acceptable times ▾ 6 after it, ⓘ 8 after that.
                    // Live when Outlook allows it (one other attendee at
                    // most, not all day, busy, an hour or less, a weekly or
                    // daily repeat); otherwise greyed with ⓘ "Why can't I
                    // use this feature?" and the reason. Saved with Send
                    // (CopilotManagedEventType, Intent).
                    // (Copilot's, as the Facilitator line: Teams 26334 has
                    // neither for an account without Copilot, TASK-0750.)
                    Item {
                        id: rescheduleRow
                        visible: root.outlookEdit && root.copilot
                        width: parent.width; height: 40
                        readonly property bool live: root.rescheduleSwitchLive
                        FluentIcon { x: 18; y: 10; name: "calendar-sparkle-20"; size: 20; color: theme.textSecondary }
                        OutlookSwitch {
                            x: 64; y: 10; on: root.copilotReschedule && (parent.live || root.isSeries); enabledState: parent.live
                            accessible: conflictText.text
                            onToggled: root.copilotReschedule = !root.copilotReschedule
                            HoverHandler { id: reschedHover }
                            ToolTip.visible: reschedHover.hovered && parent.live
                            ToolTip.text: qsTr("If you accept or create another event during this time, Copilot will help resolve conflicts by rescheduling this event.")
                            ToolTip.delay: 600
                        }
                        Text { id: conflictText; x: 116; height: 40; verticalAlignment: Text.AlignVCenter; text: qsTr("If conflicts arise, let Copilot reschedule this event."); font.family: theme.font; font.pixelSize: 14; color: parent.live ? theme.text : theme.disabled
                               TapHandler { enabled: rescheduleRow.live; onTapped: root.copilotReschedule = !root.copilotReschedule } }
                        Row {
                            id: acceptable
                            x: Math.max(conflictText.x + conflictText.implicitWidth + 10, 433.59); height: 40; spacing: 2
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Acceptable times"); font.family: theme.font; font.pixelSize: 14; color: root.acceptableLive ? theme.brand : theme.disabled }
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-16"; size: 16; color: root.acceptableLive ? theme.textSecondary : theme.disabled }
                            HoverHandler { enabled: root.acceptableLive; cursorShape: Qt.PointingHandCursor }
                            TapHandler { enabled: root.acceptableLive; onTapped: acceptPop.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Acceptable times")
                            OutlookAcceptableTimes {
                                id: acceptPop
                                x: 64 - acceptable.x - 12; y: 40
                                form: root
                                // Under the row, or over it when there's no
                                // room under it (Outlook's popover flips).
                                onAboutToShow: {
                                    const top = parent.mapToItem(null, 0, 0).y, win = root.Window.window ? root.Window.window.height : 1e6
                                    y = top + 40 + height + 8 > win ? -height - 2 : 40
                                }
                            }
                        }
                        Item {
                            id: reschedInfo
                            visible: !!root.rescheduleBlock
                            x: Math.max(acceptable.x + acceptable.width + 8, 569.22); y: 8; width: 24; height: 24
                            FluentIcon { x: 4; y: 4; name: reschedInfoTap.pressed || reschedWhy.opened ? "info-16" : "info-16-regular"; size: 16; color: reschedWhy.opened ? theme.brand : theme.textStrong }
                            TapHandler { id: reschedInfoTap; onTapped: reschedWhy.opened ? reschedWhy.close() : reschedWhy.open() }
                            HoverHandler { cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) reschedWhy.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Why can't I use this feature?")
                            // "Why can't I use this feature?" and the reason
                            // (a 240 wide tooltip over the ⓘ).
                            Popup {
                                id: reschedWhy
                                width: 240; padding: 12
                                x: 12 - width / 2; y: -height - 8
                                closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
                                background: FluentSurface { depth: 8; radius: 4; color: theme.surface }
                                contentItem: Column {
                                    spacing: 4
                                    Text { width: 216; text: qsTr("Why can't I use this feature?"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.text; wrapMode: Text.Wrap }
                                    Text { width: 216; textFormat: Text.PlainText; text: root.rescheduleBlock; font.family: theme.font; font.pixelSize: 12; color: theme.text; wrapMode: Text.Wrap; lineHeight: 16; lineHeightMode: Text.FixedHeight }
                                }
                            }
                        }
                    }

                    // The place: Add a room with Copilot (14 #4F52B2 at 64),
                    // the location field (509.34 x 34 at 224.32), Location
                    // settings ▾ (49.33) at the right.
                    Item {
                        id: oLocRow
                        width: parent.width; height: 40
                        readonly property Theme th: theme
                        FontMetrics { id: oChipName; font.family: oLocRow.th.font; font.pixelSize: 12 }
                        FontMetrics { id: oChipSub; font.family: oLocRow.th.font; font.pixelSize: 10 }
                        /// The room chips and their gaps, before the field's text.
                        readonly property real chipsWidth: root.outlookPlaceChips.reduce((w, c) => w + c.width + 4, 0)
                        FluentIcon { id: oLocIcon; x: 18; y: 10; name: "location-20"; size: 20; color: theme.textSecondary }
                        Text {
                            id: roomLink
                            visible: root.copilot
                            x: 64; y: 10.67; height: 18.67; verticalAlignment: Text.AlignVCenter
                            text: qsTr("Add a room with Copilot"); font.family: theme.font; font.pixelSize: 14; color: theme.brandLink
                            font.underline: roomHover.hovered
                            HoverHandler { id: roomHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.copilotPrompt("Add a room") }
                            Accessible.role: Accessible.Button
                            Accessible.name: text
                        }
                        Text {
                            visible: root.outlookRead && !!root.location
                            x: roomLink.visible ? roomLink.x + roomLink.width + 16 : 64; y: 10.67; height: 18.67; verticalAlignment: Text.AlignVCenter
                            textFormat: Text.PlainText
                            text: root.location; font.family: theme.font; font.pixelSize: 14; color: theme.textStrong
                        }
                        Row {
                            id: oLocSlot
                            visible: root.outlookEdit
                            x: root.copilot ? 224.32 : 64; y: 3; width: ofields.fieldEnd - 49.33 - 8 - x; height: 34
                            // (Teams' chips 4 apart.)
                            spacing: 4
                            Repeater {
                                model: root.outlookPlaceChips
                                OutlookPlaceChip {
                                    required property var modelData
                                    anchors.verticalCenter: parent.verticalCenter
                                    chip: modelData
                                }
                            }
                            // (Without Copilot's link Teams 26334 shows the
                            // field's own hint, TASK-0750.)
                            Text {
                                visible: !root.location && !root.copilot
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTr("Add a room or location"); font.family: oLocRow.th.font; font.pixelSize: 14; color: oLocIcon.color
                            }
                        }
                        OutlookFieldButton {
                            id: locSettings
                            // (Rebook declined rooms is Copilot's.)
                            visible: root.outlookEdit && root.copilot
                            x: ofields.fieldEnd - 49.33; y: 4
                            icon: "location-settings-20"; chevron: true; accessible: qsTr("Location settings")
                            onClicked: locMenu.open()
                            OutlookSwitchMenu {
                                id: locMenu
                                y: locSettings.height + 1
                                rows: [{ label: qsTr("Rebook declined rooms"), on: root.rebookRooms, info: qsTr("Copilot will rebook a similar room if there are room declines or the meeting is rescheduled") }]
                                onToggled: i => root.rebookRooms = !root.rebookRooms
                            }
                        }
                        Rectangle { visible: root.outlookEdit; x: 52; y: 39.67; width: ofields.fieldEnd - 52; height: 1; color: theme.textSecondary }
                    }

                    // Microsoft Teams meeting: its switch (greyed once sent
                    // as one), then "Facilitator is off for this meeting.
                    // Turn on" and Options (89.64) at the right.
                    Item {
                        width: parent.width; height: 40
                        readonly property bool teams: !!root.event.join_url
                        readonly property bool live: root.outlookEdit && !teams
                        FluentIcon { x: 18; y: 10; name: "video-20"; size: 20; color: theme.textSecondary }
                        OutlookSwitch { x: 64; y: 10; on: parent.teams || root.online && root.outlookEdit; enabledState: parent.live; onToggled: { root.online = !root.online; root.onlineExplicit = true; root.markDirty() } }
                        Text { id: teamsLabel; x: 116; height: 40; verticalAlignment: Text.AlignVCenter; text: qsTr("Microsoft Teams meeting"); font.family: theme.font; font.pixelSize: 14; color: parent.live ? theme.text : theme.disabled }
                        FluentIcon {
                            id: facIcon
                            visible: root.outlookEdit && parent.teams && root.copilot
                            x: Math.max(teamsLabel.x + teamsLabel.implicitWidth + 12, 287.85); y: 13
                            name: "sparkle-16"; size: 14; color: theme.textSecondary
                        }
                        Text {
                            id: facText
                            visible: facIcon.visible
                            x: facIcon.x + 18; y: 10.67; height: 18.67; verticalAlignment: Text.AlignVCenter
                            text: root.facilitatorOn ? qsTr("Facilitator is on for this meeting.") : qsTr("Facilitator is off for this meeting."); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                        }
                        // Turn on / Turn off: the meeting's Facilitator
                        // option (POST …/facilitator/options/…
                        // IsGroupCopilotEnabled, as Outlook's form sends).
                        LinkButton {
                            visible: facIcon.visible
                            x: Math.max(facText.x + facText.implicitWidth + 8, root.facilitatorOn ? 0 : 512.63); y: 10.67; height: 18.67; verticalAlignment: Text.AlignVCenter
                            label: root.facilitatorOn ? qsTr("Turn off") : qsTr("Turn on"); color: theme.brand
                            onClicked: root.calendarCall("eventFacilitator", { joinUrl: root.event.join_url, on: !root.facilitatorOn })
                        }
                        // Options: Teams' Meeting options dialog for the
                        // meeting (the same dialog Teams opens over the page).
                        OutlookFieldButton {
                            visible: root.outlookEdit && parent.teams
                            x: ofields.fieldEnd - width; y: 4.33
                            icon: "settings-20"; label: qsTr("Options"); accessible: qsTr("Button that opens the a dialog to change the online meeting options.")
                            onClicked: { root.optionsWanted = true; root.calendarCall("eventOptions", { joinUrl: root.event.join_url }) }
                        }
                    }
                }
                // The time panel (Start date, Start time, End time, the time
                // zone, All day, Recurring; a series' repeat), a white
                // surface 749 wide at 52 under the time row.
                OutlookTimePanel {
                    id: timePanel
                    visible: root.timeOpen && root.outlookEdit
                    x: 52; y: formRows.y + oTimeRow.y + 40 + 4
                    width: parent.width - 64
                    z: 5
                }
            }

            // The body: the editor (748 wide at 53, a 0.67 #D1D1D1 edge,
            // radius 4; its text 9.67 in, at least 71.83 tall, 24 under the
            // text) with the attachments toolbar along its bottom (#F5F5F5,
            // 46.5 tall, 32 px buttons 36 apart from 7: Attach ▾, Insert
            // pictures inline, emoji, Show formatting options, Editor,
            // Loop, accessibility), then Add an agenda (749 x 40, a 0.67
            // #BDBDBD edge) 20 under it; an invitation's body read-only at
            // 52, 22 down.
            FluentSurface {
                id: bodyCard
                width: parent.width
                height: root.outlookRead ? oReadBody.y + oReadBody.height + 22 : agendaBtn.y + 40 + 12
                depth: 2; radius: 8; color: root.pageCardHcBlack; borderColor: "transparent"
                FluentIcon { x: 18; y: 22; name: "textbox-20"; size: 20; color: theme.textSecondary }
                Item { id: oReadBody; visible: root.outlookRead; x: 52; y: 22; width: parent.width - 64; height: editor.contentHeight }
                Rectangle {
                    id: edBox
                    visible: root.outlookEdit
                    x: 53; y: 12; width: parent.width - 65
                    // The attachments over the text (Outlook's file
                    // chips, 11.67 down) and the Loop component under it.
                    readonly property real chipsH: root.attachments.length ? attachFlow.height + 11.67 : 0
                    readonly property real loopH: bodyLoopCard.visible ? bodyLoopCard.height + 12 : 0
                    readonly property real area: Math.max(71.83, editor.contentHeight + 24 + loopH)
                    height: 6.67 + chipsH + area + strip.height + 0.67
                    radius: 4; color: theme.surface
                    border.width: 0.67; border.color: editor.activeFocus ? theme.brand : theme.stroke
                    // A file chip (Outlook's: 260 x 48, radius 4, a 0.67
                    // #F0F0F0 edge; the type glyph 20 at 7.67, 13.67; the
                    // name 14 #424242 at 34.67, 6.17; its size 10/600
                    // #707070 at 34.67, 27.83; More actions ▾ 32 x 46.67 at
                    // 228.33: Preview, Download, Remove attachment), 4 apart.
                    Flow {
                        id: attachFlow
                        visible: root.attachments.length > 0
                        x: 6.67; y: 11.67; width: parent.width - 13.34; spacing: 4
                        Repeater {
                            model: root.attachments
                            Rectangle {
                                id: achip
                                required property var modelData
                                width: 260; height: 48; radius: 4
                                color: achipHover.hovered ? theme.rowHover : theme.surface
                                border.width: 0.67; border.color: theme.pick("#F0F0F0", "#3D3D3D", "#FFFFFF")
                                FluentIcon { x: 7.67; y: 13.67; name: /^image\//.test(achip.modelData.contentType || "") ? "image-20" : "document-20"; size: 20; color: theme.textSecondary }
                                Text { x: 34.67; y: 6.17; width: 191; height: 22.67; verticalAlignment: Text.AlignVCenter; elide: Text.ElideMiddle; textFormat: Text.PlainText; text: achip.modelData.name; font.family: theme.font; font.pixelSize: 14; color: theme.textStrong }
                                Text { x: 34.67; y: 27.83; height: 13.33; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.sizeLabel(achip.modelData.size); font.family: theme.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: theme.pick("#707070", "#ADADAD", "#FFFFFF") }
                                HoverHandler { id: achipHover }
                                TapHandler { onTapped: root.calendarCall("attachmentFile", { attachmentId: achip.modelData.id, name: achip.modelData.name, download: false }) }
                                Rectangle {
                                    id: achipMore
                                    x: 228.33; y: 0.67; width: 32; height: 46.67
                                    color: achipMoreHover.hovered || achipMenu.opened ? theme.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
                                    FluentIcon { anchors.centerIn: parent; name: "chevron-down-12"; size: 12; color: theme.pick("#8A8A8A", "#ADADAD", "#FFFFFF") }
                                    HoverHandler { id: achipMoreHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: achipMenu.open() }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("More actions")
                                    MenuPopup {
                                        id: achipMenu
                                        x: -60; y: achipMore.height + 6
                                        items: [{ label: qsTr("Preview"), icon: "eye-20" }, { label: qsTr("Download"), icon: "arrow-download-20" }, { label: qsTr("Remove attachment"), icon: "dismiss-20" }]
                                        onPicked: i => {
                                            const a = achip.modelData
                                            if (i < 2) root.calendarCall("attachmentFile", { attachmentId: a.id, name: a.name, download: i === 1 })
                                            else root.calendarCall("deleteAttachment", { attachmentId: a.id })
                                        }
                                    }
                                }
                                Accessible.role: Accessible.ListItem
                                Accessible.name: achip.modelData.name + " " + root.sizeLabel(achip.modelData.size)
                            }
                        }
                    }
                    Item { id: oBodySlot; x: 9.67; y: 6.67 + edBox.chipsH; width: parent.width - 19.34; height: edBox.area - edBox.loopH }
                    // Insert Loop component: a Loop component in the body
                    // (made in your OneDrive's Attachments folder, named
                    // after the event; Send puts its link in the body and
                    // DocLinks, as Outlook does).
                    LoopCard {
                        id: bodyLoopCard
                        visible: !!root.bodyLoop
                        x: 9.67; y: 6.67 + edBox.chipsH + editor.contentHeight + 12
                        width: parent.width - 19.34
                        mode: root.bodyLoop && root.bodyLoop.existing ? "edit" : "compose"
                        live: visible
                        loopKey: root.bodyLoop ? root.bodyLoop.key : ""
                        conversation: "event:" + (titleInput.text.trim() || qsTr("Loop component"))
                        componentUrl: root.bodyLoop ? root.bodyLoop.url || "" : ""
                        name: root.bodyLoop && root.bodyLoop.title ? root.bodyLoop.title : (titleInput.text.trim() || qsTr("Loop component"))
                        description: root.bodyLoop ? root.bodyLoop.description || "" : ""
                        linking: !!root.bodyLoop && !!root.bodyLoop.linking
                        onCreated: info => {
                            if (!root.bodyLoop) return
                            root.bodyLoop = Object.assign({}, root.bodyLoop, { driveId: info.driveId || "", itemId: info.itemId || "", linking: true })
                            appHostBackend.loopHostRequest("composeLink", root.bodyLoop.key + ":link", JSON.stringify({ driveId: info.driveId, itemId: info.itemId, url: info.componentUrl }))
                        }
                        onTitleChanged: t => { if (root.bodyLoop) root.bodyLoop = Object.assign({}, root.bodyLoop, { title: t }) }
                        onDiscardRequested: {
                            const l = root.bodyLoop
                            root.bodyLoop = null; root.docLinks = []
                            if (l && l.itemId) appHostBackend.loopHostRequest("composeDiscard", "compose-discard", JSON.stringify({ driveId: l.driveId, itemId: l.itemId }))
                        }
                    }
                    Connections {
                        target: appHostBackend
                        function onLoopHostReply(id, json) {
                            const l = root.bodyLoop
                            if (!l || id !== l.key + ":link") return
                            let r = {}
                            try { r = JSON.parse(json) } catch (e) {}
                            if (r.componentUrl) { root.bodyLoop = Object.assign({}, l, { url: r.componentUrl, description: r.description || "", linking: false }); root.docLinks = [r.componentUrl]; root.markDirty() }
                            else root.bodyLoop = Object.assign({}, l, { linking: false })
                        }
                    }
                    Rectangle {
                        id: strip
                        x: 0.67; y: 6.67 + edBox.chipsH + edBox.area; width: parent.width - 1.34
                        // (The formatting buttons' rows, one unless a narrow window wraps them.)
                        height: 46.5 + (root.formatOpen ? fmtBar.height + 8 : 0)
                        radius: 4; color: theme.inputFilled
                        Item { id: oFmtSlot; visible: root.formatOpen; x: 7; y: 8; width: parent.width - 14; height: fmtBar.height }
                        Row {
                            x: 7; y: (root.formatOpen ? fmtBar.height + 8 : 0) + 8.5; spacing: 4
                            // Attach ▾ (Outlook's "Attach from": Browse this
                            // computer, OneDrive, Upload and share).
                            OutlookToolButton {
                                id: attachBtn
                                icon: "attach-20"; chevron: true; tip: qsTr("Attach"); checked: attachMenu.opened
                                onClicked: attachMenu.open()
                                MenuPopup {
                                    id: attachMenu
                                    y: -height - 2
                                    header: Component { Text { leftPadding: 8; topPadding: 6; bottomPadding: 6; text: qsTr("Attach from"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.textStrong } }
                                    items: [{ label: qsTr("Browse this computer"), icon: "folder-20" }, { label: qsTr("OneDrive"), icon: "onedrive-color" },
                                            { label: qsTr("Upload and share"), icon: "cloud-arrow-up-20" }]
                                    onPicked: i => { if (i === 0) attachDialog.open(); else if (i === 1) root.pickOneDrive(); else uploadFileDialog.open() }
                                }
                            }
                            OutlookToolButton { icon: "image-20"; tip: qsTr("Insert pictures inline"); onClicked: pictureDialog.open() }
                            OutlookToolButton { icon: "sticker-20"; glyph: 22; iconColor: theme.brand; checked: root.sidePane === "graphics"; tip: qsTr("Insert emoji, images and stickers."); onClicked: root.sidePane = root.sidePane === "graphics" ? "" : "graphics" }
                            OutlookToolButton { icon: "text-edit-style-20"; checked: root.formatOpen; tip: qsTr("Show formatting options"); onClicked: root.formatOpen = !root.formatOpen }
                            OutlookToolButton { icon: "text-proofing-tools-20"; tip: qsTr("Editor"); onClicked: editorSettings.open() }
                            OutlookToolButton { icon: "loop-page-20"; iconColor: theme.brand; tip: qsTr("Insert Loop component"); onClicked: root.insertBodyLoop() }
                            OutlookToolButton { icon: "accessibility-checkmark-20"; checked: root.sidePane === "accessibility"; tip: qsTr("Check for accessibility issues"); onClicked: { root.sidePane = "accessibility"; accessibilityPane.check() } }
                        }
                    }
                }
                FluentIcon { visible: root.outlookEdit; x: 18; y: agendaBtn.y + 2; name: "notepad-20"; size: 20; color: theme.textSecondary }
                Rectangle {
                    id: agendaBtn
                    visible: root.outlookEdit
                    x: 52; y: edBox.y + edBox.height + 20; width: parent.width - 64; height: 40; radius: 4
                    color: agendaHover2.hovered ? theme.rowHover : theme.surface
                    border.width: 0.67; border.color: theme.pick("#BDBDBD", "#666666", "#FFFFFF")
                    Text { x: 16.67; y: 8.67; height: 22.67; verticalAlignment: Text.AlignVCenter; text: qsTr("Add an agenda"); font.family: theme.font; font.pixelSize: 14; color: theme.onFill(agendaBtn, theme.textStrong) }
                    HoverHandler { id: agendaHover2; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { editor.forceActiveFocus(); editor.cursorPosition = editor.length; editor.insert(editor.length, "<p><b>" + qsTr("Agenda") + "</b></p><ul><li></li></ul>"); root.markDirty() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Add an agenda")
                }
            }
        }
    }

    // ── Scheduling Assistant: everyone's availability for the slot ──
    Item {
        visible: root.tab === "Scheduling Assistant"
        anchors { top: bar.bottom; bottom: parent.bottom; left: parent.left }
        width: scroller.width
        Column {
            x: 32; y: 22
            spacing: 10
            Text {
                textFormat: Text.PlainText
                text: root.allDay ? theme.fmtDate(root.startAt, "dddd, MMMM d") + " · " + qsTr("All day")
                    : theme.fmtDate(root.startAt, "dddd, MMMM d") + " · " + root.fmtTime(root.startAt) + " - " + root.fmtTime(root.endAt)
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text
            }
            Repeater {
                model: [{ name: root.me.name || qsTr("You"), address: root.me.mail || "", role: qsTr("Organizer") }]
                    .concat(root.required.map(p => ({ name: p.name, address: p.address, role: qsTr("Required") })))
                    .concat(root.optional.map(p => ({ name: p.name, address: p.address, role: qsTr("Optional") })))
                Row {
                    required property var modelData
                    spacing: 12
                    Avatar { size: 32; name: parent.modelData.name }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Text { textFormat: Text.PlainText; text: parent.parent.modelData.name; font.family: theme.font; font.pixelSize: 14; color: theme.text }
                        Text { textFormat: Text.PlainText; text: parent.parent.modelData.role; font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 160
                        readonly property string a: root.availability(parent.modelData.address)
                        textFormat: Text.PlainText
                        text: root.availabilityText(a) || qsTr("Unknown")
                        font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: root.availabilityColor(a)
                    }
                }
            }
        }
    }

    // Graphics / Accessibility checker in Tracking's place (Outlook's
    // flex pane: the same 351 wide card); on a page narrower than 1000
    // (the event window over a narrow calendar) over the details card, as
    // Tracking is there.
    OutlookFormPane {
        id: formPane
        z: 4
        visible: root.outlookEdit && root.sidePane !== ""
        mode: root.sidePane || "graphics"
        form: root
        editor: editor
        x: root.width - 16 - 351
        y: header.height + 58
        height: Math.min(510, root.height - y - 16)
        onClosed: root.sidePane = ""
    }
    property alias graphicsPane: formPane
    property alias accessibilityPane: formPane

    // ── your channel meeting's meeting tabs ─────────────────────────
    // (Teams' form shows them in its own window, under the header: the
    // meeting's Recap, its attendance report, its whiteboard, breakout
    // rooms and Q&A, for the meeting its channel post holds.)
    readonly property string organizerOid: String((detail && detail.teams_organizer && detail.teams_organizer.mri) || (mode === "edit" ? me.mri || "" : "")).replace(/^8:orgid:/, "")
    // (Another meeting's: its chat, from its Teams properties, else its
    // join link.)
    readonly property string meetingThread: event.channel_id || (detail && detail.teams_thread) || MeetingJoin.joinThread(event.join_url)
    readonly property string meetingMessage: event.channel_message_id || ""
    /// Teams' meeting id for apps: base64 "0#<thread>#<post>".
    readonly property string meetingIdB64: meetingThread ? Qt.btoa("0#" + meetingThread + "#" + (meetingMessage || "0")) : ""
    function newGuid() {
        return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, c => { var r = Math.random() * 16 | 0; return (c === "x" ? r : (r & 3 | 8)).toString(16) })
    }
    function qnaUrl() {
        return "https://web.yammer.com/teamsmeeting/teams-meeting/" + Qt.btoa(JSON.stringify({ _type: "TeamsMeeting", id: meetingIdB64 }))
            + "?client=teams&qnaAppType=native&meetingTenantId=" + encodeURIComponent(backend.tenantId() || "")
            + "&entryPoint=meetingDetailsTab&appSessionId=" + newGuid()
    }
    function whiteboardUrl() {
        return "https://app.whiteboard.microsoft.com/meeting?embed=1&meetingTitle=" + encodeURIComponent(event.subject || "").replace(/%20/g, "+")
            + "&tabStartTime=" + Date.now() + "&correlationId=" + newGuid() + "&culture=en-us&enableReactApp=1"
            + "&isInitiator=" + (organizerOid === backend.userOid ? 1 : 0) + "&isEduUser=0&meetingId=" + encodeURIComponent(meetingIdB64)
            + "&teamsEnvV2=prod&client=TeamsModern&userRole=Member&isEU=false&userId=" + encodeURIComponent(backend.userOid)
            + "&userTenantId=" + encodeURIComponent(backend.tenantId() || "") + "&isNAAEnabled=true"
    }
    // An added app tab's page (its app's content page, hosted as a
    // channel's app tab is, for the meeting's channel).
    Loader {
        id: hostedTabPage
        // (Its address too: Settings may point the tab elsewhere, and
        // the page is then framed afresh at its new address.)
        readonly property string key: root.hostedAddedTab ? root.tabHome + "|" + root.hostedAddedTab.id + "|" + root.hostedAddedTab.content_template + "|" + root.hostedAddedTab.entity_id : ""
        property var shown: null
        onKeyChanged: { active = false; shown = root.hostedAddedTab; active = !!key }
        active: false
        visible: active
        z: 10
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: WebApp {
            showHeader: false; teamsHost: true
            // (The tab's address must be the app's own, TASK-0574.)
            validFirst: true
            appName: hostedTabPage.shown.name; appId: hostedTabPage.shown.app_id
            hostContext: ({ entityId: hostedTabPage.shown.entity_id, subEntityId: "" })
            // (the post: the app sees its channel and team, and its
            // settings are saved on the post)
            hostThread: root.tabHome; hostTeamThread: root.teamThread; hostTabId: hostedTabPage.shown.id
            location: root.event.subject || ""
            homeTemplate: hostedTabPage.shown.content_template
            // The app set its tab up: the post's tabs read again.
            onHostEvent: (name, json) => { if (name === "tabSaved") root.loadAddedTabs() }
        }
    }
    MeetingTabDialog { id: meetingTabDialog; onAbout: t => meetingTabAbout.start(t) }
    TabAboutDialog { id: meetingTabAbout }
    Rectangle {
        id: meetingTabPage
        visible: (root.meetingTabs || root.inviteTabs) && ["Shared", "Recap", "Attendance", "Meeting Whiteboard", "Breakout rooms", "Q&A"].indexOf(root.tab) >= 0
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        z: 10
        color: theme.surface
        // (An invitation's Shared: what its chat shared, as a chat's Shared
        // tab lists it.)
        Loader {
            anchors.fill: parent
            active: meetingTabPage.visible && root.tab === "Shared" && !!root.meetingThread
            sourceComponent: ChatSharedTab {
                ui: theme; mainApi: backend; filesApi: filesBackend; chatApi: chatBackend
                chatId: root.meetingThread
                canUpload: false
                shown: true
                onGoToMessage: id => root.openChatAt(root.meetingThread, id)
                onOpenImages: (list, i, m) => root.openImages(list, i, m)
            }
        }
        Loader {
            anchors.fill: parent
            active: meetingTabPage.visible && root.tab === "Recap"
            sourceComponent: RecapTab {
                meeting: true
                when: theme.fmtDate(root.startAt, "dddd, MMMM d, yyyy") + " " + root.fmtTime(root.startAt) + " -  " + root.fmtTime(root.endAt)
                // (the organizer's page lists the meeting's Attendance file)
                hasAttendance: root.mode === "edit"
                onOpenAttendance: root.tab = "Attendance"
            }
        }
        Loader {
            anchors.fill: parent
            active: meetingTabPage.visible && root.tab === "Attendance" && !!root.organizerOid
            sourceComponent: AttendanceView { thread: root.meetingThread; organizer: root.organizerOid; message: root.meetingMessage }
        }
        Loader {
            anchors.fill: parent
            active: meetingTabPage.visible && root.tab === "Breakout rooms" && !!root.organizerOid
            sourceComponent: BreakoutTab { thread: root.meetingThread + (root.meetingMessage ? ";messageid=" + root.meetingMessage : ""); organizer: root.organizerOid }
        }
        Loader {
            id: qnaPage
            property string url: ""
            anchors.fill: parent
            active: meetingTabPage.visible && root.tab === "Q&A"
            // (each time: the form is reused for other meetings)
            onActiveChanged: if (active) url = root.qnaUrl()
            sourceComponent: WebApp { showHeader: false; appName: "Q&A"; appId: "5db56dd0-534d-467b-aeda-d622bee2574a"; location: root.event.subject || ""; home: qnaPage.url
                teamsHost: true; deepNaa: false; hostThread: root.meetingThread; hostContext: ({ entityId: "", subEntityId: "" }) }
        }
        Loader {
            id: whiteboardPage
            property string url: ""
            anchors.fill: parent
            // (once the organizer is known: the board goes by them)
            active: meetingTabPage.visible && root.tab === "Meeting Whiteboard" && !!root.organizerOid
            onActiveChanged: if (active) url = root.whiteboardUrl()
            sourceComponent: WebApp { showHeader: false; appName: "Whiteboard"; appId: "95de633a-083e-42f5-b444-a4295d8e9314"; location: root.event.subject || ""; home: whiteboardPage.url
                teamsHost: true; deepNaa: false; frameContext: "meetingStage"; hostThread: root.meetingThread; hostContext: ({ entityId: "", subEntityId: "" })
                // (the channel post holds the meeting: its board goes by it)
                meetingBoard: ({ organizer: root.organizerOid, message: root.meetingMessage, title: root.event.subject || "", params: {
                    tabStart: Date.now(), correlation: root.newGuid(), initiator: root.organizerOid === backend.userOid, meetingId: root.meetingIdB64,
                    user: backend.userOid, tenant: backend.tenantId() || "" } }) }
        }
    }

    // ── Options / Tracking pane ─────────────────────────────────────
    Item {
        id: optionsPane
        // (Teams for personal use's form has its Meeting options button
        // instead.)
        visible: (root.width >= 1000 ? !root.outlookPage || root.paneOpen : root.outlookPage && root.narrowPane) && !backend.personalAccount
        // (The page beside Activity's: 234 wide, Teams 26334 with a 1112
        // px page, cal34.)
        x: root.outlookPage ? (root.paneShown ? root.width - 16 - 351 : root.width - 56) : root.paneShown ? root.width - (root.teamsPage ? 234 : 368) : root.width - 56
        anchors { top: header.bottom; bottom: parent.bottom; topMargin: root.outlookPage ? 58 : 0; bottomMargin: root.outlookPage ? 16 : 0 }
        width: root.outlookPage && root.paneShown ? 351 : root.width - x
        // (Outlook's Tracking pane: a white card, radius 8; "Tracking"
        // 16/600 15 in, a #F0F0F0 line 52 down.)
        FluentSurface { visible: root.outlookPage && root.paneShown; anchors.fill: parent; depth: 2; radius: 8; color: root.pageCardHcBlack; borderColor: "transparent" }
        Rectangle { visible: root.outlookPage && root.paneShown; y: 52; width: parent.width; height: root.th.tableBorder; color: theme.pick("#F0F0F0", "#141414", "#5C5C5C") }
        Rectangle { visible: !root.outlookPage; width: 1; height: parent.height; color: theme.dividerSoft }
        Text {
            visible: root.paneShown
            x: root.outlookPage ? 15 : 18; y: root.outlookPage ? 10 : root.existing ? 12 : 10
            height: root.outlookPage ? 31 : implicitHeight; verticalAlignment: Text.AlignVCenter
            text: root.existing ? qsTr("Tracking") : qsTr("Options")
            font.family: theme.font; font.pixelSize: root.outlookPage ? 16 : root.existing ? 18 : 14; font.weight: Font.DemiBold; color: root.outlookPage ? theme.textSecondary : theme.text
        }
        // Outlook's More options: Search attendees, Sort A to Z / Z to A;
        // Copy attendee names, Copy all tracking information, Download as
        // CSV.
        Rectangle {
            id: trackMore
            visible: root.outlookPage
            x: 264; y: 10; width: 32; height: 31.33; radius: 4
            color: trackMoreHover.hovered ? theme.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: theme.onFill(trackMore, theme.textStrong) }
            HoverHandler { id: trackMoreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: trackMoreMenu.open() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More options")
            MenuPopup {
                id: trackMoreMenu
                y: trackMore.height + 1
                items: [{ label: qsTr("Search attendees"), icon: "search-16" }, { label: qsTr("Sort attendees A to Z"), icon: "text-sort-ascending-16" }, { label: qsTr("Sort attendees Z to A"), icon: "text-sort-descending-16" },
                        { separator: true }, { label: qsTr("Copy attendee names"), icon: "copy-20" }, { label: qsTr("Copy all tracking information"), icon: "copy-20" }, { label: qsTr("Download as CSV"), icon: "copy-20" }]
                onPicked: i => root.trackAct(i)
            }
        }
        Rectangle {
            id: hcFill2
            anchors.right: parent.right; anchors.rightMargin: root.outlookPage ? 15 : 24; y: root.outlookPage ? 10 : 8
            width: 32; height: root.outlookPage ? 31 : 24; radius: 4
            color: collapseHover.hovered ? theme.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: root.outlookPage ? "panel-right-contract-20" : root.paneShown ? "panel-right-20" : "panel-right-expand-20"; size: 20; color: theme.onFill(hcFill2, root.outlookPage ? theme.textStrong : theme.textSecondary) }
            HoverHandler { id: collapseHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.togglePane() }
            Accessible.role: Accessible.Button
            Accessible.name: (root.existing ? qsTr("Tracking") : qsTr("Options")) + ", " + (root.paneShown ? qsTr("Visible", "calendar:k6nd3g73t") : qsTr("Hidden", "calendar:k3fucthaz"))
        }
        // Options
        Column {
            visible: root.paneShown && !root.existing
            x: 18; y: 59
            spacing: 4
            // A virtual appointment's options (its template's): Who can
            // present, Record and transcribe automatically, Meeting chat.
            Text { visible: root.virtualAppointment && root.vaOptionsSettable; text: qsTr("Who can present"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
            PaneDropdown {
                visible: root.virtualAppointment && root.vaOptionsSettable
                value: root.vaPresenters
                options: [["Only organizers and co-organizers", qsTr("Only organizers and co-organizers")], ["Specific people", qsTr("Specific people")], ["People in my org and guests", qsTr("People in my org and guests")], ["Everyone", qsTr("Everyone")]]
                accessible: qsTr("Who can present")
                onChosen: v => root.vaPresenters = v
            }
            Item { visible: root.virtualAppointment && root.vaOptionsSettable; width: 1; height: 12 }
            Row {
                visible: !root.virtualAppointment && root.meetingOptionsOffered
                spacing: 2
                Text { text: qsTr("Who can bypass the lobby?"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "info-16"; size: 16; color: theme.textSecondary
                    Accessible.role: Accessible.StaticText
                    Accessible.name: qsTr("Who can bypass the lobby?", "calendar:kcogvhd7i") + ". " + qsTr("More information") }
            }
            PaneDropdown {
                id: lobbyDrop
                objectName: "lobbyBypassDropdown"
                visible: !root.virtualAppointment && root.meetingOptionsOffered
                value: root.lobbyBypass
                options: [[PaneOptions.ORG_DEFAULT, qsTr("Organization default")], ["Only organizers and co-organizers", qsTr("Only organizers and co-organizers")], ["People who were invited", qsTr("People who were invited")], ["People in my org", qsTr("People in my org")],
                    ["People in my org and guests", qsTr("People in my org and guests")], ["Everyone", qsTr("Everyone")]]
                accessible: qsTr("Who can bypass the lobby?")
                onChosen: v => { root.lobbyBypass = v; root.pickOption("AutoAdmittedUsers", PaneOptions.lobbyValue(v)) }
            }
            Item { visible: !root.virtualAppointment && root.meetingOptionsOffered; width: 1; height: 12 }
            Text { visible: root.meetingOptionsOffered; text: qsTr("Record and transcribe automatically"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
            PaneDropdown {
                id: recordDrop
                objectName: "recordAutoDropdown"
                visible: root.meetingOptionsOffered
                value: root.recordAuto
                options: [[PaneOptions.ORG_DEFAULT, qsTr("Organization default")], ["Off", qsTr("Off")], ["On", qsTr("On", "calling:kar4y63pl")]]
                accessible: qsTr("Record and transcribe automatically")
                onChosen: v => { root.recordAuto = v; root.pickOption("AutoRecordAndTranscribeMode", PaneOptions.recordValue(v)) }
            }
            Item { visible: root.virtualAppointment && root.vaOptionsSettable; width: 1; height: 12 }
            Text { visible: root.virtualAppointment && root.vaOptionsSettable; text: qsTr("Meeting chat"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
            PaneDropdown {
                visible: root.virtualAppointment && root.vaOptionsSettable
                value: root.vaChat
                options: [["On", qsTr("On", "calling:kar4y63pl")], ["In-meeting only", qsTr("In meeting only")], ["Off", qsTr("Off")]]
                accessible: qsTr("Meeting chat")
                onChosen: v => root.vaChat = v
            }
            // (Teams' More options link isn't here: it would open the new
            // meeting's options, which don't exist before it's made.)
        }
        // Outlook's Tracking (winpc, 2026-11-24): "Organizer" (14/600
        // #707070, 30.67 tall, 12 in) 52 down; the organizer (32 px
        // picture at 12, the name 14 #424242 at 52, "Sent on …" 12 #616161
        // 18 under it) in a 47.67 row with a #F0F0F0 line; "Attendees";
        // an invitation's "You didn't respond" (12 #707070, 28.35); then
        // each answer's group ("Didn't respond: 2", 12/600 #707070 at 24
        // after a 12 px ▾, 40 tall) and its people (14 in, 44 apart,
        // "Required"/"Optional" under the name).
        Flickable {
            id: oTrack
            visible: root.paneShown && root.outlookPage
            y: 52; width: parent.width; height: parent.height - y
            contentHeight: oTrackCol.height + 12
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: oTrackCol
                width: parent.width
                Rectangle {
                    visible: root.trackSearching
                    x: 12; width: parent.width - 24; height: visible ? 32 : 0; radius: 4
                    color: theme.surface; border.width: 0.67; border.color: theme.stroke
                    TextInput {
                        id: trackSearch
                        x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                        font.family: theme.font; font.pixelSize: 14; color: theme.text; clip: true
                        onTextEdited: root.trackQuery = text
                        Accessible.name: qsTr("Search attendees")
                        Text { visible: !trackSearch.text; text: qsTr("Search attendees"); color: theme.textSecondary; font: trackSearch.font }
                    }
                }
                // (Its headings, groups and their chevrons #707070 / #999999 /
                // #999999: Teams 26334, cal34.)
                Item {
                    width: parent.width; height: 30.67
                    Text { x: 12; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Organizer"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.pick("#707070", "#999999", "#999999") }
                }
                Item { width: 1; height: 12 }
                Item {
                    width: parent.width; height: 47.67
                    // (Pictures by address, as Teams 26334's Tracking pane.)
                    Avatar { x: 12; y: 8; size: 32; name: root.event.organizer || root.me.name || ""; colorful: true
                             photoId: root.event.organizer_address ? "mail:" + root.event.organizer_address : root.event.is_organizer !== false ? "me" : "" }
                    Text { x: 52; y: 7; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.event.organizer || root.me.name || ""; font.family: theme.font; font.pixelSize: 14; color: theme.textStrong }
                    Text {
                        visible: !!root.sentAt
                        x: 52; y: 25; height: 16; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: root.sentAt ? qsTr("Sent on %1 at %2").arg(theme.fmtDate(root.sentAt, "dddd, M/d/yyyy")).arg(root.fmtTime(root.sentAt)) : ""
                        font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary
                    }
                    Rectangle { y: 47; width: parent.width; height: root.th.tableBorder; color: theme.pick("#F0F0F0", "#141414", "#5C5C5C") }
                }
                Item {
                    width: parent.width; height: 30.67
                    Text { x: 12; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Attendees"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.pick("#707070", "#999999", "#999999") }
                }
                Item { width: 1; height: 10 }
                Item {
                    visible: root.outlookRead
                    width: parent.width; height: visible ? 28.35 + 12 : 0
                    Text {
                        x: 12; height: 28.35; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: ({ accepted: qsTr("You accepted"), tentativelyAccepted: qsTr("You tentatively accepted"), declined: qsTr("You declined"), following: qsTr("You're following") })[root.event.response] || qsTr("You didn't respond")
                        font.family: theme.font; font.pixelSize: 12; color: theme.pick("#707070", "#ADADAD", "#FFFFFF")
                    }
                }
                Repeater {
                    model: [
                        { key: "accepted", label: qsTr("Accepted") },
                        { key: "tentativelyAccepted", label: qsTr("Tentative") },
                        { key: "declined", label: qsTr("Declined") },
                        { key: "following", label: qsTr("Following") },
                        { key: "none", label: qsTr("Didn't respond") }
                    ]
                    Column {
                        id: ogroup
                        required property var modelData
                        readonly property var members: root.trackList.concat(root.trackRoomList).filter(p => root.responseKey(p.response) === modelData.key)
                        property bool open: true
                        visible: members.length > 0
                        width: parent.width
                        Item {
                            width: parent.width; height: 40
                            FluentIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; name: ogroup.open ? "chevron-down-12" : "chevron-right-12"; size: 12; color: theme.pick("#707070", "#999999", "#999999") }
                            Text { x: 24; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("%1: %2").arg(ogroup.modelData.label).arg(ogroup.members.length); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.pick("#707070", "#999999", "#999999") }
                            TapHandler { onTapped: ogroup.open = !ogroup.open }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("%1: %2").arg(ogroup.modelData.label).arg(ogroup.members.length)
                        }
                        Item { visible: ogroup.open; width: 1; height: 6 }
                        Repeater {
                            model: ogroup.open ? ogroup.members : []
                            Item {
                                id: oPerson
                                required property var modelData
                                width: parent.width; height: 44
                                readonly property bool room: oPerson.modelData.kind === "resource"
                                Avatar { visible: !oPerson.room; x: 14; y: 1; size: 32; name: oPerson.modelData.name || oPerson.modelData.address; colorful: true; photoId: oPerson.modelData.address ? "mail:" + oPerson.modelData.address : "" }
                                // (A room: its door on a circle, its name alone
                                // beside it, level with the circle's top: cal34.)
                                Rectangle {
                                    visible: oPerson.room
                                    x: 14; y: 1; width: 32; height: 32; radius: 16; color: oPerson.modelData.ring || "transparent"
                                    FluentIcon { anchors.centerIn: parent; name: "door-20"; size: 20; color: oPerson.modelData.door || "transparent" }
                                }
                                Text { x: 54; y: oPerson.room ? 1 : 0; height: oPerson.room ? 19 : 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: oPerson.modelData.name || oPerson.modelData.address; font.family: theme.font; font.pixelSize: 14
                                       color: oPerson.modelData.ink || theme.textStrong }
                                Text { visible: !oPerson.room; x: 54; y: 18; height: 16; verticalAlignment: Text.AlignVCenter; text: oPerson.modelData.kind === "optional" ? qsTr("Optional") : qsTr("Required"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                                Accessible.role: oPerson.room ? Accessible.StaticText : Accessible.Button
                                Accessible.name: oPerson.room ? (oPerson.modelData.name || oPerson.modelData.address) + ", " + oPerson.modelData.status
                                    : qsTr("Open Profile Card for %1, Status: %2").arg(oPerson.modelData.name || oPerson.modelData.address).arg(oPerson.modelData.kind === "optional" ? qsTr("Optional") : qsTr("Required"))
                            }
                        }
                    }
                }
            }
        }
        // Tracking (Teams' form: calv2-sf-tracking-view, measured on winpc
        // 2026-11-29, from the pane's edge): the organizer (the 32 px
        // picture at 25, 22 down; the name 14/16 #424242 at 69 and
        // "Organizer" 12/16 #616161 under it); a #F0F0F0 line at 13, 71
        // down; then the required people (no heading), "Optional" and
        // "Rooms" (12/600 #242424 at 23), each person in a 55 tall row
        // (the picture at 35, the name at 79, their answer under it:
        // Accepted #237B4B, Declined #C4314B, else #616161), ordered by
        // answer as Teams sorts them.
        Flickable {
            visible: root.paneShown && root.existing && !root.outlookPage
            y: 40; width: parent.width; height: parent.height - y
            contentHeight: tracking.height + 12
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: tracking
                width: parent.width
                Item {
                    width: parent.width; height: 71
                    Avatar { x: 25; y: 22; size: 32; name: root.organizerName }
                    Text { x: 69; y: 21; height: 18.67; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.organizerName; font.family: theme.font; font.pixelSize: 14; color: theme.textStrong }
                    Text { x: 69; y: 39.5; height: 16; verticalAlignment: Text.AlignVCenter; text: qsTr("Organizer"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                    Accessible.role: Accessible.StaticText
                    Accessible.name: root.organizerName + ", " + qsTr("Organizer")
                }
                Rectangle { x: 13; width: parent.width - 26; height: root.th.tableBorder; color: theme.pick("#F0F0F0", "#141414", "#5C5C5C") }
                Repeater {
                    model: [
                        { title: "", people: root.trackSorted(root.trackPeople.filter(p => p.kind !== "optional")) },
                        { title: qsTr("Optional", "calendar:k3udpyy3u"), people: root.trackSorted(root.trackPeople.filter(p => p.kind === "optional")) },
                        { title: qsTr("Rooms"), people: root.trackSorted(root.trackRooms) }
                    ]
                    Column {
                        id: tgroup
                        required property var modelData
                        visible: modelData.people.length > 0
                        width: parent.width
                        Item {
                            visible: !!tgroup.modelData.title
                            width: parent.width; height: visible ? 33.14 : 0
                            Text { x: 23; y: 15; height: 18.14; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: tgroup.modelData.title; font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.text }
                        }
                        Repeater {
                            model: tgroup.modelData.people
                            Item {
                                id: tperson
                                required property var modelData
                                readonly property string answer: root.trackAnswer(modelData.response)
                                width: parent.width; height: 55
                                Avatar { visible: tperson.modelData.kind !== "resource"; x: 35; y: 14; size: 32; name: tperson.modelData.name || tperson.modelData.address }
                                // (a room: its glyph, as Teams' Rooms list draws it)
                                FluentIcon { visible: tperson.modelData.kind === "resource"; x: 41; y: 20; name: "conference-room-20"; size: 20; color: theme.textStrong }
                                Text { x: 79; y: 13.17; height: 18.67; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: tperson.modelData.name || tperson.modelData.address; font.family: theme.font; font.pixelSize: 14; color: theme.textStrong }
                                Text { x: 79; y: 31.5; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: tperson.answer; font.family: theme.font; font.pixelSize: 12
                                       color: tperson.modelData.response === "accepted" ? theme.hc("#237B4B", "#3FF23F") : tperson.modelData.response === "declined" ? theme.hc("#C4314B", "#FFFFFF") : theme.textSecondary }
                                Accessible.role: Accessible.StaticText
                                Accessible.name: (tperson.modelData.name || tperson.modelData.address) + " " + tperson.answer
                            }
                        }
                    }
                }
            }
        }
    }
    readonly property var trackPeople: ((detail && detail.attendees) || event.attendees || [])
        // (Teams' channel event page lists who set the meeting up only as
        // its organizer; Outlook's form among the attendees too.)
        .filter(a => a.kind !== "resource" && [event.organizer_address, event.group_address, !outlookPage && detail && detail.teams_organizer ? detail.teams_organizer.address : ""]
            .every(x => (a.address || "").toLowerCase() !== (x || "").toLowerCase()))
    /// The rooms Tracking lists (Teams': the rooms among the places), with
    /// their answers.
    readonly property var trackRooms: places.filter(p => p.room).map(p => {
        var a = ((detail && detail.attendees) || event.attendees || []).find(x => (x.address || "").toLowerCase() === p.address.toLowerCase())
        return { name: p.name, address: p.address, response: a ? a.response : "", kind: "resource" }
    })
    /// Teams' Tracking order: accepted, tentative, declined, no response,
    /// unknown.
    function trackSorted(list) {
        const rank = r => ({ accepted: 2, tentativelyAccepted: 3, declined: 4, notResponded: 5, none: 5 })[r] || 6
        return list.map((p, i) => ({ p: p, i: i })).sort((a, b) => rank(a.p.response) - rank(b.p.response) || a.i - b.i).map(x => x.p)
    }
    /// An answer as Teams' Tracking words it (Graph's "none" is no answer
    /// yet too: "No response", cal32).
    function trackAnswer(r) {
        return ({ accepted: qsTr("Accepted"), tentativelyAccepted: qsTr("Tentative"), declined: qsTr("Declined"), notResponded: qsTr("No response", "calendar:k65z5m1zz"),
                  none: qsTr("No response", "calendar:k65z5m1zz") })[r] || qsTr("Unknown")
    }
    function responseKey(r) { return ["accepted", "tentativelyAccepted", "declined", "following"].indexOf(r) >= 0 ? r : "none" }
    /// Tracking's people as Outlook lists them (searched, sorted).
    readonly property var trackList: {
        const q = trackQuery.trim().toLowerCase()
        let l = trackPeople.filter(p => !q || (p.name || "").toLowerCase().indexOf(q) >= 0 || (p.address || "").toLowerCase().indexOf(q) >= 0)
        if (trackSort) l = l.slice().sort((a, b) => trackSort * (a.name || a.address || "").localeCompare(b.name || b.address || ""))
        return l
    }
    /// The rooms Outlook's Tracking lists with the people, under their
    /// answers (Teams 26304 on testpc2, cal30: "Accepted: 1", OST Test
    /// Room), searched alike.
    /// (Each with its picture's colours, its name's and its answer's words,
    /// for the row: Teams 26334, cal34, a 20 px door on #5B5FC7 / #7F85F5 /
    /// #FFF200, white / #242424 / black; the name #616161 / #ADADAD / white.)
    readonly property var trackRoomList: {
        const q = trackQuery.trim().toLowerCase()
        return trackRooms.filter(p => !q || (p.name || "").toLowerCase().indexOf(q) >= 0 || (p.address || "").toLowerCase().indexOf(q) >= 0)
            .map(p => Object.assign({}, p, { ring: th.pick("#5B5FC7", "#7F85F5", "#FFF200"), door: th.pick("#FFFFFF", "#242424", "#000000"),
                                            ink: th.pick("#616161", "#ADADAD", "#FFFFFF"), status: trackStatus(p) }))
    }
    /// When the invitation went out (Outlook's "Sent on …"; the event's
    /// createdDateTime).
    readonly property var sentAt: detail && detail.created ? new Date(detail.created) : null
    function trackStatus(p) { return ({ accepted: qsTr("Accepted"), tentativelyAccepted: qsTr("Tentative"), declined: qsTr("Declined"), following: qsTr("Following") })[p.response] || qsTr("Didn't respond") }
    function trackAct(i) {
        if (i === 0) { trackSearching = !trackSearching; trackQuery = ""; if (trackSearching) trackSearch.forceActiveFocus() }
        else if (i === 1) trackSort = 1
        else if (i === 2) trackSort = -1
        else if (i === 4) backend.copyText(trackList.map(p => p.name || p.address).join("; "))
        else if (i === 5) backend.copyText([qsTr("Organizer") + "\t" + (event.organizer || "")]
            .concat(trackList.map(p => (p.name || p.address) + "\t" + (p.kind === "optional" ? qsTr("Optional") : qsTr("Required")) + "\t" + trackStatus(p))).join("\n"))
        else if (i === 6) root.command("csv:" + JSON.stringify([[qsTr("Name"), qsTr("Attendance"), qsTr("Response")], [event.organizer || "", qsTr("Meeting organizer"), qsTr("None")]]
            .concat(trackList.map(p => [p.name || p.address, p.kind === "optional" ? qsTr("Optional attendee") : qsTr("Required attendee"), trackStatus(p)]))))
    }


    // ── behaviour ───────────────────────────────────────────────────
    /// Where a field's last row of chips ends (its input fills the rest).
    function rowEndIn(flow, input) {
        let y = 0, end = 0
        for (const c of flow.children) {
            if (c === input || !c.visible || c.width <= 0 || c.height <= 0) continue
            if (c.y > y) { y = c.y; end = 0 }
            if (c.y === y) end = Math.max(end, c.x + c.width)
        }
        return end
    }
    /// A place chip's second line: a room's free/busy, else "Unknown"
    /// (Teams' form has no free/busy for a typed place).
    function placeStatus(p) { return (p.room ? availabilityText(chipAvailability(p)) : "") || qsTr("Unknown") }
    function commitLocation() {
        const t = locationInput.text.trim()
        if (!t) return
        // (Teams' form adds a chip for each place typed; Outlook's has one
        // typed place, its rooms' chips staying.)
        if (outlookPage) setPlaces(outlookRooms.concat([{ name: t, address: "", room: false }]))
        else setPlaces(places.concat([{ name: t, address: "", room: false }]))
        locationInput.text = ""; markDirty()
    }
    function removePlace(i) {
        // (Removed before the rooms are known: a room of that name stays
        // off when they come in.)
        if (!roomsKnown && places[i]) removedPlaces = removedPlaces.concat([places[i].name.trim().toLowerCase()])
        setPlaces(places.filter((_, j) => j !== i)); markDirty()
    }
    function wrapSelection(open, close) {
        const s = editor.selectionStart, e = editor.selectionEnd
        if (s === e) { if (open.indexOf("<li>") >= 0) { editor.insert(s, open + close); markDirty() } return }
        const t = theme.esc(editor.getText(s, e))
        editor.remove(s, e)
        editor.insert(s, open + t + close)
        markDirty()
    }
    function insertLink() {
        const s = editor.selectionStart, e = editor.selectionEnd
        const t = editor.getText(s, e).trim()
        if (!/^https?:\/\//.test(t)) return
        editor.remove(s, e)
        bodyLinkSet = bodyLink.toString()
        editor.insert(s, "<a href=\"" + theme.esc(t) + "\" style=\"color: " + bodyLinkSet + "\">" + theme.esc(t) + "</a>")
        markDirty()
    }
    function pickRepeat(i) {
        if (i === 0) { if (!seriesScoped) { recurrence = null; markDirty() } return }
        const p = SeriesStart.preset(i, startAt, recurrence)
        if (p) recDialog.openWith(p.unit, p.interval, p.days, p.start, p.end)
    }

    // ── popups ──────────────────────────────────────────────────────
    // People suggestions (444 wide, 56 tall rows).
    Popup {
        id: suggest
        property Item target: null
        property bool optionalField: false
        // (Not `list`: compiled, a property of that name read as empty.)
        readonly property var hits: target ? root.suggestionsFor(target.text, false) : []
        function add(p) { root.addPerson(p, optionalField) }
        function pickFirst(field, opt) {
            const l = root.suggestionsFor(field.text, false)
            if (l.length) add({ address: l[0].mail, name: l[0].name })
            else if (/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(field.text.trim())) add({ address: field.text.trim(), name: field.text.trim() })
            else return
            field.text = ""; close()
        }
        visible: !!target && target.activeFocus && hits.length > 0
        parent: root
        x: target ? target.mapToItem(root, 0, 0).x - 8 : 0
        y: target ? target.mapToItem(root, 0, target.height).y + 4 : 0
        width: 444; padding: 0
        height: hits.length * 56 + 8
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: FluentSurface { depth: 16; radius: 4 }
        contentItem: Column {
            topPadding: 4
            Repeater {
                model: suggest.hits
                Rectangle {
                    id: sugRow
                    required property var modelData
                    required property int index
                    width: 444; height: 56
                    color: sugHover.hovered || index === 0 ? theme.menuHover : "transparent"
                    Avatar { x: 16; anchors.verticalCenter: parent.verticalCenter; size: 32; name: sugRow.modelData.name; photoId: sugRow.modelData.id || "" }
                    Column {
                        x: 60; anchors.verticalCenter: parent.verticalCenter
                        Text { textFormat: Text.PlainText; text: sugRow.modelData.name; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(sugRow, theme.text) }
                        Text { textFormat: Text.PlainText; text: root.alias(sugRow.modelData.mail); font.family: theme.font; font.pixelSize: 12; color: theme.onFill(sugRow, theme.textSecondary) }
                    }
                    HoverHandler { id: sugHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            suggest.add({ address: sugRow.modelData.mail, name: sugRow.modelData.name })
                            if (suggest.target) { suggest.target.text = ""; suggest.target.forceActiveFocus() }
                        }
                    }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: sugRow.modelData.name
                }
            }
        }
    }

    // The channel picker: teams with their matching channels (444 wide).
    Popup {
        id: channelPicker
        readonly property string q: channelInput.text.trim().toLowerCase()
        readonly property var groups: (root.teams || []).map(t => {
            var teamHit = !q || (t.name || "").toLowerCase().indexOf(q) >= 0
            var chans = (t.channels || []).filter(c => teamHit || (c.name || "").toLowerCase().indexOf(q) >= 0)
            return { team: t, channels: chans }
        }).filter(g => g.channels.length > 0)
        readonly property var rows: {
            const out = []
            for (const g of groups) {
                out.push({ header: true, team: g.team })
                if (!root.collapsedTeams[g.team.id]) for (const c of g.channels) out.push({ header: false, team: g.team, channel: c })
            }
            return out
        }
        function show() { if (!root.channel && !root.existing) open() }
        function pickFirst() { const r = rows.find(x => !x.header); if (r) pick(r.team, r.channel) }
        function pick(t, c) {
            root.channel = { teamId: t.id || "", teamName: t.name || "", channelId: c.id || "", channelName: c.name || "" }
            channelInput.text = ""; root.markDirty(); close()
        }
        parent: root
        x: channelBox.mapToItem(root, 0, 0).x
        y: channelBox.mapToItem(root, 0, channelBox.height).y + 2
        width: 444; padding: 0
        height: Math.min(320, rows.length * 28 + (rows.filter(r => r.header).length * 4) + 8)
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: FluentSurface { depth: 16; radius: 4 }
        contentItem: ListView {
            clip: true
            topMargin: 4
            model: channelPicker.rows
            boundsBehavior: Flickable.StopAtBounds
            delegate: Rectangle {
                id: chRow
                required property var modelData
                width: 444; height: modelData.header ? 32 : 28
                color: chHover.hovered ? theme.menuHover : chRow.modelData.header ? theme.pick("#F5F5F5", "#1F1F1F", "#000000") : "transparent"
                Row {
                    visible: chRow.modelData.header
                    x: 8; anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: root.collapsedTeams[chRow.modelData.team.id] ? "chevron-right-12" : "chevron-down-12"; size: 12; color: theme.textStrong }
                    Avatar { anchors.verticalCenter: parent.verticalCenter; size: 20; square: true; squareRadius: 4; name: chRow.modelData.team.name || ""; photoId: "team:" + (chRow.modelData.team.id || "") }
                    Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: chRow.modelData.team.name || ""; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(chRow, theme.text) }
                }
                Text {
                    visible: !chRow.modelData.header
                    x: 56; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: chRow.modelData.channel ? chRow.modelData.channel.name : ""
                    font.family: theme.font; font.pixelSize: 14; color: theme.onFill(chRow, theme.text)
                }
                HoverHandler { id: chHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        if (chRow.modelData.header) {
                            const c = Object.assign({}, root.collapsedTeams)
                            c[chRow.modelData.team.id] = !c[chRow.modelData.team.id]
                            root.collapsedTeams = c
                        } else channelPicker.pick(chRow.modelData.team, chRow.modelData.channel)
                    }
                }
                Accessible.role: chRow.modelData.header ? Accessible.Button : Accessible.ListItem
                Accessible.name: chRow.modelData.header ? (chRow.modelData.team.name || "") : (chRow.modelData.channel ? chRow.modelData.channel.name : "")
            }
        }
    }

    // The time lists: 30-minute steps; the end's starts at the start
    // time and carries the duration.
    Popup {
        id: timeList
        property Item box: null
        property bool isEnd: false
        function show(b, end) {
            box = b; isEnd = end
            const p = b.mapToItem(root, 0, b.height)
            x = p.x; y = p.y + 2
            open()
            list.positionViewAtIndex(Math.max(0, current), ListView.Center)
        }
        readonly property var items: {
            const out = []
            if (isEnd) {
                for (let i = 0; i < 48; i++) {
                    const d = new Date(root.startAt.getTime() + i * 30 * 60000)
                    out.push({ d: d, label: root.fmtTime(d) + (i ? " (" + root.durLabel(i * 30) + ")" : "") })
                }
            } else {
                const base = root.dayStart(root.startAt)
                for (let i = 0; i < 48; i++) {
                    const d = new Date(base.getTime() + i * 30 * 60000)
                    out.push({ d: d, label: root.fmtTime(d) })
                }
            }
            return out
        }
        readonly property int current: {
            const v = isEnd ? root.endAt : root.startAt
            for (let i = 0; i < items.length; i++) if (items[i].d.getTime() === v.getTime()) return i
            return -1
        }
        parent: root
        width: isEnd ? 166 : 110; height: 6 * 32 + 8; padding: 0
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4 }
        contentItem: ListView {
            id: list
            clip: true
            topMargin: 4; bottomMargin: 4
            model: timeList.items
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Rectangle {
                id: tRow
                required property var modelData
                required property int index
                width: timeList.width; height: 32
                color: index === timeList.current ? theme.pick("#EBEBEB", "#383838", "#000000") : tHover.hovered ? theme.menuHover : "transparent"
                Text { x: 16; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: tRow.modelData.label; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(tRow, theme.text) }
                HoverHandler { id: tHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { if (timeList.isEnd) root.setEnd(tRow.modelData.d); else root.setStart(tRow.modelData.d); timeList.close() } }
                Accessible.role: Accessible.ListItem
                Accessible.name: tRow.modelData.label
            }
        }
    }

    // Set recurrence (600 wide). It has no Start of its own: a series starts on the
    // form's Start date, as Teams 26334's panel has one Start date (TASK-1015).
    Popup {
        id: recDialog
        // (No meeting's people: the meeting form you fill in; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 600; padding: 32; topPadding: 26
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        property string unit: "week"
        property int interval: 1
        property var days: []
        property date start: new Date()
        property var end: null
        function openWith(u, n, d, s, e) { unit = u; interval = n; days = d.slice(); start = s; end = e; open() }
        readonly property var draft: root.makeRecurrence(unit, interval, days.length ? days : [start.getDay()], start, end)
        /// The draft as saved: a series' rule as read stays (TASK-1065).
        function kept() { return root.repeatTo(unit, interval, days.length ? days : [start.getDay()], start, end) }
        contentItem: Column {
            spacing: 18
            Text { text: qsTr("Set recurrence"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.Bold; color: theme.text }
            Row {
                spacing: 12
                Text { width: 100; horizontalAlignment: Text.AlignRight; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Repeat every"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
                Rectangle {
                    width: 46; height: 32; radius: 4; color: theme.inputFilled
                    TextInput {
                        anchors.fill: parent; horizontalAlignment: TextInput.AlignHCenter; verticalAlignment: TextInput.AlignVCenter
                        text: String(recDialog.interval)
                        validator: IntValidator { bottom: 1; top: 99 }
                        font.family: theme.font; font.pixelSize: 14; color: theme.text
                        onTextEdited: if (+text > 0) recDialog.interval = +text
                        Accessible.name: qsTr("Repeat every")
                    }
                }
                Rectangle {
                    id: unitBox
                    width: 92; height: 32; radius: 4; color: theme.inputFilled
                    Text { x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ({ day: qsTr("Day"), week: qsTr("Week"), month: qsTr("Month"), year: qsTr("Year") })[recDialog.unit]; font.family: theme.font; font.pixelSize: 14; color: theme.text }
                    FluentIcon { anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 16; color: theme.textSecondary }
                    TapHandler { onTapped: unitMenu.open() }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    Accessible.role: Accessible.ComboBox
                    Accessible.name: qsTr("Repeat unit")
                    MenuPopup {
                        id: unitMenu
                        y: unitBox.height + 2
                        items: [qsTr("Day"), qsTr("Week"), qsTr("Month"), qsTr("Year")].map(l => ({ label: l }))
                        onPicked: i => recDialog.unit = ["day", "week", "month", "year"][i]
                    }
                }
            }
            Row {
                visible: recDialog.unit === "week"
                x: 112; spacing: 5
                Repeater {
                    model: [0, 1, 2, 3, 4, 5, 6].map(i => Qt.locale().dayName(i, Locale.NarrowFormat))
                    Rectangle {
                        id: dayDot
                        required property string modelData
                        required property int index
                        readonly property bool on: recDialog.days.indexOf(index) >= 0
                        width: 32; height: 32; radius: 16
                        color: on ? theme.brandFill : dotHover.hovered ? theme.rowHover : "transparent"
                        Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: dayDot.modelData; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(dayDot, dayDot.on ? "white" : theme.textSecondary) }
                        HoverHandler { id: dotHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: {
                                const d = recDialog.days.slice(), i = d.indexOf(dayDot.index)
                                if (i >= 0) { if (d.length > 1) d.splice(i, 1) } else d.push(dayDot.index)
                                recDialog.days = d.sort()
                            }
                        }
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: root.dayLabels[index]
                        Accessible.checked: on
                    }
                }
            }
            Row {
                spacing: 12
                Text { width: 100; horizontalAlignment: Text.AlignRight; anchors.verticalCenter: parent.verticalCenter; text: qsTr("End"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
                Rectangle {
                    id: endBox
                    width: endText.implicitWidth + 28; height: 32; radius: 4; color: theme.inputFilled
                    Text { id: endText; anchors.centerIn: parent; textFormat: Text.PlainText; text: recDialog.end ? root.fmtDate(recDialog.end) : qsTr("Select date"); font.family: theme.font; font.pixelSize: 14; color: recDialog.end ? theme.text : theme.textSecondary }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: endPicker.openPicker() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("End date")
                    DatePickerField {
                        id: endPicker
                        bare: true; width: endBox.width; height: endBox.height
                        date: recDialog.end || recDialog.start
                        minDate: recDialog.start
                        onPicked: d => recDialog.end = d
                    }
                }
                LinkButton { visible: !!recDialog.end; anchors.verticalCenter: parent.verticalCenter; label: qsTr("Remove"); bold: true; onClicked: recDialog.end = null }
            }
            Text { x: 112; textFormat: Text.PlainText; text: root.summary(recDialog.kept()); font.family: theme.font; font.pixelSize: 12; color: theme.text }
            Row {
                anchors.right: parent.right
                spacing: 8
                FormButton { label: qsTr("Cancel"); onClicked: recDialog.close() }
                FormButton { primary: true; label: qsTr("Save"); onClicked: { root.recurrence = recDialog.kept(); root.markDirty(); recDialog.close() } }
            }
        }
    }

    // Cancel meeting? (400 wide)
    Popup {
        id: cancelDialog
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 400; padding: 32; topPadding: 26
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        onAboutToShow: cancelNote.text = ""
        contentItem: Column {
            spacing: 16
            Item {
                width: 336; height: 28
                Text { text: qsTr("Cancel meeting?"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.Bold; color: theme.text }
                Item {
                    anchors.right: parent.right; width: 24; height: 28
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.textStrong }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: cancelDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Close")
                }
            }
            NoteBox { id: cancelNote; width: 336; height: 96; placeholder: qsTr("Add a cancellation note (optional)") }
            Row {
                anchors.right: parent.right
                // (A series' page: the event or the series it's editing.)
                FormButton { primary: true; wide: true; label: qsTr("Cancel meeting"); onClicked: { root.cancelMeeting(cancelNote.text.trim(), root.seriesScoped ? root.scope : ""); cancelDialog.close() } }
            }
        }
    }

    // Forward meeting (Teams desktop on testpc2 as OST Test 2, a channel
    // meeting read from its team's calendar, 2026-11-27, CSS px): 500 wide,
    // padding 32 (24 above the title), radius 8; "Forward meeting" 20/600
    // and Close; 14 under it Add people (436 x 50, filled, a 2 px brand
    // line when focused, the people as chips, the directory's
    // suggestions: name and (ALIAS)); "At least one recipient is needed."
    // there when Forward has nobody; 8 under it "Add an optional note"
    // (34 tall, filled); 14 under it an info line (a 16 px glyph, 8, 12 px
    // text): "The organizer will receive a notification that this meeting
    // was forwarded."; Forward (primary, 32 tall) at the right 26 under it.
    Popup {
        id: forwardDialog
        // (No meeting's people: the meeting form you fill in; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        property var people: []
        property bool needSomeone: false
        function openFor() { people = []; needSomeone = false; forwardNote.text = ""; forwardInput.text = ""; open() }
        function add(p) {
            const mail = (p.address || "").trim()
            if (!mail || people.some(x => x.address.toLowerCase() === mail.toLowerCase())) return
            people = people.concat([{ address: mail, name: p.name || mail }])
            needSomeone = false
            root.availabilityWanted(root.allMails().concat(people.map(x => x.address)))
        }
        function send() {
            if (!people.length) { needSomeone = true; return }
            root.forwardMeeting(people, forwardNote.text.trim())
            close()
        }
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 500; padding: 32; topPadding: 24
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        onOpened: forwardInput.forceActiveFocus()
        contentItem: Column {
            spacing: 0
            Item {
                width: 436; height: 28
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.isSeries ? (root.scope === "occurrence" ? qsTr("Forward occurrence") : qsTr("Forward series")) : qsTr("Forward meeting")
                    font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text
                }
                Item {
                    anchors.right: parent.right; anchors.rightMargin: -2
                    width: 20; height: 28
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.textStrong }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: forwardDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Close")
                }
            }
            Item { width: 1; height: 14 }
            FieldBox {
                id: fwdField
                width: 436; height: Math.max(50, fwdFlow.height + 8)
                focused: forwardInput.activeFocus
                // The directory's suggestions under it (as the form's; an
                // item inside the dialog, not a popup of the form's).
                z: 2
                FluentSurface {
                    id: fwdSuggest
                    readonly property var hits: root.suggestionsFor(forwardInput.text, true)
                    function pick(p) { forwardDialog.add({ address: p.mail, name: p.name }); forwardInput.text = ""; forwardInput.forceActiveFocus() }
                    function pickFirst() {
                        const t = forwardInput.text.trim()
                        if (hits.length) pick(hits[0])
                        else if (/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(t)) { forwardDialog.add({ address: t, name: t }); forwardInput.text = "" }
                    }
                    visible: forwardInput.activeFocus && hits.length > 0
                    y: fwdField.height + 4; width: 444
                    height: hits.length * 56 + 8
                    depth: 16; radius: 4
                    Column {
                        topPadding: 4
                        Repeater {
                            model: fwdSuggest.hits
                            Rectangle {
                                id: fwdRow
                                required property var modelData
                                required property int index
                                width: 444; height: 56
                                color: fwdRowHover.hovered || index === 0 ? theme.menuHover : "transparent"
                                Avatar { x: 16; anchors.verticalCenter: parent.verticalCenter; size: 32; name: fwdRow.modelData.name; photoId: fwdRow.modelData.id || "" }
                                Column {
                                    x: 60; anchors.verticalCenter: parent.verticalCenter
                                    Text { textFormat: Text.PlainText; text: fwdRow.modelData.name; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(fwdRow, theme.text) }
                                    Text { textFormat: Text.PlainText; text: root.alias(fwdRow.modelData.mail); font.family: theme.font; font.pixelSize: 12; color: theme.onFill(fwdRow, theme.textSecondary) }
                                }
                                HoverHandler { id: fwdRowHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: fwdSuggest.pick(fwdRow.modelData) }
                                Accessible.role: Accessible.ListItem
                                Accessible.name: fwdRow.modelData.name
                            }
                        }
                    }
                }
                Flow {
                    id: fwdFlow
                    x: 8; y: 4; width: parent.width - 16
                    spacing: 4
                    Repeater {
                        model: forwardDialog.people
                        PersonChip {
                            required property var modelData
                            required property int index
                            name: modelData.name; mail: modelData.address
                            status: root.availabilityText(root.availability(modelData.address))
                            statusColor: root.availabilityColor(root.availability(modelData.address))
                            onRemove: forwardDialog.people = forwardDialog.people.filter((_, j) => j !== index)
                        }
                    }
                    TextInput {
                        id: forwardInput
                        // (After the people on their line, as Teams'.)
                        width: forwardDialog.people.length ? 160 : fwdFlow.width - 8; height: 42
                        verticalAlignment: TextInput.AlignVCenter
                        leftPadding: 4
                        font.family: theme.font; font.pixelSize: 14; color: theme.text
                        clip: true; selectByMouse: true
                        onTextEdited: if (text.trim().length >= 2) root.searchPeople(text.trim())
                        Keys.onReturnPressed: fwdSuggest.pickFirst()
                        Keys.onEnterPressed: fwdSuggest.pickFirst()
                        Keys.onPressed: e => { if (e.key === Qt.Key_Backspace && !text && forwardDialog.people.length) { forwardDialog.people = forwardDialog.people.slice(0, -1); e.accepted = true } }
                        Accessible.name: qsTr("Add people")
                        Text { visible: !forwardInput.text && forwardDialog.people.length === 0; anchors.verticalCenter: parent.verticalCenter; x: 4; text: qsTr("Add people"); color: theme.textSecondary; font: forwardInput.font }
                    }
                }
            }
            Item { visible: forwardDialog.needSomeone; width: 1; height: 14 }
            InfoLine { visible: forwardDialog.needSomeone; text: qsTr("At least one recipient is needed.") }
            Item { width: 1; height: 8 }
            FieldBox {
                width: 436; height: Math.max(34, forwardNote.contentHeight + 16)
                focused: forwardNote.activeFocus
                TextEdit {
                    id: forwardNote
                    x: 12; y: 8; width: parent.width - 24
                    wrapMode: TextEdit.Wrap
                    font.family: theme.font; font.pixelSize: 14; color: theme.text
                    selectByMouse: true
                    Keys.onTabPressed: e => { nextItemInFocusChain().forceActiveFocus(); e.accepted = true }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Add an optional note")
                    Text { visible: !forwardNote.text; text: qsTr("Add an optional note"); color: theme.textSecondary; font: forwardNote.font }
                }
            }
            Item { width: 1; height: 14 }
            InfoLine { text: qsTr("The organizer will receive a notification that this meeting was forwarded.") }
            Item { width: 1; height: 26 }
            Item {
                width: 436; height: 32
                FormButton { anchors.right: parent.right; primary: true; label: qsTr("Forward"); width: 84; onClicked: forwardDialog.send() }
            }
        }
    }
    // An info line (a 16 px glyph, 8, the 12 px text), as Teams' dialogs
    // write a notice.
    component InfoLine: Row {
        property alias text: infoText.text
        x: 8; height: 20; spacing: 8
        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "info-16-regular"; size: 16; color: theme.textStrong }
        Text { id: infoText; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; width: 420 - 24; wrapMode: Text.Wrap; font.family: theme.font; font.pixelSize: 12; color: theme.text }
    }

    // Cancel meeting (Outlook's dialog on Teams' event page, measured on
    // winpc 2026-11-23): 600 wide, radius 8, padding 24; "Cancel meeting"
    // 20/600; "Cancel … and notify attendees" (14/600 #616161, a 17 px brand
    // glyph) 15 under it; the message box 15 under that (112 tall, a 0.67
    // #616161 edge, padding 12); Send and Discard at the right 8 under it.
    property string cancelScope: ""
    function openCancel(scope) { cancelScope = scope; outlookCancel.open() }
    Popup {
        id: outlookCancel
        // (No meeting's people: the meeting form you fill in; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 600; padding: 24.67
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        onAboutToShow: ocNote.text = ""
        onOpened: ocNote.forceActiveFocus()
        contentItem: Item {
            implicitHeight: ocButtons.y + 32 + 8
            Text { id: ocTitle; text: qsTr("Cancel meeting"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight; color: theme.text }
            FluentIcon { x: 0; y: 43.5; name: "calendar-cancel-20"; size: 17; color: theme.hc("#4F52B2", "#FFFFFF") }
            Text {
                id: ocHead
                x: 25; y: 43.5; width: 525
                text: root.cancelScope === "following" ? qsTr("Cancel this and all following events and notify attendees")
                    : root.cancelScope === "series" ? qsTr("Cancel all events in the series and notify attendees")
                    : root.cancelScope === "occurrence" ? qsTr("Cancel this event and notify attendees")
                    : qsTr("Cancel event and notify attendees")
                wrapMode: Text.Wrap
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 17; lineHeightMode: Text.FixedHeight; color: theme.textSecondary
            }
            Rectangle {
                id: ocBox
                y: ocHead.y + ocHead.lineCount * 17 + 15.5; width: 550.67; height: 112
                color: theme.surface; border.width: 0.67; border.color: ocNote.activeFocus ? theme.textSecondary : theme.stroke
                bottomLeftRadius: 4; bottomRightRadius: 4
                Flickable {
                    id: ocFlick
                    x: 12; y: 12; width: parent.width - 24; height: parent.height - 24
                    contentHeight: ocNote.implicitHeight; clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    TextEdit {
                        id: ocNote
                        width: ocFlick.width; wrapMode: TextEdit.Wrap
                        font.family: theme.font; font.pixelSize: 14; color: theme.text; selectByMouse: true
                        onCursorRectangleChanged: if (cursorRectangle.y + cursorRectangle.height > ocFlick.contentY + ocFlick.height) ocFlick.contentY = cursorRectangle.y + cursorRectangle.height - ocFlick.height
                        Accessible.role: Accessible.EditableText
                        Accessible.name: ocHead.text + ", " + qsTr("Add an optional message.")
                        Text { visible: !ocNote.text; text: qsTr("Add a message (optional)"); color: theme.textSecondary; font: ocNote.font }
                    }
                }
            }
            Row {
                id: ocButtons
                anchors.right: parent.right; y: ocBox.y + ocBox.height + 8; spacing: 12
                OutlookButton { primary: true; icon: "send-20"; label: qsTr("Send"); onClicked: { root.cancelMeeting(ocNote.text.trim(), root.cancelScope); outlookCancel.close() } }
                OutlookButton { icon: "delete-20"; label: qsTr("Discard"); onClicked: outlookCancel.close() }
            }
        }
    }
    // Outlook's dialog buttons: 32 tall, padding 0 12, a 20 px glyph 4 in,
    // the label 14/600 8 after it; Send brand, Discard white with a
    // #BDBDBD edge.
    component OutlookButton: Rectangle {
        id: ob
        property string icon
        property string label
        property bool primary: false
        signal clicked()
        width: obRow.implicitWidth + 33.33; height: 32; radius: 4
        color: primary ? (obh.hovered ? theme.brandHover : theme.brandFill) : (obh.hovered ? theme.rowHover : theme.surface)
        border.width: 0.67; border.color: primary ? theme.brandFill : theme.pick("#BDBDBD", "#666666", "#FFFFFF")
        Row {
            id: obRow
            anchors.centerIn: parent; spacing: 8
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: ob.icon; size: 20; color: theme.onFill(ob, ob.primary ? "white" : theme.textSecondary) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ob.label; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(ob, ob.primary ? "white" : theme.textSecondary) }
        }
        HoverHandler { id: obh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ob.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: ob.label
    }

    // Send with only the attendees changed: Outlook's "Send update" prompt
    // (Teams' event page, measured on winpc 2026-11-23: 600 wide, "Only
    // added/removed attendees" primary, "All attendees"; Escape sends
    // nothing).
    Popup {
        id: audienceDialog
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 600; padding: 24
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        contentItem: Column {
            spacing: 8
            Text { width: 552; text: qsTr("Send update"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text }
            Text {
                width: 552; wrapMode: Text.Wrap
                text: qsTr("You've made changes to the attendee list. Do you want to send updates to only added/removed attendees or all of them?")
                font.family: theme.font; font.pixelSize: 14; color: theme.text
            }
            Item { width: 1; height: 16 }
            Row {
                anchors.right: parent.right; spacing: 8
                FormButton { primary: true; label: qsTr("Only added/removed attendees"); onClicked: { audienceDialog.close(); root.submit(root.form(true, 2)) } }
                FormButton { label: qsTr("All attendees"); onClicked: { audienceDialog.close(); root.submit(root.form(true, 1)) } }
            }
        }
    }

    // Send with a new repeat for a series: Outlook's "Edit series" (Save,
    // Cancel; measured on winpc 2026-11-23).
    Popup {
        id: editSeriesDialog
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 340; padding: 24
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        contentItem: Column {
            spacing: 8
            Text { width: 292; text: qsTr("Edit series"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text }
            Text {
                width: 292; wrapMode: Text.Wrap
                text: qsTr("If you changed specific events in the series, your changes will be canceled and those events will match the series again.")
                font.family: theme.font; font.pixelSize: 14; color: theme.text
            }
            Item { width: 1; height: 16 }
            Row {
                anchors.right: parent.right; spacing: 8
                FormButton { primary: true; label: qsTr("Save"); onClicked: { editSeriesDialog.close(); root.sendNow() } }
                FormButton { label: qsTr("Cancel"); onClicked: editSeriesDialog.close() }
            }
        }
    }

    // RSVP to <title> with note (600 wide).
    Popup {
        id: rsvpDialog
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 600; padding: 24
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        property string response: ""
        // Only for an invitation (an event with an id you don't organise).
        function openFor() { if (!root.event || !root.event.id || root.event.is_organizer) return; response = ""; rsvpNote.text = ""; open() }
        contentItem: Column {
            spacing: 16
            Text {
                width: 552; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: qsTr("RSVP to %1 with note").arg(root.event.subject || qsTr("(No title)"))
                font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text
            }
            NoteBox { id: rsvpNote; width: 552; height: 100; placeholder: qsTr("Add a note"); outlined: true }
            Rectangle {
                id: respBox
                width: 150; height: 34; radius: 4
                color: theme.surface; border.color: theme.stroke
                Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: 1; color: theme.textSecondary }
                Text { x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: rsvpDialog.response ? ({ Accept: qsTr("Accept"), Decline: qsTr("Decline"), Tentative: qsTr("Tentative"), Follow: qsTr("Follow") })[rsvpDialog.response] : qsTr("Select an option"); font.family: theme.font; font.pixelSize: 14; color: rsvpDialog.response ? theme.text : theme.textSecondary }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: theme.textSecondary }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: respMenu.open() }
                Accessible.role: Accessible.ComboBox
                Accessible.name: qsTr("Response")
                MenuPopup {
                    id: respMenu
                    y: respBox.height + 2
                    width: 152
                    items: [["Accept", qsTr("Accept")], ["Decline", qsTr("Decline")], ["Tentative", qsTr("Tentative")], ["Follow", qsTr("Follow")]].map(l => ({ label: l[1], checked: rsvpDialog.response === l[0] }))
                    onPicked: i => rsvpDialog.response = ["Accept", "Decline", "Tentative", "Follow"][i]
                }
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                FormButton { primary: true; label: qsTr("Confirm"); enabledState: rsvpDialog.response.length > 0; onClicked: { root.respond(rsvpDialog.response, true, rsvpNote.text.trim(), false); rsvpDialog.close() } }
                FormButton { label: qsTr("Cancel"); onClicked: rsvpDialog.close() }
            }
        }
    }

    // Teams' RSVP popover on an invitation's page (Teams 26304.1215.5447.8183
    // on testpc2, 2026-12-15): "RSVP • <day>" (14/600) and a close button;
    // the day around the meeting with that day's other events beside it
    // (hours 80 apart, now's red line); Notify organizer (on); Write an
    // email (optional); then Accept, Tentative and Decline (32 tall, a
    // #BDBDBD edge). The answer goes as the others do (respond): with the
    // email to the organizer when Notify organizer is on.
    Popup {
        id: rsvpPop
        // (No meeting's people: your answer to an invite; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        parent: Overlay.overlay
        width: 355; padding: 16
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        // (Teams 26304, cal31: #FFFFFF, #292929 in Dark, black with a white
        // edge in High contrast.)
        background: FluentSurface { depth: 16; radius: 8; color: root.th.pick("#FFFFFF", "#292929", "#000000"); borderColor: root.th.highContrast ? "#FFFFFF" : "transparent" }
        property bool notify: true
        // (Half-hour rows 40.5 tall, cal31.)
        readonly property real hourPx: 81
        readonly property real meetingStart: Date.parse(root.event.start_utc || "")
        /// When the popover opened.
        property real openedAt: Date.now()
        readonly property real from: RsvpDay.viewStart(meetingStart, openedAt)
        readonly property real until: from + 222 / hourPx * 3600000
        /// The events' grid: the view's 323 less 52 for the hours and Teams'
        /// 15 px scroll gutter (cal32: 253.47 of 320.47).
        readonly property real gridW: 323 - 52 - 15
        /// The events the view shows, side by side where they overlap.
        readonly property var blocks: {
            const evs = (root.dayEvents.length ? root.dayEvents : [root.event]).filter(e => !e.is_all_day && !e.is_cancelled)
                .map(e => ({ subject: e.subject || qsTr("(No title)"), place: e.location || "", s: Date.parse(e.start_utc || ""), e: Date.parse(e.end_utc || ""), own: e.id === root.event.id,
                             organizer: e.is_organizer ? "" : (e.organizer || ""),
                             // (Not answered yet, or tentative: its edge hatched, as the calendar's.)
                             hatch: e.show_as === "tentative" || (!e.is_organizer && ["notResponded", "none", "tentativelyAccepted"].indexOf(e.response || "none") >= 0) }))
                .filter(b => !isNaN(b.s) && !isNaN(b.e) && b.e > rsvpPop.from && b.s < rsvpPop.until)
                .sort((a, b) => a.s - b.s || b.e - a.e)
            const ends = []
            for (const b of evs) {
                let c = ends.findIndex(t => t <= b.s)
                if (c < 0) { c = ends.length; ends.push(0) }
                ends[c] = b.e; b.col = c
            }
            for (const b of evs) b.cols = Math.max(1, ends.length)
            return evs
        }
        /// The hour lines' places and labels, and the blocks' boxes and colours
        /// (the day view is 323 wide: 52 for the hours, then the events).
        // (On local whole hours: a zone half an hour off UTC labels its own.)
        // (cal32: each hour's line solid #E0E0E0 / #0F0F0F / white, its label
        // centred over the 52 px column just under it; each half hour's
        // dashed, 3 on and 2 off, #E0E0E0 / #0F0F0F / #252525.)
        readonly property var hourRows: LocalDate.hourLines(rsvpPop.from, 4).map(at => ({
            y: (at - rsvpPop.from) / 3600000 * rsvpPop.hourPx, label: Qt.locale().toString(new Date(at), "h AP"),
            font: root.th.font, color: root.th.textSecondary, line: root.th.pick("#E0E0E0", "#0F0F0F", "#FFFFFF"), lineW: rsvpPop.gridW }))
        readonly property var halfRows: RsvpDay.halfHourLines(rsvpPop.from, 4).filter(at => at > rsvpPop.from && at < rsvpPop.until).map(at => ({
            y: (at - rsvpPop.from) / 3600000 * rsvpPop.hourPx, w: rsvpPop.gridW, color: root.th.pick("#E0E0E0", "#0F0F0F", "#252525") }))
        readonly property var blockRows: rsvpPop.blocks.map(b => {
            var colW = RsvpDay.columnWidth(rsvpPop.gridW, b.cols), top = Math.max(b.s, rsvpPop.from), bottom = Math.min(b.e, rsvpPop.until)
            // (Teams 26304, cal31 in Light, Dark and High contrast: the
            // invitation #E8EBFA / #2F2F4A / black, 2 in and 4 short of its
            // slot, radius 4, a 4 px #5B5FC7 edge (High contrast #FFFF00),
            // its title 12/18 600 #444791 / #9299F7 / white; the day's other
            // events #F0F0F0 with a #616161 edge in Light (the shell agent's
            // capture; Dark and High contrast as the invitation's), their
            // title #616161 (cal32).)
            var h = Math.max(20, (bottom - top) / 3600000 * rsvpPop.hourPx - 4), shown = RsvpDay.tileLines(h, b.place, b.organizer)
            var ink = b.own ? root.th.pick("#444791", "#9299F7", "#FFFFFF") : root.th.textSecondary
            return { x: 52 + b.col * colW + 2, y: (top - rsvpPop.from) / 3600000 * rsvpPop.hourPx + 2, w: colW - 4,
                     h: h, subject: b.subject, titleLines: shown.titleLines, lines: shown.lines.map(t => ({ text: t, color: ink, font: root.th.font })),
                     fill: b.own ? root.th.pick("#E8EBFA", "#2F2F4A", "#000000") : root.th.pick("#F0F0F0", "#2F2F4A", "#000000"),
                     bar: b.own ? root.th.pick("#5B5FC7", "#5B5FC7", "#FFFF00") : root.th.pick("#616161", "#5B5FC7", "#FFFF00"), hatch: b.hatch, edge: root.th.highContrast,
                     text: ink, font: root.th.font }
        })
        function openFor(btn) {
            const p = btn.mapToItem(null, 0, btn.height + 4)
            x = Math.max(8, Math.min(p.x, rsvpPop.parent.width - width - 8)); y = p.y
            notify = true; rsvpMail.text = ""; openedAt = Date.now()
            open()
        }
        function answer(r, btn) {
            const send = rsvpPop.notify, note = rsvpPop.notify ? rsvpMail.text.trim() : ""
            close()
            if (root.isSeries) { seriesMenu.response = r; seriesMenu.send = send; seriesMenu.note = note; seriesMenu.parent = btn; seriesMenu.y = btn.height + 4; seriesMenu.open() }
            else root.respond(r, send, note, false)
        }
        contentItem: Column {
            spacing: 12
            Item {
                width: parent.width; height: 24
                Text {
                    anchors.verticalCenter: parent.verticalCenter; width: parent.width - 32; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: {
                        const d = new Date(rsvpPop.meetingStart), t = new Date()
                        const day = isNaN(d) ? "" : Qt.locale().toString(d, "dddd, MMMM d")
                        return qsTr("RSVP") + " • " + (!isNaN(d) && d.toDateString() === t.toDateString() ? qsTr("Today, %1").arg(day) : day)
                    }
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text
                }
                // (By keyboard too: a Tab stop, Space or Enter; Escape still
                // closes the popover.)
                PopupCloseButton {
                    th: root.th
                    anchors.right: parent.right; anchors.rightMargin: -6; anchors.verticalCenter: parent.verticalCenter
                    onClicked: rsvpPop.close()
                }
            }
            Rectangle {
                // (A 1 px #D1D1D1 / #666666 / white edge; outside working hours
                // #FAFAFA / #242424, within them #FFFFFF / #292929; black in High
                // contrast: cal31.)
                width: parent.width; height: 222; radius: 4; clip: true
                color: root.th.pick("#FAFAFA", "#242424", "#000000"); border.width: 1; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                Rectangle {
                    readonly property real day: new Date(new Date(rsvpPop.from).toDateString()).getTime()
                    x: 52; width: parent.width - 53
                    y: Math.max(1, (day + 8 * 3600000 - rsvpPop.from) / 3600000 * rsvpPop.hourPx)
                    height: Math.max(0, Math.min(parent.height - 1, (day + 17 * 3600000 - rsvpPop.from) / 3600000 * rsvpPop.hourPx) - y)
                    color: root.th.pick("#FFFFFF", "#292929", "#000000")
                }
                Rectangle { x: 52; y: 1; width: 1; height: parent.height - 2; color: root.th.pick("#E0E0E0", "#0F0F0F", "#FFFFFF") }
                // the hours and the events, laid out here (a delegate reads only
                // its own model)
                Repeater {
                    model: rsvpPop.hourRows
                    Item {
                        id: hourRow
                        required property var modelData
                        y: hourRow.modelData.y; width: 323; height: 1
                        Text { y: 1; width: 52; horizontalAlignment: Text.AlignHCenter; textFormat: Text.PlainText; text: hourRow.modelData.label; font.family: hourRow.modelData.font; font.pixelSize: 12; color: hourRow.modelData.color }
                        Rectangle { x: 52; width: hourRow.modelData.lineW; height: 1; color: hourRow.modelData.line }
                    }
                }
                Repeater {
                    model: rsvpPop.halfRows
                    Shape {
                        id: halfRow
                        required property var modelData
                        x: 52; y: halfRow.modelData.y; width: halfRow.modelData.w; height: 1
                        ShapePath {
                            strokeColor: halfRow.modelData.color; strokeWidth: 1; fillColor: "transparent"
                            strokeStyle: ShapePath.DashLine; dashPattern: [3, 2]
                            startX: 0; startY: 0.5
                            PathLine { x: halfRow.modelData.w; y: 0.5 }
                        }
                    }
                }
                Repeater {
                    model: rsvpPop.blockRows
                    Rectangle {
                        id: rsvpBlock
                        required property var modelData
                        x: rsvpBlock.modelData.x; y: rsvpBlock.modelData.y; width: rsvpBlock.modelData.w; height: rsvpBlock.modelData.h
                        radius: 4
                        color: rsvpBlock.modelData.fill
                        // (A 1 px white outline in High contrast: cal32.)
                        border.width: rsvpBlock.modelData.edge ? 1 : 0; border.color: "#FFFFFF"
                        Rectangle { visible: !rsvpBlock.modelData.hatch; width: 4; height: rsvpBlock.height; color: rsvpBlock.modelData.bar }
                        // (The calendar's tentative hatch: the edge's colour with
                        // the tile's in diagonal stripes.)
                        Canvas {
                            id: rsvpHatch
                            visible: !!rsvpBlock.modelData.hatch
                            width: 4; height: rsvpBlock.height
                            onPaint: {
                                const c = getContext("2d")
                                c.clearRect(0, 0, width, height)
                                c.fillStyle = rsvpBlock.modelData.bar; c.fillRect(0, 0, width, height)
                                // (Teams' 48° stripes: 2 px of the tile's colour, 2 px of the edge's.)
                                c.strokeStyle = rsvpBlock.modelData.fill; c.lineWidth = 2
                                for (let y = -8; y < height + 8; y += 4) { c.beginPath(); c.moveTo(0, y + 4.4); c.lineTo(width, y); c.stroke() }
                            }
                            onHeightChanged: requestPaint()
                            onVisibleChanged: if (visible) requestPaint()
                        }
                        // (8 in, 12 narrower, its lines in the title's colour,
                        // each cut at a word without an ellipsis: cal32.)
                        Column {
                            x: 8; y: 2; width: rsvpBlock.width - 12
                            Text {
                                width: parent.width; wrapMode: Text.Wrap; maximumLineCount: rsvpBlock.modelData.titleLines
                                lineHeightMode: Text.FixedHeight; lineHeight: 18
                                textFormat: Text.PlainText; text: rsvpBlock.modelData.subject; font.family: rsvpBlock.modelData.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: rsvpBlock.modelData.text
                            }
                            Repeater {
                                model: rsvpBlock.modelData.lines
                                Text {
                                    id: rsvpLine
                                    required property var modelData
                                    width: parent.width; height: 18; verticalAlignment: Text.AlignVCenter; wrapMode: Text.Wrap; maximumLineCount: 1
                                    textFormat: Text.PlainText; text: rsvpLine.modelData.text; font.family: rsvpLine.modelData.font; font.pixelSize: 12; color: rsvpLine.modelData.color
                                }
                            }
                        }
                    }
                }
                // now
                Rectangle {
                    readonly property real now: Date.now()
                    visible: now >= rsvpPop.from && now < rsvpPop.until
                    x: 52; y: (now - rsvpPop.from) / 3600000 * rsvpPop.hourPx
                    // (#DA3B01, white in High contrast, a 4 px dot at each end:
                    // cal31; across the grid, the dots 1 before it and 4 from
                    // its end: cal32.)
                    width: rsvpPop.gridW; height: 2; color: root.th.pick("#DA3B01", "#DA3B01", "#FFFFFF")
                    Rectangle { x: -1; y: -1; width: 4; height: 4; radius: 2; color: parent.color }
                    Rectangle { x: parent.width - 4; y: -1; width: 4; height: 4; radius: 2; color: parent.color }
                }
            }
            Item {
                width: parent.width; height: 24
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("Notify organizer"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                OutlookSwitch {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    on: rsvpPop.notify; accessible: qsTr("Notify organizer")
                    onToggled: rsvpPop.notify = !rsvpPop.notify
                }
            }
            Rectangle {
                visible: rsvpPop.notify
                width: parent.width; height: 32; radius: 4
                // (#F5F5F5 / #1F1F1F; black with a #1AEBFF edge in High contrast: cal31.)
                color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
                border.width: root.th.highContrast ? 1 : 0; border.color: "#1AEBFF"
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: rsvpMail.activeFocus ? 2 : 1; color: rsvpMail.activeFocus ? root.th.brand : root.th.textSecondary }
                TextInput {
                    id: rsvpMail
                    x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                    clip: true; selectByMouse: true
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                    Text { visible: !rsvpMail.text; textFormat: Text.PlainText; text: qsTr("Write an email (optional)"); font: rsvpMail.font; color: root.th.textSecondary }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Write an email (optional)")
                }
            }
            Row {
                spacing: 8
                OutlookButton { id: rsvpAccept; icon: "checkmark-20"; label: qsTr("Accept"); onClicked: rsvpPop.answer("Accept", rsvpAccept) }
                OutlookButton { id: rsvpTentative; icon: "question-20"; label: qsTr("Tentative"); onClicked: rsvpPop.answer("Tentative", rsvpTentative) }
                OutlookButton { id: rsvpDecline; icon: "dismiss-20"; label: qsTr("Decline"); onClicked: rsvpPop.answer("Decline", rsvpDecline) }
            }
        }
    }

    // ── harness ─────────────────────────────────────────────────────
    /// The channel meeting page as drawn (--channel-meeting-page-test).
    function pageStateForTest() {
        return { tabs: tabRow.fit.map(i => tabNames[i][0]), moreTabs: tabRow.hidden.map(i => tabNames[i][0]), tab: tab, addTab: addTabButton.visible,
                 added: addedTabs.map(t => t.name),
                 attendeeField: attendeeField.visible, optionalLabel: showOptional, required: required.map(p => p.name), optional: optional.map(p => p.name),
                 places: places.map(p => p.name + (p.room ? " [room " + p.address + ", " + placeStatus(p) + "]" : " [" + placeStatus(p) + "]")),
                 organizer: organizerName, tracking: { required: trackSorted(trackPeople.filter(p => p.kind !== "optional")).map(p => (p.name || p.address) + ": " + trackAnswer(p.response)),
                     optional: trackSorted(trackPeople.filter(p => p.kind === "optional")).map(p => (p.name || p.address) + ": " + trackAnswer(p.response)),
                     rooms: trackRooms.map(p => p.name + ": " + trackAnswer(p.response)) },
                 outlook: outlookPage, answered: outlookAnswer, bar: primaryLabel, dirty: dirty }
    }
    function addedTabActionForTest(key, t) { addedTabAction(key, t) }
    /// The RSVP button and its popover (--activity-calendar-test): `show`
    /// opens it (false closes it); what it shows.
    function rsvpForTest(show) {
        if (show && rsvpBarBtn.visible) rsvpPop.openFor(rsvpBarBtn)
        else if (!show) rsvpPop.close()
        return { button: rsvpBarBtn.visible, open: rsvpPop.opened, notify: rsvpPop.notify, events: rsvpPop.blockRows.map(b => b.subject),
                 hours: rsvpPop.hourRows.map(h => h.label), x: Math.round(rsvpPop.x), y: Math.round(rsvpPop.y), w: rsvpPop.width, h: Math.round(rsvpPop.height) }
    }
    /// The open RSVP popover's Accept, Tentative or Decline pressed.
    function rsvpAnswerForTest(r) {
        if (!rsvpPop.opened || ["Accept", "Tentative", "Decline"].indexOf(r) < 0) return false
        rsvpPop.answer(r, r === "Accept" ? rsvpAccept : r === "Tentative" ? rsvpTentative : rsvpDecline)
        return true
    }
    /// An invitation's details column (--activity-calendar-test): Hide
    /// meeting info pressed while `shown` differs (Show meeting info for
    /// true); what the column shows then.
    function meetingInfoForTest(shown) {
        if (infoToggle.visible && meetingInfoShown !== shown) infoToggle.toggle()
        return { invite: inviteLayout, shown: meetingInfoShown, banner: timeChanged, timeIcon: timeIcon.visible ? timeIcon.name : "",
                 rows: [timeRow.height, placeRow.height, toggleRow.height], place: placeRow.visible,
                 button: infoToggle.visible ? [infoToggle.x, infoToggle.width, infoLabel.text] : null,
                 agenda: agendaRow.visible ? [agendaButton.x, agendaButton.y, agendaButton.width, agendaButton.label] : null }
    }
    /// The invitation's Add an agenda row's label ("" when it isn't shown).
    readonly property string agendaForTest: inviteLayout && agendaRow.visible ? agendaButton.label : ""
    /// Add an agenda pressed (--activity-calendar-notes); the notes' state.
    function addNotesForTest() { invNotes.add(); return notesForTest() }
    function notesForTest() {
        const p = notesCard.page as LoopPage
        const at = notesCard.mapToItem(null, 0, 0)
        return { state: invNotes.phase, url: invNotes.url.split("?")[0], create: invNotes.create, committed: invNotes.committed,
                 shown: notesRow.visible, card: [Math.round(at.x), Math.round(at.y), Math.round(notesCard.width), Math.round(notesCard.height)],
                 page: p ? JSON.parse(p.stateForTest()) : null }
    }
    /// The notes' card alone, pictured (the harness: the window's picture
    /// beside the card's own).
    function grabNotesForTest(path) { notesCard.grabToImage(r => r.saveToFile(path)) }
    /// Where the notes' card is against the window and the items clipping
    /// it (the harness, for the half-visible picture).
    function notesClipForTest() {
        const chain = []
        for (let it = notesCard.parent; it; it = it.parent)
            if (it.clip) { const r = it.mapToItem(null, 0, 0); chain.push([String(it).split("(")[0], Math.round(r.x), Math.round(r.y), Math.round(it.width), Math.round(it.height)]) }
        const at = notesCard.mapToItem(null, 0, 0), w = notesCard.Window.window, wh = w ? w.height : 0
        return { card: [Math.round(at.x), Math.round(at.y), Math.round(notesCard.width), Math.round(notesCard.height)], window: [w ? w.width : 0, wh],
                 visibleRows: [Math.max(0, Math.round(at.y)), Math.min(wh, Math.round(at.y + notesCard.height))], clips: chain, contentY: Math.round(scroller.contentY) }
    }
    /// The page scrolled so about half the notes' card is below the window's
    /// edge (as people may open it).
    function halfNotesForTest() {
        const w = notesCard.Window.window, at = notesCard.mapToItem(null, 0, 0)
        const want = (w ? w.height : 852) - notesCard.height / 2
        scroller.contentY = Math.max(0, Math.min(scroller.contentY + (at.y - want), scroller.contentHeight - scroller.height))
        return notesClipForTest()
    }
    /// A harness script in the notes' page (LoopPage.runForTest), with the
    /// page's place in the window (Loop's frame 2 in and 50 down).
    function notesRunForTest(js, cb) {
        const p = notesCard.page as LoopPage, at = notesCard.mapToItem(null, 2, 50)
        if (p) p.runForTest(js, r => cb(r, [Math.round(at.x), Math.round(at.y)])); else cb("", null)
    }
    // (Whether the keyboard is in the notes card, and so its glow shows.)
    function notesFocusForTest() { return notesCard.focusInside }
    /// The keyboard into the notes' page (LoopPage.focusForTest), or out of
    /// the card again (the form takes it); cb(ok).
    function focusNotesForTest(into, cb) {
        const p = notesCard.page as LoopPage
        if (!into) { root.forceActiveFocus(); cb(true) } else if (p) p.focusForTest(cb); else cb(false)
    }
    /// The notes' page as text (LoopPage.textForTest), "" with no page.
    function notesTextForTest(cb) { const p = notesCard.page as LoopPage; if (p) p.textForTest(cb); else cb("") }
    /// The page scrolled so the notes' card is in view (the harness's picture).
    function showNotesForTest() {
        const y = notesRow.mapToItem(scroller.contentItem, 0, 0).y
        scroller.contentY = Math.max(0, Math.min(y - 40, scroller.contentHeight - scroller.height))
        return scroller.contentY
    }
    function meetingTabDialogForTest() { return meetingTabDialog }
    function removePlaceForTest(name) { const i = places.findIndex(p => p.name === name); if (i >= 0) removePlace(i); return i >= 0 }
    /// An answered invitation's response menu (Accepted ▾), opened.
    function openRsvpForTest() { obAnswer.clicked() }
    readonly property bool rsvpOpenForTest: obAnswerMenu.opened
    readonly property var rsvpItemsForTest: obAnswerMenu.items.map(i => i.label)
    function openTabForTest(t) { openTab(t) }
    function typeTitleForTest(t) { setSubject(t) }
    /// A link's subject (Teams' /l/meeting/new?subject=…).
    function setSubject(t) { titleInput.text = t; markDirty() }
    function addAttendeeForTest(mail, name) { addPerson({ address: mail, name: name || mail }, false) }
    function setTimesForTest(s, e) { startAt = new Date(s); endAt = new Date(e); markDirty() }
    /// The calendar's selected time for a new event, or an event dragged to
    /// a new time (`changed`: Send then sends the update).
    function setTimes(s, e, changed) { startAt = new Date(s); endAt = new Date(e); if (changed) markDirty() }
    /// A suggested meeting's title and details (an agent's Edit).
    property alias meetingOptionsForTest: meetingOptions
    function prefill(subject, body) { titleInput.text = subject || ""; setBody(body || ""); markDirty() }
    function pickRepeatForTest(i) { pickRepeat(i) }
    function saveRecurrenceForTest(end) { if (end) recDialog.end = new Date(end); root.recurrence = recDialog.kept(); markDirty(); recDialog.close() }
    /// A weekly repeat on these weekdays (0 = Sunday), keeping its start and end.
    function setWeeklyDaysForTest(days) {
        const r = recurrence
        recurrence = repeatTo("week", r ? r.interval : 1, days, r ? r.start : dayStart(startAt), r ? r.end : null)
        markDirty()
    }
    function setScopeForTest(s) { setScope(s) }
    /// The repeat menu's items as it would show them.
    function repeatItemsForTest() { return repeatMenu.items.map(x => x.label) }
    readonly property bool editSeriesOpen: editSeriesDialog.opened
    function confirmEditSeriesForTest() { if (editSeriesDialog.opened) { editSeriesDialog.close(); sendNow() } }
    readonly property bool audienceOpen: audienceDialog.opened
    function chooseAudienceForTest(n) { if (audienceDialog.opened) { audienceDialog.close(); submit(form(true, n === 1 ? 1 : 2)) } }
    function pickChannelForTest(teamName, channelName) {
        const t = (teams || []).find(x => x.name === teamName)
        const c = t ? (t.channels || []).find(x => x.name === channelName) : null
        if (!t || !c) return false
        channelPicker.pick(t, c)
        return true
    }
    function setLocationForTest(t) { locationInput.text = t; commitLocation() }
    function typeBodyForTest(t) { setBody(t); markDirty() }
    function submitForTest() { primaryAction() }
    function openForwardForTest() { forwardDialog.openFor() }
    function addForwardForTest(mail, name) { forwardDialog.add({ address: mail, name: name || mail }) }
    function typeForwardForTest(t) { forwardInput.forceActiveFocus(); forwardInput.text = t; root.searchPeople(t) }
    function sendForwardForTest(note) { forwardNote.text = note || ""; forwardDialog.send() }
    readonly property var forwardForTest: ({ open: forwardDialog.opened, people: forwardDialog.people, needSomeone: forwardDialog.needSomeone, suggestions: fwdSuggest.visible ? fwdSuggest.hits.map(p => p.name) : [], hits: fwdSuggest.hits.length, shown: fwdSuggest.visible,
                                          found: suggestionsFor(forwardInput.text, true).map(p => p.name), typing: forwardInput.activeFocus, directory: (people || []).length })
    function openCancelForTest(scope) { if (channel) cancelDialog.open(); else openCancel(scope || "") }
    function confirmCancelForTest(note) { if (channel) { cancelMeeting(note || "", ""); cancelDialog.close() } else { cancelMeeting(note || "", cancelScope); outlookCancel.close() } }
    readonly property bool cancelOpenForTest: outlookCancel.opened || cancelDialog.opened
    function pageCancelItemsForTest() { return pageCancelMenu.items.map(x => x.label) }
    /// Outlook's page's menus by name (the harness opens and captures them).
    /// The time panel's suggestions as laid out (relative to the panel):
    /// the heading's parts and each row with its texts.
    function suggestionsLayoutForTest() {
        const box = timePanel.suggestItem, out = []
        const g = (it, tag) => { var p = it.mapToItem(timePanel, 0, 0); return [tag, Math.round(p.x * 100) / 100, Math.round(p.y * 100) / 100, Math.round(it.width * 100) / 100, Math.round(it.height * 100) / 100] }
        const walk = (it, depth) => {
            for (var c of it.children) {
                if (!c.visible) continue
                if (c.text !== undefined) out.push(g(c, "text:" + c.text).concat([Math.round(c.implicitWidth * 100) / 100]))
                else if (c.name !== undefined && c.size !== undefined) out.push(g(c, "icon:" + c.name))
                else if (c.radius !== undefined && c.width > 600) out.push(g(c, "row"))
                if (depth < 3) walk(c, depth + 1)
            }
        }
        out.push(g(timePanel, "panel"), g(box, "box"))
        walk(box, 0)
        return out
    }
    /// The page's Outlook parts for the harness.
    function outlookStateForTest() {
        return { info: outlookInfo, diff: outlookDiff, primary: primaryKind, allowForwarding: allowForwarding, responseRequested: responseRequested,
                 hideAttendees: hideAttendees, rebookRooms: rebookRooms, reschedule: copilotReschedule, rescheduleBlock: rescheduleBlock,
                 acceptDays: acceptDays, acceptTimes: acceptTimes, emailReminders: emailReminders, attachments: attachments,
                 facilitator: facilitatorOn, sidePane: sidePane, loop: bodyLoop, suggestions: timeSuggestions, categories: eventCategories, charm: charm }
    }
    function emailReminderDialogForTest() { return emailReminderDialog }
    function newCategoryDialogForTest() { return newCategoryDialog }
    function editorSettingsForTest() { return editorSettings }
    function acceptableTimesForTest() { return acceptPop }
    function formPaneForTest() { return formPane }
    function uploadToForTest() { return uploadTo }
    function bodyEditorForTest() { return editor }
    function pageMenuForTest(name) {
        return ({ share: obShareMenu, busy: obShowAsMenu, reminder: obReminderMenu, categories: obCatsMenu, private: obPrivateMenu, more: obMoreMenu,
                  cancel: pageCancelMenu2, response: respMenu2, location: locMenu, tracking: trackMoreMenu, respmore: obRespMoreMenu, charm: charmPop, attach: attachMenu })[name] || null
    }
    function pickReminderForTest(m) { reminder = m; command("reminder:" + m) }
    function pickShowAsForTest(k) { showAs = k; command("showAs:" + ({ Free: "free", WorkingElsewhere: "workingElsewhere", Tentative: "tentative", Busy: "busy", Oof: "oof" })[k]) }
    /// "RSVP to <title> with note" (the card's answer ▾ ▸ RSVP with note).
    function openRsvpNote() { rsvpDialog.openFor() }
    function openRsvpNoteForTest() { rsvpDialog.openFor() }
    readonly property bool rsvpNoteOpen: rsvpDialog.visible
    function closeRsvpNoteForTest() { rsvpDialog.close() }
    function confirmRsvpNoteForTest(response, note) { rsvpNote.text = note || ""; rsvpDialog.response = response; respond(response, true, note || "", false); rsvpDialog.close() }

    // ── Outlook's form: its parts ───────────────────────────────────
    property bool copilotReschedule: false
    property bool rebookRooms: false
    /// Response options' Allow forwarding (Outlook's DoNotForwardMeeting).
    property bool allowForwarding: true
    /// What Outlook's form reads of the event beyond Graph (GetCalendarEvent,
    /// event_form::outlook_event), set by the calendar as the page opens.
    property var outlookInfo: ({})
    /// The switches as Outlook had them: Send carries only what changed
    /// (Response options, Rebook declined rooms, the Copilot reschedule
    /// switch with its acceptable times), as Outlook's form does (winpc,
    /// 2026-11-24: toggling one back takes Send away again).
    property var outlookAtLoad: ({})
    /// Acceptable times: the days ("yyyy-MM-dd") and the times of day
    /// ([from, to] minutes: Morning 0..720, Midday 720..780, Afternoon
    /// 780..1440, Custom).
    property var acceptDays: []
    property var acceptTimes: []
    /// A series' acceptable weekdays (0 Sunday … 6 Saturday, in the order
    /// picked; Outlook starts Monday to Friday); the series' own days are
    /// always in (`seriesWeekdays`).
    property var acceptWeekdays: [1, 2, 3, 4, 5]
    /// Acceptable times for the series (weekdays instead of dates).
    readonly property bool acceptSeries: outlookEdit && !!recurrence && !(isSeries && scope === "occurrence")
    /// The series' days as Outlook takes them: a weekly series' days, every
    /// day of a daily one, else its start's weekday.
    readonly property var seriesWeekdays: {
        const r = recurrence
        if (!r) return []
        if (r.unit === "week") return r.days.slice().sort()
        if (r.unit === "day" && r.interval === 1) return [0, 1, 2, 3, 4, 5, 6]
        return [startAt.getDay()]
    }
    // Turning on "let Copilot reschedule" starts Acceptable times afresh,
    // as Outlook's form does.
    onCopilotRescheduleChanged: if (copilotReschedule && !loading) {
        acceptDays = defaultAcceptDays(); acceptWeekdays = [1, 2, 3, 4, 5]; acceptTimes = [[0, 720], [720, 780], [780, 1440]]
    }
    /// Reminder ▸ Add email reminder: [{id, offset, message, sendOption}].
    property var emailReminders: []
    /// The event's attachments ([{id, name, size, contentType}]) and the
    /// Loop components put in the body (their links, Send's DocLinks).
    property var attachments: []
    property var docLinks: []
    /// Time suggestions ([{start, end, available, total, confidence}]) for
    /// the panel's times and attendees (suggestionsKey).
    property var timeSuggestions: []
    property string suggestionsKey: ""
    property bool suggestionsLoading: false
    /// The meeting's Facilitator option (null until read).
    property var facilitatorOn: null
    /// The right column's pane instead of Tracking: "graphics" (Insert
    /// emoji, images and stickers) or "accessibility".
    property string sidePane: ""
    onSidePaneChanged: if (sidePane) paneOpen = true
    /// The Loop component put in the body: {key, url, driveId, itemId, title}.
    property var bodyLoop: null
    /// A calendar request of the page ("outlookEvent", "findTimes",
    /// "emailReminders", "newCategory", "attachFile", "deleteAttachment",
    /// "attachmentFile", "eventOptions", "setEventOptions",
    /// "eventFacilitator", "uploadShare", "shareLink", "graphics",
    /// "graphicsThemes", "graphicsFile", "driveFolders", "createFolder",
    /// "editorOptions", "setEditorOptions"); the answer comes back in
    /// actionDone().
    signal calendarCall(string op, var args)
    onOutlookInfoChanged: {
        const o = outlookInfo || {}
        if (o.allowForwarding === undefined) return
        allowForwarding = o.allowForwarding
        responseRequested = o.requestResponses !== false
        hideAttendees = !!o.hideAttendees
        rebookRooms = !!o.rebookRooms
        copilotReschedule = o.managed === 1
        if ((o.intentDays || []).length) acceptDays = o.intentDays.slice()
        if ((o.intentWeekdays || []).length) acceptWeekdays = o.intentWeekdays.map(n => dayNames.indexOf(n)).filter(i => i >= 0)
        if ((o.intentTimes || []).length) acceptTimes = o.intentTimes.map(t => [t[0], t[1]])
        emailReminders = (o.inboxReminders || []).slice()
        attachments = (o.attachments || []).slice()
        outlookAtLoad = { allowForwarding: allowForwarding, requestResponses: responseRequested, hideAttendees: hideAttendees,
                          rebookRooms: rebookRooms, managed: copilotReschedule, intent: intentJson() }
    }
    /// What Send carries beyond the form's fields (event_form::form_updates).
    function outlookChanges() {
        const a = outlookAtLoad, c = {}
        if (a.allowForwarding === undefined) return c
        if (allowForwarding !== a.allowForwarding) c.allowForwarding = allowForwarding
        if (responseRequested !== a.requestResponses) c.requestResponses = responseRequested
        if (hideAttendees !== a.hideAttendees) c.hideAttendees = hideAttendees
        if (rebookRooms !== a.rebookRooms) c.rebookRooms = rebookRooms
        const intent = intentJson()
        if (copilotReschedule !== a.managed || (copilotReschedule && intent !== a.intent)) c.managed = { on: copilotReschedule, intent: copilotReschedule ? intent : "" }
        if (docLinks.length) c.docLinks = docLinks
        return c
    }
    readonly property var outlookDiff: outlookChanges()
    readonly property bool outlookChanged: Object.keys(outlookDiff).length > 0
    function isoDay(d) { const p = n => (n < 10 ? "0" : "") + n; return d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) }
    /// Acceptable days as Outlook's form starts them: the next five
    /// weekdays from today (winpc 2026-11-24: Tue 24 to Fri 27 and Mon 30).
    function defaultAcceptDays() {
        const out = [], d = new Date(); d.setHours(0, 0, 0, 0)
        while (out.length < 5) { if (d.getDay() > 0 && d.getDay() < 6) out.push(isoDay(d)); d.setDate(d.getDate() + 1) }
        return out
    }
    /// Outlook's Intent (event_form::intent_json): days as Date filters (a
    /// run "a..b", a single day alone), a series' as DayOfWeek filters (its
    /// own days first, then the picked ones), times as TimeOfDay minute
    /// ranges.
    function intentJson() {
        const days = acceptSeries ? [] : acceptDays.slice().sort(), runs = []
        if (acceptSeries) {
            const seen = []
            for (const d of seriesWeekdays.concat(acceptWeekdays)) if (seen.indexOf(d) < 0) { seen.push(d); runs.push({ FilterType: "DayOfWeek", FilterValue: dayNames[d] }) }
        }
        const next = s => { var d = new Date(s + "T00:00:00"); d.setDate(d.getDate() + 1); return isoDay(d) }
        for (let i = 0; i < days.length;) {
            let j = i
            while (j + 1 < days.length && days[j + 1] === next(days[j])) j++
            runs.push({ FilterType: "Date", FilterValue: i === j ? days[i] : days[i] + ".." + days[j] })
            i = j + 1
        }
        const times = acceptTimes.map(t => ({ FilterType: "TimeOfDay", FilterValue: t[0] + ".." + t[1] }))
        const group = l => l.length === 0 ? null : l.length === 1 ? l[0] : { ConstraintType: "OR", Constraints: l }
        const parts = [group(runs), group(times)].filter(x => x)
        return JSON.stringify({ IntentConstraint: { ConstraintType: "AND", Constraints: parts }, Version: 1 })
    }
    /// Why "If conflicts arise, let Copilot reschedule this event." is
    /// greyed (Outlook's reasons, in its order); "" when it can be used.
    /// An occurrence keeps the switch but not Acceptable times.
    readonly property string rescheduleBlock: {
        const r = recurrence
        if (r && !(isSeries && scope === "occurrence") && (r.unit === "year" || r.unit === "month" || r.interval > 1))
            return r.unit === "month" ? qsTr("Events that happen on a specific date of the month can't be automatically rescheduled.")
                                      : qsTr("This event doesn't occur regularly enough to be automatically rescheduled.")
        const me = (event.organizer_address || root.me.mail || "").toLowerCase()
        const others = required.concat(optional).filter(p => (p.address || "").toLowerCase() !== me)
        if (others.length > 1) return qsTr("This feature currently works for personal events or events with just one other attendee in your organization.")
        if (allDay) return qsTr("All day events can't be automatically rescheduled.")
        if (showAs === "Oof") return qsTr("Out of office events can't be automatically rescheduled.")
        if (showAs === "Free") return qsTr("Events marked as Free can't be automatically rescheduled.")
        if (showAs === "Tentative") return qsTr("Events marked as Tentative can't be automatically rescheduled.")
        if (durationMin > 60) return qsTr("Events that are longer than 1 hour can’t be automatically rescheduled.")
        if (isSeries && scope === "occurrence") return qsTr("You can turn automatic rescheduling on or off for this occurrence, but to make other changes, edit the event series.")
        return ""
    }
    readonly property bool rescheduleSwitchLive: outlookEdit && (!rescheduleBlock || (isSeries && scope === "occurrence"))
    readonly property bool acceptableLive: outlookEdit && !rescheduleBlock

    // ── Time suggestions ────────────────────────────────────────────
    /// What the suggestions are for: the attendees, the times and the
    /// repeat (a new key asks again while the panel is open).
    function suggestionsWant() {
        const series = !!recurrence && !(isSeries && scope === "occurrence")
        return JSON.stringify([allMails(), startAt.getTime(), endAt.getTime(), series ? recurrenceKey(recurrence) : ""])
    }
    function askSuggestions() {
        if (!outlookEdit || !timeOpen || allDay || required.length + optional.length === 0) { if (required.length + optional.length === 0) timeSuggestions = []; return }
        const key = suggestionsWant()
        if (key === suggestionsKey) return
        suggestionsKey = key; suggestionsLoading = true
        const p = n => (n < 10 ? "0" : "") + n
        const local = d => isoDay(d) + "T" + p(d.getHours()) + ":" + p(d.getMinutes()) + ":00"
        const args = { key: key, existing: existing, duration: durationMin,
                       attendees: required.map(a => ({ address: a.address })).concat(optional.map(a => ({ address: a.address, optional: true }))) }
        const r = recurrence
        if (r && !(isSeries && scope === "occurrence")) {
            const off = -r.start.getTimezoneOffset(), sign = off >= 0 ? "+" : "-", ao = Math.abs(off)
            const zone = sign + p(Math.floor(ao / 60)) + ":" + p(ao % 60)
            const pattern = { type: ({ day: "daily", week: "weekly", month: "absoluteMonthly", year: "absoluteYearly" })[r.unit], interval: r.interval, firstDayofWeek: "Sunday" }
            if (r.unit === "week") pattern.daysOfWeek = r.days.slice()
            if (r.unit === "month" || r.unit === "year") pattern.dayOfMonth = r.start.getDate()
            if (r.unit === "year") pattern.month = r.start.getMonth() + 1
            args.recurrence = { pattern: pattern, range: r.end ? { type: "endDate", startDate: isoDay(r.start) + "T00:00:00" + zone, endDate: isoDay(r.end) + "T00:00:00" + zone }
                                                         : { type: "noEnd", startDate: isoDay(r.start) + "T00:00:00" + zone } }
        } else {
            // From the event's start: 9 days to look in, the best of 5.
            const to = new Date(startAt); to.setDate(to.getDate() + 9)
            const last = new Date(startAt); last.setDate(last.getDate() + 5)
            args.from = local(startAt); args.to = local(to); args.query = "Date:" + isoDay(startAt) + ".." + isoDay(last)
        }
        calendarCall("findTimes", args)
    }
    onTimeOpenChanged: if (timeOpen) askSuggestions()
    Timer { id: suggestTimer; interval: 400; onTriggered: root.askSuggestions() }
    // A series starts on the Start date and moves with it, as in Teams 26334's panel; the
    // start it had before is kept while only the time changes (TASK-1015).
    property var startSeen: null
    onStartAtChanged: {
        const was = startSeen, r = recurrence
        startSeen = new Date(startAt)
        const moved = r && SeriesStart.afterMove({ loading: loading, occurrence: isSeries && scope === "occurrence", start: r.start, end: r.end, from: was, to: startAt })
        if (moved) {
            // (A series as read stays so: only its range's dates move, the
            // pattern stays the one read, TASK-1015. Its reading and what was
            // already changed of it go with it, TASK-1065; moving the Start
            // date adds no mark of its own.)
            recurrence = SeriesKept.keepRead(r, makeRecurrence(r.unit, r.interval, r.days, moved.start, moved.end))
        }
        if (timeOpen) suggestTimer.restart()
    }
    onEndAtChanged: if (timeOpen) suggestTimer.restart()
    onRecurrenceChanged: if (timeOpen) suggestTimer.restart()
    /// Picking a suggestion: its times (a series keeps its repeat).
    /// A suggestion's time: UTC ("…Z") or the zone's wall time.
    function slotTime(t) {
        const m = /^(\d+)-(\d+)-(\d+)[T ](\d+):(\d+)(?::(\d+))?(Z?)/.exec(t || "")
        if (!m) return null
        return m[7] ? new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5])) : new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5])
    }
    function pickSuggestion(s) {
        const a = slotTime(s.start), b = slotTime(s.end)
        if (!a || !b) return
        if (recurrence && !(isSeries && scope === "occurrence")) {
            const n = new Date(startAt); n.setHours(a.getHours(), a.getMinutes(), 0, 0)
            startAt = n; endAt = new Date(n.getTime() + (b - a))
        } else { startAt = a; endAt = b }
        markDirty()
    }

    /// A calendar answer for the page (CalendarView forwards them).
    function actionDone(op, r, error) {
        if (op === "findTimes") {
            if (r.key !== undefined && r.key !== suggestionsKey) return
            suggestionsLoading = false
            timeSuggestions = error ? [] : (r.suggestions || [])
        } else if (op === "attachFile" && !error && r.id) { attachments = attachments.concat([r]); markDirty() }
        else if (op === "deleteAttachment" && !error) { attachments = attachments.filter(a => a.id !== r.attachmentId); markDirty() }
        else if (op === "attachmentFile" && !error && r.path) { if (!r.download) backend.openLocalPath(r.path) }
        // (Preview of a kind it won't open, a program or a page: why.)
        else if (op === "attachmentFile" && error) backend.statusText = error
        else if ((op === "eventOptions" || op === "setEventOptions") && !error) {
            if (r.facilitator !== undefined && r.facilitator !== null) facilitatorOn = r.facilitator
            // (The dialog takes the options by name.)
            const byName = {}
            for (const o of r.options || []) byName[o.name] = o
            if (optionsWanted) { optionsWanted = false; meetingOptions.options = byName; meetingOptions.people = r; meetingOptions.open() }
            else if (op === "setEventOptions") { meetingOptions.options = byName; meetingOptions.people = r }
        }
        else if ((op === "personalMeetingOptions" || op === "setPersonalMeetingOptions") && r.draft !== undefined && r.draft !== personalDraft) return
        else if ((op === "personalMeetingOptions" || op === "setPersonalMeetingOptions") && !error) {
            if (op === "personalMeetingOptions") personalOptionsPending = false
            // (the draft's first meeting stays its meeting)
            if (r.meeting && !personalMeeting) personalMeeting = r.meeting
            const byName = {}
            for (const o of r.options || []) byName[o.name] = o
            meetingOptions.options = byName
            meetingOptions.people = { translations: r.translations || {} }
            if (optionsWanted) { optionsWanted = false; meetingOptions.open() }
        }
        else if (op === "personalMeetingOptions" && error) { optionsWanted = false; personalOptionsPending = false }
        else if (op === "eventFacilitator" && !error) facilitatorOn = !!r.facilitator
        else if ((op === "uploadShare" || op === "shareLink") && !error && r.url) insertFileLink(r.url, r.name || "", r.icon || "")
        else if (op === "graphics") graphicsPane.answer(r, error)
        else if (op === "graphicsThemes") graphicsPane.themesAnswer(r, error)
        else if (op === "graphicsFile" && !error && r.path) insertStockImage(r)
        else if (op === "driveFolders" || op === "createFolder") uploadTo.answer(op, r, error)
        else if (op === "editorOptions" || op === "setEditorOptions") editorSettings.answer(op, r, error)
    }
    property bool optionsWanted: false
    /// A OneDrive file's link at the cursor, as Outlook's Share link and
    /// Upload and share put it (captured 2026-11-24): its read-only link
    /// entity, `<a … class="OWAAutoLink eScj0 none" data-loopstyle="linkonly"
    /// style="…background-color:rgb(250,250,250)">` with the file-type icon
    /// (16 px) before the file's name.
    function insertFileLink(url, name, icon) {
        editor.forceActiveFocus()
        const id = "OLK_Beautified_" + ([8, 4, 4, 4, 12].map(n => Array.from({ length: n }, () => Math.floor(Math.random() * 16).toString(16)).join("")).join("-"))
        const a = "<a href=\"" + theme.esc(url) + "\" rel=\"noopener noreferrer\" id=\"" + id + "\" class=\"OWAAutoLink eScj0 none\" data-loopstyle=\"linkonly\""
                + " style=\"padding: 0px 1px; border-radius: 2px; user-select: text; background-color: rgb(250, 250, 250);\" data-ogsc=\"\">"
                + "<img src=\"" + theme.esc(icon) + "\" class=\"suRDx\" alt=\"\" role=\"presentation\" width=\"18\" height=\"18\" style=\"width: 16px; height: 16px; vertical-align: middle; padding: 0px 2px 2px 0px;\">"
                + theme.esc(name || url) + "</a>"
        const entity = "<span class=\"entityDelimiterBefore\">​</span><span class=\"_Entity _EType_OWALink _EId_OWALink _EReadonly_1\" style=\"display: inline-block;\"><span>"
                     + a + "</span></span><span class=\"entityDelimiterAfter\">​</span>"
        const l = Object.assign({}, bodyLinks); l[url] = entity; bodyLinks = l
        editor.insert(editor.cursorPosition, "\u200B" + fileLinkShown(a) + "\u200B")
        markDirty()
    }
    /// A stock image or sticker in the body (Outlook's, captured
    /// 2026-11-24): the local copy shows (a stock image at its own size up
    /// to the body's 729 px, a sticker 100 x 100); the body keeps it as a
    /// data address, a stock image as a JPEG at quality 50.
    function insertStockImage(r) {
        const local = "file://" + r.path
        const alt = theme.esc(r.alt || "")
        const p = Object.assign({}, bodyPictures)
        p[local] = r.sticker ? "<img src=\"" + r.dataUri + "\" alt=\"" + alt + "\" width=\"100\" height=\"100\" style=\"width: 100px; height: 100px; max-width: 729px;\">"
                             : "<img src=\"" + r.dataUri + "\" alt=\"" + alt + "\" style=\"max-width: 729px;\">"
        bodyPictures = p
        editor.forceActiveFocus()
        let w = 100, h = 100
        if (!r.sticker) { const k = Math.min(1, 729 / Math.max(1, r.width)); w = Math.round(r.width * k); h = Math.round(r.height * k) }
        // (The address escaped for its attribute; bodyHtml finds it again
        // by the same escaped form.)
        editor.insert(editor.cursorPosition, "<img src=\"" + theme.esc(local) + "\" width=\"" + w + "\" height=\"" + h + "\" />")
        markDirty()
    }
    function insertEmoji(e) {
        editor.forceActiveFocus()
        editor.insert(editor.cursorPosition, e)
        markDirty()
    }
    /// "20 bytes", "12 KB", "3.4 MB", as Outlook's file chip.
    function sizeLabel(n) {
        n = Number(n || 0)
        if (n < 1024) return qsTr("%n bytes", "", n)
        if (n < 1024 * 1024) return qsTr("%1 KB").arg(Math.round(n / 1024))
        return qsTr("%1 MB").arg((n / 1024 / 1024).toFixed(1))
    }
    function pickOneDrive() { oneDrivePicker.entry = "home"; oneDrivePicker.open() }
    /// Insert Loop component: one Loop component under the text (Outlook
    /// puts one at a time at the cursor; OST keeps it under the text).
    function insertBodyLoop() {
        if (bodyLoop) return
        bodyLoop = { key: "evloop" + Date.now().toString(36), url: "", driveId: "", itemId: "", title: "", description: "", linking: false }
        markDirty()
    }
    /// The time row's text: "Wed 12/2/2026 9:00 PM - 9:30 PM", or for a
    /// series Outlook's sentence ("Occurs every Monday from 9:00 PM to
    /// 9:30 PM effective Mon 11/30/2026 until Mon 5/17/2027").
    function timeLine() {
        const day = theme.fmtDate(startAt, "ddd M/d/yyyy")
        const showSeries = outlookEdit && !!recurrence && (!isSeries || scope !== "occurrence")
        if (!showSeries) return allDay ? day + " " + qsTr("All day") : day + " " + fmtTime(startAt) + " - " + fmtTime(endAt)
        const r = recurrence
        const head = r.unit === "day" ? (r.interval === 1 ? qsTr("Occurs every day") : qsTr("Occurs every %1 days").arg(r.interval))
            : r.unit === "week" ? (r.interval === 1 ? qsTr("Occurs every %1").arg(daysText(r.days)) : qsTr("Occurs every %1 weeks on %2").arg(r.interval).arg(daysText(r.days)))
            : r.unit === "month" ? qsTr("Occurs day %1 of every month").arg(r.start.getDate())
            : qsTr("Occurs every %1 %2").arg(monthLabels[r.start.getMonth()]).arg(r.start.getDate())
        const when = allDay ? "" : " " + qsTr("from %1 to %2").arg(fmtTime(startAt)).arg(fmtTime(endAt))
        const from = " " + qsTr("effective %1").arg(theme.fmtDate(r.start, "ddd M/d/yyyy"))
        const until = r.end ? " " + qsTr("until %1").arg(theme.fmtDate(r.end, "ddd M/d/yyyy")) : ""
        return head + when + from + until
    }
    FileDialog {
        id: pictureDialog
        title: qsTr("Insert pictures inline")
        nameFilters: [qsTr("Images (*.png *.jpg *.jpeg *.gif *.bmp)")]
        // Shown from OST's own copy: rich text reads local pictures only
        // from OST's folders (TASK-0583).
        onAccepted: {
            const copied = chatBackend.composePictureCopy(root.localPath(selectedFile))
            if (!copied) return
            editor.insert(editor.cursorPosition, "<img src=\"" + theme.esc("file://" + JSON.parse(copied).path) + "\" />")
            root.markDirty()
        }
    }
    function localPath(url) { return decodeURIComponent(String(url).replace(/^file:\/\//, "")) }
    // Attach ▸ Browse this computer: the file goes to the event at once
    // (Outlook's CreateAttachmentFromLocalFile).
    FileDialog {
        id: attachDialog
        title: qsTr("Browse this computer")
        onAccepted: root.calendarCall("attachFile", { path: root.localPath(selectedFile) })
    }
    // Attach ▸ Upload and share: the file, then "Upload to" (OneDrive ▸
    // Attachments), then its link in the body.
    FileDialog {
        id: uploadFileDialog
        title: qsTr("Upload and share")
        onAccepted: uploadTo.openFor(root.localPath(selectedFile))
    }
    // "Upload to" (Outlook's, with Change location: OutlookUploadTo).
    OutlookUploadTo {
        id: uploadTo
        form: root
        onUpload: (path, folderId) => root.calendarCall("uploadShare", { path: path, folderId: folderId })
    }
    // Attach ▸ OneDrive: OneDrive's picker; Share link puts the file's link
    // in the body.
    CloudPicker {
        id: oneDrivePicker
        single: true
        confirmLabel: qsTr("Share link")
        onAttached: files => {
            const f = files && files[0]
            if (f) root.calendarCall("shareLink", { driveId: f.drive_id || "", itemId: f.id || "", name: f.name || "" })
        }
    }
    // Options: Teams' Meeting options dialog for the event's meeting.
    MeetingOptionsDialog {
        id: meetingOptions
        onApply: changes => {
            if (root.personalMeeting && !root.existing) root.calendarCall("setPersonalMeetingOptions", { meeting: root.personalMeeting, changes: changes, draft: root.personalDraft })
            else root.calendarCall("setEventOptions", { joinUrl: root.event.join_url, changes: changes })
        }
        onUpgrade: root.upgradeRequested()
    }
    /// A personal account's new meeting, made when its Meeting options
    /// first open (the scheduling service's answer); Save books it.
    property var personalMeeting: null
    /// Which draft the personal options' answers are for (a new form
    /// ignores the answers of the one before).
    property int personalDraft: 0
    signal upgradeRequested()
    /// A Meeting options request is on its way (a second click waits for
    /// it, so a draft makes one meeting).
    property bool personalOptionsPending: false
    function openPersonalOptions() {
        if (personalOptionsPending) return
        personalOptionsPending = true
        optionsWanted = true
        calendarCall("personalMeetingOptions", { meeting: personalMeeting, draft: personalDraft })
    }
    // Reminder ▸ Add email reminder (Outlook's "Email reminder" dialog).
    OutlookEmailReminder {
        id: emailReminderDialog
        meeting: root.hasInvitees
        eventStart: root.startAt
        onSaved: list => { root.emailReminders = list; root.calendarCall("emailReminders", { reminders: list }) }
    }
    // Categories ▸ New category (Outlook's "Create new category").
    OutlookNewCategory {
        id: newCategoryDialog
        existing: (root.categories || []).map(c => c.name)
        onCreated: (name, color) => {
            const l = root.eventCategories.concat([name])
            root.eventCategories = l
            root.calendarCall("newCategory", { name: name, color: color, categories: l })
        }
    }
    // Editor: Microsoft Editor Settings (kept in your Outlook options, as
    // Outlook keeps them).
    OutlookEditorSettings { id: editorSettings; form: root }
    // A person in the attendees row (Outlook's pill: 34 tall, a 0.67
    // #D1D1D1 edge; the 28 px picture 2.67 in, the name 12 px 40.67 in, a
    // 20 px ✕ 8 after it, 10.67 to the edge).
    component OutlookChip: Rectangle {
        id: oc
        property string name
        /// Their picture by address, as Teams 26334's chip shows it (TASK-0750).
        property string address
        signal remove()
        width: 40.67 + ocName.implicitWidth + 8 + 20 + 10.67; height: 34; radius: 17
        color: theme.surface; border.width: 0.67; border.color: theme.stroke
        Avatar { x: 2.67; y: 3; size: 28; name: oc.name; photoId: oc.address ? "mail:" + oc.address : ""; colorful: true }
        Text { id: ocName; x: 40.67; y: 8.33; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: oc.name; font.family: theme.font; font.pixelSize: 12; color: theme.text }
        Item {
            x: 40.67 + ocName.implicitWidth + 8; y: 7; width: 20; height: 20
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.textStrong }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: oc.remove() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Remove %1").arg(oc.name)
        }
        Accessible.role: Accessible.ListItem
        Accessible.name: oc.name
    }
    // A place's chip in Outlook's place field (Teams 26304 on testpc2,
    // 2026-12-17, cal30): a 34 tall pill, #FFFFFF with a 1 px #E0E0E0 edge
    // (Dark and High contrast #292929, #525252). A room's: its 28 px
    // #5B5FC7 circle 3 in with its 14 px door white, the name (12/16,
    // #242424, else #FFFFFF) at 41 and its free/busy (10/14, "Available"
    // #0E700E, else #54B054) under it. Any other place's: the name alone at
    // 15, 7 down. Remove (a 20 px x, #424242, else #D6D6D6) 8 after the
    // text, 11 from the end.
    component OutlookPlaceChip: Rectangle {
        id: orc
        readonly property Theme th: theme
        /// The chip: {name, room, status, free, color, width, remove}.
        property var chip: ({})
        width: orc.chip.width || 0; height: 34; radius: 17
        color: orc.th.pick("#FFFFFF", "#292929", "#292929")
        border.width: 1; border.color: orc.th.pick("#E0E0E0", "#525252", "#525252")
        Rectangle {
            visible: !!orc.chip.room
            x: 3; anchors.verticalCenter: parent.verticalCenter
            width: 28; height: 28; radius: 14
            color: "#5B5FC7"
            // (Teams 26334's glyph: Fluent's filled conference room at 14,
            // cal34.)
            FluentIcon { anchors.centerIn: parent; name: "conference-room-20-filled"; size: 14; color: "#FFFFFF" }
        }
        Text { x: orc.chip.room ? 41 : 15; y: orc.chip.room ? 2.5 : 7; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: orc.chip.name || ""; font.family: orc.th.font; font.pixelSize: 12; color: orc.th.pick("#242424", "#FFFFFF", "#FFFFFF") }
        Text {
            visible: !!orc.chip.room && !!orc.chip.status
            x: 41; y: 17.5; height: 14; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText
            text: orc.chip.status || ""; font.family: orc.th.font; font.pixelSize: 10
            color: orc.chip.free ? orc.th.pick("#0E700E", "#54B054", "#54B054") : (orc.chip.color || orc.th.textSecondary)
        }
        // (By keyboard too: a Tab stop, Space or Enter.)
        PopupCloseButton {
            visible: !!orc.chip.remove
            x: parent.width - 11 - 20; y: 7; width: 20; height: 20
            th: orc.th; hoverFill: false
            glyph: orc.th.pick("#424242", "#D6D6D6", "#D6D6D6")
            label: orc.chip.status ? qsTr("Remove %1, availability %2").arg(orc.chip.name || "").arg(orc.chip.status) : qsTr("Remove %1").arg(orc.chip.name || "")
            onClicked: if (orc.chip.remove) orc.chip.remove()
        }
        Accessible.role: Accessible.StaticText
        Accessible.name: orc.chip.status ? orc.chip.name + ", " + orc.chip.status : (orc.chip.name || "")
    }
    // A field row's button (Tracking, Scheduler, Options: 31.33 tall, the
    // glyph 6.67 in, the label 14/600 #424242 6 after it, 6.67 to the
    // edge; Response options and Location settings: the glyph and a 12 px
    // ▾, 49.33 x 32).
    component OutlookFieldButton: Rectangle {
        id: ofb
        property string icon
        property string label
        property string accessible: ""
        property bool chevron: false
        signal clicked()
        width: label ? 6.67 + 20 + 6 + ofbText.implicitWidth + 6.67 : 6.67 + 20 + 4 + 12 + 6.67
        height: label ? 31.33 : 32; radius: 4
        color: ofbHover.hovered ? theme.rowHover : "transparent"
        FluentIcon { x: 6.67; anchors.verticalCenter: parent.verticalCenter; name: ofb.icon; size: 20; color: theme.onFill(ofb, theme.textStrong) }
        Text { id: ofbText; visible: !!ofb.label; x: 32.67; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ofb.label; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(ofb, theme.textStrong) }
        FluentIcon { visible: ofb.chevron; x: 30.67; y: 10.67; name: "chevron-down-12"; size: 12; color: theme.onFill(ofb, theme.textStrong) }
        HoverHandler { id: ofbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ofb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: ofb.accessible || ofb.label
    }
    // Outlook's switch: 40 x 20, a 0.67 #616161 edge off (#E0E0E0 when
    // greyed) with the 14 px knob at the left; on: brand with a white knob
    // at the right (greyed: #F0F0F0 with a #BDBDBD knob).
    component OutlookSwitch: Rectangle {
        id: osw
        property bool on: false
        property bool enabledState: true
        property string accessible
        signal toggled()
        width: 40; height: 20; radius: 10
        color: osw.on ? (osw.enabledState ? theme.checkedFill : theme.pick("#F0F0F0", "#3D3D3D", "#000000")) : "transparent"
        border.width: osw.on ? 0 : 0.67
        border.color: osw.enabledState ? theme.textSecondary : theme.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
        Rectangle {
            x: osw.on ? 23 : 3; anchors.verticalCenter: parent.verticalCenter
            width: 14; height: 14; radius: 7
            color: !osw.enabledState ? theme.disabled : osw.on ? theme.onFill(osw, "white") : theme.textSecondary
        }
        HoverHandler { enabled: osw.enabledState; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: osw.enabledState; onTapped: osw.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.name: osw.accessible
        Accessible.checked: osw.on
    }
    // Response options / Location settings: a Fluent menu of switch rows
    // (the label 6 in, the switch 6 after the widest label, 8 from the
    // edge; rows 32 tall, 2 apart) and an optional row after a divider.
    component OutlookSwitchMenu: Popup {
        id: osm
        property var rows: []
        property string tail: ""
        signal toggled(int index)
        signal tailPicked()
        padding: 4
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4 }
        FontMetrics { id: osmMetrics; font.family: theme.font; font.pixelSize: 14 }
        readonly property real labelW: Math.max(0, ...osm.rows.map(r => osmMetrics.advanceWidth(r.label) + (r.info ? 30 : 0)))
        contentItem: Column {
            spacing: 2
            Repeater {
                model: osm.rows
                Rectangle {
                    id: osmRow
                    required property var modelData
                    required property int index
                    width: 6 + osm.labelW + 6 + 40 + 8; height: modelData.info ? 36.5 : 32; radius: 4
                    color: osmHover.hovered ? theme.menuHover : "transparent"
                    Text { x: 6; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: osmRow.modelData.label; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(osmRow, theme.textStrong) }
                    FluentIcon {
                        visible: !!osmRow.modelData.info; x: osmRow.width - 8 - 40 - 6 - 24 + 4; anchors.verticalCenter: parent.verticalCenter; name: "info-16-regular"; size: 16; color: theme.textStrong
                        HoverHandler { id: osmInfoHover }
                        ToolTip.visible: osmInfoHover.hovered && typeof osmRow.modelData.info === "string"
                        ToolTip.text: typeof osmRow.modelData.info === "string" ? osmRow.modelData.info : ""
                        Accessible.role: Accessible.StaticText
                        Accessible.name: ToolTip.text
                    }
                    OutlookSwitch { x: osmRow.width - 8 - 40; anchors.verticalCenter: parent.verticalCenter; on: osmRow.modelData.on; accessible: osmRow.modelData.label; onToggled: osm.toggled(osmRow.index) }
                    HoverHandler { id: osmHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: osm.toggled(osmRow.index) }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: osmRow.modelData.label
                    Accessible.checked: osmRow.modelData.on
                }
            }
            Item { visible: !!osm.tail; width: 1; height: 8.67; Rectangle { y: 4; width: 6 + osm.labelW + 6 + 40 + 8; height: 1; color: theme.dividerSoft } }
            Rectangle {
                id: osmTail
                visible: !!osm.tail
                width: 6 + osm.labelW + 6 + 40 + 8; height: 32; radius: 4
                color: osmTailHover.hovered ? theme.menuHover : "transparent"
                Text { x: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: osm.tail; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(osmTail, theme.textStrong) }
                HoverHandler { id: osmTailHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { osm.close(); osm.tailPicked() } }
                Accessible.role: Accessible.MenuItem
                Accessible.name: osm.tail
            }
        }
    }
    // The body's toolbar buttons: 32 x 32, radius 2, the 20 px glyph
    // centred (the emoji's 22); Attach 46 wide with a 16 px ▾.
    component OutlookToolButton: Rectangle {
        id: otb
        property string icon
        property string tip
        property bool chevron: false
        property bool checked: false
        property int glyph: 20
        property color iconColor: theme.textStrong
        signal clicked()
        width: chevron ? 46 : 32; height: 32; radius: 2
        color: otb.checked ? theme.pick("#E0E0E0", "#3D3D3D", "#1AEBFF") : otbHover.hovered ? theme.rowHover : "transparent"
        FluentIcon { x: otb.chevron ? 3 : (32 - otb.glyph) / 2; anchors.verticalCenter: parent.verticalCenter; name: otb.icon; size: otb.glyph; color: theme.onFill(otb, otb.iconColor) }
        FluentIcon { visible: otb.chevron; x: 27; y: 8; name: "chevron-down-16"; size: 16; color: theme.onFill(otb, theme.textStrong) }
        HoverHandler { id: otbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: otb.clicked() }
        ToolTip.visible: otbHover.hovered
        ToolTip.text: otb.tip
        ToolTip.delay: 600
        Accessible.role: Accessible.Button
        Accessible.name: otb.tip
    }
    // The time row's panel (Outlook's, measured on winpc 2026-11-24): a
    // white surface (radius 4, the depth-16 shadow); "Start date", "Start
    // time", "End time" 12 px #707070 over their fields (200.67 / 120 / 120
    // x 32 with a 0.67 #D1D1D1 line under them) at 16.67, 244.33, 379.33,
    // 36.67 down; the time zone (a brand globe) at 503.33; All day and
    // Recurring 93.67 down (a series: All day at 551 in the first row and
    // the repeat in the second: Repeat every, the count and unit, the
    // weekday circles 43 apart from 239, Until and its date, Remove).
    component OutlookTimePanel: FluentSurface {
        id: otp
        depth: 16; radius: 4; color: theme.surface
        readonly property bool seriesForm: root.seriesScoped && root.scope !== "occurrence"
        readonly property real repeatY: seriesForm ? 91.67 : 141
        readonly property bool repeatShown: !!root.recurrence && !(root.seriesScoped && root.scope === "occurrence")
        property alias suggestItem: suggestBox
        readonly property real fieldsBottom: repeatShown ? repeatY + 35 : 93.67 + 32
        // Time suggestions (winpc 2026-11-24): the heading 12 under All
        // day (15 under a repeat), its rows 44 under the heading.
        readonly property bool suggestionsShown: root.required.length + root.optional.length > 0 && !root.allDay
        readonly property real suggestY: fieldsBottom + (repeatShown ? 15 : 12)
        readonly property real fullHeight: suggestionsShown ? suggestY + 44 + Math.max(1, root.timeSuggestions.length) * 48 - 8 + 16 : fieldsBottom + 16
        // Outlook's panel shows what fits (245 tall for one event, 289
        // for a series as measured) and scrolls the rest.
        height: Math.min(fullHeight, suggestionsShown ? (repeatShown ? 289 : 245) : fullHeight)
        TapHandler {}
        Flickable {
            id: otpFlick
            anchors.fill: parent
            contentHeight: otp.fullHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            ScrollBar.vertical: ScrollBar { policy: otpFlick.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
        Item {
            width: otp.width; height: otp.fullHeight
        Repeater {
            model: [[qsTr("Start date"), 16.67, 200.67], [qsTr("Start time"), 244.33, 120], [qsTr("End time"), 379.33, 120]]
            Item {
                id: otpField
                required property var modelData
                required property int index
                x: modelData[1]; width: modelData[2]; height: 72
                Text { x: 5; y: 16.67; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: otpField.modelData[0]; font.family: theme.font; font.pixelSize: 12; color: theme.pick("#707070", "#ADADAD", "#FFFFFF") }
                Item {
                    id: otpBox
                    y: 36.67; width: parent.width; height: 32
                    Text {
                        x: 6; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: otpField.index === 0 ? root.fmtDate(root.startAt) : root.fmtTime(otpField.index === 1 ? root.startAt : root.endAt)
                        font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                    }
                    FluentIcon { x: otpBox.width - (otpField.index === 0 ? 25 : 18); anchors.verticalCenter: parent.verticalCenter; name: otpField.index === 0 ? "calendar-ltr-20" : "chevron-down-12"; size: otpField.index === 0 ? 20 : 12; color: theme.textSecondary }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 0.67; color: theme.stroke }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { if (otpField.index === 0) otpDate.openPicker(); else timeList.show(otpBox, otpField.index === 2) } }
                    DatePickerField {
                        id: otpDate
                        visible: otpField.index === 0
                        bare: true; width: otpBox.width; height: otpBox.height
                        date: root.startAt
                        onPicked: d => { const n = new Date(root.startAt); n.setFullYear(d.getFullYear(), d.getMonth(), d.getDate()); root.setStart(n) }
                    }
                    Accessible.role: Accessible.ComboBox
                    Accessible.name: otpField.modelData[0]
                }
            }
        }
        Item {
            x: 503.33; y: 34.67; width: 32; height: 32
            FluentIcon { anchors.centerIn: parent; name: "globe-20"; size: 20; color: theme.brand }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Time zone")
        }
        Row {
            x: otp.seriesForm ? 551.33 : 28.67; y: otp.seriesForm ? 34.67 : 93.67; height: 32; spacing: 0
            Item {
                width: 32; height: 32
                Rectangle {
                    anchors.centerIn: parent; width: 16; height: 16; radius: 2
                    color: root.allDay ? theme.checkedFill : "transparent"; border.width: root.allDay ? 0 : 0.67; border.color: theme.textSecondary
                    FluentIcon { visible: root.allDay; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: "white" }
                }
                TapHandler { onTapped: { root.allDay = !root.allDay; root.markDirty() } }
                Accessible.role: Accessible.CheckBox
                Accessible.name: qsTr("All day")
                Accessible.checked: root.allDay
            }
            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("All day"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary; TapHandler { onTapped: { root.allDay = !root.allDay; root.markDirty() } } }
        }
        Rectangle {
            id: recurBtn
            visible: !otp.seriesForm && !root.isSeries
            x: 121.46; y: 93.67; width: 110.3; height: 32; radius: 4
            color: recurHover.hovered || root.recurrence ? theme.rowHover : "transparent"
            FluentIcon { x: 12.67; anchors.verticalCenter: parent.verticalCenter; name: "arrow-repeat-all-20"; size: 20; color: theme.onFill(recurBtn, root.recurrence ? theme.brand : theme.textStrong) }
            Text { x: 38.67; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Recurring"); font.family: theme.font; font.pixelSize: 14; color: theme.onFill(recurBtn, theme.textStrong) }
            HoverHandler { id: recurHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.recurrence = root.recurrence ? null : root.defaultSeries(); root.markDirty() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Make recurring")
        }
        // The repeat (a series, or a one-off made recurring).
        Item {
            visible: !!root.recurrence && !(root.seriesScoped && root.scope === "occurrence")
            y: otp.repeatY; width: parent.width; height: 35
            readonly property var r: root.recurrence
            Text { x: 18.67; y: 4; height: 26; verticalAlignment: Text.AlignVCenter; text: qsTr("Repeat every"); font.family: theme.font; font.pixelSize: 12; color: theme.pick("#707070", "#ADADAD", "#FFFFFF") }
            Rectangle {
                id: everyBox
                x: 90.84; y: 2; width: 49.55; height: 28; radius: 4; color: theme.inputFilled
                Text { x: 4; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.parent.r ? parent.parent.r.interval : ""; font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                FluentIcon { x: 25.56; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.pick("#8A8A8A", "#ADADAD", "#FFFFFF") }
                TapHandler { onTapped: everyMenu.open() }
                MenuPopup {
                    id: everyMenu
                    y: everyBox.height + 2
                    items: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(n => ({ label: String(n), checked: !!root.recurrence && root.recurrence.interval === n }))
                    onPicked: i => { const r = root.recurrence; root.recurrence = root.repeatTo(r.unit, i + 1, r.days, r.start, r.end); root.markDirty() }
                }
            }
            Rectangle {
                id: unitBox2
                x: 150.4; y: 2; width: 73.72; height: 28; radius: 4; color: theme.inputFilled
                Text { x: 4; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.parent.r ? ({ day: qsTr("day"), week: qsTr("week"), month: qsTr("month"), year: qsTr("year") })[parent.parent.r.unit] : ""; font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                FluentIcon { x: 49.71; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.pick("#8A8A8A", "#ADADAD", "#FFFFFF") }
                TapHandler { onTapped: unitMenu2.open() }
                MenuPopup {
                    id: unitMenu2
                    y: unitBox2.height + 2
                    items: [qsTr("day"), qsTr("week"), qsTr("month"), qsTr("year")].map((l, i) => ({ label: l, checked: !!root.recurrence && root.recurrence.unit === ["day", "week", "month", "year"][i] }))
                    onPicked: i => { const r = root.recurrence; root.recurrence = root.repeatTo(["day", "week", "month", "year"][i], r.interval, r.days, r.start, r.end); root.markDirty() }
                }
            }
            Repeater {
                // Monday first, as Outlook's circles.
                model: (parent.r && parent.r.unit === "week") ? [1, 2, 3, 4, 5, 6, 0] : []
                Rectangle {
                    id: wd
                    required property int modelData
                    required property int index
                    readonly property bool on: !!root.recurrence && root.recurrence.days.indexOf(modelData) >= 0
                    x: 239.11 + index * 43; y: 0; width: 32; height: 32; radius: 16
                    color: on ? theme.checkedFill : theme.pick("#EDEBE9", "#3D3D3D", "#000000")
                    Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: Qt.locale().dayName(wd.modelData, Locale.NarrowFormat); font.family: theme.font; font.pixelSize: 14; color: theme.onFill(wd, wd.on ? "white" : theme.pick("#201F1E", "#FFFFFF", "#FFFFFF")) }
                    TapHandler {
                        onTapped: {
                            const r = root.recurrence, d = r.days.slice(), k = d.indexOf(wd.modelData)
                            if (k >= 0) { if (d.length > 1) d.splice(k, 1) } else d.push(wd.modelData)
                            root.recurrence = root.repeatTo(r.unit, r.interval, d, r.start, r.end); root.markDirty()
                        }
                    }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: root.dayLabels[wd.modelData]
                    Accessible.checked: wd.on
                }
            }
            Text { x: 542.11; y: 4; height: 27.33; verticalAlignment: Text.AlignVCenter; text: qsTr("Until"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
            Rectangle {
                id: untilBox
                x: 573.03; y: -4; width: 99.01; height: 35.33; radius: 4; color: theme.inputFilled
                Text { x: 6.67; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.parent.r && parent.parent.r.end ? theme.fmtDate(parent.parent.r.end, "MMM d, yyyy") : qsTr("Select date"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                FluentIcon { x: 77.35; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 10; color: theme.textSecondary }
                TapHandler { onTapped: untilPicker.openPicker() }
                DatePickerField {
                    id: untilPicker
                    bare: true; width: untilBox.width; height: untilBox.height
                    date: root.recurrence && root.recurrence.end ? root.recurrence.end : root.startAt
                    minDate: root.startAt
                    onPicked: d => { const r = root.recurrence; root.recurrence = root.repeatTo(r.unit, r.interval, r.days, r.start, d); root.markDirty() }
                }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("End date")
            }
            Item {
                visible: !!parent.r && !!parent.r.end
                x: 672.04; y: -4; width: 27; height: 34
                FluentIcon { x: 6; y: 11; name: "delete-16"; size: 16; color: theme.brandLink }
                TapHandler { onTapped: { const r = root.recurrence; root.recurrence = root.repeatTo(r.unit, r.interval, r.days, r.start, null); root.markDirty() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Remove end date")
            }
        }
        // Time suggestions: the calendar glyph (20) at 16.67, "Time
        // suggestions" 12/600 at 44.67, ⓘ (18, "The best options in a 5-day
        // window") at 147.73; rows 715.67 x 40, 48 apart, from 44 under it
        // (radius 4, a 0.67 #D1D1D1 edge): one event "Tue 12/1" 12/600 at
        // 16.67, its times and "(30 min)" 12 px 16 after it, and how many
        // are free (a 14 px green person-available and the count, 14 px, 16.67
        // from the right); a series the repeat glyph (16) at 16.67, "Occurs
        // every Thursday" 12/600 at 48.67, the times, and "100% available"
        // (the glyph, the share 12/600, "available" 12).
        Item {
            id: suggestBox
            visible: otp.suggestionsShown
            x: 16.67; y: otp.suggestY; width: 715.67; height: 44 + Math.max(1, root.timeSuggestions.length) * 48 - 8
            FluentIcon { x: 0; y: 6; name: "calendar-ltr-20"; size: 20; color: theme.text }
            Text { id: tsHead; x: 28; y: 8; height: 16; verticalAlignment: Text.AlignVCenter; text: qsTr("Time suggestions"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.text }
            Item {
                x: 131.06; y: 2; width: 18; height: 28
                FluentIcon { x: 0; y: 6; name: "info-16-regular"; size: 18; color: theme.text }
                HoverHandler { id: tsInfoHover }
                ToolTip.visible: tsInfoHover.hovered
                ToolTip.text: qsTr("The best options in a 5-day window")
                Accessible.role: Accessible.StaticText
                Accessible.name: qsTr("The best options in a 5-day window")
            }
            Text {
                visible: root.timeSuggestions.length === 0
                x: 0; y: 44; height: 40; verticalAlignment: Text.AlignVCenter
                text: root.suggestionsLoading ? qsTr("Searching for suggestions...") : qsTr("No suggestions found")
                font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary
            }
            Repeater {
                model: root.timeSuggestions
                Rectangle {
                    id: tsRow
                    required property var modelData
                    required property int index
                    readonly property bool series: otp.repeatShown
                    readonly property date from: root.slotTime(modelData.start) || new Date()
                    readonly property date to: root.slotTime(modelData.end) || new Date()
                    y: 44 + index * 48; width: 715.67; height: 40; radius: 4
                    color: tsHover.hovered ? theme.rowHover : theme.surface
                    border.width: 0.67; border.color: theme.stroke
                    FluentIcon { visible: tsRow.series; x: 16.67; y: 12; name: "arrow-repeat-all-16"; size: 16; color: theme.text }
                    Text {
                        id: tsDay
                        x: tsRow.series ? 48.67 : 16.67; y: 12; height: 16; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: tsRow.series ? qsTr("Occurs every %1").arg(root.dayLabels[tsRow.from.getDay()]) : theme.fmtDate(tsRow.from, "ddd M/d")
                        font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.text
                    }
                    Text {
                        id: tsTime
                        x: tsDay.x + tsDay.implicitWidth + 16; y: 12; height: 16; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: root.fmtTime(tsRow.from) + " - " + root.fmtTime(tsRow.to)
                        font.family: theme.font; font.pixelSize: 12; color: theme.text
                    }
                    Text {
                        x: tsTime.x + tsTime.implicitWidth + 4; y: 12; height: 16; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: "(" + root.durLabelLong(Math.round((tsRow.to - tsRow.from) / 60000)) + ")"
                        font.family: theme.font; font.pixelSize: 12; color: theme.text
                    }
                    Row {
                        anchors.right: parent.right; anchors.rightMargin: 16.67; y: 12; height: 16; spacing: 2
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "person-available-20"; size: 14; color: theme.hc("#0E700E", "#3FF23F") }
                        Text {
                            visible: !tsRow.series
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: String(tsRow.modelData.available); font.family: theme.font; font.pixelSize: 14; color: theme.textStrong
                        }
                        Text {
                            visible: tsRow.series
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: Math.round(tsRow.modelData.confidence) + "%"; font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.text
                        }
                        Text {
                            visible: tsRow.series
                            anchors.verticalCenter: parent.verticalCenter; leftPadding: 2
                            text: qsTr("available"); font.family: theme.font; font.pixelSize: 12; color: theme.text
                        }
                    }
                    HoverHandler { id: tsHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.pickSuggestion(tsRow.modelData) }
                    Accessible.role: Accessible.Button
                    Accessible.name: tsDay.text + " " + tsTime.text + (tsRow.series ? ", " + Math.round(tsRow.modelData.confidence) + "% " + qsTr("available") : ", " + qsTr("%1 Available").arg(tsRow.modelData.available))
                }
            }
        }
        }
        }
    }

    // ── parts ───────────────────────────────────────────────────────
    // A field row: its 20 px icon in a 32 x 32 box at 32, the field at 74.
    component FieldRow: Item {
        id: fr
        default property alias content: slot.data
        property string icon
        width: parent ? parent.width : 0
        FluentIcon { visible: !!fr.icon; x: root.outlookPage ? 18 : 38; y: Math.min(fr.height, root.outlookPage ? 40 : 32) / 2 - 10; name: fr.icon; size: 20; color: theme.textSecondary }
        Item { id: slot; x: root.outlookPage ? 52 : 74; width: fr.width - (root.outlookPage ? 52 : 74); height: fr.height }
    }
    // Teams' filled input: #F5F5F5, radius 4, a 2 px brand line when focused.
    component FieldBox: Rectangle {
        id: fb
        property bool focused: false
        radius: 4
        color: theme.inputFilled
        Rectangle { visible: fb.focused; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: theme.brand }
    }
    component FormButton: Rectangle {
        id: btn
        property string label
        property string icon: ""
        property bool primary: false
        property bool wide: false
        property bool enabledState: true
        signal clicked()
        width: Math.max(96, btnRow.implicitWidth + 24); height: 32; radius: 4
        color: !enabledState ? theme.bgDisabled
            : primary ? (btnHover.hovered ? theme.brandHover : theme.brandFill)
            : (btnHover.hovered ? theme.rowHover : theme.surface)
        border.color: primary || !enabledState ? "transparent" : theme.stroke
        Row {
            id: btnRow
            anchors.centerIn: parent; spacing: 6
            FluentIcon { visible: !!btn.icon; anchors.verticalCenter: parent.verticalCenter; name: btn.icon; size: 20; color: theme.onFill(btn, btn.primary ? "white" : theme.textStrong) }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: btn.label
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: theme.onFill(btn, !btn.enabledState ? theme.disabled : btn.primary ? "white" : theme.text)
            }
        }
        HoverHandler { id: btnHover; enabled: btn.enabledState; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: btn.enabledState; onTapped: btn.clicked() }
        // (In a dialog: Tab between them, Enter or Space to press.)
        property bool tabbable: false
        activeFocusOnTab: tabbable
        Keys.onReturnPressed: if (enabledState) clicked()
        Keys.onEnterPressed: if (enabledState) clicked()
        Keys.onSpacePressed: if (enabledState) clicked()
        Rectangle { visible: btn.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: btn.radius + 2; color: "transparent"; border.width: 2; border.color: theme.text }
        Accessible.role: Accessible.Button
        Accessible.name: btn.label
    }
    // A command bar button: icon, label (14), an optional chevron.
    component BarButton2: Rectangle {
        id: bb
        property string icon: ""
        property color iconColor: theme.textSecondary
        property string label
        property string accessible: ""
        property bool chevron: false
        property bool strong: false
        property bool checked: false
        property bool enabledState: true
        signal clicked()
        width: bbRow.implicitWidth + 18; height: 40; radius: 4
        color: bbHover.hovered ? theme.rowHover : "transparent"
        Row {
            id: bbRow
            x: 9; anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            FluentIcon { visible: !!bb.icon; anchors.verticalCenter: parent.verticalCenter; name: bb.icon; size: bb.strong ? 16 : 20; color: theme.onFill(bb, bb.strong ? theme.brandLink : bb.iconColor) }
            Text {
                visible: !!bb.label
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: bb.label
                font.family: theme.font; font.pixelSize: 14; font.weight: bb.strong || bb.checked ? Font.DemiBold : Font.Normal
                color: theme.onFill(bb, !bb.enabledState ? theme.disabled : bb.strong ? theme.brandLink : theme.textSecondary)
            }
            FluentIcon { visible: bb.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 16; color: theme.onFill(bb, bb.enabledState ? theme.textSecondary : theme.disabled) }
            FluentIcon { visible: bb.checked; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-12"; size: 12; color: theme.onFill(bb, theme.brand) }
        }
        HoverHandler { id: bbHover; enabled: bb.enabledState; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: bb.enabledState; onTapped: bb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: bb.accessible || bb.label
        Accessible.checked: bb.checked
    }
    // Outlook's command bar button: 31 tall, padding 0 7, a 20 px glyph,
    // a 14 px label (600 for Send, Join, Chat), a 12 px ▾; Send brand,
    // Join and Chat outlined.
    // Outlook's command bar button (Fluent ToolbarButton, 31.33 tall,
    // radius 4): an icon-only one is 32 wide (6, the 20 px glyph, 6); else
    // 6.67, the glyph, 4, the 14 px #424242 label, then 4 and the 12 px ▾
    // and 4.67, or 6.67. Join, Chat and Send: 12.67, the glyph, 6,
    // the label 14/600, 12.67 (Join and Chat outlined #D1D1D1, Send brand).
    // Event | Series are radio buttons (the picked one #EBEBEB with a 0.67
    // #616161 edge).
    component OutlookBarButton: Rectangle {
        id: obb
        readonly property Theme th: theme
        // (The page bar's: shown when it applies; folded under "…".)
        property bool shown: true
        property bool folded: false
        visible: shown && !folded
        property string icon
        // (Its plain glyph colour, the chevron's too.)
        // (High contrast as Dark: Teams 26334's hosted page keeps Dark's
        // #D6D6D6 labels, #666666 outlines and #ADADAD pressed outline.)
        readonly property color plainColor: enabledState ? obb.th.pick("#424242", "#D6D6D6", "#D6D6D6") : obb.th.disabled
        // (The Event / Series toggle's icons are NeutralForeground1, pressed
        // or not: #242424, #FFFFFF in Dark and High contrast; Teams 26304,
        // cal30b 2026-12-17.)
        property color iconColor: radio ? obb.th.pick("#242424", "#FFFFFF", "#FFFFFF") : primary ? "white" : plainColor
        readonly property color labelColor: primary ? "white" : !enabledState ? obb.th.disabled : strong || (radio && checked) ? obb.th.text : plainColor
        property string label
        property string accessible: ""
        property bool chevron: false
        property bool primary: false
        property bool outlined: false
        property bool strong: false
        property bool radio: false
        property bool checked: false
        property bool enabledState: true
        signal clicked()
        // (From its text, not from whether it shows: a folded button keeps
        // its width, so folding can't change what decides it.)
        readonly property real labelW: obb.label ? obbText.implicitWidth : 0
        readonly property bool big: outlined || primary
        width: big ? 12.67 + 20 + 6 + labelW + 12.67
            : !label && !chevron ? 32
            : 6.67 + 20 + (label ? 4 + labelW : 0) + (chevron ? 4 + 12 + 4.67 : 6.67)
        height: 31.33; radius: 4
        color: primary ? (obbh.hovered ? obb.th.brandHover : obb.th.brandFill)
            // (Dark and High contrast: Teams 26334's #333333 pressed toggle and
            // #292929 outlined buttons, TASK-0812.)
            : radio && checked ? obb.th.pick("#EBEBEB", "#333333", "#333333")
            : outlined ? (obbh.hovered ? obb.th.rowHover : obb.th.pick(obb.th.surface, "#292929", "#292929"))
            : obbh.hovered && enabledState ? obb.th.rowHover : "transparent"
        border.width: outlined || (radio && checked) ? 0.67 : 0
        border.color: radio ? obb.th.pick("#616161", "#ADADAD", "#ADADAD") : obb.th.pick("#D1D1D1", "#666666", "#666666")
        FluentIcon {
            x: obb.big ? 12.67 : !obb.label && !obb.chevron ? 6 : 6.67; anchors.verticalCenter: parent.verticalCenter
            name: obb.icon; size: 20; color: obb.th.onFill(obb, obb.iconColor)
        }
        Text {
            id: obbText
            visible: !!obb.label
            x: obb.big ? 12.67 + 20 + 6 : 6.67 + 20 + 4; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: obb.label; font.family: obb.th.font; font.pixelSize: 14; font.weight: obb.strong ? Font.DemiBold : Font.Normal
            color: obb.th.onFill(obb, obb.labelColor)
        }
        FluentIcon {
            visible: obb.chevron
            x: obb.width - 4.67 - 12; y: 10.33
            name: "chevron-down-12"; size: 12; color: obb.th.onFill(obb, obb.plainColor)
        }
        HoverHandler { id: obbh; enabled: obb.enabledState; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: obb.enabledState; onTapped: obb.clicked() }
        Accessible.role: obb.radio ? Accessible.RadioButton : Accessible.Button
        Accessible.name: obb.accessible || obb.label
        Accessible.checkable: obb.radio
        Accessible.checked: obb.checked
    }
    // A command bar divider: 12.67 between its neighbours (4 + 4.67 + 4),
    // a 0.67 x 16 #D1D1D1 line.
    component ObSep: Item {
        property bool shown: true
        property bool folded: false
        visible: shown && !folded
        width: 4.67; height: 31.33
        // 1 px, as Teams 26334's (#666666 in Dark and High contrast) and the formatting bar's
        // FmtSep: 0.67 fell between pixel centres and drew nothing.
        Rectangle { x: 2; anchors.verticalCenter: parent.verticalCenter; width: 1; height: 16; color: theme.pick("#D1D1D1", "#666666", "#666666") }
    }
    // The info bar's buttons (Outlook: 23 tall, 0.67 #D1D1D1 edge, radius
    // 4, 12 px #242424, padding 0 8).
    component InfoBarButton: Rectangle {
        id: ibb
        property string label
        signal clicked()
        width: ibbText.implicitWidth + 16; height: 23; radius: 4
        color: ibbh.hovered ? theme.rowHover : theme.surface
        border.width: 0.67; border.color: theme.stroke
        Text { id: ibbText; anchors.centerIn: parent; textFormat: Text.PlainText; text: ibb.label; font.family: theme.font; font.pixelSize: 12; color: theme.onFill(ibb, theme.text) }
        HoverHandler { id: ibbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ibb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: ibb.label
    }
    component LinkButton: Text {
        id: lb
        property string label
        property bool bold: false
        signal clicked()
        textFormat: Text.PlainText
        text: lb.label
        font.family: theme.font; font.pixelSize: 14; font.weight: lb.bold ? Font.DemiBold : Font.Normal
        font.underline: lbHover.hovered
        color: theme.brandLink
        HoverHandler { id: lbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: lb.clicked() }
        Accessible.role: Accessible.Link
        Accessible.name: lb.label
    }
    // Fluent switch, 40 x 20 (brand when on); `outline` is the off look of
    // All day / Send personal invites (white with a grey ring).
    component SwitchBox: Rectangle {
        id: sw
        property bool on: false
        property bool outline: false
        property string accessible
        signal toggled()
        width: 40; height: 20; radius: 10
        color: on ? theme.checkedFill : theme.surface
        border.color: on ? "transparent" : theme.textSecondary
        Rectangle {
            x: sw.on ? sw.width - 17 : 3; anchors.verticalCenter: parent.verticalCenter
            width: 14; height: 14; radius: 7
            color: sw.on ? theme.onFill(sw, "white") : theme.textSecondary
            Behavior on x { NumberAnimation { duration: 100 } }
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: sw.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.name: sw.accessible
        Accessible.checked: sw.on
    }
    // A person in the form's attendee fields (Teams' CalendarPersonaPill,
    // measured on winpc 2026-11-29): a 44 tall cell, the pill 8 in and 5
    // down, 34 tall, white, radius 15; the 32 px picture at its start, the
    // name 12/16 #424242 12 after it and the free/busy 10/16 semibold
    // under it, then a 30 wide ✕ (11 px).
    component FieldPersonChip: Item {
        id: fpc
        property string name
        property string mail
        property string status
        property color statusColor
        property bool removable: true
        signal remove()
        width: fpcPill.width + 10; height: 44
        Rectangle {
            id: fpcPill
            x: 8; y: 5; height: 34; radius: 15
            width: 44 + Math.ceil(Math.max(fpcName.implicitWidth, fpcStatus.visible ? fpcStatus.implicitWidth : 0)) + 1 + (fpc.removable ? 30 : 11)
            color: theme.surface
            Avatar { x: 0; y: 0; size: 32; name: fpc.name }
            Text { id: fpcName; x: 44; y: 1; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: fpc.name; font.family: theme.font; font.pixelSize: 12; color: theme.textStrong }
            Text { id: fpcStatus; visible: !!fpc.status; x: 44; y: 15; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: fpc.status; font.family: theme.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: fpc.statusColor }
            Item {
                visible: fpc.removable
                anchors.right: parent.right; width: 30; height: parent.height
                FluentIcon { anchors.centerIn: parent; name: "dismiss-12"; size: 11; color: theme.text }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: fpc.remove() }
                Accessible.role: Accessible.Button
                Accessible.name: fpc.status ? qsTr("Remove %1, availability %2").arg(fpc.name).arg(fpc.status) : qsTr("Remove %1").arg(fpc.name)
            }
        }
        Accessible.role: Accessible.ListItem
        Accessible.name: fpc.status ? qsTr("%1, availability %2").arg(fpc.name).arg(fpc.status) : fpc.name
    }
    // A picked person: 32 tall, the avatar, the name (12) over their
    // availability (10/600), a dismiss.
    component PersonChip: Rectangle {
        id: pc
        property string name
        property string mail
        property string status
        property color statusColor
        property bool removable: true
        signal remove()
        width: pcRow.implicitWidth + (removable ? 34 : 12); height: 42; radius: 4
        color: "transparent"
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 36; radius: 18; color: theme.surface }
        Row {
            id: pcRow
            x: 2; anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            Avatar { anchors.verticalCenter: parent.verticalCenter; size: 32; name: pc.name }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                Text { textFormat: Text.PlainText; text: pc.name; font.family: theme.font; font.pixelSize: 12; color: theme.text }
                Text { visible: !!pc.status; textFormat: Text.PlainText; text: pc.status; font.family: theme.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: pc.statusColor }
            }
        }
        Item {
            visible: pc.removable
            anchors.right: parent.right; anchors.rightMargin: 6
            width: 20; height: parent.height
            FluentIcon { anchors.centerIn: parent; name: "dismiss-12"; size: 12; color: theme.textSecondary }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: pc.remove() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Remove %1").arg(pc.name)
        }
        Accessible.role: Accessible.ListItem
        Accessible.name: pc.name + (pc.status ? ", " + pc.status : "")
    }
    // The time combobox: 100 x 32, editable, a 34 px ▾ at its end.
    component TimeBox: Rectangle {
        id: tb
        property date value
        property string accessible
        signal openList()
        signal typed(string text)
        width: 100; height: 32; radius: 4
        color: theme.inputFilled
        Rectangle { visible: tbInput.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; color: theme.brand }
        TextInput {
            id: tbInput
            x: 12; width: parent.width - 46; anchors.verticalCenter: parent.verticalCenter
            text: theme.fmtTime(tb.value, "h:mm AP")
            font.family: theme.font; font.pixelSize: 14; color: theme.textStrong
            selectByMouse: true; clip: true
            onActiveFocusChanged: { if (activeFocus) selectAll(); else if (text !== theme.fmtTime(tb.value, "h:mm AP")) tb.typed(text) }
            Keys.onReturnPressed: tb.typed(text)
            Keys.onEnterPressed: tb.typed(text)
            Accessible.role: Accessible.ComboBox
            Accessible.name: tb.accessible
        }
        Item {
            x: parent.width - 34; width: 34; height: parent.height
            FluentIcon { anchors.centerIn: parent; name: "chevron-down-20"; size: 16; color: theme.textSecondary }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: tb.openList() }
        }
    }
    component FmtButton: Rectangle {
        id: fbt
        property string icon
        property string tip
        property bool enabledState: true
        signal clicked()
        width: 32; height: 32; radius: 4
        color: fbtHover.hovered ? theme.rowHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: fbt.icon; size: 16; color: theme.onFill(fbt, fbt.enabledState ? theme.textStrong : theme.disabled) }
        HoverHandler { id: fbtHover; enabled: fbt.enabledState; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: fbt.enabledState; onTapped: fbt.clicked() }
        ToolTip.visible: fbtHover.hovered
        ToolTip.text: fbt.tip
        ToolTip.delay: 600
        Accessible.role: Accessible.Button
        Accessible.name: fbt.tip
    }
    component FmtSep: Item {
        width: 9; height: 32
        Rectangle { anchors.centerIn: parent; width: 1; height: 16; color: theme.divider }
    }
    // A note box: #F5F5F5 (or outlined), a brand line under it.
    component NoteBox: Rectangle {
        id: nb
        property alias text: nbEdit.text
        property string placeholder
        property bool outlined: false
        radius: 4
        color: outlined ? theme.surface : theme.inputFilled
        border.color: outlined ? theme.stroke : "transparent"
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 2; color: theme.brand }
        Flickable {
            anchors.fill: parent; anchors.margins: 12
            contentHeight: nbEdit.contentHeight
            clip: true
            TextEdit {
                id: nbEdit
                width: parent.width
                wrapMode: TextEdit.Wrap
                font.family: theme.font; font.pixelSize: 14; color: theme.text
                selectByMouse: true
                Accessible.role: Accessible.EditableText
                Accessible.name: nb.placeholder
                Text { visible: !nbEdit.text; textFormat: Text.PlainText; text: nb.placeholder; color: theme.textSecondary; font: nbEdit.font }
            }
        }
    }
    // The Options pane's dropdowns: 244 x 32, white with a #D1D1D1 border.
    component PaneDropdown: Rectangle {
        id: pd
        property string value
        /// [[value, label]]: the value is kept and sent, the label shown.
        property var options: []
        property string accessible
        signal chosen(string value)
        width: 244; height: 32; radius: 4
        color: theme.surface; border.color: theme.stroke
        Text { x: 12; width: parent.width - 44; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: (pd.options.find(o => o[0] === pd.value) || [pd.value, pd.value])[1]; font.family: theme.font; font.pixelSize: 14; color: theme.text }
        FluentIcon { anchors.right: parent.right; anchors.rightMargin: 20; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: theme.textSecondary }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pdMenu.open() }
        Accessible.role: Accessible.ComboBox
        Accessible.name: pd.accessible
        MenuPopup {
            id: pdMenu
            y: pd.height + 2
            items: pd.options.map(o => ({ label: o[1], checked: o[0] === pd.value }))
            onPicked: i => pd.chosen(pd.options[i][0])
        }
    }
}
