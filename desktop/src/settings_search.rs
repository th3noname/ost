// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Settings ▸ Find in Settings, as Teams desktop's (settings-app "Juno
//! search", MSTeams 26304, read on winpc 2026-11-29).
//!
//! Teams renders every Settings page into a hidden portal and each
//! setting registers itself in a search index: `{id, category,
//! localizedCategory, title, subtitle, sectionId, focusId}`, in the order
//! the settings render. Typing (debounced 300 ms) runs `fd`: an item
//! matches when its title, subtitle or localized category contains the
//! query (trimmed, case-insensitive) and it has a title or a subtitle; the
//! results keep the index's order. A row reads "Category > text", the text
//! being the title, or the subtitle when only the subtitle matched (a
//! category match shows the title); its accessible name is "Category,
//! text" (framework juno_search_settings_navigate_to_text). Picking one
//! opens its page at the setting (`launchSection` with settingId,
//! sectionId and focusId).
//!
//! OST keeps that index here, in Teams' order (the live index of
//! ost-test1's Teams, 195 items), worded as OST's own pages word each
//! setting (OST for Teams where its pages say so) and limited to what OST
//! shows: what OST's pages lack (Super resolution, Face enrollment, the
//! Windows-only Microsoft 365 chat-app registration) and Teams' untitled
//! group items (never shown) are left out. What depends on the account or
//! on data (a personal account's pages, Copilot, the calling policy, the
//! notification apps, the download folder) comes from the page as a
//! [`Context`].

use serde::{Deserialize, Serialize};
use teams_cli::i18n::{fill, tr, tr_id};

