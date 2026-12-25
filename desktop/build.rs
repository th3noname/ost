// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

#[path = "src/qml_cache_key.rs"]
mod qml_cache_key;
#[path = "src/qml_list.rs"]
mod qml_list;

fn main() {
    // OST_BUNDLED_QT=1: build-appimage.sh's build, against the Qt the
    // AppImage bundles (the tarball and AUR ost-bin carry the same binary):
    // `main` keeps the system's Qt out of it (src/qt_env.rs, 0.6.1).
    println!("cargo::rerun-if-env-changed=OST_BUNDLED_QT");
    if std::env::var_os("OST_BUNDLED_QT").is_some_and(|v| v == "1") {
        println!("cargo::rustc-cfg=ost_bundled_qt");
    }
    let mut qml = vec![
        "qml/Main.qml",
        "qml/WebProfile.qml",
        "qml/RenewWeb.qml",
        "qml/Theme.qml",
        "qml/PlainToolTips.qml",
        "qml/FluentIcon.qml",
        "qml/TitleBar.qml",
        "qml/AppRail.qml",
        "qml/ChatList.qml",
        "qml/FilterMarks.qml",
        "qml/DiscoverView.qml",
        "qml/DiscoverWindow.qml",
        "qml/ListKeys.qml",
        "qml/LeaveChatDialog.qml",
        "qml/Conversation.qml",
        "qml/MessagesLoadError.qml",
        "qml/Avatar.qml",
        "qml/StatusBanner.qml",
        "qml/AvailabilityBox.qml",
        "qml/SignIn.qml",
        "qml/SignInWeb.qml",
        "qml/WebAuthDialog.qml",
        "qml/DeviceSignInCard.qml",
        "qml/CallKeys.qml",
        "qml/MeetingToastCard.qml",
        "qml/CallWindow.qml",
        "qml/CallsView.qml",
        "qml/CallsDialPane.qml",
        "qml/CalendarView.qml",
        "qml/calendar_layout.js",
        "qml/hover_bar.js",
        "qml/chat_page.js",
        "qml/chat_nav.js",
        "qml/FirstMessageClip.qml",
        "qml/call_after_open.js",
        "qml/meet_now.js",
        "qml/CallInOneOnOne.qml",
        "qml/NewChatFirstMessages.qml",
        "qml/QuickMessageSender.qml",
        "qml/MeetNowTitle.qml",
        "qml/ComposeSend.qml",
        "qml/KeptBoxes.qml",
        "qml/UnsentQuickMessages.qml",
        "qml/discover_ids.js",
        "qml/keyed_rows.js",
        "qml/MeetView.qml",
        "qml/MeetingForm.qml",
        "qml/InviteNotes.qml",
        "qml/PopupCloseButton.qml",
        "qml/OutlookFormPane.qml",
        "qml/OutlookUploadTo.qml",
        "qml/OutlookAcceptableTimes.qml",
        "qml/OutlookEmailReminder.qml",
        "qml/OutlookNewCategory.qml",
        "qml/OutlookEditorSettings.qml",
        "qml/NewChat.qml",
        "qml/CallAndShare.qml",
        "qml/ChannelPosts.qml",
        "qml/KeyboardShortcuts.qml",
        "qml/MentionsView.qml",
        "qml/PreJoin.qml",
        "qml/CameraPermissionCoachmark.qml",
        "qml/PreJoinCancelButton.qml",
        "qml/RoomHome.qml",
        "qml/RoomAutoExit.qml",
        "qml/OneDriveView.qml",
        "qml/ThumbFeed.qml",
        "qml/PeopleView.qml",
        "qml/PersonalPeopleView.qml",
        "qml/ChannelFiles.qml",
        "qml/ChatSharedTab.qml",
        "qml/StoreView.qml",
        "qml/StoreButton.qml",
        "qml/QuantityBox.qml",
        "qml/DeviceDetailsDialog.qml",
        "qml/DeviceCartDialog.qml",
        "qml/ManageAppsView.qml",
        "qml/WebApp.qml",
        "qml/WebAppWeb.qml",
        "qml/WebAppPrinter.qml",
        "qml/AppDetailsDialog.qml",
        "qml/ContextlessDialog.qml",
        "qml/AgentStore.qml",
        "qml/AboutBotDialog.qml",
        "qml/AppPermissionsDialog.qml",
        "qml/ShareForm.qml",
        "qml/AppCardFooter.qml",
        "qml/SectionDialog.qml",
        "qml/RoundedCorners.qml",
        "qml/DraftsView.qml",
        "qml/ActivityView.qml",
        "qml/SettingsView.qml",
        "qml/EmojiPicker.qml",
        "qml/PresenceBadge.qml",
        "qml/MenuPopup.qml",
        "qml/RovingRow.qml",
        "qml/RovingColumn.qml",
        "qml/FluentSurface.qml",
        "qml/Emoticon.qml",
        "qml/QuoteCard.qml",
        "qml/ReactionPicker.qml",
        "qml/ShareContactDialog.qml",
        "qml/FormatBar.qml",
        "qml/ComposeSuggest.qml",
        "qml/ChatDetailsPane.qml",
        "qml/GroupPictureDialog.qml",
        "qml/PeopleTagPicker.qml",
        "qml/AddPeopleDialog.qml",
        "qml/EmojiPanel.qml",
        "qml/FunAnimation.qml",
        "qml/FunPicker.qml",
        "qml/CustomEmojiAdd.qml",
        "qml/ForwardCard.qml",
        "qml/ForwardDialog.qml",
        "qml/ReportDialog.qml",
        "qml/WhoReacted.qml",
        "qml/CustomizeReactions.qml",
        "qml/ComposeBox.qml",
        "qml/EditorCard.qml",
        "qml/AdaptiveCard.qml",
        "qml/HeroCard.qml",
        "qml/HoverBar.qml",
        "qml/BubbleHover.qml",
        "qml/SafeZone.qml",
        "qml/ReactionSummary.qml",
        "qml/BarButton.qml",
        "qml/PressedLine.qml",
        "qml/LimitTip.qml",
        "qml/UnverifiedBadge.qml",
        "qml/GuestAvatar.qml",
        "qml/LobbyToast.qml",
        "qml/MeetingTile.qml",
        "qml/ReactionSprite.qml",
        "qml/BotAvatar.qml",
        "qml/BotCardActions.qml",
        "qml/CallQualitySurvey.qml",
        "qml/RetryScreen.qml",
        "qml/CompanionSelection.qml",
        "qml/CallHandoffScreen.qml",
        "qml/MeetingOptionsDialog.qml",
        "qml/MeetingPeoplePicker.qml",
        "qml/ArrowTip.qml",
        "qml/AttendanceCard.qml",
        "qml/AttendanceView.qml",
        "qml/PostThread.qml",
        "qml/GalleryGrid.qml",
        "qml/SharedDisplayWindow.qml",
        "qml/RoomNotice.qml",
        "qml/UrlPreviewCard.qml",
        "qml/AppLinkCard.qml",
        "qml/AppAuthWindow.qml",
        "qml/ChannelAgentToast.qml",
        "qml/SmartReplyFeedback.qml",
        "qml/AutoLocationDialog.qml",
        "qml/MobileAppDialog.qml",
        "qml/PremiumDialog.qml",
        "qml/CastWindow.qml",
        "qml/DownloadsFlyout.qml",
        "qml/MutedNotice.qml",
        "qml/RosterPushNotice.qml",
        "qml/CompactCallWindow.qml",
        "qml/CallMonitorSuggestion.qml",
        "qml/AdmitSuspectedDialog.qml",
        "qml/AudioDropInRoster.qml",
        "qml/RingOthersDialog.qml",
        "qml/PeoplePane.qml",
        "qml/ConfirmDialog.qml",
        "qml/DiscardEventDialog.qml",
        "qml/PageCloseGuard.qml",
        "qml/TransferDialog.qml",
        "qml/PersonalRefusedDialog.qml",
        "qml/MeetingFileShareDialog.qml",
        "qml/LiveMeetingsDialog.qml",
        "qml/AudioFlyout.qml",
        "qml/MicLevelIcon.qml",
        "qml/NoiseSuppressionChoice.qml",
        "qml/InviteDialog.qml",
        "qml/AudioTestDialog.qml",
        "qml/MeetingChatPicker.qml",
        "qml/MeetingChatOptions.qml",
        "qml/LockMeetingDialog.qml",
        "qml/RoleChangeDialog.qml",
        "qml/VideoFlyout.qml",
        "qml/EffectTile.qml",
        "qml/StyleMyRoomView.qml",
        "qml/VideoEffectsState.qml",
        "qml/VideoFilterHost.qml",
        "qml/VideoFilterWeb.qml",
        "qml/AvatarHost.qml",
        "qml/AvatarNotice.qml",
        "qml/AvatarPicker.qml",
        "qml/AvatarCreate.qml",
        "qml/AvatarPanel.qml",
        "qml/NewChatWindow.qml",
        "qml/VideoEffectsPane.qml",
        "qml/NetworkPopover.qml",
        "qml/AiPopover.qml",
        "qml/MeetingInfoPane.qml",
        "qml/AudioSettingsPane.qml",
        "qml/RecordStartDialog.qml",
        "qml/TranscriptPane.qml",
        "qml/Dropdown.qml",
        "qml/LazyObject.qml",
        "qml/RadioMenu.qml",
        "qml/CaptionsSettingsMenu.qml",
        "qml/CaptionsWindow.qml",
        "qml/CaptionStylesPane.qml",
        "qml/AccessibilityPane.qml",
        "qml/AssignRoomsDialog.qml",
        "qml/BreakoutCsvDialog.qml",
        "qml/BreakoutRoomsPane.qml",
        "qml/BreakoutTextDialog.qml",
        "qml/RenameMyselfDialog.qml",
        "qml/PreMeetingConsentDialog.qml",
        "qml/CaptchaDialog.qml",
        "qml/GreetingDialog.qml",
        "qml/CameraSettingsDialog.qml",
        "qml/CallAlert.qml",
        "qml/RecordingConsent.qml",
        "qml/BreakoutInviteAlert.qml",
        "qml/NoMicAlert.qml",
        "qml/ChatBubble.qml",
        "qml/MeetingReportDialog.qml",
        "qml/CaptionsPopout.qml",
        "qml/AppIcon.qml",
        "qml/TabAboutDialog.qml",
        "qml/MeetingTabDialog.qml",
        "qml/TabConfigDialog.qml",
        "qml/TaskModuleDialog.qml",
        "qml/ShareToOutlookDialog.qml",
        "qml/ImmersiveReader.qml",
        "qml/ImmersiveReaderWeb.qml",
        "qml/EventsView.qml",
        "qml/EventPeoplePicker.qml",
        "qml/EventStagePreview.qml",
        "qml/MeetingRecapsView.qml",
        "qml/MeetingNotesPane.qml",
        "qml/PhoneAudioDialog.qml",
        "qml/ExistingPageDialog.qml",
        "qml/AiInterpreterDialog.qml",
        "qml/AiInterpreterModeDialog.qml",
        "qml/BreakoutSettingsDialog.qml",
        "qml/BreakoutTab.qml",
        "qml/TabWindow.qml",
        "qml/AppWindow.qml",
        "qml/CoreAppWindow.qml",
        "qml/CreateFiles.qml",
        "qml/MessageHost.qml",
        "qml/MessageStatusIcons.qml",
        "qml/CustomReminderDialog.qml",
        "qml/ReminderPresets.qml",
        "qml/ForwardSelectBar.qml",
        "qml/ForwardSelection.qml",
        "qml/SelectCheck.qml",
        "qml/LeaveSelectionDialog.qml",
        "qml/MessageText.qml",
        "qml/CodeBoxes.qml",
        "qml/ThreadWindow.qml",
        "qml/TabConversationPane.qml",
        "qml/ChannelMenu.qml",
        "qml/ChannelNotifyDialog.qml",
        "qml/ChannelEditDialog.qml",
        "qml/ChannelEmailDialog.qml",
        "qml/ChannelWindow.qml",
        "qml/ClipBoxes.qml",
        "qml/WorkflowsDialog.qml",
        "qml/VideoClipCard.qml",
        "qml/LiveStreamPlayer.qml",
        "qml/VideoClipRecorder.qml",
        "qml/ClipCatalog.qml",
        "qml/ClipEffectsState.qml",
        "qml/ClipCanvasItems.qml",
        "qml/ClipEditOverlay.qml",
        "qml/ClipDrawer.qml",
        "qml/ClipEffectPanels.qml",
        "qml/ManageChannel.qml",
        "qml/ChannelModeration.qml",
        "qml/ModeratorsDialog.qml",
        "qml/AddMembersDialog.qml",
        "qml/ShareChannelDialog.qml",
        "qml/TagsView.qml",
        "qml/TagDialog.qml",
        "qml/TeamActionDialog.qml",
        "qml/MembersView.qml",
        "qml/PendingRequestsView.qml",
        "qml/TeamSettingsView.qml",
        "qml/TeamAppsView.qml",
        "qml/EditTeamDialog.qml",
        "qml/TeamPictureDialog.qml",
        "qml/AnalyticsView.qml",
        "qml/AnalyticsChart.qml",
        "qml/BannerImageDialog.qml",
        "qml/TeamMenu.qml",
        "qml/ManageTeam.qml",
        "qml/YourTeams.qml",
        "qml/TeamsAnalyticsTable.qml",
        "qml/CreateTeamDialog.qml",
        "qml/CreateTeamPage.qml",
        "qml/JoinTeamPage.qml",
        "qml/ChatWindow.qml",
        "qml/QuickListView.qml",
        "qml/DatePickerField.qml",
        "qml/OutlineDropdown.qml",
        "qml/SearchCombobox.qml",
        "qml/PauseNotificationsDialog.qml",
        "qml/SettingsParts.qml",
        "qml/MeetingChatCard.qml",
        "qml/WindowCard.qml",
        "qml/OofPage.qml",
        "qml/ProfileCard.qml",
        "qml/HoverCard.qml",
        "qml/ListCard.qml",
        "qml/ConnectorCard.qml",
        "qml/AttachMenu.qml",
        "qml/CopilotPopover.qml",
        "qml/CloudPicker.qml",
        "qml/CloudAttach.qml",
        "qml/FileCard.qml",
        "qml/PersonalFilesTab.qml",
        "qml/PersonalEventPage.qml",
        "qml/ShareMeetingInviteDialog.qml",
        "qml/PersonalPhotosTab.qml",
        "qml/PersonalCloudPicker.qml",
        "qml/CardResponseBar.qml",
        "qml/FileViewer.qml",
        "qml/PreviewBody.qml",
        "qml/ThreadsPane.qml",
        "qml/CopilotPane.qml",
        "qml/CopilotHistoryPane.qml",
        "qml/ScheduledMeetingCard.qml",
        "qml/FindPane.qml",
        "qml/ChannelCalendarTab.qml",
        "qml/WorkPlanSetup.qml",
        "qml/WorkPlanCard.qml",
        "qml/ChannelMeetingsPane.qml",
        "qml/ChannelAudiencePopover.qml",
        "qml/FeedbackWindow.qml",
        "qml/HelpView.qml",
        "qml/HelpWindow.qml",
        "qml/SearchSuggest.qml",
        "qml/SearchView.qml",
        "qml/SearchCarousel.qml",
        "qml/OneDriveShare.qml",
        "qml/SharePeoplePicker.qml",
        "qml/SharePointPicture.qml",
        "qml/OdspCopilotPane.qml",
        "qml/OdspCopilotWeb.qml",
        "qml/FileActions.qml",
        "qml/DetailsPane.qml",
        "qml/FilePreview.qml",
        "qml/PlaylistPicker.qml",
        "qml/SiteTile.qml",
        "qml/ShareFileDialog.qml",
        "qml/SearchPreview.qml",
        "qml/CreateChannelDialog.qml",
        "qml/CrossPostDialog.qml",
        "qml/RttBox.qml",
        "qml/ChildWindowTitleBar.qml",
        "qml/OtherDeviceBanner.qml",
        "qml/MeetingTimerStrip.qml",
        "qml/AgendaTimerRow.qml",
        "qml/CallHealthPane.qml",
        "qml/RoomRemotePane.qml",
        "qml/TimerSpin.qml",
        "qml/NotificationBanners.qml",
        "qml/EnrollmentDone.qml",
        "qml/FaceCaptureDialog.qml",
        "qml/VoiceCaptureDialog.qml",
        "qml/VoicemailTransferPicker.qml",
        "qml/ExternalBadge.qml",
        "qml/ChatRequestView.qml",
        "qml/RequestsView.qml",
        "qml/UnparkDialog.qml",
        "qml/PaPane.qml",
        "qml/ChatNotesTab.qml",
        "qml/LoopPage.qml",
        "qml/LoopPageWeb.qml",
        "qml/LoopCard.qml",
        "qml/LoopAccessPopover.qml",
        "qml/LoopChromeBar.qml",
        "qml/SuggestedActionsRow.qml",
        "qml/SeeMoreRules.qml",
        "qml/SeeMoreLink.qml",
        "qml/UndoDeleteButton.qml",
        "qml/JumpButton.qml",
        "qml/ChannelCard.qml",
        "qml/ChatNotifyFlyout.qml",
        "qml/ReasoningBlock.qml",
        "qml/OdslBlock.qml",
        "qml/CodeCard.qml",
        "qml/OdslCards.qml",
        "qml/PostBody.qml",
        "qml/PostFiles.qml",
        "qml/FileCardMenu.qml",
        "qml/ImageLightbox.qml",
        "qml/LoopCommandingSurface.qml",
        "qml/RecapCard.qml",
        "qml/RecapWindow.qml",
        "qml/PinnedPlayerWeb.qml",
        "qml/AudioRecapPlayer.qml",
        "qml/RecapShareDialog.qml",
        "qml/RecapTemplateEditor.qml",
        "qml/RecapTemplateNameDialog.qml",
        "qml/ComposeAppPanel.qml",
        "qml/ChannelPageTab.qml",
        "qml/RecapTab.qml",
        "qml/TestCallReport.qml",
        "qml/TestCallDevices.qml",
        "qml/ShareBorder.qml",
        "qml/ShareTray.qml",
        "qml/SharingControlBar.qml",
        "qml/ContentStage.qml",
        "qml/PptLiveStage.qml",
        "qml/PptLiveWeb.qml",
        "qml/AnnotationOverlay.qml",
        "qml/ControlAlert.qml",
        "qml/ControlCapture.qml",
        "qml/ShareZoom.qml",
        "qml/ShareZoomButtons.qml",
        "qml/ShareZoomKeys.qml",
        "qml/MeetingAppsPane.qml",
        "qml/ContentCameraDialog.qml",
        "qml/MtmaHub.qml",
        "qml/CopilotUpsellView.qml",
        "qml/CommunitiesView.qml",
        "qml/PlansPage.qml",
        "qml/ContactSyncQrDialog.qml",
        "qml/ProfilePictureDialog.qml",
        "qml/ReportUserDialog.qml",
        "qml/VideoTileMenu.qml",
    ];
    // The test harness's own QML (docs/desktop.md "Test harness"): the
    // script runners, the timers that drive the --*-test runs, the
    // QtTest-driven checks and their loaders. Only builds with the
    // test-harness feature get them; release builds have none of their
    // code (Main.qml loads them by name, so it finds nothing there).
    let harness_qml = [
        "qml/HarnessScript.qml",
        "qml/HarnessTimers.qml",
        "qml/HarnessTests.qml",
        "qml/KeysTest.qml",
        "qml/KbDialogTest.qml",
        "qml/DrivePerfTest.qml",
        "qml/MenuKeysTest.qml",
        "qml/ChatKeysTest.qml",
        "qml/ChatOverlapTest.qml",
        "qml/ThreadOpenTest.qml",
        "qml/FlyoutsTest.qml",
        "qml/QuickViewsTest.qml",
        "qml/PerfTest.qml",
        "qml/OpenPerfTest.qml",
        "qml/VideoItemTest.qml",
        "qml/OverlapScan.qml",
        "qml/WebSsoRedirectTest.qml",
    ];
    // The harness's modes (TASK-0866): one file per launch flag,
    // qml/HarnessMode_<flag>.qml, and their list, qml/HarnessModes.qml,
    // which HarnessTimers.qml reads (tools/harness/harness_modes.py writes
    // it). Like the rest of the harness, test-harness builds only. The list
    // is a QML type (HarnessTimers.qml makes a HarnessModes); the ~430 mode
    // files are plain resources at the same qrc: path, compiled when a run
    // makes one (only for its flags), not ahead of time: through qmlcachegen
    // each was a C++ file and an object in the build script's static
    // archive, ~430 of its ~1,085, and cc-rs writes that archive (~600 MB)
    // again for every few dozen objects it adds, so a QML change cost a
    // harness build minutes (TASK-0891).
    let mut harness_modes: Vec<String> = std::fs::read_dir("qml")
        .expect("qml dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("HarnessMode_") && name.ends_with(".qml"))
        .map(|name| format!("qml/{name}"))
        .collect();
    harness_modes.sort();
    harness_modes.push("qml/HarnessModes.qml".to_string());
    let singletons = ["qml/IconCache.qml", "qml/Mri.qml", "qml/Presence.qml"];
    // A .qml or .js file is built in only when it is listed here. One in
    // qml/ that no list has stops the build (src/qml_list.rs, TASK-0938):
    // it would build fine and be missing at run time.
    let names: Vec<String> = std::fs::read_dir("qml")
        .expect("qml dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let missing = qml_list::unlisted(names.iter().map(String::as_str), |rel| {
        qml.iter()
            .chain(&harness_qml)
            .chain(&singletons)
            .any(|q| *q == rel)
            || harness_modes.iter().any(|m| m == rel)
    });
    if !missing.is_empty() {
        eprintln!("error: {}", qml_list::error(&missing));
        std::process::exit(1);
    }
    let harness = std::env::var_os("CARGO_FEATURE_TEST_HARNESS").is_some();
    if harness {
        qml.extend(harness_qml);
        qml.push("qml/HarnessModes.qml");
    }
    // Cargo reruns this script only for the paths it names. A directory
    // covers every file in it, so a file added to or removed from qml/ (or
    // an asset folder below) reruns it too; a file's own entry only covers
    // edits to that file. Nothing writes into these folders while building,
    // and what this script writes into OUT_DIR is rewritten only when it
    // changes (write_if_changed), so a build that changes nothing leaves the
    // script fresh. (cxx-qt-build's own watch of the whole crate folder is
    // off: see crate_include_root below.)
    watch("qml");
    for file in qml.iter().chain(&singletons) {
        watch(file);
    }
    // The QML disk cache's folder is named by the shipped QML and JS
    // sources (src/qml_cache_key.rs, TASK-0766): Qt checks a cached unit
    // only by its resource's time stamp, so another build's cached code
    // must never be in reach. watch("qml") above reruns this on any edit.
    let qml_sources =
        qml_cache_key::sources(std::path::Path::new("qml")).expect("read qml/ for the cache key");
    println!(
        "cargo::rustc-env=OST_QML_SOURCES_KEY={}",
        qml_cache_key::key(&qml_sources)
    );
    let mut resources: Vec<String> = Vec::new();
    for dir in [
        "assets/icons",
        "assets/fonts",
        // (Not assets/tray: tray.rs compiles its PNGs in itself, and no QML
        // uses them.)
        "assets/funstuff",
        "assets/lobby",
        "assets/dialogs",
        "assets/illustrations",
        "assets/settings",
        "assets/biometric",
        "assets/sounds",
        "assets/help",
    ] {
        watch(dir);
        for entry in std::fs::read_dir(dir).expect("asset dir") {
            let path = entry.expect("asset entry").path();
            if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("svg" | "ttf" | "png" | "jpg" | "json" | "mp3")
            ) {
                resources.push(path.to_string_lossy().into_owned());
            }
        }
    }
    resources.push("assets/logo.png".into());
    if harness {
        resources.extend(
            harness_modes
                .iter()
                .filter(|m| m.as_str() != "qml/HarnessModes.qml")
                .cloned(),
        );
    }
    // QML's JavaScript modules (qml/*.mjs), served beside the QML files that
    // import them; Node's tests in tests/ import the same files. They go
    // into the QML module with the .qml files, so qmlcachegen compiles them
    // into the binary too (TASK-0767): as plain resources Qt compiled every
    // one from source at each start, and a package's (rcc format 1, no time
    // stamps) never even cached the result. Their lowercase names keep them
    // out of qmldir's types. watch("qml") above reruns this script when one
    // is added or removed.
    let mut mjs: Vec<String> = std::fs::read_dir("qml")
        .expect("qml dir")
        .map(|entry| entry.expect("qml entry").path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("mjs"))
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    mjs.sort();
    assert!(
        mjs.iter().all(|m| std::path::Path::new(m)
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.chars().next())
            .is_some_and(|c| !c.is_uppercase())),
        "a qml/*.mjs module's name must start in lowercase (an uppercase one would become a QML type in qmldir): {mjs:?}"
    );
    for file in &resources {
        watch(file);
    }
    // OST's strings keyed to Teams' string ids (i18n/l10n.py writes them;
    // the engine's translator, teams_cli::i18n, compiles them in). The
    // translations are built on the device from Teams' own resources
    // (api::teams_strings).
    println!("cargo:rerun-if-changed=i18n/ids.json");
    println!("cargo:rerun-if-changed=i18n/teams_resources.json");
    // Help (F1): the articles in docs/help, compiled in (Help works
    // offline); OUT_DIR/help_files.rs lists them for src/help_bundle.rs.
    {
        let root = std::path::Path::new("../docs/help");
        println!("cargo:rerun-if-changed=../docs/help");
        let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
        if let Ok(cats) = std::fs::read_dir(root) {
            for cat in cats.flatten() {
                if !cat.path().is_dir() {
                    continue;
                }
                println!("cargo:rerun-if-changed={}", cat.path().display());
                for f in std::fs::read_dir(cat.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                {
                    let p = f.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("md") {
                        let rel = format!(
                            "{}/{}",
                            cat.file_name().to_string_lossy(),
                            f.file_name().to_string_lossy()
                        );
                        files.push((rel, std::fs::canonicalize(&p).expect("help article")));
                    }
                }
            }
        }
        files.sort();
        let list: String = files
            .iter()
            .map(|(rel, abs)| {
                format!(
                    "    ({rel:?}, include_str!({:?})),\n",
                    abs.display().to_string()
                )
            })
            .collect();
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"))
            .join("help_files.rs");
        write_if_changed(
            &out,
            format!("pub static FILES: &[(&str, &str)] = &[\n{list}];\n").as_bytes(),
        );
    }
    resources.sort();
    let module = singletons.into_iter().fold(
        QmlModule::new("com.ost.desktop").qml_files(qml),
        |module, file| module.qml_file(QmlFile::from(file).singleton(true)),
    );
    let module = mjs.iter().fold(module, |module, file| {
        module.qml_file(QmlFile::from(file.as_str()))
    });
    // qt-build-utils runs qmlcachegen before qmltyperegistrar writes this
    // build's plugin.qmltypes, so an incremental build would compile the
    // QML against the previous build's types: after a Rust QObject gains a
    // property or method, the compiled QML calls the wrong meta-method
    // index and crashes. Without the old file, every build compiles as a
    // clean one does.
    if let Some(out) = std::env::var_os("OUT_DIR") {
        let stale = std::path::Path::new(&out)
            .join("qt-build-utils/qml_modules/com/ost/desktop/plugin.qmltypes");
        let _ = std::fs::remove_file(stale);
    }
    // The clip recorder's effects are fragment shaders (shaders/*.frag),
    // and VideoFrame draws with a shader pair of its own (video_frame.*),
    // baked for Qt's RHI with qsb (Debian/Ubuntu: qt6-shader-baker; Arch:
    // qt6-shadertools) into OUT_DIR and served beside the QML as
    // shaders/<name>.frag.qsb.
    let shader_qrc = bake_shaders();
    // Qt WebEngine isn't linked: QML loads it (its QtWebEngine import) the
    // first time a web page is shown, so an idle OST doesn't hold its
    // libraries (TASK-0492; src/webengine.cpp).
    // By default cxx-qt-build exports a crate's C++ headers and watches the
    // whole crate folder for them. This crate has no headers, so that watch
    // only made editing a test, a package file or anything else under
    // desktop/ rerun this script (every QML file and the C++ again). The
    // paths this script uses are watched one by one instead.
    let builder = CxxQtBuilder::new_qml_module(module)
        .crate_include_root(None)
        .file("src/backend.rs")
        .file("src/backend_calendar.rs")
        .file("src/backend_settings.rs")
        .file("src/backend_files.rs")
        .file("src/backend_app_host.rs")
        .file("src/backend_chat.rs")
        .file("src/backend_calling.rs")
        .file("src/backends_registry.rs")
        .file("src/video_item.rs")
        .file("src/key_typer.rs")
        .file("src/window_tool.rs")
        .file("src/rich_text.rs")
        .file("src/clip_frames.rs")
        .file("src/clip_mask.rs")
        .file("src/camera_feed.rs")
        .file("src/web_sso.rs")
        .qt_module("Quick")
        // The QML engine's guarded network access (src/netguard.cpp).
        .qt_module("Network")
        .qt_module("QuickControls2")
        .qt_module("Multimedia")
        .qrc_resources(resources)
        .qrc(&shader_qrc);
    // The C++ side's test-harness-only code (diagnostics and test hooks)
    // is compiled only into harness builds (`harness`, above), as the Rust
    // side's is.
    // The C++ compiler, as this build runs it, for the broker plugin below.
    let mut cxx: Option<std::process::Command> = None;
    // SAFETY: only adds source files and include paths to the C++ build
    // (and reads its compiler from a copy).
    let builder = unsafe {
        builder.cc_builder(|cc| {
            let mut copy = cc.clone();
            copy.cpp(true);
            cxx = Some(copy.get_compiler().to_command());
            if harness {
                cc.define("OST_TEST_HARNESS", None);
            }
            cc.file("src/webengine.cpp");
            cc.file("src/native.cpp");
            cc.file("src/netguard.cpp");
            cc.file("src/i18n.cpp");
            cc.file("src/richtext.cpp");
            cc.file("src/clipframes.cpp");
            cc.file("src/clipmask.cpp");
            cc.file("src/camerafeed.cpp");
            cc.file("src/clipedit.cpp");
            cc.file("src/vfxplayer.cpp");
            cc.file("src/ffmpeg_lazy.cpp");
            cc.file("src/vfxpicture.cpp");
            cc.file("src/videonode.cpp");
            // videonode.h, for video_item.rs's bridge.
            cc.include(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        })
    };
    println!("cargo::rerun-if-changed=src/webengine.cpp");
    println!("cargo::rerun-if-changed=src/native.cpp");
    println!("cargo::rerun-if-changed=src/netguard.cpp");
    println!("cargo::rerun-if-changed=src/i18n.cpp");
    println!("cargo::rerun-if-changed=src/richtext.cpp");
    println!("cargo::rerun-if-changed=src/clipframes.cpp");
    println!("cargo::rerun-if-changed=src/clipmask.cpp");
    println!("cargo::rerun-if-changed=src/camerafeed.cpp");
    println!("cargo::rerun-if-changed=src/clipedit.cpp");
    println!("cargo::rerun-if-changed=src/vfxplayer.cpp");
    println!("cargo::rerun-if-changed=src/ffmpeg_lazy.cpp");
    println!("cargo::rerun-if-changed=src/ffmpeg_lazy.h");
    println!("cargo::rerun-if-changed=src/vfxpicture.cpp");
    println!("cargo::rerun-if-changed=src/videonode.cpp");
    println!("cargo::rerun-if-changed=src/videonode.h");
    println!("cargo::rerun-if-changed=src/wayland_decorations.h");
    build_websso_plugin(cxx);
    // Packed relative relocations (DT_RELR, glibc 2.36 and binutils 2.38;
    // every package targets glibc 2.43 or later): the binary's 11 MB of
    // R_X86_64_RELATIVE entries, read at every start and then kept resident
    // as part of its pages, become a bitmap of about 1% that size
    // (TASK-0492).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        println!("cargo::rustc-link-arg=-Wl,-z,pack-relative-relocs");
    }
    // The functions OST runs once it's idle after the away trim, then those
    // of its start-up, laid out first and together in .text
    // (link-order.txt.gz, from an Intel PT trace by
    // tools/perf/link_order_profile.sh; TASK-0589): idle
    // brings back fewer of the binary's pages, and a cold start reads fewer.
    // lld's (and mold's) --symbol-ordering-file. Names a build no longer has
    // are skipped; new functions just don't get a place. OST_LINK_ORDER=0,
    // or a linker without the option, leaves it out.
    println!("cargo::rerun-if-changed=link-order.txt.gz");
    println!("cargo::rerun-if-env-changed=OST_LINK_ORDER");
    let flags = std::env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    if std::env::var("TARGET").as_deref() == Ok("x86_64-unknown-linux-gnu")
        && std::env::var("PROFILE").as_deref() == Ok("release")
        && std::env::var("OST_LINK_ORDER").as_deref() != Ok("0")
    {
        let gz = concat!(env!("CARGO_MANIFEST_DIR"), "/link-order.txt.gz");
        let order = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"))
            .join("link-order.txt");
        let unpacked = std::process::Command::new("gzip")
            .args(["-dc", gz])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .is_some_and(|o| std::fs::write(&order, o.stdout).is_ok());
        // Only when the link takes the option. qt-build-utils (above) links
        // with lld, gold or mold when the system's ld is GNU ld.bfd, in that
        // order of what's installed; lld and mold read the order, GNU ld and
        // gold don't, and the build then goes on without it. A trivial
        // program linked the same way answers.
        // (As qt-build-utils asks: a tool is there when it runs at all; lld's
        // generic driver answers --help with an error.)
        let help = |cmd: &str| {
            std::process::Command::new(cmd)
                .arg("--help")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let fuse = if flags.contains("-fuse-ld") {
            None
        } else if help("ld").is_some_and(|h| {
            h.contains("symbolsrec") || h.contains("verilog") || h.contains("tekhex")
        }) {
            if help("lld").is_some() {
                Some("-Clink-arg=-fuse-ld=lld")
            } else if help("ld.gold").is_some() {
                Some("-Clink-arg=-fuse-ld=gold")
            } else if help("mold").is_some() {
                Some("-Clink-arg=-fuse-ld=mold")
            } else {
                None
            }
        } else {
            None
        };
        let supported = unpacked && {
            let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
            let probe = out.join("link-order-probe.rs");
            std::fs::write(&probe, "fn main() {}\n").is_ok()
                && std::process::Command::new(
                    std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into()),
                )
                .args(flags.split('\x1f').filter(|f| !f.is_empty()))
                .args(fuse)
                .arg("-o")
                .arg(out.join("link-order-probe"))
                .arg(format!(
                    "-Clink-arg=-Wl,--symbol-ordering-file={}",
                    order.display()
                ))
                .arg("-Clink-arg=-Wl,--no-warn-symbol-ordering")
                .arg(&probe)
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        if supported {
            println!(
                "cargo::rustc-link-arg=-Wl,--symbol-ordering-file={}",
                order.display()
            );
            println!("cargo::rustc-link-arg=-Wl,--no-warn-symbol-ordering");
        } else {
            println!(
                "cargo::warning=no link order (link-order.txt.gz not unpacked, or the linker doesn't take one)"
            );
        }
    }
    // The clip editor renders, and video backgrounds play, with FFmpeg's
    // libraries (as Qt Multimedia does), opened when first used
    // (src/ffmpeg_lazy.cpp), so OST doesn't link them: loaded at start,
    // they and their own ~140 libraries held 6.4 MB at idle (TASK-0492).
    // FFmpeg's headers where a distribution keeps them outside the default
    // include path (openSUSE: /usr/include/ffmpeg), as its pkg-config says,
    // or the AppImage's FFmpeg build's (desktop/packaging/build-ffmpeg.sh,
    // through PKG_CONFIG_PATH): their major versions are the sonames
    // ffmpeg_lazy.cpp opens.
    println!("cargo::rerun-if-env-changed=PKG_CONFIG_PATH");
    let ffmpeg_includes: Vec<String> = std::process::Command::new("pkg-config")
        .arg("--cflags-only-I")
        .args([
            "libavfilter",
            "libavformat",
            "libavcodec",
            "libavutil",
            "libswscale",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .filter_map(|f| f.strip_prefix("-I"))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    // SAFETY: only adds include paths to the C++ build.
    let builder = unsafe {
        builder.cc_builder(|cc| {
            for p in &ffmpeg_includes {
                cc.include(p);
            }
        })
    };
    builder.build();
    // Every .mjs module was compiled into the binary (TASK-0767): with
    // qmlcachegen's unit missing, Qt would compile that module from source
    // at every start again.
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    for m in &mjs {
        let name = std::path::Path::new(m).file_name().expect("mjs file name");
        let unit = out
            .join("qmlcachegen/com/ost/desktop")
            .join(format!("{}.cpp", name.to_string_lossy()));
        assert!(
            std::fs::metadata(&unit).is_ok_and(|md| md.len() > 0),
            "{m} wasn't compiled ahead of time (no {})",
            unit.display()
        );
    }
    // Reproducible builds (docs/security/reproducible-builds.md):
    // cxx-qt-build keeps the Qt modules in a HashSet, so it names their
    // libraries to the linker in a different order on every run, and the
    // binary's NEEDED entries and symbol versions follow that order. rustc
    // keeps the last of a library's repeated `-l`s, so naming them all again
    // here, in a fixed order (the order the libraries depend on each
    // other), gives every build the same link line.
    if !cfg!(target_os = "macos") {
        for m in [
            "QuickControls2",
            "Multimedia",
            "Quick",
            "OpenGL",
            "Qml",
            "Network",
            "Gui",
            "Core",
        ] {
            println!("cargo::rustc-link-lib=Qt6{m}");
        }
    }
}

/// Rerun this build script when a file or directory under `path` changes.
fn watch(path: impl AsRef<std::path::Path>) {
    println!("cargo::rerun-if-changed={}", path.as_ref().display());
}

/// Bake shaders/*.frag and *.vert with Qt's qsb; the .qrc listing them.
fn bake_shaders() -> std::path::PathBuf {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("shaders");
    std::fs::create_dir_all(&out).expect("shader dir");
    println!("cargo::rerun-if-changed=shaders");
    let mut qsb = None;
    let mut files: Vec<String> = Vec::new();
    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir("shaders")
        .expect("shaders")
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for src in entries {
        if !matches!(
            src.extension().and_then(|e| e.to_str()),
            Some("frag" | "vert")
        ) {
            continue;
        }
        println!("cargo::rerun-if-changed={}", src.display());
        sources.push(src.clone());
        let name = format!("{}.qsb", src.file_name().unwrap().to_string_lossy());
        let dst = out.join(&name);
        let entry = format!(
            "    <file alias=\"shaders/{name}\">{}</file>\n",
            dst.display()
        );
        // Baked already, after the shader (and this script, which holds
        // qsb's options) last changed: nothing to do. This script reruns
        // whenever any QML file changes, so qsb isn't run every time.
        if baked_after(&dst, &[&src, std::path::Path::new("build.rs")]) {
            files.push(entry);
            continue;
        }
        let qsb = qsb.get_or_insert_with(|| {
            find_qsb().expect("qsb (Qt Shader Tools) is needed to build OST: install qt6-shader-baker (Debian/Ubuntu) or qt6-shadertools (Arch)")
        });
        // Baked beside it first: the .qsb files are watched (through the
        // .qrc), so rewriting one unchanged would rerun this script at
        // every build.
        let baked = out.join(format!("{name}.new"));
        // A material's vertex shader also needs the batchable variant
        // (-b) that Qt Quick's batch renderer asks for.
        let vertex = src.extension().and_then(|e| e.to_str()) == Some("vert");
        let ok = std::process::Command::new(&*qsb)
            .args(vertex.then_some("-b"))
            .args([
                "--glsl",
                "100es,120,150",
                "--hlsl",
                "50",
                "--msl",
                "12",
                "-o",
            ])
            .arg(&baked)
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "qsb failed on {}", src.display());
        write_if_changed(&dst, &std::fs::read(&baked).expect("baked shader"));
        let _ = std::fs::remove_file(&baked);
        backdate(&dst, &[&src, std::path::Path::new("build.rs")]);
        files.push(entry);
    }
    let qrc = out.join("shaders.qrc");
    write_if_changed(
        &qrc,
        format!(
            "<RCC>\n  <qresource prefix=\"/qt/qml/com/ost/desktop\">\n{}  </qresource>\n</RCC>\n",
            files.concat()
        )
        .as_bytes(),
    );
    let mut inputs = vec![std::path::Path::new("build.rs")];
    inputs.extend(sources.iter().map(|p| p.as_path()));
    backdate(&qrc, &inputs);
    qrc
}

/// Give `out`, a file this script wrote into OUT_DIR that cargo watches,
/// the time of the newest of `inputs` (what it was made from). cargo reruns
/// this script when a watched file is newer than the script's last start,
/// and a file written during the run always is: so the first build in a
/// fresh target folder (every CI job) left the script stale, and the next
/// cargo command (CI's `cargo test` after `cargo build`) ran it again,
/// every QML file's C++ included (TASK-0668). Dated by its inputs it stays
/// fresh, and still no older than they are (baked_after).
fn backdate(out: &std::path::Path, inputs: &[&std::path::Path]) {
    let newest = inputs
        .iter()
        .filter_map(|i| std::fs::metadata(i).and_then(|m| m.modified()).ok())
        .max();
    if let Some(time) = newest {
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .open(out)
            .and_then(|f| f.set_modified(time));
    }
}

/// Whether `out` exists and was written no earlier than every one of
/// `inputs` (a missing input or time counts as not).
fn baked_after(out: &std::path::Path, inputs: &[&std::path::Path]) -> bool {
    let time = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let Some(t) = time(out) else { return false };
    inputs.iter().all(|i| time(i).is_some_and(|ti| ti <= t))
}

/// Write `path` only when its content differs, so its time stays put
/// otherwise: cargo reruns this script when a watched path is newer than
/// its last run, and rustc rebuilds the crate when an included file is.
fn write_if_changed(path: &std::path::Path, contents: &[u8]) {
    if std::fs::read(path).is_ok_and(|old| old == contents) {
        return;
    }
    std::fs::write(path, contents).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// The identity broker's sign-in plugin (src/websso_plugin.cpp;
/// TASK-0773): a shared library of its own, linked against Qt WebEngine,
/// which ost-desktop doesn't link (TASK-0492). Built as libost-websso.so
/// beside ost-desktop in cargo's target folder (target/<profile>/), where
/// a cargo build finds it and each package takes it from, into its
/// private library folder (lib/ost-desktop). src/webengine.cpp loads it
/// only once the broker has given a cookie (src/web_sso.rs). Linux only,
/// and only where Qt WebEngine's headers and libraries are found: a build
/// without them has no plugin, and OST then never looks for the broker.
fn build_websso_plugin(cxx: Option<std::process::Command>) {
    println!("cargo::rerun-if-changed=src/websso_plugin.cpp");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let Some(mut cmd) = cxx else { return };
    let path = std::path::PathBuf::from;
    // Qt's headers and libraries: qmake's, then pkg-config's (a Qt
    // WebEngine installed apart from the rest of Qt, as Flatpak's BaseApp).
    let pkg = |flag: &str, prefix: &str| -> Vec<String> {
        std::process::Command::new("pkg-config")
            .args([flag, "Qt6WebEngineQuick"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .split_whitespace()
                    .filter_map(|f| f.strip_prefix(prefix).map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut header_dirs: Vec<std::path::PathBuf> = qmake_query("QT_INSTALL_HEADERS")
        .into_iter()
        .map(path)
        .collect();
    for d in pkg("--cflags-only-I", "-I") {
        let d = path(d);
        // pkg-config names each module's own folder; Qt's includes want
        // the folder above it as well.
        if let Some(parent) = d.parent().filter(|_| d.ends_with("QtWebEngineQuick")) {
            header_dirs.push(parent.to_path_buf());
        }
        header_dirs.push(d);
    }
    let mut lib_dirs: Vec<std::path::PathBuf> = qmake_query("QT_INSTALL_LIBS")
        .into_iter()
        .map(path)
        .collect();
    lib_dirs.extend(pkg("--libs-only-L", "-L").into_iter().map(path));
    let profile_h = "QtWebEngineQuick/qquickwebengineprofile.h";
    let webengine_headers = header_dirs.iter().find(|d| d.join(profile_h).exists());
    let webengine_libs = lib_dirs
        .iter()
        .find(|d| d.join("libQt6WebEngineQuick.so").exists());
    let (Some(webengine_headers), Some(webengine_libs)) = (webengine_headers, webengine_libs)
    else {
        println!(
            "cargo::warning=Qt WebEngine's headers or libraries weren't found: this build has no identity-broker sign-in (TASK-0773)"
        );
        return;
    };
    let out = path(std::env::var("OUT_DIR").expect("OUT_DIR")).join("libost-websso.so");
    cmd.args([
        "-std=c++20",
        "-fPIC",
        "-shared",
        "-O2",
        "-fvisibility=hidden",
    ]);
    cmd.args(["-fvisibility-inlines-hidden", "-DQT_NO_DEBUG"]);
    // Qt's headers as system headers, the base folder and each module's.
    let mut include = |d: &std::path::Path| {
        cmd.arg("-isystem").arg(d);
    };
    for dir in header_dirs.iter().filter(|d| d.join("QtCore").is_dir()) {
        include(dir.as_path());
        for module in [
            "QtCore",
            "QtGui",
            "QtNetwork",
            "QtQml",
            "QtWebEngineCore",
            "QtWebEngineQuick",
        ] {
            if dir.join(module).is_dir() {
                include(dir.join(module).as_path());
            }
        }
    }
    include(webengine_headers.as_path());
    cmd.arg("src/websso_plugin.cpp").arg("-o").arg(&out);
    cmd.arg("-L").arg(webengine_libs);
    for dir in lib_dirs.iter().filter(|d| *d != webengine_libs) {
        cmd.arg("-L").arg(dir);
    }
    // Every symbol resolved at this link (none left for the process to
    // supply), and no symbol table or debug sections to carry.
    cmd.args(["-Wl,-z,defs", "-Wl,--as-needed", "-s"]);
    cmd.args([
        "-lQt6WebEngineQuick",
        "-lQt6WebEngineCore",
        "-lQt6Qml",
        // (QNetworkCookie: the credential is a cookie.)
        "-lQt6Network",
        "-lQt6Core",
    ]);
    let status = cmd.status().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(
        status.success(),
        "building src/websso_plugin.cpp failed: {cmd:?}"
    );
    // Beside ost-desktop: OUT_DIR is
    // <target>/[<triple>/]<profile>/build/<crate>-<hash>/out.
    let beside = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR"))
        .ancestors()
        .nth(3)
        .map(|profile| profile.join("libost-websso.so"))
        .expect("OUT_DIR is inside cargo's target folder");
    std::fs::copy(&out, &beside).unwrap_or_else(|e| panic!("{}: {e}", beside.display()));
}

/// Qt's qmake -query values for `key`: from $QMAKE (as cxx-qt-build uses
/// it), qmake6 and qmake.
fn qmake_query(key: &str) -> Vec<String> {
    println!("cargo::rerun-if-env-changed=QMAKE");
    let mut qmakes: Vec<std::ffi::OsString> = Vec::new();
    if let Some(q) = std::env::var_os("QMAKE").filter(|q| !q.is_empty()) {
        qmakes.push(q);
    }
    qmakes.extend(["qmake6", "qmake"].map(std::ffi::OsString::from));
    let mut out = Vec::new();
    for qmake in qmakes {
        if let Ok(o) = std::process::Command::new(&qmake)
            .args(["-query", key])
            .output()
            && o.status.success()
        {
            let d = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !d.is_empty() && !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

fn find_qsb() -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    for key in [
        "QT_HOST_BINS",
        "QT_HOST_LIBEXECS",
        "QT_INSTALL_BINS",
        "QT_INSTALL_LIBEXECS",
    ] {
        dirs.extend(qmake_query(key).into_iter().map(std::path::PathBuf::from));
    }
    dirs.extend(
        [
            "/usr/lib/qt6/bin",
            "/usr/lib/qt6/libexec",
            "/usr/lib/x86_64-linux-gnu/qt6/bin",
            "/usr/lib/x86_64-linux-gnu/qt6/libexec",
        ]
        .map(std::path::PathBuf::from),
    );
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.into_iter()
        .map(|d| d.join("qsb"))
        .find(|p| p.is_file())
}
