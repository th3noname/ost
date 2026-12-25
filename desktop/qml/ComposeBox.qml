// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import com.ost.desktop
import "mention_query.mjs" as MentionQuery
import "bot_menu.mjs" as BotMenu
import "draft_keys.mjs" as DraftKeys

// Teams' simplified compose (266342), measured on winpc. The same box is the
// chat's compose and the in-place editor of a message (Teams edits in place
// with this component).
// - The box: white, a 0.67 px NeutralStroke2 border, radius 6; focused, a
//   2 px brand line along its bottom.
// - Single-line state: the editor (padding 10 16 8 12, 14/20, min 38 tall)
//   with the side toolbar on its right: 32 px buttons 6.7 from the top, then
//   the send group (a 24 px divider 4 in, Send 8.7 in), 6.7 from the end.
// - Multiline state (the formatting bar open, a quote or files, or text over
//   one line): the editor across the box and a 44.7 px bottom toolbar with
//   the same buttons, 6 down, ending 6.7 from the right. While editing, the
//   send group is Cancel and Done.
// - The formatting bar (open with Format): 43 tall, 32 px buttons from
//   (6.7, 9.7) in groups 8.6 apart with a divider between; Discard (Cancel
//   while editing) at the end. The editor is then at least 104 tall.
// - Under the box, when it isn't empty: "Shift+Enter starts a new line."
//   (or "Enter starts a new line." with the bar open or Enter set to a new
//   line), 12/16, right-aligned 17 in; the key is a link to Settings.
// - Enter: Ctrl+Enter sends; Enter sends only with the Enter setting at its
//   default and the bar closed; Shift+Enter is a new line.
// - Cancelling an edit (or Discard) asks first: Teams' "Discard draft".
// - `post`: Teams' channel post composer (Post in channel, measured on
//   winpc 2026-11-09). A card (shadow 0 0 2 / 0 4 8) with the author row
//   (56.7, 16.7 in, a #E0E0E0 line: avatar 32, name 14/20 semibold at 58.7,
//   Close or Discard 48.7 from the right), "Add a subject" (18 px, padding
//   15 0 16, 10.7 in, a #616161 underline, brand when focused; 250
//   characters), the formatting bar always open with Announcement, the
//   editor (at least 104), then 16 under it the tools from 8.7 and Post (96
//   x 31.3) 16.7 from the right, 17.4 above the bottom. Announcement adds
//   the banner (12.7 in, 69.3 down, 244 tall, radius 4, its colour scheme):
//   "Type a headline" (40/52 semibold, centred, 44 characters) and, 12.8
//   from its bottom right, Color scheme and Upload an image; the subject
//   becomes "Add a subheading" 12 under it.
Item {
    id: root
    // The window's theme and backends (Main.qml's), each read once here.
    readonly property Theme th: theme
    readonly property var app: Backends.core
    readonly property var chats: Backends.chat
    readonly property var settingsApi: Backends.settings
    // (Not win: PostThread is id: win and makes its edit box in a Component
    // of its own, where a property of that name hid its id: the box read
    // Main's window, TASK-0972.)
    readonly property var mainWindow: window
    readonly property var appHost: Backends.appHost
    readonly property var calls: Backends.call
    property bool editing: false
    // The app sign-in window's component (AppAuthWindow.qml), once needed.
    property Component authWindow: null
    // Editing a sent message (Teams' in-place edit box, measured on winpc
    // 2026-11-23, TASK-0263): Format, Emoji, Attach files, Write with
    // Copilot and Actions and apps, then Cancel and Done (no Loop
    // button). Attach is the compose box's popover, its files going into
    // the edit, and the message's own files show as cards to take out
    // (Remove attachment). Actions and apps is Teams' short menu:
    // Collaborate with Loop, Set delivery options (Standard or Important,
    // the IMPORTANT! line over the text), Record video clip. Done sends
    // them with the text (editExtras(): Teams' edit PUT carries the files,
    // the importance and a Loop component's card).
    /// The message's own files still in the edit ({key: objectUrl, name,
    /// kind, existing}), and their keys when the edit began.
    property var editFiles: []
    property var editFilesAtStart: []
    /// Files from this device added in the edit (their paths).
    property var editLocalFiles: []
    // The message's own video clip and Loop component in its edit box
    // (measured on winpc 2026-11-24, TASK-0265): the clip as the compose
    // box shows one (400 x 225 over the text, Remove video clip on hover),
    // the Loop component as the compose box's (its header's Discard asks
    // "Discard draft message" and deletes the component's file at once, as
    // Teams does). Done leaves out what was taken out.
    property var editClip: null
    property var removedClips: []
    property var editLoop: null
    property var removedLoops: []
    /// The conversation's team, for the edit's Attach (Browse Teams and
    /// Channels in a channel).
    property string editTeamId: ""
    property string editTeamName: ""
    readonly property var editAttach: editAttachLoader.item ? editAttachLoader.item.attach : null
    property string placeholder: qsTr("Type a message")
    /// A chat that takes no messages (a notification-only bot's): Teams'
    /// disabled box with this text (compose-disabled-placeholder-text,
    /// NeutralForeground3 on NeutralBackground3, Teams web 2026-12-09) and
    /// every tool off.
    property string blockedText: ""
    property var quote: null
    property var files: editing ? editLocalFiles : []
    /// The files' uploads ({path: {progress 0-1, done, error}}): a card
    /// still uploading shows Teams' progress bar (file-upload-progress-
    /// bar: 2 px under its header, NeutralBackground5 with the brand fill).
    property var fileUploads: ({})
    /// Files picked from OneDrive or SharePoint ({key, name, kind, loading,
    /// file, thumbnail}), drawn as Teams' attachment cards under the text.
    property var cloudFiles: editing ? editFiles.concat(editAttach ? editAttach.pending : []) : []
    property bool formatting: false
    // Teams' delivery option for the next message: "", "high" or "urgent";
    // offered outside channels, Urgent only up to 20 members.
    property string importance: ""
    /// A Threads-layout thread's reply target (Teams' "Send to:"): "" (none
    /// shown), "thread" (thread only) or "channel" (thread and channel).
    property string sendTo: ""
    /// "Send to" over a one-row compose (Followed threads' thread, wide
    /// enough for the tools beside the text) rather than the two-row one.
    property bool sendToInline: false
    /// A Threads-layout channel's new message: formatting adds Teams' "Add
    /// a subject" row (measured on winpc 2026-11-10: 55.7 tall under the
    /// formatting bar, 10.7 in; the subject 18/600, 12 in and 15 down).
    property bool threadSubject: false
    /// Schedule message (Teams' "+" ▸ Schedule message, measured on winpc
    /// 2026-11-10): when the message goes (epoch ms; 0 sends now), and
    /// whether this compose offers it.
    property real scheduleAt: 0
    property bool scheduleAllowed: false
    function scheduleText(tpl, ms) {
        const d = new Date(ms)
        return tpl.arg(root.th.fmtDate(d, "dddd, MMM d")).arg(root.th.time(d))
    }
    /// Teams' default: the next 8:00 AM.
    function nextEight() {
        const d = new Date(); d.setHours(8, 0, 0, 0)
        if (d.getTime() <= Date.now()) d.setDate(d.getDate() + 1)
        return d.getTime()
    }
    /// The width Teams' formatting bar picks its tier from (the
    /// conversation's).
    property real tierWidth: width
    readonly property real subjectRowH: threadSubject && formatting && !post ? 55.7 : 0
    property bool deliveryOptions: true
    property bool urgentAllowed: true
    /// Urgent among the delivery options (not in a channel reply: Teams
    /// offers Standard and Important there, winpc 2026-12-01).
    property bool urgentOffered: true
    /// A post's reply box (measured on winpc 2026-12-01, TASK-0420): the
    /// + menu, delivery options and Schedule message open from one place,
    /// their left edge 220.7 left of the + button's centre, their bottom on
    /// its top (kept 8 inside the window).
    property bool replyPopups: false
    function replyPopupX(anchor, w) {
        if (!anchor || !Overlay.overlay) return 0
        const c = anchor.mapToItem(Overlay.overlay, anchor.width / 2, 0).x
        return Math.max(8, Math.min(Overlay.overlay.width - w - 8, c - 220.7))
    }
    signal scheduleMeetingRequested()
    /// A channel reply's + menu: Teams' Meet Now (a meeting in the post's thread)
    /// in place of Schedule meeting (TASK-0420).
    property bool meetNowInReply: false
    signal meetNowRequested()
    // People who can be @mentioned here (the chat's members): [{mri, name, mail}].
    property var mentionables: []
    /// A person row's label after the name, as Teams' people labels:
    /// " (You)" for you, " (External)" for someone from outside the org
    /// (federated, Teams free, an org contact: shouldAddExternalTag).
    function personPostfix(p) {
        if (!p || p.kind || p.everyone || !p.mri) return ""
        if (p.mri === root.app.userMri) return " " + qsTr("(You)")
        return p.external ? " " + qsTr("(External)") : ""
    }
    // Whether the picker also searches the directory (1:1 chats and
    // channels; group chats suggest their members, as Teams does).
    property bool mentionDirectory: true
    // Everyone (group chats): the conversation id, and how many are in it
    // (Teams: up to 250; two or fewer get plain text).
    property string everyoneId: ""
    // In a channel: the channel and its team, mentionable as Teams' channel
    // picker offers them ({id, name}; the team's id is its thread id).
    property var channelMention: null
    // In a channel (and a channel's thread): the channel whose people @
    // suggests (Teams' channelEntityProvider, TASK-0413). Its roster is the
    // team's for a standard channel, the channel's own for a private or
    // shared one (MentionsManager.getMentions); the backend gives its first
    // members with nothing typed, else the profile service's search of it.
    property string mentionChannel: ""
    readonly property string mentionRoster: {
        if (!mentionChannel) return ""
        const teamsJson = Backends.chat.teamsJson
        const teams = teamsJson ? JSON.parse(teamsJson) : []
        for (const t of teams) {
            const c = (t.channels || []).find(c => c.id === mentionChannel)
            if (!c) continue
            if (c.channel_type === 1 || c.channel_type === 2) return c.id
            const general = t.channels.find(c => c.general) || t.channels.find(c => c.name === "General")
            return general ? general.id : c.id
        }
        return mentionChannel
    }
    /// The roster's people for the newest @ query asked: {key, people}.
    property var rosterFound: ({ key: "", people: [] })
    /// Answers already had, by roster and query (for this box's life).
    property var rosterCache: ({})
    readonly property string rosterKey: mentionRoster ? mentionRoster + "|" + mentionQuery.trim().toLowerCase() : ""
    function askRoster() {
        const key = rosterKey
        if (!key) return
        if (rosterCache[key]) { rosterFound = { key: key, people: rosterCache[key] }; return }
        Backends.core.eventsRequest("mentionPeople", "mention:" + key, JSON.stringify({ thread: mentionRoster, query: mentionQuery.trim() }))
    }
    Timer { id: rosterAsk; interval: 150; onTriggered: { root.askRoster(); root.askTeamChannels(); root.askTeamBots() } }
    // The team and channels @ offers (Teams' getChannelsAndTeams,
    // TASK-0416) come from the roster thread (the team's, or a private or
    // shared channel's own): whether you may mention them, General's name
    // and the team's channels in the service's order ({team, channel,
    // general, channels: [{id, name}]}); asked again after a minute, as
    // Teams keeps the thread.
    property var teamChannels: ({ thread: "", at: 0, result: null })
    readonly property var mentionTeamOf: {
        const id = channelMention ? channelMention.id : mentionChannel
        if (!id) return null
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        for (const t of teams) {
            const c = (t.channels || []).find(c => c.id === id)
            if (c) return { team: t, channel: c }
        }
        return null
    }
    function askTeamChannels() {
        const thread = mentionRoster
        if (!thread || !(channelMention || teamMention)) return
        const tc = teamChannels
        if (tc.thread === thread && tc.result && Date.now() - tc.at < 60000) return
        Backends.core.eventsRequest("mentionChannels", "mentionchannels:" + thread, JSON.stringify({ thread: thread, owner: !!(mentionTeamOf && mentionTeamOf.team.owner) }))
    }
    /// Teams' match for a team or channel (reduceChannelsBySearchQuery,
    /// `(?:^|\P{L})(query)`, case-insensitive): the query where the name
    /// starts or after any character that isn't a letter.
    readonly property var letterTest: { try { return new RegExp("\\p{L}", "u") } catch (e) { return null } }
    function isLetter(ch) { return letterTest ? letterTest.test(ch) : ch.toLowerCase() !== ch.toUpperCase() }
    function startsAWord(name, q) {
        const n = String(name || "").toLowerCase(), ql = String(q || "").toLowerCase()
        if (!ql) return false
        for (let i = n.indexOf(ql); i >= 0; i = n.indexOf(ql, i + 1))
            if (i === 0 || !isLetter(n[i - 1])) return true
        return false
    }
    /// The team, General and the team's other channels that match `q`, in
    /// Teams' order (the team, General, then the team's channels by id; at
    /// most 20). The team only from a standard channel; "team" finds the
    /// team and "channel" the channel you're in (Teams' aliases). A private
    /// or shared channel offers only itself.
    function teamsAndChannels(q) {
        const t = root.teamMention, c = root.channelMention
        if (!q || !(t || c)) return []
        const tc = root.teamChannels.thread === root.mentionRoster ? root.teamChannels.result : null
        const home = root.mentionTeamOf
        const standard = !home || !(home.channel.channel_type === 1 || home.channel.channel_type === 2)
        const here = c ? c.id : root.mentionChannel
        const photo = t ? t.groupId : ""
        const all = []
        if (t && standard && (!tc || tc.team))
            all.push({ kind: "team", mri: t.id, name: t.name, mail: qsTr("Team"), photoId: photo, aliases: ["team"] })
        const ch = (id, name) => ({ kind: "channel", mri: id, name: name, mail: qsTr("Channel"), photoId: photo, aliases: id === here ? ["channel"] : [] })
        if (c && (!tc || tc.channel)) {
            if (!standard || !t) all.push(ch(c.id, c.name))
            else {
                const general = home ? home.team.channels.find(g => g.general) : null
                all.push(ch(t.id, tc ? tc.general : (general ? general.name : qsTr("General"))))
                // (Until the team's thread answers: its standard channels
                // from the team list, by id, as Teams orders them.)
                const others = tc ? tc.channels : home ? home.team.channels.filter(o => !o.general && !o.channel_type).map(o => ({ id: o.id, name: o.name })).sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0) : []
                for (const o of others) if (o.id !== t.id) all.push(ch(o.id, o.name))
            }
        }
        return all.filter(r => startsAWord(r.name, q) || r.aliases.some(a => startsAWord(a, q))).slice(0, 20)
    }
    /// The channel is a standard one (a private or shared channel has its
    /// own roster and apps).
    readonly property bool standardChannel: {
        const home = mentionTeamOf
        return !home || !(home.channel.channel_type === 1 || home.channel.channel_type === 2)
    }
    /// The team's tags and Teams' automatic Team Owners tag that match `q`,
    /// as MentionsManagerTags.getTeamTags and filterTags give them (Teams
    /// 26304, TASK-0422): Team Owners joins the team's tags (ECS
    /// peopleTargeting enableOwnersTag, on by default; in a private
    /// channel only with enableOwnersTagInPrivateChannel, off by default;
    /// never in a shared channel without access to its owning team); a tag
    /// is kept when its name matches as a team's does and it has members,
    /// by name, at most 10.
    function tagRows(q) {
        if (!q) return []
        const home = root.mentionTeamOf
        const priv = !!home && home.channel.channel_type === 1
        const tc = root.teamChannels.thread === root.mentionRoster ? root.teamChannels.result : null
        const all = (root.tagMentions || []).map(g => ({ kind: "tag", mri: g.id, name: g.name, count: g.count, mail: qsTr("%n people", "", g.count) }))
        if ((root.teamMention || root.channelMention)
                && Backends.core.ecsSetting("peopleTargeting", "enableOwnersTag") !== "false"
                && (!priv || Backends.core.ecsSetting("peopleTargeting", "enableOwnersTagInPrivateChannel") === "true")
                && !(tc && tc.owningTeamAccess === false))
            all.push({ kind: "tag", owners: true, mri: "owners", name: qsTr("Team Owners"), count: 1, mail: qsTr("Automatic group") })
        return all.filter(g => g.count > 0 && startsAWord(g.name, q))
            .sort((a, b) => a.name < b.name ? -1 : a.name > b.name ? 1 : 0)
            .slice(0, 10)
    }
    // The bots @ offers (Teams' getChannelMentionResults with the team's
    // apps, TASK-0422 and TASK-0426; getChatMentionResults with a group
    // chat's, TASK-0427), from the team's thread in a standard channel or
    // the group chat's: {appId, botId, name, description, icon, state,
    // commands} in Teams' order, asked again after a minute.
    property var teamBots: ({ thread: "", at: 0, bots: null })
    /// A chat whose bots @ offers (its thread id: a group chat's, or a
    /// 1:1's, TASK-0441).
    property string mentionChat: ""
    readonly property string botThread: teamMention ? (standardChannel ? teamMention.id : "") : mentionChat
    function askTeamBots() {
        const thread = root.botThread
        // (A chat's Copilot shows for an @ alone too: botRows.)
        if (!thread || (!root.mentionQuery.trim() && root.teamMention)) return
        const tb = teamBots
        if (tb.thread === thread && tb.bots && Date.now() - tb.at < 60000) return
        Backends.core.eventsRequest("mentionBots", "mentionbots:" + thread, JSON.stringify({
            thread: thread, chat: !root.teamMention,
            preconsented: Backends.core.ecsSetting("extensibility", "enablePreconsentedBotAtMention") !== "false"
        }))
    }
    /// You may install apps in the channel's team (Teams' team setting
    /// check for @: an owner; a member when members may add apps; a guest
    /// when guests may).
    readonly property bool mayInstallApps: {
        const t = mentionTeamOf ? mentionTeamOf.team : null
        if (!t) return false
        return t.role === "admin" || (t.role === "user" && t.member_apps !== false) || (t.role === "guest" && !!t.guest_apps)
    }
    /// The bots whose name matches `q` (as a team's: the query where a word
    /// starts): in a standard channel after the tags, every team bot Teams
    /// offers whatever its state, but a PreConsented one only for someone
    /// who may install apps (Teams' Ht, TASK-0426); in a chat after the
    /// people. In a chat with nothing typed, only the apps in ECS
    /// botZeroMentionInclusionList (Teams' `Mn`, 930187; its default is
    /// the chat's Copilot app, which a 1:1 has PreConsented, TASK-0441).
    function botRows(q) {
        const thread = root.botThread
        if ((!q && root.teamMention) || !thread || root.teamBots.thread !== thread || !root.teamBots.bots) return []
        // (Teams hides the meeting facilitator's voice bot: ECS calling
        // enableMultiModalAiHideBot with its multiModalAiBotId, 641734 GK.)
        const hidden = Backends.core.ecsSetting("calling", "enableMultiModalAiHideBot") === "true" ? root.ecsList("calling", "multiModalAiBotId", ["875394b0-da93-4f18-8a00-33dd8c4c4613"]) : []
        const copilots = root.ecsList("messaging", "chatAgentCopilotBotIds", ["4046041d-19bb-4afe-a8d6-f464d894f139", "1f596be5-e7dc-4c5c-886f-655908ec77b1"])
        const isCopilot = b => copilots.indexOf(b.appId) >= 0 || copilots.indexOf(b.botId) >= 0
        const zero = root.ecsList("messaging", "botZeroMentionInclusionList", ["4046041d-19bb-4afe-a8d6-f464d894f139"])
        // A chat's Copilot (Teams' chat agent, 930187 `qn`): not in a chat
        // with people outside the org (isExternalChat), nor in a meeting's
        // chat while ECS disableChatAgentInMeetingChats is on, nor when ECS
        // botMentionExclusionList names it.
        const excluded = root.ecsList("messaging", "botMentionExclusionList", [])
        const noCopilot = root.externalChat || (root.meetingChat && Backends.core.ecsSetting("messaging", "disableChatAgentInMeetingChats") === "true")
        return root.teamBots.bots.filter(b => b.name && (q ? startsAWord(b.name, q) : zero.indexOf(b.appId) >= 0) && hidden.indexOf(b.botId) < 0
                                         && (b.state !== "PreConsented" || !root.teamMention || root.mayInstallApps)
                                         && (root.teamMention || !isCopilot(b) || (!noCopilot && excluded.indexOf(b.appId) < 0)))
            .map(b => ({ kind: "bot", mri: "28:" + b.botId, appId: b.appId, name: b.name, mail: b.description || "", icon: b.icon || "", commands: b.commands || [],
                         configuration: b.configuration || null, copilot: isCopilot(b) }))
    }
    /// An ECS setting as a list of strings (a string setting is a list of
    /// one), or Teams' own default when ECS has none.
    function ecsList(area, key, fallback) {
        let v = null
        try { v = JSON.parse(Backends.core.ecsSetting(area, key) || "null") } catch (e) {}
        return Array.isArray(v) ? v.map(String) : v ? [String(v)] : (fallback || [])
    }
    // A picked bot's command menu (Teams' bot input menu, TASK-0427): the
    // bot, where the text after its mention starts and its commands; the
    // menu lists the commands that start with what is typed there, then
    // Teams' Settings for a bot with a configuration (TASK-0436,
    // bot_menu.mjs).
    property var botMenu: null
    property string botQuery: ""
    /// ECS extensibility enableBotConfiguration (on in Teams' defaults).
    readonly property bool botConfigEnabled: Backends.core.ecsSetting("extensibility", "enableBotConfiguration") !== "false"
    function botCommandRows(q) {
        return BotMenu.rows(root.botMenu, q, root.botConfigEnabled,
                            { title: qsTr("Settings", "extensibility:k4noj3qpk"), description: qsTr("Reconfigure bot settings", "extensibility:k6lhex6n4") })
    }
    /// Settings was picked in a bot's command menu: Teams opens the bot's
    /// configuration (launchBotConfig, ReConfig). `bot` is the menu's bot
    /// ({mri, appId, name, icon, configuration}); `thread` the
    /// conversation Teams asks the bot about (the team in a channel).
    signal botSettingsRequested(var bot, string thread)
    Connections {
        target: root.mentionRoster || root.mentionChat ? Backends.core : null
        function onEventsReply(id, json) {
            if (id.indexOf("mentionbots:") === 0) {
                const thread = id.slice(12)
                if (thread !== root.botThread) return
                let v = null
                try { v = JSON.parse(json) } catch (e) {}
                if (!v || v.error || !Array.isArray(v.bots)) { if (v && v.error) console.warn("mention bots unavailable:", v.error); return }
                root.teamBots = { thread: thread, at: Date.now(), bots: v.bots }
                return
            }
            if (id.indexOf("mentionchannels:") === 0) {
                const thread = id.slice(16)
                if (thread !== root.mentionRoster) return
                let v = null
                try { v = JSON.parse(json) } catch (e) {}
                if (!v || v.error || !v.result) { if (v && v.error) console.warn("mention channels unavailable:", v.error); return }
                root.teamChannels = { thread: thread, at: Date.now(), result: v.result }
                return
            }
            if (id.indexOf("mention:") !== 0) return
            const key = id.slice(8)
            if (key.indexOf(root.mentionRoster + "|") !== 0) return
            let v = null
            try { v = JSON.parse(json) } catch (e) {}
            if (!v || v.error) { if (v) console.warn("mention people unavailable:", v.error); return }
            const people = (v.people || []).map(p => ({ mri: p.mri, name: p.name || "", mail: p.mail || "" }))
            const cache = Object.assign({}, root.rosterCache); cache[key] = people; root.rosterCache = cache
            if (key === root.rosterKey) root.rosterFound = { key: key, people: people }
        }
    }
    // Group chats offer "Add someone to the chat" in the @ picker.
    property bool canAddPeople: false
    signal addPeopleRequested()
    // Chats and channels offer "Add agent to the chat / channel", which
    // opens Teams' agent Store.
    property bool canAddAgent: false
    signal addAgentRequested()
    /// "Share someone's contact info" (Teams' chat provider leaves it out
    /// in a chat with a Teams free or SMS member, 930187 `co`; TASK-0440).
    property bool canShareContact: true
    /// A chat with people outside the org (Teams' isExternalChat): it has
    /// no Copilot row (TASK-0440).
    property bool externalChat: false
    property var teamMention: null
    // The team's tags ({id, name, count}), offered after the team and
    // channel as Teams' picker does.
    property var tagMentions: []
    property int memberCount: 0
    /// A meeting's chat (Everyone allows up to 1,000 others there).
    property bool meetingChat: false
    // Teams' Everyone rules (messaging settings, live: group chats 250
    // others, meeting chats 1,000; a banner past 50; module 168932).
    readonly property int everyoneOthers: Math.max(0, memberCount - 1)
    readonly property bool everyoneAllowed: everyoneOthers <= (meetingChat ? 1000 : 250)

    // Teams' compose banner (notificationBanner, measured on winpc
    // 2026-11-09): a 29.3 tall bar on top of the box, the box's width,
    // radius 4 4 0 0, #E6E6E6 with a #E0E0E0 line, its text 14/20 #424242
    // 16.7 in, Close notification (28, a 16 px dismiss) at the end. It goes
    // after 3 s. Danger banners (Everyone past 50) use Teams' alert danger
    // colours (red foreground, background1, border) and, as Teams' (measured
    // on winpc 2026-11-15 in a 54-person chat), have no Close button.
    property string bannerText: ""
    property bool bannerDanger: false
    property bool bannerDismissible: true
    /// A button at the banner's end (Teams' file access check: "Manage
    /// access", TASK-0639); its text wraps then. bannerActionClicked.
    property string bannerAction: ""
    signal bannerActionClicked()
    /// A link to a SharePoint or OneDrive file in the message (Teams makes
    /// it a file card and checks the chat can open it).
    signal fileLinkFound(string url)
    // A standing note on top of the box (Teams' lobby chat awareness and
    // disabled banners, measured on winpc 2026-11-11): the box's width,
    // #F0F0F0, radius 6 6 0 0, a 0.67 #E0E0E0 line on top, padding 8 16 6,
    // its text 14/20 #424242 (#616161 when the chat is unavailable).
    property string noteText: ""
    property bool noteMuted: false
    /// The note has Teams' Close (the "Replying to external participants."
    /// note in a chat with someone on Teams free), which emits noteDismissed.
    property bool noteDismissible: false
    signal noteDismissed()
    /// Files can be attached (Teams turns files off in chats with someone
    /// on Teams free: no Attach).
    property bool filesAllowed: true
    /// Pictures can be pasted in (in a chat a Teams free user started, work
    /// users can't send photos either; in one they started, they can).
    property bool picturesAllowed: true
    readonly property real noteH: noteText ? noteLabel.implicitHeight + 14 : 0
    // Teams' DefaultBanner (pre-send checks, measured on winpc 2026-11-16:
    // "Please type a message to continue.") has no Close and is 28 tall,
    // its text 4 down; the dismissible kind is 29.3.
    // The access check's banner (measured on winpc 2026-12-09) is 35.8 tall
    // for one line, its text wrapping beside Manage access (99 x 24, white,
    // a 0.67 #D1D1D1 line, radius 4, 14/16 #242424, padding 8).
    readonly property real noticeH: bannerAction && bannerText ? Math.max(31.8, bannerLabel.implicitHeight + 11.8)
        : bannerDismissible && !draftConflict ? 29.3 : 28
    readonly property real bannerShownH: (bannerText || draftConflict ? noticeH : 0) + noteH + storageH + conflictH
    /// Teams free's file name conflict banner (teams.live.com, 2026-11-29,
    /// TASK-0394): a picked file's name is already in your chat files, so
    /// its upload is a copy. {copy, older: {id, name, modified,
    /// modified_by}}, or null.
    property var fileConflict: null
    readonly property real conflictH: fileConflict ? 36 : 0
    /// The chip names for picked files (path -> name) where they aren't the
    /// file's own: the copy's name, or the reshared older file's.
    property var fileLabels: ({})
    signal reshareRequested()
    signal fileConflictDismissed()
    /// Teams free's ComposeBoxOneDriveStorageErrorBanner (an upload failed
    /// because the sender's OneDrive is full; strings and links from its
    /// web client, 2026-11-28): an error glyph, "Attachment storage is
    /// full", Manage (OneDrive) and Get more storage.
    property bool storageFull: false
    readonly property real storageH: storageFull ? 44 : 0
    /// Another device's different draft for this chat (Teams' roamed-draft
    /// conflict): the banner offers "View draft" until it is resolved.
    property bool draftConflict: false
    function showBanner(text, danger, decayMs, dismissible, action) {
        bannerText = text; bannerDanger = !!danger; bannerDismissible = dismissible !== false; bannerAction = action || ""
        bannerDecay.interval = decayMs || 3000; bannerDecay.restart()
    }
    Timer { id: bannerDecay; onTriggered: root.bannerText = "" }
    // (A banner gone takes its action with it.)
    onBannerTextChanged: if (!bannerText) bannerAction = ""
    // The Enter setting: "send" (Teams' Default) or "newline".
    property int enterKeyTick: 0
    property string enterKey: { enterKeyTick; return enterKeyNow() }
    // Teams' Enter setting: roamed (the composeUserSettings user property,
    // read with Settings' synced values), else the one kept on this device.
    function enterKeyNow() {
        let v = ""
        try { const p = JSON.parse(root.settingsApi.settingsJson || "{}").props || {}; v = (p.composeUserSettings || {}).enterKeyBehavior || "" } catch (e) { v = "" }
        if (v === "CreateNewLine") return "newline"
        if (v === "Default") return "send"
        return root.settingsApi.setting("enterKey") || "send"
    }
    readonly property alias editor: input
    readonly property bool empty: input.length === 0 && files.length === 0 && cloudFiles.length === 0 && !quote && !videoClip && !loop
    /// A reply's kept draft this box took (DraftKeys.takeKept), cleared once
    /// the box is empty again (TASK-1014).
    property string keptDraftKey: ""
    onEmptyChanged: DraftKeys.boxEmptied(Backends.chat, root)
    // Once the text wraps the box stays multiline until it is empty again
    // (Teams 461103 / 458473).
    property bool grown: false
    // Teams' link preview (TASK-0148): the first link in the message gets
    // one from Teams' URL preview service, 125 ms after the text changes.
    // {url, title, description, thumbnail, thumbnail_meta, enabled}; the
    // X turns it off for that link (it is sent with previewenabled false),
    // a different first link fetches again. Off with Optional connected
    // experiences or the messaging policy, in a forwarded message and in
    // edits.
    property var urlPreview: null
    /// The first link the preview is for ("" while there is none).
    property string previewUrl: ""
    /// Link previews are allowed here (the conversation decides).
    property bool previewsAllowed: true
    // (Not beside files, local ones too: a files message carries no
    // preview, and 0.6.4 showed one it didn't send.)
    readonly property bool previewShown: (!!urlPreview && urlPreview.enabled || appCardCollapsedShown) && previewsAllowed && !editing && cloudFiles.length === 0 && files.length === 0 && !videoClip
    // An app's link card (TASK-0168): a link to a site with a Teams app gets
    // that app's card (api::link_unfurl), which Collapse preview turns into
    // the plain preview (sent so) and X removes.
    property var appCard: null
    /// An app's sign-in window for the link card (AppAuthWindow); the
    /// newest is kept for --app-auth-test.
    property var lastAuthWindow: null
    function openAppAuth(u, domains) {
        // (By its address, when first needed: Qt WebEngine is loaded once a
        // web page is first shown; TASK-0492.)
        if (!root.authWindow) root.authWindow = Qt.createComponent("AppAuthWindow.qml")
        const w = root.authWindow.createObject(null, { url: u, validDomains: domains })
        lastAuthWindow = w
        w.finished.connect((ok, result) => {
            if (ok) Backends.chat.appLinkAction("requery", root.previewUrl, root.chatId, result)
            Qt.callLater(() => w.destroy())
        })
        w.show()
    }
    /// Show Preview was pressed: the next sign-in answer opens its window.
    property bool autoPopupNext: false
    function showPreview() { autoPopupNext = true; Backends.chat.appLinkAction("install", root.previewUrl, root.chatId, root.appCard.app_id) }
    /// The conversation the link's app is asked from.
    property string chatId: ""
    // (An app's compose action can put its card here too: `fromApp`.)
    // (A link's card as its preview: not beside files or a clip. An app's
    // own card shows whatever else the box holds: Send says when it can't
    // go, with files.)
    readonly property bool appCardShown: !!appCard && !appCard.removed && !appCard.collapsed && !editing && (appCard.fromApp === true || previewsAllowed && cloudFiles.length === 0 && files.length === 0 && !videoClip)
    readonly property bool appCardCollapsedShown: !!appCard && !appCard.removed && appCard.collapsed === true && !!appCard.preview
    readonly property var shownPreview: appCardCollapsedShown ? Object.assign({}, appCard.preview, { enabled: true }) : urlPreview
    /// A SharePoint or OneDrive file's address (its path, or a sharing
    /// link: "/:w:/g/…"), not a page of the site.
    function sharePointFile(url) {
        const m = /^https:\/\/[a-z0-9-]+(-my)?\.sharepoint\.com(\/[^?#]*)/i.exec(url)
        if (!m) return false
        const path = m[2]
        if (/\/_layouts\//i.test(path) || /\.aspx$/i.test(path)) return false
        return /^\/:[a-z]:\//i.test(path) || /\/[^\/]+\.[a-z0-9]{1,6}$/i.test(path)
    }
    function firstLink() {
        const m = String(formattedText()).match(/<a\s+href="([^"]+)"/g) || []
        for (const a of m) {
            const href = a.replace(/^<a\s+href="/, "").replace(/"$/, "").replace(/&amp;/g, "&")
            if (!href.startsWith("mention")) return href
        }
        return ""
    }
    Timer {
        id: linkWatch
        interval: 125
        onTriggered: {
            if (!root.previewsAllowed || root.editing) { root.previewUrl = ""; root.urlPreview = null; return }
            const url = root.firstLink()
            if (url === root.previewUrl) return
            root.previewUrl = url
            // A file in SharePoint or OneDrive: Teams' file card, not a
            // link preview (TASK-0639).
            root.urlPreview = null
            if (!(root.appCard && root.appCard.fromApp)) root.appCard = null
            if (url && root.sharePointFile(url) && !root.editing) { root.fileLinkFound(url); return }
            if (url) Backends.chat.fetchLinkPreview(url, root.chatId)
        }
    }
    Connections {
        target: Backends.chat
        function onUrlPreviewFetched(url, json) {
            if (url !== root.previewUrl || !json) return
            try { root.urlPreview = JSON.parse(json) } catch (e) {}
        }
        function onAppLinkCardFetched(url, json) {
            if (url !== root.previewUrl || !json || (root.appCard && root.appCard.fromApp)) return
            try { root.appCard = JSON.parse(json) } catch (e) {}
            // Teams (707715): after Show Preview installed the app, a
            // sign-in or setup answer opens the app's window by itself
            // (shouldAutoPopup).
            if (root.autoPopupNext && root.appCard && (root.appCard.permission === "auth" || root.appCard.permission === "config")
                    && (root.appCard.auth_url || "").indexOf("https://") === 0)
                root.openAppAuth(root.appCard.auth_url, root.appCard.valid_domains || [])
            root.autoPopupNext = false
        }
    }
    /// What goes with the message: the preview (on or removed), or "".
    function previewForSend() {
        if (!previewsAllowed || editing) return ""
        const link = firstLink()
        if (!link) return ""
        // A SharePoint or OneDrive file goes as its card, with no preview.
        if (sharePointFile(link)) return ""
        if (appCard && link === previewUrl) {
            // A removed app card goes as its preview turned off (Teams' X).
            if (appCard.removed) return appCard.preview ? JSON.stringify(Object.assign({}, appCard.preview, { enabled: false })) : ""
            return ""
        }
        if (urlPreview && link === previewUrl) return JSON.stringify(urlPreview)
        // Not fetched yet (sent at once): Teams gets it as it sends.
        return "fetch"
    }
    /// The app card that goes with the message (as its card, or collapsed as
    /// its preview), or "".
    function appCardForSend() {
        if (appCard && appCard.fromApp && !appCard.removed && !editing) {
            const a = Object.assign({}, appCard)
            delete a.removed; delete a.fromApp
            return JSON.stringify(a)
        }
        if (!previewsAllowed || editing || !appCard || appCard.removed || firstLink() !== previewUrl) return ""
        const c = Object.assign({}, appCard)
        delete c.removed
        return JSON.stringify(c)
    }
    function setAppCard(changes) { root.appCard = Object.assign({}, root.appCard, changes) }
    // Teams' AutoLink: a web address becomes a link when Space or Enter
    // follows it (more than 5 characters; trailing punctuation and an
    // unmatched closing bracket stay outside), or when the whole pasted
    // text is one.
    readonly property var webLink: /^(?:https?:\/\/|www\.)(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)*[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?::[0-9]+)?(?:[\/?]\S*)?$/i
    readonly property var badLink: /^[^?]+%[^0-9a-f]+|^[^?]+%[0-9a-f][^0-9a-f]+|^[^?]+%00|^[^?]+%$|^https?:\/\/[^?\/]+@|^www\.[^?\/]+@/i
    function linkHref(word) {
        if (!webLink.test(word) || badLink.test(word)) return ""
        return /^www\./i.test(word) ? "http://" + word : word
    }
    function linkRange(a, b) {
        const word = input.getText(a, b)
        const href = linkHref(word)
        if (!href || JSON.parse(rich.state(b)).link) return false
        rich.apply(a, b, "link", href + "\t" + word)
        return true
    }
    function autoLinkBeforeCursor() {
        const end = input.cursorPosition
        const before = input.getText(Math.max(0, end - 2048), end)
        const m = before.match(/\S+$/)
        if (!m) return
        let word = m[0]
        if (word.length <= 5) return
        let start = end - word.length
        word = word.replace(/[.+=\s:;"',>]+$/i, "")
        for (const [o, c] of [["(", ")"], ["{", "}"], ["[", "]"]])
            while (word.endsWith(c) && word.split(o).length < word.split(c).length) word = word.slice(0, -1)
        if (linkRange(start, start + word.length)) {
            input.cursorPosition = end
            // The Space or Enter that follows is not part of the link.
            const after = end
            Qt.callLater(() => { if (input.cursorPosition > after) { rich.apply(after, input.cursorPosition, "unlink", ""); input.cursorPosition = after + 1 } })
        }
    }
    property int pasteFrom: -1
    function autoLinkPaste() {
        const a = pasteFrom, b = input.cursorPosition
        pasteFrom = -1
        if (a < 0 || b <= a) return
        const text = input.getText(a, b)
        const t = text.trim()
        if (!t || /\s/.test(t)) return
        const lead = text.indexOf(t)
        linkRange(a + lead, a + lead + t.length)
        input.cursorPosition = b
    }
    // Editing always uses the multiline layout (Teams, measured).
    /// Teams' compact compose (pane under 480 px): the editor across the
    /// box and the tools in the bottom row.
    property bool compact: false
    /// Teams' two-row compose in a meeting's chat pane (Teams desktop 26334,
    /// read 2026-12-13 by the meeting-extras agent, TASK-0776): an editor row
    /// (1 px edge on its top and sides, radius 6 6 0 0) and under it a 45 px
    /// toolbar (edge on its sides and bottom, radius 0 0 4 4) that lies 2 px
    /// over the row; 85 tall on one line, the row growing 20 a line. Focused,
    /// a 2 px brand line 3 above the bottom (none in High contrast).
    property bool twoRow: false
    readonly property real twoRowEdgeH: editorArea.height + 4
    signal appCardSettingsRequested()
    signal appCardPermissionsRequested(string appId)
    readonly property bool multiline: !!loop || hasPastedPicture || appCardShown || (!!sendTo && !sendToInline) || scheduleAt > 0 || post || editing || compact || formatting || files.length > 0 || cloudFiles.length > 0 || !!quote || !!videoClip || grown || previewShown
    // Teams' channel post composer.
    property bool post: false
    property bool announcement: false
    property string subject: ""
    property string headline: ""
    property string bannerTheme: "0"
    // The banner's picture (the cropped PNG) and its size.
    property string bannerImage: ""
    property int bannerImageW: 0
    property int bannerImageH: 0
    readonly property real bannerH: bannerImage ? 200 : 244
    readonly property bool postEmpty: empty && !subject.trim() && !headline.trim() && !bannerImage
    // The post composer's "+" items (measured on winpc 2026-11-24,
    // TASK-0265, new posts and post edits alike): Change permissions ("Who
    // can reply": Everyone / You and moderators, Teams' replyPermission
    // "AuthorAndOwners") and Post in other channels ("Post in": This channel
    // / Multiple channels). Multiple channels adds Teams' cross-post row
    // under the author row (cross-post-toolbar: a 24 px "+" with a 0.67
    // #D1D1D1 edge 16.7 in, 10.3 under the row, then the channels as 95 x
    // 24 #F5F5F5 chips 100 apart from 49.7: the team's picture 24, the
    // channel's name 14 px at 29, a 20 px remove button at the end of the
    // other channels'); "+" opens Choose channels. Editing a post shows its
    // own, as Teams does: Close for Discard, no Announcement, Post saves.
    property string replyPermission: ""
    property string replyPermissionAtStart: ""
    property bool crossPost: false
    /// Other channels picked for this post (Schedule message is offered
    /// only without them, TASK-1079).
    readonly property bool otherChannelsPicked: post && crossPost && crossChannels.length > 0
    /// The post's other channels (ids), and those it had when the edit
    /// began (null until read).
    property var crossChannels: []
    property var crossChannelsAtStart: null
    property string crossPostId: ""
    readonly property string postChannelId: String(root.chatId || Backends.chat.currentChatId)
    readonly property real crossRowH: post && crossPost ? 43.4 : 0
    /// The chips in Teams' order: the post's channel first, or (editing a
    /// cross-post) its channels as Teams lists them, the post's own last.
    readonly property var crossChips: root.editing ? root.crossChannels.concat([root.postChannelId]) : [root.postChannelId].concat(root.crossChannels)
    /// The post's team's thread (the cross-post call names it).
    readonly property string postTeamThread: {
        for (const t of (Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []))
            if ((t.channels || []).some(c => c.id === root.postChannelId)) return t.thread_id || ""
        return ""
    }
    function channelInfo(id) {
        for (const t of (Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : [])) {
            const c = (t.channels || []).find(c => c.id === id)
            if (c) return { team: t, name: c.general ? qsTr("General") : c.name }
        }
        return { team: null, name: "" }
    }
    Connections {
        target: Backends.chat
        enabled: root.post && root.editing && !!root.crossPostId
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.op !== "cross-post-channels" || !r.ok || !r.data || r.data.crossPostId !== root.crossPostId) return
            root.crossChannels = (r.data.channels || []).filter(c => c !== root.postChannelId)
            root.crossChannelsAtStart = root.crossChannels.slice()
        }
    }
    signal closeRequested()
    // The formatting bar shows (always in the post composer).
    readonly property bool fmtOn: formatting || post
    // The delivery header ("IMPORTANT!") is 26 tall above the editor; the
    // post composer's author row and subject (and banner) are above it.
    readonly property real headerH: post ? 57.3 + crossRowH + (announcement ? 12 + bannerH + 12 : 0) + 55.7 : importance ? 26 : sendTo || scheduleAt > 0 ? 25 : 0
    readonly property real boxHeight: post ? headerH + 43 + editorArea.height + 16 + 31.3 + 17.4
        : headerH + (multiline
        ? (formatting ? 44 : 0) + subjectRowH + editorArea.height + (twoRow ? 47 : 44.7)
        : Math.max(46, input.contentHeight + 2.5 + 10 + 8 + 5.5))
    signal submit()
    signal cancelled()
    signal quoteDismissed()
    signal fileRemoved(string path)
    /// Attach media's pictures in a personal account's chat (Teams free
    /// sends them as files).
    signal mediaPicked(var urls)
    signal emojiRequested(Item anchor)
    /// Its fun picker is open (MessageHost sets it): the Emoji, GIFs and
    /// Stickers button shows pressed, as Teams' does (TASK-0700).
    property bool funOpen: false
    signal attachRequested(Item anchor)
    /// A cloud file's card closed (Remove attachment).
    signal cloudRemoved(string key)
    /// The card's link description: Teams' Link settings for that file.
    signal cloudLinkRequested(string key)
    /// The Loop component's link description: its link settings.
    /// The Loop component's Link settings (its file and current choice:
    /// scope as OneDriveShare numbers them, edit).
    signal loopLinkRequested(var fileRef, string fileName, int scope, bool edit)
    /// "+" ▸ Record video clip (offered where `canRecordClip`).
    signal recordClipRequested()
    property bool canRecordClip: false
    /// A recorded clip in the box (Teams puts it before the text):
    /// {path, thumb, width, height, duration, id, url, uploading, error}.
    property var videoClip: null
    /// The new chat form's box: there is no chat yet, so a clip is stored
    /// once the chat is made (as the message goes), and "+" is Teams' short
    /// list (Set delivery options, Schedule meeting, Record video clip; no
    /// app search).
    property bool newConversation: false
    signal clipRemoved()
    signal clipRetry()
    signal typed()
    signal settingsRequested()
    width: 748
    height: bannerShownH + boxHeight + 2 + (post ? 0 : 16)

    function plainText() { return input.getText(0, input.length) }
    // Teams' editor viewport stops growing at 270 (27rem, the editor's
    // 18 of padding included) and scrolls (measured on winpc 2026-11-20:
    // compose-editor-viewport max-height 27rem, overflow-y auto), so the
    // box and its banners stay in view. The post composer grows as before.
    readonly property real textMaxH: root.post ? 1e6 : 270 - 18
    readonly property real textH: Math.min(input.contentHeight, textMaxH)
    readonly property real inputTop: clipCardBox.visible ? clipCardBox.y + clipCardBox.height + 2 : quoteCard.visible ? 14 + quoteCard.height + 4 : fileChips.visible ? fileChips.y + fileChips.height + 8 : 10
    readonly property real textBottom: inputTop + textH
    property real textScroll: 0
    readonly property real maxTextScroll: Math.max(0, input.contentHeight - textH)
    onMaxTextScrollChanged: if (textScroll > maxTextScroll) textScroll = maxTextScroll
    // What is in the editor viewport, all of it (TASK-0994): the quote,
    // clip, files, cards and the (capped) text.
    readonly property real areaContentH: loopCard.visible ? loopCard.y + loopCard.height + 10
        : editLoopCard.visible ? editLoopCard.y + editLoopCard.height + 10
        : cloudCards.visible ? cloudCards.y + cloudCards.height + 13.9
        : previewCard.visible ? previewCard.y + previewCard.height + 6
        : appLinkCard.visible ? appLinkCard.y + appLinkCard.height + 8
        : clipCardBox.visible ? root.textBottom + 8
        : Math.max(root.fmtOn ? 104 : 38, quoteCard.visible ? 14.7 + quoteCard.height + 4 + root.textH + 8 : root.textH + 18)
    /// The most the whole box may take (its host's room for it: Teams 26334
    /// keeps the message list at least 7.5rem tall above it, its
    /// messagePaneLayout's min-height). Past it what is in the editor
    /// viewport scrolls, as Teams' box scrolls inside its border.
    property real maxHeight: Infinity
    // The viewport's room: the box's cap less its banners, header,
    // formatting bar, subject and toolbar (a multiline box's: cards and
    // files make it multiline); at least two lines. The post composer
    // grows as before.
    readonly property real areaMaxH: post || !multiline || !isFinite(maxHeight) ? 1e6
        : Math.max(60, maxHeight - bannerShownH - 2 - 16 - headerH - (formatting ? 44 : 0) - subjectRowH - (twoRow ? 47 : 44.7))
    property real areaScroll: 0
    readonly property real maxAreaScroll: Math.max(0, areaContentH - editorArea.height)
    onMaxAreaScrollChanged: if (areaScroll > maxAreaScroll) areaScroll = maxAreaScroll
    // Scrolls the text first, then the viewport, by `d` (down positive).
    function scrollBy(d) {
        const t = Math.max(0, Math.min(maxTextScroll, textScroll + d))
        const left = d - (t - textScroll)
        textScroll = t
        areaScroll = Math.max(0, Math.min(maxAreaScroll, areaScroll + left))
    }
    // Brings `top`..`bottom` (in the viewport's content) into view.
    function showInArea(top, bottom) {
        if (maxAreaScroll <= 0) return
        if (top < areaScroll) areaScroll = Math.max(0, top - 4)
        else if (bottom > areaScroll + editorArea.height) areaScroll = Math.min(maxAreaScroll, bottom - editorArea.height + 8)
    }
    // The caret, after the viewport has taken the new text's height.
    function keepCaretInArea() {
        const r = input.cursorRectangle
        const top = inputTop - textScroll + r.y
        showInArea(top, top + r.height)
    }
    // Ctrl+Home and Ctrl+End also take the viewport to its top (the quote,
    // clip and files over the text) or its bottom (the cards under it), as
    // far as the caret stays in view: from the keyboard all of the box can
    // be reached.
    function scrollAreaToEnd(end) {
        const r = input.cursorRectangle
        const top = inputTop - textScroll + r.y
        areaScroll = end ? Math.min(maxAreaScroll, Math.max(0, top - 4))
            : Math.max(0, Math.min(maxAreaScroll, top + r.height + 8 - editorArea.height))
    }
    function keepCursorInView() {
        const r = input.cursorRectangle
        if (r.y < textScroll) textScroll = Math.max(0, r.y)
        else if (r.y + r.height > textScroll + textH) textScroll = Math.min(maxTextScroll, r.y + r.height - textH)
        Qt.callLater(keepCaretInArea)
    }
    // Teams' Editor: this box's text is checked as you type (one tile of
    // the Editor session); misspellings are squiggled and clicking one
    // opens Teams' Editor card.
    readonly property string editorDoc: "compose-" + Math.random().toString(36).slice(2)
    property var critiques: []
    property var openCritique: null
    Connections {
        target: Backends.chat
        function onEditorCritiques(doc, json) { if (doc === root.editorDoc) { root.critiques = JSON.parse(json); root.autoCorrect() } }
    }
    // Teams' "Correct words while typing": a critique whose first suggestion
    // may be applied automatically is, once the word is finished, in the
    // languages that have it on (Settings ▸ General ▸ Editor spellcheck).
    property var autoCorrected: Object.create(null)
    function autoCorrect() {
        const auto = root.critiques.filter(c => c.autocorrect && c.suggestions.length && !autoCorrected[c.id])
        if (!auto.length) return
        const langs = JSON.parse(Backends.settings.editorSettingsJson()).autocorrect
        const text = plainText()
        for (const c of auto) {
            const after = text.charAt(c.start + c.length)
            const done = after !== "" && /[\s.,;:!?)]/.test(after) && (input.cursorPosition < c.start || input.cursorPosition > c.start + c.length)
            if (!done || (c.language && langs.indexOf(c.language) < 0)) continue
            autoCorrected[c.id] = true
            const pos = input.cursorPosition
            input.remove(c.start, c.start + c.length)
            // (The service's word, as text: the box is rich text.)
            input.insert(c.start, escapeHtml(String(c.suggestions[0])))
            input.cursorPosition = pos + c.suggestions[0].length - c.length
            return
        }
    }
    Component.onDestruction: Backends.chat.editorClose(editorDoc)
    function checkSpelling() { Backends.chat.editorSetText(editorDoc, plainText()) }
    /// Test hooks: open the card of the i-th critique; close it.
    function critiqueCardForTest(i) { if (critiques[i]) openEditorCard(critiques[i]) }
    function closeCardForTest() { editorCard.close() }
    function applySuggestion(c, s) {
        input.remove(c.start, c.start + c.length)
        input.insert(c.start, escapeHtml(String(s)))
        input.cursorPosition = c.start + s.length
        input.forceActiveFocus()
    }
    function openEditorCard(c) {
        const r = input.positionToRectangle(c.start)
        const p = input.mapToItem(root, r.x, r.y)
        root.openCritique = c
        editorCard.critique = c
        // Above the word, its suggestions lined up with it; below when there
        // is no room.
        editorCard.x = Math.max(0, Math.min(root.width - editorCard.width, p.x - 16))
        // Its height from its parts (the suggestions aren't laid out yet).
        const h = 38 + 36 * c.suggestions.length + 45.3
        const top = root.mapToItem(null, 0, p.y).y
        editorCard.y = top - h - 6 >= 0 ? p.y - h - 6 : p.y + r.height + 6
        editorCard.open()
    }
    EditorCard {
        id: editorCard
        parent: root
        onPicked: s => { const c = root.openCritique; if (c) root.applySuggestion(c, s) }
        onIgnoreAll: if (root.openCritique) Backends.chat.editorIgnoreWord(root.openCritique.word)
        onAddToDictionary: if (root.openCritique) Backends.chat.editorAddWord(root.openCritique.word)
        onClosed: root.openCritique = null
    }
    // The text as clean HTML (RichText), for Teams' message HTML.
    function formattedText() { return rich.exportHtml() }
    // What applies at the cursor (the formatting bar's pressed buttons),
    // and where the quotes and code blocks are.
    property var richState: ({})
    property var richRegions: []
    function refreshRichState() {
        let st
        try { st = JSON.parse(rich.state(input.cursorPosition)) } catch (e) { st = ({}) }
        // A format set for the next text shows on the bar as Teams' does.
        const f = caretFmt
        if (f && f.pos === input.cursorPosition) for (const op in f.ops) st[op] = f.ops[op]
        richState = st
        try { richRegions = JSON.parse(rich.regions()) } catch (e) { richRegions = [] }
    }
    // Teams' caret formatting: Bold, Italic, Underline, Strikethrough and
    // Code with nothing selected and the cursor not in a word set the
    // format for the next text typed there (pressing again takes it back);
    // in a word (or touching one, not at its paragraph's start or end) the
    // whole space-delimited word is selected and formatted (Teams web
    // 2026-12-09). {pos, len, ops: {bold: true, ...}} until the text
    // changes or the cursor moves.
    property var caretFmt: null
    property bool applyingCaret: false
    // A change on its way that isn't typing (undo/redo, a message or
    // draft loaded): a character it puts in gets no autoformat and opens
    // no emoji suggestions.
    property bool untyped: false
    function untypedChange(f) {
        const was = untyped
        // (Suggestions open for the text before it go with it.)
        closeSlash(); closeEmoji()
        untyped = true
        try { f() } finally { untyped = was }
    }
    // (A caret format waiting goes: the text it was for has changed.)
    function undoRedo(redo) {
        caretFmt = null
        untypedChange(() => { if (redo) input.redo(); else input.undo() })
    }
    readonly property var inlineOps: ["bold", "italic", "underline", "strike", "code"]
    function inlineFormat(op) {
        if (input.selectionStart !== input.selectionEnd) { format(op, ""); return }
        const pos = input.cursorPosition
        const word = String(rich.caretWord(pos)).split(",").map(Number)
        if (word.length === 2 && word[0] >= 0) {
            input.select(word[0], word[1])
            format(op, "")
            return
        }
        let base = {}
        try { base = JSON.parse(rich.state(pos)) } catch (e) { base = {} }
        const ops = caretFmt && caretFmt.pos === pos ? Object.assign({}, caretFmt.ops) : {}
        if (op in ops) delete ops[op]
        else ops[op] = !base[op]
        caretFmt = Object.keys(ops).length ? { pos: pos, len: input.length, ops: ops } : null
        input.forceActiveFocus()
        refreshRichState()
    }
    // The text typed where a caret format waits takes it (the run typed
    // since, set or cleared as the format says).
    function applyCaretFormat() {
        const f = caretFmt
        if (!f || applyingCaret) return
        caretFmt = null
        const grew = input.length - f.len, end = input.cursorPosition
        if (grew <= 0 || end !== f.pos + grew) return
        applyingCaret = true
        for (const op in f.ops) {
            let st = {}
            try { st = JSON.parse(rich.state(end)) } catch (e) { st = {} }
            if (op === "link") { if (st.link) rich.apply(f.pos, end, "unlink", "") }
            else if (!!st[op] !== f.ops[op]) rich.apply(f.pos, end, op, "")
        }
        input.cursorPosition = end
        applyingCaret = false
    }
    // Teams' Markdown autoformat after each typed character (RichText's
    // autoformat: *bold*, _italic_, ~strike~, `code`, # headings, > quote,
    // 1. and - lists, ``` code block, [text](address)).
    property int lastLength: 0
    function autoformatTyped() {
        if (root.textOnly || applyingCaret || input.preeditText) return
        applyingCaret = true
        let r = {}
        try { r = JSON.parse(rich.autoformat(input.cursorPosition) || "{}") } catch (e) { r = {} }
        applyingCaret = false
        if (r.pos === undefined) return false
        input.cursorPosition = r.pos
        if (r.off) caretFmt = { pos: r.pos, len: input.length, ops: (o => { o[r.off] = false; return o })({}) }
        refreshRichState()
        return true
    }
    // The code card's More options (Teams' code block menu, measured on
    // winpc 2026-11-10: 195 wide; "Display option" 32 tall in #616161, then
    // the "Auto-detect language" check item, its check 6 in and the label
    // at 50). Teams also offers "Make this collaborative" (a Loop
    // component; OST has no Loop yet).
    Popup {
        id: codeMenu
        property var region: null
        parent: Overlay.overlay
        width: 195; padding: 4
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        contentItem: Column {
            // Make this collaborative (Teams web 2026-12-09): the block
            // becomes a Loop code block component (in a box that takes Loop
            // components, before sending).
            Rectangle {
                id: hcFillCollab
                visible: root.loopAllowed && !root.loop && !root.editing && root.scheduleAt === 0
                width: parent.width; height: 32; radius: 4
                color: collabHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "loop-page-20"; size: 20 }
                Text { x: 34; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Make this collaborative"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFillCollab, root.th.textStrong) }
                HoverHandler { id: collabHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { const r = codeMenu.region; codeMenu.close(); if (r) root.makeCollaborative(r) } }
                Accessible.role: Accessible.MenuItem
                Accessible.name: qsTr("Make this collaborative")
            }
            Rectangle { visible: hcFillCollab.visible; x: -4; width: parent.width + 8; height: 9; color: "transparent"; Rectangle { y: 4; width: parent.width; height: 1; color: root.th.divider } }
            Item {
                width: parent.width; height: 32
                Text { x: 6; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Display option"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary }
            }
            Rectangle {
                id: hcFill1
                width: parent.width; height: 32; radius: 4
                color: autoHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { visible: !!codeMenu.region && codeMenu.region.auto === true; x: 6; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: root.th.onFill(hcFill1, root.th.textStrong) }
                Text { x: 50; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Auto-detect language"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill1, root.th.textStrong) }
                HoverHandler { id: autoHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        const r = codeMenu.region
                        codeMenu.close()
                        if (r) { rich.apply(r.start, r.start, "autolang", r.auto ? "0" : "1"); root.refreshRichState() }
                    }
                }
                Accessible.role: Accessible.CheckBox
                Accessible.checked: !!codeMenu.region && codeMenu.region.auto === true
                Accessible.name: qsTr("Auto-detect language")
            }
        }
    }
    // Teams' code block languages (id, name), as its editor lists them.
    readonly property var codeLanguages: [["plaintext", qsTr("Plain Text")], ["bash", "Bash"], ["c", "C"], ["cpp", "C++"], ["csharp", "C#"], ["css", "CSS"],
        ["dart", "Dart"], ["dockerfile", "DockerFile"], ["dos", "DOS"], ["go", "Go"], ["graphql", "GraphQL"], ["html", "HTML"], ["http", "HTTP"],
        ["java", "Java"], ["javascript", "JavaScript"], ["json", "JSON"], ["jsp", "JSP"], ["jsx", "JSX"], ["kotlin", "Kotlin"], ["kql", "KQL"],
        ["latex", "LaTeX"], ["lisp", "Lisp"], ["markdown", "Markdown"], ["objectivec", "Objective-C"], ["octave", "Octave"], ["perl", "Perl"],
        ["php", "PHP"], ["powershell", "PowerShell"], ["python", "Python"], ["r", "R"], ["ruby", "Ruby"], ["rust", "Rust"], ["scala", "Scala"],
        ["scss", "SCSS"], ["shell", "Shell"], ["sql", "SQL"], ["swift", "Swift"], ["typescript", "TypeScript"], ["vbnet", "VB.NET"],
        ["vbscript", "VBScript"], ["verilog", "Verilog"], ["vhdl", "VHDL"], ["xml", "XML"], ["yaml", "YAML"]]
    function codeLanguageName(id) { const l = codeLanguages.find(l => l[0] === id); return l ? l[1] : qsTr("Plain Text") }
    MenuPopup {
        id: langMenu
        parent: Overlay.overlay
        property var region: null
        items: root.codeLanguages.map(l => ({ label: l[1], checked: !!langMenu.region && langMenu.region.lang === l[0] }))
        height: Math.min(implicitHeight, 320)
        onPicked: i => { if (region) { rich.apply(region.start, region.start, "lang", root.codeLanguages[i][0]); root.refreshRichState() } }
    }
    // A formatting bar command on the selection (or the word at the cursor).
    function format(op, arg) {
        const a = input.selectionStart, b = input.selectionEnd
        rich.apply(a, b, op, arg || "")
        // A new table takes the cursor into its first cell, as in Teams.
        if (op === "table") {
            for (let p = Math.max(a, b); p <= Math.max(a, b) + 3 && p <= input.length; p++)
                if (JSON.parse(rich.state(p)).table) { input.cursorPosition = p; break }
        }
        input.forceActiveFocus()
        refreshRichState()
    }
    function escapeHtml(t) { return root.th.esc(t).replace(/\n/g, "<br>") }
    // A value inside a double-quoted attribute of markup built here.
    function setPlain(t) { untypedChange(() => { emptyBox(); if (t) input.insert(0, escapeHtml(t)) }) }
    function setHtml(h) { untypedChange(() => { emptyBox(); if (h) input.insert(0, h); input.cursorPosition = input.length }) }
    /// The box emptied as Teams' editor empties: a plain paragraph again,
    /// no pending caret format (QTextEdit's clear keeps the first block's
    /// heading, quote, list or code format).
    function emptyBox() { input.clear(); rich.apply(0, 0, "reset", ""); caretFmt = null; refreshRichState() }
    function clear() { if (slashGoto) closeGoto(); emptyBox(); media = []; urlPreview = null; appCard = null; previewUrl = ""; loop = null }
    // The box as a draft, which Teams keeps with its formatting: the text
    // (the Drafts list's preview), RichText's HTML and the pictures in it.
    // A box holding a Loop component isn't kept as a draft: Teams drops
    // the whole draft (its text too) when you leave the chat, and the
    // component's file stays in your chat files (seen on winpc
    // 2026-11-20, OST group test, three times).
    function draftState() {
        const text = plainText()
        if (root.loop) return { text: "", html: "", media: [], loop: true }
        return { text: text, html: text.trim() ? formattedText() : "", media: text.trim() ? mediaInUse() : [], loop: false }
    }
    // A kept draft back in the box, as it was typed ({text, html, media};
    // a draft from before formatting was kept has only text).
    function setDraftState(d) { untypedChange(() => loadDraftState(d)) }
    function loadDraftState(d) {
        // (Another chat's box: /goto's pill and the lists go.)
        if (slashGoto) closeGoto()
        closeSlash(); closeEmoji()
        emptyBox()
        media = d && d.media ? d.media : []
        root.loop = null
        // One taken from another device (Teams' roamed draft) is in a sent
        // message's form, so it loads as editing one does.
        if (d && d.editHtml) { setMessage({ edit_html: d.editHtml, edit_media: d.editMedia || [] }); refreshRichState(); return }
        // A message that couldn't go comes back in the box's own HTML.
        if (d && d.qtHtml) { setHtml(d.html || ""); refreshRichState(); return }
        if (d && d.html) importRich(d.html)
        else if (d && d.text) input.insert(0, escapeHtml(d.text))
    }
    // One of your messages to edit: its edit form keeps the emoticons,
    // custom emoji and pictures (as Teams' edit does); else its text.
    function setMessage(m) {
        media = m.edit_media || []
        if (root.editing) {
            root.importance = m.importance === "high" || m.importance === "urgent" ? m.importance : ""
            root.editFiles = (m.files || []).filter(f => !!f.object_url)
                .map(f => ({ key: f.object_url, name: f.name || "", kind: f.file_type || "", existing: true }))
            root.editFilesAtStart = root.editFiles.map(f => f.key)
            root.editClip = (m.videos || []).length ? m.videos[0] : null
            root.removedClips = []
            const lc = (m.cards || []).find(c => c.content_type === "application/vnd.microsoft.card.fluidEmbedCard" && c.content && c.content.componentUrl)
            root.editLoop = lc ? { url: String(lc.content.componentUrl), name: "", description: "" } : null
            root.removedLoops = []
            if (root.editLoop) Backends.appHost.loopHostRequest("editLoopInfo", "editloop:" + root.editorDoc, JSON.stringify({ url: root.editLoop.url }))
            if (root.post) {
                root.subject = m.subject || ""
                root.replyPermission = m.reply_permission === "AuthorAndOwners" ? "AuthorAndOwners" : ""
                root.replyPermissionAtStart = root.replyPermission
                root.crossPostId = m.cross_post_id || ""
                root.crossPost = !!root.crossPostId
                root.crossChannels = []
                root.crossChannelsAtStart = root.crossPostId ? null : []
                if (root.crossPostId) Backends.chat.channelAction("cross-post-channels", "", root.postChannelId, root.crossPostId)
            }
        }
        // Mention tokens in Teams' colour; a shared contact's icon.
        // A mention that ends a line gets a pick's word joiner after it
        // (TASK-0449: Teams sends no space after a mention), so what's
        // typed after it is plain text, not the mention's.
        const tokens = String(m.edit_html || "").replace(/<a href="(mention[^"]*)">/g, '<a href="$1" style="color:' + root.th.brandForeground1 + '; text-decoration:none">')
            .replace(/(<a href="mention[^"]*"[^>]*>(?:(?!<\/a>)[\s\S])*<\/a>)(?=<\/p>|<br|<\/li>|<\/td>|$)/g, "$1" + root.afterPick)
        setHtml(m.edit_html ? root.th.messageHtml(tokens) : (m.html || escapeHtml(m.text || "")))
        // An edit of this message that wasn't saved comes back, over the
        // message as it is now (edited elsewhere since or not: the person
        // decides at Done; TASK-1012).
        root.editDraftOf = root.editing ? String(m.id || "") : ""
        if (root.editDraftOf) applyEditDraft(root.chats.editDraftJson(root.editDraftOf))
    }
    /// The message whose edit this box holds (its kept draft goes when the
    /// edit is cancelled; a saved edit drops it in the backend).
    property string editDraftOf: ""
    onCancelled: if (editDraftOf) root.chats.dropEditDraft(editDraftOf)
    /// An edit that wasn't saved, back in the box as Done left it
    /// (chatBackend's editDraftJson: the box's own HTML, its quote and
    /// pictures as JSON, and what else Done sent as `extras`). setMessage()
    /// has laid the message out as it is; every field Done sends is set
    /// over it as it was, "none" and "removed" included, so a second Done
    /// sends what the first did (Codex on #892: a cleared importance, a
    /// removed clip and code blocks came back as the message had them).
    /// Not restored, so chosen again by hand: cloud files, a new Loop
    /// component, other channels. A plain edit's comes back as text only.
    function applyEditDraft(json) {
        let d = null
        try { d = json ? JSON.parse(json) : null } catch (e) { d = null }
        if (!d) return
        // The text: a rich edit's in RichText's own HTML, read back as a
        // kept chat draft is (code blocks, quotes, inline code); a plain
        // edit's is escaped text with breaks.
        if (d.media) {
            input.clear()
            rich.importHtml(String(d.html || ""), String(root.th.brandForeground1))
            input.cursorPosition = input.length
            refreshRichState()
            try { quote = d.quote ? JSON.parse(d.quote) : null } catch (e) { quote = null }
            try { media = JSON.parse(d.media) } catch (e) { }
        } else setHtml(d.html || "")
        let x = null
        try { x = d.extras ? JSON.parse(d.extras) : null } catch (e) { x = null }
        if (!x) return
        // (editExtras() writes importance, removedFiles and files always,
        // and the rest only when set: a key it left out is "none".)
        root.importance = x.importance === "high" || x.importance === "urgent" ? x.importance : ""
        const removedFiles = x.removedFiles || []
        root.editFiles = root.editFiles.filter(f => removedFiles.indexOf(f.key) < 0)
        root.editLocalFiles = String(x.files || "").split("\n").filter(l => l && !l.startsWith("cloud:"))
        // The message's clip taken off (its id in removedClips), and one
        // recorded in the edit (already stored: it can't be made again).
        root.removedClips = x.removedClips || []
        if (root.editClip && root.removedClips.indexOf(root.editClip.id) >= 0) root.editClip = null
        root.videoClip = x.clipBox && x.clipBox.id ? x.clipBox : null
        // The message's Loop component discarded (its file is gone).
        root.removedLoops = x.removedLoops || []
        if (root.editLoop && root.removedLoops.indexOf(root.editLoop.url) >= 0) root.editLoop = null
        if (root.post) {
            root.subject = typeof x.subject === "string" ? x.subject : root.subject
            // ("Everyone" is how a cleared choice goes.)
            if (x.replyPermission) root.replyPermission = x.replyPermission === "AuthorAndOwners" ? "AuthorAndOwners" : ""
        }
    }
    function insertText(t) { input.insert(input.cursorPosition, t); input.forceActiveFocus() }
    /// A returned message (`html`) ahead of what was typed since: Qt's own
    /// HTML (`qtHtml`: a message with pictures or a clip, as it was sent)
    /// put in as it is; RichText's export (a message with files) through
    /// the importer with what the box holds, so code blocks, quotes and
    /// inline code stay (TASK-1014).
    function prependHtml(html, qtHtml) {
        if (qtHtml) insertHtmlAt(0, html || "")
        else importRich((html || "") + formattedText())
    }
    /// Qt's own HTML put in at `pos`, as it is.
    function insertHtmlAt(pos, html) { input.insert(pos, html) }
    /// RichText's HTML into the box (replacing what it holds), the cursor
    /// at its end.
    function importRich(html) {
        rich.importHtml(html, String(root.th.brandForeground1))
        input.cursorPosition = input.length
        refreshRichState()
    }
    // What the fun picker put in: [{src, kind, id, title, unicode, url, width,
    // height}], each shown as an <img> with that src and sent in Teams' form.
    property var media: []
    function insertMedia(m) {
        media = media.concat([m])
        // As the compose box shows them: emoticons in the line (20), GIFs
        // fitted to 444 x 250 (as sent), stickers at 180.
        let w = 20, h = 20
        if (m.kind === "gif") {
            const s = Math.min(1, 444 / Math.max(1, m.width), 250 / Math.max(1, m.height))
            w = Math.floor(m.width * s); h = Math.round(m.height * s)
        } else if (m.kind === "sticker") { w = 180; h = 180 }
        else if (m.kind === "image") {
            const s = Math.min(1, 240 / Math.max(1, m.width), 180 / Math.max(1, m.height))
            w = Math.floor(m.width * s); h = Math.round(m.height * s)
        } else if (m.kind === "pasted") {
            // A pasted picture at its own size, at most as wide as the box
            // (Teams' max-width 100%).
            const s = Math.min(1, Math.max(40, input.width - 4) / Math.max(1, m.width))
            w = Math.floor(m.width * s); h = Math.round(m.height * s)
        }
        input.insert(input.cursorPosition, "<img src=\"" + root.th.esc(m.src) + "\" width=\"" + w + "\" height=\"" + h + "\">")
        input.forceActiveFocus()
    }
    /// The box's own document (QTextDocument HTML), as Send reads it.
    function editorHtml() { return input.getFormattedText(0, input.length) }
    // The picked items still in the text (Qt's HTML escapes an address's
    // "&" as "&amp;").
    function mediaInUse() {
        const html = input.getFormattedText(0, input.length)
        return media.filter(m => html.indexOf(m.src) >= 0 || html.indexOf(root.th.esc(m.src)) >= 0)
    }
    // A picture the box shows that lost its picture: more picture
    // characters (U+FFFC) in the text than pictures in it, while one of
    // the box's pictures is no longer in the text. Send refuses it (0.6.5's
    // live check: such a message went without its picture, unsaid). The
    // same character pasted as text, with no picture gone, is only text.
    function picturesLost() {
        const chars = (input.getText(0, input.length).match(/\ufffc/g) || []).length
        if (!chars) return false
        const pictures = (input.getFormattedText(0, input.length).match(/<img\b/gi) || []).length
        return chars > pictures && mediaInUse().length < media.length
    }
    function focusEditor() { input.forceActiveFocus() }
    /// Tab (or Shift+Tab) out of the message: what comes next.
    function leaveEditor(forward) {
        const to = input.nextItemInFocusChain(forward)
        if (to && to !== input) to.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason)
    }
    /// Shift+Tab in the message: the cell before in a table, else out.
    function backtabInEditor() {
        if (root.richState.table && root.richState.prevCell >= 0) { input.cursorPosition = root.richState.prevCell; return }
        leaveEditor(false)
    }
    // Teams opens the post composer in its subject.
    function focusSubject() { if (post) subjectField.forceActiveFocus(); else input.forceActiveFocus() }
    // Teams' ":" emoji suggestions (its EmoticonColon autocomplete, Teams
    // web 2026-12-09): a word of ":" and two or more letters (one, once
    // the list is open) lists Teams' emoticons in its search order; a
    // closing ":" on an exact name, or a text emoticon (":)", "<3") typed
    // as a word of its own, turns into the emoticon at once.
    property int emojiAt: -1
    property string emojiToken: ""
    property bool emojiCatalogAsked: false
    property bool emojiBusy: false
    function closeEmoji() { emojiAt = -1; emojiToken = ""; if (emojiSuggest.opened) emojiSuggest.close() }
    function checkEmoji(typedOne) {
        if (emojiBusy) return
        if (root.textOnly || input.selectionStart !== input.selectionEnd) { closeEmoji(); return }
        const pos = input.cursorPosition
        // (Code keeps what's typed: no emoticons in a code block or inline
        // code, as Teams' editor.)
        let st = {}
        try { st = JSON.parse(rich.state(pos)) } catch (e) {}
        if (st.code || st.codeBlock) { closeEmoji(); return }
        const from = Math.max(0, pos - 64)
        const before = input.getText(from, pos)
        const m = /(^|[\s\u00a0\u2028\u2029\ufffc])(\S+)$/.exec(before)
        if (!m || (m.index === 0 && m[1] === "" && from > 0)) { closeEmoji(); return }
        const token = m[2], at = pos - token.length
        if (typedOne) {
            const t = String(root.app.textEmoticon(token))
            if (t) { closeEmoji(); insertEmoticonAt(at, pos, t); return }
            if (/^:[a-z][\w-]*:$/i.test(token)) {
                const hit = JSON.parse(root.app.emojiShortcodes(token.slice(1, -1), true, JSON.stringify(root.emojiRecent)) || "[]")
                if (hit.length) { closeEmoji(); insertEmoticonAt(at, pos, hit[0].id); return }
            }
        }
        // (Once the list is open one letter keeps it, as Teams' while
        // backspacing; text and cursor changes both come here, so it must
        // hold for the second one too.)
        const oneLetter = token.length === 2 && emojiSuggest.opened
        const re = /^:[a-z]:$/i.test(token) || (oneLetter ? /^:[a-z][\w-]*:?$/i : /^:[a-z][\w-]+:?$/i).test(token)
        if (!re) { closeEmoji(); return }
        const rows = JSON.parse(root.app.emojiShortcodes(token.replace(/^:/, "").replace(/:$/, ""), /:$/.test(token), JSON.stringify(root.emojiRecent)) || "[]")
        if (!rows.length) {
            // (The catalogue loads on first use; the list follows.)
            if (!emojiCatalogAsked) { emojiCatalogAsked = true; root.app.emoticonUrl("yes", 20) }
            closeEmoji(); return
        }
        emojiAt = at; emojiToken = token
        emojiSuggest.rows = rows
        if (!emojiSuggest.opened) emojiSuggest.open()
    }
    // An emoticon in place of at..to, as the fun picker puts one in (in
    // the preferred skin tone when it has tones).
    // The emoticons put in from the ":" list, newest first: Teams' emoji
    // search ranks these a tenth higher. Like Teams' stored recent items
    // (getStoredRecentItems(emoji), kept on the device), the list is this
    // device's, not the roamed recentReactions.
    property var emojiRecent: { try { return JSON.parse(root.settingsApi.setting("composeEmojiRecent") || "[]") } catch (e) { return [] } }
    function rememberEmoji(id) {
        const recent = [id].concat(emojiRecent.filter(n => n !== id)).slice(0, 30)
        emojiRecent = recent
        root.settingsApi.setSetting("composeEmojiRecent", JSON.stringify(recent))
    }
    /// An emoticon's 20 px picture on Teams' CDN; a skin tone is the base
    /// emoticon's "_s{tone+1}" file ("yes-tone3": yes/default/20_f_s4.png).
    function emoticonSrc(key) {
        const m = /^(.+)-tone([1-5])$/.exec(String(key))
        const base = m ? m[1] : String(key)
        return "https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/" + base + "/default/20_f" + (m ? "_s" + (Number(m[2]) + 1) : "") + ".png"
    }
    function insertEmoticonAt(at, to, id) {
        emojiBusy = true
        rememberEmoji(String(id))
        const key = String(root.app.emoticonToned(id))
        input.remove(at, to)
        input.cursorPosition = at
        insertMedia({ src: root.emoticonSrc(key),
                      kind: "emoji", id: key, title: root.app.emoticonName(key), unicode: root.app.emoticonUnicode(key) })
        emojiBusy = false
    }
    Connections {
        target: root.app
        function onEmoticonsVersionChanged() { if (input.activeFocus) root.checkEmoji(false) }
    }
    ComposeSuggest {
        id: emojiSuggest
        th: root.th
        // (Placed in the box's own coordinates, so it follows the box when
        // the window or the panes beside it change; kept 8 inside the
        // window.)
        parent: root
        margins: 8
        mode: "emoji"
        readonly property rect line: input.positionToRectangle(Math.max(0, root.emojiAt))
        x: input.mapToItem(root, line.x, line.y).x - 1
        y: input.mapToItem(root, line.x, line.y).y - height
        onPicked: i => {
            const r = rows[i]
            const at = root.emojiAt, to = input.cursorPosition
            root.closeEmoji()
            if (r && at >= 0 && to >= at) root.insertEmoticonAt(at, to, r.id)
            input.forceActiveFocus()
        }
    }
    // Teams' slash commands (its SlashCommands autocomplete, Teams web
    // 2026-12-09): "/" at the start of the message lists the commands this
    // conversation has, the ones used last first under "Recently used";
    // letters after it keep those whose name holds them, under
    // "Suggestions", in Teams' order (slashCommandsInComposeConfig). A
    // space, or anything before the "/", closes the list. The host sets
    // which commands apply (slashCommands) and runs the ones about the
    // conversation (slashCommand).
    property var slashCommands: []
    signal slashCommand(string name)
    readonly property var slashOrder: ["apps", "available", "away", "brb", "busy", "code", "delete", "dnd", "gif", "goto", "hide", "leavechannel",
        "leavechat", "leavemeeting", "loop", "meetnow", "mute", "notifications", "offline", "participants", "record", "remindchannel",
        "removehistory", "reset", "schedulemessage", "settings", "shortcuts", "unmute", "window", "workflows"]
    function slashDef(name) {
        switch (name) {
        case "apps": return { label: qsTr("Add an app"), icon: "apps-20" }
        case "available": return { label: qsTr("Set your status to available"), icon: "slash-status-20", status: "Available", done: qsTr("Your status is set to available.") }
        case "away": return { label: qsTr("Set your status to away"), icon: "slash-status-20", status: "Away", done: qsTr("Your status is set to away.") }
        case "brb": return { label: qsTr("Set your status to be right back"), icon: "slash-status-20", status: "BeRightBack", done: qsTr("Your status is set to be right back.") }
        case "busy": return { label: qsTr("Set your status to busy"), icon: "slash-status-20", status: "Busy", done: qsTr("Your status is set to busy.") }
        case "code": return { label: qsTr("Add a code block"), icon: "code-block-20" }
        case "dnd": return { label: qsTr("Set your status to do not disturb"), icon: "slash-status-20", status: "DoNotDisturb", done: qsTr("Your status is set to do not disturb.") }
        case "gif": return { label: qsTr("Add a GIF"), icon: "gif-20" }
        case "goto": return { label: qsTr("Go right to a chat or channel"), icon: "people-chat-20" }
        case "hide": return { label: qsTr("Hide the chat"), icon: "eye-off-20" }
        case "leavechat": return { label: qsTr("Leave the chat"), icon: "person-arrow-left-20" }
        case "loop": return { label: qsTr("Add a Loop paragraph"), icon: "loop-page-20" }
        case "meetnow": return { label: qsTr("Start a quick meeting"), icon: "slash-meet-now-20" }
        case "mute": return { label: qsTr("Mute the chat"), icon: "alert-off-20" }
        case "unmute": return { label: qsTr("Unmute the chat"), icon: "alert-20" }
        case "notifications": return { label: qsTr("Manage channel notifications"), icon: "alert-20" }
        case "offline": return { label: qsTr("Set your status to offline"), icon: "slash-status-20", status: "Offline", done: qsTr("Your status is set to offline.") }
        case "participants": return { label: root.post || root.slashChannel ? qsTr("See who's in the channel") : root.slashMeeting ? qsTr("See who's in the meeting") : qsTr("See who's in the chat"), icon: "people-chat-20" }
        case "record": return { label: qsTr("Record a video clip"), icon: "video-chat-20" }
        case "remindchannel": return { label: qsTr("Set up a reminder for the channel"), icon: "alert-20" }
        case "removehistory": return { label: qsTr("Remove chat history"), icon: "delete-20" }
        case "reset": return { label: qsTr("Reset your presence status"), icon: "slash-status-20", status: "Reset", done: qsTr("Your presence status is reset.") }
        case "schedulemessage": return { label: qsTr("Schedule a message"), icon: "send-clock-20" }
        case "settings": return { label: qsTr("Open Settings"), icon: "settings-20" }
        case "shortcuts": return { label: qsTr("Open keyboard shortcuts"), icon: "keyboard-20" }
        case "workflows": return { label: qsTr("Set up and manage workflows"), icon: "workflows-20" }
        }
        return null
    }
    /// Channel and meeting chat wording for /participants.
    property bool slashChannel: false
    property bool slashMeeting: false
    // The commands used last (most recent first), kept on this device.
    property var slashRecent: { try { return JSON.parse(root.settingsApi.setting("slashRecent") || "[]") } catch (e) { return [] } }
    property bool slashFiltered: false
    function closeSlash() { if (slashSuggest.opened) slashSuggest.close() }
    function checkSlash() {
        // (The longest command is 16 characters: a longer box holds none,
        // and isn't read on every key.)
        if (!slashCommands.length || editing || slashGoto || input.length > 20) { closeSlash(); return }
        const pos = input.cursorPosition
        const all = input.getText(0, input.length)
        if (pos !== input.length || !/^\/[a-z]*$/i.test(all)) { closeSlash(); return }
        const q = all.slice(1).toLowerCase()
        let names = slashOrder.filter(n => slashCommands.indexOf(n) >= 0 && n.indexOf(q) >= 0)
        if (!q) names = slashRecent.filter(n => names.indexOf(n) >= 0).concat(names.filter(n => slashRecent.indexOf(n) < 0))
        const rows = names.map(n => Object.assign({ key: n, name: "/" + n }, slashDef(n))).filter(r => !!r.label)
        if (!rows.length) { closeSlash(); return }
        slashFiltered = !!q
        slashSuggest.rows = rows
        if (!slashSuggest.opened) slashSuggest.open()
    }
    function runSlash(name) {
        closeSlash()
        emptyBox()
        const recent = [name].concat(slashRecent.filter(n => n !== name)).slice(0, 10)
        slashRecent = recent
        root.settingsApi.setSetting("slashRecent", JSON.stringify(recent))
        const d = slashDef(name) || {}
        if (d.status) {
            root.app.setMyStatus(d.status)
            root.mainWindow.showToast({ text: d.done, intent: "success" })
        }
        else if (name === "code") format("codeblock", "")
        else if (name === "goto") openGoto()
        else if (name === "loop") insertLoop()
        else if (name === "record") { if (root.canRecordClip) recordClipRequested() }
        else if (name === "schedulemessage") { if (root.scheduleAllowed && !root.editing) schedulePopup.openFor(attachButton(), false) }
        else if (name === "apps") { plusFlyout.anchorItem = toolButton("message-extension-flyout-command"); plusFlyout.open() }
        else if (name === "gif") root.gifRequested(toolButton("UnifiedFunPicker"))
        else slashCommand(name)
        if (name !== "goto") input.forceActiveFocus()
    }
    /// The fun picker on its GIFs tab (/gif).
    signal gifRequested(Item anchor)
    /// A toolbar button on show, by its Teams id (else the box).
    function toolButton(id) {
        const find = it => {
            for (var c of it.children) {
                if (c.visible && c.modelData && c.modelData.id === id) return c
                var f = find(c)
                if (f) return f
            }
            return null
        }
        return find(root) || root
    }
    ComposeSuggest {
        id: slashSuggest
        th: root.th
        parent: root
        margins: 8
        mode: "slash"
        header: root.slashFiltered ? qsTr("Suggestions") : qsTr("Recently used")
        readonly property rect line: input.positionToRectangle(0)
        x: 14
        y: input.mapToItem(root, 0, line.y).y - height
        onPicked: i => { const r = rows[i]; if (r) root.runSlash(r.key) }
    }

    // /goto: Teams' command pill in the box ("/goto" and "Type a chat or
    // channel", 334 x 32 at (8, 6), NeutralBackground3Hover, radius 4)
    // with the go-to list over it (334 wide, its bottom on the pill;
    // Teams web 2026-12-09). The list is the title bar's go-to search.
    property bool slashGoto: false
    property var gotoRows: []
    property int gotoCurrent: 0
    function openGoto() {
        root.chats.loadGotoAffinity()
        root.chats.loadGotoPeople()
        slashGoto = true
        gotoField.text = ""
        refreshGoto()
        gotoField.forceActiveFocus()
    }
    function closeGoto() {
        slashGoto = false
        gotoRows = []
        if (gotoList.opened) gotoList.close()
        input.forceActiveFocus()
    }
    function refreshGoto() {
        gotoRows = root.mainWindow.gotoRowsFor ? root.mainWindow.gotoRowsFor(gotoField.text) : []
        gotoCurrent = 0
        if (gotoRows.length && slashGoto) { if (!gotoList.opened) gotoList.open() }
        else if (gotoList.opened) gotoList.close()
    }
    function pickGoto(i) {
        const r = gotoRows[i]
        closeGoto()
        if (r && root.mainWindow.gotoPick) root.mainWindow.gotoPick(r)
    }
    Connections {
        target: root.chats
        function onGotoAffinityJsonChanged() { if (root.slashGoto) root.refreshGoto() }
        function onGotoPeopleJsonChanged() { if (root.slashGoto) root.refreshGoto() }
    }
    Popup {
        id: gotoList
        parent: gotoPill
        margins: 8
        width: 334; padding: 0
        height: Math.min(334, 4 + root.gotoRows.length * 48 + 2)
        closePolicy: Popup.CloseOnPressOutside
        focus: false
        x: 0
        y: -height - 2
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        ListView {
            id: gotoView
            x: 4; y: 4; width: parent.width - 8; height: parent.height - 6
            clip: true; spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            model: root.gotoRows
            currentIndex: root.gotoCurrent
            onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
            ScrollBar.vertical: ScrollBar { policy: gotoView.contentHeight > gotoView.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
            delegate: Rectangle {
                id: grow
                required property var modelData
                required property int index
                readonly property bool on: index === root.gotoCurrent
                readonly property string title: modelData.kind === "person" ? (modelData.plain_name || modelData.name || "") : (modelData.title || "")
                width: gotoView.width - (gotoView.contentHeight > gotoView.height ? 14 : 0); height: 46; radius: 4
                color: growHover.hovered ? root.th.menuHover : "transparent"
                border.width: on ? 2 : 0; border.color: root.th.textStrong
                Avatar {
                    x: 8; y: 7; size: 32
                    square: grow.modelData.kind === "channel"
                    name: grow.title
                    photoId: grow.modelData.kind === "person" ? (grow.modelData.mri || "") : grow.modelData.kind === "channel" ? "team:" + (grow.modelData.group || "") : ""
                    group: grow.modelData.kind === "chat" && !grow.modelData.meeting
                    meeting: !!grow.modelData.meeting
                }
                Text {
                    x: 48; y: 6; height: 19; width: parent.width - x - 8
                    elide: Text.ElideRight; textFormat: Text.StyledText
                    text: root.gotoBold(grow.title, gotoField.text)
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                }
                Text {
                    x: 48; y: 23; height: 17; width: parent.width - x - 8
                    visible: !!grow.modelData.sub
                    elide: Text.ElideRight; textFormat: Text.PlainText
                    text: grow.modelData.sub || ""
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                }
                HoverHandler { id: growHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.pickGoto(grow.index) }
                Accessible.role: Accessible.ListItem
                Accessible.name: grow.title
                Accessible.selected: grow.on
            }
        }
    }
    /// A title with the words typed bold where its words start.
    function gotoBold(title, typed) {
        const words = String(typed || "").toLowerCase().split(/\s+/).filter(w => !!w)
        return String(title).split(/(\s+)/).map(part => {
            var w = words.find(w => part.toLowerCase().startsWith(w))
            return w ? "<b>" + root.th.esc(part.slice(0, w.length)) + "</b>" + root.th.esc(part.slice(w.length)) : root.th.esc(part)
        }).join("")
    }
    // Ctrl+K: Teams' Insert link popover, its Text to display the selection
    // or the word at the cursor (which the link then replaces); over the
    // bar's Insert link button, or with the bar closed centred 217 in from
    // the box's start with its bottom on the box (Teams web 2026-12-09).
    function showLinkShortcut() {
        if (input.selectionStart === input.selectionEnd) {
            const word = String(rich.caretWord(input.cursorPosition)).split(",").map(Number)
            if (word.length === 2 && word[0] >= 0) input.select(word[0], word[1])
        }
        if (root.fmtOn && formatBar.showLinkOnBar()) return
        formatBar.showLinkAt(formatBar.parent, 217, 0)
    }
    // Ctrl+Alt+4: Quote, the cursor staying where it was (the empty
    // paragraph Teams adds after a quote that ends the box comes after it).
    function quoteShortcut() {
        const a = input.selectionStart, b = input.selectionEnd, at = input.cursorPosition
        format("quote", "")
        if (a === b) input.cursorPosition = Math.min(at, input.length)
        else input.select(a, b)
        refreshRichState()
    }
    function wrapSelection(tag) {
        const op = { b: "bold", i: "italic", u: "underline", s: "strike", ul: "ul", ol: "ol" }[tag] || tag
        if (inlineOps.indexOf(op) >= 0) inlineFormat(op)
        else format(op, "")
    }
    function requestCancel() { discardDialog.open() }

    // The compose banner.
    Rectangle {
        id: hcFill2
        visible: !!root.bannerText || root.draftConflict
        width: parent.width; height: root.noticeH + 4; radius: 4
        color: root.bannerDanger ? root.th.pick("#FCF4F6", "#3E1F25", "#000000") : root.th.pick("#E6E6E6", "#3D3D3D", "#000000")
        border.color: root.bannerDanger ? root.th.pick("#F3D6D8", "#4F222B", "#FFFFFF") : root.th.divider; border.width: 0.67
        Text {
            id: bannerLabel
            x: 16.7; y: root.bannerAction && root.bannerText ? 7.9 : root.noticeH === 28 ? 4 : 4.7
            width: parent.width - 16.7 - (root.bannerAction && root.bannerText ? bannerActionButton.width + 32 : root.bannerDismissible && root.bannerText ? 36 : 16.7)
            elide: root.bannerAction && root.bannerText ? Text.ElideNone : Text.ElideRight
            wrapMode: root.bannerAction && root.bannerText ? Text.Wrap : Text.NoWrap
            // Teams' RoamingDraftConflictBanner: its text and a "View draft" link.
            textFormat: root.bannerText ? Text.PlainText : Text.StyledText
            text: root.bannerText ? root.bannerText
                : qsTr("There's a draft saved from another platform") + "&nbsp;&nbsp;<a href=\"view\">" + qsTr("View draft") + "</a>"
            linkColor: root.th.brandForeground1
            onLinkActivated: root.viewConflict()
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.th.onFill(hcFill2, root.bannerDanger && root.bannerText ? root.th.pick("#C4314B", "#E73550", "#FFFFFF") : root.th.textStrong)
            HoverHandler { enabled: !root.bannerText; cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
        Rectangle {
            id: bannerActionButton
            visible: !!root.bannerAction && !!root.bannerText
            x: parent.width - 16 - width; y: 6
            width: bannerActionLabel.implicitWidth + 16; height: 24; radius: 4
            color: bannerActionHover.hovered ? root.th.menuHover : root.th.pick("#FFFFFF", "#292929", "#000000")
            border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
            Text { id: bannerActionLabel; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.bannerAction; font.family: root.th.font; font.pixelSize: 14; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(bannerActionButton, root.th.text) }
            HoverHandler { id: bannerActionHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.bannerActionClicked() }
            Accessible.role: Accessible.Button
            Accessible.name: root.bannerAction
        }
        Item {
            visible: root.bannerDismissible && !!root.bannerText && !root.bannerAction
            x: parent.width - 28.7; y: 0.7; width: 28; height: 28
            FluentIcon { x: 3.5; y: 7.25; size: 16; name: "dismiss-16"; color: root.th.onFill(hcFill2, closeBannerHover.hovered ? root.th.brand : (root.bannerDanger ? root.th.pick("#C4314B", "#E73550", "#FFFFFF") : root.th.textStrong)) }
            HoverHandler { id: closeBannerHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.bannerText = "" }
            ToolTip.visible: closeBannerHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Close this notification")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close notification")
        }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: root.bannerText || qsTr("There's a draft saved from another platform")
    }
    Rectangle {
        id: storageBanner
        visible: root.storageFull
        y: (root.bannerText || root.draftConflict ? root.noticeH : 0) + root.noteH
        width: parent.width; height: root.storageH + 6; radius: 6
        color: root.th.pick("#FDF3F4", "#3E1F25", "#000000")
        border.color: root.th.pick("#EEACB2", "#6E0811", "#FFFFFF"); border.width: 0.67
        Row {
            x: 12; y: 0; height: root.storageH
            spacing: 8
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: "error-circle-20-filled"; color: root.th.pick("#C4314B", "#E73550", "#FFFFFF") }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Attachment storage is full")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: root.th.text
            }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 12
            y: 0; height: root.storageH
            spacing: 8
            Repeater {
                model: [{ key: "manage", label: qsTr("Manage") }, { key: "more", label: qsTr("Get more storage") }]
                Rectangle {
                    id: sbBtn
                    required property var modelData
                    anchors.verticalCenter: parent.verticalCenter
                    width: sbLabel.implicitWidth + 16; height: 24; radius: 4
                    color: sbHover.hovered ? root.th.menuHover : "transparent"
                    border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                    Text { id: sbLabel; anchors.centerIn: parent; textFormat: Text.PlainText; text: sbBtn.modelData.label; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.text }
                    HoverHandler { id: sbHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.core.openExternal(sbBtn.modelData.key === "manage" ? "https://onedrive.live.com/?gologin=true" : "https://aka.ms/GetMoreStorage") }
                    Accessible.role: Accessible.Button
                    Accessible.name: sbBtn.modelData.label
                }
            }
        }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: qsTr("Attachment storage is full")
    }
    function storageBannerForTest() { return storageBanner }
    // The file name conflict banner (measured on teams.live.com,
    // 2026-11-29): 36 tall on the box's top (radius 4 at the top), #FBF6D9
    // with a #F2E384 line, its text 14/20 #835C00 at 16: "Uploading a copy
    // because a file with the same name is shared " and "in a Teams
    // chat." underlined, which hovers a card of the older file (300 wide,
    // 16 in: its 32 px glyph, the name 14 semibold, "Last modified … by …"
    // 12 #616161); at the right Reshare older file instead (24 tall,
    // white, a #D1D1D1 line, radius 4, 12 semibold, 8 in) and Close (28,
    // the 16 px dismiss).
    Rectangle {
        id: conflictBanner
        visible: !!root.fileConflict
        y: (root.bannerText || root.draftConflict ? root.noticeH : 0) + root.noteH + root.storageH
        width: parent.width; height: root.conflictH + 6
        topLeftRadius: 4; topRightRadius: 4
        readonly property color fg: root.th.pick("#835C00", "#FFDE8A", "#FFFFFF")
        color: root.th.pick("#FBF6D9", "#463100", "#000000")
        border.color: root.th.pick("#F2E384", "#835C00", "#FFFFFF"); border.width: 1
        Text {
            id: conflictText
            x: 17; y: 8
            width: reshareBtn.x - x - 5
            elide: Text.ElideRight
            textFormat: Text.StyledText
            text: qsTr("Uploading a copy because a file with the same name is shared %1").arg("<a href=\"older\">" + qsTr("in a Teams chat.") + "</a>")
            linkColor: conflictBanner.fg
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.th.onFill(conflictBanner, conflictBanner.fg)
            onLinkHovered: link => { if (link) olderCard.open(); else olderCard.close() }
            HoverHandler { cursorShape: conflictText.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
        Rectangle {
            id: reshareBtn
            x: closeConflict.x - 5 - width; y: 6
            width: reshareLabel.implicitWidth + 18; height: 24; radius: 4
            color: reshareHover.hovered ? root.th.menuHover : root.th.pick("#FFFFFF", "#292929", "#000000")
            border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
            Text { id: reshareLabel; anchors.centerIn: parent; text: qsTr("Reshare older file instead"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.text }
            HoverHandler { id: reshareHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.reshareRequested() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Reshare older file instead")
        }
        Item {
            id: closeConflict
            x: parent.width - 29; y: 4; width: 28; height: 28
            FluentIcon { anchors.centerIn: parent; size: 16; name: "dismiss-16"; color: root.th.onFill(conflictBanner, closeConflictHover.hovered ? root.th.brand : conflictBanner.fg) }
            HoverHandler { id: closeConflictHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.fileConflictDismissed() }
            ToolTip.visible: closeConflictHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Close this notification")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close notification")
        }
        Popup {
            id: olderCard
            readonly property var older: root.fileConflict ? root.fileConflict.older : null
            // (Centred over the link, its bottom on the link's top.)
            x: conflictText.x + conflictText.implicitWidth - 52 - width / 2
            y: conflictText.y - height
            width: 300; height: Math.max(84, olderCol.implicitHeight + 32)
            padding: 0
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            background: FluentSurface { depth: 8; radius: 4; color: root.th.surface }
            contentItem: Item {
                FluentIcon { x: 16; y: 26; size: 32; name: root.chipIcon(olderCard.older ? olderCard.older.name : ""); color: root.th.textSecondary }
                Column {
                    id: olderCol
                    x: 60; y: 16; width: 224
                    Text { width: parent.width; elide: Text.ElideMiddle; textFormat: Text.PlainText; text: olderCard.older ? olderCard.older.name : ""; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                    Text {
                        width: parent.width; wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: olderCard.older ? (olderCard.older.modified_by ? qsTr("Last modified %1 by %2").arg(root.agoText(olderCard.older.modified)).arg(olderCard.older.modified_by) : qsTr("Last modified %1").arg(root.agoText(olderCard.older.modified))) : ""
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary
                    }
                }
            }
        }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: qsTr("Uploading a copy because a file with the same name is shared %1").arg(qsTr("in a Teams chat."))
    }
    function conflictBannerForTest() { return { shown: conflictBanner.visible, text: conflictText.text, card: olderCard.opened, y: conflictBanner.y, height: conflictBanner.height } }
    function showOlderCardForTest(on) { if (on) olderCard.open(); else olderCard.close() }
    /// "1 minute ago", as Teams free's hover card words the older file's
    /// last change.
    function agoText(t) {
        const d = new Date(t)
        if (isNaN(d)) return ""
        const s = Math.max(0, (Date.now() - d.getTime()) / 1000)
        if (s < 60) return qsTr("just now")
        if (s < 3600) { const n = Math.max(1, Math.floor(s / 60)); return n === 1 ? qsTr("1 minute ago") : qsTr("%1 minutes ago").arg(n) }
        if (s < 86400) { const n = Math.floor(s / 3600); return n === 1 ? qsTr("1 hour ago") : qsTr("%1 hours ago").arg(n) }
        const n = Math.floor(s / 86400)
        return n === 1 ? qsTr("1 day ago") : n < 30 ? qsTr("%1 days ago").arg(n) : d.toLocaleDateString(Qt.locale(), Locale.ShortFormat)
    }
    function chipIcon(name) {
        return /\.(mp4|mov|m4v|wmv|avi|webm|mkv|3gp|3g2|3gpp|asf|m2ts|mts|ts|mp4v)$/i.test(name) ? "ft-video-32"
             : /\.(png|jpe?g|gif|bmp|webp|heic|jfif|tif)$/i.test(name) ? "image-20" : "document-20"
    }
    Rectangle {
        visible: !!root.noteText
        y: root.bannerText || root.draftConflict ? root.noticeH : 0
        width: parent.width; height: root.noteH + 6; radius: 6
        color: root.th.pick("#F0F0F0", "#2E2E2E", "#000000")
        Rectangle { width: parent.width; height: root.th.tableBorder; color: root.th.divider; radius: 6 }
        Text {
            id: noteLabel
            x: 16; y: 8; width: parent.width - 32 - (root.noteDismissible ? 28 : 0)
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: root.noteText
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.noteMuted ? root.th.textSecondary : root.th.textStrong
        }
        Rectangle {
            id: hcFillNote
            visible: root.noteDismissible
            x: parent.width - 32; y: 4; width: 28; height: 28; radius: 4
            color: closeNoteHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; size: 16; name: "dismiss-16"; color: root.th.onFill(hcFillNote, closeNoteHover.hovered ? root.th.brand : root.th.textStrong) }
            HoverHandler { id: closeNoteHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.noteDismissed() }
            ToolTip.visible: closeNoteHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Close this notification")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close notification")
        }
        Accessible.role: Accessible.StaticText
        Accessible.name: root.noteText
    }
    // The post composer's elevation (Fluent shadow 8).
    FluentSurface { visible: root.post; y: box.y; width: box.width; height: box.height; depth: 8; radius: 6; color: root.th.surface }
    Rectangle {
        id: box
        y: root.bannerShownH
        width: parent.width; height: root.boxHeight
        radius: 6
        // (The two-row pane compose: 6 at the top, 4 at the bottom, its edges
        // drawn by the rows below.)
        bottomLeftRadius: root.twoRow ? 4 : 6; bottomRightRadius: root.twoRow ? 4 : 6
        // Teams desktop 26334 (TASK-0708): a chat's box is NeutralBackground1
        // (#FFFFFF, Dark #292929) in a 1 px border, 46 tall on one line;
        // the post composer's stays as measured on the web; a chat where
        // you can't send greys it (TASK-0617).
        color: root.blockedText ? root.th.bgDisabled : root.post ? root.th.surface : root.th.input
        border.color: root.th.divider
        border.width: root.twoRow ? 0 : root.post ? 0.67 : 1
        clip: true
        // The two-row compose's edges: the editor row's top and sides, then
        // the toolbar's sides and bottom (its top cut off), 2 px over it.
        readonly property color twoRowEdge: root.th.pick("#E0E0E0", "#525252", "#FFFFFF")
        Rectangle {
            visible: root.twoRow
            width: parent.width; height: root.twoRowEdgeH
            color: "transparent"; border.width: 1; border.color: box.twoRowEdge
            topLeftRadius: 6; topRightRadius: 6; bottomLeftRadius: 0; bottomRightRadius: 0
        }
        Item {
            visible: root.twoRow
            y: root.twoRowEdgeH - 2; width: parent.width; height: parent.height - y
            clip: true
            Rectangle {
                y: -1; width: parent.width; height: parent.height + 1
                color: box.color; border.width: 1; border.color: box.twoRowEdge
                topLeftRadius: 0; topRightRadius: 0; bottomLeftRadius: 4; bottomRightRadius: 4
            }
        }

        // The post composer's author row, subject or banner and subheading.
        Item {
            id: postHead
            visible: root.post
            width: parent.width; height: root.post ? root.headerH : 0
            Item {
                x: 16.7; y: 0.7; width: parent.width - 33.3; height: 56.7
                Avatar { x: 0; y: 12; size: 32; name: Backends.core.userName; photoId: Backends.core.userMri || "" }
                Text {
                    x: 42; y: 18; textFormat: Text.PlainText; text: Backends.core.userName
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                }
                Rectangle {
                    id: hcFill3
                    x: parent.width - 32; y: 12.3; width: 32; height: 31.3; radius: 4
                    color: postCloseHover.hovered ? root.th.hover : "transparent"
                    // (Editing a post: Close.)
                    readonly property bool closes: root.postEmpty || root.editing
                    FluentIcon { anchors.centerIn: parent; size: 20; name: parent.closes ? "dismiss-20" : "delete-20"; color: root.th.onFill(hcFill3, postCloseHover.hovered ? root.th.brand : root.th.textStrong) }
                    HoverHandler { id: postCloseHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.editing ? root.requestCancel() : root.postEmpty ? root.closeRequested() : root.requestCancel() }
                    Accessible.role: Accessible.Button
                    Accessible.name: closes ? qsTr("Close") : qsTr("Discard")
                }
                Rectangle { y: Math.round(parent.height - 1); width: parent.width; height: 1; color: root.th.divider }
            }
            // Post in other channels: "+" and the channels.
            Item {
                id: crossRow
                visible: root.crossRowH > 0
                x: 16.7; y: 67.7; width: parent.width - 33.3; height: 26
                Rectangle {
                    id: crossAdd
                    y: 1; width: 24; height: 24; radius: 4
                    color: crossAddHover.hovered ? root.th.hover : root.th.surface
                    border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                    FluentIcon { anchors.centerIn: parent; size: 12; name: "add-16"; color: root.th.onFill(crossAdd, root.th.text) }
                    HoverHandler { id: crossAddHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.openChooseChannels() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Select cross post channels")
                }
                Row {
                    x: 33; y: 0; spacing: 3
                    Repeater {
                        model: root.crossChips
                        Item {
                            id: chip
                            required property string modelData
                            readonly property var info: root.channelInfo(modelData)
                            readonly property bool own: modelData === root.postChannelId
                            width: 97; height: 26
                            Rectangle {
                                x: 1; y: 1; width: 95; height: 24; radius: 4
                                color: root.th.pick("#F5F5F5", "#333333", "#000000")
                                Avatar {
                                    size: 24; square: true; squareRadius: 4
                                    name: chip.info.team ? chip.info.team.name : ""
                                    initialsText: chip.info.team ? String(chip.info.team.name).split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase() : ""
                                    photoId: chip.info.team ? "team:" + chip.info.team.id : ""
                                }
                                Text {
                                    x: 29; y: 2; width: (chip.own ? 95 : 75) - 29
                                    elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: chip.info.name
                                    font.family: root.th.font; font.pixelSize: 14
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    color: root.th.text
                                }
                                Rectangle {
                                    id: chipRemove
                                    visible: !chip.own
                                    x: 75; y: 2; width: 20; height: 20; radius: 4
                                    color: chipRemoveHover.hovered ? root.th.hover : "transparent"
                                    FluentIcon { anchors.centerIn: parent; size: 12; name: "dismiss-12"; color: root.th.onFill(chipRemove, root.th.textStrong) }
                                    HoverHandler { id: chipRemoveHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: root.crossChannels = root.crossChannels.filter(c => c !== chip.modelData) }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Remove %1").arg(chip.info.name)
                                }
                                HoverHandler { id: chipHover }
                                ToolTip.visible: chipHover.hovered; ToolTip.delay: 500
                                ToolTip.text: (chip.info.team ? chip.info.team.name + " - " : "") + chip.info.name
                            }
                            Accessible.role: Accessible.ListItem
                            Accessible.name: (chip.info.team ? chip.info.team.name + " - " : "") + chip.info.name
                        }
                    }
                }
            }
            // Announcement: the banner.
            Rectangle {
                id: bannerEdit
                visible: root.announcement
                x: 12.7; y: 69.3 + root.crossRowH; width: parent.width - 25.3; height: root.bannerH; radius: 4
                // With a picture the headline is white over it.
                readonly property var colors: root.bannerImage ? [root.th.banner(root.bannerTheme)[0], "#FFFFFF"] : root.th.banner(root.bannerTheme)
                color: colors[0]
                clip: true
                Image {
                    visible: !!root.bannerImage
                    anchors.fill: parent
                    source: root.bannerImage
                    fillMode: Image.PreserveAspectCrop
                    smooth: true; mipmap: true
                }
                // Delete background image (32 x 33.3, 80% white, radius 6,
                // 12.7 from the top right).
                Rectangle {
                    id: hcFill4
                    visible: !!root.bannerImage
                    x: parent.width - 12.7 - width; y: 12.7; width: 32; height: 33.3; radius: 6
                    color: delImgHover.hovered ? root.th.hc(root.th.surface, root.th.hcHighlight) : Qt.rgba(1, 1, 1, 0.8)
                    border.color: root.th.stroke; border.width: 0.67
                    FluentIcon { anchors.centerIn: parent; size: 20; name: "delete-20"; color: root.th.onFill(hcFill4, delImgHover.hovered ? root.th.brand : root.th.textStrong) }
                    HoverHandler { id: delImgHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.bannerImage = ""; root.bannerImageW = 0; root.bannerImageH = 0 } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Delete background image")
                }
                border.width: 0.67
                border.color: parseInt(root.bannerTheme, 10) >= 6 ? Qt.rgba(1, 1, 1, root.th.dark ? 0.1 : 0.2) : Qt.rgba(0, 0, 0, root.th.dark ? 0.1 : 0.05)
                TextEdit {
                    id: headlineEdit
                    x: 1.3 + 12; width: parent.width - 2.7 - 24
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: TextEdit.AlignHCenter
                    wrapMode: TextEdit.Wrap
                    text: root.headline
                    onTextChanged: {
                        if (text.length > 44) { const c = cursorPosition; text = text.slice(0, 44); cursorPosition = Math.min(c, 44) }
                        if (text !== root.headline) root.headline = text
                    }
                    font.family: root.th.font; font.pixelSize: 40; font.weight: Font.DemiBold
                    color: root.th.onFill(bannerEdit, bannerEdit.colors[1])
                    selectionColor: root.th.selectionFill
                    Keys.onReturnPressed: event => { if (event.modifiers & Qt.ControlModifier) root.trySubmit(); else subjectField.forceActiveFocus() }
                    Text {
                        visible: !headlineEdit.text && !headlineEdit.preeditText
                        width: parent.width; horizontalAlignment: Text.AlignHCenter
                        text: qsTr("Type a headline"); font: headlineEdit.font; color: root.th.onFill(bannerEdit, bannerEdit.colors[1])
                    }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Type a headline")
                }
                Rectangle {
                    x: parent.width - 12.8 - width; y: parent.height - 12.6 - height
                    width: 65.3; height: 32.7; radius: 4
                    color: root.th.surface
                    Rectangle {
                        id: schemeButton
                        x: 0.7; y: 0.7; width: 32; height: 31.3; radius: 4
                        color: schemeHover.hovered ? root.th.hover : "transparent"
                        Rectangle {
                            anchors.centerIn: parent; width: 16; height: 16; radius: 4
                            color: bannerEdit.colors[0]
                            border.width: 0.67; border.color: Qt.rgba(37 / 255, 36 / 255, 36 / 255, 0.2)
                        }
                        HoverHandler { id: schemeHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: schemes.opened ? schemes.close() : schemes.open() }
                        ToolTip.visible: schemeHover.hovered && !schemes.opened; ToolTip.delay: 500; ToolTip.text: qsTr("Color scheme")
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Color scheme") + ", " + root.th.bannerNames[parseInt(root.bannerTheme, 10) || 0]
                        // Teams' scheme picker: 12 swatches (16, radius 4) in
                        // two rows of six, 28 apart, above the button with its
                        // right edge on the button's.
                        Popup {
                            id: schemes
                            x: parent.width - width; y: -height - 0.7
                            width: 181.3; height: 69.3; padding: 0
                            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                            Repeater {
                                model: 12
                                Rectangle {
                                    required property int index
                                    x: 12.6 + 28 * (index % 6); y: 12.7 + 28 * Math.floor(index / 6)
                                    width: 16; height: 16; radius: 4
                                    color: root.th.banner(String(index))[0]
                                    border.width: 0.67; border.color: Qt.rgba(37 / 255, 36 / 255, 36 / 255, 0.2)
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { root.bannerTheme = String(parent.index); schemes.close() } }
                                    Accessible.role: Accessible.CheckBox
                                    Accessible.checked: root.bannerTheme === String(index)
                                    Accessible.name: root.th.bannerNames[index]
                                }
                            }
                        }
                    }
                    Rectangle {
                        id: hcFill5
                        x: 32.7; y: 0.7; width: 32; height: 31.3; radius: 4
                        color: uploadHover.hovered ? root.th.hover : "transparent"
                        FluentIcon { anchors.centerIn: parent; size: 20; name: "image-add-20"; color: root.th.onFill(hcFill5, uploadHover.hovered ? root.th.brand : root.th.textStrong) }
                        HoverHandler { id: uploadHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: bannerImageDialog.start() }
                        ToolTip.visible: uploadHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Upload an image")
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Upload an image")
                    }
                }
            }
            // Add a subject / Add a subheading.
            Item {
                x: 10.7; y: 57.3 + root.crossRowH + (root.announcement ? 12 + root.bannerH + 12 : 0)
                width: parent.width - 21.3; height: 55.7
                TextInput {
                    id: subjectField
                    x: 12; y: 15; width: parent.width - 24; height: 24
                    verticalAlignment: TextInput.AlignVCenter
                    maximumLength: 250
                    text: root.subject
                    onTextEdited: root.subject = text
                    font.family: root.th.font; font.pixelSize: 18
                    color: root.th.text
                    selectionColor: root.th.selectionFill
                    selectByMouse: true
                    clip: true
                    Keys.onReturnPressed: event => { if (event.modifiers & Qt.ControlModifier) root.trySubmit(); else input.forceActiveFocus() }
                    Keys.onTabPressed: input.forceActiveFocus()
                    Text {
                        visible: !subjectField.text && !subjectField.preeditText
                        text: root.announcement ? qsTr("Add a subheading") : qsTr("Add a subject")
                        font: subjectField.font; color: root.th.pick("#707070", "#ADADAD", "#FFFFFF")
                    }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: root.announcement ? qsTr("Add a subheading") : qsTr("Add a subject")
                }
                Rectangle {
                    anchors.bottom: parent.bottom; width: parent.width
                    height: subjectField.activeFocus ? 2 : root.th.tableBorder
                    color: subjectField.activeFocus ? root.th.brand : root.th.textSecondary
                }
            }
        }

        // The delivery option header (measured): 14/20 bold uppercase,
        // DarkOrange foreground for Important, 16 in, 26 tall.
        Text {
            id: importanceHeader
            visible: !!root.importance
            x: 16.7; y: 3; height: 20; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: (root.importance === "urgent" ? qsTr("Urgent!") : qsTr("Important!")).toUpperCase()
            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold
            color: root.importance === "urgent" ? root.th.redForeground3 : root.th.pick("#DA3B01", "#E9835E", "#FFFFFF")
        }
        // "Send to: thread only ⌄" (measured on winpc 2026-11-10): 12 px
        // brand, "Send to:" bold, a 12 px chevron 4 after; 12 in, 5 down. Its
        // menu (Thread only / Thread and channel) opens above it.
        Item {
            id: sendToRow
            visible: !!root.sendTo
            x: 12; y: 5; height: 20
            width: sendToLabel.implicitWidth + 4 + 12
            Text {
                id: sendToLabel
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.StyledText
                text: root.sendTo === "channel" ? qsTr("<strong>Send to:</strong> thread and channel") : qsTr("<strong>Send to:</strong> thread only")
                font.family: root.th.font; font.pixelSize: 12; color: root.th.brandForeground1
            }
            FluentIcon { x: sendToLabel.implicitWidth + 4; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: root.th.brandForeground1 }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: sendToMenu.open() }
            Accessible.role: Accessible.ButtonMenu
            Accessible.name: root.th.plain(sendToLabel.text)
            MenuPopup {
                id: sendToMenu
                y: -height - 4; x: -35
                items: [{ label: qsTr("Thread only"), checked: root.sendTo !== "channel" }, { label: qsTr("Thread and channel"), checked: root.sendTo === "channel" }]
                onPicked: i => { root.sendTo = i === 1 ? "channel" : "thread"; input.forceActiveFocus() }
            }
        }
        Item {
            visible: root.subjectRowH > 0
            x: 10.7; y: root.headerH + 43
            width: parent.width - 21.3; height: 55.7
            TextInput {
                id: threadSubjectField
                x: 12; y: 15; width: parent.width - 24; height: 24
                verticalAlignment: TextInput.AlignVCenter
                maximumLength: 250
                text: root.subject
                onTextEdited: root.subject = text
                font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
                color: root.th.text
                selectionColor: root.th.selectionFill
                selectByMouse: true
                clip: true
                Keys.onReturnPressed: event => { if (event.modifiers & Qt.ControlModifier) root.trySubmit(); else input.forceActiveFocus() }
                Keys.onTabPressed: input.forceActiveFocus()
                Text {
                    visible: !threadSubjectField.text && !threadSubjectField.preeditText
                    text: qsTr("Add a subject")
                    font: threadSubjectField.font; color: root.th.pick("#707070", "#ADADAD", "#FFFFFF")
                }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Add a subject")
            }
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width
                height: threadSubjectField.activeFocus ? 2 : root.th.tableBorder
                color: threadSubjectField.activeFocus ? root.th.brand : root.th.pick("#4D4D4D", "#ADADAD", "#000000")
            }
        }
        // "Select Send to deliver on {day} at {time} ⌄" while the message
        // is scheduled (12 px brand, "Send" — "Post" in a channel's post
        // composer — bold; 12 in, 5 down); it reopens the schedule with
        // "Cancel scheduled time". With Important or Urgent set it follows
        // the header in the same row, 12 after it (Teams 26334 lays the
        // importance label and this line out in one flex row, the line
        // padded 5px 12px 0; TASK-0993). In a narrow box the line takes the
        // room left after the label and ends in "…", its chevron kept, the
        // whole line in a tooltip after a second (Teams' label: max-width
        // 100%, truncate, no wrap; its tooltip's showDelay 1000).
        Item {
            id: scheduleRow
            visible: root.scheduleAt > 0 && !root.sendTo
            x: importanceHeader.visible ? importanceHeader.x + importanceHeader.implicitWidth + 12 : 12
            y: 5; height: 20
            width: Math.max(0, Math.min(scheduleLabel.implicitWidth + 4 + 12, parent.width - x - 12))
            Text {
                id: scheduleLabel
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(0, Math.min(implicitWidth, scheduleRow.width - 4 - 12))
                elide: Text.ElideRight
                textFormat: Text.StyledText
                text: root.scheduleText(root.editing ? qsTr("Select <strong>Done</strong> to deliver on %1 at %2") : root.post ? qsTr("Select <strong>Post</strong> to deliver on %1 at %2") : qsTr("Select <strong>Send</strong> to deliver on %1 at %2"), root.scheduleAt)
                font.family: root.th.font; font.pixelSize: 12; color: root.th.brandForeground1
            }
            FluentIcon { x: scheduleLabel.width + 4; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: root.th.brandForeground1 }
            HoverHandler { id: scheduleHover; cursorShape: Qt.PointingHandCursor }
            ToolTip.visible: scheduleLabel.truncated && scheduleHover.hovered; ToolTip.delay: 1000
            ToolTip.text: root.th.plain(scheduleLabel.text)
            TapHandler { onTapped: schedulePopup.openFor(scheduleRow, !root.editing) }
            Accessible.role: Accessible.ButtonMenu
            Accessible.name: root.th.plain(scheduleLabel.text)
        }
        // The formatting bar (Teams' simplified-formatting-toolbar).
        FormatBar {
            id: formatBar
            tierWidth: root.tierWidth
            visible: root.fmtOn
            post: root.post
            announcementButton: !root.editing
            onAnnouncementToggled: { root.announcement = !root.announcement; if (root.announcement) headlineEdit.forceActiveFocus() }
            // In a chat, inside the box's 1 px border (Teams desktop's
            // simplified-formatting-toolbar at (1, 1), 850 wide in 852;
            // TASK-0703).
            x: root.post ? 0.7 : 1; y: root.headerH + (root.post ? 0 : 1); width: parent.width - (root.post ? 0 : 2)
            editing: root.editing
            st: root.richState
            selectedText: input.selectedText
            onCommand: (op, arg) => { if (root.inlineOps.indexOf(op) >= 0 && !arg) root.inlineFormat(op); else if (op === "quote") root.quoteShortcut(); else root.format(op, arg) }
            onDiscardRequested: root.requestCancel()
            onUndoRequested: { root.undoRedo(false); input.forceActiveFocus() }
            onRedoRequested: { root.undoRedo(true); input.forceActiveFocus() }
        }

        // /goto's command pill (Teams web 2026-12-09): "/goto" (14 semibold,
        // the chat icon before it) and its field, X to drop the command.
        Rectangle {
            id: gotoPill
            visible: root.slashGoto
            x: 8; y: root.headerH + 6; width: 334; height: 32; radius: 4
            color: root.th.pick("#EBEBEB", "#383838", "#000000")
            border.color: root.th.highContrast ? "#FFFFFF" : "transparent"; border.width: root.th.highContrast ? 1 : 0
            FluentIcon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "people-chat-20"; size: 16; color: root.th.pick("#616161", "#ADADAD", "#FFFFFF") }
            Text {
                x: 29; anchors.verticalCenter: parent.verticalCenter
                text: "/goto"
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.textStrong
            }
            TextInput {
                id: gotoField
                x: 85; width: 202; height: 30; y: 1
                verticalAlignment: TextInput.AlignVCenter
                clip: true; selectByMouse: true
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                selectionColor: root.th.selectionFill
                onTextChanged: if (root.slashGoto) root.refreshGoto()
                Keys.onUpPressed: { if (root.gotoRows.length) root.gotoCurrent = (root.gotoCurrent + root.gotoRows.length - 1) % root.gotoRows.length }
                Keys.onDownPressed: { if (root.gotoRows.length) root.gotoCurrent = (root.gotoCurrent + 1) % root.gotoRows.length }
                Keys.onReturnPressed: { if (root.gotoRows.length) root.pickGoto(root.gotoCurrent) }
                Keys.onEnterPressed: { if (root.gotoRows.length) root.pickGoto(root.gotoCurrent) }
                Keys.onEscapePressed: root.closeGoto()
                Keys.onPressed: e => { if (e.key === Qt.Key_Backspace && !text) { root.closeGoto(); e.accepted = true } }
                Text {
                    visible: !gotoField.text && !gotoField.preeditText
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Type a chat or channel")
                    font: gotoField.font; color: root.th.pick("#616161", "#ADADAD", "#FFFFFF")
                }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Type a chat or channel")
            }
            Rectangle {
                x: 289; y: 6; width: 32; height: 20; radius: 4
                color: gotoXHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                HoverHandler { id: gotoXHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.closeGoto() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear command")
            }
        }
        // The editor: across the box (multiline) or left of the side toolbar.
        Item {
            id: editorArea
            visible: !root.slashGoto
            // (Teams: the editor viewport 2.5 under the box's top on one
            // line, the text 13.6 in.)
            x: root.post ? 11.3 : 1.63
            y: root.headerH + (root.fmtOn ? (root.post ? 43 : 44) : root.twoRow ? 1 : root.multiline ? 0.67 : 2.5) + root.subjectRowH
            width: root.post ? parent.width - 11.3 : root.multiline ? parent.width - 2.63 : parent.width - 2.63 - sideTools.width
            // What is in the box (quote, clip, files, cards and text) scrolls
            // inside it once the box would pass maxHeight, so the box stays in
            // the window and its header, formatting bar and toolbar stay in
            // view (TASK-0994; the text alone still stops at textMaxH). Clipped
            // while anything is scrolled, so nothing scrolled paints over the
            // header or the toolbar.
            height: Math.min(root.areaContentH, root.areaMaxH)
            // Shortened (the window made smaller), it keeps the caret in
            // view while you write: its place in the text hasn't moved, so
            // nothing else brings it back (Codex on #884).
            onHeightChanged: if (input.activeFocus) Qt.callLater(root.keepCaretInArea)
            clip: root.maxAreaScroll > 0 || root.maxTextScroll > 0
            // The wheel scrolls the text, then the rest of the box.
            WheelHandler {
                enabled: root.maxTextScroll > 0 || root.maxAreaScroll > 0
                onWheel: e => { root.scrollBy(-e.angleDelta.y / 2); e.accepted = true }
            }
            Item {
                id: areaBody
                y: -root.areaScroll
                width: parent.width; height: root.areaContentH
                // Text scrolled out of Teams' viewport is covered (above the
                // text, under the cards and quote).
                Rectangle {
                    visible: root.maxTextScroll > 0
                    z: 1; width: parent.width; height: Math.max(0, root.inputTop)
                    color: box.color
                }
                Rectangle {
                    visible: root.maxTextScroll > 0
                    z: 1; y: root.textBottom; width: parent.width; height: Math.max(0, input.contentHeight - root.textScroll - root.textH + 8)
                    color: box.color
                }
                // Teams' quote box and code card behind the text's quote and
                // code runs (RichText marks them; their margins make room).
                Repeater {
                    model: root.richRegions
                    Item {
                        id: region
                        required property var modelData
                        readonly property rect r0: input.positionToRectangle(modelData.start)
                        readonly property rect r1: input.positionToRectangle(modelData.end)
                        readonly property bool code: modelData.kind === "code"
                        x: input.x; width: input.width
                        y: input.y + r0.y - (code ? 40 : 7)
                        height: r1.y + r1.height + (code ? 8 : 7) - (r0.y - (code ? 40 : 7))
                        Rectangle {
                            anchors.fill: parent
                            radius: region.code ? 8 : 4
                            color: root.th.surface
                            border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                        }
                        // The quote's bar.
                        Rectangle { visible: !region.code; x: 3; y: 3; width: 2.67; height: parent.height - 6; radius: 1.5; color: root.th.pick("#D1D1D1", "#666666", "#000000") }
                        // The code card's header: icon, language (a menu), and
                        // the line under it; line numbers in the gutter.
                        Item {
                            visible: region.code
                            width: parent.width; height: 32
                            // Teams: the icon, language and chevron #424242
                            // (measured 2026-11-10), More options at the end.
                            FluentIcon { x: 10.7; anchors.verticalCenter: parent.verticalCenter; name: "code-block-20"; size: 20; color: root.th.textStrong }
                            Row {
                                x: 36.7; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                                Text {
                                    textFormat: Text.PlainText
                                    text: region.modelData.lang ? root.codeLanguageName(region.modelData.lang) : qsTr("Plain Text")
                                    font.family: root.th.font; font.pixelSize: 12; color: root.th.textStrong
                                }
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: root.th.textStrong }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { langMenu.region = region.modelData; const p = region.mapToItem(Overlay.overlay, 36.7, 32); langMenu.x = p.x; langMenu.y = p.y; langMenu.open() } }
                            }
                            Rectangle { y: 31.3; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#D1D1D1", "#666666", "#000000") }
                            Rectangle {
                                id: hcFill6
                                x: parent.width - 3.7 - 32; y: 0; width: 32; height: 31.3; radius: 4
                                color: codeMoreHover.hovered ? root.th.menuHover : "transparent"
                                FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill6, codeMenu.opened && codeMenu.region === region.modelData ? root.th.brand : root.th.textStrong) }
                                HoverHandler { id: codeMoreHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { codeMenu.region = region.modelData; const p = parent.mapToItem(Overlay.overlay, parent.width - codeMenu.width, parent.height + 4); codeMenu.x = p.x; codeMenu.y = p.y; codeMenu.open() } }
                                Accessible.role: Accessible.ButtonMenu
                                Accessible.name: qsTr("More options")
                            }
                        }
                        Repeater {
                            model: region.code ? region.modelData.lines : 0
                            Text {
                                required property int index
                                x: 12; width: 30; height: 24
                                y: 40 + index * 24
                                horizontalAlignment: Text.AlignRight; verticalAlignment: Text.AlignVCenter
                                textFormat: Text.PlainText
                                text: index + 1
                                font.family: root.th.mono; font.pixelSize: 14; color: root.th.pick("#8A8886", "#ADADAD", "#FFFFFF")
                            }
                        }
                    }
                }
                QuoteCard {
                    id: quoteCard
                    z: 2
                    visible: !!root.quote
                    x: 12.67; y: 14
                    quote: root.quote
                    dismissable: true
                    maxWidth: editorArea.width - 28
                    onDismissed: { root.quoteDismissed(); input.forceActiveFocus() }
                }
                // A recorded clip, as Teams' editor shows it: after an empty
                // line, 14 in and 32 down, Teams' clip card ("Processing..."
                // while it is stored; Remove video clip on hover); the text
                // follows 2 under it.
                Loader {
                    id: clipCardBox
                    z: 2
                    // (Editing: the message's own clip, as Teams' edit box shows
                    // it over the text, measured 2026-11-24; Remove video clip
                    // takes it out of the message.)
                    visible: !!root.videoClip || !!root.editClip
                    active: !!root.videoClip || !!root.editClip
                    x: 14; y: quoteCard.visible ? 14 + quoteCard.height + 4 + 22 : 32
                    sourceComponent: VideoClipCard {
                        videoClip: root.videoClip ? ({ id: "", url: "", duration: root.videoClip.duration / 1000, width: root.videoClip.width || 1280, height: root.videoClip.height || 720, thumb_local: root.videoClip.thumb || "" })
                            : root.editClip
                        localPath: root.videoClip ? root.videoClip.path : ""
                        processing: !!root.videoClip && !!root.videoClip.uploading
                        removable: true
                        uploadFailed: !!root.videoClip && !!root.videoClip.error
                        background: root.th.surface
                        onRemoveRequested: {
                            if (root.videoClip) { root.clipRemoved(); return }
                            if (root.editClip) { root.removedClips = root.removedClips.concat([root.editClip.id]); root.editClip = null }
                        }
                        onRetryUpload: root.clipRetry()
                    }
                }
                Flow {
                    id: fileChips
                    z: 2
                    visible: root.files.length > 0
                    x: 12; y: (quoteCard.visible ? 14 + quoteCard.height + 4 : 10); width: parent.width - 28
                    spacing: 8
                    Repeater {
                        model: root.files
                        // Teams free's chip (teams.live.com, 2026-11-28): 365 x
                        // 48, white, the name over "Anyone with the link can
                        // edit" (12 #616161), the link its upload makes.
                        // A video's chip (2026-11-29): 240 wide, the video
                        // file type icon and the name alone.
                        Rectangle {
                            id: fileChip
                            required property string modelData
                            readonly property bool video: root.personal && /\.(mp4|mov|m4v|wmv|avi|webm|mkv|3gp|3g2|3gpp|asf|m2ts|mts|ts|mp4v)$/i.test(modelData)
                            height: root.personal ? 48 : 40; width: root.personal ? Math.min(video ? 240 : 365, parent.width) : Math.min(300, chipName.implicitWidth + 80)
                            radius: root.personal ? 4 : 8
                            color: root.personal ? root.th.surface : root.th.searchFill
                            border.color: root.th.divider
                            FluentIcon { x: root.personal ? 14 : 10; anchors.verticalCenter: parent.verticalCenter; name: parent.video ? "ft-video-32" : root.personal ? (/\.(png|jpe?g|gif|bmp|webp|heic|jfif|tif)$/i.test(parent.modelData) ? "image-20" : "document-20") : "file-32"; size: 24; color: root.th.textSecondary }
                            Column {
                                x: root.personal ? 52 : 40; anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - x - 36
                                Text {
                                    id: chipName
                                    width: parent.width
                                    textFormat: Text.PlainText
                                    text: root.fileLabels[fileChip.modelData] || fileChip.modelData.split("/").pop()
                                    elide: Text.ElideMiddle
                                    font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold
                                    color: root.th.text
                                }
                                Text {
                                    visible: root.personal && !fileChip.video
                                    width: parent.width
                                    text: qsTr("Anyone with the link can edit")
                                    elide: Text.ElideRight
                                    font.family: root.th.font; font.pixelSize: 12
                                    color: root.th.textSecondary
                                }
                            }
                            ToolButton32 {
                                id: fileChipRemove
                                anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
                                // (A Tab stop of its own, in no toolbar: Enter or Space press it.)
                                activeFocusOnTab: true
                                Keys.onReturnPressed: fileChipRemove.clicked()
                                Keys.onEnterPressed: fileChipRemove.clicked()
                                Keys.onSpacePressed: fileChipRemove.clicked()
                                icon: "dismiss-20"; label: qsTr("Remove %1").arg(parent.modelData.split("/").pop())
                                onClicked: root.fileRemoved(parent.modelData)
                            }
                            // Uploading: Teams' 2 px bar along the bottom.
                            Rectangle {
                                id: upBar
                                readonly property var up: root.fileUploads[parent.modelData] || null
                                visible: !!up && !up.done && !up.error
                                x: 1; anchors.bottom: parent.bottom; anchors.bottomMargin: 1
                                width: parent.width - 2; height: 2
                                color: root.th.pick("#E6E6E6", "#3D3D3D", "#FFFFFF")
                                Rectangle { width: parent.width * Math.max(0, Math.min(1, upBar.up ? upBar.up.progress : 0)); height: 2; color: root.th.brand }
                                Accessible.role: Accessible.ProgressBar
                                Accessible.name: qsTr("Uploading")
                            }
                        }
                    }
                }
                // Teams' link preview in compose (url-preview-card, measured on
                // winpc 2026-11-15): 11.4 in, 11 under the text.
                UrlPreviewCard {
                    id: previewCard
                    z: 2
                    visible: root.previewShown
                    x: 11.4; y: root.textBottom + 11
                    preview: root.shownPreview
                    removable: true
                    // A collapsed app card: Expand preview beside the X.
                    expandable: root.appCardCollapsedShown
                    onExpandRequested: root.setAppCard({ collapsed: false })
                    onRemoveRequested: {
                        if (root.appCardCollapsedShown) { root.setAppCard({ removed: true }); return }
                        const p = Object.assign({}, root.urlPreview); p.enabled = false; root.urlPreview = p
                    }
                }
                // The app's link card in compose (app-based-link-preview-card,
                // measured on winpc 2026-11-16): 16.67 in, 16.4 under the text.
                AppLinkCard {
                    id: appLinkCard
                    z: 2
                    visible: root.appCardShown
                    x: 16.67; y: root.textBottom + 16.4
                    compose: true
                    appCard: root.appCard
                    onCollapseRequested: root.setAppCard({ collapsed: true })
                    onRemoveRequested: root.setAppCard({ removed: true })
                    onSettingsRequested: root.appCardSettingsRequested()
                    onPermissionsRequested: root.appCardPermissionsRequested(root.appCard ? root.appCard.app_id : "")
                    onOpenLink: url => Backends.core.openExternal(url)
                    // Teams' permission card: Show Preview installs the app for
                    // you and asks it again; Sign in opens the app's sign-in
                    // window, and once its page reports success the app is
                    // asked again with the result (value.state). Closing the
                    // window keeps the sign-in card (Teams' CancelledByUser).
                    onShowPreviewRequested: root.showPreview()
                    onSignInRequested: u => {
                        if (u.indexOf("https://") !== 0) { root.showPreview(); return }
                        root.openAppAuth(u, root.appCard.valid_domains || [])
                    }
                }
                // Teams' attachment card for a cloud file (file-well, measured
                // on winpc 2026-11-13): 320 x 237.3 under the text (13 in, 15
                // under its line), radius 6, 0.67 #E0E0E0 and a soft shadow; a
                // #FAFAFA header 56.7 tall with the type icon (32 at 16, 12),
                // the name (14/600 at 60, 10.3) over the default link's
                // description (12 #424242 at 60, 25) and Remove attachment
                // (32 x 30 at 274.7, 13); then the file's picture (179.3 tall,
                // #F5F5F5 behind it).
                // Teams' Loop component in the box (measured 2026-11-20): under
                // the text (16.7 in, 20.5 under its line), as wide as the box
                // less 33.3; the box ends 10 under it.
                LoopCard {
                    id: loopCard
                    z: 2
                    // (A sent one stays loaded, hidden, until its title is read.)
                    readonly property var shown: root.loop || root.loopSending
                    visible: !!root.loop
                    x: 16.7; y: root.textBottom + 20.5
                    width: parent.width - 33.3
                    mode: "compose"
                    live: !!shown
                    loopKey: shown ? shown.key : ""
                    // (A thread's box makes it in its channel's folder.)
                    conversation: String(root.chatId || Backends.chat.currentChatId).split(";messageid=")[0]
                    componentUrl: shown ? shown.url : ""
                    createCode: shown && shown.code ? shown.code : null
                    name: shown && shown.title ? shown.title : shown && shown.code ? qsTr("Loop code block") : qsTr("Loop paragraph")
                    description: shown ? shown.description : ""
                    linking: !!shown && shown.linking
                    onTitleRead: t => root.loopTitleRead(t)
                    // Only one at a time; a new one starts over.
                    Component.onCompleted: {}
                    onCreated: info => {
                        if (!root.loop) return
                        root.setLoop({ driveId: info.driveId || "", itemId: info.itemId || "", linking: true })
                        Backends.appHost.loopHostRequest("composeLink", root.loop.key + ":link", JSON.stringify({ driveId: info.driveId, itemId: info.itemId, url: info.componentUrl }))
                    }
                    onTitleChanged: t => root.setLoop({ title: t })
                    onCodeInserted: how => root.collabCodeInserted(how)
                    onDiscardRequested: { root.discardingEditLoop = false; loopDiscardDialog.open() }
                    onLinkSettingsRequested: root.openLoopLinkSettings()
                }
                // The message's own Loop component in its edit box.
                LoopCard {
                    id: editLoopCard
                    z: 2
                    visible: !!root.editLoop && !root.loop
                    x: 16.7; y: root.textBottom + 20.5
                    width: parent.width - 33.3
                    mode: "edit"
                    live: visible
                    conversation: String(root.chatId || Backends.chat.currentChatId)
                    componentUrl: root.editLoop ? root.editLoop.url : ""
                    name: root.editLoop ? root.editLoop.name || "" : ""
                    description: root.editLoop ? root.editLoop.description || "" : ""
                    onDiscardRequested: { root.discardingEditLoop = true; loopDiscardDialog.open() }
                }
                Flow {
                    id: cloudCards
                    z: 2
                    visible: root.cloudFiles.length > 0
                    x: 13; y: root.textBottom + 15
                    width: parent.width - 30
                    spacing: 8
                    Repeater {
                        model: root.cloudFiles
                        Rectangle {
                            id: cc
                            required property var modelData
                            // Teams free's is its file chip (no preview).
                            width: root.personal ? Math.min(365, cloudCards.width) : 320; height: root.personal ? 48 : 237.3; radius: root.personal ? 4 : 6
                            color: root.th.surface
                            border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF"); border.width: 0.67
                            FluentSurface { z: -1; anchors.fill: parent; depth: 2; radius: 6 }
                            Rectangle {
                                x: 0.67; y: 0.67; width: parent.width - 1.33; height: root.personal ? 46.7 : 56.7
                                topLeftRadius: root.personal ? 4 : 6; topRightRadius: root.personal ? 4 : 6
                                bottomLeftRadius: root.personal ? 4 : 0; bottomRightRadius: root.personal ? 4 : 0
                                color: root.personal ? root.th.surface : root.th.pick("#FAFAFA", "#292929", "#000000")
                                FluentIcon { visible: !root.personal; x: 16; y: 12; size: 32; name: root.cloudTypeIcon(cc.modelData.kind) }
                                FluentIcon { visible: root.personal; x: 14; anchors.verticalCenter: parent.verticalCenter; size: 24; name: /^(png|jpe?g|gif|bmp|webp|heic)$/i.test(cc.modelData.kind || "") ? "image-20" : "document-20"; color: root.th.textSecondary }
                                Text {
                                    x: root.personal ? 52 : 60; y: root.personal ? 5 : 10.3; width: root.personal ? parent.width - 52 - 44 : 206.4 - 4 - 60 + 12
                                    elide: Text.ElideMiddle
                                    textFormat: Text.PlainText
                                    text: cc.modelData.name
                                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text
                                }
                                // The link's description: a button that opens
                                // Link settings (Teams' file-permission-trigger;
                                // #4F52B2 and underlined on hover).
                                Text {
                                    id: ccLink
                                    x: root.personal ? 52 : 60; y: root.personal ? 21 : 25; width: Math.min(implicitWidth, root.personal ? parent.width - 52 - 44 : 206.4)
                                    elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: cc.modelData.linking ? qsTr("Updating link settings...") : cc.modelData.file ? cc.modelData.file.link_description : ""
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    font.family: root.th.font; font.pixelSize: 12; font.underline: ccLinkHover.hovered
                                    color: ccLinkHover.hovered ? root.th.pick("#4F52B2", "#7F85F5", "#FFFF00") : root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                                    HoverHandler { id: ccLinkHover; enabled: !root.personal && !!cc.modelData.file && !cc.modelData.linking; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { enabled: !root.personal && !!cc.modelData.file && !cc.modelData.linking; onTapped: root.cloudLinkRequested(cc.modelData.key) }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: text
                                }
                                Rectangle {
                                    id: hcFill7
                                    x: root.personal ? parent.width - 40 : 274.7 - 0.67; y: root.personal ? 8.3 : 13 - 0.67; width: 32; height: 30; radius: 4
                                    color: ccRemove.hovered ? root.th.menuHover : "transparent"
                                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill7, root.th.pick("#424242", "#D6D6D6", "#FFFFFF")) }
                                    HoverHandler { id: ccRemove; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: root.cloudRemoved(cc.modelData.key) }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Remove attachment")
                                }
                            }
                            Rectangle {
                                visible: !root.personal
                                x: 0.67; y: 57.4; width: parent.width - 1.33; height: 179.3
                                bottomLeftRadius: 6; bottomRightRadius: 6
                                color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
                                clip: true
                                Image {
                                    anchors.fill: parent
                                    fillMode: Image.PreserveAspectCrop; verticalAlignment: Image.AlignTop
                                    source: cc.modelData.thumbnail || ""
                                    asynchronous: true
                                }
                                BusyIndicator { anchors.centerIn: parent; running: !!cc.modelData.loading; visible: running }
                            }
                            Accessible.role: Accessible.Grouping
                            Accessible.name: modelData.name
                        }
                    }
                }
                TextEdit {
                    id: input
                    x: 12
                    y: root.inputTop - root.textScroll
                    // A Tab stop, as Teams' message is (Shift+Tab from its
                    // toolbar comes back to it).
                    activeFocusOnTab: true
                    onCursorRectangleChanged: root.keepCursorInView()
                    width: parent.width - 12 - 16
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.RichText
                    selectByMouse: true
                    persistentSelection: true
                    readOnly: !!root.blockedText
                    font.family: root.th.font; font.pixelSize: root.th.base
                    color: root.th.text
                    selectionColor: root.th.selectionFill
                    selectedTextColor: root.th.text
                    Text {
                        // (A clip in the box is content: Teams hides it then.)
                        visible: input.length === 0 && !input.preeditText && !root.videoClip
                        textFormat: Text.PlainText
                        text: root.blockedText || root.placeholder
                        font: input.font; color: root.th.textSecondary
                    }
                    onTextChanged: {
                        const grew = length - root.lastLength
                        root.lastLength = length
                        if (length > 0) root.typed(); else root.grown = false
                        if (root.pastedPictures === "failed") root.pastedPictures = ""
                        let formatted = false
                        if (!root.applyingCaret && !root.untyped) {
                            root.applyCaretFormat()
                            if (grew === 1) formatted = root.autoformatTyped()
                        }
                        // (A change that isn't typing opens no suggestions, nor
                        // does a mark that formatted: what it formatted stays.)
                        if (formatted) root.closeEmoji()
                        else if (!root.untyped) root.checkEmoji(grew === 1)
                        if (!root.untyped) root.checkSlash()
                        root.checkMention(); root.refreshRichState(); root.checkSpelling(); linkWatch.restart()
                    }
                    onCursorPositionChanged: {
                        // Moving away drops a format waiting for the next text.
                        if (root.caretFmt && !root.applyingCaret && cursorPosition !== root.caretFmt.pos && length === root.caretFmt.len) root.caretFmt = null
                        if (!root.untyped) { root.checkEmoji(false); root.checkSlash() }
                        root.checkMention(); root.refreshRichState()
                    }
                    // The formatting bar's commands act on this text's document.
                    RichText { id: rich }
                    // Teams' spelling squiggles: a wavy #EB0000 underline under each
                    // misspelt word (#FDE5E5 behind it while its card is open).
                    Repeater {
                        model: root.critiques
                        Item {
                            id: sq
                            required property var modelData
                            readonly property rect a: { input.text; input.width; return input.positionToRectangle(modelData.start) }
                            readonly property rect b: { input.text; input.width; return input.positionToRectangle(modelData.start + modelData.length) }
                            readonly property bool open: root.openCritique !== null && root.openCritique.id === modelData.id
                            // Behind the text (a negative z draws under the editor's own
                            // text). A word broken over two lines underlines to the
                            // line's end.
                            z: -1
                            x: a.x; y: a.y
                            width: Math.max(1, (b.y === a.y ? b.x : input.width) - a.x); height: a.height
                            Rectangle { anchors.fill: parent; visible: sq.open; color: root.th.pick("#FDE5E5", "#3E1F25", "#000000") }
                            // Chromium's wavy underline as Teams shows it (measured): a
                            // 7.3 px period, 2.7 px high, in the line's last 4 px.
                            Canvas {
                                y: parent.height - 4; width: parent.width; height: 4
                                onWidthChanged: requestPaint()
                                onPaint: {
                                    const ctx = getContext("2d")
                                    ctx.reset()
                                    ctx.strokeStyle = "#EB0000"
                                    ctx.lineWidth = 1
                                    ctx.beginPath()
                                    for (let x = 0; x <= width; x += 0.5) {
                                        const y = 2 + 1.35 * Math.sin(2 * Math.PI * x / 7.3)
                                        if (x === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
                                    }
                                    ctx.stroke()
                                }
                            }
                        }
                    }
                    // Clicking a squiggled word opens its card (the click still
                    // places the cursor).
                    TapHandler {
                        acceptedButtons: Qt.LeftButton
                        onTapped: ev => {
                            const pos = input.positionAt(ev.position.x, ev.position.y)
                            const c = root.critiques.find(c => pos >= c.start && pos <= c.start + c.length)
                            if (c && input.selectedText.length === 0) root.openEditorCard(c)
                        }
                    }
                    // A paste with HTML on the clipboard is sanitized and
                    // inserted by src/netguard.cpp, which asks this first, as
                    // Ctrl+V below does for other pastes: a picture goes in as
                    // a picture (true: taken), else what's pasted gets its
                    // links.
                    function ostBeforePaste() {
                        if (root.blockedText) return true
                        if (!root.textOnly && root.picturesAllowed && !root.editing && root.pastePicture()) return true
                        root.pasteFrom = input.selectionStart; Qt.callLater(root.autoLinkPaste)
                        return false
                    }
                    // (Later, not inside the layout that changed it: at a narrow
                    // width the line count follows the editor's width, which
                    // follows `grown` through multiline, a binding loop. Its
                    // lines counted again then: emptied in between, a draft
                    // replaced on a quick switch of chats, it stays small.)
                    onLineCountChanged: if (lineCount > 1) Qt.callLater(() => { if (input.lineCount > 1) root.grown = true })
                    // (Read again on focus, the local setting having no
                    // notifier; the binding stays, so the roamed setting still
                    // updates it when it lands.)
                    onActiveFocusChanged: if (activeFocus) root.enterKeyTick++
                    Keys.onPressed: event => {
                        // A box that takes no messages takes no keys either
                        // (moving and selecting aside: readOnly allows those).
                        if (root.blockedText && (event.modifiers & (Qt.ControlModifier | Qt.AltModifier) || event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                            && !((event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.ShiftModifier)) === Qt.ControlModifier && (event.key === Qt.Key_C || event.key === Qt.Key_A))) { event.accepted = true; return }
                        if (event.matches(StandardKey.Undo) || event.matches(StandardKey.Redo)) { root.undoRedo(event.matches(StandardKey.Redo)); event.accepted = true; return }
                        if (event.key === Qt.Key_Space && !(event.modifiers & Qt.ControlModifier)) { root.autoLinkBeforeCursor(); return }
                        if (event.key === Qt.Key_Backspace && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier)) && root.backspaceMention()) { event.accepted = true; return }
                        if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_V) {
                            // A picture (and no text) on the clipboard goes in
                            // as a picture, as Teams' box takes it.
                            if (!root.textOnly && root.picturesAllowed && !root.editing && root.pastePicture()) { event.accepted = true; return }
                            root.pasteFrom = input.selectionStart; Qt.callLater(root.autoLinkPaste); return
                        }
                        if (!(event.modifiers & Qt.ControlModifier)) return
                        // (The editor moves the caret; TASK-0994.)
                        if (event.key === Qt.Key_Home || event.key === Qt.Key_End) { const end = event.key === Qt.Key_End; Qt.callLater(() => root.scrollAreaToEnd(end)); return }
                        const shift = event.modifiers & Qt.ShiftModifier
                        const alt = event.modifiers & Qt.AltModifier
                        // Teams: Ctrl+Shift+X the bar, Ctrl+Shift+C inline code,
                        // Ctrl+Shift+B code block, Ctrl+Alt+X strikethrough,
                        // Ctrl+Shift+I Important.
                        if (shift && event.key === Qt.Key_X) root.formatting = !root.formatting
                        else if (shift && !alt && event.key === Qt.Key_C) root.inlineFormat("code")
                        else if (shift && !alt && event.key === Qt.Key_B) root.format("codeblock", "")
                        // Teams: Ctrl+K Insert link, Ctrl+Alt+4 Quote, Ctrl+Alt+
                        // 1/2/3 Heading 1-3 (again: Paragraph), Ctrl+Alt+P
                        // Paragraph (Teams web 2026-12-09).
                        else if (!shift && !alt && event.key === Qt.Key_K) root.showLinkShortcut()
                        else if (alt && !shift && event.key === Qt.Key_4) root.quoteShortcut()
                        else if (alt && !shift && (event.key === Qt.Key_1 || event.key === Qt.Key_2 || event.key === Qt.Key_3))
                            root.format("heading", String(root.richState.heading === event.key - Qt.Key_0 ? 0 : event.key - Qt.Key_0))
                        else if (alt && !shift && event.key === Qt.Key_P) root.format("heading", "0")
                        // Teams' Slack-style shortcuts (Settings ▸ General ▸
                        // Keyboard shortcuts): Ctrl+E Insert link, Ctrl+Alt+
                        // Shift+C code block, Ctrl+Shift+9 quote.
                        else if (root.mainWindow.slackShortcuts && alt && shift && event.key === Qt.Key_C) root.format("codeblock", "")
                        else if (root.mainWindow.slackShortcuts && shift && (event.key === Qt.Key_9 || event.key === Qt.Key_ParenLeft)) root.quoteShortcut()
                        else if (root.mainWindow.slackShortcuts && !shift && !alt && event.key === Qt.Key_E) root.showLinkShortcut()
                        else if (shift && event.key === Qt.Key_I && root.deliveryOptions) root.importance = root.importance === "high" ? "" : "high"
                        else if (alt && event.key === Qt.Key_X) root.inlineFormat("strike")
                        else if (!shift && !alt && event.key === Qt.Key_B) root.wrapSelection("b")
                        else if (!shift && !alt && event.key === Qt.Key_I) root.wrapSelection("i")
                        else if (!shift && !alt && event.key === Qt.Key_U) root.wrapSelection("u")
                        else return
                        event.accepted = true
                    }
                    Keys.onReturnPressed: event => {
                        if (emojiSuggest.opened) { emojiSuggest.pick(); return }
                        if (slashSuggest.opened) { slashSuggest.pick(); return }
                        if (mentionPicker.opened) { mentionPicker.pick(); return }
                        // Teams: Enter on an empty quote line leaves the quote.
                        if (root.richState.quote && root.richState.empty && !(event.modifiers & Qt.ControlModifier)) { root.format("quote", ""); return }
                        root.autoLinkBeforeCursor()
                        root.enterPressed(event)
                    }
                    Keys.onEnterPressed: event => { if (emojiSuggest.opened) { emojiSuggest.pick(); return } if (slashSuggest.opened) { slashSuggest.pick(); return } if (mentionPicker.opened) { mentionPicker.pick(); return } root.enterPressed(event) }
                    // In a table Tab goes to the next cell (from the last one it
                    // adds a row, as Teams' editor does) and Shift+Tab back.
                    // Elsewhere they leave the message, as Teams' do (Tab to the
                    // toolbar; TASK-0857), and no tab character goes in.
                    Keys.onTabPressed: event => {
                        // (Shift+Tab that comes as Tab with Shift, not Backtab.)
                        if (event.modifiers & Qt.ShiftModifier) { root.backtabInEditor(); return }
                        if (emojiSuggest.opened) { emojiSuggest.pick(); return }
                        if (slashSuggest.opened) { slashSuggest.pick(); return }
                        if (mentionPicker.opened) { mentionPicker.pick(); return }
                        if (root.richState.table) {
                            if (root.richState.nextCell < 0) { rich.apply(input.cursorPosition, input.cursorPosition, "table-row-below", ""); root.refreshRichState() }
                            if (root.richState.nextCell >= 0) input.cursorPosition = root.richState.nextCell
                            return
                        }
                        root.leaveEditor(true)
                    }
                    Keys.onBacktabPressed: root.backtabInEditor()
                    Keys.onUpPressed: event => { if (emojiSuggest.opened) emojiSuggest.move(-1); else if (slashSuggest.opened) slashSuggest.move(-1); else if (mentionPicker.opened) mentionPicker.move(-1); else event.accepted = false }
                    Keys.onDownPressed: event => { if (emojiSuggest.opened) emojiSuggest.move(1); else if (slashSuggest.opened) slashSuggest.move(1); else if (mentionPicker.opened) mentionPicker.move(1); else event.accepted = false }
                    Keys.onEscapePressed: event => { if (emojiSuggest.opened) root.closeEmoji(); else if (slashSuggest.opened) root.closeSlash(); else if (mentionPicker.opened) mentionPicker.close(); else event.accepted = false }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: root.placeholder
                }
            }
            TapHandler { onTapped: input.forceActiveFocus() }
        }

        // The toolbar buttons (side in single-line, bottom in multiline), as
        // Teams' (desktop 26334.1703, measured on testpc1 2026-12-17;
        // TASK-0857): the tools one Tab stop, Left / Right along them and
        // stopping at their ends; Send (or Cancel and Done) Tab stops of
        // their own.
        RovingRow {
            id: sideTools
            visible: !root.multiline
            // (Teams desktop 26334: 7 down and 7 in from the box's end, Send 9
            // after the last tool; TASK-0708.)
            x: parent.width - width - 7; y: root.headerH + 7
            items: [sideToolItems]
            Repeater { id: sideToolItems; model: root.toolModel; delegate: toolDelegate }
            Item {
                width: 9; height: 32
                Rectangle { x: 4; y: 4; width: 1; height: 24; color: root.th.stroke }
            }
            Repeater { model: root.endModel; delegate: toolDelegate }
        }
        // The post composer's tools (from 8.7) and Post.
        Item {
            visible: root.post
            x: 0; y: parent.height - 17.4 - 31.3 - 0.35; width: parent.width; height: 32
            RovingRow {
                x: 8.7
                items: [postToolItems]
                Repeater { id: postToolItems; model: root.postTools; delegate: toolDelegate }
            }
            Rectangle {
                id: hcFill8
                x: parent.width - 16.7 - width; y: 0
                width: 96; height: 31.3; radius: 4
                color: postHover.hovered ? root.th.brandHover : root.th.brandFill
                Text { anchors.centerIn: parent; text: qsTr("Post"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill8, "white") }
                HoverHandler { id: postHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.trySubmit() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Post")
            }
        }
        Item {
            id: bottomBar
            visible: root.multiline && !root.post
            x: 0; y: parent.height - height; width: parent.width; height: root.twoRow ? 45 : 44.7
            RovingRow {
                // (Teams' pane toolbar ends 7 from the right.)
                x: parent.width - width - (root.twoRow ? 7 : 6.7); y: 6
                items: [bottomToolItems]
                Repeater { id: bottomToolItems; model: root.toolModel; delegate: toolDelegate }
                Item {
                    // (Teams' pane toolbar: 9 between Actions and apps and Send.)
                    width: root.twoRow ? 9 : 8.7; height: 32
                    Rectangle { x: 4; y: 4; width: 1; height: 24; color: root.th.stroke }
                }
                Repeater { model: root.endModel; delegate: toolDelegate }
            }
        }

        // Focused: Fluent's 2 px brand line along the bottom (the two-row
        // compose: Teams' inset 0 -4px 0 -2px, 3 above the bottom, in
        // CompoundBrandStroke; none in High contrast).
        Rectangle {
            visible: input.activeFocus && !root.post && !(root.twoRow && root.th.highContrast)
            x: 0; y: parent.height - (root.twoRow ? 3 : 2); width: parent.width; height: 2
            color: root.twoRow ? root.th.pick("#4F52B2", "#7579EB", "#FFFFFF") : root.th.brand
        }
    }

    // The hint under the box (the post composer's too, measured).
    Row {
        visible: !root.empty
        anchors.right: parent.right; anchors.rightMargin: root.post ? 0 : 17
        y: root.bannerShownH + root.boxHeight + 2
        spacing: 4
        Text {
            text: root.fmtOn || root.enterKey === "newline" ? qsTr("Enter") : qsTr("Shift+Enter")
            font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.brandForeground1
            lineHeight: 16; lineHeightMode: Text.FixedHeight
            HoverHandler { id: hintHover; cursorShape: Qt.PointingHandCursor }
            font.underline: hintHover.hovered
            TapHandler { onTapped: root.settingsRequested() }
            Accessible.role: Accessible.Link
            Accessible.name: root.fmtOn || root.enterKey === "newline" ? qsTr("Select Enter to open settings") : qsTr("Select Shift+Enter to open settings")
        }
        Text {
            text: qsTr("starts a new line.")
            font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text
            lineHeight: 16; lineHeightMode: Text.FixedHeight
        }
    }

    // Toolbar items, in Teams' order (§15). Loop components and Actions and
    // apps are not built yet.
    /// Only Format and Send (Teams' lobby chat compose).
    property bool textOnly: false
    // A personal account's box (Teams free, teams.live.com and testpc2,
    // 2026-11-28): Emoji, Attach files, Attach media (Alt+Shift+O), Loop
    // components and Actions and apps, whose menu holds only Show
    // Formatting options and Set delivery options; no Write with Copilot
    // (a paid feature) and no apps.
    readonly property bool personal: Backends.core.personalAccount
    readonly property var toolModel: [
        // (Teams' label carries its key, as Attach files does: MC §15.)
        { id: "expand-compose", icon: "format-20", label: (root.formatting ? qsTr("Hide Formatting options") : qsTr("Show Formatting options")) + " (Ctrl+Shift+X)", pressed: root.formatting, hidden: root.personal && !root.textOnly },
        { id: "UnifiedFunPicker", icon: "emoji-20", label: qsTr("Emoji, GIFs and Stickers"), hidden: root.textOnly, pressed: root.funOpen },
        // (Off with no network: Teams' attach menu, 916609.)
        { id: "FilePicker", icon: "attach-20", label: root.personal ? qsTr("Attach files") : qsTr("Attach files") + " (Alt+Shift+O)", hidden: root.textOnly || !root.filesAllowed, disabled: root.app.networkOffline },
        { id: "AttachMedia", icon: "image-20", label: qsTr("Attach media") + " (Alt+Shift+O)", hidden: !root.personal || root.textOnly || root.editing || !root.picturesAllowed },
        // (Also while editing a sent message: Teams' edit box keeps Write
        // with Copilot, its popover over the edit box, measured 2026-11-23.)
        { id: "open-compose-copilot", icon: "pen-sparkle-20", label: qsTr("Write with Copilot") + " (Alt+A)", hidden: root.textOnly || !root.copilotAllowed || root.personal, pressed: copilotPopover.opened },
        // (Off while the message is scheduled: Teams greys it, winpc
        // 2026-12-01, TASK-0420.)
        { id: "popup-semo", icon: "loop-page-20", label: qsTr("Loop components"), hidden: root.editing || root.textOnly || !root.loopAllowed, pressed: !!root.loop, disabled: root.scheduleAt > 0 && !root.loop },
        { id: "message-extension-flyout-command", icon: "add-20", label: qsTr("Actions and apps"), hidden: root.textOnly }
    ].filter(t => !t.hidden)
    /// This box can send a Loop component (the main compose box).
    property bool loopHost: true
    // Teams' Loop components (measured on winpc 2026-11-20): the toolbar's
    // 5th button puts Loop's paragraph in the box at once (Loop's own
    // insert row offers Table, Bulleted list, Checklist, Task list and
    // more); Teams makes it in your OneDrive's chat files (a channel's
    // folder in a channel) and gives it the organization edit link. Where
    // messaging's fluid settings allow compose (composeEnabledComponents;
    // composeInChannelEnabled in channels), not in a new chat or an edit.
    readonly property bool loopAllowed: {
        if (root.newConversation || !root.loopHost) return false
        // (Read again once the chat list has come: Teams' settings are in
        // by then.)
        if (!Backends.chat.chatsJson) return false
        // (A channel's from the channels settings, as Teams' `W`: a
        // ChannelMessage reads Channels' fluid, TASK-0420.)
        const channel = String(root.chatId || Backends.chat.currentChatId).indexOf("@thread.tacv2") >= 0
        let f = {}
        try { f = JSON.parse(Backends.core.ecsSetting(channel ? "channels" : "messaging", "fluid") || "{}") } catch (e) {}
        if ((f.composeEnabledComponents || []).indexOf("paragraph") < 0) return false
        return !channel || f.composeInChannelEnabled === true
    }
    /// The compose Loop component: {key, url (its link once made), driveId,
    /// itemId, description, title, linking}.
    property var loop: null
    function setLoop(changes) { root.loop = root.loop ? Object.assign({}, root.loop, changes) : null }
    // A code block made a Loop code block: its code leaves the box and goes
    // into a new Loop component (Teams' Make this collaborative).
    // The code block made collaborative, kept in the box until Loop has
    // the code (Teams removes it then: removeCodeBlockFromComposeCallback;
    // when it can't, the block stays).
    property var collabCode: null
    onLoopChanged: if (!loop) collabCode = null
    function makeCollaborative(region) {
        if (root.loop || !root.loopAllowed) return
        const raw = input.getText(region.start, region.end)
        const text = raw.replace(/\u2029|\u2028/g, "\n")
        insertLoop()
        if (!root.loop) return
        collabCode = { start: region.start, end: region.end, raw: raw }
        setLoop({ code: { text: text, lang: region.lang || "plaintext" } })
    }
    function collabCodeInserted(how) {
        const c = collabCode
        collabCode = null
        if (!c) return
        if (how !== "appendContent") { console.warn("COMPOSE Make this collaborative: Unable to insert code block into Loop", how); return }
        // (Only if the block is still where it was, as it was.)
        if (input.getText(c.start, c.end) !== c.raw) return
        input.remove(c.start, c.end)
        rich.apply(c.start, c.start, "uncode", "")
        refreshRichState()
    }
    function insertLoop() {
        // (Not on a scheduled message: Teams greys Loop then.)
        if (root.loop || !root.loopAllowed || root.scheduleAt > 0) return
        // The card's id: a random UUID, as Teams' cardClientId.
        const hex = n => Array.from({ length: n }, () => Math.floor(Math.random() * 16).toString(16)).join("")
        const cardId = hex(8) + "-" + hex(4) + "-4" + hex(3) + "-" + "89ab"[Math.floor(Math.random() * 4)] + hex(3) + "-" + hex(12)
        root.loop = { key: "loop" + Date.now().toString(36), cardId: cardId, url: "", driveId: "", itemId: "", description: "", title: "", linking: false }
    }
    /// What the message carries ("" without a made component).
    function loopForSend() {
        if (!root.loop || !root.loop.url) return ""
        return JSON.stringify({ component_url: root.loop.url, card_client_id: root.loop.cardId })
    }
    /// The chat's title, which names a sent component without one.
    property string chatTitle: ""
    /// A sent component whose title is being read (its card kept loaded).
    property var loopSending: null
    /// After the message went: Teams reads the component's title
    /// (ComponentWithTitle) and names the file after it, or after the chat
    /// ("{chat} Loop paragraph") when it has none.
    function loopSent() {
        const l = root.loop
        if (root.loopSending) root.loopTitleRead("")
        if (!l || !l.itemId) { root.loop = null; return }
        // (Kept before the box lets go of it, so its page stays loaded.)
        root.loopSending = Object.assign({}, l, { chatTitle: root.chatTitle })
        root.loop = null
        loopTitleWait.restart()
        loopCard.requestTitle()
    }
    function loopTitleRead(title) {
        const l = root.loopSending
        if (!l) return
        loopTitleWait.stop()
        root.loopSending = null
        console.info("LOOPCOMPOSE title", JSON.stringify(title))
        root.appHost.loopHostRequest("composeRename", "compose-rename", JSON.stringify({ driveId: l.driveId, itemId: l.itemId, title: title, chatTitle: l.chatTitle, kindName: l.code ? qsTr("Loop code block") : qsTr("Loop paragraph") }))
    }
    Timer { id: loopTitleWait; interval: 5000; onTriggered: root.loopTitleRead("") }
    function discardLoop() {
        const l = root.loop
        root.loop = null
        if (l && l.itemId) Backends.appHost.loopHostRequest("composeDiscard", "compose-discard", JSON.stringify({ driveId: l.driveId, itemId: l.itemId }))
    }
    // The header's link description opens Link settings, as Teams'
    // (fluid compose's file permission button, the attachment card's
    // dialog); the choice becomes the component's link (Teams deletes the
    // old one).
    function openLoopLinkSettings() {
        if (!root.loop || !root.loop.itemId || root.loop.linking) return
        Backends.appHost.loopHostRequest("composeFileRef", root.loop.key + ":ref", JSON.stringify({ driveId: root.loop.driveId, itemId: root.loop.itemId }))
    }
    function applyLoopLink(scope, edit, expiration, password, line) {
        const l = root.loop
        if (!l || !l.itemId) return
        root.setLoop({ linking: true, wantLine: line, linkScope: scope, linkEdit: edit })
        Backends.appHost.loopHostRequest("composeRelink", l.key + ":relink", JSON.stringify({ driveId: l.driveId, itemId: l.itemId, url: l.url, shareId: l.shareId || "",
            scope: scope, edit: edit, expiration: expiration || "", password: password || "", chatId: String(root.chatId || Backends.chat.currentChatId) }))
    }
    Connections {
        target: Backends.appHost
        function onLoopHostReply(id, json) {
            if (!root.loop || id.indexOf(root.loop.key + ":") !== 0) return
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            const what = id.slice(root.loop.key.length + 1)
            if (what === "link") {
                if (r.componentUrl) root.setLoop({ url: r.componentUrl, description: r.description || "", shareId: r.shareId || "", linking: false })
                else root.setLoop({ linking: false, error: r.error || "error" })
            } else if (what === "ref") {
                if (r.site) root.loopLinkRequested({ site: r.site, list: r.list, item: r.item }, r.name || "", root.loop.linkScope !== undefined ? root.loop.linkScope : 1,
                                                    root.loop.linkEdit !== undefined ? root.loop.linkEdit : true)
            } else if (what === "relink") {
                if (r.componentUrl) root.setLoop({ url: r.componentUrl, shareId: r.shareId || "", description: root.loop.wantLine || root.loop.description, linking: false })
                else { console.warn("LOOPCOMPOSE relink failed", r.error || ""); root.setLoop({ linking: false }) }
            }
        }
    }
    function loopCardForTest() { return loopCard.visible ? loopCard : null }
    function openPlusForTest() { plusFlyout.anchorItem = root.attachButton(); plusFlyout.open() }
    function toolForTest(id) {
        const find = it => {
            for (var c of it.children) {
                if (c.visible && c.modelData && c.modelData.id === id) return c
                var f = find(c)
                if (f) return f
            }
            return null
        }
        return find(root)
    }
    function plusFlyoutForTest() { return plusFlyout }
    function deliveryPopupForTest() { return deliveryPopup }
    function loopDiscardDialogForTest() { return loopDiscardDialog }
    // Teams' "Discard draft message" (measured): 600 wide, the title 20/28
    // 600, "The Loop component will be deleted." 14/20, Close and Discard
    // (brand), 96 x 31.3.
    ConfirmDialog {
        id: loopDiscardDialog
        dialogWidth: 600
        title: qsTr("Discard draft message")
        body: qsTr("The Loop component will be deleted.")
        confirmText: qsTr("Discard")
        cancelText: qsTr("Close")
        onConfirmed: root.discardingEditLoop ? root.discardEditLoop() : root.discardLoop()
    }
    // Change permissions ("Who can reply") and Post in other channels ("Post
    // in"): Teams' radio menus (measured 2026-11-24: 161.2 / 144.8 wide
    // rows, a 12/600 heading row, 16 px checks 6 in), 20 left of "+" with
    // their bottom on its top.
    function openPostMenu(menu, anchor) {
        const a = anchor || root.attachButton()
        menu.parent = a
        menu.x = -20
        menu.y = -menu.implicitHeight
        menu.open()
    }
    MenuPopup {
        id: permissionMenu
        radioColumn: true; radioLabelX: 28; rowSpacing: 0
        items: [{ heading: qsTr("Who can reply") },
                { label: qsTr("Everyone"), checked: root.replyPermission !== "AuthorAndOwners" },
                { label: qsTr("You and moderators"), checked: root.replyPermission === "AuthorAndOwners" }]
        onPicked: i => { root.replyPermission = i === 2 ? "AuthorAndOwners" : (root.replyPermissionAtStart ? "Everyone" : ""); input.forceActiveFocus() }
    }
    MenuPopup {
        id: postInMenu
        radioColumn: true; radioLabelX: 28; rowSpacing: 0
        items: [{ heading: qsTr("Post in") },
                { label: qsTr("This channel"), checked: !root.crossPost },
                { label: qsTr("Multiple channels"), checked: root.crossPost }]
        onPicked: i => {
            root.crossPost = i === 2
            if (!root.crossPost) root.crossChannels = []
            input.forceActiveFocus()
        }
    }
    function openChooseChannels() {
        chooseChannels.source = root.postChannelId
        chooseChannels.selected = root.crossChannels.slice()
        chooseChannels.open()
    }
    CrossPostDialog {
        id: chooseChannels
        onUpdated: channels => root.crossChannels = channels
    }
    function crossPostDialogForTest() { return chooseChannels }
    function permissionMenuForTest() { return permissionMenu }
    function postInMenuForTest() { return postInMenu }
    property bool discardingEditLoop: false
    // The edit's Loop component: its file's name and its link's words.
    Connections {
        target: Backends.appHost
        enabled: !!root.editLoop
        function onLoopHostReply(id, json) {
            if (id !== "editloop:" + root.editorDoc || !root.editLoop) return
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            const l = r.link || {}
            const words = l.description ? l.description
                : l.scope === "organization" ? (l.edit ? qsTr("People in your organization with the link can edit") : qsTr("People in your organization with the link can view"))
                : l.scope === "anonymous" || l.scope === "anyone" ? (l.edit ? qsTr("Anyone with the link can edit") : qsTr("Anyone with the link can view"))
                : l.scope === "users" ? (l.edit ? qsTr("People you choose can edit") : qsTr("People you choose can view")) : ""
            root.editLoop = Object.assign({}, root.editLoop, { name: r.name || "", description: words })
        }
    }
    /// The message's own Loop component discarded in its edit box: gone
    /// from the edit, its file deleted at once (as Teams).
    function discardEditLoop() {
        const l = root.editLoop
        root.discardingEditLoop = false
        if (!l) return
        root.removedLoops = root.removedLoops.concat([l.url])
        root.editLoop = null
        Backends.appHost.loopHostRequest("composeDiscardUrl", "compose-discard-url", JSON.stringify({ url: l.url }))
    }
    // Write with Copilot (Teams' compose Copilot): for a Microsoft 365
    // Copilot licence where Teams' settings turn it on, between Attach
    // files and Loop components, in chats, channel posts and replies.
    readonly property var copilotState: { const j = root.chats.composeCopilotJson; return j ? JSON.parse(j) : ({}) }
    readonly property bool copilotAllowed: !!copilotState.allowed
    function openCopilot(anchor) {
        if (!root.copilotAllowed) return
        if (copilotPopover.opened) { copilotPopover.close(); return }
        copilotPopover.toolbar = anchor || null
        copilotPopover.openFor()
    }
    function copilotForTest() { return copilotPopover }
    CopilotPopover {
        id: copilotPopover
        compose: root
        box: box
        postMode: root.post
        proofread: root.copilotState.proofread !== false
        threadId: root.chatId
        contextType: String(root.chatId || Backends.chat.currentChatId).indexOf("@thread.tacv2") >= 0 ? "Channel" : "Chat"
        onReplaced: html => { root.setHtml(html); root.focusEditor() }
    }
    Shortcut {
        sequence: "Alt+A"
        // In a call Alt+A is mute (Main), as in Teams.
        enabled: root.copilotAllowed && !root.blockedText && input.activeFocus && root.calls.callState !== "connected"
        onActivated: root.openCopilot(null)
    }
    // (Each a Tab stop of its own, `stop`: Teams' Send is a toolbar of one.)
    readonly property var endModel: root.editing
        ? [{ id: "discard-draft", icon: "dismiss-20", label: qsTr("Cancel"), stop: true }, { id: "send", icon: "checkmark-20", label: qsTr("Done"), stop: true }]
        : [{ id: "send", icon: "send-20", label: qsTr("Send") + " (Ctrl+Enter)", ready: !root.empty, stop: true }]
    Component {
        id: toolDelegate
        ToolButton32 {
            id: tbd
            required property var modelData
            icon: modelData.id === "send" && !root.editing && modelData.ready ? "send-20-filled" : modelData.icon
            label: modelData.label
            activeFocusOnTab: !!modelData.stop
            pressedState: !!modelData.pressed
            accent: modelData.id === "send" && !root.editing && !!modelData.ready
            disabled: !!modelData.disabled || !!root.blockedText
            onClicked: root.toolClicked(modelData.id, tbd)
            // Right-clicking Send schedules the message (Teams web
            // 2026-12-09: the Schedule send popover, its end on Send's,
            // its bottom on Send's top).
            onRightClicked: if (modelData.id === "send" && root.scheduleAllowed && !root.editing) schedulePopup.openFor(tbd, false, true)
        }
    }
    function toolClicked(id, item) {
        if (id === "expand-compose") { formatting = !formatting; input.forceActiveFocus() }
        else if (id === "UnifiedFunPicker") root.emojiRequested(item)
        else if (id === "FilePicker") { if (root.editing) root.openEditAttach(item); else root.attachRequested(item) }
        else if (id === "AttachMedia") mediaDialog.open()
        else if (id === "open-compose-copilot") root.openCopilot(item)
        else if (id === "popup-semo") root.insertLoop()
        else if (id === "message-extension-flyout-command") { plusFlyout.anchorItem = item; plusFlyout.open() }
        else if (id === "discard-draft") root.requestCancel()
        else if (id === "send") root.trySubmit()
    }
    // Files dropped on the conversation (Teams' compose drop zone):
    // pictures go into the message as a pasted one does (hosted, inline),
    // other files to the box's attachments (filesDropped, for the host).
    signal filesDropped(var urls)
    readonly property var pictureTypes: ["png", "jpg", "jpeg", "gif", "bmp", "webp"]
    function dropFiles(urls) {
        const others = []
        for (const u of urls) {
            const url = u.toString()
            if (!url.startsWith("file:")) continue
            const ext = (url.split("?")[0].split(".").pop() || "").toLowerCase()
            if (pictureTypes.indexOf(ext) >= 0 && !root.textOnly && root.picturesAllowed && !root.editing && !root.personal) {
                const copied = root.chats.composePictureCopy(decodeURIComponent(url.replace(/^file:\/\//, "")))
                if (!copied) continue
                const path = JSON.parse(copied).path
                mediaProbe.source = "file://" + path
                root.insertMedia({ kind: "pasted", src: "file://" + path, path: "file://" + path, title: "image", width: mediaProbe.implicitWidth, height: mediaProbe.implicitHeight })
                mediaProbe.source = ""
            } else if (root.filesAllowed && !root.textOnly) others.push(url)
        }
        if (others.length) root.filesDropped(others)
        input.forceActiveFocus()
    }
    // Teams free's Attach media: pictures from this device, inline in the
    // message as a pasted one is.
    FileDialog {
        id: mediaDialog
        title: qsTr("Attach media")
        fileMode: FileDialog.OpenFiles
        // Teams free's list (pictures and videos).
        nameFilters: [qsTr("Images") + (root.personal ? " (*.webp *.jpg *.png *.jpeg *.heic *.tif *.jfif *.bmp *.gif *.3g2 *.3gp *.3gpp *.asf *.avi *.m2ts *.m4v *.mkv *.mp4v *.mts *.ts *.mp4 *.mov *.wmv *.webm)" : " (*.png *.jpg *.jpeg *.gif *.bmp *.webp)")]
        onAccepted: {
            if (root.personal) { root.mediaPicked(selectedFiles.map(u => u.toString())); return }
            // (A copy: the upload removes the pasted picture it sends.)
            for (const u of selectedFiles) {
                const copied = Backends.chat.composePictureCopy(decodeURIComponent(u.toString().replace(/^file:\/\//, "")))
                if (!copied) continue
                const path = JSON.parse(copied).path
                mediaProbe.source = "file://" + path
                root.insertMedia({ kind: "pasted", src: "file://" + path, path: "file://" + path, title: "image", width: mediaProbe.implicitWidth, height: mediaProbe.implicitHeight })
                mediaProbe.source = ""
            }
        }
    }
    Image { id: mediaProbe; visible: false; asynchronous: false }
    // The edit's own Attach (the conversation's popover and picker, its
    // files kept for this edit).
    Loader {
        id: editAttachLoader
        active: root.editing
        sourceComponent: Item {
            property alias attach: attachItem
            CloudAttach {
                id: attachItem
                chatId: String(root.chatId || Backends.chat.currentChatId)
                channel: chatId.indexOf("@thread.tacv2") >= 0
                teamName: root.editTeamName
                teamId: root.editTeamId
                onUploadRequested: editUpload.open()
                onFailed: text => root.showBanner(text, false, 3000)
            }
            FileDialog {
                id: editUpload
                title: qsTr("Upload from this device")
                fileMode: FileDialog.OpenFiles
                onAccepted: root.editLocalFiles = root.editLocalFiles.concat(selectedFiles.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, ""))))
            }
        }
    }
    function openEditAttach(anchor) {
        if (!root.editAttach) return
        root.editAttach.context = []
        root.editAttach.openMenu(anchor || root.attachButton() || root)
    }
    Connections {
        target: root
        enabled: root.editing
        function onFileRemoved(path) { root.editLocalFiles = root.editLocalFiles.filter(p => p !== path) }
        function onCloudRemoved(key) {
            if (root.editFiles.some(f => f.key === key)) root.editFiles = root.editFiles.filter(f => f.key !== key)
            else if (root.editAttach) root.editAttach.remove(key)
        }
        function onCloudLinkRequested(key) { if (root.editAttach && !root.editFiles.some(f => f.key === key)) root.editAttach.openLink(key) }
        // Cancelling drops what the edit made (Teams deletes a new Loop
        // component's file).
        function onCancelled() { if (root.loop) root.discardLoop(); root.editLocalFiles = []; if (root.editAttach) root.editAttach.clear() }
    }
    /// What Done sends besides the text (chatBackend.editMessageWith).
    function editExtras() {
        const kept = root.editFiles.map(f => f.key)
        const x = {
            importance: root.importance,
            removedFiles: root.editFilesAtStart.filter(k => kept.indexOf(k) < 0),
            keptFiles: kept.length,
            // (Files the box doesn't allow aren't sent: a chat with someone
            // on Teams free.)
            files: root.filesAllowed ? root.editLocalFiles.concat(root.editAttach ? root.editAttach.lines() : []).join("\n") : ""
        }
        const l = root.loopForSend()
        if (l) x.loop = JSON.parse(l)
        if (root.videoClip && root.videoClip.id && root.filesAllowed) x.clip = { id: root.videoClip.id, url: root.videoClip.url, duration: root.videoClip.duration, width: root.videoClip.width, height: root.videoClip.height }
        // (The clip as the box holds it, for an edit that isn't saved to
        // bring back whole, TASK-1012; the backend reads only `clip`.)
        if (x.clip) x.clipBox = root.videoClip
        if (root.removedLoops.length) x.removedLoops = root.removedLoops
        if (root.removedClips.length) x.removedClips = root.removedClips
        // A post (Teams' post composer): its subject, who may reply (sent
        // once set), its other channels when they changed.
        if (root.post) {
            x.post = true
            x.subject = root.subject
            if (root.replyPermission || root.replyPermissionAtStart) x.replyPermission = root.replyPermission || "Everyone"
            const others = root.crossPost ? root.crossChannels : []
            const before = root.crossChannelsAtStart
            if (before === null ? root.crossPostId && !root.crossPost : JSON.stringify(others) !== JSON.stringify(before)) x.crossChannels = others
            x.teamId = root.postTeamThread
        }
        return JSON.stringify(x)
    }
    /// A recorded clip still being stored holds Done back.
    readonly property bool editWaiting: !!root.videoClip && !root.videoClip.id
    /// After Done: a Loop component made in the edit takes its title as
    /// its name (as a sent one does).
    function editSent() {
        const l = root.loop
        if (l && l.itemId) root.appHost.loopHostRequest("composeRename", "compose-rename", JSON.stringify({ driveId: l.driveId, itemId: l.itemId, title: l.title || "", chatTitle: root.chatTitle, kindName: l.code ? qsTr("Loop code block") : qsTr("Loop paragraph") }))
        root.loop = null
        root.editLocalFiles = []
        if (root.editAttach) root.editAttach.clear()
    }
    /// The Attach button on show (Alt+Shift+O opens the popover over it).
    function attachButton() {
        const find = it => {
            for (var c of it.children) {
                if (c.visible && c.modelData && c.modelData.id === "FilePicker") return c
                var f = find(c)
                if (f) return f
            }
            return null
        }
        return find(root) || root
    }
    function cloudTypeIcon(kind) {
        const t = String(kind || "").toLowerCase()
        const k = t === "doc" || t === "docx" ? "docx" : t === "xls" || t === "xlsx" ? "xlsx" : t === "ppt" || t === "pptx" ? "pptx"
                : t === "pdf" ? "pdf" : t === "one" || t === "onetoc2" ? "one" : t === "loop" || t === "fluid" ? "loop"
                : t === "txt" ? "txt" : ["png", "jpg", "jpeg", "gif", "bmp", "webp", "heic"].indexOf(t) >= 0 ? "photo"
                : ["mp4", "mov", "avi", "mkv", "webm", "wmv", "m4v"].indexOf(t) >= 0 ? "video" : "genericfile"
        return "ft-" + k + "-32"
    }
    /// Send the box as a reply in a post's thread, as Teams' reply compose
    /// does (TASK-0417, TASK-0420): its text, mentions and pictures, its
    /// quote, `files` (lines for sendThreadFilesHtml), its link preview or
    /// app card, its delivery option, Loop component, scheduled time and
    /// recorded clip (`alsoChannel`: a Threads reply sent to the channel
    /// too). A clip still being stored holds it (false; Teams
    /// shows "Processing..." until then). The box is cleared after (its
    /// quote is the caller's to drop: it may be bound).
    function sendAsReply(channel, rootId, files, alsoChannel) {
        if (root.videoClip && !root.videoClip.id) return false
        const text = root.plainText().trim()
        const media = root.mediaInUse()
        const html = text || media.length ? root.formattedText() : ""
        const quote = root.quote ? JSON.stringify(root.quote) : ""
        // Nor an app's card (its files message can't carry it).
        if (files.length && root.appCard && root.appCard.fromApp && !root.appCard.removed) {
            root.showBanner(qsTr("An app's card can't go with files yet. Remove the files or the card, then send."), false, 3000, false)
            return false
        }
        // Files can't go with a scheduled reply yet (with a clip too: its
        // files go after it, at once): said before anything goes, the box
        // keeps it all (0.6.4 sent it at once, without a word).
        if (files.length && root.scheduleAt > 0) {
            root.showBanner(qsTr("Files can't go with a scheduled message yet. Remove the files or the schedule, then send."), false, 3000, false)
            return false
        }
        // Files can't go to the channel too yet (TASK-1079): their message
        // reaches the thread only, so "thread and channel" would leave the
        // channel without the reply. Said before anything goes (with a clip
        // too: its files go after it, to the thread); the box keeps it all.
        if (files.length && alsoChannel) {
            root.showBanner(qsTr("Files can't go to the channel too yet. Send to the thread only, or remove the files, then send."), false, 3000, false)
            return false
        }
        // Asked before anything goes (0.6.2): refused, the box keeps it all,
        // with why. (A reply measures its HTML.)
        const refused = root.sendRefusal({ kind: "reply", body: html, media: media, quote: null, scheduleAt: root.scheduleAt, clip: root.clipForCheck() })
        if (refused) { root.showBanner(refused, false, 3000, false); return false }
        const loopJson = root.loopForSend()
        const plain = !files.length && !root.videoClip
        Backends.chat.setNextUrlPreview(plain ? root.previewForSend() : "")
        // (An app's own card goes with a clip too, as the main window's
        // clip message carries it; with files it was refused above.)
        Backends.chat.setNextAppCard(plain || (!files.length && root.appCard && root.appCard.fromApp) ? root.appCardForSend() : "")
        Backends.chat.setNextImportance(root.importance)
        // (Files with one were refused above.)
        Backends.chat.setNextSchedule(root.scheduleAt > 0 ? String(Math.round(root.scheduleAt)) : "")
        if (root.videoClip) {
            const c = root.videoClip
            Backends.chat.setNextLoop(loopJson)
            Backends.chat.sendThreadClip(channel, rootId, JSON.stringify({ id: c.id, url: c.url, duration: c.duration, width: c.width, height: c.height, path: c.path || "", thumb: c.thumb || "" }), html, JSON.stringify(media), quote, !!alsoChannel)
            // (Its files go after it, on their own.)
            if (files.length) Backends.chat.sendThreadFilesHtml(channel, rootId, files.join("\n"), "", "[]", "")
        } else if (files.length) {
            Backends.chat.sendThreadFilesHtml(channel, rootId, files.join("\n"), html, JSON.stringify(media), quote)
            // (The file message can't carry it: a Loop component goes after
            // the files, on its own, as from the channel's box.)
            if (loopJson) {
                Backends.chat.setNextLoop(loopJson)
                Backends.chat.sendThreadReply(channel, rootId, "", "[]", "", false)
            }
        } else {
            Backends.chat.setNextLoop(loopJson)
            Backends.chat.sendThreadReply(channel, rootId, html, JSON.stringify(media), quote, !!alsoChannel)
        }
        // (They went with this reply only.)
        Backends.chat.setNextLoop("")
        Backends.chat.setNextSchedule("")
        Backends.chat.setNextImportance("")
        // The component is the message's now: Teams names its file.
        if (root.loop) root.loopSent()
        root.videoClip = null
        root.clear()
        root.importance = ""
        root.scheduleAt = 0
        root.formatting = false
        return true
    }
    function trySubmit() {
        if (root.blockedText) return
        // Teams runs its checks even on an empty box (Send and Enter both
        // show "Please type a message to continue.", measured 2026-11-16).
        const blocked = root.preSendCheck()
        if (blocked) {
            // Teams' DefaultBanner: no Close, gone after 3 s; the text stays.
            root.showBanner(blocked, false, 3000, false)
            console.warn("PRESEND blocked:", blocked)
            return
        }
        if (root.dryRun) { console.warn("PRESEND would send"); return }
        root.submit()
    }
    /// Harness: run the checks but never send.
    property bool dryRun: false
    // Teams' checks before a message goes (its draft validation, module
    // 198077, run in this order; the first that fails names the problem in
    // a compose banner and the message stays in the box). Teams for life
    // invitations (11) don't apply in OST.
    /// What Send sends from this box and down which send path, for the
    /// backend's check (sendRefusal): {kind, body, media, quote,
    /// scheduleAt}. A box whose owner sends otherwise than a reply's
    /// editor HTML (Conversation's) gives its own.
    property var sendPlan: null
    function replyPlan() {
        return { kind: "reply", body: root.formattedText(), media: root.mediaInUse(), quote: root.quote, scheduleAt: root.scheduleAt, clip: root.clipForCheck() }
    }
    /// The box's recorded clip as the check counts its card ({id, url,
    /// duration, width, height}), or null.
    function clipForCheck() {
        const c = root.videoClip
        return c && c.id ? { id: c.id, url: c.url, duration: c.duration, width: c.width, height: c.height } : null
    }
    /// Why Send would refuse `plan` (this box's by default): Teams' words
    /// (maxMessageContentSize, a time in the past), or "" when it goes. The
    /// backend's own check, the one its send paths make, asked before the
    /// box lets go of anything (0.6.2: a refusal after it cleared lost it).
    function sendRefusal(plan) {
        if (root.picturesLost()) return root.pictureLostText
        const p = plan || (root.sendPlan ? root.sendPlan() : root.replyPlan())
        return Backends.chat.sendRefusal(p.kind, p.body || "", JSON.stringify(p.media || []), p.quote ? JSON.stringify(p.quote) : "", p.scheduleAt > 0 ? String(Math.round(p.scheduleAt)) : "", p.clip ? JSON.stringify(p.clip) : "")
    }
    /// The new chat form's checks (Teams' 6, 7 and 12): "" when the
    /// recipients are fine, else the problem, in Teams' order.
    property var recipientCheck: null
    /// Pictures pasted into the box still loading or failed (Teams' 4):
    /// "loading", "initializing", "failed" or "".
    property string pastedPictures: ""
    /// A pasted picture is in the box (Teams' box goes to its tall form).
    readonly property bool hasPastedPicture: media.some(m => m.kind === "pasted") && input.length > 0
    // Ctrl+V with a picture: Teams' states while it is read
    // ("initializing"), then the picture in the box; one that can't be
    // read stays "failed" until the box changes.
    function pastePicture() {
        root.pastedPictures = "initializing"
        const r = Backends.chat.pasteComposePicture()
        if (!r) { root.pastedPictures = ""; return false }
        const p = JSON.parse(r)
        if (p.failed) { root.pastedPictures = "failed"; return true }
        root.pastedPictures = ""
        root.insertMedia({ kind: "pasted", src: p.path, path: p.path, title: "image", width: p.width, height: p.height })
        return true
    }
    /// What a refused Send says of a picture that wouldn't go (the
    /// backend's compose_loss says the same).
    readonly property string pictureLostText: qsTr("A picture in this message can't be sent. Remove it and add it again.")
    function pictureForTest(path, w, h) { root.insertMedia({ kind: "pasted", src: path, path: path, title: "image", width: w, height: h }) }
    function preSendCheck() {
        const text = root.plainText().replace(/[\u00a0\ufffc\ufdd0\ufdd1]/g, " ")
        const html = root.formattedText()
        // 1 FileEvaluator: files still uploading.
        if (root.cloudFiles.some(c => c.loading || c.linking)) return qsTr("Uploading... Please wait.")
        if (root.files.some(p => { var u = root.fileUploads[p]; return !!u && !u.done && !u.error })) return qsTr("Uploading... Please wait.")
        // 2 fluidComponentSyncingEvaluator: a Loop component not made yet.
        if (root.loop && !root.loop.itemId && !root.loop.error) return qsTr("Syncing... Please wait.")
        // 3 EmptyContentEvaluator: nothing but spaces (files, a Loop
        // component and cards count).
        if (!text.trim() && root.mediaInUse().length === 0 && root.files.length === 0 && root.cloudFiles.length === 0 && !root.videoClip && !root.appCard && !root.loop)
            return qsTr("Please type a message to continue.")
        // 4 InlineImageContentEvaluator: pasted pictures.
        if (root.pastedPictures === "loading") return qsTr("The images are being loaded... Please wait.")
        if (root.pastedPictures === "initializing") return qsTr("The images are being initialized... Please wait.")
        if (root.pastedPictures === "failed") return qsTr("Cannot paste this image. Try different source.")
        // 5 AnnouncementPostEvaluator: an announcement needs its headline.
        if (root.post && root.announcement && !root.headline.trim() && !root.bannerImage) return qsTr("You'll need to add a headline to post your announcement.")
        // 6, 7 noRecipientEvaluator, notEnoughGroupParticipantsEvaluator.
        const who = root.recipientCheck ? root.recipientCheck("before-size") : ""
        if (who) return who
        // 8 exceedsMaxSizeEvaluator, 9 scheduledSendTimeInThePastEvaluator:
        // the backend's check, the one its send paths make (0.6.2; Teams'
        // 10 s of grace went, as the send paths never had it).
        const refused = root.sendRefusal()
        if (refused) return refused
        // 10 scheduledMessageWithNearbyMentionEvaluator: only with Teams'
        // @Nearby mention (People.enableAtNearbyMention, which this
        // tenant's ECS leaves off, so Teams offers neither); OST's mention
        // picker has no @Nearby, so a draft can't carry one.
        // 12 exceedsMaxChatRosterSizeEvaluator.
        const roster = root.recipientCheck ? root.recipientCheck("roster") : ""
        if (roster) return roster
        // 14 FluidPermissionsEvaluator: the Loop component's link.
        if (root.loop && root.loop.linking) return qsTr("Checking permissions... Please wait.")
        // 15 VideoMessageEvaluator: a clip still uploading; kept 7 days.
        if (root.videoClip && (root.videoClip.uploading || (!root.videoClip.id && !root.newConversation))) return qsTr("Uploading... Please wait.")
        if (root.videoClip && root.videoClip.created && Date.now() - root.videoClip.created > 604800000) return qsTr("The video clip might not exist or is no longer available.")
        // ShareToL1WithBotMentionEvaluator: a reply also sent to the channel
        // can't @mention a bot.
        if (root.sendTo === "channel" && /href="mention:28:/.test(html)) return qsTr("Remove the bot mention or switch to thread only to proceed.")
        return ""
    }
    // The post composer's tools under the editor (Teams: Emoji, GIFs and
    // Stickers, Attach files, Actions and apps).
    readonly property var postTools: [
        { id: "UnifiedFunPicker", icon: "emoji-20", label: qsTr("Emoji, GIFs and Stickers"), pressed: root.funOpen },
        { id: "FilePicker", icon: "attach-20", label: qsTr("Attach files"), disabled: root.app.networkOffline },
        { id: "open-compose-copilot", icon: "pen-sparkle-20", label: qsTr("Write with Copilot") + " (Alt+A)", hidden: !root.copilotAllowed, pressed: copilotPopover.opened },
        // (Loop components in posts and their edits too: measured
        // 2026-11-24 at 580.7, after Write with Copilot.)
        { id: "popup-semo", icon: "loop-page-20", label: qsTr("Loop components"), hidden: !root.loopAllowed || !!root.editLoop, pressed: !!root.loop },
        { id: "message-extension-flyout-command", icon: "add-20", label: qsTr("Actions and apps") }
    ].filter(t => !t.hidden)
    /// Back to an empty post composer.
    function resetPost() {
        subject = ""; headline = ""; bannerTheme = "0"; announcement = false; bannerImage = ""; bannerImageW = 0; bannerImageH = 0
        replyPermission = ""; crossPost = false; crossChannels = []
    }
    /// A post that came back or was kept as a draft (postFields' form):
    /// its subject, headline, banner colour and picture, reply setting and
    /// other channels back in the composer (TASK-1024).
    function restorePost(p) {
        resetPost()
        subject = p.subject || ""; headline = p.title || ""
        announcement = !!p.theme; bannerTheme = p.theme || "0"
        bannerImage = p.image ? "file://" + p.image : ""; bannerImageW = p.imageWidth || 0; bannerImageH = p.imageHeight || 0
        replyPermission = p.replyPermission || ""
        crossChannels = p.crossPost || []; crossPost = crossChannels.length > 0
    }
    /// The next post's fields for chatBackend.setNextPost.
    function postFields() {
        return JSON.stringify({ subject: subject, title: headline, theme: announcement ? bannerTheme : "",
            image: announcement ? bannerImage.replace(/^file:\/\//, "") : "", imageWidth: bannerImageW, imageHeight: bannerImageH,
            replyPermission: replyPermission, crossPost: crossPost ? crossChannels : [] })
    }
    BannerImageDialog {
        id: bannerImageDialog
        onPathWanted: bannerImageDialog.outPath = Backends.chat.newPicturePath()
        onPicked: (path, w, h) => { root.bannerImage = path; root.bannerImageW = w; root.bannerImageH = h }
    }
    function enterPressed(event) {
        const ctrl = event.modifiers & Qt.ControlModifier
        const shift = event.modifiers & Qt.ShiftModifier
        if (ctrl) { root.trySubmit(); return }
        // In a table Enter starts a new line in the cell, as in Teams.
        if (shift || root.enterKey === "newline" || root.fmtOn || root.richState.table) { event.accepted = false; return }
        root.trySubmit()
    }

    // A 32 px Fluent subtle icon button: #424242, hover shows the filled
    // glyph in brand. Pressed (its popup open, its mode on) it keeps that
    // look; in High contrast pressed is black on a #1AEBFF fill (Teams
    // 26304's Emoji button with its picker open, TASK-0700).
    component ToolButton32: Item {
        id: tb
        readonly property Theme th: theme
        property string icon
        property string label
        property bool pressedState: false
        property bool accent: false
        property bool disabled: false
        signal clicked()
        signal rightClicked()
        width: 32; height: 32
        // High contrast's pressed fill; and Fluent's keyboard outline
        // (strokeFocus2, 2 px) while the button has the focus, which only the
        // keyboard gives it (its toolbar's arrow keys, whose Enter and Space
        // press it through its press action).
        Rectangle {
            id: tbHcFill
            readonly property bool filled: tb.th.highContrast && tb.pressedState && !tb.disabled
            anchors.fill: parent; radius: 4
            visible: filled || tb.activeFocus
            color: filled ? "#1AEBFF" : "transparent"
            border.width: tb.activeFocus ? 2 : 0
            border.color: tb.th.pick("#000000", "#FFFFFF", "#FFFFFF")
        }
        FluentIcon {
            anchors.centerIn: parent; size: 20
            name: !tb.disabled && (tbHover.hovered || tb.pressedState) ? tb.icon.replace(/-filled$/, "") + "-filled" : tb.icon
            color: tb.disabled ? tb.th.disabled : tb.th.onFill(tbHcFill, tbHover.hovered || tb.pressedState || tb.accent ? tb.th.brand : tb.th.textStrong)
        }
        HoverHandler { id: tbHover; cursorShape: tb.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor }
        TapHandler { enabled: !tb.disabled; onTapped: tb.clicked() }
        TapHandler { enabled: !tb.disabled; acceptedButtons: Qt.RightButton; onTapped: tb.rightClicked() }
        ToolTip {
            visible: tbHover.hovered; delay: 500
            y: -height - 4; padding: 8
            background: FluentSurface { depth: 16; radius: 4 }
            contentItem: Text { textFormat: Text.PlainText; text: tb.label; font.family: tb.th.font; font.pixelSize: tb.th.small; color: tb.th.text }
        }
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: if (!tb.disabled) tb.clicked()
    }

    // "+" Actions and apps (measured): 341.3 wide, a search box, then Teams'
    // own items as 36 px rows (20 px icon 8 in, the label at 40). Then your
    // installed apps with compose commands (measured 2026-11-20: a line,
    // then 36 px rows, the app's 20 px icon 8 in, most recently used
    // first); the menu is at most 480 tall and scrolls, with "Get more
    // apps" (144.8 x 32, 16 from the right and the bottom) in a 48 px
    // footer.
    // In the new chat form (measured on winpc 2026-11-16) it is a short
    // menu with no search: 234.3 x 133.3 for its three rows, right on top
    // of the button and ending 2.7 before its right edge; rows 218 wide
    // from (7.7, 12.7).
    Popup {
        id: plusFlyout
        // (No meeting's people: compose actions; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        onAboutToShow: plusFlyoutInside.active = true
        property Item anchorItem: null
        readonly property bool plain: root.newConversation || root.editing || root.personal
        parent: Overlay.overlay
        width: plain ? 234.3 : 341.3; padding: 0
        // Its lists' heights, its search box and its scrolled list, once
        // what it shows is made.
        property real itemsH: 0
        property real listH: 0
        property var searchRef: null
        property var flickRef: null
        readonly property string query: searchRef ? searchRef.text.trim().toLowerCase() : ""
        readonly property real footerH: plain ? 0 : 48
        height: plain ? 12.7 + itemsH + 12.6 : Math.min(480, 62.7 + listH + 14.7 + footerH)
        // (A post's edit: centred over the button, measured 2026-11-24.)
        x: !anchorItem ? 0 : plain && root.post ? anchorItem.mapToItem(Overlay.overlay, 0, 0).x + (anchorItem.width - width) / 2
            : plain ? anchorItem.mapToItem(Overlay.overlay, 0, 0).x + anchorItem.width - 2.7 - width
            : root.replyPopups ? root.replyPopupX(anchorItem, width)
            : Math.min(Overlay.overlay.width - width - 8, anchorItem.mapToItem(Overlay.overlay, 0, 0).x + anchorItem.width - width)
        y: anchorItem ? anchorItem.mapToItem(Overlay.overlay, 0, 0).y - height - (plain || root.replyPopups ? 0 : 8) : 0
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        onOpened: { searchRef.text = ""; flickRef.contentY = 0; if (!plain) { searchRef.forceActiveFocus(); root.loadComposeApps() } }
        readonly property var suggested: root.suggestedApps.filter(a => String(a.name || "").toLowerCase().indexOf(query) >= 0)
        readonly property var apps: root.composeApps.filter(a => String(a.name || "").toLowerCase().indexOf(query) >= 0)
        // (Editing: Collaborate with Loop, Set delivery options and Record
        // video clip, measured 2026-11-23.)
        readonly property var items: root.personal && !root.editing ? [
            { key: "format", label: root.formatting ? qsTr("Hide Formatting options") : qsTr("Show Formatting options"), icon: "format-20" },
            { key: "delivery", label: qsTr("Set delivery options"), icon: "important-20" }
        ] : [
            { key: "loop", label: qsTr("Collaborate with Loop"), icon: "loop-page-20", hidden: !root.editing || !root.loopAllowed || !!root.loop || !!root.editLoop },
            // (Not once other channels are picked, as Teams 26334: a
            // scheduled post can't go to them, TASK-1079.)
            { key: "schedule", label: qsTr("Schedule message"), icon: "send-clock-20", hidden: !root.scheduleAllowed || root.editing || root.otherChannelsPicked },
            { key: "delivery", label: qsTr("Set delivery options"), icon: "important-20", hidden: !root.deliveryOptions },
            { key: "meeting", label: qsTr("Schedule meeting"), icon: "calendar-add-20", hidden: root.editing || root.post || root.meetNowInReply },
            { key: "clip", label: qsTr("Record video clip"), icon: "video-clip-20", hidden: !root.canRecordClip },
            { key: "meetnow", label: qsTr("Meet Now"), icon: "video-20", hidden: !root.meetNowInReply || root.editing },
            { key: "permissions", label: qsTr("Change permissions"), icon: "options-20", hidden: !root.post },
            { key: "crosspost", label: qsTr("Post in other channels"), icon: "channel-share-20", hidden: !root.post || root.scheduleAt > 0 }
            // A channel reply's (Teams' enableChannelMeetNowInPostReply).
            // A channel post's (new or edited; Teams' enableCrossPost, not
            // when scheduled).
        ].filter(i => !i.hidden && i.label.toLowerCase().indexOf(query) >= 0)
        // What it shows, made when it first opens (TASK-0492).
        Loader {
            id: plusFlyoutInside
            active: false
            width: plusFlyout.availableWidth; height: plusFlyout.availableHeight
            sourceComponent: Component {
                Item {
                    Binding { target: plusFlyout; property: "itemsH"; value: itemsCol.height }
                    Binding { target: plusFlyout; property: "listH"; value: itemsCol.height + (appsCol.visible ? 10.7 + appsCol.height : 0) + (newApps.visible ? newApps.height : 0) }
                    Component.onCompleted: { plusFlyout.searchRef = search; plusFlyout.flickRef = listFlick }
                    width: plusFlyout.availableWidth; height: plusFlyout.availableHeight
                Rectangle {
                    visible: !plusFlyout.plain
                    x: 14.7; y: 17.3; width: 310; height: 30.7; radius: 4
                    color: root.th.surface
                    border.color: search.activeFocus ? root.th.brand : root.th.stroke; border.width: 0.67
                    Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: search.activeFocus ? 2 : root.th.tableBorder; color: search.activeFocus ? root.th.brand : root.th.textSecondary }
                    FluentIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; name: "search-20"; size: 20; color: root.th.textSecondary }
                    TextInput {
                        id: search
                        x: 34.6; width: parent.width - 46; anchors.verticalCenter: parent.verticalCenter
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                        Text { visible: !search.text; text: qsTr("Search for apps"); font: search.font; color: root.th.textSecondary }
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Search for apps")
                    }
                }
                Flickable {
                    id: listFlick
                    x: 0; y: plusFlyout.plain ? 12.7 : 62.7
                    width: parent.width; height: plusFlyout.height - y - (plusFlyout.plain ? 12.6 : 14.7 + plusFlyout.footerH)
                    contentHeight: plusFlyout.listH
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: listFlick.contentHeight > listFlick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                Column {
                    id: itemsCol
                    x: plusFlyout.plain ? 7.7 : 14.7
                    Repeater {
                        model: plusFlyout.items
                        Rectangle {
                            id: hcFill9
                            required property var modelData
                            width: plusFlyout.plain ? 218 : 310; height: 36; radius: 4
                            color: rowHover.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { x: 8; y: 8; name: parent.modelData.icon; size: 20; color: root.th.onFill(hcFill9, root.th.textStrong) }
                            Text { x: 40; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill9, root.th.text) }
                            HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler {
                                onTapped: {
                                    plusFlyout.close()
                                    if (parent.modelData.key === "delivery") { deliveryPopup.anchorItem = plusFlyout.anchorItem; deliveryPopup.open() }
                                    else if (parent.modelData.key === "loop") root.insertLoop()
                                    else if (parent.modelData.key === "format") { root.formatting = !root.formatting; input.forceActiveFocus() }
                                    else if (parent.modelData.key === "schedule") schedulePopup.openFor(plusFlyout.anchorItem, false)
                                    else if (parent.modelData.key === "clip") root.recordClipRequested()
                                    else if (parent.modelData.key === "meetnow") root.meetNowRequested()
                                    else if (parent.modelData.key === "permissions") root.openPostMenu(permissionMenu, plusFlyout.anchorItem)
                                    else if (parent.modelData.key === "crosspost") root.openPostMenu(postInMenu, plusFlyout.anchorItem)
                                    else root.scheduleMeetingRequested()
                                }
                            }
                            Accessible.role: Accessible.MenuItem
                            Accessible.name: modelData.label
                        }
                    }
                }
                Rectangle {
                    visible: appsCol.visible
                    x: 14.7; y: itemsCol.height + 5; width: 310; height: root.th.tableBorder
                    color: root.th.divider
                }
                Column {
                    id: appsCol
                    visible: !plusFlyout.plain && plusFlyout.apps.length > 0
                    x: 14.7; y: itemsCol.height + 10.7
                    Repeater {
                        model: plusFlyout.apps
                        Rectangle {
                            id: appRow
                            required property var modelData
                            width: 310; height: 36; radius: 4
                            color: appHover.hovered ? root.th.menuHover : "transparent"
                            Image { x: 8; y: 8; width: 20; height: 20; sourceSize: Qt.size(40, 40); source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(appRow.modelData.icon || "") }
                                asynchronous: true; fillMode: Image.PreserveAspectFit }
                            Text { x: 40; width: parent.width - 48; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: appRow.modelData.name || ""; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(appRow, root.th.text) }
                            HoverHandler { id: appHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler {
                                onTapped: {
                                    const anchor = plusFlyout.anchorItem
                                    plusFlyout.close()
                                    root.openComposeApp(appRow.modelData, anchor)
                                }
                            }
                            Accessible.role: Accessible.MenuItem
                            Accessible.name: modelData.name || ""
                        }
                    }
                }
                // "Add a new app" (measured on winpc 2026-11-20): Store apps with
                // compose commands you haven't added, 90 apart: the 36 px round
                // icon (#FAFAFA) at 26, the name 14/600 at 74 (an agent's 16 px
                // mark 4 after it), the description 12 #616161 (194.8 wide), Add
                // (39.2 x 24, radius 4) at 280.8, the rating (a 16 px star:
                // outline #C7C7C7 "No ratings yet", or #5B5FC7 "4.9" bold and
                // " (318 ratings)"), then Privacy | Terms of use | Permissions
                // (10/14 #424242, #D1D1D1 bars); the heading 14 #424242 centred
                // between lines.
                Item {
                    id: newApps
                    visible: !plusFlyout.plain && plusFlyout.suggested.length > 0
                    x: 0; y: itemsCol.height + (appsCol.visible ? 10.7 + appsCol.height : 0)
                    width: plusFlyout.width; height: 58 + 90 * plusFlyout.suggested.length
                    Rectangle { x: 14.7; y: 10; width: (parent.width - 29.4 - heading.implicitWidth) / 2 - 12; height: root.th.tableBorder; color: root.th.divider }
                    Rectangle { x: parent.width - 14.7 - width; y: 10; width: (parent.width - 29.4 - heading.implicitWidth) / 2 - 12; height: root.th.tableBorder; color: root.th.divider }
                    Text {
                        id: heading
                        anchors.horizontalCenter: parent.horizontalCenter; y: 0
                        text: qsTr("Add a new app")
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                        Accessible.role: Accessible.Heading; Accessible.name: text
                    }
                    Repeater {
                        model: plusFlyout.suggested
                        Item {
                            id: sug
                            required property var modelData
                            required property int index
                            x: 0; y: 58 + 90 * index; width: newApps.width; height: 90
                            Rectangle {
                                x: 26; y: 0; width: 36; height: 36; radius: 18; clip: true
                                color: root.th.pick("#FAFAFA", "#1F1F1F", "#000000")
                                Image { anchors.fill: parent; sourceSize: Qt.size(72, 72); source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(sug.modelData.icon || "") }
                                    asynchronous: true; fillMode: Image.PreserveAspectFit }
                            }
                            Row {
                                x: 74; y: 0; spacing: 4
                                Text {
                                    width: Math.min(implicitWidth, 194.8 - (agentMark.visible ? 20 : 0)); elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: sug.modelData.name || ""
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text
                                }
                                FluentIcon { id: agentMark; visible: !!sug.modelData.agent; y: 2; name: "sparkle-20"; size: 16; color: root.th.textSecondary; Accessible.name: qsTr("Agent") }
                            }
                            Text {
                                x: 74; y: 20; width: 194.8; elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: sug.modelData.short || ""
                                lineHeight: 16; lineHeightMode: Text.FixedHeight
                                font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary
                            }
                            Rectangle {
                                x: 280.8; y: 6; width: 39.2; height: 24; radius: 4
                                color: addHover.hovered ? root.th.menuHover : root.th.surface
                                border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                                opacity: root.addingApp === sug.modelData.id ? 0.5 : 1
                                Text { anchors.centerIn: parent; text: qsTr("Add"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                                HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: root.addSuggestedApp(sug.modelData, plusFlyout.anchorItem) }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Add") + " " + (sug.modelData.name || "")
                            }
                            Row {
                                x: 74; y: 39.5; spacing: 3
                                FluentIcon { name: sug.modelData.count > 0 ? "star-16-filled" : "star-16"; size: 16; color: sug.modelData.count > 0 ? root.th.pick("#5B5FC7", "#7F85F5", "#FFFF00") : root.th.pick("#C7C7C7", "#666666", "#FFFFFF") }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.StyledText
                                    text: sug.modelData.count > 0 ? "<b>" + root.th.esc(sug.modelData.averageText) + "</b> " + qsTr("(%1 ratings)").arg(root.th.esc(sug.modelData.countText)) : qsTr("No ratings yet")
                                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                                    font.family: root.th.font; font.pixelSize: 12; color: root.th.text
                                }
                            }
                            Row {
                                x: 74; y: 60; spacing: 4
                                Repeater {
                                    model: [{ k: "privacy", t: qsTr("Privacy") }, { k: "terms", t: qsTr("Terms of use") }, { k: "permissions", t: qsTr("Permissions") }]
                                    Row {
                                        id: lnk
                                        required property var modelData
                                        required property int index
                                        spacing: 4
                                        Text { visible: lnk.index > 0; text: "|"; font.family: root.th.font; font.pixelSize: 10; color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF") }
                                        Text {
                                            textFormat: Text.PlainText
                                            text: lnk.modelData.t
                                            lineHeight: 14; lineHeightMode: Text.FixedHeight
                                            font.family: root.th.font; font.pixelSize: 10; font.underline: lnkHover.hovered
                                            color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                                            HoverHandler { id: lnkHover; cursorShape: Qt.PointingHandCursor }
                                            TapHandler {
                                                onTapped: {
                                                    if (lnk.modelData.k === "permissions") { plusFlyout.close(); root.appPermissionsRequested(sug.modelData.id) }
                                                    else if (sug.modelData[lnk.modelData.k]) Backends.core.openExternal(sug.modelData[lnk.modelData.k])
                                                }
                                            }
                                            Accessible.role: Accessible.Link; Accessible.name: text
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                }
                // Get more apps: Teams' app store.
                Rectangle {
                    visible: !plusFlyout.plain
                    anchors { right: parent.right; rightMargin: 16; bottom: parent.bottom; bottomMargin: 16 }
                    width: 144.8; height: 32; radius: 4
                    color: moreHover.hovered ? root.th.menuHover : root.th.surface
                    border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "add-square-20"; size: 20; color: root.th.text }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Get more apps"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                    }
                    HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { plusFlyout.close(); root.getMoreAppsRequested() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Get more apps")
                }
                }
            }
        }
    }
    // Your installed apps' compose commands (appHostBackend.composeAppRequest
    // "list"), most recently used first by the apps usage Teams keeps on
    // the server, then by name; and "Add a new app" ("suggested").
    property var composeApps: []
    property var suggestedApps: []
    property bool composeAppsLoading: false
    property string addingApp: ""
    signal getMoreAppsRequested()
    signal appPermissionsRequested(string appId)
    /// An app's compose command was picked: the conversation opens its
    /// task module (action) or Teams' search panel (query).
    signal composeAppCommand(var app, var command, Item anchor)
    function loadComposeApps() {
        if (root.composeAppsLoading) return
        root.composeAppsLoading = true
        const here = JSON.stringify({ conversation: String(root.chatId || Backends.chat.currentChatId) })
        Backends.appHost.composeAppRequest("list", "compose-apps", here)
        Backends.appHost.composeAppRequest("suggested", "compose-apps-suggested", here)
    }
    // Add (a suggested app): installed for you, then its compose command
    // opens as an installed app's would.
    property var addAnchor: null
    function addSuggestedApp(app, anchor) {
        if (root.addingApp) return
        root.addingApp = app.id
        root.addingIn = root.chatId
        root.addAnchor = anchor
        Backends.appHost.composeAppRequest("add", "compose-apps-add", JSON.stringify({ appId: app.id }))
    }
    Connections {
        target: Backends.appHost
        function onComposeAppReply(id, json) {
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            if (id === "compose-apps-suggested") { if (r.apps) root.suggestedApps = r.apps; return }
            if (id === "compose-apps-add") {
                const added = root.addingApp
                root.addingApp = ""
                if (r.error) { root.showBanner(r.error, true, 3000); return }
                root.pendingOpen = added
                root.pendingOpenIn = root.addingIn
                root.composeAppsLoading = false
                root.loadComposeApps()
                return
            }
            if (id !== "compose-apps") return
            root.composeAppsLoading = false
            if (r.apps) {
                root.composeApps = r.apps
                // (Only in the chat it was added from: the app's card would
                // go into another chat's box, TASK-0956.)
                const open = root.pendingOpen && root.pendingOpenIn === root.chatId
                    ? r.apps.find(a => String(a.id).toLowerCase() === String(root.pendingOpen).toLowerCase()) : null
                root.pendingOpen = ""; root.pendingOpenIn = ""
                if (open) { plusFlyout.close(); root.openComposeApp(open, root.addAnchor) }
            }
        }
    }
    property string pendingOpen: ""
    /// The chat an app being added (addingApp, pendingOpen) was asked from.
    property string addingIn: ""
    property string pendingOpenIn: ""
    function openComposeApp(app, anchor) {
        // Teams records the use where its "+" order comes from (the apps
        // usage it shares with this account's other devices).
        Backends.appHost.composeAppRequest("usage", "compose-apps-usage", JSON.stringify({ appId: app.id }))
        const id = String(app.id).toLowerCase()
        root.composeApps = [app].concat(root.composeApps.filter(a => String(a.id).toLowerCase() !== id))
        const cmds = app.commands || []
        // One command: straight to it; several: Teams' list of them.
        if (cmds.length === 1) root.composeAppCommand(app, cmds[0], anchor)
        else root.composeAppCommand(app, null, anchor)
    }
    // Schedule message (measured on winpc 2026-11-10): 245.3 wide, radius
    // 4, shadow16, padding 16 / 12; "Send this message on" (14 #616161),
    // the date (filled, "Tuesday, November 10") and the time (filled, 48
    // half hours, earlier ones greyed today), 220 wide and 8 apart, then
    // Continue (brand, 31.3) and, for a scheduled message, "Cancel
    // scheduled time". It opens above what opened it, its end 8 past.
    Popup {
        id: schedulePopup
        onAboutToShow: scheduleInside.active = true
        property bool changing: false
        property date day: new Date()
        property int slot: 16
        parent: Overlay.overlay
        width: 245.3; padding: 0
        height: 186.7 + (changing ? 40.7 : 0)
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        function openFor(anchor, changing, atSend) {
            const at = new Date(root.scheduleAt > 0 ? root.scheduleAt : root.nextEight())
            day = new Date(at.getFullYear(), at.getMonth(), at.getDate())
            slot = at.getHours() * 2 + (at.getMinutes() >= 30 ? 1 : 0)
            schedulePopup.changing = changing
            const p = anchor.mapToItem(Overlay.overlay, anchor.width, 0)
            x = atSend ? Math.max(8, p.x - width) : root.replyPopups ? root.replyPopupX(anchor, width) : Math.min(Overlay.overlay.width - width - 8, p.x + 8 - width)
            y = Math.max(8, p.y - height - (root.replyPopups || atSend ? 0 : 4))
            open()
        }
        readonly property bool today: { const n = new Date(); return day.getFullYear() === n.getFullYear() && day.getMonth() === n.getMonth() && day.getDate() === n.getDate() }
        readonly property var slots: {
            const out = [], now = Date.now()
            for (let i = 0; i < 48; i++) {
                const t = new Date(day.getFullYear(), day.getMonth(), day.getDate(), Math.floor(i / 2), (i % 2) * 30)
                out.push({ label: root.th.time(t), disabled: t.getTime() <= now })
            }
            return out
        }
        readonly property real chosen: new Date(day.getFullYear(), day.getMonth(), day.getDate(), Math.floor(slot / 2), (slot % 2) * 30).getTime()
        // What it shows, made when it first opens (TASK-0492).
        Loader {
            id: scheduleInside
            active: false
            width: schedulePopup.availableWidth; height: schedulePopup.availableHeight
            sourceComponent: Component {
                Item {
                    width: schedulePopup.availableWidth; height: schedulePopup.availableHeight
                    Component.onCompleted: root.scheduleCancelItem = hcFill10
                Text { x: 12; y: 16.7; text: qsTr("Send this message on"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary }
                DatePickerField {
                    x: 12; y: 52; width: 220; height: 31.3
                    filled: true; format: "dddd, MMMM d"
                    date: schedulePopup.day
                    minDate: new Date()
                    // Up to 119 days ahead (120 with today), as Teams' picker
                    // (Teams web 2026-12-09: from Dec 9, Apr 7 the last).
                    maxDate: { const n = new Date(); return new Date(n.getFullYear(), n.getMonth(), n.getDate() + 119) }
                    onPicked: d => schedulePopup.day = new Date(d.getFullYear(), d.getMonth(), d.getDate())
                }
                OutlineDropdown {
                    x: 12; y: 91.3; width: 220; height: 32
                    filled: true
                    options: schedulePopup.slots
                    current: schedulePopup.slot
                    accessibleName: qsTr("Select time")
                    onPicked: i => schedulePopup.slot = i
                }
                Rectangle {
                    id: scheduleGo
                    readonly property bool usable: schedulePopup.chosen > Date.now()
                    x: 12; y: 139.3; width: 220; height: 31.3; radius: 4
                    color: !usable ? root.th.bgDisabled : goHover.hovered ? root.th.brandHover : root.th.brand
                    Text { anchors.centerIn: parent; text: qsTr("Continue"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(scheduleGo, scheduleGo.usable ? "white" : root.th.disabled) }
                    HoverHandler { id: goHover; cursorShape: scheduleGo.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    TapHandler { enabled: scheduleGo.usable; onTapped: { root.scheduleAt = schedulePopup.chosen; schedulePopup.close(); input.forceActiveFocus() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Continue")
                }
                Rectangle {
                    id: hcFill10
                    visible: schedulePopup.changing
                    x: 12; y: 178.7; width: 220; height: 31.3; radius: 4
                    color: cancelHover.hovered ? root.th.menuHover : root.th.surface
                    border.color: root.th.stroke; border.width: 0.67
                    Text { anchors.centerIn: parent; text: qsTr("Cancel scheduled time"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill10, root.th.text) }
                    HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.scheduleAt = 0; schedulePopup.close(); input.forceActiveFocus() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Cancel scheduled time")
                }
                }
            }
        }
    }
    function openScheduleForTest(anchor) { schedulePopup.openFor(anchor, root.scheduleAt > 0) }
    /// Test hooks: the "Select Send to deliver on…" row; the open
    /// schedule popup's "Cancel scheduled time".
    function scheduleRowForTest() { return scheduleRow }
    function cancelScheduleForTest() { return root.scheduleCancelItem }
    // (Its "Cancel scheduled time", made with the popup's inside.)
    property Item scheduleCancelItem: null
    // Delivery options (measured): 317.3 x 161.3; 48 px options with a 16 px
    // icon at (16, 18.3), the title 14/18.7 and description 12/16 at 40.7,
    // the selected one NeutralBackground1Hover with a checkmark at 284.
    Popup {
        id: deliveryPopup
        onAboutToShow: deliveryPopupInside.active = true
        property Item anchorItem: null
        parent: Overlay.overlay
        // (In an edit, measured 2026-11-23: Standard and Important only,
        // 217.3 x 113.3, right on top of the button from its left edge,
        // kept 16.7 inside the window.)
        width: root.editing ? 217.3 : 317.3; height: root.editing || !root.urgentOffered ? 113.3 : 161.3; padding: 0
        x: !anchorItem ? 0 : root.editing ? Math.min(Overlay.overlay.width - width - 16.7, anchorItem.mapToItem(Overlay.overlay, 0, 0).x)
            : root.replyPopups ? root.replyPopupX(anchorItem, width)
            : Math.min(Overlay.overlay.width - width - 8, anchorItem.mapToItem(Overlay.overlay, 0, 0).x + anchorItem.width - width + 50)
        y: anchorItem ? anchorItem.mapToItem(Overlay.overlay, 0, 0).y - height - (root.editing || root.replyPopups ? 0 : 8) : 0
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        // What it shows, made when it first opens (TASK-0492).
        Loader {
            id: deliveryPopupInside
            active: false
            width: deliveryPopup.availableWidth; height: deliveryPopup.availableHeight
            sourceComponent: Component {
                Item {
                    width: deliveryPopup.availableWidth; height: deliveryPopup.availableHeight
                Column {
                    x: 0.7; y: 8.7
                    Repeater {
                        model: [
                            { key: "", title: qsTr("Standard"), desc: qsTr("Message will be sent as usual"), icon: "chat-20", color: "", name: qsTr("Standard Message Delivery") },
                            { key: "high", title: qsTr("Important"), desc: qsTr("Message will be marked as important"), icon: "important-20", color: "#C4314B", name: qsTr("Mark message as important") },
                            { key: "urgent", title: qsTr("Urgent"), desc: root.urgentAllowed ? qsTr("Recipients notified every %1 min for %2 min", "", 1).arg(2).arg(20) : qsTr("Unavailable in chats with more than 20 people"), icon: "alert-urgent-20", color: "#C4314B", name: qsTr("Mark message as urgent and repeatedly notify recipients every %1 minutes for %2 minutes", "", 1).arg(2).arg(20) }
                        ].filter(o => (!root.editing && root.urgentOffered) || o.key !== "urgent")
                        Rectangle {
                            id: opt
                            required property var modelData
                            readonly property bool selected: root.importance === modelData.key
                            readonly property bool enabledNow: modelData.key !== "urgent" || root.urgentAllowed
                            width: deliveryPopup.width - 1.3; height: 48
                            color: selected || (optHover.hovered && enabledNow) ? root.th.menuHover : "transparent"
                            FluentIcon {
                                x: opt.modelData.key === "urgent" ? 20 : 16; y: 16; size: 16
                                name: opt.modelData.icon
                                color: root.th.onFill(opt, !opt.enabledNow ? root.th.disabled : opt.modelData.color || root.th.text)
                            }
                            Text { x: opt.modelData.key === "urgent" ? 44.7 : 40.7; y: 6.6; textFormat: Text.PlainText; text: opt.modelData.title; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(opt, opt.enabledNow ? root.th.text : root.th.disabled) }
                            Text { x: opt.modelData.key === "urgent" ? 44.7 : 40.7; y: 25.3; textFormat: Text.PlainText; text: opt.modelData.desc; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(opt, opt.enabledNow ? root.th.text : root.th.disabled) }
                            FluentIcon { visible: opt.selected; x: deliveryPopup.width - 33.3; y: 16; name: "checkmark-20"; size: 16; color: root.th.onFill(opt, root.th.text) }
                            HoverHandler { id: optHover; cursorShape: opt.enabledNow ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            TapHandler { enabled: opt.enabledNow; onTapped: { root.importance = opt.modelData.key; deliveryPopup.close(); input.forceActiveFocus() } }
                            Accessible.role: Accessible.ListItem
                            Accessible.name: modelData.name
                            Accessible.selected: selected
                        }
                    }
                }
                }
            }
        }
    }
    // @mentions (930187, measured): typing "@" at a word start opens Teams'
    // picker over the caret; picking inserts the name, each word its own
    // mention token in BrandForeground1, then a space.
    property int mentionAt: -1
    property string mentionQuery: ""
    /// The query the directory was last searched for (until the picker
    /// goes).
    property string mentionAsked: ""
    onMentionAtChanged: if (mentionAt < 0) mentionAsked = ""
    Timer {
        id: mentionSearch
        interval: 150
        onTriggered: {
            const q = root.mentionQuery.trim()
            if (root.mentionAt < 0 || q.length < 2 || q === root.mentionAsked) return
            root.mentionAsked = q
            Backends.chat.searchPeople(q)
        }
    }
    // Teams 26304's rule for the @ query (AtMentionsExtension and the
    // compose Autocomplete, read from its bundles and checked on winpc,
    // TASK-0430; mention_query.mjs, shared with the status-note editor):
    // - an "@" at a word start (after the line start or a space, maybe
    //   behind punctuation such as "(") opens the picker while it is in the
    //   last 4 words before the caret (the extension's prevWordLookup);
    // - while the picker is open it follows what is typed, any length;
    // - once "@" and the query are over 12 characters or hold more than 2
    //   space-separated parts (maxAddPeopleSearchQueryLength,
    //   maxAddPeopleSearchQuerySpacesNumber) while only the fixed rows
    //   match (Everyone, Add agent, Add someone, Share), its add-people mode
    //   goes off: from then on the picker closes whenever only those match.
    // Before that a list of only fixed rows stays open, even Share alone
    // ("@d" in a 1:1 chat or a channel: Teams' providers always add Share,
    // and only add-people mode hides it; winpc, TASK-0437).
    property bool mentionOff: false
    property string mentionOffValue: ""
    function mentionFixedOnly(rows) {
        return rows.every(r => r.everyone || r.kind === "add" || r.kind === "agent" || r.kind === "share")
    }
    function checkMention() {
        const pos = input.cursorPosition
        const before = input.getText(0, pos)
        if (root.botMenu) {
            // A picked bot's commands that start with what's typed after
            // its mention (Teams keeps the menu while some match; then it
            // is gone for good, winpc and Teams web 2026-12-01). What's
            // typed is counted from the word joiner after the mention, the
            // nearest one before the caret: deleting the mention keeps the
            // joiner, so the menu stays, as Teams' does; deleting past it
            // ends the menu (winpc 2026-12-02, TASK-0445). (It's that
            // joiner while as many joiners come before the caret as did
            // when the bot was picked.)
            const m = root.botMenu
            const q = (before.match(/\u2060/g) || []).length === m.joiners ? before.slice(before.lastIndexOf("\u2060") + 1) : null
            if (q !== null && !/[\n\u2029]/.test(q) && root.botCommandRows(q).length) {
                root.botQuery = q.replace(/\u00a0/g, " ")
                if (!mentionPicker.opened) mentionPicker.open()
                mentionPicker.current = 0
                return
            }
            root.botMenu = null
            if (mentionPicker.opened) mentionPicker.close()
        }
        const found = MentionQuery.find(before, mentionPicker.opened ? mentionAt : -1)
        if (!found) { mentionAt = -1; mentionHiddenByOff = false; mentionAsked = ""; mentionSearch.stop(); if (mentionPicker.opened) mentionPicker.close(); return }
        const at = found.at, q = found.query
        if (!found.following && !MentionQuery.pastAddPeopleLimit("@" + q)) mentionOff = false
        const changed = at !== mentionAt || q !== mentionQuery
        mentionAt = at; mentionQuery = q
        // The directory is searched once per query, after a pause in the
        // typing (a key moves the caret too: both used to search, twice
        // per key; TASK-0484).
        if (q.trim().length >= 2 && root.mentionDirectory && q.trim() !== mentionAsked) mentionSearch.restart()
        if ((root.mentionRoster || root.mentionChat) && (changed || !rosterAsk.running)) rosterAsk.restart()
        showMentionRows()
        mentionPicker.current = 0
    }
    /// Whether add-people mode, or an empty list, closed the picker (it
    /// opens again when a search answer brings a match).
    property bool mentionHiddenByOff: false
    /// Opens or closes the picker for the rows that match the query now:
    /// after each key, and again when the roster's or the directory's
    /// answer arrives.
    function showMentionRows() {
        const value = "@" + mentionQuery
        const fixedOnly = mentionFixedOnly(mentionPicker.people)
        // (Add-people mode takes effect from the next key: checkMention
        // runs again for the cursor move of the same key.)
        if (mentionOff && fixedOnly && value !== mentionOffValue) {
            mentionHiddenByOff = true
            if (mentionPicker.opened) mentionPicker.close()
            return
        }
        // Only an answer for this query counts as "nothing matches".
        const pending = !!root.mentionRoster && root.rosterFound.key !== root.rosterKey
        if (!mentionOff && !pending && MentionQuery.pastAddPeopleLimit(value) && fixedOnly) { mentionOff = true; mentionOffValue = value }
        // Nothing to list (a chat without Share, TASK-0440): Teams'
        // Autocomplete closes an empty list; an answer that brings a row
        // opens it again.
        if (mentionPicker.people.length === 0) {
            mentionHiddenByOff = true
            if (mentionPicker.opened) mentionPicker.close()
            return
        }
        mentionHiddenByOff = false
        if (!mentionPicker.opened) mentionPicker.open()
    }
    onRosterFoundChanged: if (mentionAt >= 0 && (mentionPicker.opened || mentionHiddenByOff)) showMentionRows()
    onTeamBotsChanged: if (mentionAt >= 0 && !botMenu && (mentionPicker.opened || mentionHiddenByOff)) showMentionRows()
    Connections {
        target: Backends.chat
        enabled: root.mentionDirectory && root.mentionAt >= 0 && (mentionPicker.opened || root.mentionHiddenByOff)
        function onPeopleJsonChanged() { root.showMentionRows() }
    }
    /// The mention link a character of the box is in ("" for none).
    function mentionHrefAt(i) {
        if (i < 0 || i >= input.length) return ""
        const m = input.getFormattedText(i, i + 1).match(/<a href="(mention[^"]*)"/)
        return m ? m[1] : ""
    }
    /// Backspace right after a picked mention (Teams 26304's editor, winpc
    /// 2026-12-02, TASK-0446): it removes the mention's last whole word
    /// and the space before it, so a person, team, channel, tag or bot
    /// goes a word at a time and never leaves part of a word as a
    /// mention (MentionQuery.mentionBackspace). The word joiner after
    /// any other pick goes with its last word (TASK-0449); the one after a
    /// bot stays (the bot's command menu
    /// keeps to it, TASK-0445); Backspace there with nothing before the
    /// joiner does nothing while the menu is open (the joiner goes once
    /// it's closed), and with text before it deletes that character with
    /// the joiner, as Teams does. True when it handled the key; false
    /// leaves it to the box (then the joiner is already gone and the key
    /// deletes the character before it as usual: a whole emoji, not half
    /// of one).
    function backspaceMention() {
        if (input.selectionStart !== input.selectionEnd) return false
        const pos = input.cursorPosition
        let k = pos
        while (k > 0 && input.getText(k - 1, k) === "\u2060") k--
        const href = k > 0 ? mentionHrefAt(k - 1) : ""
        if (!href) {
            if (k === pos) return false
            if (k > 0) { input.remove(k, pos); return false }
            if (!root.botMenu) input.remove(0, pos)
            return true
        }
        // (The joiner after a person, team, channel, tag or Everyone goes
        // with the pick's last word; a bot's stays.)
        const bot = href.indexOf("mention-bot:") === 0 || href.indexOf("mention:28:") === 0
        const cut = MentionQuery.mentionBackspace(i => input.getText(i, i + 1), mentionHrefAt, k, pos, input.length, bot)
        input.remove(cut.from, cut.to)
        return true
    }
    /// Team, channel, tag and person picks made in this box (each pick's
    /// links say which one they came from).
    property int mentionPicks: 0
    /// What follows a picked person, team, channel, tag, Everyone or bot:
    /// no space, as Teams 26304's editor leaves the caret right after the
    /// mention with only its word joiners there (winpc 2026-12-02,
    /// TASK-0449: the compose and reply boxes and the status note), so a
    /// typed space is the only one. One joiner here: what's typed after it
    /// is plain text, not the mention's. It isn't sent (Teams sends
    /// "…</readonly></p>" for a message ending in a mention).
    readonly property string afterPick: "&#x2060;"
    function insertMention(person) {
        if (person.kind === "command" && person.settings) {
            // Teams' Settings (TASK-0436): nothing goes in the box (the
            // unified menu's TRIGGER_BROWSER_HANDLER); the bot's
            // configuration opens.
            const bot = root.botMenu
            root.botMenu = null
            mentionPicker.close()
            if (bot) root.botSettingsRequested(bot, root.botThread)
            return
        }
        if (person.kind === "command") {
            // A bot's command: " <title> " at the caret, after what was
            // typed (Teams' bot input menu: `${title} ` with a space before
            // while the bot is picked, winpc 2026-12-01). The space before
            // is a plain one and the one after a no-break space, as Teams'
            // editor holds them ("He Help&nbsp;", winpc 2026-12-02,
            // TASK-0444).
            const pos = input.cursorPosition
            root.botMenu = null
            mentionPicker.close()
            // (HTML drops a leading space unless it is kept as written.)
            input.insert(pos, "<span style=\"white-space:pre\"> </span>" + escapeHtml(person.name) + "&nbsp;")
            input.cursorPosition = pos + String(person.name).length + 2
            input.forceActiveFocus()
            return
        }
        if (mentionAt < 0) return
        if (person.kind === "add" || person.kind === "agent") {
            // The "@" and what follows it go; Teams' dialog opens.
            input.remove(mentionAt, Math.max(mentionAt, input.cursorPosition))
            mentionAt = -1; mentionPicker.close()
            if (person.kind === "agent") root.addAgentRequested(); else root.addPeopleRequested()
            return
        }
        if (person.kind === "share") {
            // Teams' "Share someone's contact info": the "@" and what
            // follows it go; the dialog puts the cards in.
            shareAt = mentionAt; shareEnd = input.cursorPosition
            mentionAt = -1; mentionPicker.close()
            shareContact.start()
            return
        }
        if (person.kind === "team" || person.kind === "channel" || person.kind === "tag") {
            // One mention per word, as Teams' editor puts a team, channel
            // or tag (TASK-0428). Each link carries this pick ("#…"), so
            // its words go out as Teams sends them: one mention in one
            // read-only wrapper.
            const at1 = mentionAt, end1 = input.cursorPosition
            mentionAt = -1; mentionPicker.close()
            const pick = Date.now().toString(36) + "-" + (++root.mentionPicks)
            const parts = String(person.name || "").split(/\s+/).filter(w => w)
            const link = 'href="' + root.th.esc('mention-' + person.kind + ':' + person.mri + '#' + pick) + '" style="color:' + root.th.brandForeground1 + '; text-decoration:none"'
            input.remove(at1, end1)
            input.insert(at1, parts.map(w => '<a ' + link + '>' + escapeHtml(w) + '</a>').join("&nbsp;") + root.afterPick)
            input.cursorPosition = at1 + parts.join(" ").length + 1
            input.forceActiveFocus()
            return
        }
        if (person.everyone) {
            if (!root.everyoneAllowed) return
            // Teams: past 50 others, "# people will be notified".
            if (root.everyoneOthers > 50)
                root.showBanner(qsTr("%n people will be notified", "", root.everyoneOthers), true, 3000, false)
            const at0 = mentionAt, end0 = input.cursorPosition
            mentionAt = -1; mentionPicker.close()
            input.remove(at0, end0)
            input.insert(at0, root.memberCount > 2 ? '<a href="' + root.th.esc('mention-everyone:' + root.everyoneId) + '" style="color:' + root.th.brandForeground1 + '; text-decoration:none">Everyone</a>' + root.afterPick : "Everyone")
            input.cursorPosition = at0 + (root.memberCount > 2 ? 9 : 8)
            input.forceActiveFocus()
            return
        }
        // (A bot's name stays one mention, as a suggested action gives it.)
        const words = person.whole ? [String(person.name || "")] : String(person.name || "").split(/\s+/).filter(w => w)
        const style = 'style="color:' + root.th.brandForeground1 + '; text-decoration:none"'
        // A bot with its app goes as Teams' bot mention (mentionType "bot"
        // and the app id: a Channel Agent answers only those).
        const isBot = String(person.mri).indexOf("28:") === 0
        // A person's words carry their pick ("#…"), so they go out as Teams
        // 26304 sends a person: one mention in its read-only wrapper
        // (TASK-0435). (Bots stay as they were.)
        const target = isBot && person.appId ? "mention-bot:" + person.mri + "|" + person.appId
            : "mention:" + person.mri + (isBot || person.whole ? "" : "#" + Date.now().toString(36) + "-" + (++root.mentionPicks))
        // A bot picked from the list opens its command menu (TASK-0427).
        const bot = person.kind === "bot"
        const html = words.map(w => '<a href="' + root.th.esc(target) + '" ' + style + '>' + escapeHtml(w) + '</a>').join("&nbsp;") + root.afterPick
        const at = mentionAt, end = input.cursorPosition
        mentionAt = -1
        mentionPicker.close()
        input.remove(at, end)
        input.insert(at, html)
        input.cursorPosition = at + words.join(" ").length + 1
        mentionPicker.close()
        input.forceActiveFocus()
        if (bot && BotMenu.opens(person, root.botConfigEnabled)) {
            root.botMenu = { mri: person.mri, appId: person.appId, at: input.cursorPosition, commands: person.commands || [],
                             name: person.name || "", icon: person.icon || "", configuration: person.configuration || null,
                             joiners: (input.getText(0, input.cursorPosition).match(/\u2060/g) || []).length }
            root.checkMention()
        }
    }
    Popup {
        id: mentionPicker
        parent: Overlay.overlay
        // As wide as its longest row, 300 to 500 (Teams' list on winpc,
        // 2026-12-01: a bot's long description makes it 500 and wraps).
        // (A bot's command has no picture: its text is 20 in and 28 short
        // of the row's end, Teams web 2026-12-01.)
        width: Math.min(500, Math.max(300, Math.ceil(people.reduce((w, p) => Math.max(w, (p.kind === "command" ? 49.3 : 88.6) + Math.max(pickName.advanceWidth((p.name || "") + root.personPostfix(p)), pickLine.advanceWidth(p.mail || ""))), 0))))
        padding: 0
        // Closing it ends a bot's command menu.
        onClosed: root.botMenu = null
        FontMetrics { id: pickName; font.family: root.th.font; font.pixelSize: 14 }
        FontMetrics { id: pickLine; font.family: root.th.font; font.pixelSize: 12 }
        height: Math.min(310.3, 43.2 + rowsCol.height + 8)
        closePolicy: Popup.CloseOnPressOutside
        focus: false
        property int current: 0
        readonly property var people: {
            // A picked bot's commands (TASK-0427).
            if (root.botMenu) return root.botCommandRows(root.botQuery)
            // No @ query: no rows (they were made for every chat's roster on
            // every chat switch, the picker closed; TASK-0484).
            if (root.mentionAt < 0) return []
            const q = root.mentionQuery.trim().toLowerCase()
            // A chat's members as Teams' searchUsersByConversation finds
            // them: where a word of the name or address starts, at most 5
            // (TASK-0441).
            const fromRoster = root.mentionChannel
                ? root.mentionables.filter(p => !q || (p.name || "").toLowerCase().split(/\s+/).some(w => w.startsWith(q)) || (p.name || "").toLowerCase().startsWith(q) || (p.mail || "").toLowerCase().startsWith(q))
                : MentionQuery.chatMembers(root.mentionables, root.mentionQuery)
            const found = q.length >= 2 && root.mentionDirectory ? (Backends.chat.peopleJson ? JSON.parse(Backends.chat.peopleJson) : []).map(p => ({ mri: Mri.work(p.id), name: p.name, mail: p.mail || p.email || "" })) : []
            // A channel's people (its roster thread's): the answer for what
            // is typed, or, while that is on its way, the last answer's
            // people who still match (only an answer for this roster: the
            // box may have moved to another team's channel).
            const matches = p => !q || (p.name || "").toLowerCase().split(/\s+/).some(w => w.startsWith(q)) || (p.name || "").toLowerCase().startsWith(q) || (p.mail || "").toLowerCase().startsWith(q)
            const last = root.rosterFound
            const fromChannel = !root.mentionRoster || last.key.indexOf(root.mentionRoster + "|") !== 0 ? []
                : last.key === root.rosterKey ? last.people : last.people.filter(matches)
            const out = []
            // Once a name is typed a chat's Copilot goes first, then its
            // people and its other bots; for an @ alone the people go first
            // (Teams' getChatMentionResults order, 930187 `B`; winpc
            // 2026-12-01, TASK-0441).
            const chatBots = root.teamMention ? [] : root.botRows(q)
            if (q) for (const b of chatBots) if (b.copilot) out.push(b)
            // Teams lists the people first, then the team, the channel and
            // tags (MentionsManager: users, teamsAndChannels, tags).
            for (const p of fromRoster) out.push(p)
            for (const p of fromChannel) if (!out.some(o => o.mri === p.mri)) out.push(p)
            for (const p of found) if (!out.some(o => o.mri === p.mri)) out.push(p)
            // The team, General and the team's channels (Teams'
            // getChannelsAndTeams, TASK-0416).
            for (const r of root.teamsAndChannels(q)) out.push(r)
            // Tags ("1 person", "N people") and Team Owners ("Automatic
            // group"), TASK-0422.
            for (const g of root.tagRows(q)) out.push(g)
            // A chat's bots that match follow its people (Teams'
            // getChatMentionResults, TASK-0427).
            for (const b of chatBots) if (!q || !b.copilot) out.push(b)
            // Everyone: offered up to Teams' limit, shown disabled past it,
            // whatever is typed (Teams' getChatMentionResults adds it
            // without matching the query; winpc, group and meeting chats,
            // TASK-0437).
            if (root.everyoneId)
                out.push({ everyone: true, name: qsTr("Everyone"), mail: qsTr("Notify everyone in the chat"), disabled: !root.everyoneAllowed })
            // Then the team's bots that match (Teams' bots follow the
            // mentions, before Share).
            const rows = out.slice(0, 20).concat(root.teamMention ? root.botRows(q) : [])
            // (Only before a name is typed: Teams' channel and chat
            // providers add it for an @ alone, winpc 2026-12-01.)
            if (root.canAddAgent && !q) rows.push({ kind: "agent", name: root.channelMention || root.mentionChannel ? qsTr("Add agent to the channel") : qsTr("Add agent to the chat"), mail: "" })
            if (root.canAddPeople) rows.push({ kind: "add", name: qsTr("Add someone to the chat"), mail: "" })
            // Last (Teams): share someone's contact card.
            if (root.canShareContact) rows.push({ kind: "share", name: qsTr("Share someone\u2019s contact info"), mail: "" })
            return rows
        }
        function move(d) { if (people.length) current = (current + d + people.length) % people.length }
        function pick() { if (people.length) { const p = people[Math.max(0, Math.min(current, people.length - 1))]; if (!p.disabled) root.insertMention(p) } else close() }
        readonly property rect caret: input.cursorRectangle
        // (A bot's commands open at the caret, as Teams' do.)
        readonly property int anchorAt: root.botMenu ? input.cursorPosition : Math.max(0, root.mentionAt)
        x: { const p = input.mapToItem(Overlay.overlay, input.positionToRectangle(anchorAt).x, 0); return Math.min(Overlay.overlay.width - width - 8, Math.max(8, p.x)) }
        y: { const p = input.mapToItem(Overlay.overlay, 0, input.positionToRectangle(anchorAt).y); return Math.max(8, p.y - height - 1) }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Text {
            x: 20.7; y: 10.7; height: 20; verticalAlignment: Text.AlignVCenter
            text: qsTr("Suggestions")
            font.family: root.th.font; font.pixelSize: 14; color: root.th.textStrong
        }
        // Past the popup's height the rows scroll inside it, as Teams' list
        // does (a team's channels and tags make it longer than six rows),
        // keeping the picked row in view.
        Flickable {
            id: rowsFlick
            x: 0; y: 43.2
            width: mentionPicker.width; height: mentionPicker.height - y - 8
            contentHeight: rowsCol.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: rowsFlick.contentHeight > rowsFlick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
            Connections {
                target: mentionPicker
                function onCurrentChanged() {
                    // (Rows aren't all one height: a bot's description wraps.)
                    const it = pickRows.itemAt(mentionPicker.current)
                    const top = it ? it.y : mentionPicker.current * 52.3, bottom = top + (it ? it.height + 5 : 52.3)
                    if (top < rowsFlick.contentY) rowsFlick.contentY = top
                    else if (bottom > rowsFlick.contentY + rowsFlick.height) rowsFlick.contentY = bottom - rowsFlick.height
                }
                function onPeopleChanged() { rowsFlick.contentY = 0 }
            }
        Column {
            id: rowsCol
            // Rows sit 5 apart (measured on winpc, 2026-11-09).
            x: 0.7; y: 0; spacing: 5
            Repeater {
                id: pickRows
                model: mentionPicker.people
                Rectangle {
                    id: prow
                    required property var modelData
                    required property int index
                    readonly property bool action: modelData.kind === "share" || modelData.kind === "add" || modelData.kind === "agent"
                    // (A bot's description wraps: 16 more for each line,
                    // as Teams' 63.3 tall SurveyMonkey row.)
                    width: mentionPicker.width - 1.3
                    // (A bot's command: 48 tall, Teams web 2026-12-01.)
                    readonly property bool command: modelData.kind === "command"
                    height: modelData.kind === "share" || modelData.kind === "agent" || modelData.everyone ? 49.3 : modelData.kind === "add" ? 48.7 : (command ? 48 : 47.3) + (secondLine.wraps ? 16 * Math.max(0, secondLine.lineCount - 1) : 0)
                    color: index === mentionPicker.current ? root.th.pick("#E6E6E6", "#3D3D3D", "#1AEBFF") : prowHover.hovered ? root.th.menuHover : "transparent"
                    Avatar { visible: !prow.modelData.everyone && !prow.modelData.kind; x: 19.6; y: 7.6; size: 32; name: prow.modelData.name; photoId: prow.modelData.mri || "" }
                    // A team or channel: the team's picture, a 4 px square.
                    Avatar {
                        visible: prow.modelData.kind === "team" || prow.modelData.kind === "channel"
                        x: 19.6; y: 7.6; size: 32; square: true
                        readonly property string team: root.teamMention ? root.teamMention.name : ""
                        name: team
                        initialsText: team.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
                        photoId: prow.modelData.photoId ? "team:" + prow.modelData.photoId : ""
                    }
                    // A tag: the tag icon on a 32 px lavender circle.
                    Rectangle {
                        visible: prow.modelData.kind === "tag" && !prow.modelData.owners
                        x: 19.6; y: 7.6; width: 32; height: 32; radius: 16
                        color: root.th.pick("#C5CBFA", "#3D3E78", "#FFFFFF")
                        FluentIcon { anchors.centerIn: parent; name: "tag-20"; size: 20; color: root.th.pick("#444791", "#C5CBFA", "#FFFFFF") }
                    }
                    // Team Owners: Teams' braces icon (20, NeutralForeground3)
                    // on a 32 px NeutralBackground4 circle (winpc 2026-12-01).
                    Rectangle {
                        visible: !!prow.modelData.owners
                        x: 19.6; y: 7.6; width: 32; height: 32; radius: 16
                        color: root.th.pick("#F0F0F0", "#0A0A0A", "#000000")
                        border.color: root.th.highContrast ? "#FFFFFF" : "transparent"; border.width: root.th.highContrast ? 1 : 0
                        FluentIcon { anchors.centerIn: parent; name: "braces-20"; size: 20; color: root.th.pick("#616161", "#ADADAD", "#FFFFFF") }
                    }
                    // A bot: its app's picture in Teams' squircle (the 32 px
                    // <img> with radius 50% and a superellipse corner shape,
                    // #FAFAFA behind), centred on the row.
                    AppIcon {
                        visible: prow.modelData.kind === "bot"
                        x: 19.6; y: (prow.height - 32) / 2; width: 32; height: 32
                        source: prow.modelData.icon || ""
                    }
                    FluentIcon { visible: !!prow.modelData.everyone; x: 25.6; y: 13.6; name: "people-20"; size: 20; color: root.th.onFill(prow, prow.modelData.disabled ? root.th.disabled : root.th.textStrong) }
                    // Past the limit: Teams' tooltip.
                    ToolTip.visible: !!prow.modelData.disabled && prowHover.hovered; ToolTip.delay: 300
                    ToolTip.text: qsTr("Not available for chats over 1,000 users.")
                    // Share someone's contact info: the contact card icon (20).
                    FluentIcon { visible: prow.modelData.kind === "share"; x: 19.6; y: 14.6; name: "contact-card-20"; size: 20; color: root.th.onFill(prow, root.th.textStrong) }
                    // Add agent: bot-add (20).
                    FluentIcon { visible: prow.modelData.kind === "agent"; x: 19.6; y: 14.6; name: "bot-add-20"; size: 20; color: root.th.onFill(prow, root.th.textStrong) }
                    // Add someone to the chat: person-add (20).
                    FluentIcon { visible: prow.modelData.kind === "add"; x: 19.6; y: 14.3; name: "people-add-20"; size: 20; color: root.th.onFill(prow, root.th.textStrong) }
                    // The typed part in bold (Teams).
                    // (Text 27.7 short of the row's end, as Teams' 211.3 of
                    // a 298.7 row.)
                    // (A bot's command: 20 in and 28 short of the end, what's
                    // typed after the bot in bold.)
                    Text { x: prow.command ? 20 : prow.action ? 59 : 59.6; y: prow.command ? 6 : prow.action ? 14.5 : 5.6; height: 20; verticalAlignment: Text.AlignVCenter; width: prow.width - (prow.command ? 48 : 87.3); elide: Text.ElideRight; textFormat: prow.action ? Text.PlainText : Text.StyledText; text: prow.action ? prow.modelData.name : root.boldMatch(prow.modelData.name, prow.command ? root.botQuery : root.mentionQuery.trim()) + root.personPostfix(prow.modelData); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(prow, prow.modelData.disabled ? root.th.disabled : root.th.text) }
                    Text {
                        id: secondLine
                        readonly property bool wraps: prow.modelData.kind === "bot" || prow.command
                        visible: !!prow.modelData.mail; x: prow.command ? 20 : 59.6; y: prow.command ? 26 : 25.6; width: prow.width - (prow.command ? 48 : 87.3)
                        height: wraps ? implicitHeight : 16; lineHeight: 16; lineHeightMode: Text.FixedHeight
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: wraps ? Text.Wrap : Text.NoWrap; elide: wraps ? Text.ElideNone : Text.ElideRight
                        textFormat: Text.PlainText
                        text: prow.modelData.mail || ""; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(prow, prow.modelData.disabled ? root.th.disabled : root.th.text)
                    }
                    HoverHandler { id: prowHover; cursorShape: prow.modelData.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor }
                    TapHandler { enabled: !prow.modelData.disabled; onTapped: root.insertMention(prow.modelData) }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: modelData.name + (modelData.mail ? " " + modelData.mail : "")
                    Accessible.selected: index === mentionPicker.current
                }
            }
        }
        }
    }
    // `name` with the first place `q` matches bold: where a word starts,
    // after any character that isn't a letter (Teams' search regex, so
    // "team" is bold in "Microsoft Teams" and "Team Owners").
    function boldMatch(name, q) {
        const n = String(name || "")
        if (!q) return escapeHtml(n)
        const lower = n.toLowerCase(), ql = q.toLowerCase()
        let i = lower.indexOf(ql)
        while (i > 0 && isLetter(n[i - 1])) i = lower.indexOf(ql, i + 1)
        if (i < 0) return escapeHtml(n)
        return escapeHtml(n.slice(0, i)) + "<b>" + escapeHtml(n.slice(i, i + q.length)) + "</b>" + escapeHtml(n.slice(i + q.length))
    }
    // Share someone's contact info: where the "@" was, and the dialog.
    property int shareAt: -1
    property int shareEnd: -1
    ShareContactDialog {
        id: shareContact
        onAccepted: people => {
            const at = root.shareAt, end = root.shareEnd
            if (at < 0) return
            input.remove(at, Math.max(at, Math.min(end, input.length)))
            const style = 'style="color:' + root.th.brandForeground1 + '; text-decoration:none"'
            const icon = Qt.resolvedUrl("../assets/icons/contact-card-inline-" + (root.th.dark ? "dark" : "light") + ".svg")
            const html = people.map(p => '<img src="' + icon + '" width="20" height="20"><a href="' + root.th.esc('mention-contact:' + p.mri) + '" ' + style + '>' + root.escapeHtml(p.name) + '</a>&nbsp;').join("")
            input.insert(at, html)
            input.cursorPosition = at + people.reduce((n, p) => n + 1 + p.name.length + 1, 0)
            root.shareAt = -1
            input.forceActiveFocus()
        }
        onClosed: input.forceActiveFocus()
    }
    function shareContactForTest() { return shareContact }
    function formatBarForTest() { return formatBar }
    // Type a line and format all of it (the formatting bar on a selection).
    function formatLineForTest(text, op, arg) {
        if (input.length > 0) rich.apply(input.length, input.length, "newblock", "")
        const a = input.length
        input.insert(a, escapeHtml(text))
        input.select(a, input.length)
        if (op) format(op, arg)
        input.cursorPosition = input.length
    }
    function pickShareForTest() { insertMention({ kind: "share" }) }
    // Tables: insert one, fill its cells in order (Tab between them), run a
    // row/column/table op, read the export.
    function tableForTest(cols, rows) { root.formatting = true; format("table", cols + "x" + rows) }
    function tableFillForTest(texts) {
        refreshRichState()
        for (let i = 0; i < texts.length; i++) {
            input.insert(input.cursorPosition, escapeHtml(texts[i]))
            refreshRichState()
            if (i < texts.length - 1 && richState.nextCell >= 0) input.cursorPosition = richState.nextCell
        }
        refreshRichState()
    }
    function tableOpForTest(op) { format(op, "") }
    function exportForTest() { return rich.exportHtml() }
    /// The harness: the box's suggestion lists and pending formats
    /// (TASK-0617/0618).
    function suggestForTest() {
        return { emoji: emojiSuggest.opened ? emojiSuggest.rows.map(r => r.id + " " + r.label) : [],
                 slash: slashSuggest.opened ? slashSuggest.rows.map(r => r.name) : [], slashOpen: slashSuggest.opened, slashHeader: slashSuggest.header,
                 gotoPill: slashGoto, gotoRows: gotoRows.length, caret: caretFmt ? caretFmt.ops : null,
                 selection: input.selectedText, link: false, enterKey: enterKey }
    }
    function richForTest() { return rich }
    /// Insert a mention at the cursor, as if picked after an "@".
    function insertMentionOf(person) {
        mentionAt = input.cursorPosition
        insertMention(person)
    }
    /// Make this collaborative on the box's first code block (as its
    /// menu item), and what happened: {loop, itemId, pending, text}.
    function collabForTest(go) {
        const r = root.richRegions.find(x => x.kind === "code")
        if (go && r) makeCollaborative(r)
        return { region: !!r, loop: !!root.loop, itemId: root.loop ? root.loop.itemId || "" : "", name: root.loop && root.loop.code ? "code" : "", pending: !!collabCode, text: input.getText(0, input.length) }
    }
    function discardLoopForTest() { discardLoop() }
    function clearForTest() { emptyBox(); mentionAt = -1; botMenu = null; mentionPicker.close() }
    function mentionForTest(text) { input.insert(input.cursorPosition, text); input.cursorPosition = input.length }
    function pickMentionForTest(n) { mentionPicker.current = n || 0; mentionPicker.pick() }
    function cursorForTest(p) { input.cursorPosition = p }
    function mentionPickerForTest() { return mentionPicker }
    /// The @ picker's rows as shown ("kind: name / second line"), [] closed.
    function mentionRowsForTest() {
        return mentionPicker.opened ? mentionPicker.people.map(p => (p.kind || (p.everyone ? "everyone" : "person")) + ": " + p.name + (p.mail ? " / " + p.mail : "")) : []
    }

    function deliveryForTest() { deliveryPopup.anchorItem = sideTools; deliveryPopup.open() }
    function plusForTest() {
        const find = it => {
            for (var c of it.children) {
                if (c.visible && c.modelData && c.modelData.id === "message-extension-flyout-command") return c
                var f = find(c)
                if (f) return f
            }
            return null
        }
        plusFlyout.anchorItem = find(root) || sideTools; plusFlyout.open()
    }
    function closePlusForTest() { plusFlyout.close() }

    // Teams' "Discard draft" (messagedraft-discard-dialog): 600 x 156,
    // radius 8; the title 20/28 semibold at 24.7, Close, the text at 62,
    // Cancel and Discard (96 x 31.3) at y 100.
    Popup {
        id: discardDialog
        parent: Overlay.overlay
        modal: true; focus: true
        width: 600; height: 156; padding: 0
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }
        Text { x: 24.7; y: 24.7; height: 28; verticalAlignment: Text.AlignVCenter; text: qsTr("Discard draft"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text }
        Rectangle {
            id: hcFill11
            x: 543.3; y: 24.7; width: 32; height: 31.3; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill11, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: discardDialog.close() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close")
        }
        Text { x: 22.7; y: 62; height: 32; verticalAlignment: Text.AlignVCenter; text: qsTr("You can discard your draft or cancel to keep editing"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
        Row {
            x: 375.3; y: 100; spacing: 8
            Rectangle {
                id: hcFill12
                width: 96; height: 31.3; radius: 4
                color: dCancelHover.hovered ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill12, root.th.text) }
                HoverHandler { id: dCancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { discardDialog.close(); input.forceActiveFocus() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Cancel")
            }
            Rectangle {
                id: hcFill13
                width: 96; height: 31.3; radius: 4
                color: discardHover.hovered ? root.th.brandHover : root.th.brandFill
                Text { anchors.centerIn: parent; text: qsTr("Discard"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill13, "white") }
                HoverHandler { id: discardHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { discardDialog.close(); root.formatting = false; root.emptyBox(); if (root.post) root.resetPost(); root.cancelled() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Discard")
            }
        }
    }
    // Teams' RoamingDraftConflictDialog ("View draft" on the conflict
    // banner): "Saved draft" with Close, "Saved on {date}", the other
    // device's draft, then Discard and "Use this version". Teams' code gives
    // its parts and strings; it can't be opened on this tenant (drafts don't
    // roam there), so the frame is the Discard draft dialog's.
    /// {text, editHtml, time} of the other device's draft.
    property var conflictDraft: null
    signal conflictResolved(bool useIt)
    function viewConflict() { if (conflictDraft) conflictDialog.open() }
    Popup {
        id: conflictDialog
        onAboutToShow: conflictInside.active = true
        parent: Overlay.overlay
        modal: true; focus: true
        width: 600; height: Math.min(480, bodyBottom + 24 + 31.3 + 24); padding: 0
        // Where its text ends, once what it shows is made.
        property real bodyBottom: 0
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }
        // What it shows, made when it first opens (TASK-0492).
        Loader {
            id: conflictInside
            active: false
            width: conflictDialog.availableWidth; height: conflictDialog.availableHeight
            sourceComponent: Component {
                Item {
                    Binding { target: conflictDialog; property: "bodyBottom"; value: conflictBody.y + conflictBody.height }
                    width: conflictDialog.availableWidth; height: conflictDialog.availableHeight
                Text { x: 24.7; y: 24.7; height: 28; verticalAlignment: Text.AlignVCenter; text: qsTr("Saved draft"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text }
                Rectangle {
                    id: hcFill14
                    x: 543.3; y: 24.7; width: 32; height: 31.3; radius: 4
                    color: cdCloseHover.hovered ? root.th.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill14, root.th.textStrong) }
                    HoverHandler { id: cdCloseHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: conflictDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Close")
                }
                Row {
                    x: 24.7; y: 62; spacing: 4
                    Text { text: qsTr("Saved on"); font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary }
                    Text {
                        textFormat: Text.PlainText
                        text: root.conflictDraft && root.conflictDraft.time ? root.th.date(new Date(root.conflictDraft.time)) + " " + root.th.time(new Date(root.conflictDraft.time)) : ""
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary
                    }
                }
                Text {
                    id: conflictBody
                    x: 24.7; y: 90; width: 600 - 49.3
                    wrapMode: Text.Wrap
                    textFormat: Text.RichText
                    text: root.conflictDraft ? root.th.messageHtml(String(root.conflictDraft.editHtml || "").replace(/<a href="(mention[^"]*)">/g, '<a href="$1" style="color:' + root.th.brandForeground1 + '; text-decoration:none">') || root.escapeHtml(root.conflictDraft.text || "")) : ""
                    font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                    maximumLineCount: 14; elide: Text.ElideRight
                }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 24.7
                    y: conflictDialog.height - 24 - 31.3; spacing: 8
                    Rectangle {
                        id: hcFill15
                        width: 96; height: 31.3; radius: 4
                        color: cdDiscardHover.hovered ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
                        Text { anchors.centerIn: parent; text: qsTr("Discard"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill15, root.th.text) }
                        HoverHandler { id: cdDiscardHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { conflictDialog.close(); root.conflictResolved(false) } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Discard")
                    }
                    Rectangle {
                        id: hcFill16
                        width: useLabel.implicitWidth + 32; height: 31.3; radius: 4
                        color: cdUseHover.hovered ? root.th.brandHover : root.th.brandFill
                        Text { id: useLabel; anchors.centerIn: parent; text: qsTr("Use this version"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill16, "white") }
                        HoverHandler { id: cdUseHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { conflictDialog.close(); root.conflictResolved(true) } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Use this version")
                    }
                }
                }
            }
        }
    }
    // Test hooks.
    function conflictDialogForTest() { return conflictDialog }
    function discardForTest() { discardDialog.open() }
    function openSchemesForTest() { schemes.open() }
    function bannerDialogForTest() { return bannerImageDialog }
    function closeSchemesForTest() { schemes.close() }
    function everyoneRowForTest(n, meeting) { memberCount = n; meetingChat = !!meeting; return { allowed: everyoneAllowed, others: everyoneOthers } }
    function confirmDiscardForTest() { discardDialog.close(); root.formatting = false; root.emptyBox(); if (root.post) root.resetPost(); root.cancelled() }
}