/// A setting's text, as OST's page words it.
#[derive(Clone, Copy)]
enum Text {
    None,
    /// `tr` of OST's English.
    T(&'static str),
    /// `tr_id`, where Teams has several strings with that English.
    I(&'static str, &'static str),
    /// A work account's wording and a personal account's.
    P(&'static str, &'static str),
    /// `%1` filled in (the Enter key's "Ctrl+Enter").
    F(&'static str, &'static str),
    /// The download folder (the Downloads location's button).
    DownloadDir,
}

/// When OST shows a setting.
#[derive(Clone, Copy)]
enum When {
    Always,
    /// Not with a personal account.
    Work,
    /// With this flag from the page (see [`Context::flags`]).
    Flag(&'static str),
}

struct Entry {
    category: &'static str,
    id: &'static str,
    section: &'static str,
    focus: &'static str,
    title: Text,
    subtitle: Text,
    when: When,
}

const fn e(
    category: &'static str,
    id: &'static str,
    section: &'static str,
    focus: &'static str,
    title: Text,
    subtitle: Text,
    when: When,
) -> Entry {
    Entry {
        category,
        id,
        section,
        focus,
        title,
        subtitle,
        when,
    }
}

use Text::{DownloadDir, F, I, P, T};
use When::{Always as A, Flag, Work as W};

const N: Text = Text::None;

/// Where the notification apps go in the index (after Notifications'
/// "Apps" heading).
const APPS_AFTER: &str = "notification-settings-apps-section-enhanced";

/// Teams' index, in its order (one setting a line).
#[rustfmt::skip]
static INDEX: &[Entry] = &[
    // General
    e("general", "system-section", "system-section", "", T("System"), N, A),
    e("general", "auto-start-setting", "system-section", "", T("Auto-start OST"), N, A),
    e("general", "open-in-background-setting", "system-section", "", T("Open application in background"), N, A),
    e("general", "keep-app-running-on-close-setting", "system-section", "", T("On close, keep the application running"), N, A),
    // The window cards ECS picks (window_cards.mjs; TASK-0675): the
    // consolidated one, or a card each for the content, pages and new
    // chats. Teams' index has the cards its General page renders.
    e("general", "window-mode-section", "window-mode-section", "", T("Opening content in OST windows"), T("Choose to open the following content in either the main window or a new window. This will only apply to this account."), Flag("windowConsolidated")),
    e("general", "new-window-section", "new-window-section", "", T("Opening content in OST windows"), I("Open incoming notifications and links in the main window or a new window. This will only apply to this account.", "framework:ka7c1h4gy"), Flag("windowContent")),
    e("general", "new-fcm-window-section", "new-fcm-window-section", "", I("Open pages in OST window", "framework:k7y3zljnh"), I("Open in the main window or a new window. This will only apply to this account.", "framework:k5vizseqm"), Flag("windowPages")),
    e("general", "new-chat-section", "new-chat-section", "", I("Starting chats", "framework:krw77gjc"), I("Create new chats in the main window or a new window. This will only apply to this account.", "framework:ka78dnu2"), Flag("windowChats")),
    e("general", "meeting-section", "meeting-section", "", T("Meeting"), N, A),
    e("general", "leave-confirmation-setting", "meeting-section", "", T("Ask me to confirm when I leave a meeting"), N, A),
    e("general", "language-settings", "language-settings", "", T("Language and regional formats"), T("Please restart OST to apply language settings. Date and time format settings are applied automatically."), A),
    e("general", "timezone-settings", "timezone-settings", "", T("Time zone"), T("You can adjust the time zone from your OS settings."), A),
    e("general", "translation-settings", "translation-settings", "", T("Translation"), N, A),
    e("general", "translation-language", "translation-settings", "", T("Translate messages into this language"), N, A),
    e("general", "translation-mode", "translation-settings", "", T("How to handle messages in other languages"), N, A),
    e("general", "known-language", "translation-settings", "", T("Never translate messages in these languages"), N, A),
    e("general", "editor-spellcheck-section", "editor-spellcheck-section", "", T("Editor spellcheck"), T("Customize Editor to check for spelling and grammar improvements in up to three languages. If you'd like to include a different language or remove an old one, select Manage spellcheck languages."), A),
    e("general", "oof-section", "oof-section", "", T("Out of office"), T("Schedule out of office and set automatic replies"), W),
    e("general", "keyboard-shortcuts-juno-section", "keyboard-shortcuts-juno-section", "", T("Keyboard shortcuts"), N, A),
    e("general", "disable-automatic-conv-switch-on-keyboard-nav-setting-section", "disable-automatic-conv-switch-on-keyboard-nav-setting-section", "", T("Use Enter or Spacebar to show content"), T("Press Enter or Spacebar to open an item in a list (like @mentions, chats, or channels) and view its content."), A),
    e("general", "optimized-perf-section", "optimized-perf-section", "", T("Efficiency mode"), T("This mode reduces processor, memory and network usage and is ideal for lower performance devices or those under heavy load. Turning this on may affect some functionality such as camera resolution."), W),
    e("general", "optimized-perf-setting-AUTO-radio-button", "optimized-perf-section", "optimized-perf-setting", T("Use only when resources are low (Default)"), T("Reduce processor and memory usage when reduced resources are detected."), W),
    e("general", "optimized-perf-setting-OFF-radio-button", "optimized-perf-section", "optimized-perf-setting", T("Never use efficiency mode"), T("Prioritize a richer experience, using more system resources."), W),
    e("general", "optimized-perf-setting-ON-radio-button", "optimized-perf-section", "optimized-perf-setting", T("Always use efficiency mode"), T("Reduce processor and memory use at all times."), W),
    // Appearance
    e("appearance", "theme-settings", "theme-settings", "", T("Theme"), T("This will apply to all your OST apps."), A),
    e("appearance", "toggle-meeting-theme", "theme-settings", "", T("Always use dark theme for calls and meetings"), N, A),
    e("appearance", "skintone-selector", "skintone-selector", "", T("Skin tone preference"), T("Reactions and emoji will appear with this skin tone."), A),
    e("appearance", "app-bar-settings", "app-bar-settings", "", T("App bar"), T("Customize your app bar layout and properties"), A),
    e("appearance", "app-bar-settings-show-app-names-toggle", "app-bar-settings", "", T("Show app names"), N, A),
    e("appearance", "app-bar-settings-auto-collapse-toggle", "app-bar-settings", "", T("Auto collapse app bar"), T("The app bar will automatically collapse after you select an app."), A),
    // Chats and channels
    e("chats_and_channels", "chats-and-channels-experience-viewing-option", "chats-and-channels-experience-viewing-option", "", T("Viewing chats, teams, and channels"), T("See all conversations in a combined view, or keep chats separate from teams and channels."), W),
    e("chats_and_channels", "viewing-option-section-radio-unified-radio-button", "chats-and-channels-experience-viewing-option", "viewing-option-section-radio", T("Combined"), N, W),
    e("chats_and_channels", "viewing-option-section-radio-split-radio-button", "chats-and-channels-experience-viewing-option", "viewing-option-section-radio", T("Separate"), N, W),
    e("chats_and_channels", "chats-and-channels-list-settings", "chats-and-channels-list-settings", "", P("Chats and channels list", "Chats list"), N, A),
    e("chats_and_channels", "message-previews-in-chats-and-channels-control", "chats-and-channels-list-settings", "", P("Show message previews for chats and team names for channels", "Show message previews for chats"), N, A),
    e("chats_and_channels", "show-timestamps-in-chats-and-channels-control", "chats-and-channels-list-settings", "", T("Show time stamps"), N, A),
    e("chats_and_channels", "new-private-chat-in-meeting-chat-control", "chats-and-channels-list-settings", "", T("Show private chats in meetings"), N, W),
    e("chats_and_channels", "filters-in-chats-and-channels-control", "chats-and-channels-list-settings", "", T("Filters"), N, A),
    e("chats_and_channels", "copilot-in-chats-and-channels-control", "chats-and-channels-list-settings", "", T("Copilot"), N, Flag("copilot")),
    e("chats_and_channels", "auto-follow-unified-settings", "auto-follow-unified-settings", "", T("Automatically follow threads in channels"), N, W),
    e("chats_and_channels", "chats-and-channels-settings-auto-follow-unified-authored", "auto-follow-unified-settings", "", T("Threads started from my messages or posts"), N, W),
    e("chats_and_channels", "chats-and-channels-settings-auto-follow-unified-participated", "auto-follow-unified-settings", "", T("Threads I reply to"), N, W),
    e("chats_and_channels", "chats-and-channels-settings-auto-follow-unified-at-mentioned", "auto-follow-unified-settings", "", T("Threads where I'm @mentioned"), N, W),
    e("chats_and_channels", "compose-settings", "compose-settings", "", T("Compose"), N, W),
    e("chats_and_channels", "configure-enter-to-send-setting", "compose-settings", "", T("When writing a message, press Enter to"), T("This setting doesn't apply when message formatting is active."), W),
    e("chats_and_channels", "configure-enter-to-send-setting-Default-radio-button", "compose-settings", "configure-enter-to-send-setting", T("Send the message"), N, W),
    e("chats_and_channels", "configure-enter-to-send-setting-CreateNewLine-radio-button", "compose-settings", "configure-enter-to-send-setting", F("Start a new line (to send, select Send or use %1).", "Ctrl+Enter"), N, W),
    e("chats_and_channels", "chats-and-channels-experience-chat-settings", "chats-and-channels-experience-chat-settings", "", T("Chat"), N, A),
    e("chats_and_channels", "density-layout-radio-group", "chats-and-channels-experience-chat-settings", "", T("Message density"), N, A),
    e("chats_and_channels", "density-layout-radio-group-comfy-radio-button", "chats-and-channels-experience-chat-settings", "density-layout-radio-group", T("Comfy"), N, A),
    e("chats_and_channels", "density-layout-radio-group-compact-radio-button", "chats-and-channels-experience-chat-settings", "density-layout-radio-group", T("Compact"), N, A),
    e("chats_and_channels", "unread-chat-landing-radio-group", "chats-and-channels-experience-chat-settings", "", T("When I open a chat, take me to"), N, W),
    e("chats_and_channels", "unread-chat-landing-radio-group-unread-radio-button", "chats-and-channels-experience-chat-settings", "unread-chat-landing-radio-group", T("Last read message"), N, W),
    e("chats_and_channels", "unread-chat-landing-radio-group-latest-radio-button", "chats-and-channels-experience-chat-settings", "unread-chat-landing-radio-group", T("Newest message"), N, W),
    e("chats_and_channels", "read-receipts-settings", "read-receipts-settings", "", T("Read receipts"), T("Let people know when you’ve seen their messages and know when they’ve seen yours. Close and reopen any chat windows for the setting to take effect in those chats."), A),
    e("chats_and_channels", "post-order-section", "post-order-section", "", T("In post channels, show recent activity"), N, W),
    e("chats_and_channels", "post-order-setting-top_of_window-radio-button", "post-order-section", "post-order-setting", T("At the top"), N, W),
    e("chats_and_channels", "post-order-setting-bottom_of_window-radio-button", "post-order-section", "post-order-setting", T("At the bottom"), N, W),
    e("chats_and_channels", "suggested-replies-section", "suggested-replies-section", "", T("Suggested replies"), T("Show suggested replies in chat"), W),
    // Privacy
    e("privacy", "presence-location-setting-wrapper", "presence-location-setting-wrapper", "", T("Manage my work location"), N, W),
    e("privacy", "auto-dnd-settings", "auto-dnd-settings", "", T("Do not disturb"), T("You can still receive notifications from people who have priority access when your status is set to Do not disturb."), W),
    e("privacy", "toggle-allow-auto-dnd-settings", "auto-dnd-settings", "", T("Set my status to do not disturb when I'm sharing my screen"), T("Turning this setting off will change your status to busy and let you receive calls, as well as urgent and priority contact notifications."), W),
    e("privacy", "blocked-users-tfw", "blocked-users-tfw", "", T("Blocked contacts"), T("Blocked contacts will be unable to call you, message you, or see your presence."), W),
    e("privacy", "delete-copilot-interaction-history", "delete-copilot-interaction-history", "", T("Delete Copilot activity history"), N, Flag("copilotHistory")),
    e("privacy", "survey-notification-setting-settings-component", "survey-notification-setting-settings-component", "", T("Surveys"), T("Participate in surveys from OST."), W),
    e("privacy", "manage-lock-screen-in-call", "manage-lock-screen-in-call", "", T("Turn off my camera and mic when my screen locks"), T("If your screen locks due to inactivity while you're in a meeting, your camera, mic, and screensharing will automatically turn off. Restart OST to apply this setting."), A),
    e("privacy", "manage-ddv", "manage-ddv", "", T("View Diagnostic Data"), N, W),
    e("privacy", "extended-diagnostic-data", "extended-diagnostic-data", "", T("Extended diagnostics data"), T("Enable the application to store a larger duration of diagnostics data for debugging purposes."), A),
    e("privacy", "show-in-meeting-report-settings", "show-in-meeting-report-settings", "", T("Identify me in attendance reports"), T("Let meeting or event organizer know your attendance information."), W),
    e("privacy", "e2ee-settings", "e2ee-settings", "", T("End-to-end encrypted calls"), N, W),
    e("privacy", "controller-connected-services", "controller-connected-services", "", T("Optional connected experiences"), N, A),
    e("privacy", "enable-push-to-talk-settings", "enable-push-to-talk-settings", "", T("Keyboard shortcut to unmute"), T("Press and hold Ctrl + Spacebar to temporarily unmute your mic during a meeting."), W),
    // Accessibility (Teams' category: "Appearance and accessibility")
    e("accessibility", "signin-language-mode-settings", "signin-language-mode-settings", "", T("Sign language mode"), T("Enable features that provide an enhanced experience for sign language users."), A),
    e("accessibility", "captions-settings", "captions-settings", "", T("Captions and transcripts"), N, W),
    e("accessibility", "captions-auto-start-setting", "captions-settings", "", T("Always show captions in my calls and meetings"), N, W),
    e("accessibility", "transcript-opt-out-setting", "captions-settings", "", T("Automatically identify me in live captions and live transcripts"), N, W),
    e("accessibility", "transcript-profanity-setting", "captions-settings", "", T("Filter out profane words in live captions"), N, W),
    e("accessibility", "muted-ufd-settings", "muted-ufd-settings", "", T("Muted notification"), T("Show the 'You're muted' notification when audio is detected while your microphone is off."), A),
    e("accessibility", "single-point-reordering-setting-section", "single-point-reordering-setting-section", "", T("Turn on single pointer controls"), T("Available: Start reordering, an alternate to drag and drop in the chats and channels list."), A),
    e("accessibility", "tty-settings", "tty-settings", "", T("Teletypewriter (TTY) mode"), T("Use the TTY mode to communicate using text over the phone. For this to work, you’ll need to connect a TTY device."), W),
    // Devices
    e("devices", "AudioSettings", "AudioSettings", "", T("Audio settings"), N, A),
    e("devices", "spatial-audio", "AudioSettings", "", T("Spatial audio"), N, A),
    e("devices", "secondary-ringer", "AudioSettings", "", T("Secondary Ringer"), N, A),
    e("devices", "VideoSettings", "VideoSettings", "", T("Video settings"), N, A),
    e("devices", "green-screen-toggle", "VideoSettings", "", T("Green Screen"), T("Turn on Green screen for a better look when you're using a virtual background."), A),
    e("devices", "ConnectedDevices", "ConnectedDevices", "", T("Connected devices"), N, W),
    e("devices", "btt-device-section-control", "ConnectedDevices", "", T("Manage your connected devices"), N, W),
    e("devices", "byod-push-to-room-audio-toggle", "ConnectedDevices", "", T("Automatically activate meeting room mode when in a meeting"), N, W),
    // Files and links
    e("files_and_links", "file-downloads-settings", "file-downloads-settings", "", T("Downloads"), T("Location"), A),
    e("files_and_links", "download-location-button", "file-downloads-settings", "", DownloadDir, T("Change download location"), A),
    e("files_and_links", "always-ask-download-location-switch", "file-downloads-settings", "", T("Always ask where to save downloaded file"), N, A),
    e("files_and_links", "file-open-preference-settings", "file-open-preference-settings", "", T("Always open Word, PowerPoint, and Excel files in:"), N, A),
    e("files_and_links", "file-open-prefernce-setting-Teams-radio-button", "file-open-preference-settings", "file-open-prefernce-setting", T("Teams"), N, W),
    e("files_and_links", "file-open-prefernce-setting-Web-radio-button", "file-open-preference-settings", "file-open-prefernce-setting", T("Browser"), N, A),
    e("files_and_links", "links-settings", "links-settings", "", T("Links open preference"), N, A),
    e("files_and_links", "link-open-preference-dropdown", "links-settings", "", T("Always open web links in:"), N, A),
    e("files_and_links", "preview-settings", "preview-settings", "", T("File previews"), T("Show preview cards for files shared in chats, channels, and groups, including files you share."), W),
    // App permissions, Recognition
    e("app_permissions", "app-permission-settings-app-device-permission-list", "app-device-permission-list", "", T("App permissions"), T("Control what your apps can access when using Teams. Some apps have permissions enabled by default for your convenience."), W),
    e("recognition", "recognition-settings-voice-section", "recognition-settings-voice", "", T("Voice Recognition"), T("Microsoft Teams, on behalf of your organization, collects and processes your pitch, inflection, and speech patterns to build and update your unique voice profile, which may be considered biometric data. Your voice profile is used to suppress background noises in Teams meetings through voice isolation and to identify you in meeting rooms, transcripts, and notes."), W),
    e("recognition", "recognition-settings-face-section", "recognition-settings-face", "", T("Face Recognition"), T("Microsoft Teams, on behalf of your organization, collects and processes facial data to build and update your unique face profile, which may be considered biometric data. Your face profile is used to automatically recognize you during meetings, display your name, and add your name to the participant list as you walk into a Microsoft Teams Rooms with supported equipment."), W),
    // About
    e("about", "about-version-section", "about-version-section", "", T("Version"), N, A),
    e("about", "about-legal-section", "about-legal-section", "", T("Legal information"), T("OST Legal Information"), A),
    e("about", "about-privacy-section", "about-privacy-section", "", T("Privacy and cookies"), T("OST Privacy Statement"), A),
    e("about", "about-third-party-section", "about-third-party-section", "", T("Third party notice"), T("Desktop"), A),
    e("about", "about-earlyaccess-section", "about-earlyaccess-section", "", T("Early access"), N, Flag("earlyAccess")),
    e("about", "public-preview-opt-in-setting", "about-earlyaccess-section", "", T("Public preview"), N, Flag("earlyAccess")),
    // (registered as their sections finish loading)
    e("general", "general-meeting-new-controls-setting", "meeting-section", "", T("New meeting controls"), T("Meetings are easier than ever with a simplified, organized, and intuitive experience."), A),
    e("devices", "light-correction", "VideoSettings", "", T("Adjust brightness"), T("Enhance the quality of your video in low light conditions."), A),
    e("devices", "touch-up-my-appearance", "VideoSettings", "", T("Soft focus"), T("Smoothen your appearance for a polished look."), A),
    e("devices", "transfer-device-buttons", "AudioSettings", "", T("Audio device button controls"), T("Choose whether this OST app responds to buttons on connected audio devices."), A),
    e("devices", "mirror-my-video", "VideoSettings", "", T("Mirror my video"), T("Changing this setting will only change the view for you. This setting doesn’t currently work in Together mode."), A),
    e("devices", "auto-gain-control", "AudioSettings", "", T("Automatically adjust mic sensitivity"), N, A),
    e("devices", "sync-device-buttons", "AudioSettings", "", T("Sync audio device buttons when in use on this app"), T("The Teams buttons will always work when this app is in use. (Recommended)"), A),
    e("devices", "background-suppression", "AudioSettings", "", T("Noise suppression"), N, A),
    e("devices", "speaker-settings", "AudioSettings", "", I("Speaker", "calling:kp3u3qpn"), N, A),
    e("devices", "microphone-settings", "AudioSettings", "", T("Microphone"), N, A),
    e("devices", "camera-settings", "VideoSettings", "", T("Camera"), N, A),
    e("devices", "auto-camera-controls", "VideoSettings", "", T("Automatically adjust camera controls"), N, A),
    e("devices", "video-denoising", "VideoSettings", "", T("Denoising"), T("Enhance the quality of your video by reducing visual noise. This setting only works when your device has resources availlable."), A),
    // Notifications and activity
    e("notifications", "mute-notifications-settings", "mute-notifications-settings", "", T("Mute all notifications (except for calls and meetings)"), N, A),
    e("notifications", "allow-urgent-notifications", "mute-notifications-settings", "", T("Always allow urgent and priority contact notifications"), N, W),
    e("notifications", "notification-settings-sound", "notification-settings-manage-sound-section", "", T("Sound"), N, A),
    e("notifications", "notification-settings-sound-normal", "notification-settings-manage-sound-section", "", T("Play sounds with notifications"), N, A),
    e("notifications", "notification-settings-sound-urgent", "notification-settings-manage-sound-section", "", T("Play sounds with urgent and priority contact notifications"), N, W),
    e("notifications", "notification-settings-sound-play-incoming-calls", "notification-settings-manage-sound-section", "", T("Play sounds with incoming calls, requests to join, and meeting start notifications"), N, A),
    e("notifications", "notification-settings-sound-busy", "notification-settings-manage-sound-section", "", T("Play sounds when I'm busy or in a meeting"), N, A),
    e("notifications", "notification-settings-manage-display-section", "notification-settings-manage-display-section", "", T("Display"), N, A),
    e("notifications", "notification-settings-manage-display-show-previews", "notification-settings-manage-display-section", "", T("Show message and content previews in notifications"), N, A),
    e("notifications", "notification-settings-manage-display-calls-meetings", "notification-settings-manage-display-section", "", T("Show notifications during calls and meetings"), N, A),
    e("notifications", "taskbar-flashing-setting", "notification-settings-manage-display-section", "", T("Flash taskbar when notifications are received"), N, A),
    e("notifications", "notification-display-time-picker", "notification-settings-manage-display-section", "", T("Dismiss notifications after this amount of time"), N, A),
    e("notifications", "notification-position-picker", "notification-settings-manage-display-section", "", T("Position on the screen"), N, Flag("ownBanners")),
    e("notifications", "notification-position-picker-BR-radio-button", "notification-settings-manage-display-section", "notification-position-picker", T("Bottom right"), N, Flag("ownBanners")),
    e("notifications", "notification-position-picker-TR-radio-button", "notification-settings-manage-display-section", "notification-position-picker", T("Top right"), N, Flag("ownBanners")),
    e("notifications", "notification-position-picker-BL-radio-button", "notification-settings-manage-display-section", "notification-position-picker", T("Bottom left"), N, Flag("ownBanners")),
    e("notifications", "notification-position-picker-TL-radio-button", "notification-settings-manage-display-section", "notification-position-picker", T("Top left"), N, Flag("ownBanners")),
    e("notifications", "notification-size-picker", "notification-settings-manage-display-section", "", T("Size"), N, Flag("ownBanners")),
    e("notifications", "notification-size-picker-COMFY-radio-button", "notification-settings-manage-display-section", "notification-size-picker", T("Comfy"), N, Flag("ownBanners")),
    e("notifications", "notification-size-picker-COMPACT-radio-button", "notification-settings-manage-display-section", "notification-size-picker", T("Compact"), N, Flag("ownBanners")),
    e("notifications", "notifications-dropdown-widget-EmailNotificationDelay", "", "", T("Missed activity emails"), N, A),
    e("notifications", "notifications-dropdown-widget-Chat", "", "", T("Chat message notifications"), N, A),
    e("notifications", "mention_activity_settings_full_scope", "mention_activity_settings_full_scope", "", T("@Mentions"), N, A),
    e("notifications", "notifications-dropdown-widget-AggregatedMentionsInTeamAndChannel", "mention_activity_settings_full_scope", "", T("Channel and team @mentions"), N, W),
    e("notifications", "notifications-dropdown-widget-Mention_Tag", "mention_activity_settings_full_scope", "", T("Tag @mentions"), N, W),
    e("notifications", "notifications-dropdown-widget-MentionInChat_Everyone", "mention_activity_settings_full_scope", "", T("Everyone in chat @mentions"), N, W),
    e("notifications", "notifications-dropdown-widget-AggregatedPersonalMention", "mention_activity_settings_full_scope", "", T("Personal @mentions"), N, W),
    e("notifications", "notifications-dropdown-widget-AggregatedRepliesToPostsAndThreads", "", "", T("Replies to followed threads and posts"), N, W),
    e("notifications", "notifications-dropdown-widget-AggregatedLikeInChatAndChannel", "", "", T("Likes and reactions"), N, A),
    e("notifications", "notifications-dropdown-widget-Reminder", "", "", T("Reminders"), N, W),
    e("notifications", "shown-and-pinned-channel-notification-settings", "shown-and-pinned-channel-notification-settings", "", T("Channel Notifications"), T("Choose where to see notifications for each channel, or turn them off. By default, all new channel notifications are set to '@Mentions & replies' unless changed individually."), W),
    e("notifications", "meeting-start-notifications", "meeting-start-notifications", "", T("Meetings"), N, A),
    e("notifications", "notification-settings-meetings-meeting-start-notifications-switch", "meeting-start-notifications", "", T("Meeting start notifications"), N, A),
    e("notifications", "notification-settings-meetings-live-meeting-status-banner-switch", "meeting-start-notifications", "", T("Show meeting join bar"), N, A),
    e("notifications", "notifications-dropdown-widget-MeetingChatNotification_AcceptedMeeting", "meeting-start-notifications", "", T("Meeting chat notifications for meetings I've accepted"), N, W),
    e("notifications", "notifications-dropdown-widget-MeetingChatNotification_TentativeMeeting", "meeting-start-notifications", "", T("Meeting chat notifications for meetings marked as tentative or no response"), N, W),
    e("notifications", "notification-settings-meetings-huddle-start-notifications-switch", "meeting-start-notifications", "", T("Meet now start notifications"), N, A),
    e("notifications", "people-notification-settings", "people-notification-settings", "", T("Presence"), T("Keep track of someone's status and get notified when they appear available or offline."), W),
    e("notifications", "notification-settings-calendar-section", "calendar-notification-settings", "", T("Calendar"), N, W),
    e("notifications", "notifications-dropdown-widget-privateMeetingCreated", "calendar-notification-settings", "", T("New invites, updates and cancellations sent to me"), N, W),
    e("notifications", "notifications-dropdown-widget-privateMeetingForwardedNotification", "calendar-notification-settings", "", T("When people forward meetings I’ve organized"), N, W),
    e("notifications", APPS_AFTER, "apps-notification-settings", "", T("Apps"), N, Flag("apps")),
    // Calls
    e("calls", "calls-settings-manage-personal-attendant-section", "calls-settings-manage-personal-attendant-section", "", T("Intelligent call delegation"), N, Flag("attendant")),
    e("calls", "calls-settings-manage-personal-attendant", "calls-settings-manage-personal-attendant", "", T("Intelligent call delegation"), T("An AI-powered tool that answers, routes, and filters calls on your behalf."), Flag("attendant")),
    e("calls", "calls-settings-manage-call-handling-and-forwarding-section", "calls-settings-manage-call-handling-and-forwarding-section", "", T("Call handling and forwarding"), N, W),
    e("calls", "calls-settings-manage-call-handling-and-forwarding-toggle", "calls-settings-manage-call-handling-and-forwarding-section", "", T("Forward all my calls"), N, Flag("forwardAll")),
    e("calls", "juno-dropdown-call_handling_and_forwarding_also_ring", "calls-settings-manage-call-handling-and-forwarding-section", "", T("When you receive a call"), N, Flag("alsoRing")),
    e("calls", "juno-dropdown-call_handling_and_forwarding_unanswered_setting", "calls-settings-manage-call-handling-and-forwarding-section", "", T("When you can't answer a call"), N, Flag("unanswered")),
    e("calls", "juno-dropdown-calling_forwarding_settings_delay_seconds_description", "calls-settings-manage-call-handling-and-forwarding-section", "", T("Ring for this many seconds before redirecting"), N, Flag("ringDelay")),
    e("calls", "calls-settings-manage-voicemail", "calls-settings-manage-voicemail-section", "", T("Voicemail"), N, W),
    e("calls", "calls-settings-manage-voicemail-section", "calls-settings-manage-voicemail-section", "", T("Voicemail"), N, W),
    e("calls", "record-greeting-button", "calls-settings-manage-voicemail-section", "", T("Record a custom greeting"), N, W),
    e("calls", "voicemail-greeting-language", "calls-settings-manage-voicemail-section", "", T("Choose a language for your default greeting"), N, W),
    e("calls", "voicemail-call-redirection", "calls-settings-manage-voicemail-section", "", T("Choose what happens when the call is redirected to voicemail"), N, W),
    e("calls", "text-to-speech-greeting-button", "calls-settings-manage-voicemail-section", "", T("Set up text-to-speech customized greeting option"), T("If you’ve recorded a greeting, it’ll override this option."), W),
    e("calls", "calls-settings-manage-oof-voicemail-section", "calls-settings-manage-oof-voicemail-section", "", T("Out-of-office voicemail"), N, W),
    e("calls", "calls-settings-manage-oof-voicemail-vmUseOof", "calls-settings-manage-oof-voicemail-section", "", T("All the time"), N, W),
    e("calls", "calls-settings-manage-oof-voicemail-vmUseAutoRepliesForOof", "calls-settings-manage-oof-voicemail-section", "", T("When Outlook automatic replies are on"), N, W),
    e("calls", "vmDefaultOofGreetingPromptOverwrite", "calls-settings-manage-oof-voicemail-section", "", T("Your custom greeting"), N, W),
    e("calls", "calls-settings-manage-call-group-section", "calls-settings-manage-call-group-section", "", T("Call group"), T("Call group members can receive calls on your behalf."), Flag("callGroup")),
    e("calls", "calls-settings-manage-delegation-section", "calls-settings-manage-delegation-section", "", T("Delegates"), T("Delegates can make and receive calls on your behalf. They'll be notified when you change call settings to send your calls to them."), Flag("delegates")),
    // (the regional formats' own controls, then the ringtones)
    e("general", "language-switch-toggle", "language-settings", "", T("Follow OS settings"), N, A),
    e("general", "language-dropdown", "language-settings", "", T("App language"), N, A),
    e("general", "date-dropdown", "language-settings", "", T("Date format"), N, A),
    e("general", "time-dropdown", "language-settings", "", T("Time format"), N, A),
    e("calls", "ringtone-dropdown-Regular", "calls-settings-manage-call-handling-and-forwarding-section", "", T("Choose a ringtone for you"), N, W),
    e("calls", "ringtone-dropdown-CallGroup", "calls-settings-manage-call-handling-and-forwarding-section", "", T("Choose a ringtone for forwarded calls"), N, Flag("moreRingtones")),
    e("calls", "ringtone-dropdown-Delegate", "calls-settings-manage-call-handling-and-forwarding-section", "", T("Choose a ringtone for delegated calls"), N, Flag("moreRingtones")),
];

/// What the index depends on, from the Settings page.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Context {
    /// A personal account (Teams for personal use).
    pub personal: bool,
    /// The conditional settings OST shows right now: "copilot",
    /// "copilotHistory", "earlyAccess", "attendant", "callGroup",
    /// "delegates", "forwardAll", "alsoRing", "unanswered", "ringDelay",
    /// "moreRingtones", "ownBanners", and General's window cards:
    /// "windowConsolidated", or "windowContent", "windowPages" and
    /// "windowChats" for the separate cards ("apps" follows from `apps`).
    pub flags: Vec<String>,
    /// The download folder as Files and links shows it.
    pub download_dir: String,
    /// Notifications ▸ Apps: each app's id and name.
    pub apps: Vec<App>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct App {
    pub id: String,
    pub name: String,
}

/// One result row.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub id: String,
    /// Teams' category (Settings' `launchSection` takes it).
    pub category: String,
    pub section: String,
    pub focus: String,
    /// "Category > text".
    pub label: String,
    /// "Category, text".
    pub accessible: String,
    /// The setting's and its section's titles, which the page finds them by.
    pub title: String,
    pub section_title: String,
}

/// Teams' localized category (its index's `localizedCategory`).
fn category_label(category: &str, personal: bool) -> String {
    match category {
        "general" => tr("General"),
        "appearance" => tr("Appearance"),
        "chats_and_channels" if personal => tr("Chats"),
        "chats_and_channels" => tr("Chats and channels"),
        "notifications" => tr("Notifications and activity"),
        "privacy" => tr("Privacy"),
        "accessibility" => tr_id("Appearance and accessibility", "framework:kfb4ejwe"),
        "devices" => tr("Devices"),
        "files_and_links" => tr("Files and links"),
        "app_permissions" => tr("App permissions"),
        "recognition" => tr("Recognition"),
        "calls" => tr("Calls"),
        "about" => tr("About OST"),
        _ => String::new(),
    }
}

fn text(t: Text, cx: &Context) -> String {
    match t {
        Text::None => String::new(),
        Text::T(s) => tr(s),
        Text::I(s, id) => tr_id(s, id),
        Text::P(work, personal) => tr(if cx.personal { personal } else { work }),
        Text::F(s, arg) => fill(&tr(s), &[arg]),
        Text::DownloadDir => cx.download_dir.clone(),
    }
}

fn shown(when: When, cx: &Context) -> bool {
    match when {
        When::Always => true,
        When::Work => !cx.personal,
        When::Flag("apps") => !cx.personal && !cx.apps.is_empty(),
        When::Flag(f) => cx.flags.iter().any(|x| x == f),
    }
}

/// One index item as Teams keeps it, in OST's words.
struct Item {
    id: String,
    category: &'static str,
    section: String,
    focus: String,
    title: String,
    subtitle: String,
}

/// OST's index for this context, in Teams' order.
fn index(cx: &Context) -> Vec<Item> {
    let mut out = Vec::new();
    for en in INDEX.iter().filter(|en| shown(en.when, cx)) {
        out.push(Item {
            id: en.id.to_string(),
            category: en.category,
            section: en.section.to_string(),
            focus: en.focus.to_string(),
            title: text(en.title, cx),
            subtitle: text(en.subtitle, cx),
        });
        // Each notification app is a section of its own.
        if en.id == APPS_AFTER {
            for app in &cx.apps {
                let id = format!("core-app-settings-accordion-{}", app.id);
                out.push(Item {
                    id: id.clone(),
                    category: "notifications",
                    section: id,
                    focus: String::new(),
                    title: app.name.clone(),
                    subtitle: String::new(),
                });
            }
        }
    }
    out
}

/// Find in Settings: what `query` finds (Teams' `fd`), in index order.
pub fn search(query: &str, cx: &Context) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let items = index(cx);
    let title_of = |section: &str| {
        items
            .iter()
            .find(|i| i.id == section)
            .map(|i| i.title.clone())
            .unwrap_or_default()
    };
    items
        .iter()
        .filter_map(|it| {
            let cat = category_label(it.category, cx.personal);
            let in_title = it.title.to_lowercase().contains(&q);
            let in_sub = it.subtitle.to_lowercase().contains(&q);
            let in_cat = cat.to_lowercase().contains(&q);
            if !(in_title || in_sub || in_cat) || (it.title.is_empty() && it.subtitle.is_empty()) {
                return None;
            }
            // The subtitle shows only when it alone matched.
            let shown = if in_sub && !in_title && !in_cat {
                it.subtitle.clone()
            } else {
                it.title.clone()
            };
            let (label, accessible) = if shown.is_empty() {
                (
                    cat.clone(),
                    fill(&tr_id("%1, %2", "framework:k5ce6lr63"), &[&cat, ""]),
                )
            } else {
                (
                    format!("{cat} > {shown}"),
                    fill(&tr_id("%1, %2", "framework:k5ce6lr63"), &[&cat, &shown]),
                )
            };
            Some(Hit {
                id: it.id.clone(),
                category: it.category.to_string(),
                section: it.section.clone(),
                focus: it.focus.clone(),
                label,
                accessible,
                title: it.title.clone(),
                section_title: if it.section.is_empty() {
                    String::new()
                } else {
                    title_of(&it.section)
                },
            })
        })
        .collect()
}

/// `search` for the page: `context` is a [`Context`] as JSON; the hits
/// as a JSON list.
pub fn search_json(query: &str, context: &str) -> String {
    let cx: Context = serde_json::from_str(context).unwrap_or_default();
    serde_json::to_string(&search(query, &cx)).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    fn work() -> Context {
        Context {
            flags: [
                "copilot",
                "earlyAccess",
                "forwardAll",
                "alsoRing",
                "unanswered",
                "ringDelay",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            download_dir: "/home/u/Downloads".into(),
            apps: vec![App {
                id: "5db56dd0-534d-467b-aeda-d622bee2574a".into(),
                name: "Q&A".into(),
            }],
            ..Context::default()
        }
    }

    fn labels(q: &str, cx: &Context) -> Vec<String> {
        search(q, cx).into_iter().map(|h| h.label).collect()
    }

    // What Teams desktop listed for these (winpc, ost-test1, 2026-11-29).
    #[test]
    fn finds_what_teams_finds() {
        let cx = work();
        assert_eq!(
            labels("meeting controls", &cx),
            ["General > New meeting controls"]
        );
        assert_eq!(
            labels("voicemail", &cx),
            [
                "Calls > Voicemail",
                "Calls > Voicemail",
                "Calls > Choose what happens when the call is redirected to voicemail",
                "Calls > Out-of-office voicemail",
            ]
        );
        assert_eq!(
            labels("theme", &cx),
            [
                "Appearance > Theme",
                "Appearance > Always use dark theme for calls and meetings"
            ]
        );
        assert_eq!(
            labels("caption", &cx),
            [
                "Appearance and accessibility > Captions and transcripts",
                "Appearance and accessibility > Always show captions in my calls and meetings",
                "Appearance and accessibility > Automatically identify me in live captions and live transcripts",
                "Appearance and accessibility > Filter out profane words in live captions",
            ]
        );
        // A subtitle alone shows the subtitle; OST has no Super resolution.
        let noise = labels("noise", &cx);
        assert_eq!(noise.len(), 3);
        assert!(noise[0].starts_with("Recognition > Microsoft Teams, on behalf of your organization, collects and processes your pitch"));
        assert_eq!(noise[1], "Devices > Noise suppression");
        assert!(
            noise[2].starts_with(
                "Devices > Enhance the quality of your video by reducing visual noise."
            )
        );
    }

    #[test]
    fn category_matches_list_titles() {
        let cx = work();
        let a = labels("appearance", &cx);
        assert_eq!(
            &a[..2],
            [
                "Appearance > Theme",
                "Appearance > Always use dark theme for calls and meetings"
            ]
        );
        assert!(
            a.contains(&"Appearance and accessibility > Teletypewriter (TTY) mode".to_string())
        );
        // "appearance" in a subtitle only.
        assert_eq!(
            a.last().unwrap(),
            "Devices > Smoothen your appearance for a polished look."
        );
        // About's category is OST's.
        assert!(labels("about", &cx).contains(&"About OST > Version".to_string()));
    }

    #[test]
    fn query_is_trimmed_and_case_blind() {
        let cx = work();
        assert!(search("   ", &cx).is_empty());
        assert_eq!(
            labels("  MEETING Controls ", &cx),
            ["General > New meeting controls"]
        );
        assert!(search("zzqx", &cx).is_empty());
    }

    #[test]
    fn hits_carry_where_they_go() {
        let cx = work();
        let h = &search("meeting controls", &cx)[0];
        assert_eq!(h.id, "general-meeting-new-controls-setting");
        assert_eq!(h.category, "general");
        assert_eq!(h.section, "meeting-section");
        assert_eq!(h.title, "New meeting controls");
        assert_eq!(h.section_title, "Meeting");
        assert_eq!(h.accessible, "General, New meeting controls");
        let r = &search("efficiency mode", &cx);
        let on = r
            .iter()
            .find(|h| h.id == "optimized-perf-setting-ON-radio-button")
            .unwrap();
        assert_eq!(on.focus, "optimized-perf-setting");
        assert_eq!(on.section_title, "Efficiency mode");
    }

    #[test]
    fn context_decides_what_is_there() {
        let cx = work();
        // The download folder and the notification apps.
        assert_eq!(
            labels("/home/u", &cx),
            ["Files and links > /home/u/Downloads"]
        );
        let qa = search("q&a", &cx);
        assert_eq!(qa[0].label, "Notifications and activity > Q&A");
        assert_eq!(qa[0].section_title, "Q&A");
        // Flags: no call group, delegates or Copilot history here.
        assert!(labels("call group", &cx).is_empty());
        assert!(labels("copilot activity", &cx).is_empty());
        let mut more = work();
        more.flags.push("callGroup".into());
        assert_eq!(labels("call group", &more), ["Calls > Call group"]);
        // A personal account: none of the work-only settings, its own words.
        let p = Context {
            personal: true,
            ..work()
        };
        assert!(labels("efficiency", &p).is_empty());
        assert!(labels("voicemail", &p).is_empty());
        assert!(labels("q&a", &p).is_empty());
        assert_eq!(labels("chats list", &p), ["Chats > Chats list"]);
        // Rows a personal account's cards hide, and the banners' position
        // and size where OST doesn't draw its own banners.
        assert!(labels("urgent", &p).is_empty());
        assert!(labels("take me to", &p).is_empty());
        assert!(labels("position on the screen", &cx).is_empty());
        let mut banners = work();
        banners.flags.push("ownBanners".into());
        assert_eq!(
            labels("position on the screen", &banners),
            ["Notifications and activity > Position on the screen"]
        );
    }

    // General's window cards are found as the page shows them: the card
    // ECS picked (window_cards.mjs) and no other (Codex on #876: the
    // consolidated card was found where Teams' defaults hide it).
    const WINDOW_CARDS: [&str; 4] = [
        "window-mode-section",
        "new-window-section",
        "new-fcm-window-section",
        "new-chat-section",
    ];

    #[test]
    fn window_cards_follow_their_flags() {
        let with = |flags: &[&str]| {
            let mut cx = work();
            cx.flags.extend(flags.iter().map(|f| f.to_string()));
            search("new window", &cx)
                .into_iter()
                .filter(|h| WINDOW_CARDS.contains(&h.id.as_str()))
                .map(|h| (h.id, h.title, h.section_title))
                .collect::<Vec<_>>()
        };
        let card = |id: &str, title: &str| (id.to_string(), title.to_string(), title.to_string());
        let content = || card("new-window-section", "Opening content in OST windows");
        let pages = || card("new-fcm-window-section", "Open pages in OST window");
        let chats = || card("new-chat-section", "Starting chats");
        let consolidated = || card("window-mode-section", "Opening content in OST windows");
        assert!(with(&[]).is_empty());
        assert_eq!(with(&["windowChats"]), [chats()]);
        assert_eq!(
            with(&["windowContent", "windowPages", "windowChats"]),
            [content(), pages(), chats()]
        );
        assert_eq!(with(&["windowContent"]), [content()]);
        assert_eq!(with(&["windowConsolidated"]), [consolidated()]);
        // Each card's own subtitle finds it.
        let mut cx = work();
        cx.flags.push("windowChats".into());
        assert_eq!(
            labels("create new chats", &cx),
            [
                "General > Create new chats in the main window or a new window. This will only apply to this account."
            ]
        );
        assert!(labels("choose to open the following", &cx).is_empty());
    }

    #[test]
    fn json_round_trip() {
        let out = search_json(
            "meeting controls",
            r#"{"personal":false,"flags":[],"downloadDir":"","apps":[]}"#,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v[0]["label"], "General > New meeting controls");
        assert_eq!(v[0]["sectionTitle"], "Meeting");
        assert_eq!(search_json("x", "not json"), search_json("x", "{}"));
    }
}
