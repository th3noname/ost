// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Calling domain (docs/desktop-backend.md), first part: your devices
//! and media (cameras and their controls, microphones and speakers, the
//! audio test, ringer, noise suppression, music mode, spatial audio), video
//! backgrounds and filters, avatars, and voice and face recognition.
//! QML: `callBackend` (Main.qml).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// The pre-join's "Test mic and speaker" (audio_test_tone /
        /// audio_test_monitor): {tone: "" | "loading" | "playing" |
        /// "error", monitor: "" | "starting" | "ready" | "error"}.
        #[qproperty(QString, audio_test_json)]
        /// Settings ▸ Recognition: {loaded, voice, voiceRecording, face,
        /// faceCapture, passiveVoice, error, busy}.
        #[qproperty(QString, recognition_json)]
        /// An incoming call is ringing here (the ringer plays).
        #[qproperty(bool, ringer_on)]
        /// "", "ringing", "connecting", "connected" or "ended".
        #[qproperty(QString, call_state)]
        #[qproperty(QString, call_peer)]
        #[qproperty(QString, call_peer_id)]
        #[qproperty(bool, call_video_offered)]
        /// The current call can carry our video, and whether the camera is on.
        #[qproperty(bool, call_can_video)]
        #[qproperty(bool, call_camera_on)]
        /// The global call keys the desktop bound: a JSON list of ids ("[]"
        /// once the portal went away or refused them; "" before binding).
        #[qproperty(QString, global_shortcuts_bound)]
        /// The camera is being turned on (Teams' "Turning on camera…").
        #[qproperty(bool, call_camera_pending)]
        /// Another app has the camera (Teams' "in use by another app" reason,
        /// after its fifth failed start in this call).
        #[qproperty(bool, call_camera_busy)]
        /// The call is a Teams meeting (joined from its link).
        #[qproperty(bool, call_meeting)]
        /// The meeting's participants: [{id, name, role, active, server_muted, muted, …}].
        #[qproperty(QString, call_roster_json)]
        /// Whose camera shows where in a meeting: {mri: frame key}.
        #[qproperty(QString, call_video_json)]
        /// The meeting's dominant speaker (the media processor's history).
        #[qproperty(QString, call_speaker_mri)]
        /// The media processor's dominant speaker history, most recent
        /// first: [mri] (Teams' stage swaps speakers into view by it).
        #[qproperty(QString, call_speakers_json)]
        /// Who is speaking now (Teams' voice-level outline): [mri].
        #[qproperty(QString, call_speaking_json)]
        /// Sign language mode: who is actively signing now (their data
        /// channel events, and ours as we send them): [mri].
        #[qproperty(QString, call_signing_json)]
        /// The meeting has muted us.
        #[qproperty(bool, call_muted_by_meeting)]
        /// You're talking with the mic off (Teams' DeviceSpeakWhileMuted:
        /// two of the last three seconds loud while muted).
        #[qproperty(bool, call_speaking_while_muted)]
        /// Who is in the open chat's call while we aren't: [{id, name}].
        #[qproperty(QString, chat_live_roster_json)]
        /// Bumped when the meeting mutes us while we're talking (Teams'
        /// "You've been muted" alert).
        #[qproperty(i32, call_muted_remotely)]
        /// Teams' network strength for the call: "Good", "Poor" or "Bad".
        #[qproperty(QString, call_network_strength)]
        /// The speech service heard another language than the meeting's
        /// spoken language (TASK-0646): JSON {detected, current, speaker,
        /// at}, or "".
        #[qproperty(QString, call_language_mismatch)]
        /// The meeting is locked (Teams' Lock the meeting).
        #[qproperty(bool, call_meeting_locked)]
        /// The meeting's updates (roster pushes) aren't reaching OST, so
        /// it can't show who joins or whether it's recorded (TASK-0876).
        #[qproperty(bool, call_roster_pushes_missing)]
        /// The call is a scheduled meeting joined from its link (not a
        /// chat's group call or Meet now).
        #[qproperty(bool, call_scheduled)]
        /// The call is a channel's Meet now: a meeting, ad hoc (Teams shows
        /// it a meeting's controls but Notes).
        #[qproperty(bool, call_adhoc_meeting)]
        /// The meeting is a Meet now (its meetingType MeetNow): Teams'
        /// ad hoc meeting, so its stage asks you to invite people and it
        /// opens with the invite dialog (or People) on landing.
        #[qproperty(bool, call_meet_now)]
        /// The call is a group call, not a meeting: a 1:1 call someone was
        /// invited into (Teams' People pane then says "Currently in this
        /// call" and lists "People added to the chat").
        #[qproperty(bool, call_group)]
        /// People invited into the call from the People pane who are still
        /// being rung: [{id, name}] (Teams' "Calling...").
        #[qproperty(QString, call_invites_json)]
        /// Held in a meeting's lobby (call_state "lobby"): someone is in
        /// the meeting, so Teams says they'll let you in shortly.
        #[qproperty(bool, call_lobby_presenter)]
        /// What attendees may not do (bits: mic 1, camera 2, chat 4).
        #[qproperty(i32, call_attendee_restrictions)]
        /// The call is Teams' test call (Settings > Devices > Make a test
        /// call): the Echo bot's group call.
        #[qproperty(bool, call_test)]
        /// The computer's sound is shared (Include sound).
        #[qproperty(bool, call_share_sound)]
        /// Presenting (presenting.rs): our presenter mode, Add background,
        /// Optimize, and give / take control's state.
        #[qproperty(QString, call_presenting_json)]
        /// Content-sharing sessions (content_share.rs): Whiteboard,
        /// PowerPoint Live, Excel Live, Annotate — ours and others'.
        #[qproperty(QString, call_content_json)]
        /// The test call's report once it ends (Teams' Post EchoBot
        /// Calling Screen): [{kind, title, problems}] for Microphone,
        /// Speaker, Camera and Network; empty while it runs.
        #[qproperty(QString, call_test_report)]
        /// Teams' bar shows its AI indicator in this meeting.
        #[qproperty(bool, call_ai_indicator)]
        /// AI is available in the meeting (copilotMode Enabled).
        #[qproperty(bool, call_ai_available)]
        /// The meeting's Copilot runs without a saved transcript (Allow
        /// Copilot "Only during the meeting": copilotMode "Enabled").
        #[qproperty(bool, call_copilot_only)]
        /// Copilot runs in the meeting (the recorder's `copilot`
        /// processing mode is active).
        #[qproperty(bool, call_copilot_running)]
        /// The meeting's Facilitator is enabled.
        #[qproperty(bool, call_ai_facilitator)]
        /// Facilitator may speak (More ▸ Facilitator ▸ Enable voice).
        #[qproperty(bool, call_ai_facilitator_voice)]
        /// Everyone can present in the meeting (Teams then shows the
        /// meeting timer).
        #[qproperty(bool, call_everyone_presents)]
        /// What the meeting says about sharing (JSON
        /// teams_cli::calling::share_gate::MeetingShare; "" until it says).
        #[qproperty(QString, call_share_meeting)]
        /// The meeting server-muted our sharing.
        #[qproperty(bool, call_sharing_server_muted)]
        /// People may change their display name for the meeting (its
        /// enableParticipantRenaming): Edit display name.
        #[qproperty(bool, call_participant_renaming)]
        /// The meeting turned reactions off (its allowTeamsMeetingReactions
        /// false; on when it doesn't say). TASK-0642.
        #[qproperty(bool, call_reactions_off)]
        /// The tenant limits presenters (isPresenterCapabilitiesReduced).
        #[qproperty(bool, call_presenter_limited)]
        /// Attendee names are hidden (maskIdentitiesForRole).
        #[qproperty(bool, call_identities_masked)]
        /// A compliance-recording bot's state ({bot, state, targets}, "" when
        /// none): Teams' org-policy recording notice. TASK-0642.
        #[qproperty(QString, call_compliance_json)]
        /// The meeting's transcript (or Copilot's) runs: AI is on.
        #[qproperty(bool, call_ai_on)]
        /// Teams' recording indicator: "Transcribing", "Recording",
        /// "RecordingAndTranscribing" or "" (nothing runs).
        #[qproperty(QString, call_recording_state)]
        /// Its tooltip ("Transcription started by …").
        #[qproperty(QString, call_recording_tip)]
        /// What the call recorder waits to start once the meeting goes
        /// live (an auto-recorded event's green room): "RecordingAndTranscript",
        /// "Recording", "Transcript" or "".
        #[qproperty(QString, call_recording_waiting)]
        /// Teams' recording notice: {key, title, text (HTML)} while a
        /// recording or transcript runs ("" otherwise); a new key shows it
        /// again (another start).
        #[qproperty(QString, call_recording_notice)]
        /// The meeting needs our agreement to be recorded and we haven't
        /// given it (Teams' consentRequiredAndNotGiven): the mic, camera
        /// and sharing stay off until we agree.
        #[qproperty(bool, call_recording_consent_required)]
        /// The meeting asks participants to agree to recording (Teams asks
        /// whoever starts it "First we'll need everyone to agree").
        #[qproperty(bool, call_recording_consent_enabled)]
        /// Teams' Meeting info pane: {title, hours, schedule, location,
        /// body (HTML), canCopy}, or "" before it's loaded.
        #[qproperty(QString, call_meeting_info_json)]
        /// Teams' phone audio for the meeting: {available, dialIn,
        /// dialOut, dial: {toll, tollFree, conferenceText, localNumbersUrl,
        /// tollAria, …} or null, state: "" | "connecting" | "connected" |
        /// "failed", number (as shown), error (Teams' message)}.
        #[qproperty(QString, call_phone_json)]
        /// Teams' Interpreter in the meeting (calling::ai_interpreter):
        /// {available, on, forAll, groups: [{id, label}], myGroup,
        /// myLanguage, language, voice, balance, interpreter (sources in
        /// our group), busy, error}.
        #[qproperty(QString, call_interpreter_json)]
        /// A town hall or webinar (calling::live_event): {townHall,
        /// webinar, staging, phase, seq, attendeeView, qna, reactions,
        /// busy ("" | "starting" | "ending"), failed ("" | "start" | "end")},
        /// or "" for other calls.
        #[qproperty(QString, call_event_json)]
        /// Watching a town hall as its attendee (calling::live_stream):
        /// {lobby (the event hasn't started), url (OST's loopback address
        /// for the stream, "" until offered), player (Teams' player type)},
        /// or "" when the call isn't a stream.
        #[qproperty(QString, call_stream_json)]
        /// The pre-join window's Phone audio for the meeting being joined:
        /// {checked (Teams' "Checking for dial-in info…" until true),
        /// available}.
        #[qproperty(QString, prejoin_phone_json)]
        /// The call this account is in on another device that every window's
        /// banner offers ("You're in <title> on another device. Want to join
        /// on this one?"): api::active_calls::UserCall as JSON ({id, thread,
        /// message, participants, organizer, tenant, joined}), "" for none.
        #[qproperty(QString, other_device_call_json)]
        /// The pre-join window's town hall facts once its call is preheated
        /// ({joinAs: "Organizer" | "Presenter"}, "" otherwise): Teams'
        /// split Join now ("Join as Organizer" / "Preview as Attendee") for
        /// a town hall's organizers and presenters.
        #[qproperty(QString, prejoin_event_json)]
        /// The meeting the pre-join's preheated call joined, from its
        /// details ({title, start, end}; "" until known): what Teams'
        /// pre-join shows for a meeting opened from a link.
        #[qproperty(QString, prejoin_info_json)]
        /// The pre-join's CAPTCHA (TASK-0625): {loading, error, dataUrl,
        /// kind ("Visual" / "Audio")}, "" when none was asked for.
        #[qproperty(QString, prejoin_captcha_json)]
        /// The meeting's notes link the call shares (its
        /// collabResources.notes meeting state), "" until someone made them.
        #[qproperty(QString, call_notes_url)]
        /// Why the service ended the last call when Teams shows a screen
        /// for it: "deniedFromLobby", "notAdmittedForLongTime", "removed"
        /// or "".
        #[qproperty(QString, call_end_reason)]
        /// Who answered the call on another device or line, for the
        /// "acceptedElsewhere" end screen ("" when Teams doesn't say who).
        #[qproperty(QString, call_answered_by)]
        /// The meeting's options as Teams' Controls menu reads them:
        /// {options: [...] (name, type, values, currentValue, isDisabled),
        /// error} or "" before they load.
        #[qproperty(QString, call_controls_json)]
        /// Settings ▸ Privacy ▸ Diagnostic data viewer: {enabled,
        /// connectionString, state, connectedAt, events} (api::ddv).
        #[qproperty(QString, ddv_json)]
        /// Voice isolation: {profile (a voice profile is loaded), on, mode
        /// ("Pns" or "Auto"), ready (its model loaded: until then calls get
        /// standard noise suppression)}.
        #[qproperty(QString, voice_isolation_json)]
        /// Teams' Transcript pane: [{id, kind (speech, started,
        /// stopped), userId, name, text, atMs}], oldest first.
        #[qproperty(QString, call_transcript_json)]
        /// Live captions: [{id, userId, name, text, rawText?, isFinal,
        /// atMs}], newest last (partials replaced as they're refined).
        #[qproperty(QString, call_captions_json)]
        /// You turned live captions on (the caption window shows).
        #[qproperty(bool, call_captions_on)]
        /// Call health's values: {values: {data-tid: {value, enabled}}}
        /// (call_health_refresh fills it).
        #[qproperty(QString, call_health_json)]
        /// The meeting timer (More ▸ Timer): {adhoc: Teams' timer object
        /// (remainingDuration as of lastEditMs), lastEditMs, totalMs,
        /// skewMs, sequence, live (it came in a live update), facilitator}.
        #[qproperty(QString, call_timer_json)]
        /// Real-time text is on in this call (Language and speech ▸ Turn
        /// on RTT for this call, or someone's words arrived): the captions
        /// window shows with its typing box.
        #[qproperty(bool, call_rtt_on)]
        /// You turned RTT on (its card says "enabled by you").
        #[qproperty(bool, call_rtt_initiator)]
        /// The privacy statement RTT's card links (the tenant's, else
        /// Microsoft's).
        #[qproperty(QString, call_privacy_url)]
        /// The meeting's spoken language for its captions ("en-us").
        #[qproperty(QString, call_captions_language)]
        /// Teams' calling accessibility settings (the callAccessibility
        /// user property): {startCaptionsAutomatically,
        /// profanityFilterEnabled, …}.
        #[qproperty(QString, call_accessibility_json)]
        /// More ▸ Settings ▸ Mute notifications: no message notifications
        /// for the rest of this call (calls and meetings still ring).
        #[qproperty(bool, call_notifications_muted)]
        /// More ▸ Settings ▸ Don't show chat bubbles (for this call).
        #[qproperty(bool, call_chat_bubbles_suppressed)]
        /// Bumped when the meeting is locked or unlocked while we're in it
        /// (Teams' "This meeting is locked." / "unlocked." notice).
        #[qproperty(i32, call_lock_notices)]
        /// Who presents their screen in the meeting (empty: nobody).
        #[qproperty(QString, call_share_mri)]
        /// Who waits in the meeting's lobby: [{id, name}].
        #[qproperty(QString, call_lobby_json)]
        /// The meeting's chat thread (for the call window's Chat pane).
        #[qproperty(QString, call_thread_id)]
        #[qproperty(bool, call_muted)]
        #[qproperty(bool, call_held)]
        #[qproperty(bool, call_held_by_peer)]
        /// A second call ringing while we're in a call (Teams' call waiting
        /// toast): {"name", "id", "video"}, or empty.
        #[qproperty(QString, call_waiting_json)]
        /// The ringing call's toast (Teams' header and lines, from the
        /// invitation: `call_toast::toast_json`), or empty.
        #[qproperty(QString, call_toast_json)]
        /// The frame a 1:1 call shows the other person's camera from: empty
        /// for "remote" (peer to peer), a receive slot's once the call runs
        /// on Teams' mixer (after a hold, TASK-0504).
        #[qproperty(QString, call_remote_frame)]
        /// The call is end-to-end encrypted (Teams' E2EE 1:1 call).
        #[qproperty(bool, call_e2ee)]
        /// Teams' end-to-end encryption verification numbers for the call
        /// (five 4-digit groups, space-separated; empty when not E2EE).
        #[qproperty(QString, call_e2ee_numbers)]
        /// The pickup code of the call you just parked ("" when none).
        #[qproperty(QString, call_park_code)]
        /// A transfer of this call: "transferring" while it's out, "failed"
        /// once the target didn't take it (the call stays held), "" else.
        #[qproperty(QString, call_transfer)]
        /// Another call of yours held for this one (call waiting): JSON
        /// {name, peerId}, or "" (Merge Calls, TASK-0631).
        #[qproperty(QString, call_held_call_json)]
        /// Every call held for a waiting one, the newest first: JSON
        /// [{name, peerId, callId, since, meeting}], or "" (the held-call
        /// bar, TASK-0631).
        #[qproperty(QString, call_held_calls_json)]
        /// The next "connected" is the same call carried on (a transfer,
        /// merge or park retrieve replaced it without closing the window),
        /// so the call clock keeps running instead of restarting.
        #[qproperty(bool, call_continues)]
        /// When the call shown connected (ms since the epoch; the window's
        /// clock): kept with a held call and given back when it returns.
        #[qproperty(f64, call_connected_at_ms)]
        /// The call is Teams' voicemail greeting call (Record a greeting):
        /// titled Voicemail, no Chat, People, hold, transfer or park.
        #[qproperty(bool, call_voicemail)]
        /// The call is Teams' test call to your intelligent call delegation
        /// (titled "Test call with your Call Delegation"; Mic, More, Leave).
        #[qproperty(bool, call_attendant_test)]
        /// Teams' isCallParkAvailable for you (park policy and Enterprise
        /// Voice), read as a call connects.
        #[qproperty(bool, call_can_park)]
        /// The consult call ({state, mri, name}: calling, connected,
        /// transferring, merging), or "".
        #[qproperty(QString, call_consult_json)]
        #[qproperty(bool, call_can_dtmf)]
        /// We can share our screen in this call, and whether we are.
        #[qproperty(bool, call_can_share)]
        #[qproperty(bool, call_sharing)]
        #[qproperty(bool, call_hand_raised)]
        #[qproperty(QString, call_options_url)]
        #[qproperty(QString, call_chat_url)]
        /// The meeting's link to share (Teams' Share invite), once joined.
        #[qproperty(QString, call_invite_url)]
        #[qproperty(bool, call_has_audio)]
        /// Room mode: the stage layout the call window shows ("gallery",
        /// "speaker", "focus") and whether content is on its stage, for a
        /// room remote (Teams Rooms' RemoteControllerCallState).
        #[qproperty(QString, room_remote_layout)]
        /// The Room Remote pane (Control Room System) as JSON: {view
        /// ("loading", "remote", "error", "left"), error, roomName, caps,
        /// state}.
        #[qproperty(QString, room_remote_json)]
        #[qproperty(bool, room_remote_content)]
        /// The 1:1 header's call button is Video call (the last call placed
        /// from it was one; Teams' mruChatHeaderCallOption).
        #[qproperty(bool, header_call_video)]
        /// The call's chat members, with presence (People pane: "People
        /// added to the chat").
        #[qproperty(QString, call_chat_members_json)]
        /// The People pane's not-in-call sections (TASK-0603): {invited:
        /// [{id, email, name, rsvp}] (the meeting's invitees from your
        /// calendar, Teams' "Others invited"), suggestions: [{id, name}]
        /// (a channel meeting's recent contributors)}.
        #[qproperty(QString, call_roster_extras_json)]
        /// The meeting's lobby chat thread (Teams' organizers messaging
        /// people in the lobby), once opened; "" otherwise.
        #[qproperty(QString, call_lobby_thread)]
        /// The breakout rooms this meeting assigns us: [{name, open,
        /// join_url, auto_move, move_jitter_ms}] ("" before any).
        #[qproperty(QString, call_breakout_json)]
        /// The meeting's breakout rooms as their organizer manages them:
        /// {rooms: [{name, thread, join_url, open, participants: [{mri,
        /// role}]}], settings: {allow_select, room_duration, allow_return,
        /// auto_move}, loaded} ("" before any).
        #[qproperty(QString, call_breakout_rooms_json)]
        /// A meeting chat's Breakout Rooms tab (before the meeting): the
        /// same as call_breakout_rooms_json, with its `thread`, `busy`
        /// and `error`.
        #[qproperty(QString, meeting_breakout_json)]
        /// The meeting's rooms from the call (its organizer's view):
        /// [{name, thread, join_url, open, invitees, auto_move,
        /// allow_return}] ("" before any).
        #[qproperty(QString, call_breakout_all_json)]
        /// The breakout room this call is: {closed, allow_return,
        /// main_join_url, move_jitter_ms} ("" in a main meeting).
        #[qproperty(QString, call_breakout_room_json)]
        /// The main meeting on hold while you're in one of its breakout
        /// rooms as its organizer: {title, url, since} ("" when none).
        #[qproperty(QString, call_held_meeting_json)]
        /// Calls history as JSON (newest first).
        #[qproperty(QString, calls_json)]
        /// The voicemail the Calls history's Details plays (TASK-0630):
        /// {key, transcript, confidence, durationS, audio (its file),
        /// isRead}; {key, error} when it can't be read; empty before.
        #[qproperty(QString, voicemail_json)]
        /// The recap of the call the Calls history's Details show
        /// (TASK-0630): {key (its call id), recap (recordings, transcript,
        /// subject...) or null}; empty before.
        #[qproperty(QString, call_recap_json)]
        /// The Transfer the call dialog's people (TASK-0622): {people:
        /// Teams' zero-query suggestions ({id, name, sub, guest}),
        /// suggested: Teams' Suggested list ({id, name})}; empty before.
        #[qproperty(QString, transfer_people_json)]
        type CallBackend = super::CallRust;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// A track of the recorder's music library, cached; music_ready
        /// (url, local file URL or "") follows.
        #[qinvokable]
        fn fetch_music(self: Pin<&mut CallBackend>, url: &QString);
        /// Teams' background catalog ([{id, name, animated, thumb}]) as
        /// loaded; when it isn't yet, loading starts and
        /// video_backgrounds_ready follows.
        #[qinvokable]
        fn video_backgrounds(self: Pin<&mut CallBackend>) -> QString;
        /// Your own backgrounds ([{id, thumb (file URL)}], oldest first).
        #[qinvokable]
        fn video_uploads(self: Pin<&mut CallBackend>) -> QString;
        /// Whether the background `id` is in use and shown: "ready",
        /// "failed" (it couldn't be loaded) or "loading" (Style my room's
        /// in-meeting Apply turns your video on only once it's ready).
        #[qinvokable]
        fn video_background_state(self: Pin<&mut CallBackend>, id: &QString) -> QString;
        /// Your organization's backgrounds ({loaded, images: [{id, name,
        /// isRequired, thumb (file URL)}]}, in the policy's order;
        /// TASK-0641) as loaded; until they have, a call loads them and
        /// video_tenant_backgrounds_ready follows.
        #[qinvokable]
        fn video_tenant_backgrounds(self: Pin<&mut CallBackend>) -> QString;
        /// What Teams' effects pane reads from ECS Calling for the
        /// backgrounds: {policy (customVideoBackgroundsFilterByPolicy:
        /// NoFilters, BlurOnly, BlurAndDefaultBackgrounds, AllFilters: the
        /// meeting policy's videoFiltersMode, else ECS'; AllFilters when
        /// neither has one, and then policySet is false),
        /// tenantOn, mandatoryTenant, requiredOn, bannerOn, mandatoryBlur,
        /// videoBackground, userUpload, greenScreenPref, extensibility,
        /// tenantCount}
        /// (TASK-0721). Once ECS loads, video_tenant_backgrounds_ready
        /// follows.
        #[qinvokable]
        fn video_background_policy(self: &CallBackend) -> QString;
        /// Person segmentation stopped (its model didn't load, or its worker
        /// stopped) and no camera's worker has delivered a mask since: a
        /// chosen background covers the whole video (TASK-1084).
        #[qinvokable]
        fn video_effects_stopped(self: &CallBackend) -> bool;
        /// Teams' Add new: keep the picture at `url` (a decoded file URL or
        /// a path) as one of your backgrounds, on a worker (decoding and
        /// scaling a large picture takes a while); `eventsReply(tag, …)`
        /// answers {id} or {error: Teams' message}.
        #[qinvokable]
        fn add_video_background(self: Pin<&mut CallBackend>, url: &QString, tag: &QString);
        /// Remove one of your backgrounds.
        #[qinvokable]
        fn remove_video_background(self: Pin<&mut CallBackend>, id: &QString) -> bool;
        /// Style my room (TASK-0778): {themes, generationLimit,
        /// storageLimit, generatedToday, parallel, asks, stills, requests}.
        #[qinvokable]
        fn style_my_room_info(self: &CallBackend) -> QString;
        /// Style my room's "Generate backgrounds" with the theme `theme`
        /// (a chip key): one still of your camera, sent. Gives the
        /// request's tag (unique across views); `eventsReply(tag, …)`
        /// answers {frames: [frame keys]}, {error: limit, camera or
        /// service}, or {cancelled: true} when its view closed first (its
        /// pictures are then forgotten). Nothing is taken or sent before
        /// this is called.
        #[qinvokable]
        fn style_my_room_generate(self: Pin<&mut CallBackend>, theme: &QString) -> QString;
        /// Style my room: the view that asked for `tag` closed; its
        /// answer's pictures are forgotten when they come.
        #[qinvokable]
        fn style_my_room_cancel(self: Pin<&mut CallBackend>, tag: &QString);
        /// Style my room's Clear: forget the generated pictures `frames`
        /// (a JSON list of their keys).
        #[qinvokable]
        fn style_my_room_clear(self: Pin<&mut CallBackend>, frames: &QString);
        /// Style my room's "Apply and save background": the generated
        /// picture `frame` (made with the theme `mood`) becomes one of your
        /// backgrounds, on this device only (nothing is sent), off the GUI
        /// thread. Gives the request's tag; `eventsReply(tag, …)` answers
        /// {id} or {error: gone, limit, disk, folder or failed, folder: the
        /// backgrounds folder}; the picture stays in memory either way.
        #[qinvokable]
        fn style_my_room_save(
            self: Pin<&mut CallBackend>,
            frame: &QString,
            mood: &QString,
        ) -> QString;
        /// Teams' Filters from its Custom Filters app: {url, filters: [{id,
        /// name, category, thumb}]}, empty until loaded (video_filters_ready
        /// follows the first call).
        #[qinvokable]
        fn video_filters(self: Pin<&mut CallBackend>) -> QString;
        /// The filter app is ready (or stopped): camera frames go to it.
        #[qinvokable]
        fn set_video_filter_active(self: Pin<&mut CallBackend>, on: bool);
        /// Where the filter app's page gets camera frames (a localhost
        /// WebSocket with a secret path), for its page of `origin` (the
        /// only one the server takes).
        #[qinvokable]
        fn video_filter_socket(self: Pin<&mut CallBackend>, origin: &QString) -> QString;
        /// Microsoft's Avatars app (Teams' avatarAppId) from its definition:
        /// {appId, url (videoAppContentUrl), studio (the Avatar builder
        /// tab's address), name}, empty until loaded (avatars_app_ready
        /// follows the first call).
        #[qinvokable]
        fn avatars_app(self: Pin<&mut CallBackend>) -> QString;
        /// Where the Avatars app's host page asks for and hands back
        /// frames (a localhost WebSocket with a secret path).
        #[qinvokable]
        fn avatar_socket(self: Pin<&mut CallBackend>) -> QString;
        /// Your avatar is the camera (Teams' avatar mode with an avatar
        /// applied) or not; a camera that is on switches over.
        #[qinvokable]
        fn set_avatar_camera(self: Pin<&mut CallBackend>, on: bool);
        #[qinvokable]
        fn avatar_camera(self: &CallBackend) -> bool;
        /// Muted: the avatar's lip sync rests.
        #[qinvokable]
        fn set_avatar_muted(self: Pin<&mut CallBackend>, on: bool);
        /// Whether the Avatars app has drawn a frame lately.
        #[qinvokable]
        fn avatar_drawing(self: &CallBackend) -> bool;
        /// Ring (or stop ringing) for an incoming call.
        #[qinvokable]
        fn set_ringer(self: Pin<&mut CallBackend>, on: bool);
        /// Pre-join: show your camera as the "self" preview, or stop.
        /// False when the camera can't be opened.
        #[qinvokable]
        fn set_camera_preview(self: Pin<&mut CallBackend>, on: bool) -> bool;
        /// Whether that preview still runs (false once its camera stopped
        /// by itself: unplugged, or its stream failed).
        #[qinvokable]
        fn camera_preview_running(self: &CallBackend) -> bool;
        /// How many others' videos a meeting can show at once (our
        /// receive slots: Teams' device decode limit for the gallery).
        #[qinvokable]
        fn video_slot_count(self: &CallBackend) -> i32;
        /// The cameras: JSON {devices: [{path, name}], current: path (the
        /// chosen camera, else the first), opens: path (the camera that
        /// opens: "" while the chosen one is missing), blocked: the
        /// camera_blocked_text ("" unless the desktop's privacy settings
        /// block the camera)}.
        #[qinvokable]
        fn video_devices(self: Pin<&mut CallBackend>) -> QString;
        /// Teams' "Allow Teams to access your camera. Go to your privacy
        /// settings to allow it." (naming the desktop's page) while the
        /// desktop's privacy settings block the camera; "" otherwise.
        #[qinvokable]
        fn camera_blocked_text(self: &CallBackend) -> QString;
        /// The text under Teams' permission coachmark's title ("OST needs
        /// permission to access your device. Go to … to allow it.") while
        /// the camera is blocked; "" otherwise.
        #[qinvokable]
        fn camera_blocked_detail(self: &CallBackend) -> QString;
        /// How many cameras there are, for the call bar (-1 while that
        /// would mean asking the Camera portal for access).
        #[qinvokable]
        fn camera_count_quietly(self: &CallBackend) -> i32;
        /// Use this camera (a V4L2 path), switching a running call's camera
        /// to it at once.
        #[qinvokable]
        fn set_camera_device(self: Pin<&mut CallBackend>, path: &QString);
        /// Teams' Noise suppression switch (Mic ▾): on or off, kept.
        #[qinvokable]
        fn set_noise_suppression(self: Pin<&mut CallBackend>, on: bool);
        /// Teams' High fidelity music mode ("musicMode") and its "Enable
        /// echo cancellation" ("musicModeEcho"): saved and applied to the
        /// call's audio at once.
        #[qinvokable]
        fn set_music_mode(self: Pin<&mut CallBackend>, on: bool, echo_cancellation: bool);
        /// Teams' Spatial audio (Settings ▸ Devices): whether the speaker
        /// can play it (stereo, not Bluetooth; Teams' isSpatialCapable).
        #[qinvokable]
        fn spatial_audio_capable(self: &CallBackend) -> bool;
        /// The call window's spatial audio state: whether it applies now
        /// (layout, call type, people) and the tiles' centres on the stage
        /// as [{id: mri, x, y}] in percent (Teams'
        /// updateSpatialAudioParticipantsPosition).
        #[qinvokable]
        fn set_spatial_state(self: Pin<&mut CallBackend>, valid: bool, positions: &QString);
        /// Teams' "Automatically adjust camera controls" as the camera is
        /// set now: "true", "false", or "" (it has no automatic controls).
        #[qinvokable]
        fn camera_auto_controls(self: &CallBackend, path: &QString) -> QString;
        /// Put the camera's automatic controls on or off (kept on this
        /// device as Teams' automaticCameraSettingsSelected).
        #[qinvokable]
        fn set_camera_auto_controls(self: Pin<&mut CallBackend>, path: &QString, on: bool) -> bool;
        /// The camera's own controls (OST's camera settings), as JSON.
        #[qinvokable]
        fn camera_controls_json(self: &CallBackend, path: &QString) -> QString;
        #[qinvokable]
        fn set_camera_control(self: &CallBackend, path: &QString, id: i64, value: i64) -> bool;
        #[qinvokable]
        fn reset_camera_controls(self: &CallBackend, path: &QString);
        /// Microphones and speakers: {"inputs": [...], "outputs": [...]}.
        #[qinvokable]
        fn audio_devices(self: Pin<&mut CallBackend>) -> QString;
        /// The machine has a network to reach the meeting over (Teams'
        /// pre-join enables Join now only while you're online).
        #[qinvokable]
        fn network_online(self: &CallBackend) -> bool;
        /// The call's speaker volume, 0-100 (Teams' in-call slider).
        #[qinvokable]
        fn speaker_volume(self: Pin<&mut CallBackend>) -> i32;
        #[qinvokable]
        fn set_speaker_volume(self: Pin<&mut CallBackend>, volume: i32);
        /// The microphone's current level, 0-100 (Teams' in-call meter).
        #[qinvokable]
        fn mic_level(self: Pin<&mut CallBackend>) -> i32;
        /// "Test mic and speaker"'s speaker step: loop Teams' test sound on
        /// the chosen speaker (fetched from Teams' CDN once), or stop it.
        #[qinvokable]
        fn audio_test_tone(self: Pin<&mut CallBackend>, on: bool);
        /// Its microphone step: play back what you say once you pause, or
        /// stop.
        #[qinvokable]
        fn audio_test_monitor(self: Pin<&mut CallBackend>, on: bool);
        /// The pre-join's microphone flyout: keep the microphone open for
        /// its level meter (nothing played), or let it go.
        #[qinvokable]
        fn audio_test_meter(self: Pin<&mut CallBackend>, on: bool);
        /// Teams' OS-wide call keys (TASK-0620): bind them with the
        /// desktop's GlobalShortcuts portal; each press arrives as
        /// global_shortcut(id), and the keys the desktop bound go to
        /// global_shortcuts_bound. Once per run; a portal that goes away
        /// and comes back gets them bound again (none bound meanwhile).
        #[qinvokable]
        fn start_global_shortcuts(self: Pin<&mut CallBackend>);
        /// Settings ▸ Recognition: your profiles and consent, into
        /// recognition_json.
        #[qinvokable]
        fn load_recognition(self: Pin<&mut CallBackend>);
        /// Recognition's voice "Start voice capture" (on) and "Opt out" (off).
        #[qinvokable]
        fn recognition_passive_voice(self: Pin<&mut CallBackend>, on: bool);
        /// Recognition's face "Opt out": remove the face profile.
        #[qinvokable]
        fn recognition_remove_face(self: Pin<&mut CallBackend>);
        /// Recognition's voice "Opt out" with a profile made by hand: remove
        /// the voice profile.
        #[qinvokable]
        fn recognition_remove_voice(self: Pin<&mut CallBackend>);
        /// Recognition's Export ("voice" or "face"): the zip into Downloads.
        #[qinvokable]
        fn recognition_export(self: Pin<&mut CallBackend>, kind: &QString);
        /// The face capture's photo (a JPEG file) for `pose`: signed and,
        /// when accepted, stored as your face profile; the outcome comes
        /// as face_capture_result ("Success" or Teams' reason).
        #[qinvokable]
        fn face_capture_submit(self: Pin<&mut CallBackend>, path: &QString, pose: &QString);
        /// The face capture was cancelled: drop its photos.
        #[qinvokable]
        fn face_capture_cancel(self: Pin<&mut CallBackend>);
        /// Start recording your voice (16 kHz mono) from `mic` ("" for the
        /// call microphone). Whether it started.
        #[qinvokable]
        fn voice_capture_start(self: Pin<&mut CallBackend>, mic: &QString) -> bool;
        /// End the recording: signed and, when accepted, stored as your
        /// voice profile; the outcome comes as voice_capture_result
        /// ("COMPLETE" or Teams' error code).
        #[qinvokable]
        fn voice_capture_end(self: Pin<&mut CallBackend>);
        /// Drop the recording.
        #[qinvokable]
        fn voice_capture_cancel(self: Pin<&mut CallBackend>);
        /// Enroll from a 16 kHz mono WAV file instead of the microphone
        /// (the Recognition harness).
        #[qinvokable]
        fn voice_capture_file(self: Pin<&mut CallBackend>, path: &QString);
        /// A fetch_music finished.
        #[qsignal]
        fn music_ready(self: Pin<&mut CallBackend>, url: QString, path: QString);
        /// Teams' background catalog loaded (video_backgrounds).
        #[qsignal]
        fn video_backgrounds_ready(self: Pin<&mut CallBackend>);
        /// Your organization's backgrounds loaded (video_tenant_backgrounds),
        /// or the background policy changed (ECS loaded): read both again.
        #[qsignal]
        fn video_tenant_backgrounds_ready(self: Pin<&mut CallBackend>);
        /// The Custom Filters app's definition loaded (video_filters).
        #[qsignal]
        fn video_filters_ready(self: Pin<&mut CallBackend>);
        /// The Avatars app's definition loaded (avatars_app).
        #[qsignal]
        fn avatars_app_ready(self: Pin<&mut CallBackend>);
        #[qsignal]
        fn face_capture_result(self: Pin<&mut CallBackend>, result: QString);
        /// A global call key was pressed (its id in global_shortcuts).
        #[qsignal]
        fn global_shortcut(self: Pin<&mut CallBackend>, id: QString);
        #[qsignal]
        fn voice_capture_result(self: Pin<&mut CallBackend>, result: QString);

        /// Teams' post-call "How was the call quality?" for the call that
        /// just ended (`kind`: oneToOne, group, meeting, pstn, interop,
        /// screenshareFromChat; `video`: it could carry video), as an
        /// opt-in: {question, categories} when asked (Settings ▸ Privacy's
        /// call quality survey on and the call sampled as Teams samples
        /// it), else "". Keeps the call's Call health values for the report.
        #[qinvokable]
        fn call_quality_survey(self: Pin<&mut CallBackend>, kind: &QString, video: bool)
        -> QString;
        /// Teams' short-call prompt (TASK-0628) for a call you hung up
        /// within its cutoff (5 s connected, 8 s in a meeting):
        /// {short, header, question, categories} with the same opt-in as
        /// the survey (always sampled), else "". `since_start_s`: seconds
        /// since the call began, for "Call ended: <n>".
        #[qinvokable]
        fn call_short_survey(
            self: Pin<&mut CallBackend>,
            kind: &QString,
            connected_ms: i32,
            since_start_s: i32,
        ) -> QString;
        /// Report a problem's details for the survey's "Had issues"
        /// (`reasons_json`: the ticked item ids): the reasons and the
        /// call's technical details, no one's name.
        #[qinvokable]
        fn call_quality_details(
            self: &CallBackend,
            kind: &QString,
            duration_s: i32,
            reasons_json: &QString,
        ) -> QString;
        /// Report the meeting we're in as a security concern (More ▸
        /// Report a concern), naming the chosen participants (a JSON list
        /// of MRIs); the outcome comes back in report_result.
        #[qinvokable]
        fn report_meeting(self: Pin<&mut CallBackend>, comment: &QString, reported_json: &QString);
        /// The user's Teams ring ("ring3_6", "general"…), as Teams names it
        /// to the apps it hosts (hostRing, ringId).
        #[qinvokable]
        fn client_ring(self: &CallBackend) -> QString;
        /// Answer the ringing call, with or without video.
        #[qinvokable]
        fn accept_call(self: Pin<&mut CallBackend>, with_video: bool);
        /// Decline the ringing call.
        #[qinvokable]
        fn decline_call(self: Pin<&mut CallBackend>);
        /// Call waiting (TASK-0502): answer the second call ringing while
        /// we're in a call or meeting, which goes on hold, as Teams does.
        #[qinvokable]
        fn accept_waiting_call(self: Pin<&mut CallBackend>, with_video: bool);
        /// Resume the held call `call_id`; the call shown goes on hold.
        #[qinvokable]
        fn resume_held_call(self: Pin<&mut CallBackend>, call_id: &QString);
        /// Call waiting: decline the second call; the call goes on.
        #[qinvokable]
        fn decline_waiting_call(self: Pin<&mut CallBackend>);
        /// Call the other person in the open 1:1 chat.
        #[qinvokable]
        fn start_call(self: Pin<&mut CallBackend>);
        /// Video call the other person in the open 1:1 chat: the call starts
        /// with the camera on.
        #[qinvokable]
        fn start_video_call(self: Pin<&mut CallBackend>);
        /// Settings > Devices > Make a test call: Teams' test call with
        /// the Echo bot, in the call window; its report shows when it ends.
        #[qinvokable]
        fn make_test_call(self: Pin<&mut CallBackend>);
        /// Settings > Calls > Voicemail > Record a greeting: Teams' call to
        /// your own voicemail, where the greeting is recorded.
        #[qinvokable]
        fn record_voicemail_greeting(self: Pin<&mut CallBackend>);
        #[qinvokable]
        fn call_personal_attendant(self: Pin<&mut CallBackend>);
        /// Group chats: join the chat's ongoing call (Teams' Join).
        #[qinvokable]
        fn join_group_call(self: Pin<&mut CallBackend>);
        /// Watch the open chat's call without joining (its live roster), or
        /// stop (empty thread).
        #[qinvokable]
        fn watch_chat_call(
            self: Pin<&mut CallBackend>,
            thread_id: &QString,
            conversation_url: &QString,
            call_id: &QString,
        );
        /// Join the Teams meeting with this join link; `title` is shown in
        /// the call window.
        #[qinvokable]
        fn join_meeting(self: Pin<&mut CallBackend>, join_url: &QString, title: &QString);
        /// Teams' Controls menu: read the meeting's options (lobby,
        /// presenters, chat, attendee restrictions) into
        /// call_controls_json.
        #[qinvokable]
        fn load_meeting_controls(self: Pin<&mut CallBackend>);
        /// Save one meeting option (Teams' Controls items and Meeting
        /// options' Apply), then read the options again.
        #[qinvokable]
        fn set_meeting_option(self: Pin<&mut CallBackend>, name: &QString, value_json: &QString);
        /// Teams' Meeting options Apply: save several options
        /// ({name: value}) at once.
        #[qinvokable]
        fn set_meeting_options(self: Pin<&mut CallBackend>, changes_json: &QString);
        /// Teams' Rejoin on its retry screen: join the meeting last joined
        /// again.
        #[qinvokable]
        fn rejoin_meeting(self: Pin<&mut CallBackend>);
        /// Rejoin a call that dropped: a group chat's (by its thread) joins
        /// that chat's call again; anything else rejoins the last meeting.
        #[qinvokable]
        fn rejoin_call(self: Pin<&mut CallBackend>, thread: &QString, title: &QString);
        /// End the current call.
        #[qinvokable]
        fn hang_up(self: Pin<&mut CallBackend>);
        /// Teams' "Leave on all my devices".
        #[qinvokable]
        fn leave_on_all_devices(self: Pin<&mut CallBackend>);
        /// End the meeting for everyone (organizers; Teams' End meeting).
        #[qinvokable]
        fn end_meeting(self: Pin<&mut CallBackend>);
        /// Mute everyone else in the meeting (Teams' Mute all).
        #[qinvokable]
        fn mute_all(self: Pin<&mut CallBackend>);
        /// The People pane's More actions: "lock", "unlock", "lowerHands"
        /// or "stopSpotlights".
        #[qinvokable]
        fn meeting_action(self: Pin<&mut CallBackend>, action: &QString);
        /// Teams' lobby chat: get (or create) the meeting's lobby chat
        /// thread into call_lobby_thread.
        #[qinvokable]
        fn open_lobby_chat(self: Pin<&mut CallBackend>);
        /// Breakout rooms: leave this meeting quietly and join another (a
        /// room, or the main meeting again).
        #[qinvokable]
        fn move_meeting(self: Pin<&mut CallBackend>, join_url: &QString, title: &QString);
        /// The meeting last joined: {url, title}.
        #[qinvokable]
        fn current_meeting(self: Pin<&mut CallBackend>) -> QString;
        /// Teams' Join on a breakout room's menu: put the main meeting on
        /// hold and join the room.
        #[qinvokable]
        fn join_room_holding_main(self: Pin<&mut CallBackend>, join_url: &QString, title: &QString);
        /// Leave the breakout room joined over a held main meeting: back to
        /// the main meeting (`resume`, Teams' Leave room and Resume) or out
        /// of both (Leave meeting).
        #[qinvokable]
        fn leave_room(self: Pin<&mut CallBackend>, resume: bool);
        /// Leave the held main meeting, staying in the room (Teams' Leave
        /// in the held meeting's window).
        #[qinvokable]
        fn leave_held_meeting(self: Pin<&mut CallBackend>);
        /// Manage the meeting's breakout rooms as Teams' organizers do:
        /// "refresh"; "create" {rooms: [{name, participants}], settings};
        /// "assign" {rooms: [{thread, name, participants}], total};
        /// "open" / "close" {threads (all when empty), total}; "settings"
        /// {allow_select, room_duration, allow_return, auto_move}; "add"
        /// {name}; "rename" {thread, name}; "delete" {thread};
        /// "delete_all"; "announce" {message}. The rooms come back in
        /// call_breakout_rooms_json; breakout_action_done says how it went.
        #[qinvokable]
        fn breakout_action(self: Pin<&mut CallBackend>, action: &QString, args_json: &QString);
        /// A meeting chat's Breakout Rooms tab (before the meeting): the
        /// same actions on meeting `thread` (organized by `organizer`, an
        /// object id), sent as Teams' tab sends them (no newVersion). The
        /// rooms come back in meeting_breakout_json.
        /// Interpreter (Teams' More ▸ Language and speech ▸ Interpreter):
        /// "turnOn" {language, voice, balance} (turns it on for the
        /// meeting when it isn't, then joins that language's group),
        /// "save" {language, voice, balance}, "offForMe", "offForAll".
        #[qinvokable]
        fn interpreter_action(self: Pin<&mut CallBackend>, action: &QString, args_json: &QString);
        #[qinvokable]
        fn meeting_breakout_action(
            self: Pin<&mut CallBackend>,
            thread: &QString,
            organizer: &QString,
            action: &QString,
            args_json: &QString,
        );
        /// Teams' Record and transcribe: "startTranscription",
        /// "stopTranscription", "startRecording" (recording only when the
        /// transcript runs) or "stopRecording", in `language` ("en-us"),
        /// `audio_only` for "Audio only". A failure comes back as
        /// meeting_action_failed(command).
        #[qinvokable]
        fn recorder_command(
            self: Pin<&mut CallBackend>,
            command: &QString,
            language: &QString,
            audio_only: bool,
        );
        /// Turn live captions on or off for you, as Teams does: on asks the
        /// meeting's recorder for captions (unless they run already) and
        /// then says so in our endpoint metadata; off only says so.
        #[qinvokable]
        fn set_captions(self: Pin<&mut CallBackend>, on: bool);
        /// Set the meeting's spoken language ("de-de") for its captions.
        #[qinvokable]
        fn set_captions_language(self: Pin<&mut CallBackend>, language: &QString);
        /// Change the meeting's ad-hoc timer for everyone: "start",
        /// "pause", "resume", "reset", "cancel" (the popover's),
        /// "cancelOverTime", "startWith" (`arg` ms) or "add" (`arg`
        /// minutes). It changes when the meeting's update comes back.
        #[qinvokable]
        fn meeting_timer(self: Pin<&mut CallBackend>, action: &QString, arg: i32);
        /// Recompute Call health's values from the last 15 seconds (Teams
        /// refreshes the open pane every 15 s, and at once when media
        /// turns on).
        #[qinvokable]
        fn call_health_refresh(self: Pin<&mut CallBackend>);
        /// Turn real-time text on for this call (after Teams' "RTT
        /// (real-time text) will be turned on for everyone in the call.").
        #[qinvokable]
        fn start_rtt(self: Pin<&mut CallBackend>);
        /// The RTT box now says `text`: what changed waits for the next
        /// rtt_flush (Teams sends every 300 ms). False past 2000
        /// characters (the box keeps what it had; Teams says "You cannot
        /// type more than 2000 characters").
        #[qinvokable]
        fn rtt_input(self: Pin<&mut CallBackend>, text: &QString) -> bool;
        /// Send what was typed since the last flush; true when something
        /// went.
        #[qinvokable]
        fn rtt_flush(self: Pin<&mut CallBackend>) -> bool;
        /// End the line: Enter (`manual`), or 3 s without a key. Returns
        /// false when Enter found only spaces (Teams then says "Please type
        /// a message to continue." and sends nothing). The box empties.
        #[qinvokable]
        fn rtt_commit(self: Pin<&mut CallBackend>, manual: bool) -> bool;
        /// Change calling accessibility settings (a JSON patch such as
        /// {"profanityFilterEnabled": true}), saved as Teams saves them.
        #[qinvokable]
        fn update_call_accessibility(self: Pin<&mut CallBackend>, patch: &QString);
        /// Read the meeting's stored transcript into call_transcript_json
        /// (Teams does on opening the Transcript pane).
        #[qinvokable]
        fn load_transcript(self: Pin<&mut CallBackend>);
        /// Fill call_meeting_info_json for Teams' Meeting info pane.
        #[qinvokable]
        fn load_meeting_info(self: Pin<&mut CallBackend>);
        /// Fill call_roster_extras_json, as Teams' People pane reads its
        /// invitees and suggestions when it opens.
        #[qinvokable]
        fn load_roster_extras(self: Pin<&mut CallBackend>);
        /// Teams' "Copy join info": the meeting's invitation, as HTML and
        /// text.
        #[qinvokable]
        fn copy_meeting_join_info(self: Pin<&mut CallBackend>);
        /// Teams' Call me box: {enabled (Call me), display (the number as
        /// Teams shows it once the box loses focus)} for what was typed,
        /// with your dial plan.
        #[qinvokable]
        fn phone_number_check(self: &CallBackend, text: &QString) -> QString;
        /// Teams' "Call me": the meeting calls this number and puts it in
        /// the meeting as your audio (call_phone_json follows it).
        #[qinvokable]
        fn call_me_back(self: Pin<&mut CallBackend>, text: &QString);
        /// "Disconnect": take your phone out of the meeting.
        #[qinvokable]
        fn disconnect_phone_audio(self: Pin<&mut CallBackend>);
        /// The pre-join window opened for a meeting: Teams joins its call
        /// hidden while the window is open (its preheat), which tells
        /// whether the meeting offers Phone audio (prejoin_phone_json).
        #[qinvokable]
        fn check_prejoin_phone(self: Pin<&mut CallBackend>, join_url: &QString);
        /// Fetch a CAPTCHA for the pre-join (Teams' getChallenge, "Visual"
        /// or "Audio") into prejoin_captcha_json.
        #[qinvokable]
        fn fetch_prejoin_captcha(self: Pin<&mut CallBackend>, kind: &QString);
        /// The meeting last joined ({url, title}): a check a direct join
        /// was refused for opens its pre-join.
        #[qinvokable]
        fn last_join_json(self: &CallBackend) -> QString;
        /// The pre-join's answers for its next Join now: the CAPTCHA's
        /// solution ("" for none) and whether the pre-meeting consent was
        /// accepted.
        #[qinvokable]
        fn set_prejoin_answers(
            self: Pin<&mut CallBackend>,
            captcha_solution: &QString,
            consent: bool,
        );
        /// The pre-join window's Join now: the preheated call is joined
        /// for real (with the mic as chosen; `with_audio` false: Don't use
        /// audio or Phone audio), else the meeting is joined as before.
        #[qinvokable]
        fn join_meeting_from_prejoin(
            self: Pin<&mut CallBackend>,
            join_url: &QString,
            title: &QString,
            mic_on: bool,
            with_audio: bool,
        );
        /// The pre-join window went away without joining (Cancel, Escape,
        /// closed): leave its preheated call, as Teams does.
        #[qinvokable]
        fn cancel_prejoin(self: Pin<&mut CallBackend>);
        /// The pre-join's Cancel while Connecting: stop Join now wherever
        /// it is (waiting for or promoting the preheated call, or a fresh
        /// join being placed) and leave what it joined.
        #[qinvokable]
        fn stop_joining(self: Pin<&mut CallBackend>);
        /// The pre-join's "Preview as Attendee" (a town hall's organizer
        /// or presenter): leave the preheated call and join as the
        /// attendees do (the meeting streams to us).
        #[qinvokable]
        fn join_prejoin_as_attendee(
            self: Pin<&mut CallBackend>,
            join_url: &QString,
            title: &QString,
        );
        /// Mute or unmute the microphone in the current call.
        #[qinvokable]
        fn toggle_mute(self: Pin<&mut CallBackend>);
        /// Answer Teams' recording consent prompt: Yes (`agree`) or No;
        /// after Yes, `action` ("mic", "camera", "share") is done.
        #[qinvokable]
        fn recording_consent(self: Pin<&mut CallBackend>, agree: bool, action: &QString);
        /// Put the call on hold, or resume it.
        #[qinvokable]
        fn toggle_hold(self: Pin<&mut CallBackend>);
        /// Share your screen (the desktop's picker asks what), or stop.
        #[qinvokable]
        fn toggle_share(self: Pin<&mut CallBackend>);
        /// Teams' share tray: share a screen ("screen") or a window
        /// ("window"); the desktop's picker offers only that kind.
        #[qinvokable]
        fn start_share(self: Pin<&mut CallBackend>, kind: &QString);
        /// Teams' Include sound: the computer's sound goes into the call
        /// with the shared screen (mixed into your audio), or stops.
        #[qinvokable]
        fn set_share_sound(self: Pin<&mut CallBackend>, on: bool);
        /// Presenter mode: "ContentOnly", "Weatherperson" (Standout),
        /// "SideBySide", "NewsAnchor" (Reporter).
        #[qinvokable]
        fn set_presenter_mode(self: Pin<&mut CallBackend>, mode: &QString);
        /// The screen being shared (the call window's Screen): logical
        /// width and height, work-area height, device pixel ratio.
        #[qinvokable]
        fn set_share_screen(
            self: Pin<&mut CallBackend>,
            width: f64,
            height: f64,
            work_height: f64,
            dpr: f64,
        );
        /// Add background: `{id, url, name}`, or "" for none.
        #[qinvokable]
        fn set_presenter_background(self: Pin<&mut CallBackend>, json: &QString);
        /// Optimize for video content.
        #[qinvokable]
        fn set_share_optimize(self: Pin<&mut CallBackend>, on: bool);
        /// Sharing started or stopped (presenter mode, give control).
        #[qinvokable]
        fn presenting_sharing_changed(self: Pin<&mut CallBackend>);
        /// The camera went on or off (the camera modes need it).
        #[qinvokable]
        fn presenting_camera_changed(self: Pin<&mut CallBackend>);
        /// Present `kind` ("whiteboard", "annotation", or "content" with
        /// `args` {content, subject, state}): a content-sharing session.
        #[qinvokable]
        fn content_share_start(self: Pin<&mut CallBackend>, kind: &QString, args: &QString);
        /// The session we present has a new state (a JSON string).
        #[qinvokable]
        fn content_share_state(self: Pin<&mut CallBackend>, state: &QString);
        /// Stop presenting the session.
        #[qinvokable]
        fn content_share_stop(self: Pin<&mut CallBackend>);
        /// Take over the PowerPoint Live session someone else presents
        /// (Teams' takeControlPptBtn).
        #[qinvokable]
        fn content_take_control(self: Pin<&mut CallBackend>, correlation: &QString);
        /// PowerPoint Live's pointer (laser, cursor) to everyone, as a
        /// proxied LiveInking message (`event_data`: Teams' AnnotationData).
        #[qinvokable]
        fn content_send_inking(self: Pin<&mut CallBackend>, event_data: &QString);
        /// PowerPoint Live's Layout: Cameo (true) or Content only.
        #[qinvokable]
        fn content_ppt_cameo(self: Pin<&mut CallBackend>, on: bool);
        /// Where PowerPoint Live's slide-show page gets Cameo pictures
        /// (cameo_feed: a loopback WebSocket with a secret path).
        #[qinvokable]
        fn cameo_socket(self: &CallBackend) -> QString;
        /// A shared board's frame address on the stage (Teams' whiteboard
        /// renderer): `session_url` with Teams' parameters; `extra` a JSON
        /// object of more parameters (Annotate's).
        #[qinvokable]
        fn content_board_frame_url(
            self: &CallBackend,
            session_url: &QString,
            initiator: bool,
            extra: &QString,
        ) -> QString;
        /// Whether the stage may frame `url` for a content-sharing session
        /// of `kind` (api::app_host::stage_frame_allowed: that service's
        /// own pages only).
        #[qinvokable]
        fn content_stage_frame_allowed(self: &CallBackend, kind: &QString, url: &QString) -> bool;
        /// Where a presenter's background picture (their presenter mode
        /// state's `background.url`) may load from, or "" when it may not
        /// (calling::roster::presenter_background_url).
        #[qinvokable]
        fn presenter_background_url(self: &CallBackend, url: &QString) -> QString;
        /// The call's id (Teams' callId, which the apps hosted in the call
        /// are given: Q&A's side pane), or "" outside a call.
        #[qinvokable]
        fn current_call_id(self: &CallBackend) -> QString;
        /// Read the account's calls on its devices again (Teams' user call
        /// store) and update other_device_call_json.
        #[qinvokable]
        fn refresh_other_device_calls(self: Pin<&mut CallBackend>);
        /// The banner's Close or Join call: that call's banner is gone for
        /// this session (the next call's shows).
        #[qinvokable]
        fn dismiss_other_device_call(self: Pin<&mut CallBackend>, id: &QString);
        /// Whether this account is in the meeting `join_url` opens on
        /// another device (Teams' activeCallOnDifferentEndpointExists): its
        /// join then asks "How would you like to join on this device?".
        #[qinvokable]
        fn in_meeting_elsewhere(self: Pin<&mut CallBackend>, join_url: &QString) -> bool;
        /// Keep the board Whiteboard reported for the meeting (`kind`
        /// "whiteboard" or "annotation"), as Teams does.
        #[qinvokable]
        fn content_save_board(self: Pin<&mut CallBackend>, kind: &QString, url: &QString);
        /// PowerPoint Live's host configuration for a session (its slide
        /// show form and Initialize message).
        #[qinvokable]
        fn content_ppt_config(
            self: &CallBackend,
            session: &QString,
            presenter_name: &QString,
            attendees: i32,
            dark: bool,
        ) -> QString;
        /// PowerPoint Live's host script (ppt_host.js).
        #[qinvokable]
        fn ppt_host_script(self: &CallBackend) -> QString;
        /// The script that gives PowerPoint's frame Cameo's camera
        /// (ppt_cameo_stream.js).
        #[qinvokable]
        fn ppt_cameo_stream_script(self: &CallBackend) -> QString;
        /// Load the share tray's recent decks and workbooks into
        /// call_content_json's `recent`.
        #[qinvokable]
        fn content_recent_load(self: Pin<&mut CallBackend>);
        /// Give / take control: request, cancel, release, accept, deny,
        /// give (`arg`: their MRI), takeBack.
        #[qinvokable]
        fn screen_control(self: Pin<&mut CallBackend>, action: &QString, arg: &QString);
        /// In control of a presenter's screen: our mouse (0 move, 1 wheel,
        /// 2 button) at x, y (0–1 over the picture).
        #[qinvokable]
        fn control_mouse(
            self: Pin<&mut CallBackend>,
            kind: i32,
            button: i32,
            down: bool,
            x: f64,
            y: f64,
            wheel: i32,
        );
        /// In control: our key (Qt key, native scan code).
        #[qinvokable]
        fn control_key(
            self: Pin<&mut CallBackend>,
            key: i32,
            scan_code: u32,
            up: bool,
            repeat: bool,
        );
        /// In control, the picture lost the focus: let go of held keys.
        #[qinvokable]
        fn control_release_keys(self: Pin<&mut CallBackend>);
        /// A presenter's mode laid out on a stage (Teams' compositor).
        #[qinvokable]
        fn presenter_layout(
            self: &CallBackend,
            layout: &QString,
            w: f64,
            h: f64,
            content_aspect: f64,
            presenter_aspect: f64,
        ) -> QString;
        /// Raise or lower your hand in the meeting.
        #[qinvokable]
        fn toggle_hand(self: Pin<&mut CallBackend>);
        /// Your skin tone (Settings ▸ the reactions' skin tone, 0..=5): a
        /// raised hand carries it.
        #[qinvokable]
        fn set_skin_tone(self: Pin<&mut CallBackend>, tone: i32);
        /// Teams' headset call controls: what the app is doing now, for
        /// the headset's lights (the call from the call state; `prejoin`:
        /// the pre-join screen is up, `prejoin_muted`: its mic is off).
        #[qinvokable]
        fn headset_state(self: &CallBackend, prejoin: bool, prejoin_muted: bool);
        /// The headset service's state for Settings ▸ Devices: {device,
        /// driver, asp, has_control, sync_enabled}.
        #[qinvokable]
        fn headset_status(self: &CallBackend) -> QString;
        /// Teams' "Transfer controls to this app".
        #[qinvokable]
        fn headset_take_control(self: &CallBackend);
        /// Admit someone waiting in the lobby (Teams' Admit); `not_bot`:
        /// "This isn't a bot" was ticked for a suspected guest.
        #[qinvokable]
        fn admit_from_lobby(
            self: Pin<&mut CallBackend>,
            id: &QString,
            name: &QString,
            not_bot: bool,
        );
        /// Admit everyone in the lobby (Teams' Admit all).
        #[qinvokable]
        fn admit_all_from_lobby(self: Pin<&mut CallBackend>);
        /// Deny someone waiting in the lobby (Teams' Deny).
        #[qinvokable]
        fn deny_from_lobby(self: Pin<&mut CallBackend>, id: &QString, name: &QString);
        /// Transfer the call to a person (AAD object id), as Teams' Transfer
        /// the call dialog: `to` "audio" or "voicemail" (their work
        /// voicemail), the call topic for their toast ("" for none) and
        /// Ring back if there's no answer.
        #[qinvokable]
        fn transfer_call(
            self: Pin<&mut CallBackend>,
            oid: &QString,
            to: &QString,
            topic: &QString,
            ring_back: bool,
        );
        /// Consult by call (Teams' Consult ▸ Start a call): hold this call
        /// and call that person.
        #[qinvokable]
        fn consult_call(self: Pin<&mut CallBackend>, oid: &QString, name: &QString);
        /// Transfer the held call to the person consulted, replacing the
        /// consult call.
        #[qinvokable]
        fn consult_transfer(self: Pin<&mut CallBackend>);
        /// Merge the held call into the consult call (a group call).
        #[qinvokable]
        fn consult_merge(self: Pin<&mut CallBackend>);
        /// End the consult call and go back to the held one.
        #[qinvokable]
        fn consult_end(self: Pin<&mut CallBackend>);
        /// Invite someone (an MRI and their name) into the call from the
        /// People pane (Teams' "Invite someone or dial a number"): a 1:1
        /// call becomes a group call with them.
        #[qinvokable]
        fn invite_to_call(self: Pin<&mut CallBackend>, mri: &QString, name: &QString);
        /// Park the call (Teams' Park Call).
        #[qinvokable]
        fn park_call(self: Pin<&mut CallBackend>);
        /// Retrieve a parked call with its pickup code.
        #[qinvokable]
        fn unpark_call(self: Pin<&mut CallBackend>, code: &QString);
        /// Call a phone number typed in the Calls app (Teams' dial pad).
        #[qinvokable]
        fn call_phone_number(self: Pin<&mut CallBackend>, text: &QString);
        /// Teams' Merge Calls with the call held for this one (call
        /// waiting): the held person joins this call, which becomes a
        /// group call on the chat of everyone in both.
        #[qinvokable]
        fn merge_held_call(self: Pin<&mut CallBackend>, call_id: &QString);
        /// Call several people at once (the Calls app's dial box with more
        /// than one person; `oids_json` a JSON array of their object ids),
        /// as Teams does: the group chat of exactly them and you (an
        /// existing one, else a new one) rings them all.
        #[qinvokable]
        fn call_people(self: Pin<&mut CallBackend>, oids_json: &QString, title: &QString);
        /// Read your dial plan for the Calls app's dial pad.
        #[qinvokable]
        fn prepare_dial_pad(self: Pin<&mut CallBackend>);
        /// The number row a call's People picker shows first for typed text
        /// (TASK-0347): `{mri, display}` with your dial plan.
        #[qinvokable]
        fn picker_phone_number(self: &CallBackend, text: &QString) -> QString;
        /// Send a dial-pad key (0-9, *, #) as a tone in the call.
        #[qinvokable]
        fn send_dtmf(self: Pin<&mut CallBackend>, key: &QString);
        /// Teams' connected room devices for the pre-join screen's Room
        /// audio: {devices, select, suggest} (meeting room mode is
        /// Settings ▸ Devices' pushToRoomAudio, on unless turned off).
        #[qinvokable]
        fn room_devices(self: &CallBackend) -> QString;
        /// Teams' tenant rooms for Room audio: Other Suggestions (`query`
        /// empty) or a search; the answer comes as tenant_rooms_ready.
        #[qinvokable]
        fn tenant_rooms(self: &CallBackend, query: &QString);
        /// Teams' Nearby rooms (Teams Rooms heard over Bluetooth) and the
        /// Bluetooth state for its hints: {supported, radioOn, rooms:
        /// [{mri, name, status, code, adjacent}]}. `scan`: keep looking.
        #[qinvokable]
        fn nearby_rooms(self: &CallBackend, scan: bool) -> QString;
        /// The user's answer to Teams' pairing prompt (Connect / Cancel).
        #[qinvokable]
        fn better_together_answer(self: &CallBackend, accept: bool);
        /// Control Room System on a Teams Room in the meeting: reach and
        /// pair with it (the Room Remote pane follows room_remote_json).
        #[qinvokable]
        fn room_remote_open(self: &CallBackend, room_mri: &QString, room_name: &QString);
        /// A button on the Room Remote ("mute", "cameraOn", "volumeUp",
        /// "showContent", "leaveMeeting", ...).
        #[qinvokable]
        fn room_remote_command(self: &CallBackend, name: &QString);
        /// The Room Remote pane closed: end the session.
        #[qinvokable]
        fn room_remote_close(self: &CallBackend);
        /// Teams' join with a room: add the room account to the meeting
        /// (code -1 when the room wasn't heard over Bluetooth).
        #[qinvokable]
        fn add_room_to_meeting(self: &CallBackend, mri: &QString, name: &QString, code: i32);
        /// The Sharing control bar window, before it first shows: a
        /// layer-shell surface on Wayland (true), else it places itself.
        #[qinvokable]
        fn prepare_sharing_bar(self: &CallBackend) -> bool;
        /// Put the Sharing control bar `y` from the top, centred (`x` < 0)
        /// or `x` from the left.
        #[qinvokable]
        fn place_sharing_bar(self: &CallBackend, x: i32, y: i32);
        /// The meeting needs our agreement before `action` ("mic",
        /// "camera", "share"): Teams' "Do you agree to the use of your
        /// audio and video?".
        #[qsignal]
        fn recording_consent_asked(self: Pin<&mut CallBackend>, action: QString);
        /// Sending our answer failed (Teams' ConsentToRecordingError /
        /// DenyConsentToRecordingError alerts).
        #[qsignal]
        fn recording_consent_failed(self: Pin<&mut CallBackend>, agree: bool);
        /// Someone's PowerPoint Live pointer (a LiveInking message):
        /// `event_data` is their AnnotationData, `from` their participant id.
        #[qsignal]
        fn content_inking(self: Pin<&mut CallBackend>, from: QString, event_data: QString);
        /// Give / take control happened: `kind` request, withdrawn,
        /// given, takenBack, stopped, denied, hasControl, controlEnded.
        #[qsignal]
        fn screen_control_notice(
            self: Pin<&mut CallBackend>,
            kind: QString,
            mri: QString,
            name: QString,
        );
        /// A Calls history action finished ("remove", "report").
        #[qsignal]
        fn call_action_done(self: Pin<&mut CallBackend>, op: QString, ok: bool);
        /// tenant_rooms' answer: the query it was for and the rooms
        /// ([{mri, name, email, status}]).
        #[qsignal]
        fn tenant_rooms_ready(self: Pin<&mut CallBackend>, query: QString, json: QString);
        /// The room joined the meeting (`ok`), or Teams' reason it couldn't.
        #[qsignal]
        fn room_add_result(self: Pin<&mut CallBackend>, ok: bool, text: QString);
        /// The headset's mute button in the pre-join screen: its mic off
        /// (`muted`) or on.
        #[qsignal]
        fn headset_prejoin_mute(self: Pin<&mut CallBackend>, muted: bool);
        /// The headset's Teams button: "front" (bring OST forward, and the
        /// meeting window in a call), "calls" (a missed call) or
        /// "voicemail".
        #[qsignal]
        fn headset_teams_button(self: Pin<&mut CallBackend>, what: QString);
        /// Another OST has the headset's buttons: Teams' "Transfer audio
        /// device buttons to this app?".
        #[qsignal]
        fn headset_transfer_prompt(self: Pin<&mut CallBackend>);
        /// A personal account's group chat call ended before it was
        /// answered (Teams for personal use's "Sorry, we couldn't connect
        /// you."): the chat, which call it was ("ring" for Audio call,
        /// "huddle" for Meet now, "join" for joining its call), the
        /// service's reason.
        #[qsignal]
        fn group_call_failed(
            self: Pin<&mut CallBackend>,
            chat_id: QString,
            kind: QString,
            reason: QString,
        );
        /// Open the pre-join for a meeting (a meeting-start notification's Join).
        #[qsignal]
        fn prejoin_requested(self: Pin<&mut CallBackend>, join_url: QString, title: QString);
        /// You typed RTT on another of your devices: Teams empties this
        /// device's RTT box.
        #[qsignal]
        fn rtt_input_cleared(self: Pin<&mut CallBackend>);
        /// A More actions request failed ("lock" or "unlock": Teams offers
        /// Try again).
        #[qsignal]
        fn meeting_action_failed(self: Pin<&mut CallBackend>, action: QString);
        /// A breakout rooms action finished: `error` is empty when it
        /// worked.
        #[qsignal]
        fn breakout_action_done(self: Pin<&mut CallBackend>, action: QString, error: QString);
        /// Joining a breakout room (or going back to the main meeting)
        /// failed: the meeting we came from goes on (a held main meeting
        /// is to be resumed). `title` and `text` say why, as Teams does.
        #[qsignal]
        fn meeting_move_failed(self: Pin<&mut CallBackend>, title: QString, text: QString);
        /// A breakout room refused us (Teams' NotAllowedToJoinBreakoutRoom):
        /// its window shows Teams' retry screen; the meeting we came from
        /// stays on hold (callHeldMeetingJson) with Resume.
        #[qsignal]
        fn room_join_refused(self: Pin<&mut CallBackend>);
        /// Call waiting: the call window went back to the held call (its
        /// side pane and private chats were the other call's).
        #[qsignal]
        fn call_switched(self: Pin<&mut CallBackend>);
        /// Your camera went off to keep a 1:1 call from Teams' limit on
        /// renegotiations (TASK-1007): the call window says so.
        #[qsignal]
        fn camera_off_for_call_limit(self: Pin<&mut CallBackend>);
        /// Going back to the main meeting: its lobby holds us, so we stay
        /// in the room (Teams) until let in (`breakout_returned`).
        #[qsignal]
        fn breakout_return_waiting(self: Pin<&mut CallBackend>);
        /// The main meeting let us in from its lobby: we're back in it.
        #[qsignal]
        fn breakout_returned(self: Pin<&mut CallBackend>);
        /// The paired phones changed.
        #[qsignal]
        fn better_together_changed(self: Pin<&mut CallBackend>);
        /// Room mode: a room remote asks for a stage layout ("gallery",
        /// "focus").
        #[qsignal]
        fn room_remote_layout_requested(self: Pin<&mut CallBackend>, view: QString);
        /// Turn the camera on or off in the current call.
        #[qinvokable]
        fn toggle_camera(self: Pin<&mut CallBackend>);
        /// Teams' Content from camera: share this camera (its device path)
        /// as the screen is.
        #[qinvokable]
        fn start_content_camera(self: Pin<&mut CallBackend>, device: &QString);
        /// Content from camera's setup dialog: open this camera and show
        /// it processed as the "content-camera" frames (your video turns
        /// off first when it's the same camera). False if it can't start.
        #[qinvokable]
        fn content_camera_open(self: Pin<&mut CallBackend>, device: &QString) -> bool;
        /// The dialog closed without sharing: the camera stops.
        #[qinvokable]
        fn content_camera_close(self: Pin<&mut CallBackend>);
        /// Teams' applyScanVideoEffect: JSON {quadEnabled, cleanupEnabled,
        /// zoomEnabled, normalizedQuad: [8]}.
        #[qinvokable]
        fn content_camera_apply(self: Pin<&mut CallBackend>, effects: &QString);
        /// Teams' Rotate: a quarter turn clockwise.
        #[qinvokable]
        fn content_camera_rotate(self: Pin<&mut CallBackend>);
        /// Teams' scanVideoEffect: JSON {quadEnabled, cleanupEnabled,
        /// zoomEnabled, quadDetails: {normalizedQuad, quadStable,
        /// frameSize: {width, height}}, rotation, frames, ended}; "" when
        /// no content camera runs.
        #[qinvokable]
        fn content_camera_state(self: Pin<&mut CallBackend>) -> QString;
        /// "Don't use audio": no sound sent or played in this call.
        #[qinvokable]
        fn use_no_audio(self: Pin<&mut CallBackend>);
        /// The window's muteOnJoin, as it changes: a join that isn't a
        /// move starts with the mic so (TASK-1131).
        #[qinvokable]
        fn set_join_muted(self: Pin<&mut CallBackend>, muted: bool);
        /// Teams' audio escalation ("Turn audio on"): the computer's mic
        /// and speaker come back in a call without audio, unmuted.
        #[qinvokable]
        fn turn_audio_on(self: Pin<&mut CallBackend>);
        /// Sign language mode's published state in the meeting ("" takes
        /// it back).
        #[qinvokable]
        fn set_sign_language_state(
            self: Pin<&mut CallBackend>,
            kind: &QString,
            content_json: &QString,
        );
        /// Someone in the meeting reacted (Teams' meeting reactions):
        /// their MRI, the reaction's name and its skin tone (0..=5).
        #[qsignal]
        fn meeting_reaction(self: Pin<&mut CallBackend>, mri: QString, name: QString, tone: i32);
        /// A phone asks to pair (its name); empty when the prompt is over.
        #[qsignal]
        fn better_together_pair_request(self: Pin<&mut CallBackend>, device_name: QString);

        /// Whether this appearance of your network indicator asks "Was
        /// this accurate?" (Teams' rule: ECS renderLocalNSIFeedbackForm,
        /// always outside the general ring, else 1 %), for those who opted
        /// in to the call quality survey (it opens Report a problem too).
        #[qinvokable]
        fn nsi_feedback_prompt(self: &CallBackend) -> bool;
        /// Teams' ECS alwaysRenderLocalNetworkStrengthIndicator: your
        /// network indicator shows for the whole call, not only while the
        /// connection isn't good.
        #[qinvokable]
        fn nsi_always_shown(self: &CallBackend) -> bool;
        /// How long ago the call's media path last answered (ms; -1 before
        /// it ever did): the call window's reconnect watch (TASK-0628).
        #[qinvokable]
        fn call_media_path_age_ms(self: &CallBackend) -> i32;
        /// Report a problem's details for the network indicator's "This
        /// was not accurate" (`state_json`: networkStrength, isVideoOn,
        /// isIncomingVideoOn, wired, participantsCount), with the call's
        /// media now; no one's name.
        #[qinvokable]
        fn nsi_feedback_details(self: &CallBackend, state_json: &QString) -> QString;
        /// Group chats: Teams' Meet now (a huddle; members are nudged).
        #[qinvokable]
        fn meet_now(self: Pin<&mut CallBackend>);
        /// Channels: Teams' Meet now, a new meeting in the channel with
        /// this title (from the pre-join's title field).
        #[qinvokable]
        fn channel_meet_now(self: Pin<&mut CallBackend>, channel_id: &QString, title: &QString);
        /// A channel reply's Meet Now: the meeting goes in this post's
        /// thread (Teams keys it by the post).
        #[qinvokable]
        fn channel_meet_now_in_thread(
            self: Pin<&mut CallBackend>,
            channel_id: &QString,
            root_id: &QString,
            title: &QString,
        );
        /// A meeting participant's ··· menu: "mute", "spotlight",
        /// "unspotlight", "lowerHand", "restrictAudio" / "unrestrictAudio",
        /// "restrictVideo" / "unrestrictVideo", "attendee", "presenter",
        /// "remove", "cancelInvite" or "rename" (ourselves, to `name`).
        #[qinvokable]
        fn participant_action(
            self: Pin<&mut CallBackend>,
            action: &QString,
            id: &QString,
            name: &QString,
            state_id: &QString,
        );
        /// Send live ("On with preview"): the preview's sources, a JSON
        /// array of {id, participantId, endpointId, modality}, become what
        /// attendees see (Teams' setMeetingLayout). The live layout comes
        /// back in call_event_json's `layout`; `failed` is "sendLive" when
        /// it didn't work.
        #[qinvokable]
        fn send_live(self: Pin<&mut CallBackend>, sources: &QString);
        /// Disable or allow mic and camera for attendees: the restriction
        /// bits to set (mic 1, camera 2).
        #[qinvokable]
        fn set_attendee_restrictions(self: Pin<&mut CallBackend>, bits: i32);
        /// Start the town hall or webinar for attendees (`live`), or end it
        /// for them (Teams' green room Start meeting / End event).
        #[qinvokable]
        fn set_event_live(self: Pin<&mut CallBackend>, live: bool);
        /// Teams' Restart event (Leave ▾, after its confirmation): the
        /// event's live state to "restarting".
        #[qinvokable]
        fn restart_event(self: Pin<&mut CallBackend>);
        /// Save the attendance list to Downloads (Teams' Download
        /// attendance list).
        #[qinvokable]
        fn download_attendance_list(self: Pin<&mut CallBackend>);
        /// Edit the meeting's agenda (Teams' agenda timer): "add" (a new
        /// untitled topic, held here until named), "rename" {index,
        /// title, sections?}, "discussed" {index}, "delete" {index},
        /// "move" {from, to}, "resize" {divider, deltaMs, publish} or
        /// "cancel". Returns the sections it shows meanwhile (JSON, with
        /// "index" for a new topic), or "" when nothing changes.
        #[qinvokable]
        fn agenda_edit(self: Pin<&mut CallBackend>, action: &QString, args: &QString) -> QString;
        /// The timer ran out: Teams' chime.
        #[qinvokable]
        fn timer_chime(self: &CallBackend);
        /// Teams' "Turn off other videos": stop (or resume) asking for
        /// others' cameras.
        #[qinvokable]
        fn set_incoming_video(self: Pin<&mut CallBackend>, on: bool);
        /// How wide each tile is drawn: {mri: px} (Teams asks for video to
        /// fit its tiles).
        #[qinvokable]
        fn set_video_widths(self: Pin<&mut CallBackend>, json: &QString);
        /// Who gets the main (high-quality) video first: ["mri", ...]
        /// (Teams' shouldFocusMainStream: pinned, spotlighted, sign language
        /// priority people on the stage).
        #[qinvokable]
        fn set_video_focus(self: Pin<&mut CallBackend>, json: &QString);
        /// Send a meeting reaction: like, heart, applause, laugh,
        /// surprised; `skin_tone` (0..=5) for those that take one.
        #[qinvokable]
        fn send_reaction(self: Pin<&mut CallBackend>, name: &QString, skin_tone: i32);
        /// Load the Calls history.
        #[qinvokable]
        fn load_calls(self: Pin<&mut CallBackend>);
        /// Remove a call from the Calls history (Teams' Remove from view).
        #[qinvokable]
        fn remove_call(self: Pin<&mut CallBackend>, message_id: &QString);
        /// Read a call log's voicemail (its `voicemailInternetMessageId`)
        /// and its audio, into voicemail_json.
        #[qinvokable]
        fn load_voicemail(self: Pin<&mut CallBackend>, internet_message_id: &QString);
        /// Read a call's recap (its recording and transcript cards) from
        /// its chat (a 1:1 call's: the chat with `peer_mri`), into
        /// call_recap_json.
        #[qinvokable]
        fn load_call_recap(
            self: Pin<&mut CallBackend>,
            thread_id: &QString,
            peer_mri: &QString,
            call_id: &QString,
        );
        /// Read the Transfer the call dialog's people into
        /// transfer_people_json.
        #[qinvokable]
        fn load_transfer_people(self: Pin<&mut CallBackend>);
        /// Report a call to Microsoft (Teams' Report a concern); `reported`
        /// is the other person's MRI, empty for a group call.
        #[qinvokable]
        fn report_call(
            self: Pin<&mut CallBackend>,
            message_id: &QString,
            reported: &QString,
            comment: &QString,
        );
        /// A missed call was opened: its activity is read.
        #[qinvokable]
        fn mark_call_read(self: Pin<&mut CallBackend>, activity_id: &QString);
        /// Copilot in the meeting: the pane's launch for the call in
        /// progress (api::meeting_copilot::launch: url, context,
        /// contextualChat, capabilities), answered by meeting_copilot_ready.
        #[qinvokable]
        fn meeting_copilot_launch(self: Pin<&mut CallBackend>, theme: &QString);
        /// Teams' paired phones for Manage devices (Better Together):
        /// [{endPointId, deviceName, clientType, clientVersion,
        /// connectionType, connectionStatus (0 Connected)}].
        #[qinvokable]
        fn better_together_devices(self: &CallBackend) -> QString;
        /// Manage devices' Disconnect: unpair the phone as Teams does.
        #[qinvokable]
        fn better_together_unpair(self: &CallBackend, endpoint_id: &QString);
        /// Work out the banner's call again (this device's own call changed).
        #[qinvokable]
        fn update_other_device_banner(self: Pin<&mut CallBackend>);
        #[qsignal]
        fn meeting_copilot_ready(self: Pin<&mut CallBackend>, json: QString);
    }

    impl cxx_qt::Threading for CallBackend {}
    impl cxx_qt::Constructor<()> for CallBackend {}
}

use super::*;

/// How long a failed invite's row says why before it goes (Teams shows it
/// while the participant leaves the roster; not measured).
const INVITE_FAILED_SHOWN: std::time::Duration = std::time::Duration::from_secs(10);

domain::domain_slot!(CALL, qobject::CallBackend);

/// Teams' answer to joining a meeting (TASK-0894): on the call's first
/// connected state, the meeting's chat unmuted as your settings have it
/// and a declined meeting's chat listed again (autoEnableMeetingConversation
/// Alerts; Teams skips a meeting with live chat, which callers check).
pub(crate) fn wake_meeting_chat_on_join(thread: &str) {
    if !thread.starts_with("19:meeting_") {
        return;
    }
    let thread = thread.to_string();
    runtime().spawn(async move {
        if let Ok(client) = TeamsClient::new().await {
            api::meeting_wake::wake(&client, &thread, api::meeting_wake::Act::Join).await;
        }
    });
}

// Plain accessors for code outside the domain (Qt thread).
pub(crate) fn call_state() -> QString {
    CALL.with(|o| o.call_state().clone()).unwrap_or_default()
}
pub(crate) fn set_call_state(v: QString) {
    CALL.with(|o| o.set_call_state(v));
}
pub(crate) fn call_peer() -> QString {
    CALL.with(|o| o.call_peer().clone()).unwrap_or_default()
}
pub(crate) fn set_call_peer(v: QString) {
    CALL.with(|o| o.set_call_peer(v));
}
pub(crate) fn call_peer_id() -> QString {
    CALL.with(|o| o.call_peer_id().clone()).unwrap_or_default()
}
pub(crate) fn set_call_peer_id(v: QString) {
    CALL.with(|o| o.set_call_peer_id(v));
}
pub(crate) fn set_call_video_offered(v: bool) {
    CALL.with(|o| o.set_call_video_offered(v));
}
pub(crate) fn call_can_video() -> bool {
    CALL.with(|o| *o.call_can_video()).unwrap_or_default()
}
pub(crate) fn set_call_can_video(v: bool) {
    CALL.with(|o| o.set_call_can_video(v));
}
pub(crate) fn set_call_camera_pending(v: bool) {
    CALL.with(|o| o.set_call_camera_pending(v));
}
pub(crate) fn call_camera_on() -> bool {
    CALL.with(|o| *o.call_camera_on()).unwrap_or_default()
}
pub(crate) fn set_call_camera_on(v: bool) {
    CALL.with(|o| o.set_call_camera_on(v));
}
pub(crate) fn call_meeting() -> bool {
    CALL.with(|o| *o.call_meeting()).unwrap_or_default()
}
pub(crate) fn set_call_meeting(v: bool) {
    CALL.with(|o| o.set_call_meeting(v));
    // Only a meeting hides names (TASK-0642).
    remask_call_views();
}
pub(crate) fn set_call_roster_json(v: QString) {
    // How many are in the call now, for code off the Qt thread (Teams'
    // network report is skipped at first in a meeting of 100 or more).
    let people =
        serde_json::from_str::<Vec<serde::de::IgnoredAny>>(&v.to_string()).map_or(0, |r| r.len());
    ROSTER_PEOPLE.store(people, std::sync::atomic::Ordering::Relaxed);
    // Who the meeting masks, from this roster; the window gets the roster
    // with their names as the meeting allows (TASK-0642).
    *raw(&RAW_ROSTER) = v.to_string();
    remask_call_views();
}

/// The call's views that name people, as the backend made them (before
/// the meeting's masking): what they're masked from again when the
/// masking changes.
static RAW_ROSTER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static RAW_CAPTIONS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static RAW_TRANSCRIPT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static RAW_CHAT_MEMBERS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static RAW_EXTRAS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static RAW_LOBBY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static RAW_CONTENT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// The Calls app's history as read (calls_json is it masked).
static RAW_CALLS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The Calls app's history (`raw`, a JSON list of call records) kept as
/// read and shown as each record's meeting allows (by its `thread_id`):
/// a hidden attendee's id, name and photo are not shown in its rows
/// (TASK-0642, Codex security review).
fn shown_calls(raw: &str) -> QString {
    *self::raw(&RAW_CALLS) = raw.to_string();
    QString::from(identity_mask::scrub_rows_by_chat(raw, "thread_id").as_str())
}
static RAW_LIVE_ROSTER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn raw(m: &'static std::sync::Mutex<String>) -> std::sync::MutexGuard<'static, String> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn raw_captions() -> std::sync::MutexGuard<'static, String> {
    raw(&RAW_CAPTIONS)
}
pub(crate) fn raw_transcript() -> std::sync::MutexGuard<'static, String> {
    raw(&RAW_TRANSCRIPT)
}

/// The meeting's masking (identity_mask) from the roster as the backend
/// made it and whether the meeting masks identities, and every view of
/// the call that names people published again through it: the roster
/// (its ids kept: the window acts on people by id, and their photo and
/// profile are refused by id), captions and RTT, the transcript; and,
/// when the masking changed, every view that names people
/// (crate::backend::republish_people_views, the one list).
pub(crate) fn remask_call_views() {
    let roster = raw(&RAW_ROSTER).clone();
    let list = serde_json::from_str::<Vec<serde_json::Value>>(&roster).unwrap_or_default();
    // (Only a meeting hides names: never a 1:1 or group call's view.)
    let mask = identity_mask::mask_of(
        call_identities_masked() && call_meeting(),
        &list,
        &crate::backend::core_user_mri(),
        &call_thread_id().to_string(),
        &tr("Attendee"),
        &tr("Attendee (%1)"),
    );
    if identity_mask::set(mask) {
        // (Every view that names people, this one's too: the one list.)
        crate::backend::republish_people_views();
    } else {
        publish_call_people(&roster);
    }
}

/// The call's roster, captions and transcript (what changes with every
/// update) published through the masking.
fn publish_call_people(roster: &str) {
    let roster_shown = QString::from(identity_mask::scrub_roster(roster).as_str());
    if CALL
        .with(|o| o.call_roster_json().clone())
        .unwrap_or_default()
        != roster_shown
    {
        CALL.with(|o| o.set_call_roster_json(roster_shown)); // identity_mask: masked above
    }
    let captions =
        QString::from(identity_mask::scrub_call_json(&raw(&RAW_CAPTIONS), false).as_str());
    if call_captions_json() != captions {
        CALL.with(|o| o.set_call_captions_json(captions)); // identity_mask: masked above
    }
    let transcript =
        QString::from(identity_mask::scrub_call_json(&raw(&RAW_TRANSCRIPT), false).as_str());
    if call_transcript_json() != transcript {
        CALL.with(|o| o.set_call_transcript_json(transcript)); // identity_mask: masked above
    }
}

/// The call's views that name people, every one, published again through
/// the meeting's masking (from crate::backend::republish_people_views,
/// when the masking changes).
pub(crate) fn republish_call_views() {
    let roster = raw(&RAW_ROSTER).clone();
    publish_call_people(&roster);
    let members = raw(&RAW_CHAT_MEMBERS).clone();
    set_call_chat_members_json(QString::from(members.as_str()));
    let extras = raw(&RAW_EXTRAS).clone();
    set_call_roster_extras_json(QString::from(extras.as_str()));
    let lobby = raw(&RAW_LOBBY).clone();
    set_call_lobby_json(QString::from(lobby.as_str()));
    let content = raw(&RAW_CONTENT).clone();
    set_call_content_json(QString::from(content.as_str()));
    let live = raw(&RAW_LIVE_ROSTER).clone();
    set_chat_live_roster_json(QString::from(live.as_str()));
    // The recording indicator's tip and notice (who started it, by name).
    CALL.with(|o| o.show_recording_indicator());
    // The Calls app's history.
    let calls = raw(&RAW_CALLS).clone();
    if !calls.is_empty() {
        CALL.with(|o| o.set_calls_json(shown_calls(&calls))); // identity_mask: shown_calls
    }
}

/// The call's roster size as last shown (0 without a call).
pub(crate) static ROSTER_PEOPLE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
pub(crate) fn call_video_json() -> QString {
    CALL.with(|o| o.call_video_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_video_json(v: QString) {
    CALL.with(|o| o.set_call_video_json(v));
}
pub(crate) fn call_speaker_mri() -> QString {
    CALL.with(|o| o.call_speaker_mri().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_speaker_mri(v: QString) {
    CALL.with(|o| o.set_call_speaker_mri(v));
}
pub(crate) fn call_speakers_json() -> QString {
    CALL.with(|o| o.call_speakers_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_speakers_json(v: QString) {
    CALL.with(|o| o.set_call_speakers_json(v));
}
pub(crate) fn call_speaking_json() -> QString {
    CALL.with(|o| o.call_speaking_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_speaking_json(v: QString) {
    CALL.with(|o| o.set_call_speaking_json(v));
}
pub(crate) fn set_call_signing_json(v: QString) {
    CALL.with(|o| o.set_call_signing_json(v));
}
pub(crate) fn call_muted_by_meeting() -> bool {
    CALL.with(|o| *o.call_muted_by_meeting())
        .unwrap_or_default()
}
pub(crate) fn set_call_muted_by_meeting(v: bool) {
    CALL.with(|o| o.set_call_muted_by_meeting(v));
}
pub(crate) fn set_call_speaking_while_muted(v: bool) {
    CALL.with(|o| o.set_call_speaking_while_muted(v));
}
/// Who's in the open chat's call (its header's avatars; TASK-0642: a
/// meeting's chat without the people its meeting hides).
pub(crate) fn set_chat_live_roster_json(v: QString) {
    let chat = chat::current_chat_id().to_string();
    *raw(&RAW_LIVE_ROSTER) = v.to_string();
    let shown = identity_mask::people_json(identity_mask::for_chat(&chat).as_ref(), &v.to_string());
    CALL.with(|o| o.set_chat_live_roster_json(QString::from(shown.as_str()))); // identity_mask: masked above
}
pub(crate) fn call_muted_remotely() -> i32 {
    CALL.with(|o| *o.call_muted_remotely()).unwrap_or_default()
}
pub(crate) fn set_call_muted_remotely(v: i32) {
    CALL.with(|o| o.set_call_muted_remotely(v));
}
pub(crate) fn call_network_strength() -> QString {
    CALL.with(|o| o.call_network_strength().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_network_strength(v: QString) {
    CALL.with(|o| o.set_call_network_strength(v));
}
pub(crate) fn set_call_language_mismatch(v: QString) {
    CALL.with(|o| o.set_call_language_mismatch(v));
}
pub(crate) fn call_meeting_locked() -> bool {
    CALL.with(|o| *o.call_meeting_locked()).unwrap_or_default()
}
pub(crate) fn set_call_meeting_locked(v: bool) {
    CALL.with(|o| o.set_call_meeting_locked(v));
}
pub(crate) fn set_call_roster_pushes_missing(v: bool) {
    CALL.with(|o| o.set_call_roster_pushes_missing(v));
}
pub(crate) fn call_scheduled() -> bool {
    CALL.with(|o| *o.call_scheduled()).unwrap_or_default()
}
pub(crate) fn set_call_scheduled(v: bool) {
    CALL.with(|o| o.set_call_scheduled(v));
}
pub(crate) fn call_adhoc_meeting() -> bool {
    CALL.with(|o| *o.call_adhoc_meeting()).unwrap_or_default()
}
pub(crate) fn set_call_adhoc_meeting(v: bool) {
    CALL.with(|o| o.set_call_adhoc_meeting(v));
}
pub(crate) fn call_meet_now() -> bool {
    CALL.with(|o| *o.call_meet_now()).unwrap_or_default()
}
pub(crate) fn set_call_meet_now(v: bool) {
    CALL.with(|o| o.set_call_meet_now(v));
}
pub(crate) fn call_group() -> bool {
    CALL.with(|o| *o.call_group()).unwrap_or_default()
}
pub(crate) fn set_call_group(v: bool) {
    CALL.with(|o| o.set_call_group(v));
}
pub(crate) fn call_invites_json() -> QString {
    CALL.with(|o| o.call_invites_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_invites_json(v: QString) {
    CALL.with(|o| o.set_call_invites_json(v));
}
pub(crate) fn set_call_lobby_presenter(v: bool) {
    CALL.with(|o| o.set_call_lobby_presenter(v));
}
pub(crate) fn call_attendee_restrictions() -> i32 {
    CALL.with(|o| *o.call_attendee_restrictions())
        .unwrap_or_default()
}
pub(crate) fn set_call_attendee_restrictions(v: i32) {
    CALL.with(|o| o.set_call_attendee_restrictions(v));
}
pub(crate) fn call_test() -> bool {
    CALL.with(|o| *o.call_test()).unwrap_or_default()
}
pub(crate) fn set_call_test(v: bool) {
    CALL.with(|o| o.set_call_test(v));
}
pub(crate) fn set_call_share_sound(v: bool) {
    CALL.with(|o| o.set_call_share_sound(v));
}
pub(crate) fn call_presenting_json() -> QString {
    CALL.with(|o| o.call_presenting_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_presenting_json(v: QString) {
    CALL.with(|o| o.set_call_presenting_json(v));
}
pub(crate) fn call_content_json() -> QString {
    CALL.with(|o| o.call_content_json().clone())
        .unwrap_or_default()
}
/// What's being shared, and by whom (TASK-0642: through the meeting's
/// masking, ids kept to act on the share by).
pub(crate) fn set_call_content_json(v: QString) {
    *raw(&RAW_CONTENT) = v.to_string();
    let shown = identity_mask::scrub_call_json(&v.to_string(), true);
    CALL.with(|o| o.set_call_content_json(QString::from(shown.as_str()))); // identity_mask: masked above
}
pub(crate) fn call_test_report() -> QString {
    CALL.with(|o| o.call_test_report().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_test_report(v: QString) {
    CALL.with(|o| o.set_call_test_report(v));
}
pub(crate) fn set_call_ai_indicator(v: bool) {
    CALL.with(|o| o.set_call_ai_indicator(v));
}
pub(crate) fn call_ai_available() -> bool {
    CALL.with(|o| *o.call_ai_available()).unwrap_or_default()
}
pub(crate) fn set_call_ai_available(v: bool) {
    CALL.with(|o| o.set_call_ai_available(v));
}
pub(crate) fn call_copilot_only() -> bool {
    CALL.with(|o| *o.call_copilot_only()).unwrap_or_default()
}
pub(crate) fn set_call_copilot_only(v: bool) {
    CALL.with(|o| o.set_call_copilot_only(v));
}
pub(crate) fn call_copilot_running() -> bool {
    CALL.with(|o| *o.call_copilot_running()).unwrap_or_default()
}
pub(crate) fn set_call_copilot_running(v: bool) {
    CALL.with(|o| o.set_call_copilot_running(v));
}
pub(crate) fn call_ai_facilitator() -> bool {
    CALL.with(|o| *o.call_ai_facilitator()).unwrap_or_default()
}
pub(crate) fn set_call_ai_facilitator(v: bool) {
    CALL.with(|o| o.set_call_ai_facilitator(v));
}
pub(crate) fn call_ai_facilitator_voice() -> bool {
    CALL.with(|o| *o.call_ai_facilitator_voice())
        .unwrap_or_default()
}
pub(crate) fn set_call_ai_facilitator_voice(v: bool) {
    CALL.with(|o| o.set_call_ai_facilitator_voice(v));
}
pub(crate) fn call_everyone_presents() -> bool {
    CALL.with(|o| *o.call_everyone_presents())
        .unwrap_or_default()
}
pub(crate) fn set_call_everyone_presents(v: bool) {
    CALL.with(|o| o.set_call_everyone_presents(v));
}
pub(crate) fn call_share_meeting() -> QString {
    CALL.with(|o| o.call_share_meeting().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_share_meeting(v: QString) {
    CALL.with(|o| o.set_call_share_meeting(v));
}
pub(crate) fn call_sharing_server_muted() -> bool {
    CALL.with(|o| *o.call_sharing_server_muted())
        .unwrap_or_default()
}
pub(crate) fn set_call_sharing_server_muted(v: bool) {
    CALL.with(|o| o.set_call_sharing_server_muted(v));
}
pub(crate) fn call_participant_renaming() -> bool {
    CALL.with(|o| *o.call_participant_renaming())
        .unwrap_or_default()
}
pub(crate) fn set_call_participant_renaming(v: bool) {
    CALL.with(|o| o.set_call_participant_renaming(v));
}
pub(crate) fn call_reactions_off() -> bool {
    CALL.with(|o| *o.call_reactions_off()).unwrap_or_default()
}
pub(crate) fn set_call_reactions_off(v: bool) {
    CALL.with(|o| o.set_call_reactions_off(v));
}
pub(crate) fn call_presenter_limited() -> bool {
    CALL.with(|o| *o.call_presenter_limited())
        .unwrap_or_default()
}
pub(crate) fn set_call_presenter_limited(v: bool) {
    CALL.with(|o| o.set_call_presenter_limited(v));
}
pub(crate) fn call_identities_masked() -> bool {
    CALL.with(|o| *o.call_identities_masked())
        .unwrap_or_default()
}
pub(crate) fn set_call_identities_masked(v: bool) {
    CALL.with(|o| o.set_call_identities_masked(v));
    // The call's views again, masked (or not) as the meeting now says.
    remask_call_views();
}
pub(crate) fn call_compliance_json() -> QString {
    CALL.with(|o| o.call_compliance_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_compliance_json(v: QString) {
    CALL.with(|o| o.set_call_compliance_json(v));
}
pub(crate) fn call_ai_on() -> bool {
    CALL.with(|o| *o.call_ai_on()).unwrap_or_default()
}
pub(crate) fn set_call_ai_on(v: bool) {
    CALL.with(|o| o.set_call_ai_on(v));
}
pub(crate) fn call_recording_state() -> QString {
    CALL.with(|o| o.call_recording_state().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_recording_state(v: QString) {
    CALL.with(|o| o.set_call_recording_state(v));
}
pub(crate) fn call_recording_tip() -> QString {
    CALL.with(|o| o.call_recording_tip().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_recording_tip(v: QString) {
    // (Its one caller, show_recording_indicator, names people through
    // known_name, masked.)
    CALL.with(|o| o.set_call_recording_tip(v)); // identity_mask: known_name masks it
}
pub(crate) fn call_recording_waiting() -> QString {
    CALL.with(|o| o.call_recording_waiting().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_recording_waiting(v: QString) {
    CALL.with(|o| o.set_call_recording_waiting(v));
}
pub(crate) fn call_recording_notice() -> QString {
    CALL.with(|o| o.call_recording_notice().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_recording_notice(v: QString) {
    // (Its one caller, show_recording_indicator, names people through
    // known_name, masked.)
    CALL.with(|o| o.set_call_recording_notice(v)); // identity_mask: known_name masks it
}
pub(crate) fn call_recording_consent_required() -> bool {
    CALL.with(|o| *o.call_recording_consent_required())
        .unwrap_or_default()
}
pub(crate) fn set_call_recording_consent_required(v: bool) {
    CALL.with(|o| o.set_call_recording_consent_required(v));
}
pub(crate) fn call_recording_consent_enabled() -> bool {
    CALL.with(|o| *o.call_recording_consent_enabled())
        .unwrap_or_default()
}
pub(crate) fn set_call_recording_consent_enabled(v: bool) {
    CALL.with(|o| o.set_call_recording_consent_enabled(v));
}
pub(crate) fn set_call_meeting_info_json(v: QString) {
    CALL.with(|o| o.set_call_meeting_info_json(v));
}
pub(crate) fn call_phone_json() -> QString {
    CALL.with(|o| o.call_phone_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_phone_json(v: QString) {
    CALL.with(|o| o.set_call_phone_json(v));
}
pub(crate) fn set_call_interpreter_json(v: QString) {
    CALL.with(|o| o.set_call_interpreter_json(v));
}
pub(crate) fn set_call_event_json(v: QString) {
    CALL.with(|o| o.set_call_event_json(v));
}
pub(crate) fn call_stream_json() -> QString {
    CALL.with(|o| o.call_stream_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_stream_json(v: QString) {
    CALL.with(|o| o.set_call_stream_json(v));
}
pub(crate) fn set_prejoin_phone_json(v: QString) {
    CALL.with(|o| o.set_prejoin_phone_json(v));
}
pub(crate) fn other_device_call_json() -> QString {
    CALL.with(|o| o.other_device_call_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_other_device_call_json(v: QString) {
    CALL.with(|o| o.set_other_device_call_json(v));
}
pub(crate) fn set_prejoin_event_json(v: QString) {
    CALL.with(|o| o.set_prejoin_event_json(v));
}
/// The pre-join screen's facts, its "In this meeting" people among them
/// (TASK-0642: those the service masks shown as "Attendee", before the
/// meeting's own masking is known).
pub(crate) fn set_prejoin_info_json(v: QString) {
    let shown = identity_mask::scrub_prejoin(
        &v.to_string(),
        &core_user_mri(),
        &tr("Attendee"),
        &tr("Attendee (%1)"),
    );
    CALL.with(|o| o.set_prejoin_info_json(QString::from(shown.as_str()))); // identity_mask: masked above
}
pub(crate) fn prejoin_info_json() -> QString {
    CALL.with(|o| o.prejoin_info_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_prejoin_captcha_json(v: QString) {
    CALL.with(|o| o.set_prejoin_captcha_json(v));
}
pub(crate) fn set_call_notes_url(v: QString) {
    CALL.with(|o| o.set_call_notes_url(v));
}
pub(crate) fn set_call_end_reason(v: QString) {
    CALL.with(|o| o.set_call_end_reason(v));
}
pub(crate) fn set_call_answered_by(v: QString) {
    CALL.with(|o| o.set_call_answered_by(v));
}
pub(crate) fn set_call_controls_json(v: QString) {
    CALL.with(|o| o.set_call_controls_json(v));
}
pub(crate) fn set_ddv_json(v: QString) {
    CALL.with(|o| o.set_ddv_json(v));
}
pub(crate) fn set_voice_isolation_json(v: QString) {
    CALL.with(|o| o.set_voice_isolation_json(v));
}
pub(crate) fn call_transcript_json() -> QString {
    CALL.with(|o| o.call_transcript_json().clone())
        .unwrap_or_default()
}
/// The transcript (TASK-0642: through the meeting's masking).
pub(crate) fn set_call_transcript_json(v: QString) {
    *raw(&RAW_TRANSCRIPT) = v.to_string();
    let shown = QString::from(identity_mask::scrub_call_json(&v.to_string(), false).as_str());
    CALL.with(|o| o.set_call_transcript_json(shown)); // identity_mask: masked above
}
pub(crate) fn call_captions_json() -> QString {
    CALL.with(|o| o.call_captions_json().clone())
        .unwrap_or_default()
}
/// Captions and RTT (TASK-0642: through the meeting's masking).
pub(crate) fn set_call_captions_json(v: QString) {
    *raw(&RAW_CAPTIONS) = v.to_string();
    let shown = QString::from(identity_mask::scrub_call_json(&v.to_string(), false).as_str());
    CALL.with(|o| o.set_call_captions_json(shown)); // identity_mask: masked above
}
pub(crate) fn call_captions_on() -> bool {
    CALL.with(|o| *o.call_captions_on()).unwrap_or_default()
}
pub(crate) fn set_call_captions_on(v: bool) {
    CALL.with(|o| o.set_call_captions_on(v));
}
pub(crate) fn call_health_json() -> QString {
    CALL.with(|o| o.call_health_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_health_json(v: QString) {
    CALL.with(|o| o.set_call_health_json(v));
}
pub(crate) fn call_timer_json() -> QString {
    CALL.with(|o| o.call_timer_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_timer_json(v: QString) {
    CALL.with(|o| o.set_call_timer_json(v));
}
pub(crate) fn call_rtt_on() -> bool {
    CALL.with(|o| *o.call_rtt_on()).unwrap_or_default()
}
pub(crate) fn set_call_rtt_on(v: bool) {
    CALL.with(|o| o.set_call_rtt_on(v));
}
pub(crate) fn set_call_rtt_initiator(v: bool) {
    CALL.with(|o| o.set_call_rtt_initiator(v));
}
pub(crate) fn call_privacy_url() -> QString {
    CALL.with(|o| o.call_privacy_url().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_privacy_url(v: QString) {
    CALL.with(|o| o.set_call_privacy_url(v));
}
pub(crate) fn call_captions_language() -> QString {
    CALL.with(|o| o.call_captions_language().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_captions_language(v: QString) {
    CALL.with(|o| o.set_call_captions_language(v));
}
pub(crate) fn set_call_accessibility_json(v: QString) {
    CALL.with(|o| o.set_call_accessibility_json(v));
}
pub(crate) fn call_notifications_muted() -> bool {
    CALL.with(|o| *o.call_notifications_muted())
        .unwrap_or_default()
}
pub(crate) fn set_call_notifications_muted(v: bool) {
    CALL.with(|o| o.set_call_notifications_muted(v));
}
pub(crate) fn call_chat_bubbles_suppressed() -> bool {
    CALL.with(|o| *o.call_chat_bubbles_suppressed())
        .unwrap_or_default()
}
pub(crate) fn set_call_chat_bubbles_suppressed(v: bool) {
    CALL.with(|o| o.set_call_chat_bubbles_suppressed(v));
}
pub(crate) fn call_lock_notices() -> i32 {
    CALL.with(|o| *o.call_lock_notices()).unwrap_or_default()
}
pub(crate) fn set_call_lock_notices(v: i32) {
    CALL.with(|o| o.set_call_lock_notices(v));
}
pub(crate) fn call_share_mri() -> QString {
    CALL.with(|o| o.call_share_mri().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_share_mri(v: QString) {
    CALL.with(|o| o.set_call_share_mri(v));
}
pub(crate) fn call_lobby_json() -> QString {
    CALL.with(|o| o.call_lobby_json().clone())
        .unwrap_or_default()
}
/// Who waits in the lobby (organizers and presenters see it; TASK-0642:
/// through the meeting's masking, ids kept to admit them by).
pub(crate) fn set_call_lobby_json(v: QString) {
    *raw(&RAW_LOBBY) = v.to_string();
    let shown = identity_mask::scrub_call_json(&v.to_string(), true);
    CALL.with(|o| o.set_call_lobby_json(QString::from(shown.as_str()))); // identity_mask: masked above
}
pub(crate) fn call_thread_id() -> QString {
    CALL.with(|o| o.call_thread_id().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_thread_id(v: QString) {
    CALL.with(|o| o.set_call_thread_id(v));
}
pub(crate) fn call_muted() -> bool {
    CALL.with(|o| *o.call_muted()).unwrap_or_default()
}
/// The window's mute, decided here (on the Qt thread): the tasks' mirror
/// too (TASK-1131).
pub(crate) fn set_call_muted(v: bool) {
    window_shows_muted(v);
    CALL.with(|o| o.set_call_muted(v));
}
/// The window's mute following what a task decided (and mirrored) under
/// the slot's lock: the property only. (An older update running late must
/// not write the mirror back over a newer click: TASK-1131.)
pub(crate) fn set_call_muted_shown(v: bool) {
    window_follows_muted(v);
    CALL.with(|o| o.set_call_muted(v));
}
pub(crate) fn call_held() -> bool {
    CALL.with(|o| *o.call_held()).unwrap_or_default()
}
pub(crate) fn call_connected_at_ms() -> f64 {
    CALL.with(|o| *o.call_connected_at_ms()).unwrap_or_default()
}
pub(crate) fn set_call_connected_at_ms(v: f64) {
    CALL.with(|o| o.set_call_connected_at_ms(v));
}
pub(crate) fn set_call_held(v: bool) {
    CALL.with(|o| o.set_call_held(v));
}
pub(crate) fn call_held_by_peer() -> bool {
    CALL.with(|o| *o.call_held_by_peer()).unwrap_or_default()
}
pub(crate) fn set_call_held_by_peer(v: bool) {
    CALL.with(|o| o.set_call_held_by_peer(v));
}
pub(crate) fn set_call_waiting_json(v: QString) {
    CALL.with(|o| o.set_call_waiting_json(v));
}
pub(crate) fn set_call_toast_json(v: QString) {
    CALL.with(|o| o.set_call_toast_json(v));
}
pub(crate) fn call_remote_frame() -> QString {
    CALL.with(|o| o.call_remote_frame().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_remote_frame(v: QString) {
    CALL.with(|o| o.set_call_remote_frame(v));
}
pub(crate) fn set_call_e2ee(v: bool) {
    CALL.with(|o| o.set_call_e2ee(v));
}
pub(crate) fn set_call_e2ee_numbers(v: QString) {
    CALL.with(|o| o.set_call_e2ee_numbers(v));
}
pub(crate) fn set_call_park_code(v: QString) {
    CALL.with(|o| o.set_call_park_code(v));
}
pub(crate) fn call_transfer() -> String {
    CALL.with(|o| o.call_transfer().to_string())
        .unwrap_or_default()
}
pub(crate) fn set_call_transfer(v: &str) {
    CALL.with(|o| o.set_call_transfer(QString::from(v)));
}
pub(crate) fn set_call_held_call_json(v: QString) {
    CALL.with(|o| o.set_call_held_call_json(v));
}
pub(crate) fn set_call_held_calls_json(v: QString) {
    CALL.with(|o| o.set_call_held_calls_json(v));
}
pub(crate) fn set_call_continues(v: bool) {
    CALL.with(|o| o.set_call_continues(v));
}
pub(crate) fn set_call_voicemail(v: bool) {
    CALL.with(|o| o.set_call_voicemail(v));
}
pub(crate) fn set_call_attendant_test(v: bool) {
    CALL.with(|o| o.set_call_attendant_test(v));
}
pub(crate) fn set_call_can_park(v: bool) {
    CALL.with(|o| o.set_call_can_park(v));
}
pub(crate) fn set_call_consult_json(v: QString) {
    CALL.with(|o| o.set_call_consult_json(v));
}
pub(crate) fn call_can_dtmf() -> bool {
    CALL.with(|o| *o.call_can_dtmf()).unwrap_or_default()
}
pub(crate) fn set_call_can_dtmf(v: bool) {
    CALL.with(|o| o.set_call_can_dtmf(v));
}
pub(crate) fn call_can_share() -> bool {
    CALL.with(|o| *o.call_can_share()).unwrap_or_default()
}
pub(crate) fn set_call_can_share(v: bool) {
    CALL.with(|o| o.set_call_can_share(v));
}
pub(crate) fn call_sharing() -> bool {
    CALL.with(|o| *o.call_sharing()).unwrap_or_default()
}
pub(crate) fn set_call_sharing(v: bool) {
    CALL.with(|o| o.set_call_sharing(v));
}
pub(crate) fn call_hand_raised() -> bool {
    CALL.with(|o| *o.call_hand_raised()).unwrap_or_default()
}
pub(crate) fn set_call_hand_raised(v: bool) {
    CALL.with(|o| o.set_call_hand_raised(v));
}
pub(crate) fn set_call_options_url(v: QString) {
    CALL.with(|o| o.set_call_options_url(v));
}
pub(crate) fn set_call_chat_url(v: QString) {
    CALL.with(|o| o.set_call_chat_url(v));
}
pub(crate) fn call_invite_url() -> QString {
    CALL.with(|o| o.call_invite_url().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_invite_url(v: QString) {
    CALL.with(|o| o.set_call_invite_url(v));
}
pub(crate) fn call_has_audio() -> bool {
    CALL.with(|o| *o.call_has_audio()).unwrap_or_default()
}
/// The window's audio, decided here (on the Qt thread): the tasks' mirror
/// too (TASK-1131).
pub(crate) fn set_call_has_audio(v: bool) {
    window_shows_audio(v);
    CALL.with(|o| o.set_call_has_audio(v));
}
/// The window's audio following what a task decided (and mirrored) under
/// the slot's lock: the property only (as [`set_call_muted_shown`]).
pub(crate) fn set_call_has_audio_shown(v: bool) {
    window_follows_audio(v);
    CALL.with(|o| o.set_call_has_audio(v));
}
pub(crate) fn room_remote_layout() -> QString {
    CALL.with(|o| o.room_remote_layout().clone())
        .unwrap_or_default()
}
pub(crate) fn set_room_remote_json(v: QString) {
    CALL.with(|o| o.set_room_remote_json(v));
}
pub(crate) fn room_remote_content() -> bool {
    CALL.with(|o| *o.room_remote_content()).unwrap_or_default()
}
pub(crate) fn header_call_video() -> bool {
    CALL.with(|o| *o.header_call_video()).unwrap_or_default()
}
pub(crate) fn set_header_call_video(v: bool) {
    CALL.with(|o| o.set_header_call_video(v));
}
/// The meeting chat's members for the People pane (TASK-0642: without the
/// people the meeting hides).
pub(crate) fn set_call_chat_members_json(v: QString) {
    *raw(&RAW_CHAT_MEMBERS) = v.to_string();
    let shown = identity_mask::people_json(Some(&identity_mask::current()), &v.to_string());
    CALL.with(|o| o.set_call_chat_members_json(QString::from(shown.as_str()))); // identity_mask: masked above
}
/// The People pane's invitees and suggestions (TASK-0642: as the chat's
/// members).
pub(crate) fn set_call_roster_extras_json(v: QString) {
    *raw(&RAW_EXTRAS) = v.to_string();
    let shown = identity_mask::people_json(Some(&identity_mask::current()), &v.to_string());
    CALL.with(|o| o.set_call_roster_extras_json(QString::from(shown.as_str()))); // identity_mask: masked above
}
pub(crate) fn call_roster_extras_json() -> QString {
    CALL.with(|o| o.call_roster_extras_json().clone())
        .unwrap_or_default()
}
pub(crate) fn call_lobby_thread() -> QString {
    CALL.with(|o| o.call_lobby_thread().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_lobby_thread(v: QString) {
    CALL.with(|o| o.set_call_lobby_thread(v));
}
pub(crate) fn call_breakout_json() -> QString {
    CALL.with(|o| o.call_breakout_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_breakout_json(v: QString) {
    CALL.with(|o| o.set_call_breakout_json(v));
}
pub(crate) fn set_call_breakout_rooms_json(v: QString) {
    CALL.with(|o| o.set_call_breakout_rooms_json(v));
}
pub(crate) fn meeting_breakout_json() -> QString {
    CALL.with(|o| o.meeting_breakout_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_meeting_breakout_json(v: QString) {
    CALL.with(|o| o.set_meeting_breakout_json(v));
}
pub(crate) fn set_call_breakout_all_json(v: QString) {
    CALL.with(|o| o.set_call_breakout_all_json(v));
}
pub(crate) fn call_breakout_room_json() -> QString {
    CALL.with(|o| o.call_breakout_room_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_breakout_room_json(v: QString) {
    CALL.with(|o| o.set_call_breakout_room_json(v));
}
pub(crate) fn call_held_meeting_json() -> QString {
    CALL.with(|o| o.call_held_meeting_json().clone())
        .unwrap_or_default()
}
pub(crate) fn set_call_held_meeting_json(v: QString) {
    CALL.with(|o| o.set_call_held_meeting_json(v));
}

#[derive(Default)]
pub struct CallRust {
    audio_test_json: QString,
    recognition_json: QString,
    ringer_on: bool,
    call_state: QString,
    call_peer: QString,
    call_peer_id: QString,
    call_video_offered: bool,
    call_meeting: bool,
    call_can_video: bool,
    call_camera_pending: bool,
    call_camera_busy: bool,
    call_camera_on: bool,
    global_shortcuts_bound: QString,
    call_roster_json: QString,
    call_video_json: QString,
    call_speaker_mri: QString,
    call_speakers_json: QString,
    call_speaking_json: QString,
    call_signing_json: QString,
    call_muted_by_meeting: bool,
    chat_live_roster_json: QString,
    call_muted_remotely: i32,
    call_meeting_locked: bool,
    call_roster_pushes_missing: bool,
    call_network_strength: QString,
    call_language_mismatch: QString,
    call_scheduled: bool,
    call_adhoc_meeting: bool,
    call_group: bool,
    call_invites_json: QString,
    call_lobby_presenter: bool,
    call_attendee_restrictions: i32,
    call_speaking_while_muted: bool,
    call_test: bool,
    call_share_sound: bool,
    call_presenting_json: QString,
    call_content_json: QString,
    call_test_report: QString,
    call_ai_indicator: bool,
    call_ai_available: bool,
    call_copilot_only: bool,
    call_copilot_running: bool,
    call_ai_facilitator: bool,
    call_ai_facilitator_voice: bool,
    /// The meeting is a Meet now (Facilitator's agenda timer is off there).
    call_meet_now: bool,
    call_everyone_presents: bool,
    call_share_meeting: QString,
    call_sharing_server_muted: bool,
    call_participant_renaming: bool,
    call_reactions_off: bool,
    call_presenter_limited: bool,
    call_identities_masked: bool,
    call_compliance_json: QString,
    call_ai_on: bool,
    call_recording_state: QString,
    call_recording_tip: QString,
    call_recording_waiting: QString,
    call_recording_notice: QString,
    call_recording_consent_required: bool,
    call_recording_consent_enabled: bool,
    call_meeting_info_json: QString,
    call_phone_json: QString,
    call_interpreter_json: QString,
    call_event_json: QString,
    call_stream_json: QString,
    prejoin_phone_json: QString,
    prejoin_event_json: QString,
    prejoin_info_json: QString,
    prejoin_captcha_json: QString,
    other_device_call_json: QString,
    call_notes_url: QString,
    call_end_reason: QString,
    call_answered_by: QString,
    call_controls_json: QString,
    ddv_json: QString,
    voice_isolation_json: QString,
    call_transcript_json: QString,
    call_captions_json: QString,
    call_captions_on: bool,
    call_timer_json: QString,
    call_health_json: QString,
    call_rtt_on: bool,
    call_rtt_initiator: bool,
    call_privacy_url: QString,
    call_captions_language: QString,
    call_accessibility_json: QString,
    call_notifications_muted: bool,
    call_chat_bubbles_suppressed: bool,
    call_lock_notices: i32,
    call_share_mri: QString,
    call_lobby_json: QString,
    call_thread_id: QString,
    call_muted: bool,
    call_held: bool,
    call_held_by_peer: bool,
    call_waiting_json: QString,
    call_toast_json: QString,
    call_remote_frame: QString,
    call_e2ee: bool,
    call_e2ee_numbers: QString,
    call_park_code: QString,
    call_transfer: QString,
    call_held_call_json: QString,
    call_held_calls_json: QString,
    call_continues: bool,
    call_connected_at_ms: f64,
    call_voicemail: bool,
    call_attendant_test: bool,
    call_can_park: bool,
    call_consult_json: QString,
    call_can_dtmf: bool,
    call_can_share: bool,
    call_sharing: bool,
    call_hand_raised: bool,
    call_options_url: QString,
    call_chat_url: QString,
    call_invite_url: QString,
    call_has_audio: bool,
    room_remote_layout: QString,
    room_remote_content: bool,
    room_remote_json: QString,
    header_call_video: bool,
    call_chat_members_json: QString,
    call_roster_extras_json: QString,
    call_lobby_thread: QString,
    call_breakout_json: QString,
    call_breakout_rooms_json: QString,
    meeting_breakout_json: QString,
    call_breakout_all_json: QString,
    call_breakout_room_json: QString,
    call_held_meeting_json: QString,
    /// A 1:1 call became a group call: its title is the others in its
    /// chat, as Teams titles it, once the chat's members are known.
    pub(super) call_title_from_chat: bool,
    /// A 1:1 call is turning into a group call (its first invitation is
    /// out); people picked meanwhile wait in `queued_invites` (MRI, name).
    pub(super) escalating: bool,
    pub(super) queued_invites: Vec<(String, String)>,
    /// Room mode: the title Teams Rooms gives the invitation's call
    /// ([`teams_cli::calling::room_mode::call_title`]), shown once accepted.
    pub(super) room_call_title: String,
    /// Who is actively signing (call_signing_json's set).
    pub(super) active_signers: Vec<String>,
    pub(super) presenting: presenting::Presenting,
    pub(super) content: content_share::ContentShare,
    /// The presenter we watch (their data source), for give / take control.
    pub(super) presenting_viewing: Option<u32>,
    /// The roster's data sources last told to give / take control.
    pub(super) presenting_known: Vec<u32>,
    /// The ended call's Call health values, for the call quality survey's
    /// report.
    pub(super) cqf_metrics: Vec<(String, String)>,
    pub(super) call_ai_facilitator_live_notes: bool,
    /// Recording starters whose names were looked up (once each).
    pub(super) recording_names_asked: std::collections::HashSet<String>,
    /// The account's calls on all its devices (the user call store), the
    /// banner's dismissed calls, and a read in flight.
    pub(super) other_device_calls: Vec<api::active_calls::UserCall>,
    pub(super) other_device_dismissed: HashSet<String>,
    pub(super) other_device_reading: super::other_device::ReadGate,
    /// Join now (or as an attendee) is looking at the preheated call.
    pub(super) prejoin_picking: bool,
    /// The calls' ids, mirrored from the call slot (the Qt thread never
    /// takes its lock).
    pub(super) call_ids: CallIds,
    /// The phone "Call me" put in the meeting (for Disconnect).
    pub(super) phone_mri: String,
    /// The meeting timer's clock skew (now − the service's stamp, from
    /// live updates only), ms.
    pub(super) timer_skew_ms: i64,
    /// The meeting's agenda timer as last received (for the agenda's edits).
    pub(super) agenda_seen: teams_cli::calling::meeting_timer::Timer,
    /// Real-time text lines being typed, by sender's data source.
    pub(super) rtt_lines: teams_cli::calling::rtt::Lines,
    /// The RTT lines typed now, one per person (the captions window lists
    /// them after the captions).
    pub(super) rtt_typing: Vec<teams_cli::calling::transcript::Entry>,
    /// The RTT box: what it says, and what's still to send.
    pub(super) rtt_box: teams_cli::calling::rtt::Input,
    /// Live captions' recent results.
    pub(super) captions: Vec<teams_cli::calling::transcript::Entry>,
    /// Captions started for us and our endpoint says we want them.
    pub(super) captions_published: bool,
    /// The Transcript pane's rows.
    pub(super) transcript: Vec<teams_cli::calling::transcript::Entry>,
    /// What Copy join info copies (HTML, text).
    pub(super) meeting_join_info: (String, String),
    /// The meeting last joined (link, title), for Rejoin.
    pub(super) last_join: (QString, QString),
    /// The meeting a move (to a breakout room or back) left, as its window
    /// showed it: where a failed move goes back to.
    pub(super) move_undo: Option<MoveUndo>,
    /// A move's (a breakout room, or back): the audio as the window showed
    /// it in the call left (TASK-1126): the next call takes it along, and
    /// the call left takes it back if it's shown again (see [`MoveAudio`]).
    pub(super) move_audio: MoveAudio,
    /// What the meeting's call recorder does (for the recording
    /// indicator's names as the roster changes).
    pub(super) processing: teams_cli::calling::roster::Processing,
    /// Who joined and left the meeting we're in (the attendance list).
    pub(super) attendance: teams_cli::calling::meeting_options::AttendanceLog,
    /// Who waits in the lobby, from the roster (Teams' InLobby partition)
    /// and the lobby list Teams' service gives; callLobbyJson shows it to
    /// those who can let people in.
    pub(super) lobby_people: Vec<teams_cli::calling::outgoing::LobbyPerson>,
    pub(super) roster: Vec<teams_cli::calling::roster::Participant>,
    /// Your own roster entry (role, state) in a main meeting put on hold
    /// for a breakout room: the room's roster replaces it meanwhile.
    pub(super) held_self: Vec<teams_cli::calling::roster::Participant>,
    /// We asked the meeting to lift its mute; the mic opens once the
    /// roster says it did (as Teams does).
    pub(super) unmute_pending: bool,
    /// The post whose thread the next channel Meet now goes in (a reply's
    /// Meet Now), or empty.
    pub(super) meet_now_root: String,
    /// Call waiting: the held calls' content sharing, for when the window
    /// goes back to each (TASK-0502, TASK-0631).
    pub(super) held_content: Vec<content_share::ContentShare>,

    /// Room mode: the call the room is in leaves by itself once nobody
    /// else is left (Teams Rooms' auto exit), and someone else was there.
    pub(super) room_auto_exit: bool,
    pub(super) room_saw_others: bool,
    /// Room mode: the ad-hoc meeting had more than one other person in it
    /// (Teams Rooms' meetingEscalated): then it isn't left at once.
    pub(super) room_escalated: bool,
    /// We are a Signer in this meeting (we published dhhSigner).
    pub(super) sign_signer: bool,
    /// When the sign detection model may be fetched (again): one at a
    /// time, waiting longer after each failure.
    pub(super) sign_model_retry: teams_cli::calling::sign_detection::Retry,
    /// The 500 ms sign detection ticker, while it runs: clearing the flag
    /// stops it.
    pub(super) sign_ticker: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// The meeting's recording consent and where we stand on it.
    pub(super) recording_consent: (
        teams_cli::calling::recording_consent::Details,
        teams_cli::calling::recording_consent::Consent,
    ),
    /// How wide each person's tile is drawn ({mri: px}), for the size of
    /// video to ask for.
    pub(super) video_widths: std::collections::HashMap<String, f64>,
    /// The order the stage shows those tiles in (they take the receive
    /// slots in that order, as Teams subscribes what it shows).
    pub(super) video_order: Vec<String>,
    /// Your skin tone for a raised hand (0..=5).
    pub(super) skin_tone: u8,
    /// A raise or lower the meeting hasn't confirmed yet: (raised, turn).
    /// Teams shows it at once and rolls it back after 10 s without the
    /// roster's confirmation.
    pub(super) hand_pending: Option<(bool, u64)>,
    /// Our hand as the roster last said.
    pub(super) roster_hand: bool,
    /// Whose video is focused (Teams' focus flag): they take slots first
    /// and the high-quality stream.
    pub(super) video_focus: Vec<String>,
    /// Others' videos are turned off (View › More options).
    pub(super) incoming_video_off: bool,
    calls_json: QString,
    voicemail_json: QString,
    call_recap_json: QString,
    transfer_people_json: QString,
}

impl Drop for CallRust {
    fn drop(&mut self) {
        CALL.unregister();
    }
}

impl cxx_qt::Constructor<()> for qobject::CallBackend {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> CallRust {
        CallRust::default()
    }

    fn initialize(self: Pin<&mut Self>, _: ()) {
        CALL.register(self);
    }
}

impl qobject::CallBackend {
    pub fn video_backgrounds(self: Pin<&mut Self>) -> QString {
        let list = crate::video_effects::catalog();
        if list.is_empty() {
            static LOADING: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !LOADING.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let qt = self.qt_thread();
                runtime().spawn(async move {
                    crate::video_effects::load_catalog().await;
                    LOADING.store(false, std::sync::atomic::Ordering::SeqCst);
                    let _ = qt.queue(|this| this.video_backgrounds_ready());
                });
            }
        }
        let json: Vec<serde_json::Value> = list.iter().map(|e| e.json()).collect();
        QString::from(serde_json::Value::Array(json).to_string().as_str())
    }

    pub fn video_tenant_backgrounds(self: Pin<&mut Self>) -> QString {
        // Loaded once (Teams reads them with its policies; an empty list is
        // an answer too), with the thumbnails still missing; after a failed
        // load, again only a while later (the ready signal reads this
        // again: no request loop).
        let _ = crate::video_effects::PICKER_QT.set(self.qt_thread());
        if !crate::video_effects::tenant_loaded() || crate::video_effects::tenant_thumbs_missing() {
            let qt = self.qt_thread();
            crate::video_effects::start_tenant_load(move || {
                let _ = qt.queue(|this| this.video_tenant_backgrounds_ready());
            });
        }
        let images: Vec<serde_json::Value> = crate::video_effects::tenant()
            .iter()
            .map(|e| e.json())
            .collect();
        let v = serde_json::json!({ "loaded": crate::video_effects::tenant_loaded(), "images": images });
        QString::from(v.to_string().as_str())
    }

    pub fn video_effects_stopped(&self) -> bool {
        ost_vfx::model_failed()
    }

    pub fn video_background_policy(&self) -> QString {
        // (ECS loading tells the views to read this again: the call bar and
        // Settings read it before any picker opens.)
        let _ = crate::video_effects::PICKER_QT.set(self.qt_thread());
        let flag = crate::video_effects::ecs_flag;
        // The meeting policy's video filters mode (Teams' setting is
        // policy-backed, meetingPolicy.videoFiltersMode); ECS' key only
        // where the policy has none.
        let set = crate::video_effects::video_filters_policy();
        let policy_set = set.is_some();
        let policy = set.unwrap_or_else(|| "AllFilters".into());
        let v = serde_json::json!({
            "policy": policy,
            "policySet": policy_set,
            "videoBackground": flag("enableVideoBackground", true),
            "userUpload": flag("enableVideoBackgroundUserUpload", true),
            // Teams 26334's own defaults where ECS says nothing (its prod
            // config, for the desktop app): video backgrounds on, uploads on,
            // the green screen preference on.
            "greenScreenPref": crate::video_effects::green_screen_pref(),
            // Teams' video effects apps (its video extensibility): OST's
            // Custom Filters, unless the organization blocks the app.
            "extensibility": teams_cli::policy::current().app_allowed(crate::video_effects::FILTERS_APP, false),
            // The organization's images loaded so far (their count, without
            // starting a load: ECS loading loads them).
            "tenantCount": crate::video_effects::tenant().len(),
            "tenantOn": flag("enableTenantMeetingBackgroundImages", true),
            "mandatoryTenant": flag("enableMandatoryTenantBackground", true),
            "requiredOn": flag("enableRequiredTenantBackground", true),
            "bannerOn": flag("enableManagedBackgroundEffectsBanner", true),
            // Teams: ECS enableMandatoryBackground and the branding
            // policy's requireBackgroundEffect (TASK-0934).
            "mandatoryBlur": crate::video_effects::mandatory_blur(),
            // Teams' Style my room ("Decorate", TASK-0778): its gate in one
            // place (ECS and the Teams Premium licence, as Teams).
            "styleMyRoom": crate::video_effects::style_my_room_offered(),
        });
        QString::from(v.to_string().as_str())
    }

    pub fn video_filters(self: Pin<&mut Self>) -> QString {
        static CACHE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        static LOADING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static FAILED: AppLoadBackoff = AppLoadBackoff::new();
        // The filters are an app (Custom Filters): none, and its page never
        // loads (nor gets camera frames), while the organization's policy
        // blocks it, saved filter choices included.
        if !teams_cli::policy::current().app_allowed(crate::video_effects::FILTERS_APP, false) {
            return QString::from("{}");
        }
        if let Some(json) = CACHE.lock().unwrap().clone() {
            return QString::from(json.as_str());
        }
        if !FAILED.may_retry() {
            return QString::from("{}");
        }
        if !LOADING.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let qt = self.qt_thread();
            runtime().spawn(async move {
                let result = async {
                    let client = TeamsClient::new().await?;
                    teams_cli::api::app_details::definition(&client, crate::video_effects::FILTERS_APP).await
                }
                .await;
                match result {
                    Ok(def) => {
                        let (url, list) = crate::video_effects::parse_filters(&def);
                        let filters: Vec<serde_json::Value> = list
                            .iter()
                            .map(|f| serde_json::json!({ "id": f.id, "name": f.name, "category": f.category, "thumb": f.thumb }))
                            .collect();
                        *CACHE.lock().unwrap() = Some(serde_json::json!({ "url": url, "filters": filters }).to_string());
                    }
                    Err(e) => {
                        FAILED.note_failure();
                        tracing::warn!("filters app: {}", short_error(&e));
                        // Ask again once the wait is over (the page asks on "ready").
                        let later = qt.clone();
                        runtime().spawn(async move {
                            tokio::time::sleep(AppLoadBackoff::WAIT).await;
                            let _ = later.queue(|this| this.video_filters_ready());
                        });
                    }
                }
                LOADING.store(false, std::sync::atomic::Ordering::SeqCst);
                let _ = qt.queue(|this| this.video_filters_ready());
            });
        }
        QString::from("{}")
    }

    pub fn set_video_filter_active(self: Pin<&mut Self>, on: bool) {
        ost_vfx::filter::set_active(on);
    }

    pub fn avatars_app(self: Pin<&mut Self>) -> QString {
        static CACHE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        static LOADING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static FAILED: AppLoadBackoff = AppLoadBackoff::new();
        // Avatars aren't on any plan of Teams for personal use; nor are
        // they there while the organization's policy blocks the app.
        if teams_cli::calling::consumer::is_personal()
            || !teams_cli::policy::current().app_allowed(crate::avatars::AVATARS_APP, false)
        {
            return QString::from("{}");
        }
        if let Some(json) = CACHE.lock().unwrap().clone() {
            return QString::from(json.as_str());
        }
        // (a failure is answered by "ready" too, and the page asks again:
        // not straight away, or a personal account's refused token loops)
        if !FAILED.may_retry() {
            return QString::from("{}");
        }
        if !LOADING.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let qt = self.qt_thread();
            runtime().spawn(async move {
                let result = async {
                    let client = TeamsClient::new().await?;
                    teams_cli::api::app_details::definition(&client, crate::avatars::AVATARS_APP)
                        .await
                }
                .await;
                match result {
                    Ok(def) => {
                        *CACHE.lock().unwrap() = Some(crate::avatars::app_info(&def).to_string())
                    }
                    Err(e) => {
                        FAILED.note_failure();
                        tracing::warn!("Avatars app: {}", short_error(&e));
                        // Ask again once the wait is over (the page asks on "ready").
                        let later = qt.clone();
                        runtime().spawn(async move {
                            tokio::time::sleep(AppLoadBackoff::WAIT).await;
                            let _ = later.queue(|this| this.avatars_app_ready());
                        });
                    }
                }
                LOADING.store(false, std::sync::atomic::Ordering::SeqCst);
                let _ = qt.queue(|this| this.avatars_app_ready());
            });
        }
        QString::from("{}")
    }

    pub fn avatar_socket(self: Pin<&mut Self>) -> QString {
        QString::from(crate::avatars::socket().as_str())
    }

    pub fn set_avatar_camera(self: Pin<&mut Self>, on: bool) {
        if ost_vfx::avatar::active() == on {
            return;
        }
        ost_vfx::avatar::set_active(on);
        tracing::info!(on, "avatar camera");
        if !*self.call_camera_on() {
            return;
        }
        // The camera is on: the avatar (or your camera) takes its place,
        // the line unchanged, as choosing another camera does.
        let device = camera_device();
        runtime().spawn(async move {
            let mut guard = call_slot().lock().await;
            let Some(mut call) = MediaCall::of(&mut guard) else {
                return;
            };
            let switched = either!(&mut call, c => c.set_camera(false, None))
                .and_then(|()| video_allowed_now())
                .and_then(|()| either!(&mut call, c => c.set_camera(true, device.clone())));
            if let Err(e) = switched {
                tracing::info!("switching to the avatar: {}", short_error(&e));
            }
        });
    }

    pub fn avatar_camera(&self) -> bool {
        ost_vfx::avatar::active()
    }

    pub fn set_avatar_muted(self: Pin<&mut Self>, on: bool) {
        ost_vfx::avatar::set_muted(on);
    }

    pub fn avatar_drawing(&self) -> bool {
        ost_vfx::avatar::drawing()
    }

    pub fn video_filter_socket(self: Pin<&mut Self>, origin: &QString) -> QString {
        QString::from(crate::video_effects::filter_socket_for(&origin.to_string()).as_str())
    }

    pub fn video_uploads(self: Pin<&mut Self>) -> QString {
        let list: Vec<serde_json::Value> = crate::video_effects::uploads()
            .iter()
            .map(|u| serde_json::json!({ "id": u.id, "thumb": format!("file://{}", u.thumb.display()), "mood": u.mood }))
            .collect();
        QString::from(serde_json::Value::Array(list).to_string().as_str())
    }

    pub fn video_background_state(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(crate::video_effects::background_state(&id.to_string()))
    }

    pub fn add_video_background(self: Pin<&mut Self>, url: &QString, tag: &QString) {
        let path = crate::link_gate::file_url_to_path(&url.to_string());
        let tag = tag.to_string();
        let qt = self.qt_thread();
        // Off the GUI thread (review H-4): Qt decodes, scales and encodes
        // the picture (QImage is fine on a worker).
        runtime().spawn_blocking(move || {
            let out = match crate::video_effects::add_upload(&path) {
                Ok(id) => serde_json::json!({ "id": id }),
                Err(e) => {
                    tracing::warn!("adding a background: {e:?}");
                    serde_json::json!({ "error": e.message() })
                }
            };
            let _ = qt.queue(move |_| {
                with_core(|b| {
                    // identity_mask: a video background's upload, names nobody
                    b.events_reply(
                        QString::from(tag.as_str()),
                        QString::from(out.to_string().as_str()),
                    )
                });
            });
        });
    }

    pub fn remove_video_background(self: Pin<&mut Self>, id: &QString) -> bool {
        crate::video_effects::remove_upload(&id.to_string())
    }

    pub fn style_my_room_info(&self) -> QString {
        QString::from(crate::style_my_room::info().to_string().as_str())
    }

    pub fn style_my_room_generate(self: Pin<&mut Self>, theme: &QString) -> QString {
        let theme = theme.to_string();
        let tag = crate::style_my_room::new_tag();
        let reply = QString::from(tag.as_str());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let got = crate::style_my_room::generate(&theme).await;
            // Settled on the Qt thread, as cancel runs: a view that closes
            // before this runs has cancelled, and its pictures are
            // forgotten here. If the queue is gone (the app is closing),
            // nothing is shown and the frames go with the process.
            let _ = qt.queue(move |_| {
                let out = match crate::style_my_room::settle(&tag, got) {
                    Some(Ok(keys)) => serde_json::json!({ "frames": keys }),
                    Some(Err(e)) => serde_json::json!({ "error": e.code() }),
                    None => serde_json::json!({ "cancelled": true }),
                };
                with_core(|b| {
                    // identity_mask: generated background pictures' frame keys, name nobody
                    b.events_reply(
                        QString::from(tag.as_str()),
                        QString::from(out.to_string().as_str()),
                    )
                });
            });
        });
        reply
    }

    pub fn style_my_room_cancel(self: Pin<&mut Self>, tag: &QString) {
        crate::style_my_room::cancel(&tag.to_string());
    }

    pub fn style_my_room_clear(self: Pin<&mut Self>, frames: &QString) {
        let keys: Vec<String> = serde_json::from_str(&frames.to_string()).unwrap_or_default();
        crate::style_my_room::clear(&keys);
    }

    pub fn style_my_room_save(self: Pin<&mut Self>, frame: &QString, mood: &QString) -> QString {
        let (frame, mood) = (frame.to_string(), mood.to_string());
        let tag = crate::style_my_room::new_save_tag();
        let reply = QString::from(tag.as_str());
        let qt = self.qt_thread();
        // Off the GUI thread: Qt encodes the picture and it's written to disk.
        runtime().spawn_blocking(move || {
            let out = match crate::style_my_room::save(&frame, &mood) {
                Ok(id) => serde_json::json!({ "id": id }),
                Err(e) => serde_json::json!({
                    "error": e.code(),
                    "folder": crate::video_effects::uploads_dir().display().to_string(),
                }),
            };
            let _ = qt.queue(move |_| {
                with_core(|b| {
                    // identity_mask: a saved background's id, names nobody
                    b.events_reply(
                        QString::from(tag.as_str()),
                        QString::from(out.to_string().as_str()),
                    )
                });
            });
        });
        reply
    }

    pub fn fetch_music(self: Pin<&mut Self>, url: &QString) {
        let url = url.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let name = url.rsplit('/').next().unwrap_or_default().to_string();
                // A file name, never `.` or `..` (a path step).
                anyhow::ensure!(
                    name.chars().any(|c| c != '.')
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-'),
                    "Bad track name"
                );
                let base = std::env::var_os("XDG_CACHE_HOME")
                    .map(std::path::PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache"))
                    })
                    .context("No cache directory")?;
                let path = base.join("ost").join("music").join(&name);
                if !path.exists() {
                    let bytes = api::video_clips::fetch_music(&url).await?;
                    std::fs::create_dir_all(path.parent().unwrap())?;
                    std::fs::write(&path, bytes)?;
                }
                anyhow::Ok(format!("file://{}", path.display()))
            }
            .await;
            let path = result.unwrap_or_else(|e| {
                tracing::warn!("music: {}", short_error(&e));
                String::new()
            });
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .music_ready(QString::from(url.as_str()), QString::from(path.as_str()))
            });
        });
    }

    pub fn video_slot_count(&self) -> i32 {
        i32::try_from(teams_cli::calling::meeting_media::SLOT_COUNT).unwrap_or(i32::MAX)
    }

    pub fn camera_count_quietly(&self) -> i32 {
        teams_cli::calling::camera::camera_count_quietly()
            .map_or(-1, |n| i32::try_from(n).unwrap_or(i32::MAX))
    }

    pub fn video_devices(self: Pin<&mut Self>) -> QString {
        // (The list is being shown: a node only opening it tells about
        // may be asked, once.)
        let devices = teams_cli::calling::camera::cameras_shown();
        // A V4L2 path saved before PipeWire offered that camera is it.
        let chosen = camera_device();
        let listed = chosen
            .as_deref()
            .and_then(|c| teams_cli::calling::camera::find(&devices, c));
        let current = listed
            .or_else(|| devices.first())
            .map(|c| c.id.clone())
            .unwrap_or_default();
        // The camera that opens (the preview, its controls): the chosen
        // one while it is there, none while it is missing (never another
        // in its place), the first when none is chosen.
        let opens = match chosen {
            Some(_) => listed.map(|c| c.id.clone()).unwrap_or_default(),
            None => current.clone(),
        };
        let list: Vec<serde_json::Value> = devices
            .iter()
            .map(|c| serde_json::json!({ "path": c.id, "name": c.name }))
            .collect();
        // (Blocked by the desktop's privacy settings, said as such rather
        // than as no camera.)
        let blocked = crate::backend::camera_blocked_text();
        QString::from(
            serde_json::json!({ "devices": list, "current": current, "opens": opens, "blocked": blocked })
                .to_string()
                .as_str(),
        )
    }

    pub fn camera_blocked_text(&self) -> QString {
        QString::from(crate::backend::camera_blocked_text().as_str())
    }

    pub fn camera_blocked_detail(&self) -> QString {
        QString::from(crate::backend::camera_blocked_detail().as_str())
    }

    pub fn set_camera_device(mut self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        settings::set_setting(
            &QString::from("cameraDevice"),
            &QString::from(path.as_str()),
        );
        // Another camera: the busy one's failures were its own.
        note_camera_start(call_generation(), false);
        self.as_mut().set_call_camera_busy(false);
        if !*self.call_camera_on() {
            return;
        }
        // The camera is on: capture from the new one, the line unchanged.
        runtime().spawn(async move {
            let mut guard = call_slot().lock().await;
            let Some(mut call) = MediaCall::of(&mut guard) else {
                return;
            };
            let switched = either!(&mut call, c => c.set_camera(false, None))
                .and_then(|()| video_allowed_now())
                .and_then(|()| either!(&mut call, c => c.set_camera(true, Some(path.clone()))));
            if let Err(e) = switched {
                tracing::info!("switching camera: {}", short_error(&e));
            } else {
                tracing::info!(path, "camera switched");
            }
        });
    }

    pub fn camera_preview_running(&self) -> bool {
        CAMERA_PREVIEW
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|p| p.running())
    }

    pub fn set_camera_preview(self: Pin<&mut Self>, on: bool) -> bool {
        let mut p = CAMERA_PREVIEW
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // (Dropping it closes the camera before this goes on.)
        if p.take().is_some() {
            tracing::info!("camera preview stopped");
        }
        if !on {
            return true;
        }
        match teams_cli::calling::webrtc_video::CameraPreview::start(camera_device()) {
            Ok(preview) => {
                *p = Some(preview);
                true
            }
            Err(e) => {
                tracing::info!("camera preview: {}", short_error(&e));
                false
            }
        }
    }

    pub fn set_ringer(self: Pin<&mut Self>, on: bool) {
        // Main.qml's ringer plays Teams' ringtone (Settings ▸ Calls ▸ Choose
        // a ringtone for you) while this is on.
        if self.rust().ringer_on != on {
            tracing::info!(on, "ringing");
            self.set_ringer_on(on);
        }
    }

    pub fn set_noise_suppression(self: Pin<&mut Self>, on: bool) {
        settings::set_setting(
            &QString::from("noiseSuppression"),
            &QString::from(if on { "on" } else { "off" }),
        );
        teams_cli::calling::apm::set_noise_level(if on {
            teams_cli::calling::apm::NoiseLevel::High
        } else {
            teams_cli::calling::apm::NoiseLevel::Off
        });
        with_core(|b| b.apply_voice_isolation());
    }

    pub fn spatial_audio_capable(&self) -> bool {
        spatial_capable()
    }

    pub fn set_spatial_state(self: Pin<&mut Self>, valid: bool, positions: &QString) {
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&positions.to_string()).unwrap_or_default();
        let roster = &self.rust().roster;
        let placed = calling_logic::spatial_placements(&list, |id| {
            u32::try_from(roster.iter().find(|r| r.id == id)?.audio_source?).ok()
        });
        let capable = spatial_capable();
        teams_cli::calling::spatial::set_capable(capable);
        let valid = valid && capable;
        let was = teams_cli::calling::spatial::active();
        teams_cli::calling::spatial::set_valid(valid);
        teams_cli::calling::spatial::set_positions(&placed);
        let now = teams_cli::calling::spatial::active();
        if was != now || placed.len() != list.len() {
            tracing::info!(
                on = now,
                valid,
                placed = placed.len(),
                tiles = list.len(),
                "spatial audio"
            );
        }
        tracing::debug!(?placed, "spatial audio positions");
    }

    pub fn camera_auto_controls(&self, path: &QString) -> QString {
        match teams_cli::calling::camera_controls::auto_state(&path.to_string()) {
            Ok(Some(true)) => QString::from("true"),
            Ok(Some(false)) => QString::from("false"),
            _ => QString::default(),
        }
    }

    pub fn set_camera_auto_controls(self: Pin<&mut Self>, path: &QString, on: bool) -> bool {
        settings::set_setting(
            &QString::from("autoCameraControls"),
            &QString::from(if on { "true" } else { "false" }),
        );
        teams_cli::calling::camera_controls::set_preferred_auto(Some(on));
        match teams_cli::calling::camera_controls::set_auto(&path.to_string(), on) {
            Ok(_) => true,
            Err(e) => {
                tracing::info!("camera automatic controls: {}", short_error(&e));
                false
            }
        }
    }

    pub fn camera_controls_json(&self, path: &QString) -> QString {
        match teams_cli::calling::camera_controls::controls(&path.to_string()) {
            Ok(list) => QString::from(serde_json::to_string(&list).unwrap_or_default().as_str()),
            Err(e) => {
                tracing::info!("camera controls: {}", short_error(&e));
                QString::from("[]")
            }
        }
    }

    pub fn set_camera_control(&self, path: &QString, id: i64, value: i64) -> bool {
        let Ok(id) = u32::try_from(id) else {
            return false;
        };
        match teams_cli::calling::camera_controls::set(&path.to_string(), id, value) {
            Ok(()) => true,
            Err(e) => {
                tracing::info!("camera control: {}", short_error(&e));
                false
            }
        }
    }

    pub fn reset_camera_controls(&self, path: &QString) {
        if let Err(e) = teams_cli::calling::camera_controls::reset(&path.to_string()) {
            tracing::info!("camera controls reset: {}", short_error(&e));
        }
    }

    pub fn set_music_mode(self: Pin<&mut Self>, on: bool, echo_cancellation: bool) {
        let v = |b: bool| QString::from(if b { "on" } else { "off" });
        settings::set_setting(&QString::from("musicMode"), &v(on));
        settings::set_setting(&QString::from("musicModeEcho"), &v(echo_cancellation));
        tracing::info!(on, echo_cancellation, "music mode");
        teams_cli::calling::apm::set_music_mode(on, echo_cancellation);
    }

    pub fn audio_devices(self: Pin<&mut Self>) -> QString {
        let (inputs, outputs) = teams_cli::calling::audio::list_devices();
        let (default_input, default_output) = teams_cli::calling::audio::default_devices();
        // Teams' audio devices (the Calls app's menu): cards whose
        // microphone and speaker are both listed.
        let groups: Vec<_> = teams_cli::calling::pw_defaults::device_groups()
            .into_iter()
            .filter(|g| inputs.contains(&g.mic) && outputs.contains(&g.speaker))
            .collect();
        // The microphones with their unique ids (names can repeat): the
        // clip recorder's Mic menu.
        let input_ids: Vec<_> = teams_cli::calling::audio::list_input_endpoints()
            .into_iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect();
        // A microphone named in OST_MIC_DEVICE (a PipeWire source the
        // capture opens itself) counts as one even when the device list
        // doesn't show it.
        let mic_named = std::env::var_os("OST_MIC_DEVICE").is_some_and(|v| !v.is_empty());
        QString::from(
            json!({ "inputs": inputs, "outputs": outputs, "defaultInput": default_input, "defaultOutput": default_output, "groups": groups, "inputDevices": input_ids, "micNamed": mic_named })
                .to_string()
                .as_str(),
        )
    }

    pub fn network_online(&self) -> bool {
        teams_cli::calling::device_health::network_online()
    }

    pub fn speaker_volume(self: Pin<&mut Self>) -> i32 {
        teams_cli::calling::audio::speaker_volume() as i32
    }

    pub fn set_speaker_volume(self: Pin<&mut Self>, volume: i32) {
        teams_cli::calling::audio::set_speaker_volume(volume.clamp(0, 100) as u32);
    }

    pub fn mic_level(self: Pin<&mut Self>) -> i32 {
        teams_cli::calling::audio::mic_level() as i32
    }

    pub(super) fn set_audio_test_state(mut self: Pin<&mut Self>, key: &str, value: &str) {
        let mut v: serde_json::Value =
            serde_json::from_str(&self.rust().audio_test_json.to_string()).unwrap_or(json!({}));
        if !v.is_object() {
            v = json!({});
        }
        v[key] = json!(value);
        self.as_mut()
            .set_audio_test_json(QString::from(v.to_string().as_str()));
    }

    pub fn audio_test_tone(mut self: Pin<&mut Self>, on: bool) {
        use teams_cli::calling::audio_test;
        let (generation, sound) = {
            let mut t = audio_test().lock().unwrap_or_else(|e| e.into_inner());
            t.tone = None;
            t.generation += 1;
            (t.generation, t.sound.clone())
        };
        if !on {
            self.set_audio_test_state("tone", "");
            return;
        }
        if let Some(sound) = sound {
            let running = audio_test::play_loop(sound);
            let ok = running.is_some();
            audio_test().lock().unwrap_or_else(|e| e.into_inner()).tone = running;
            self.set_audio_test_state("tone", if ok { "playing" } else { "error" });
            return;
        }
        self.as_mut().set_audio_test_state("tone", "loading");
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let fetched = async {
                let bytes = reqwest::get(audio_test::TONE_URL)
                    .await?
                    .error_for_status()?
                    .bytes()
                    .await?;
                audio_test::parse_wav(&bytes)
                    .ok_or_else(|| anyhow::anyhow!("the test sound isn't 16-bit 48 kHz PCM"))
            }
            .await;
            let state = match fetched {
                Ok(pcm) => {
                    let sound = std::sync::Arc::new(pcm);
                    let mut t = audio_test().lock().unwrap_or_else(|e| e.into_inner());
                    t.sound = Some(sound.clone());
                    if t.generation != generation {
                        return;
                    }
                    t.tone = audio_test::play_loop(sound);
                    if t.tone.is_some() { "playing" } else { "error" }
                }
                Err(e) => {
                    tracing::warn!("test sound: {}", short_error(&e));
                    "error"
                }
            };
            let _ = qt.queue(move |this| this.set_audio_test_state("tone", state));
        });
    }

    pub fn audio_test_monitor(mut self: Pin<&mut Self>, on: bool) {
        use teams_cli::calling::audio_test;
        let generation = {
            let mut t = audio_test().lock().unwrap_or_else(|e| e.into_inner());
            t.monitor = None;
            t.monitor_generation += 1;
            t.monitor_generation
        };
        if !on {
            self.set_audio_test_state("monitor", "");
            return;
        }
        self.as_mut().set_audio_test_state("monitor", "starting");
        let qt = self.qt_thread();
        // Opening the devices takes a moment: off the UI thread.
        std::thread::spawn(move || {
            let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let running = audio_test::monitor(ready);
            let ok = running.is_some();
            {
                let mut t = audio_test().lock().unwrap_or_else(|e| e.into_inner());
                // Stopped (or restarted) meanwhile: this one closes again.
                if t.monitor_generation != generation {
                    return;
                }
                t.monitor = running;
            }
            let _ = qt.queue(move |this| {
                this.set_audio_test_state("monitor", if ok { "ready" } else { "error" })
            });
        });
    }

    pub fn start_global_shortcuts(self: Pin<&mut Self>) {
        static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        // A test build binds them only when asked (OST_GLOBAL_SHORTCUTS=1),
        // so harness runs don't make the desktop ask about them.
        if cfg!(feature = "test-harness")
            && std::env::var_os("OST_GLOBAL_SHORTCUTS").is_none_or(|v| v != "1")
        {
            return;
        }
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let bound_qt = qt.clone();
            let lost_qt = qt.clone();
            let lost_qt_end = qt.clone();
            let result = teams_cli::calling::global_shortcuts::serve(
                move |ids| {
                    tracing::info!(?ids, "global call keys bound");
                    let text = serde_json::to_string(&ids).unwrap_or_default();
                    let _ = bound_qt.queue(move |mut this| {
                        this.as_mut()
                            .set_global_shortcuts_bound(QString::from(text.as_str()));
                    });
                },
                move |id| {
                    tracing::info!(%id, "global call key");
                    let _ = qt.queue(move |mut this| {
                        this.as_mut().global_shortcut(QString::from(id.as_str()));
                    });
                },
                // The portal went away: none bound until it's back.
                move || {
                    let _ = lost_qt.queue(move |mut this| {
                        this.as_mut()
                            .set_global_shortcuts_bound(QString::from("[]"));
                    });
                },
            )
            .await;
            if let Err(e) = result {
                // No portal (or none came back), or the binding refused:
                // the keys stay application shortcuts.
                tracing::info!("global call keys: {e:#}");
                let _ = lost_qt_end.queue(move |mut this| {
                    this.as_mut()
                        .set_global_shortcuts_bound(QString::from("[]"));
                });
            }
        });
    }

    pub fn audio_test_meter(self: Pin<&mut Self>, on: bool) {
        let generation = {
            let mut t = audio_test().lock().unwrap_or_else(|e| e.into_inner());
            t.meter = None;
            t.meter_generation += 1;
            t.meter_generation
        };
        if !on {
            return;
        }
        std::thread::spawn(move || {
            let running = teams_cli::calling::audio_test::meter();
            let mut t = audio_test().lock().unwrap_or_else(|e| e.into_inner());
            // Closed (or reopened) meanwhile: this one lets go again.
            if t.meter_generation == generation {
                t.meter = running;
            }
        });
    }

    pub fn load_recognition(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let bio = api::biometric::Biometric::new(&client).await?;
                let status = bio.status().await?;
                let passive = api::biometric::passive(&client).await.unwrap_or_default();
                anyhow::Ok(json!({
                    "loaded": true,
                    "voice": status.voice, "voiceRecording": status.voice_recording,
                    "face": status.face, "faceCapture": status.face_capture,
                    "passiveVoice": passive.voice,
                }))
            }
            .await;
            let v = result.unwrap_or_else(|e| {
                tracing::warn!("recognition status: {}", short_error(&e));
                json!({ "loaded": true, "error": short_error(&e) })
            });
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .set_recognition_json(QString::from(v.to_string().as_str()))
            });
        });
    }

    pub fn recognition_passive_voice(self: Pin<&mut Self>, on: bool) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let bio = api::biometric::Biometric::new(&client).await?;
                bio.set_passive_voice(&client, on).await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("passive voice enrollment: {}", short_error(e));
            }
            let _ = qt.queue(move |mut this| this.as_mut().load_recognition());
        });
    }

    pub fn recognition_remove_face(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::biometric::Biometric::new(&client)
                    .await?
                    .remove_face()
                    .await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("removing the face profile: {}", short_error(e));
            }
            let _ = qt.queue(move |mut this| this.as_mut().load_recognition());
        });
    }

    pub fn recognition_remove_voice(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::biometric::Biometric::new(&client)
                    .await?
                    .remove_voice()
                    .await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("removing the voice profile: {}", short_error(e));
            }
            let _ = qt.queue(move |mut this| this.as_mut().load_recognition());
        });
    }

    pub fn recognition_export(self: Pin<&mut Self>, kind: &QString) {
        let kind = kind.to_string();
        if kind != "voice" && kind != "face" {
            return;
        }
        let Some(dir) = download_dir() else { return };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let zip = api::biometric::Biometric::new(&client)
                    .await?
                    .export(&kind)
                    .await?;
                let path = dir.join(format!("{kind}_profile.zip"));
                // Your voice or face profile: readable by you alone (0600,
                // written whole; never through a link left at its name).
                teams_cli::private_fs::write_private(&path, &zip)?;
                api::downloads::record(&path);
                anyhow::Ok(path)
            }
            .await;
            let text = match result {
                Ok(p) => tr("Downloaded %1").replace(
                    "%1",
                    p.file_name().and_then(|n| n.to_str()).unwrap_or_default(),
                ),
                Err(e) => {
                    tracing::warn!("biometric export: {}", short_error(&e));
                    tr("Something went wrong. Please try again.")
                }
            };
            let _ = qt.queue(move |_| core_status(QString::from(text.as_str())));
        });
    }

    pub fn face_capture_submit(self: Pin<&mut Self>, path: &QString, pose: &QString) {
        // The camera's own photos only (the test harness hands its own).
        let path = if cfg!(feature = "test-harness") {
            crate::link_gate::file_url_to_path_string(&path.to_string())
        } else {
            match file_inside(&path.to_string(), capture_dir()) {
                Some(p) => p.display().to_string(),
                None => {
                    tracing::warn!("face capture: not one of the camera's photos");
                    return;
                }
            }
        };
        let pose = match pose.to_string().as_str() {
            "Left" => api::biometric::HeadPose::Left,
            "Right" => api::biometric::HeadPose::Right,
            _ => api::biometric::HeadPose::Center,
        };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let jpeg = std::fs::read(&path)?;
                // The camera's photos are ours to delete once read.
                if file_inside(&path, capture_dir()).is_some() {
                    let _ = std::fs::remove_file(&path);
                }
                let client = TeamsClient::new().await?;
                let bio = api::biometric::Biometric::new(&client).await?;
                let token = bio.cognition_token("face").await?;
                let oid = client.object_id().unwrap_or_default();
                if pose == api::biometric::HeadPose::Center {
                    face_session().lock().unwrap().clear();
                }
                // Left and Right are signed against the centre photo's
                // signature version.
                let version = face_session()
                    .lock()
                    .unwrap()
                    .first()
                    .and_then(|(_, s)| s["Version"].as_str().map(str::to_string));
                let outcome = api::biometric::face_signature(
                    client.http(),
                    &token,
                    &jpeg,
                    pose,
                    &oid,
                    version.as_deref(),
                )
                .await?;
                let code = match outcome {
                    api::biometric::FaceOutcome::Signed(sig) => {
                        face_session().lock().unwrap().push((jpeg, sig));
                        "Success".to_string()
                    }
                    api::biometric::FaceOutcome::Refused(reason) => reason,
                };
                tracing::info!(?pose, code, "face photo");
                // Teams (ECS enableCenterOnlyFaceEnrollment) needs only the
                // centre photo: a refused side photo moves on, and the
                // profile is stored after the right one with what was
                // accepted.
                if pose == api::biometric::HeadPose::Center {
                    return Ok::<_, anyhow::Error>(code);
                }
                if pose == api::biometric::HeadPose::Right {
                    let photos = face_session().lock().unwrap().clone();
                    if photos.is_empty() {
                        return Ok("UnspecifiedFailure".to_string());
                    }
                    bio.store_face(&photos).await?;
                    face_session().lock().unwrap().clear();
                }
                Ok("Success".to_string())
            }
            .await;
            let code = result.unwrap_or_else(|e| {
                tracing::warn!("face capture: {}", short_error(&e));
                "UnspecifiedFailure".to_string()
            });
            let right = pose == api::biometric::HeadPose::Right;
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .face_capture_result(QString::from(code.as_str()));
                if right {
                    this.as_mut().load_recognition();
                }
            });
        });
    }

    pub fn face_capture_cancel(self: Pin<&mut Self>) {
        face_session().lock().unwrap().clear();
    }

    pub fn voice_capture_start(self: Pin<&mut Self>, mic: &QString) -> bool {
        let mic = mic.to_string();
        let mut slot = voice_capture().lock().unwrap();
        if slot.is_some() {
            return true;
        }
        let previous = teams_cli::calling::audio::preferred_devices();
        if !mic.is_empty() && Some(&mic) != previous.0.as_ref() {
            teams_cli::calling::audio::set_preferred_devices(Some(mic), previous.1.clone());
        }
        let Some((capture, frames)) = teams_cli::calling::audio::AudioCapture::start_at(16000)
        else {
            teams_cli::calling::audio::set_preferred_devices(previous.0, previous.1);
            return false;
        };
        let samples = std::sync::Arc::new(std::sync::Mutex::new(Vec::<i16>::new()));
        let sink = samples.clone();
        std::thread::spawn(move || {
            while let Ok(f) = frames.recv() {
                if let Ok(mut s) = sink.lock() {
                    s.extend_from_slice(&f);
                }
            }
        });
        *slot = Some(VoiceCapture {
            _capture: capture,
            samples,
            previous,
        });
        true
    }

    pub fn voice_capture_end(self: Pin<&mut Self>) {
        let Some(cap) = voice_capture().lock().unwrap().take() else {
            return;
        };
        let VoiceCapture {
            _capture,
            samples,
            previous,
        } = cap;
        drop(_capture);
        teams_cli::calling::audio::set_preferred_devices(previous.0, previous.1);
        let pcm = samples.lock().map(|s| s.clone()).unwrap_or_default();
        self.enroll_voice(api::biometric::wav_16k(&pcm));
    }

    pub fn voice_capture_cancel(self: Pin<&mut Self>) {
        if let Some(VoiceCapture {
            _capture, previous, ..
        }) = voice_capture().lock().unwrap().take()
        {
            drop(_capture);
            teams_cli::calling::audio::set_preferred_devices(previous.0, previous.1);
        }
    }

    pub fn voice_capture_file(self: Pin<&mut Self>, path: &QString) {
        match std::fs::read(crate::link_gate::file_url_to_path(&path.to_string())) {
            Ok(wav) => self.enroll_voice(wav),
            Err(e) => tracing::warn!("voice capture file: {e}"),
        }
    }

    /// Sign a recording and store it as the voice profile (Teams' CTS path;
    /// NotEnoughWords above 25% errors is HighErrorRate, ECS'
    /// enrollmentErrorThresholdInPercentage).
    pub(super) fn enroll_voice(self: Pin<&mut Self>, wav: Vec<u8>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let locale = "en-us";
            let result = async {
                if wav.len() <= 44 {
                    return Ok::<_, anyhow::Error>("NoWords".to_string());
                }
                let client = TeamsClient::new().await?;
                let bio = api::biometric::Biometric::new(&client).await?;
                let token = bio.cognition_token("voice").await?;
                let threshold = api::ecs::setting(
                    "biometricEnrollment",
                    "enrollmentErrorThresholdInPercentage",
                )
                .and_then(|v| v.as_f64())
                .unwrap_or(25.0);
                match api::biometric::voice_signature(
                    &token,
                    locale,
                    &wav,
                    api::biometric::VOICE_TEXT,
                    threshold,
                )
                .await
                {
                    Ok(api::biometric::VoiceOutcome::Signed(sig)) => {
                        match bio.store_voice(locale, &wav, &sig).await {
                            Ok(()) => Ok("COMPLETE".to_string()),
                            Err(e) => Ok(short_error(&e)),
                        }
                    }
                    Ok(api::biometric::VoiceOutcome::Refused(code)) => Ok(code),
                    Err(e) => {
                        tracing::warn!("voice signature: {}", short_error(&e));
                        Ok("CTSConnectionError".to_string())
                    }
                }
            }
            .await;
            let code = result.unwrap_or_else(|e| {
                tracing::warn!("voice capture: {}", short_error(&e));
                "CTSConnectionError".to_string()
            });
            tracing::info!(code, "voice capture");
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .voice_capture_result(QString::from(code.as_str()));
                this.as_mut().load_recognition();
            });
        });
    }

    pub fn accept_call(self: Pin<&mut Self>, with_video: bool) {
        if calling::call_state().to_string() != "ringing" {
            return;
        }
        self.answer_rung(with_video);
    }

    /// Answer the call in the slot's `ringing` (rung here, or a waiting
    /// call accepted over a call).
    pub(super) fn answer_rung(mut self: Pin<&mut Self>, with_video: bool) {
        // (Not with video when your meeting policy turned video off: Teams'
        // isVideoAllowedByPolicy, TASK-0642.)
        let with_video = with_video && !video_policy_off();
        // Nor an earlier call's meeting capability or compliance recorders.
        reset_meeting_policy_state();
        // A new call (a transfer's replacement too, in the same window)
        // starts peer to peer: its camera is the "remote" frame.
        calling::set_call_remote_frame(QString::default());
        // Nor does it carry an earlier meeting's sharing rules.
        calling::set_call_share_meeting(QString::default());
        calling::set_call_sharing_server_muted(false);
        // A group chat's call (Teams' Audio call rings everyone in the
        // chat): join its conversation as a group call, as Teams' call
        // window shows it (the chat's roster, meeting controls), instead
        // of answering it as a 1:1 call. Joining stops the ringing here.
        // (Teams Rooms answers every invitation as itself: the attach and
        // media answer, its conversation request saying it's a room.)
        let room = teams_cli::calling::room_mode::is_active();
        // Teams Rooms shows the meeting's title once it's in the call (the
        // ringing console shows who invites the room).
        if room && !self.rust().room_call_title.is_empty() {
            let title = QString::from(self.rust().room_call_title.as_str());
            calling::set_call_peer(title);
        }
        // An answered call starts without the last call's captions or
        // recorder state (a room is invited into one meeting after another:
        // the last one's running captions aren't this one's).
        self.as_mut().reset_captions();
        self.as_mut().show_processing(Default::default());
        self.as_mut().reset_recording_consent();
        // The ringing call's group chat, mirrored from the call slot (the
        // Qt thread doesn't wait on its lock).
        let group = self.rust().call_ids.ringing_group.clone().filter(|_| !room);
        if let Some(thread) = group {
            let rung_thread = thread.clone();
            runtime().spawn(async move {
                let mut slot = call_slot().lock().await;
                if slot.ringing.as_ref().and_then(|c| c.group_thread())
                    == Some(rung_thread.as_str())
                    && let Some(rung) = slot.ringing.take()
                {
                    // The invitation we didn't answer ends once we've
                    // joined: that end isn't ours.
                    if let Some(id) = rung.call_id() {
                        slot.left_calls.push(id);
                    }
                    // (and its tagged ones, if it was probed for video)
                    slot.left_tags.extend(rung.callback_tag());
                    slot.group_invite_at = Some(std::time::Instant::now());
                }
            });
            let name = chat::chat_name(&thread).unwrap_or_else(|| calling::call_peer().to_string());
            tracing::info!(%thread, "answering a group call: joining its conversation");
            calling::set_call_state(QString::default());
            self.as_mut().start_group_call(
                thread,
                QString::from(name.as_str()),
                Some(teams_cli::calling::signaling::GroupCallKind::Join),
            );
            return;
        }
        calling::set_call_state(QString::from("connecting"));
        let qt = self.qt_thread();
        // Leave while the answer is on its way (it waits for the push
        // channel while that reconnects, TASK-0803) withdraws it, as Leave
        // withdraws a call being placed.
        let (leave, mut left) = tokio::sync::oneshot::channel();
        let answering_id = set_cancel_placing(leave);
        // The call accepted: only it is answered (while its probe finishes,
        // it may hang up and another ring in its place).
        let accepted = self.rust().call_ids.ringing.clone();
        // Its mute, reachable from now (a headset's mute while it connects):
        // the answer's media takes this flag, and the window shows it from
        // here (a call that ended muted left it so: TASK-1131).
        // (A transfer's replacement: muted from the start if the call it
        // replaces was, so the window never shows it unmuted.)
        let start_muted = REPLACEMENT_START_MUTED.load(Ordering::SeqCst);
        let mute = begin_mute(start_muted);
        calling::set_call_muted(start_muted);
        runtime().spawn(async move {
            // A probe of the ringing call's invitation finishes first (the
            // answer reuses it).
            drop(ringing_probe().lock().await);
            let mut slot = call_slot().lock().await;
            if let Some(other) = slot.ringing.as_ref()
                && accepted.as_ref() != Some(&call_waiting::waiting_key(other))
            {
                clear_cancel_placing(answering_id);
                tracing::info!("the call accepted isn't the one ringing now; not answered");
                return;
            }
            let Some(call) = slot.ringing.take() else {
                clear_cancel_placing(answering_id);
                // A waiting call accepted that ended meanwhile: back to the
                // call it was accepted over.
                if call_waiting::restore(&qt, &mut slot) {
                    tracing::info!("call waiting: the second call went before it was answered");
                }
                return;
            };
            // A replacement is answered as muted as the call it replaced
            // (only that invitation: any other call answers as usual).
            let muted = slot
                .replacement_muted
                .take()
                .is_some_and(|k| k == call_waiting::waiting_key(&call));
            if muted {
                mute.store(true, Ordering::SeqCst);
                show_started_mute(&qt, true);
            }
            // Its answer is out: another device taking it first now ends
            // our window on "Call was answered by …".
            slot.answering = Some(call.call_id().unwrap_or_default());
            slot.answer_lost = false;
            drop(slot);
            // The meeting's roster from the attach (a room invited into a
            // meeting: what is presented there already).
            let initial_roster = call.initial_roster_event();
            let result = async {
                let auth = CallAuth::load().await?;
                teams_cli::calling::webrtc_audio::with_call_mute(
                    mute.clone(),
                    auth.answer_unless_left(call, with_video, !muted, &mut left),
                )
                .await
            }
            .await;
            // Left after the wait, while the answer went out: the answered
            // call is hung up, never taken on (its window has ended).
            let withdrawn = left_while_answering(&mut left);
            clear_cancel_placing(answering_id);
            let result = match result {
                Ok(active) if withdrawn => {
                    tracing::info!("left while the call was answered; hanging it up");
                    let ended = async { CallAuth::load().await?.hang_up(active).await }.await;
                    if let Err(e) = ended {
                        tracing::warn!("hang up failed: {}", short_error(&e));
                    }
                    Err(anyhow::anyhow!("Call cancelled"))
                }
                result => result,
            };
            match result {
                Ok(mut active) => {
                    let has_audio = active.audio_on();
                    let can_video = active.can_send_video();
                    let can_dtmf = active.can_dtmf();
                    // Accept with video: the camera starts on.
                    let camera = with_video
                        && can_video
                        && video_allowed_now().is_ok()
                        && match active.set_camera(true, camera_device()) {
                            Ok(()) => true,
                            Err(e) => {
                                tracing::info!("camera: {}", short_error(&e));
                                false
                            }
                        };
                    let can_share = active.can_share();
                    let e2ee = active.is_e2ee();
                    let e2ee_numbers = active.e2ee_numbers().join(" ");
                    tracing::info!(
                        has_audio,
                        can_video,
                        camera,
                        can_share,
                        e2ee,
                        "call answered"
                    );
                    // Invited into a meeting: Teams' answer describes what
                    // our lines do, so the meeting knows our camera sends
                    // (the others' clients then ask for it). Sent on its
                    // own: the call is stored at once, not after the
                    // request (a slow one held its events up, TASK-0490).
                    if let Some((link, body)) = active.media_descriptions_request() {
                        runtime().spawn(async move {
                            let described = async {
                                teams_cli::calling::incoming::post_media_descriptions(
                                    &CallAuth::load().await?,
                                    &link,
                                    &body,
                                )
                                .await
                            }
                            .await;
                            if let Err(e) = described {
                                tracing::warn!("media descriptions: {}", short_error(&e));
                            }
                        });
                    }
                    // The window shows the call's mute as it is now (a click
                    // while it connected counts), queued as it's stored.
                    {
                        let mut slot = call_slot().lock().await;
                        slot.answering = None;
                        let shown = settle_start(&mute, active.mute_flag().as_ref(), |m| {
                            active.set_muted(m)
                        });
                        show_started_mute(&qt, shown);
                        window_shows_audio(active.audio_on());
                        slot.active = Some(active);
                    }
                    spawn_call_stats_logger(qt.clone());
                    // What roster updates before the answer said is
                    // presented (they can be newer than the attach's roster).
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    let _ = qt.queue(move |this| {
                        let seen: Vec<(String, Vec<String>)> = this
                            .rust()
                            .roster
                            .iter()
                            .map(|p| (p.id.clone(), p.content_sessions.clone()))
                            .collect();
                        let _ = tx.send(seen);
                    });
                    let seen = rx.await.unwrap_or_default();
                    if let Some(ev) = initial_roster {
                        tracing::info!("the conversation's roster at the attach");
                        on_call_event(&qt, &ev.to_string()).await;
                    }
                    // Then what is presented counts as new, now that there is
                    // a call to join it with.
                    let _ = qt.queue(move |mut this| {
                        for p in this.as_mut().rust_mut().roster.iter_mut() {
                            if p.content_sessions.is_empty()
                                && let Some((_, s)) =
                                    seen.iter().find(|(id, s)| id == &p.id && !s.is_empty())
                            {
                                p.content_sessions = s.clone();
                            }
                        }
                        this.as_mut().rust_mut().content.others.clear();
                        this.as_mut().content_from_roster();
                    });
                    let _ = qt.queue(move |mut this| {
                        calling::set_call_has_audio_shown(has_audio);
                        calling::set_call_can_video(can_video);
                        calling::set_call_can_dtmf(can_dtmf);
                        calling::set_call_can_share(can_share);
                        this.as_mut().show_call_camera(camera);
                        calling::set_call_e2ee(e2ee);
                        calling::set_call_e2ee_numbers(QString::from(e2ee_numbers.as_str()));
                        calling::set_call_state(QString::from("connected"));
                    });
                }
                Err(e) => {
                    end_start(&mute);
                    let msg = short_error(&e);
                    // Another device took it first: its end shows who (the
                    // window ends there), not this failure.
                    if answer_lost(teams_cli::calling::signaling::answer_refused_as_taken(&e)).await
                    {
                        tracing::info!("answer refused, the call taken elsewhere: {msg}");
                        return;
                    }
                    // Left while it was answered: no error to show.
                    let cancelled = call_was_cancelled(&e);
                    if cancelled {
                        tracing::info!("answer withdrawn: {msg}");
                    } else {
                        tracing::warn!("answer failed: {msg}");
                    }
                    // A waiting call answered over a call: back to that call.
                    let restored = call_waiting::restore(&qt, &mut *call_slot().lock().await);
                    let _ = qt.queue(move |mut this| {
                        if !cancelled {
                            core_status(QString::from(msg.as_str()));
                        }
                        if !restored {
                            this.as_mut().end_call_ui();
                        }
                    });
                }
            }
        });
    }

    pub fn decline_call(mut self: Pin<&mut Self>) {
        self.as_mut().end_call_ui();
        runtime().spawn(async {
            let Some(call) = call_slot().lock().await.ringing.take() else {
                return;
            };
            let result = async { CallAuth::load().await?.decline(&call).await }.await;
            if let Err(e) = result {
                tracing::warn!("decline failed: {}", short_error(&e));
            }
        });
    }

    pub fn start_call(self: Pin<&mut Self>) {
        self.start_call_with(false);
    }

    pub fn start_video_call(self: Pin<&mut Self>) {
        self.start_call_with(true);
    }

    /// Remember the 1:1 header's call choice when it changes, as Teams does
    /// (944031: only with a new choice).
    pub(super) fn remember_header_call(self: Pin<&mut Self>, video: bool) {
        if calling::header_call_video() == video {
            return;
        }
        calling::set_header_call_video(video);
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::preferences::update_personal_settings(
                    &client,
                    &api::preferences::header_call_patch(video),
                )
                .await
            }
            .await;
            if let Err(e) = result {
                tracing::warn!("call choice not saved: {}", short_error(&e));
            }
        });
    }

    pub(super) fn start_call_with(mut self: Pin<&mut Self>, video: bool) {
        if !calling::call_state().is_empty() {
            return;
        }
        let chat_id = chat::current_chat_id().to_string();
        let peer = chat::current_chat_name();
        let my_oid = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.object_id())
            .unwrap_or_default();
        tracing::info!(chat = %chat_id, has_oid = !my_oid.is_empty(), "start call");
        // In a group chat this is the chevron's Audio or Video call:
        // members are rung (a video call turns the camera on once
        // connected, as Teams' outgoingVideo).
        // (A one-on-one chat with a thread's id, as every personal
        // account's: a 1:1 call to its other person, found when placed.)
        let thread_one_on_one = teams_cli::api::known_one_on_one_thread(&chat_id);
        if outgoing::is_group_chat(&chat_id) && !thread_one_on_one {
            self.start_group_call_as(
                chat_id,
                peer,
                Some(teams_cli::calling::signaling::GroupCallKind::Ring),
                false,
                video,
            );
            return;
        }
        let callee = if thread_one_on_one {
            Some(String::new())
        } else {
            outgoing::callee_mri_for_chat(&chat_id, &my_oid)
        };
        let Some(callee) = callee else {
            core_status(QString::from(tr("Calls are available in 1:1 chats")));
            return;
        };
        self.as_mut().remember_header_call(video);
        self.place_and_show(
            Placement::Person {
                chat_id,
                callee: callee.clone(),
                video,
            },
            peer,
            callee,
        );
    }

    /// Retrieve a parked call with its pickup code (Teams' Calls ▸ Park ▸
    /// Retrieve): a call to the park server that comes back as the call.
    pub fn unpark_call(self: Pin<&mut Self>, code: &QString) {
        if !calling::call_state().is_empty() {
            return;
        }
        let Ok(code) = code.to_string().trim().parse::<i64>() else {
            return;
        };
        tracing::info!("retrieving a parked call");
        self.place_and_show(
            Placement::Unpark(code),
            QString::from(tr("Parked call")),
            String::new(),
        );
    }

    /// Merge Calls with a call held for a waiting one (Teams' mergeCalls):
    /// the held person added to the call shown, in a group chat of the
    /// three of you, then the held call left once they're moved.
    pub fn merge_held_call(self: Pin<&mut Self>, call_id: &QString) {
        // ("Choose a call to merge" picked one of the held calls; "" the
        // newest)
        let chosen = call_id.to_string();
        let shown_peer = calling::call_peer_id().to_string();
        let shown_name = calling::call_peer().to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let my_mri = teams_cli::config::Config::load()
                .ok()
                .and_then(|c| c.self_mri())
                .context("Not signed in");
            let client = TeamsClient::new().await;
            let auth = answered_call_auth().await;
            let Some(((held_mri, held_name, held_leg), token)) = ({
                let mut slot = call_slot().lock().await;
                // (one merge at a time: its outcome leaves the call it's for)
                if call_waiting::merge_pending(&slot) {
                    tracing::info!("merge: another merge is still out");
                    return;
                }
                let target = (!chosen.is_empty()).then(|| chosen.clone());
                let person = call_waiting::held_person(&slot, target.as_deref());
                if person.is_none() && target.is_some() {
                    tracing::info!("merge: the call chosen isn't held any more");
                }
                // (the call merged, fixed before the request goes out)
                person.map(|p| {
                    let me = my_mri.as_ref().ok().cloned();
                    let token = call_waiting::begin_merge(
                        &mut slot,
                        p.0.clone(),
                        me,
                        format!("{shown_name}, {}", p.1),
                        target,
                    );
                    (p, token)
                })
            }) else {
                return;
            };
            let shown_mri = if shown_peer.contains(':') {
                shown_peer.clone()
            } else {
                teams_cli::identity::user_mri(&shown_peer)
            };
            // Teams' mergeCalls: the chat of everyone in both calls (its
            // getCallingConversationWith), then the held person added to
            // the call shown with the leg they leave (ReplaceParticipant).
            let result = async {
                let members = vec![my_mri?, held_mri.clone(), shown_mri];
                let thread = api::create_group_chat(&client?, &members, "").await?;
                call_waiting::merge_thread(&mut *call_slot().lock().await, token, &thread);
                let person = outgoing::MergePerson {
                    id: held_mri.clone(),
                    participant_id: uuid::Uuid::new_v4().to_string(),
                    display_name: Some(held_name.clone()).filter(|n| !n.is_empty()),
                    replacement: held_leg.clone(),
                };
                let request = {
                    let slot = call_slot().lock().await;
                    // (only into the call it was asked for: one that ended
                    // meanwhile, a held call shown in its place, isn't)
                    anyhow::ensure!(
                        call_waiting::merge_still_for_shown(&slot, token),
                        "The call shown changed"
                    );
                    match (slot.active.as_ref(), slot.outgoing.as_ref()) {
                        (Some(call), _) => loaded_auth(&auth).map(|a| {
                            call.merge_in_request(a, &thread, std::slice::from_ref(&person))
                        })?,
                        (None, Some(call)) => {
                            call.merge_in_request(&thread, std::slice::from_ref(&person))
                        }
                        _ => anyhow::bail!("No call"),
                    }
                };
                request.await?;
                anyhow::Ok(thread)
            }
            .await;
            match result {
                Ok(thread) => {
                    tracing::info!(silent = held_leg.is_some(), "held call merged");
                    // (a silent merge moves the held person's leg: the held
                    // call is left once they're added)
                    // The window turns to the merged call once it's done.
                    call_waiting::merge_requested(
                        &mut *call_slot().lock().await,
                        token,
                        held_leg.is_some(),
                        thread,
                    );
                }
                Err(e) => {
                    call_waiting::merge_abandoned(&mut *call_slot().lock().await, token);
                    tracing::warn!("merge held call: {}", short_error(&e));
                    let _ = qt
                        .queue(|_| core_status(QString::from(tr("Couldn't merge calls").as_str())));
                }
            }
        });
    }

    /// Call several people at once (the Calls app's dial box with more
    /// than one picked): their group chat's call, ringing everyone.
    pub fn call_people(self: Pin<&mut Self>, oids_json: &QString, title: &QString) {
        let oids: Vec<String> = serde_json::from_str(&oids_json.to_string()).unwrap_or_default();
        if oids.len() < 2 || !calling::call_state().is_empty() {
            return;
        }
        // Teams' dial box (calls-main-app `onStartCall`, Teams on the web
        // 26304, 2026-12-09): the call goes to the chat of exactly those
        // people (Teams reused ost-test3's chat with ost-test1 and
        // ost-test2) as a group call ringing them (`participants.to`).
        let group_chats = group_chat_ids(&chat::chats_json().to_string());
        let title = title.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let targets: Vec<serde_json::Value> = oids
                    .iter()
                    .map(|o| serde_json::json!({ "kind": "person", "oid": o }))
                    .collect();
                picked_conversation(&client, &targets, &group_chats).await
            }
            .await;
            match result {
                Ok(thread) => {
                    tracing::info!(people = oids.len(), "calling several people");
                    let _ = qt.queue(move |this| {
                        // (another call may have started while the chat was
                        // found: it stays)
                        if !calling::call_state().is_empty() {
                            return;
                        }
                        this.start_group_call(
                            thread,
                            QString::from(title.as_str()),
                            Some(teams_cli::calling::signaling::GroupCallKind::Ring),
                        );
                    });
                }
                Err(e) => {
                    tracing::warn!("call people: {}", short_error(&e));
                    let _ = qt.queue(|_| {
                        core_status(QString::from(tr("Couldn't start the call").as_str()))
                    });
                }
            }
        });
    }

    /// Call what's typed in the Calls app's dial pad (Teams' dial pad
    /// `onStartCall` with no one picked): the text with anything but
    /// digits, letters and `,;+*#` taken out, normalized by your dial plan
    /// into the number's `4:` id, and titled with the number as Teams
    /// shows it.
    pub fn call_phone_number(self: Pin<&mut Self>, text: &QString) {
        let state = calling::call_state().to_string();
        if !state.is_empty() && state != "ended" {
            return;
        }
        let Some(raw) = dial_pad_target(&text.to_string()) else {
            return;
        };
        if DIAL_PLAN.read().is_ok_and(|p| p.is_some()) {
            self.place_phone_call(&raw);
            return;
        }
        // Your dial plan first (it may not have loaded before sign-in), so
        // the number is normalized as Teams normalizes it.
        let qt = self.qt_thread();
        runtime().spawn(async move {
            load_dial_plan().await;
            let _ = qt.queue(move |this| {
                let state = calling::call_state().to_string();
                if state.is_empty() || state == "ended" {
                    this.place_phone_call(&raw);
                }
            });
        });
    }

    /// Place the dial pad's call to `raw` (see [`Self::call_phone_number`]).
    pub(super) fn place_phone_call(self: Pin<&mut Self>, raw: &str) {
        let plan = dial_plan();
        let mri = plan.phone_mri(raw);
        let shown = plan.display(raw);
        tracing::info!("calling a phone number from the dial pad");
        self.place_and_show(
            Placement::Phone(mri.clone()),
            QString::from(shown.as_str()),
            mri,
        );
    }

    pub fn prepare_dial_pad(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            load_dial_plan().await;
            // (Read or not: without one, numbers go as typed, as in Teams.)
            let _ = qt.queue(|_| {
                with_core(|b| b.set_dial_plan_ready(true));
            });
        });
    }

    pub fn picker_phone_number(&self, text: &QString) -> QString {
        let n = dial_plan().picker_number(&text.to_string());
        QString::from(
            json!({ "mri": n.mri, "display": n.display })
                .to_string()
                .as_str(),
        )
    }

    /// Teams' Record a greeting (`startVoicemailCall`): a call to your own
    /// voicemail, titled as Teams titles it (voicemail_call_title).
    pub fn record_voicemail_greeting(self: Pin<&mut Self>) {
        if !calling::call_state().is_empty() && calling::call_state().to_string() != "ended" {
            return;
        }
        tracing::info!("calling own voicemail to record a greeting");
        self.place_and_show(
            Placement::Voicemail,
            QString::from(tr("Voicemail")),
            String::new(),
        );
    }

    /// Intelligent call delegation's Make a test call (Teams' TestCallToPA):
    /// a call to your personal attendant, titled as Teams titles it.
    pub fn call_personal_attendant(self: Pin<&mut Self>) {
        if !calling::call_state().is_empty() && calling::call_state().to_string() != "ended" {
            return;
        }
        tracing::info!("test call to the personal attendant");
        self.place_and_show(
            Placement::Attendant,
            QString::from(
                teams_cli::i18n::tr_id("Test call with your Call Delegation", "calling:k3eze0lt")
                    .as_str(),
            ),
            String::new(),
        );
    }

    /// Park the call (Teams' Park Call): the pickup code comes back on the
    /// transfer's completion, and the call ends for us.
    pub fn park_call(self: Pin<&mut Self>) {
        core_status(QString::from(tr("Parking...")));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let auth = answered_call_auth().await;
            let request = {
                let slot = call_slot().lock().await;
                match (slot.active.as_ref(), slot.outgoing.as_ref()) {
                    (Some(call), _) => loaded_auth(&auth).map(|auth| call.park_request(auth)),
                    (None, Some(call)) => Ok(call.park_request()),
                    _ => Err(anyhow::anyhow!("No call")),
                }
            };
            let result = match request {
                Ok(request) => request.await,
                Err(e) => Err(e),
            };
            tracing::info!(ok = result.is_ok(), "park requested");
            if let Err(e) = result {
                tracing::warn!("park: {}", short_error(&e));
                let msg = tr("Call couldn't be parked");
                let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
            }
        });
    }

    /// Place a 1:1 call (or an unpark) and show it as Teams does.
    pub(super) fn place_and_show(
        mut self: Pin<&mut Self>,
        placement: Placement,
        peer: QString,
        callee: String,
    ) {
        // (A video call starts without the camera when your meeting policy
        // turned video off: Teams' isVideoAllowedByPolicy, TASK-0642.)
        let video =
            matches!(placement, Placement::Person { video: true, .. }) && !video_policy_off();
        calling::set_call_continues(matches!(placement, Placement::Unpark(_)));
        // (A new call: no earlier call's meeting capability or compliance
        // recorders.)
        reset_meeting_policy_state();
        calling::set_call_voicemail(matches!(placement, Placement::Voicemail));
        calling::set_call_attendant_test(matches!(placement, Placement::Attendant));
        let unnamed = peer.to_string().trim().is_empty();
        calling::set_call_peer(peer);
        calling::set_call_peer_id(QString::from(callee.as_str()));
        calling::set_call_video_offered(false);
        calling::set_call_meeting(false);
        calling::set_call_scheduled(false);
        calling::set_call_meet_now(false);
        calling::set_call_adhoc_meeting(false);
        calling::set_call_group(false);
        calling::set_call_ai_indicator(false);
        self.as_mut().show_processing(Default::default());
        self.as_mut().reset_recording_consent();
        self.as_mut().show_transcript(Vec::new(), true);
        self.as_mut().reset_captions();
        calling::set_call_muted(false);
        calling::set_call_state(QString::from("calling"));
        // Its mute, reachable from now (a headset's mute while it rings).
        let mute = begin_mute(false);
        let qt = self.qt_thread();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
        let placing_id = set_cancel_placing(cancel_tx);
        runtime().spawn(async move {
            let unpark = matches!(placement, Placement::Unpark(_));
            let result = teams_cli::calling::webrtc_audio::with_call_mute(mute.clone(), async {
                match placement {
                    Placement::Person {
                        chat_id,
                        callee,
                        video,
                    } => {
                        // A 1:1 chat with a thread's id names its other person
                        // only through its members: found here (as place_call
                        // would), so the call's peer id is known too (the
                        // People picker leaves them out, as Teams, TASK-0568).
                        let callee = if callee.is_empty() {
                            outgoing::thread_callee(&chat_id).await.inspect(|c| {
                                let c = c.clone();
                                let _ = qt.queue(move |_| {
                                    if calling::call_peer_id().is_empty() {
                                        calling::set_call_peer_id(QString::from(c.as_str()));
                                    }
                                });
                            })
                        } else {
                            Ok(callee)
                        };
                        match callee {
                            Ok(callee) => {
                                if unnamed {
                                    name_unnamed_peer(qt.clone(), callee.clone());
                                }
                                outgoing::place_call(&chat_id, &callee, video, cancel_rx).await
                            }
                            Err(e) => Err(e),
                        }
                    }
                    Placement::Unpark(code) => outgoing::unpark_call("", code, cancel_rx).await,
                    Placement::Phone(mri) => outgoing::call_phone(&mri, cancel_rx).await,
                    Placement::Voicemail => outgoing::call_own_voicemail(cancel_rx).await,
                    Placement::Attendant => outgoing::call_personal_attendant(cancel_rx).await,
                }
            })
            .await;
            let mut slot = call_slot().lock().await;
            end_start(&mute);
            clear_cancel_placing(placing_id);
            match result {
                Ok(mut call) => {
                    let has_audio = call.audio_on();
                    let can_dtmf = call.can_dtmf();
                    let can_video = call.can_send_video();
                    let can_share = call.can_share();
                    // A video call starts with the camera on.
                    let camera = video
                        && can_video
                        && video_allowed_now().is_ok()
                        && match call.set_camera(true, camera_device()) {
                            Ok(()) => true,
                            Err(e) => {
                                tracing::info!("camera: {}", short_error(&e));
                                false
                            }
                        };
                    tracing::info!(
                        has_audio,
                        can_dtmf,
                        can_video,
                        can_share,
                        camera,
                        e2ee = call.is_e2ee(),
                        "outgoing call connected"
                    );
                    let e2ee = call.is_e2ee();
                    let e2ee_numbers = call.e2ee_numbers().join(" ");
                    // A retrieved parked call is with whoever was parked.
                    let retrieved = call.answered_by().filter(|_| unpark).map(str::to_string);
                    tracing::info!(named = retrieved.is_some(), "answered by");
                    let id = call.call_id().to_string();
                    // Its mute as its start had it (a click while it rang), the
                    // window so, queued while the slot is ours.
                    let shown =
                        settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
                    show_started_mute(&qt, shown);
                    window_shows_audio(call.audio_on());
                    slot.outgoing = Some(call);
                    drop(slot);
                    spawn_call_stats_logger(qt.clone());
                    let _ = qt.queue(move |mut this| {
                        // Muted while it rang: the other side is told.
                        this.as_mut().unmute_as_shown(id, true);
                        if let Some(name) = retrieved {
                            calling::set_call_peer(QString::from(name.as_str()));
                        }
                        calling::set_call_e2ee(e2ee);
                        calling::set_call_e2ee_numbers(QString::from(e2ee_numbers.as_str()));
                        calling::set_call_has_audio_shown(has_audio);
                        calling::set_call_can_dtmf(can_dtmf);
                        calling::set_call_can_video(can_video);
                        calling::set_call_can_share(can_share);
                        this.as_mut().show_call_camera(camera);
                        calling::set_call_state(QString::from("connected"));
                    });
                }
                Err(e) => {
                    drop(slot);
                    let msg = short_error(&e);
                    tracing::info!("outgoing call ended: {msg}");
                    // Hung up while it rang: not an error (Teams shows
                    // none; OST showed "Call cancelled" in red, TASK-0785).
                    let cancelled = call_was_cancelled(&e);
                    let _ = qt.queue(move |mut this| {
                        if !cancelled {
                            core_status(QString::from(msg.as_str()));
                        }
                        this.as_mut().end_call_ui();
                    });
                }
            }
        });
    }

    pub fn watch_chat_call(
        self: Pin<&mut Self>,
        thread_id: &QString,
        conversation_url: &QString,
        call_id: &QString,
    ) {
        let (thread, url, id) = (
            thread_id.to_string(),
            conversation_url.to_string(),
            call_id.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut w = watched_call().lock().await;
            if w.as_ref().is_some_and(|x| x.thread_id == thread) {
                return;
            }
            if let Some(old) = w.take() {
                old.leave().await;
            }
            let json = if thread.is_empty() || url.is_empty() {
                "[]".to_string()
            } else {
                match teams_cli::calling::live_roster::LiveRoster::subscribe(&thread, &url, &id)
                    .await
                {
                    Ok(sub) => {
                        let json = live_roster_json(&sub);
                        tracing::info!(people = sub.roster.len(), "watching the chat's call");
                        *w = Some(sub);
                        json
                    }
                    Err(e) => {
                        tracing::warn!("live roster: {}", short_error(&e));
                        "[]".to_string()
                    }
                }
            };
            let _ =
                qt.queue(move |_| calling::set_chat_live_roster_json(QString::from(json.as_str())));
        });
    }

    pub fn join_group_call(self: Pin<&mut Self>) {
        let chat_id = chat::current_chat_id().to_string();
        let title = chat::current_chat_name();
        if !calling::call_state().is_empty() || !outgoing::is_group_chat(&chat_id) {
            return;
        }
        self.start_group_call(
            chat_id,
            title,
            Some(teams_cli::calling::signaling::GroupCallKind::Join),
        );
    }

    /// A group chat's call (Meet now, Audio call or Join), shown with the
    /// meeting window.
    pub(super) fn start_group_call(
        self: Pin<&mut Self>,
        chat_id: String,
        title: QString,
        // None: a new meeting in a channel, titled `title` (Meet now).
        kind: Option<teams_cli::calling::signaling::GroupCallKind>,
    ) {
        self.start_group_call_as(chat_id, title, kind, false, false);
    }

    pub fn make_test_call(mut self: Pin<&mut Self>) {
        if !calling::call_state().is_empty() {
            return;
        }
        // Teams' window is titled with the bot's name.
        self.as_mut()
            .start_group_call_as(String::new(), QString::from("Echo"), None, true, false);
    }

    pub(super) fn start_group_call_as(
        mut self: Pin<&mut Self>,
        chat_id: String,
        title: QString,
        kind: Option<teams_cli::calling::signaling::GroupCallKind>,
        test: bool,
        // A video call: the camera goes on once connected.
        video: bool,
    ) {
        // A channel's Meet now from its pre-join: Cancel can stop it.
        let prejoin_join = if kind.is_none() && !test {
            PREJOIN_FRESH_JOIN.swap(0, std::sync::atomic::Ordering::SeqCst)
        } else {
            0
        };
        calling::set_call_test(test);
        calling::set_call_test_report(QString::default());
        calling::set_call_share_meeting(QString::default());
        calling::set_call_sharing_server_muted(false);
        if test {
            teams_cli::calling::device_health::reset();
        }
        *echo_watch().lock().unwrap_or_else(|e| e.into_inner()) =
            test.then(teams_cli::calling::echo_report::Watch::new);
        let subject = title.to_string();
        calling::set_call_peer(title);
        calling::set_call_peer_id(QString::default());
        self.as_mut().rust_mut().roster.clear();
        calling::set_call_roster_json(QString::from("[]"));
        calling::set_call_video_json(QString::from("{}"));
        calling::set_call_speaker_mri(QString::default());
        calling::set_call_speakers_json(QString::default());
        self.as_mut().rust_mut().hand_pending = None;
        self.as_mut().rust_mut().roster_hand = false;
        calling::set_call_speaking_json(QString::from("[]"));
        self.as_mut().rust_mut().active_signers.clear();
        calling::set_call_signing_json(QString::from("[]"));
        calling::set_call_muted_by_meeting(false);
        // (The last meeting's capability doesn't carry over: TASK-0642.)
        reset_meeting_policy_state();
        calling::set_call_share_mri(QString::default());
        self.as_mut().rust_mut().lobby_people.clear();
        calling::set_call_lobby_json(QString::from("[]"));
        calling::set_call_invite_url(QString::default());
        calling::set_call_thread_id(QString::from(chat_id.as_str()));
        self.as_mut().load_call_chat_members();
        calling::set_call_scheduled(false);
        calling::set_call_meet_now(false);
        // A channel's Meet now (no group call kind) is a meeting, ad hoc.
        calling::set_call_adhoc_meeting(kind.is_none() && !test);
        // A group chat's Audio call is a group call (conversationType
        // groupCall, as a 1:1 call someone was invited into).
        calling::set_call_group(matches!(
            kind,
            Some(teams_cli::calling::signaling::GroupCallKind::Ring)
        ));
        calling::set_call_ai_indicator(false);
        self.as_mut().show_processing(Default::default());
        self.as_mut().reset_recording_consent();
        self.as_mut().show_transcript(Vec::new(), true);
        self.as_mut().reset_captions();
        calling::set_call_meeting(true);
        calling::set_call_video_offered(false);
        // The pre-join's mic (a channel's Meet now): the call starts so,
        // from its first frame, and a click while it starts reaches it.
        let start_muted = JOIN_MUTED.load(Ordering::SeqCst);
        calling::set_call_muted(start_muted);
        let mute = begin_mute(start_muted);
        calling::set_call_state(QString::from("connecting"));
        let qt = self.qt_thread();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
        let placing_id = set_cancel_placing(cancel_tx);
        // A reply's Meet Now: the meeting in that post's thread.
        let reply_root = std::mem::take(&mut self.as_mut().rust_mut().meet_now_root);
        let call_kind = match kind {
            Some(teams_cli::calling::signaling::GroupCallKind::Ring) => "ring",
            Some(teams_cli::calling::signaling::GroupCallKind::Huddle) => "huddle",
            Some(teams_cli::calling::signaling::GroupCallKind::Join) => "join",
            None => "",
        };
        runtime().spawn(async move {
            let result = teams_cli::calling::webrtc_audio::with_call_mute(mute.clone(), async {
                match kind {
                    _ if test => outgoing::start_test_call(cancel_rx).await,
                    Some(kind) => outgoing::start_group_call(&chat_id, kind, cancel_rx).await,
                    None => {
                        outgoing::start_channel_meeting(
                            &chat_id,
                            &subject,
                            Some(reply_root.as_str()).filter(|r| !r.is_empty()),
                            cancel_rx,
                        )
                        .await
                    }
                }
            })
            .await;
            let mut slot = call_slot().lock().await;
            end_start(&mute);
            clear_cancel_placing(placing_id);
            match result {
                // The pre-join's Cancel came as it started (its hang-up
                // found no call yet): leave it.
                Ok(call) if prejoin_stopped(prejoin_join) => {
                    drop(slot);
                    tracing::info!("group call: stopped; leaving the started call");
                    if let Err(e) = call.hang_up().await {
                        tracing::warn!("leaving the stopped call: {}", short_error(&e));
                    }
                }
                Ok(call) => {
                    let has_audio = call.audio_on();
                    let can_dtmf = call.can_dtmf();
                    let can_video = call.can_send_video();
                    let can_share = call.can_share();
                    // Joining a chat's ongoing call: the conversation says
                    // whether it's a group call (not a Meet now meeting).
                    let group_call = call.is_group_call();
                    tracing::info!(
                        has_audio,
                        can_dtmf,
                        can_video,
                        can_share,
                        group_call,
                        "group call started"
                    );
                    // The group call's dial-in (Teams' Join info ▸ Call me).
                    let phone = phone_json(&call, "", "", "");
                    // What the join said about sharing (later updates
                    // repeating it change nothing, so it's shown now).
                    let capability = call.capability();
                    seed_roster(&qt, &call);
                    let id = call.call_id().to_string();
                    let shown =
                        settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
                    show_started_mute(&qt, shown);
                    window_shows_audio(call.audio_on());
                    slot.outgoing = Some(call);
                    drop(slot);
                    spawn_call_stats_logger(qt.clone());
                    let _ = qt.queue(move |mut this| {
                        // Cancelled after that: Cancel hangs it up.
                        if prejoin_stopped(prejoin_join) {
                            return;
                        }
                        // Muted from the start (or while it started): the
                        // meeting is told.
                        this.as_mut().unmute_as_shown(id, true);
                        calling::set_call_phone_json(QString::from(phone.as_str()));
                        calling::set_call_has_audio_shown(has_audio);
                        calling::set_call_can_dtmf(can_dtmf);
                        calling::set_call_can_video(can_video);
                        calling::set_call_can_share(can_share);
                        this.as_mut().show_capability(capability, false);
                        if group_call && !test {
                            calling::set_call_group(true);
                        }
                        calling::set_call_state(QString::from("connected"));
                        // Teams' test call starts with the camera on
                        // (its intent's outgoingVideo), when there is one;
                        // so does a group video call.
                        if can_video && ((test && test_camera().is_some()) || (video && !test)) {
                            this.as_mut().toggle_camera();
                        }
                    });
                }
                Err(e) => {
                    let msg = short_error(&e);
                    // A waiting call answered (call waiting): back to the
                    // held one.
                    if call_waiting::restore(&qt, &mut slot) {
                        drop(slot);
                        tracing::info!("group call ended, back to the held call: {msg}");
                        let _ = qt.queue(move |_| {
                            core_status(QString::from(
                                tr("Couldn't start the call: %1")
                                    .replace("%1", &msg)
                                    .as_str(),
                            ));
                        });
                        return;
                    }
                    drop(slot);
                    tracing::info!("group call ended: {msg}");
                    let failed_kind = call_kind;
                    let cancelled = call_was_cancelled(&e);
                    let failed_chat = chat_id.clone();
                    let _ = qt.queue(move |mut this| {
                        // Cancelled from the pre-join (Cancel ended the
                        // call view): no error.
                        if prejoin_stopped(prejoin_join) {
                            return;
                        }
                        // Teams for personal use's failed call screen (a
                        // two-person group chat's later Audio calls end so,
                        // 409/5704, research §16.4); else the status line.
                        // (Not a call you hung up while it was connecting.)
                        if core_personal_account() && !test && !cancelled && !failed_kind.is_empty()
                        {
                            core_status(QString::default());
                            this.as_mut().group_call_failed(
                                QString::from(failed_chat.as_str()),
                                QString::from(failed_kind),
                                QString::from(msg.as_str()),
                            );
                        } else {
                            core_status(QString::from(
                                tr("Couldn't start the call: %1")
                                    .replace("%1", &msg)
                                    .as_str(),
                            ));
                        }
                        this.as_mut().end_call_ui();
                    });
                }
            }
        });
    }

    /// The meeting the call is in, as its join link names it.
    pub(super) fn call_meeting_link(&self) -> Option<outgoing::MeetingLink> {
        outgoing::MeetingLink::parse(&self.rust().last_join.0.to_string())
            .filter(|l| l.tenant_id.is_some() && l.organizer_id.is_some())
    }

    pub fn interpreter_action(self: Pin<&mut Self>, action: &QString, args_json: &QString) {
        let action = action.to_string();
        let args: serde_json::Value =
            serde_json::from_str(&args_json.to_string()).unwrap_or(json!({}));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let (old_language, old_voice, old_balance) = interpreter_prefs();
            let language = args["language"].as_str().map(str::to_string).unwrap_or(old_language);
            let voice = args["voice"].as_str().map(str::to_string).unwrap_or(old_voice.clone());
            let balance = args["balance"].as_f64().map(|b| b as f32).unwrap_or(old_balance);
            if matches!(action.as_str(), "turnOn" | "save") {
                save_interpreter_prefs(&language, &voice, balance);
            }
            {
                let mut i = interp().lock().unwrap_or_else(|e| e.into_inner());
                i.busy = true;
                i.error.clear();
            }
            emit_interpreter(&qt);
            let result: anyhow::Result<()> = async {
                match action.as_str() {
                    "turnOn" | "save" => {
                        // The voice others hear (Teams' aiVoiceConsent).
                        if !voice.is_empty()
                            && voice != old_voice
                            && let Some(Err(e)) =
                                outgoing_op(|c| c.set_ai_voice_consent_op(&voice)).await
                        {
                            tracing::warn!("interpreter: voice: {}", short_error(&e));
                        }
                        let (on, my_group, my_label) = {
                            let i = interp().lock().unwrap_or_else(|e| e.into_inner());
                            let label = i
                                .my_group
                                .as_ref()
                                .and_then(|g| i.meeting.groups.iter().find(|(id, _)| id == g))
                                .map(|(_, l)| l.clone());
                            (i.meeting.enabled, i.my_group.clone(), label)
                        };
                        if action == "save" && my_group.is_none() {
                            apply_interpreter_listening().await;
                            return Ok(());
                        }
                        if language.is_empty() {
                            anyhow::bail!("No interpretation language");
                        }
                        // "original" leaves the group (Teams' JoinOriginalGroup).
                        if language == "original" {
                            if let Some(g) = my_group {
                                outgoing_request(|c| c.leave_meeting_group_request(&g)).await.context("Not in a meeting")??;
                            }
                            return Ok(());
                        }
                        if my_label.as_deref() == Some(language.as_str()) {
                            apply_interpreter_listening().await;
                            return Ok(());
                        }
                        if on {
                            interpreter_join(&qt, &language).await;
                        } else {
                            interp().lock().unwrap_or_else(|e| e.into_inner()).pending = Some(language.clone());
                            outgoing_op(|c| c.set_ai_interpretation_op(true)).await.context("Not in a meeting")??;
                            tracing::info!(%language, "interpreter: turned on for the meeting; joining once it says so");
                        }
                        Ok(())
                    }
                    "turnOnConsecutive" => {
                        let (a, b) = (args["first"].as_str().unwrap_or_default().to_string(), args["second"].as_str().unwrap_or_default().to_string());
                        anyhow::ensure!(!a.is_empty() && !b.is_empty() && a != b, "Two languages are needed");
                        outgoing_op(|c| c.set_ai_interpretation_turn_by_turn_op(&a, &b)).await.context("Not in a meeting")?
                    }
                    "offForMe" => {
                        let g = interp().lock().unwrap_or_else(|e| e.into_inner()).my_group.clone();
                        if let Some(g) = g {
                            outgoing_request(|c| c.leave_meeting_group_request(&g)).await.context("Not in a meeting")??;
                        }
                        Ok(())
                    }
                    "offForAll" => {
                        outgoing_op(|c| c.set_ai_interpretation_op(false)).await.context("Not in a meeting")?
                    }
                    other => anyhow::bail!("Unknown interpreter action {other}"),
                }
            }
            .await;
            {
                let mut i = interp().lock().unwrap_or_else(|e| e.into_inner());
                if !(action == "turnOn" && result.is_ok() && i.pending.is_some()) {
                    i.busy = false;
                }
                if let Err(e) = &result {
                    tracing::warn!("interpreter {action}: {}", short_error(e));
                    i.error = action.clone();
                    i.pending = None;
                }
            }
            emit_interpreter(&qt);
        });
    }

    pub fn meeting_breakout_action(
        self: Pin<&mut Self>,
        thread: &QString,
        organizer: &QString,
        action: &QString,
        args_json: &QString,
    ) {
        let (thread, organizer, action) = (
            thread.to_string(),
            organizer.to_string(),
            action.to_string(),
        );
        let args: serde_json::Value =
            serde_json::from_str(&args_json.to_string()).unwrap_or(json!({}));
        let mut busy: serde_json::Value =
            serde_json::from_str(&calling::meeting_breakout_json().to_string())
                .unwrap_or(json!({}));
        if busy.get("thread").and_then(|t| t.as_str()) != Some(thread.as_str()) {
            busy = json!({ "thread": thread });
        }
        busy["busy"] = json!(true);
        calling::set_meeting_breakout_json(QString::from(busy.to_string().as_str()));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let tenant = client.tenant_id().unwrap_or_default();
                // A chat meeting's own coordinates: message "0"; a channel
                // meeting's its post ("<channel>;messageid=<post>", as
                // Teams names a channel meeting's thread).
                let (chat, message) = thread.split_once(";messageid=").unwrap_or((thread.as_str(), "0"));
                let main = api::breakout_rooms::Coords::new(&tenant, &organizer, chat, message)?;
                let mut state = breakout_run_at(&action, &args, &main, "").await?;
                // Teams' card menu ▸ Room options: the room's own Meeting
                // options page (meetingOptionsUrl, the thread's ":" as "_").
                let language = app_locale().to_lowercase();
                if let Some(rooms) = state["rooms"].as_array_mut() {
                    for r in rooms {
                        let room_thread = r["thread"].as_str().unwrap_or_default().replace(':', "_");
                        r["options_url"] = json!(format!(
                            "https://teams.microsoft.com/meetingOptions?language={language}&tenantId={tenant}&organizerId={organizer}&threadId={room_thread}&messageId=0"
                        ));
                    }
                }
                // Who Assign participants places before the meeting (and
                // whose pictures sit beside it): the meeting chat's members
                // but the organizer, as Teams' tab lists them (its
                // unassignableMRIsRegex leaves guests and others out); their
                // meeting roles from the meeting's options (presenters can
                // manage rooms).
                let organizer_mri = teams_cli::identity::user_mri(&organizer).to_ascii_lowercase();
                let members = api::chat_members(&client, chat).await.unwrap_or_default();
                let invitees = api::meeting_options::get(&client, &main.tenant, &main.organizer, &main.thread, &main.message)
                    .await
                    .map(|o| o.invitees)
                    .unwrap_or_default();
                // A channel meeting's people are its invitees as well as the
                // channel's members (someone invited from outside the channel
                // isn't in its roster).
                let mut members = members;
                if message != "0" {
                    for i in &invitees {
                        let Some(mri) = i["mri"].as_str().filter(|m| teams_cli::identity::work_object_id(m).is_some()) else { continue };
                        if members.iter().any(|m| m.mri.eq_ignore_ascii_case(mri)) {
                            continue;
                        }
                        let text = |keys: &[&str]| keys.iter().find_map(|k| i[*k].as_str().filter(|v| !v.is_empty())).unwrap_or_default().to_string();
                        members.push(api::Member {
                            mri: mri.to_string(),
                            name: text(&["displayName", "name"]),
                            mail: text(&["upn", "userPrincipalName", "email", "mail"]),
                            ..Default::default()
                        });
                    }
                }
                state["people"] = json!(members
                    .iter()
                    .filter(|m| teams_cli::identity::work_object_id(&m.mri).is_some() && m.mri.to_ascii_lowercase() != organizer_mri)
                    .map(|m| {
                        let role = invitees
                            .iter()
                            .find(|i| i["mri"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(&m.mri)))
                            .map(|i| i["meetingRole"].clone())
                            .unwrap_or_default();
                        json!({
                            "id": m.mri,
                            "name": m.name,
                            "upn": m.mail,
                            "objectId": teams_cli::identity::mri_id(&m.mri),
                            "tenantId": main.tenant,
                            "role": role,
                        })
                    })
                    .collect::<Vec<_>>());
                anyhow::Ok(state)
            }
            .await;
            let _ = qt.queue(move |_| {
                let mut state = match result {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::warn!("breakout tab {action}: {}", short_error(&e));
                        let mut prev: serde_json::Value = serde_json::from_str(&calling::meeting_breakout_json().to_string()).unwrap_or(json!({}));
                        prev["error"] = json!(short_error(&e));
                        prev
                    }
                };
                state["thread"] = json!(thread);
                state["busy"] = json!(false);
                calling::set_meeting_breakout_json(QString::from(state.to_string().as_str()));
            });
        });
    }

    pub fn breakout_action(self: Pin<&mut Self>, action: &QString, args_json: &QString) {
        let action = action.to_string();
        let args: serde_json::Value =
            serde_json::from_str(&args_json.to_string()).unwrap_or(json!({}));
        // From a room joined over the held main meeting, the main meeting.
        let held: serde_json::Value =
            serde_json::from_str(&calling::call_held_meeting_json().to_string())
                .unwrap_or_default();
        let link = held["url"]
            .as_str()
            .and_then(outgoing::MeetingLink::parse)
            .filter(|l| l.tenant_id.is_some() && l.organizer_id.is_some())
            .or_else(|| self.call_meeting_link());
        let Some(link) = link else {
            tracing::warn!("breakout rooms: no meeting");
            return;
        };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = breakout_run(&action, &args, &link).await;
            let error = match &result {
                Ok(state) => {
                    let text = state.to_string();
                    let _ = qt.queue(move |_| {
                        calling::set_call_breakout_rooms_json(QString::from(text.as_str()))
                    });
                    String::new()
                }
                Err(e) => {
                    tracing::warn!("breakout rooms {action}: {}", short_error(e));
                    short_error(e)
                }
            };
            tracing::info!(action, ok = error.is_empty(), "breakout rooms action");
            let _ = qt.queue(move |this| {
                this.breakout_action_done(
                    QString::from(action.as_str()),
                    QString::from(error.as_str()),
                )
            });
        });
    }

    pub fn join_room_holding_main(mut self: Pin<&mut Self>, join_url: &QString, title: &QString) {
        let (url, title) = (join_url.to_string(), title.to_string());
        let (main_url, main_title) = self.rust().last_join.clone();
        let audio_on = calling::call_has_audio();
        let me = core_user_mri().to_ascii_lowercase();
        let mine: Vec<_> = self
            .rust()
            .roster
            .iter()
            .filter(|p| p.id == me)
            .cloned()
            .collect();
        self.as_mut().rust_mut().held_self = mine;
        // Its compliance recorders stay with it while it's held.
        *held_main_compliance() = calling::call_compliance_json().to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut slot = call_slot().lock().await;
            let Some(call) = slot.outgoing.take() else { return };
            // Teams holds the organizer's main meeting while they're in a
            // room (its window shows "On hold" and Resume): a local hold
            // (CallState.LocalHold) — the meeting stays joined, nothing is
            // sent or played. The service's hold is for 1:1 calls (a
            // meeting answers its resume with 430 "Unable to find a
            // holdee").
            call.set_held(true);
            tracing::info!("main meeting on hold for a breakout room");
            slot.held_main = Some((call, main_url.clone(), main_title.clone()));
            drop(slot);
            let thread = outgoing::MeetingLink::parse(&main_url.to_string()).map(|l| l.thread_id).unwrap_or_default();
            let held = json!({
                "title": main_title.to_string(), "url": main_url.to_string(), "thread": thread,
                "since": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
            })
            .to_string();
            let _ = qt.queue(move |mut this| {
                calling::set_call_held_meeting_json(QString::from(held.as_str()));
                calling::set_call_camera_on(false);
                calling::set_call_state(QString::default());
                // Teams joins the room as any meeting: its conversation, then the call.
                this.as_mut().rust_mut().move_audio.arm(audio_on);
                this.as_mut().start_meeting_join(&QString::from(url.as_str()), &QString::from(title.as_str()));
            });
        });
    }

    pub fn leave_held_meeting(self: Pin<&mut Self>) {
        calling::set_call_held_meeting_json(QString::default());
        held_main_compliance().clear();
        runtime().spawn(async {
            let held = call_slot().lock().await.held_main.take();
            if let Some((main, _, _)) = held {
                leave_moved_from(main).await;
            }
        });
    }

    pub fn leave_room(self: Pin<&mut Self>, resume: bool) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut slot = call_slot().lock().await;
            let room = slot.outgoing.take();
            let held = slot.held_main.take();
            // A participant's main meeting held under a refused room: its
            // breakout state comes back with it.
            let (breakout, breakout_room) = slot.held_breakout.take().unwrap_or_default();
            drop(slot);
            if let Some(room) = room {
                // The room's own end is that call's, not the main meeting's.
                let tag = room.call_tag().to_string();
                call_slot().lock().await.left_tags.push(tag);
                if let Err(e) = room.hang_up().await {
                    tracing::warn!("leaving the room: {}", short_error(&e));
                }
            }
            let Some((main, url, title)) = held else {
                let _ = qt.queue(|mut this| this.as_mut().end_call_ui());
                return;
            };
            if !resume {
                held_main_compliance().clear();
                if let Err(e) = main.hang_up().await {
                    tracing::warn!("leaving the meeting: {}", short_error(&e));
                }
                let _ = qt.queue(|mut this| {
                    calling::set_call_held_meeting_json(QString::default());
                    this.as_mut().end_call_ui();
                });
                return;
            }
            // The mute and the audio as the window shows them (the room's,
            // or the main meeting's if the room never came), set before
            // it's resumed, in the slot at once so a click reaches it.
            let (view, id, roster, reduced) = {
                let mut slot = call_slot().lock().await;
                as_window_shows(&main, true);
                tracing::info!(
                    muted = main.is_muted(),
                    audio_on = main.audio_on(),
                    "back in the main meeting"
                );
                let view = JoinedView::of(&main);
                let id = main.call_id().to_string();
                let roster = resume_roster_begin(&qt, &main);
                window_shows_audio(main.audio_on());
                let reduced = main.reduced_bots();
                slot.outgoing = Some(main);
                (view, id, roster, reduced)
            };
            // The window becomes the main meeting's again, then its people
            // and state (queued in that order).
            let _ = qt.queue(move |mut this| {
                if let Some(link) = outgoing::MeetingLink::parse(&url.to_string()) {
                    this.as_mut().reset_meeting_view(&link, &url, &title, true);
                }
                calling::set_call_held_meeting_json(QString::default());
                calling::set_call_breakout_json(QString::from(breakout.as_str()));
                calling::set_call_breakout_room_json(QString::from(breakout_room.as_str()));
                // Through "connecting" back to "connected", as a join goes
                // (the window takes up the meeting's own time again).
                calling::set_call_state(QString::from("connecting"));
            });
            roster.await;
            let _ = qt.queue(move |mut this| {
                this.as_mut().show_joined(view, false);
                this.as_mut().unmute_as_shown(id, false);
                // Its compliance recorders as they stand now (their
                // notice and the indicator come back with them).
                let kept = std::mem::take(&mut *held_main_compliance());
                calling::set_call_compliance_json(QString::from(kept.as_str()));
                // Recorders it named only in reduced form (while held
                // too): asked about now it's the call shown, the answer
                // filling only what its roster hasn't said (Codex).
                if !reduced.is_empty() {
                    let qt = this.qt_thread();
                    runtime()
                        .spawn(async move { fetch_compliance_of_call(&qt, reduced, None).await });
                }
            });
        });
    }

    pub fn current_meeting(self: Pin<&mut Self>) -> QString {
        let (url, title) = self.rust().last_join.clone();
        QString::from(
            json!({ "url": url.to_string(), "title": title.to_string() })
                .to_string()
                .as_str(),
        )
    }

    pub fn move_meeting(mut self: Pin<&mut Self>, join_url: &QString, title: &QString) {
        let (url, title) = (join_url.to_string(), title.to_string());
        // Where a failed move goes back to.
        let (from_url, from_title) = self.rust().last_join.clone();
        let undo = MoveUndo {
            url: from_url,
            title: from_title,
            breakout_json: calling::call_breakout_json().clone(),
            breakout_room_json: calling::call_breakout_room_json().clone(),
            compliance_json: calling::call_compliance_json().clone(),
        };
        self.as_mut().rust_mut().move_undo = Some(undo);
        let audio_on = calling::call_has_audio();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // As Teams moves between meetings (breakoutRoomParticipants-
            // Service moveToMeetingByIntent: only turnOffVideo, the source
            // call stays Connected; watched in Teams desktop 2026-11-17):
            // the one we leave turns its camera off but keeps its audio,
            // both ways, until the next one answers (join_meeting), and is
            // left then; if that fails, we stay in it. (An organizer's Join
            // over the main meeting holds it instead: join_room_holding_main.)
            let mut slot = call_slot().lock().await;
            if let Some(mut call) = slot.outgoing.take() {
                if call.camera_on() {
                    let _ = call.set_camera(false, None);
                }
                if let Some(st) = call.stats().await {
                    tracing::info!(
                        played = st.audio_samples_received,
                        sent = st.packets_sent,
                        held = call.is_held(),
                        "moving: the meeting we leave, audio so far"
                    );
                }
                if slot.left_calls.len() >= 16 {
                    slot.left_calls.remove(0);
                }
                slot.left_calls.push(call.call_id().to_string());
                if slot.left_tags.len() >= 16 {
                    slot.left_tags.remove(0);
                }
                slot.left_tags.push(call.call_tag().to_string());
                if let Some(earlier) = slot.moved_from.replace(call) {
                    runtime().spawn(leave_moved_from(earlier));
                }
            }
            drop(slot);
            tracing::info!("moving to another meeting");
            let _ = qt.queue(move |mut this| {
                calling::set_call_camera_on(false);
                calling::set_call_state(QString::default());
                // Teams joins as any meeting: the conversation, then the call.
                this.as_mut().rust_mut().move_audio.arm(audio_on);
                this.as_mut().start_meeting_join(
                    &QString::from(url.as_str()),
                    &QString::from(title.as_str()),
                );
            });
        });
    }

    pub fn open_lobby_chat(self: Pin<&mut Self>) {
        if !calling::call_lobby_thread().is_empty() {
            return;
        }
        let Some(link) = self.call_meeting_link() else {
            return;
        };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let (tenant, organizer) = (
                link.tenant_id.clone().unwrap_or_default(),
                link.organizer_id.clone().unwrap_or_default(),
            );
            let result = async {
                let client = TeamsClient::new().await?;
                api::meeting_options::lobby_chat_thread(
                    &client,
                    &tenant,
                    &organizer,
                    &link.thread_id,
                    &link.message_id,
                )
                .await
            }
            .await;
            match result {
                Ok(id) => {
                    tracing::info!("lobby chat thread ready");
                    let _ = qt
                        .queue(move |_| calling::set_call_lobby_thread(QString::from(id.as_str())));
                }
                Err(e) => tracing::warn!("lobby chat: {}", short_error(&e)),
            }
        });
    }

    pub fn load_meeting_controls(self: Pin<&mut Self>) {
        let Some(link) = self.call_meeting_link() else {
            return;
        };
        let qt = self.qt_thread();
        runtime().spawn(async move { load_controls(qt, link, Vec::new()).await });
    }

    pub fn set_meeting_option(self: Pin<&mut Self>, name: &QString, value_json: &QString) {
        let Some(link) = self.call_meeting_link() else {
            return;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&value_json.to_string()) else {
            return;
        };
        let qt = self.qt_thread();
        let name = name.to_string();
        runtime().spawn(async move { load_controls(qt, link, vec![(name, value)]).await });
    }

    pub fn set_meeting_options(self: Pin<&mut Self>, changes_json: &QString) {
        let Some(link) = self.call_meeting_link() else {
            return;
        };
        let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(&changes_json.to_string())
        else {
            return;
        };
        let changes: Vec<(String, serde_json::Value)> = map.into_iter().collect();
        if changes.is_empty() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move { load_controls(qt, link, changes).await });
    }

    pub fn rejoin_call(self: Pin<&mut Self>, thread: &QString, title: &QString) {
        let thread = thread.to_string();
        if !outgoing::is_group_chat(&thread) {
            self.rejoin_meeting();
            return;
        }
        if calling::call_state().to_string() == "ended" {
            calling::set_call_state(QString::default());
        }
        if !calling::call_state().is_empty() {
            return;
        }
        self.start_group_call(
            thread,
            title.clone(),
            Some(teams_cli::calling::signaling::GroupCallKind::Join),
        );
    }

    pub fn rejoin_meeting(mut self: Pin<&mut Self>) {
        let (url, title) = self.rust().last_join.clone();
        if url.is_empty() {
            return;
        }
        if calling::call_state().to_string() == "ended" {
            calling::set_call_state(QString::default());
        }
        self.as_mut().join_meeting(&url, &title);
    }

    pub fn join_meeting(mut self: Pin<&mut Self>, join_url: &QString, title: &QString) {
        // Not a move between meetings: nothing to go back to.
        if calling::call_state().is_empty() {
            self.as_mut().rust_mut().move_undo = None;
        }
        self.start_meeting_join(join_url, title);
    }

    /// Join a meeting: from the pre-join screen, or moving from another
    /// meeting (a breakout room, or back), with `move_undo` saying where we
    /// came from. Teams joins either way in its two steps (the
    /// conversation, then the call).
    pub(super) fn start_meeting_join(
        mut self: Pin<&mut Self>,
        join_url: &QString,
        title: &QString,
    ) {
        // (A pre-join's fresh join: its Cancel can stop it. Taken first, so
        // a join that goes no further doesn't leave it to the next one.)
        let prejoin_join = PREJOIN_FRESH_JOIN.swap(0, std::sync::atomic::Ordering::SeqCst);
        // (Likewise a move's audio: never left over for a later join.)
        let moving_audio = self.as_mut().rust_mut().move_audio.take();
        if !calling::call_state().is_empty() {
            return;
        }
        // A short link: a meeting known by its ID (Join with an ID while
        // the lobby holds us).
        let Some(link) = outgoing::MeetingLink::parse_join(&join_url.to_string()) else {
            core_status(QString::from(tr(
                "Looks like the meeting URL is incorrect. Please check the URL and try again.",
            )));
            return;
        };
        // Breakout rooms are the last meeting's (but a held main
        // meeting's rooms stay managed from its room).
        calling::set_call_breakout_json(QString::default());
        if calling::call_held_meeting_json().is_empty() {
            calling::set_call_breakout_all_json(QString::default());
        }
        calling::set_call_breakout_room_json(QString::default());
        calling::set_call_breakout_rooms_json(QString::default());
        // Its mute from its first frame, reachable from now: a move's is the
        // window's (kept), any other join's the pre-join's (muteOnJoin).
        let start_muted = if moving_audio.is_some() {
            calling::call_muted()
        } else {
            JOIN_MUTED.load(Ordering::SeqCst)
        };
        self.as_mut()
            .reset_meeting_view(&link, join_url, title, moving_audio.is_some());
        calling::set_call_muted(start_muted);
        let mute = begin_mute(start_muted);
        calling::set_call_state(QString::from("connecting"));
        tracing::info!(start_muted, "join meeting");
        let qt = self.qt_thread();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
        let mut placing_id = set_cancel_placing(cancel_tx);
        let mut call_tag = outgoing::new_call_tag();
        let undo = self.as_mut().rust_mut().move_undo.take();
        // A participant moving from the main meeting into one of its
        // rooms (not in a room now): Teams keeps the main meeting's
        // conversation once the room answers.
        let into_room = undo
            .as_ref()
            .is_some_and(|u| u.breakout_room_json.is_empty());
        let (target_url, target_title) = (join_url.clone(), title.clone());
        runtime().spawn(async move {
            // Into a room or back (a move, or an organizer's Join over the
            // held main meeting): the call carries the meeting's code, as
            // Teams' do; going back to the main meeting we kept, straight
            // into its conversation.
            let (kept, moving) = {
                let mut slot = call_slot().lock().await;
                let kept = if undo.as_ref().is_some_and(|u| !u.breakout_room_json.is_empty())
                    && slot.kept_main.as_ref().is_some_and(|k| k.link.thread_id == link.thread_id)
                {
                    slot.kept_main.take()
                } else {
                    None
                };
                (kept, undo.is_some() || slot.held_main.is_some())
            };
            let as_attendee = JOIN_AS_ATTENDEE.swap(false, std::sync::atomic::Ordering::SeqCst);
            if as_attendee {
                tracing::info!("joining as an attendee (Preview as Attendee)");
            }
            let without_audio = join_without_audio(
                JOIN_WITHOUT_AUDIO.swap(false, std::sync::atomic::Ordering::SeqCst),
                moving_audio,
            );
            // (A pre-join's answers to the meeting's checks, if it had any.)
            let answers = if undo.is_none() { take_prejoin_answers() } else { None };
            let how = outgoing::JoinHow {
                meeting_data_wait: moving.then_some(std::time::Duration::from_secs(2)),
                kept: kept.as_ref(),
                as_attendee,
                without_audio,
                answers: answers.as_ref(),
            };
            if kept.is_some() {
                tracing::info!("back to the main meeting through its kept conversation");
            }
            let mut result = teams_cli::calling::webrtc_audio::with_call_mute(
                mute.clone(),
                outgoing::join_meeting_with(&link, &call_tag, how, cancel_rx),
            )
            .await;
            // A participant's move whose meeting didn't take them (a room
            // that refuses them, 403 / 5745, or any other failure): Teams
            // tries once more (ECS enableRetryMoveOnTargetCallDisconnect,
            // on; watched in Teams desktop 2026-11-17), still in the
            // meeting it came from. Not an organizer's Join over the held
            // main meeting, and not a move we cancelled.
            let participant_move = undo.is_some() && call_slot().lock().await.held_main.is_none();
            if participant_move
                && let Err(e) = &result
                && e.to_string() != "Call cancelled"
            {
                tracing::info!("the move failed ({}); trying once more, as Teams does", short_error(e));
                {
                    let mut slot = call_slot().lock().await;
                    if slot.left_tags.len() >= 16 {
                        slot.left_tags.remove(0);
                    }
                    slot.left_tags.push(call_tag.clone());
                }
                call_tag = outgoing::new_call_tag();
                let (retry_tx, retry_rx) = tokio::sync::oneshot::channel();
                placing_id = set_cancel_placing(retry_tx);
                let how = outgoing::JoinHow { meeting_data_wait: how.meeting_data_wait, kept: kept.as_ref(), as_attendee: how.as_attendee, without_audio: how.without_audio, answers: answers.as_ref() };
                result = teams_cli::calling::webrtc_audio::with_call_mute(
                    mute.clone(),
                    outgoing::join_meeting_with(&link, &call_tag, how, retry_rx),
                )
                .await;
            }
            let mut slot = call_slot().lock().await;
            end_start(&mute);
            clear_cancel_placing(placing_id);
            // Not back after all: we keep the main meeting's conversation.
            if result.is_err()
                && let Some(k) = kept
            {
                slot.kept_main = Some(k);
            }
            match result {
                // The pre-join's Cancel came as the join completed: leave
                // it rather than show a call that was cancelled.
                // (Cancel already ended the call view.)
                Ok(call) if undo.is_none() && prejoin_stopped(prejoin_join) => {
                    drop(slot);
                    tracing::info!("join meeting: stopped; leaving the joined call");
                    if let Err(e) = call.hang_up().await {
                        tracing::warn!("leaving the stopped join: {}", short_error(&e));
                    }
                }
                Ok(call) => {
                    // A move's call: the mute and the audio as the window
                    // shows them now (a click meanwhile), before it's shown.
                    if moving_audio.is_some() {
                        as_window_shows(&call, false);
                    }
                    let view = JoinedView::of(&call);
                    let in_lobby = call.in_lobby();
                    let (has_audio, can_dtmf, can_video, can_share) = (view.has_audio, view.can_dtmf, view.can_video, view.can_share);
                    tracing::info!(has_audio, can_dtmf, can_video, can_share, in_lobby, "meeting joined");
                    // Back from a room into the main meeting's lobby: stay in
                    // the room until we're let in (Teams).
                    if in_lobby
                        && !into_room
                        && let Some(undo) = undo.as_ref()
                        && let Some(room) = slot.moved_from.take()
                    {
                        let (id, tag) = (room.call_id().to_string(), room.call_tag().to_string());
                        slot.left_calls.retain(|left| *left != id);
                        slot.left_tags.retain(|left| *left != tag);
                        as_window_shows(&room, true);
                        tracing::info!("back to the main meeting: held in its lobby; staying in the room until let in");
                        // (Its start is over; the window shows the room.)
                        settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
                        if let Some((old, _, _)) = slot.lobby_return.replace((call, target_url.clone(), target_title.clone())) {
                            runtime().spawn(leave_moved_from(old));
                        }
                        // In the slot again at once: a click reaches it.
                        let room_view = JoinedView::of(&room);
                        let room_id = room.call_id().to_string();
                        let roster = resume_roster_begin(&qt, &room);
                        window_shows_audio(room.audio_on());
                        slot.outgoing = Some(room);
                        drop(slot);
                        let back = undo.clone();
                        let _ = qt.queue(move |mut this| {
                            if let Some(link) = outgoing::MeetingLink::parse(&back.url.to_string()) {
                                this.as_mut().reset_meeting_view(&link, &back.url, &back.title, true);
                            }
                            calling::set_call_breakout_json(back.breakout_json.clone());
                            calling::set_call_breakout_room_json(back.breakout_room_json.clone());
                            // Its compliance recorders as they were
                            // (reset_meeting_view cleared them; Codex).
                            calling::set_call_compliance_json(back.compliance_json.clone());
                            calling::set_call_state(QString::from("connecting"));
                        });
                        roster.await;
                        let _ = qt.queue(move |mut this| {
                            this.as_mut().show_joined(room_view, false);
                            this.as_mut().unmute_as_shown(room_id, false);
                            this.as_mut().breakout_return_waiting();
                        });
                        return;
                    }
                    seed_roster(&qt, &call);
                    // Back in a meeting we had moved out of: its end is ours again.
                    let id = call.call_id().to_string();
                    let shown_id = id.clone();
                    slot.left_calls.retain(|left| *left != id);
                    let shown = settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
                    show_started_mute(&qt, shown);
                    window_shows_audio(call.audio_on());
                    slot.outgoing = Some(call);
                    // Moving between meetings: leave the last one now.
                    let moved_from = slot.moved_from.take();
                    drop(slot);
                    if let Some(earlier) = moved_from {
                        // Its audio went on while the next one connected.
                        if let Some(st) = earlier.stats().await {
                            tracing::info!(played = st.audio_samples_received, sent = st.packets_sent, held = earlier.is_held(), "moved: the meeting we leave, audio so far");
                        }
                        if into_room {
                            let main_url = undo.as_ref().map(|u| u.url.to_string()).unwrap_or_default();
                            runtime().spawn(leave_and_keep_main(earlier, main_url));
                        } else {
                            runtime().spawn(leave_moved_from(earlier));
                        }
                    }
                    spawn_call_stats_logger(qt.clone());
                    let _ = qt.queue(move |mut this| {
                        // Cancelled as it joined: Cancel hangs it up.
                        if prejoin_stopped(prejoin_join) {
                            return;
                        }
                        this.as_mut().show_joined(view, in_lobby);
                        // Answered (a move's, or any join): the meeting is
                        // told our mute; unmuted if the window is (with
                        // toggle_mute's checks).
                        this.as_mut().unmute_as_shown(shown_id, true);
                    });
                }
                Err(e) => {
                    let msg = short_error(&e);
                    tracing::info!("meeting join ended: {msg}");
                    // Whatever that call still sends (a late answer, which
                    // outgoing hangs up, or its end) isn't the meeting's
                    // we're in.
                    if slot.left_tags.len() >= 16 {
                        slot.left_tags.remove(0);
                    }
                    slot.left_tags.push(call_tag.clone());
                    let room_closed = e
                        .downcast_ref::<outgoing::CallEnded>()
                        .is_some_and(|end| end.not_allowed_in_breakout_room());
                    // Teams' retry screen for a room you can't join.
                    let (why_title, why_text) = if room_closed {
                        (
                            tr("You don't have access to this room"),
                            tr("The room isn't open yet, or you might have been assigned to a different one."),
                        )
                    } else {
                        (tr("Couldn't join the meeting"), msg.clone())
                    };
                    // The window's alert: Teams' sentence, or just the title.
                    let alert_text = if room_closed { why_text.clone() } else { String::new() };
                    // A room you can't join (Teams' NotAllowedToJoinBreakoutRoom,
                    // 403 / 5745): the room's window turns into Teams' retry
                    // screen (Dismiss only), and the meeting you came from
                    // stays on hold with Resume (Teams doesn't take you
                    // back by itself).
                    if room_closed && slot.held_main.is_some() {
                        drop(slot);
                        tracing::info!("the room couldn't be joined; its window shows the retry screen, the main meeting stays on hold");
                        let _ = qt.queue(move |mut this| {
                            calling::set_call_state(QString::default());
                            // The refusing room's own state (it is "closed") isn't ours.
                            calling::set_call_breakout_room_json(QString::default());
                            this.as_mut().room_join_refused();
                        });
                        return;
                    }
                    // An organizer's room joined over the held main
                    // meeting: that meeting goes on (QML resumes it).
                    if slot.held_main.is_some() {
                        drop(slot);
                        tracing::info!("the room couldn't be joined; back to the held main meeting");
                        let _ = qt.queue(move |mut this| {
                            core_status(QString::from(format!("{why_title}: {why_text}").as_str()));
                            this.as_mut().meeting_move_failed(QString::from(why_title.as_str()), QString::from(alert_text.as_str()));
                        });
                        return;
                    }
                    // Moving between meetings: stay in the one we were
                    // leaving, as Teams does (it leaves it only once the
                    // next one is connected).
                    if let Some(undo) = undo.filter(|_| slot.moved_from.is_some())
                        && let Some(earlier) = slot.moved_from.take()
                    {
                        as_window_shows(&earlier, true);
                        let (id, tag) = (earlier.call_id().to_string(), earlier.call_tag().to_string());
                        slot.left_calls.retain(|left| *left != id);
                        slot.left_tags.retain(|left| *left != tag);
                        // In the slot again at once: a click reaches it.
                        let view = JoinedView::of(&earlier);
                        let roster = resume_roster_begin(&qt, &earlier);
                        window_shows_audio(earlier.audio_on());
                        slot.outgoing = Some(earlier);
                        drop(slot);
                        // Teams shows nothing: the participant just stays
                        // in the meeting, in the same window (watched in
                        // Teams desktop 2026-11-17, a room refusing with
                        // 403 / 5745).
                        tracing::info!("the move failed; staying in the meeting we were leaving");
                        let back = undo.clone();
                        let _ = qt.queue(move |mut this| {
                            if let Some(link) = outgoing::MeetingLink::parse(&back.url.to_string()) {
                                this.as_mut().reset_meeting_view(&link, &back.url, &back.title, true);
                            }
                            calling::set_call_breakout_json(back.breakout_json.clone());
                            calling::set_call_breakout_room_json(back.breakout_room_json.clone());
                            // Its compliance recorders as they were
                            // (reset_meeting_view cleared them; Codex).
                            calling::set_call_compliance_json(back.compliance_json.clone());
                            calling::set_call_state(QString::from("connecting"));
                        });
                        roster.await;
                        let _ = qt.queue(move |mut this| {
                            this.as_mut().show_joined(view, false);
                            this.as_mut().unmute_as_shown(id, false);
                            tracing::debug!("not shown, as in Teams: {why_title}: {why_text}");
                            this.as_mut().meeting_move_failed(QString::default(), QString::default());
                        });
                        return;
                    }
                    let moved_from = slot.moved_from.take();
                    drop(slot);
                    if let Some(earlier) = moved_from {
                        runtime().spawn(leave_moved_from(earlier));
                    }
                    // The meeting is full (413, not the lobby's 5807):
                    // Teams' "This meeting is full" screen (TASK-0642).
                    let full = e
                        .downcast_ref::<outgoing::CallEnded>()
                        .is_some_and(|end| end.code == 413 && end.sub_code != 5807);
                    let _ = qt.queue(move |mut this| {
                        // Cancelled (Cancel ended the call view): no error.
                        if prejoin_stopped(prejoin_join) {
                            return;
                        }
                        if full {
                            tracing::info!("the meeting is full");
                            this.as_mut().end_call_ui();
                            calling::set_call_end_reason(QString::from("meetingFull"));
                            return;
                        }
                        core_status(QString::from(
                            tr("Couldn't join the meeting: %1").replace("%1", &msg).as_str(),
                        ));
                        this.as_mut().end_call_ui();
                    });
                }
            }
        });
    }

    pub fn leave_on_all_devices(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut asked = String::new();
            if let Some(Err(e)) = outgoing_request(|call| {
                asked = call.call_id().to_string();
                call.remove_my_other_devices_request()
            })
            .await
            {
                tracing::warn!("leave on all devices: {}", short_error(&e));
            }
            // Then leave that call, as Teams does: held for a waiting call
            // taken meanwhile, it's left where it is; shown, as Leave. (An
            // answered call has no other devices to remove: just Leave.)
            if !asked.is_empty() && call_waiting::leave_held(&mut *call_slot().lock().await, &asked)
            {
                return;
            }
            let _ = qt.queue(move |this| {
                let shown = this.rust().call_ids.placed.as_ref().map(|p| p.0.as_str());
                if asked.is_empty() || shown == Some(asked.as_str()) {
                    this.hang_up();
                }
            });
        });
    }

    pub fn hang_up(mut self: Pin<&mut Self>) {
        self.as_mut().end_call_ui();
        // The call being placed as Leave is pressed: its cancel is taken
        // now, so a call placed while this waits for the call slot keeps
        // its own.
        let placing = take_cancel_placing();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut slot = call_slot().lock().await;
            slot.superseded_untagged = false;
            slot.replaced_peer = None;
            slot.roster_legs.clear();
            // Leaving ends a consult too.
            slot.consult_state = Default::default();
            slot.consult_tag = None;
            if let Some(cancel) = slot.cancel_consult.take() {
                let _ = cancel.send(());
            }
            if let Some(consult) = slot.consult.take() {
                runtime().spawn(async move {
                    if let Err(e) = consult.hang_up().await {
                        tracing::warn!("consult hang up failed: {}", short_error(&e));
                    }
                });
            }
            if let Some(earlier) = slot.moved_from.take() {
                runtime().spawn(leave_moved_from(earlier));
            }
            if let Some((held, _, _)) = slot.held_main.take() {
                runtime().spawn(leave_moved_from(held));
            }
            // Leaving the room while the main meeting's lobby holds us:
            // that lobby is left too.
            if let Some((waiting, _, _)) = slot.lobby_return.take() {
                runtime().spawn(leave_moved_from(waiting));
            }
            // Leaving from a breakout room: nothing goes back to the main
            // meeting's kept conversation.
            if let Some(kept) = slot.kept_main.take() {
                runtime().spawn(async move {
                    if let Err(e) = kept.leave().await {
                        tracing::warn!("leaving the kept main conversation: {}", short_error(&e));
                    }
                });
            }
            // (Placed meanwhile, the send fails: it is hung up below.)
            if let Some(cancel) = placing
                && cancel.send(()).is_ok()
            {
                tracing::info!("outgoing call cancelled");
                return;
            }
            // Leaving a call answered over another (call waiting): the
            // held one comes back.
            let outgoing = slot.outgoing.take();
            let active = if outgoing.is_none() {
                slot.active.take()
            } else {
                None
            };
            // (A waiting group call's late callbacks are its own.)
            if slot.waiting_held.is_some() {
                slot.left_tags
                    .extend(
                        outgoing
                            .as_ref()
                            .map(|c| c.call_tag().to_string())
                            .or_else(|| {
                                active
                                    .as_ref()
                                    .and_then(|c| c.call_tag())
                                    .map(str::to_string)
                            }),
                    );
            }
            if (outgoing.is_some() || active.is_some()) && call_waiting::restore(&qt, &mut slot) {
                // The held call keeps the echo canceller.
                if let Some(c) = &outgoing {
                    c.supersede_media();
                }
                if let Some(c) = &active {
                    c.supersede_media();
                }
            }
            drop(slot);
            if let Some(call) = outgoing {
                if let Err(e) = call.hang_up().await {
                    tracing::warn!("hang up failed: {}", short_error(&e));
                }
                return;
            }
            let Some(call) = active else {
                return;
            };
            let result = async { CallAuth::load().await?.hang_up(call).await }.await;
            if let Err(e) = result {
                tracing::warn!("hang up failed: {}", short_error(&e));
            }
        });
    }

    pub fn mute_all(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        let generation = call_generation();
        runtime().spawn(async move {
            let Some(result) = outgoing_request(|call| call.mute_all_request()).await else {
                return;
            };
            match result {
                Ok(muted) if !muted.is_empty() => {
                    let _ = qt.queue(move |this| {
                        // Shown only in the meeting it was done in.
                        if call_generation() == generation {
                            this.show_server_muted(&muted)
                        }
                    });
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("mute all failed: {}", short_error(&e)),
            }
        });
    }

    /// The people a mute reply says the meeting muted show muted at once,
    /// as Teams marks them from the reply before the roster says so.
    pub(super) fn show_server_muted(mut self: Pin<&mut Self>, ids: &[String]) {
        let mut roster = std::mem::take(&mut self.as_mut().rust_mut().roster);
        let changed = teams_cli::calling::roster::mark_server_muted(&mut roster, ids);
        let json = changed.then(|| serde_json::to_string(&roster).unwrap_or_else(|_| "[]".into()));
        self.as_mut().rust_mut().roster = roster;
        if let Some(json) = json {
            tracing::info!(muted = ids.len(), "the meeting muted them");
            calling::set_call_roster_json(QString::from(json.as_str()));
        }
    }

    /// Show the meeting's lock and attendee restrictions; `notify` for a
    /// change while we're in it (Teams' locked / unlocked notice).
    /// The call window set for a meeting about to be joined (or resumed):
    /// its title, links and an empty roster.
    /// (`keep_mute`: a move's, or a meeting shown again: the mic stays as
    /// the window shows it, TASK-1131.)
    pub(super) fn reset_meeting_view(
        mut self: Pin<&mut Self>,
        link: &outgoing::MeetingLink,
        join_url: &QString,
        title: &QString,
        keep_mute: bool,
    ) {
        let title = if title.is_empty() {
            QString::from(tr("Meeting"))
        } else {
            title.clone()
        };
        self.as_mut().rust_mut().last_join = (join_url.clone(), title.clone());
        // The meeting left behind keeps its masking: its policy state goes
        // before its roster is cleared and the thread changes, so no mask is
        // made for it from an empty roster (Codex).
        reset_meeting_policy_state();
        calling::set_call_end_reason(QString::default());
        calling::set_call_peer(title);
        calling::set_call_peer_id(QString::default());
        self.as_mut().rust_mut().roster.clear();
        calling::set_call_roster_json(QString::from("[]"));
        calling::set_call_video_json(QString::from("{}"));
        calling::set_call_speaker_mri(QString::default());
        calling::set_call_speakers_json(QString::default());
        self.as_mut().rust_mut().hand_pending = None;
        self.as_mut().rust_mut().roster_hand = false;
        calling::set_call_speaking_json(QString::from("[]"));
        self.as_mut().rust_mut().active_signers.clear();
        calling::set_call_signing_json(QString::from("[]"));
        calling::set_call_muted_by_meeting(false);
        calling::set_call_share_mri(QString::default());
        self.as_mut().rust_mut().lobby_people.clear();
        calling::set_call_lobby_json(QString::from("[]"));
        calling::set_call_invite_url(QString::default());
        calling::set_call_thread_id(QString::from(link.thread_id.as_str()));
        self.as_mut().load_call_chat_members();
        calling::set_call_options_url(QString::from(
            link.options_url().unwrap_or_default().as_str(),
        ));
        calling::set_call_chat_url(QString::from(link.chat_url().as_str()));
        calling::set_call_meeting(true);
        calling::set_call_video_offered(false);
        if !keep_mute {
            calling::set_call_muted(false);
        }
        self.as_mut().rust_mut().attendance = Default::default();
        calling::set_call_scheduled(true);
        calling::set_call_adhoc_meeting(false);
        calling::set_call_group(false);
        calling::set_call_meeting_locked(false);
        calling::set_call_attendee_restrictions(0);
        calling::set_call_share_meeting(QString::default());
        calling::set_call_sharing_server_muted(false);
        calling::set_call_participant_renaming(false);
        calling::set_call_speaking_while_muted(false);
        calling::set_call_timer_json(QString::default());
        calling::set_call_ai_indicator(false);
        calling::set_call_ai_available(false);
        calling::set_call_copilot_only(false);
        calling::set_call_copilot_running(false);
        calling::set_call_ai_facilitator(false);
        calling::set_call_meet_now(false);
        calling::set_call_interpreter_json(QString::default());
        teams_cli::calling::ai_interpreter::set_listening(None);
        calling::set_call_ai_facilitator_voice(false);
        calling::set_call_ai_on(false);
        self.as_mut().show_processing(Default::default());
        self.as_mut().reset_recording_consent();
        calling::set_call_meeting_info_json(QString::default());
        calling::set_call_phone_json(QString::default());
        calling::set_call_event_json(QString::default());
        calling::set_call_stream_json(QString::default());
        stop_stream_proxy();
        calling::set_call_notes_url(QString::default());
        NOTES_OPEN.store(false, Ordering::Relaxed);
        calling::set_call_lobby_thread(QString::default());
        self.as_mut().show_transcript(Vec::new(), true);
        self.as_mut().reset_captions();
    }

    /// A call shown (again, or a move's answered) took the window's mute
    /// (`as_window_shows`), never an unmute: if the window shows the mic
    /// on and the call has it muted, it's unmuted here with toggle_mute's
    /// checks (not if the meeting muted us or the recording consent is
    /// asked: then the window shows it muted). `tell`: a new call, which
    /// tells the meeting our mute. Only for call `id`, and only if no mute
    /// click came meanwhile (TASK-1131).
    pub(super) fn unmute_as_shown(self: Pin<&mut Self>, id: String, tell: bool) {
        let consent = calling::call_recording_consent_required();
        let turn = MUTE_TURNS.load(Ordering::SeqCst);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let slot = call_slot().lock().await;
            let Some(call) = slot.outgoing.as_ref().filter(|c| c.call_id() == id) else {
                return;
            };
            if MUTE_TURNS.load(Ordering::SeqCst) != turn {
                return;
            }
            // The window's mute as it is now, under the slot's lock (a
            // click's task sets it there, before its window update).
            let step = as_shown_step(call.is_muted(), consent || call.is_server_muted(), tell);
            let publish = match step {
                AsShown::ShowMuted => {
                    // Decided here: mirrored under the lock, the window
                    // follows (queued while the slot is held).
                    window_shows_muted(true);
                    let _ = qt.queue(move |this| {
                        if MUTE_TURNS.load(Ordering::SeqCst) == turn
                            && shown_call_id(this.rust()).as_deref() == Some(id.as_str())
                        {
                            calling::set_call_muted_shown(true);
                        }
                    });
                    drop(slot);
                    return;
                }
                AsShown::Unmute => {
                    call.set_muted(false);
                    Some(call.publish_mute_request(false))
                }
                AsShown::Tell => Some(call.publish_mute_request(true)),
                AsShown::Nothing => None,
            };
            drop(slot);
            if let Some(p) = publish
                && let Err(e) = p.await
            {
                tracing::warn!("mute state: {}", short_error(&e));
            }
        });
    }

    /// The call window for a joined (or resumed) meeting.
    pub(super) fn show_joined(mut self: Pin<&mut Self>, v: JoinedView, in_lobby: bool) {
        // The meeting may have muted us as we joined (Mute all still in
        // force): Teams joins muted then.
        runtime().spawn(replay_early_rosters(self.qt_thread()));
        self.as_mut().adopt_meeting_chat(&v.thread);
        // Connected for the first time (not held in the lobby, not coming
        // back from hold): Teams unmutes and resurfaces the meeting's chat
        // (TASK-0894), unless the meeting has live chat.
        if !in_lobby && !v.resumed && !v.capability.live_chat {
            let chat = calling::call_thread_id().to_string();
            calling::wake_meeting_chat_on_join(if chat.is_empty() { &v.thread } else { &chat });
        }
        calling::set_call_invite_url(QString::from(v.invite.as_str()));
        calling::set_call_meet_now(v.meet_now);
        self.as_mut().show_capability(v.capability, false);
        if !v.resumed {
            runtime().spawn(interpreter_joined(self.qt_thread()));
        }
        self.as_mut().rust_mut().timer_skew_ms = 0;
        self.as_mut().show_timers(v.timers, false);
        self.as_mut().show_processing(v.processing);
        self.as_mut().show_recording_consent(v.recording_consent);
        self.as_mut().load_call_accessibility(true);
        calling::set_call_ai_indicator(v.ai_indicator);
        // (Mirrored by the task that stored the call, under the lock.)
        calling::set_call_has_audio_shown(v.has_audio);
        calling::set_call_can_dtmf(v.can_dtmf);
        calling::set_call_can_video(v.can_video);
        calling::set_call_can_share(v.can_share);
        calling::set_call_lobby_presenter(v.started);
        calling::set_call_phone_json(QString::from(v.phone.as_str()));
        calling::set_call_event_json(QString::from(v.event.as_str()));
        if let Some((choice, lobby)) = v.stream.clone() {
            // A town hall's attendee: the stream plays where the stage is;
            // its lobby is the event's welcome screen, not the meeting
            // lobby.
            calling::set_call_stream_json(QString::from(stream_json(lobby, "", "").as_str()));
            update_stream(choice, lobby, self.qt_thread());
            calling::set_call_state(QString::from("connected"));
            return;
        }
        // Joined after the rooms opened: our room is known from the join,
        // before the call shows as connected (where Teams starts from).
        if !v.breakout.is_empty() && calling::call_breakout_json().is_empty() {
            tracing::info!("the join assigns us a breakout room");
            calling::set_call_breakout_json(QString::from(v.breakout.as_str()));
        }
        runtime().spawn(load_dial_plan());
        // Held in the lobby: Teams keeps the pre-join screen until someone
        // admits us.
        calling::set_call_state(QString::from(if in_lobby { "lobby" } else { "connected" }));
    }

    pub(super) fn show_capability(
        mut self: Pin<&mut Self>,
        cap: teams_cli::calling::meeting_options::MeetingCapability,
        notify: bool,
    ) {
        if calling::call_meeting_locked() != cap.locked {
            calling::set_call_meeting_locked(cap.locked);
            if notify {
                let n = calling::call_lock_notices() + 1;
                calling::set_call_lock_notices(n);
            }
        }
        let bits = cap.attendee_restrictions as i32;
        if calling::call_attendee_restrictions() != bits {
            calling::set_call_attendee_restrictions(bits);
        }
        if calling::call_ai_available() != cap.copilot {
            calling::set_call_ai_available(cap.copilot);
        }
        if calling::call_copilot_only() != cap.copilot_only {
            calling::set_call_copilot_only(cap.copilot_only);
        }
        if calling::call_everyone_presents() != cap.everyone_presents {
            calling::set_call_everyone_presents(cap.everyone_presents);
        }
        // (Share's disabled rules, share_gate.)
        let share = QString::from(
            serde_json::to_string(&cap.share)
                .unwrap_or_default()
                .as_str(),
        );
        if calling::call_share_meeting() != share {
            calling::set_call_share_meeting(share);
        }
        if calling::call_participant_renaming() != cap.participant_renaming {
            calling::set_call_participant_renaming(cap.participant_renaming);
        }
        // (TASK-0642: as Teams reads the meeting's Allow reactions; one a
        // work account's meeting leaves out is off.)
        let reactions_off = !cap.reactions_allowed(teams_cli::calling::consumer::is_personal());
        if calling::call_reactions_off() != reactions_off {
            calling::set_call_reactions_off(reactions_off);
        }
        if calling::call_presenter_limited() != cap.presenter_capabilities_reduced {
            calling::set_call_presenter_limited(cap.presenter_capabilities_reduced);
        }
        if calling::call_identities_masked() != cap.mask_identities {
            calling::set_call_identities_masked(cap.mask_identities);
        }
        // The meeting's own capability says it doesn't hide names: what was
        // kept for its chat goes (a meeting that stopped hiding them), and
        // every view is published again without it (Codex).
        if !cap.mask_identities
            && calling::call_meeting()
            && identity_mask::unkeep(&calling::call_thread_id().to_string())
        {
            crate::backend::republish_people_views();
        }
        if calling::call_ai_facilitator() != cap.facilitator {
            calling::set_call_ai_facilitator(cap.facilitator);
            // Teams' meeting timer follows Facilitator at once: turned off,
            // its strip leaves the agenda for the ad-hoc timer.
            self.as_mut().refresh_timer_facilitator();
        }
        if calling::call_ai_facilitator_voice() != cap.facilitator_speech {
            calling::set_call_ai_facilitator_voice(cap.facilitator_speech);
        }
        self.as_mut().rust_mut().call_ai_facilitator_live_notes = cap.facilitator_live_notes;
    }

    /// Show what the meeting's call recorder does: AI is on while its
    /// transcript (or Copilot's) runs; the recording indicator names who
    /// started the recording and transcript.
    pub(super) fn show_processing(
        mut self: Pin<&mut Self>,
        p: teams_cli::calling::roster::Processing,
    ) {
        let on = p.transcript.is_some() || p.copilot;
        if calling::call_ai_on() != on {
            calling::set_call_ai_on(on);
        }
        if calling::call_copilot_running() != p.copilot {
            calling::set_call_copilot_running(p.copilot);
            if p.copilot {
                // Its notice links the privacy statement.
                self.as_mut().ensure_call_privacy_url();
            }
        }
        self.as_mut().rust_mut().processing = p;
        self.as_mut().show_recording_indicator();
        self.as_mut().publish_captions_if_started();
    }

    /// Someone's display name: from the roster, ours, or a lookup
    /// (people_names_json); "" if not known yet.
    /// `id`'s name as the call's views show it (TASK-0642: through the
    /// meeting's masking).
    pub(super) fn known_name(&self, id: &str) -> String {
        let name = self.known_name_unmasked(id);
        identity_mask::person_in_call(id, &name, "").1
    }

    fn known_name_unmasked(&self, id: &str) -> String {
        let id = id.to_ascii_lowercase();
        if let Some(n) = self
            .rust()
            .roster
            .iter()
            .find(|x| x.id == id)
            .map(|x| x.name.clone())
            .filter(|n| !n.is_empty())
        {
            return n;
        }
        if id == core_user_mri().to_ascii_lowercase() {
            return core_user_name();
        }
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(
            &core_people_names_json(),
        )
        .ok()
        .and_then(|m| {
            m.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&id))
                .and_then(|(_, v)| v.as_str().map(str::to_string))
        })
        .unwrap_or_default()
    }

    /// The recording indicator's state and tooltip, with the starters'
    /// names from the roster (or ours, or looked up).
    pub(super) fn show_recording_indicator(mut self: Pin<&mut Self>) {
        // Teams names the starters even once they've left: whoever isn't
        // in the roster is looked up (people_names_json).
        let p = self.rust().processing.clone();
        let unknown: Vec<String> = [p.recording.as_deref(), p.transcript.as_deref()]
            .into_iter()
            .flatten()
            .filter(|id| id.starts_with("8:") && self.known_name(id).is_empty())
            .map(str::to_string)
            .filter(|id| !self.rust().recording_names_asked.contains(id))
            .collect();
        if !unknown.is_empty() {
            self.as_mut()
                .rust_mut()
                .recording_names_asked
                .extend(unknown.iter().cloned());
            let json = QString::from(serde_json::to_string(&unknown).unwrap_or_default().as_str());
            with_core(|b| b.resolve_names(&json));
        }
        let tip = p.indicator_tooltip(|id| self.known_name(id));
        let state = QString::from(p.indicator_state());
        let tip = QString::from(tip.as_str());
        if calling::call_recording_state() != state {
            calling::set_call_recording_state(state);
        }
        if calling::call_recording_tip() != tip {
            calling::set_call_recording_tip(tip);
        }
        let waiting = QString::from(self.rust().processing.waiting_alert());
        if calling::call_recording_waiting() != waiting {
            calling::set_call_recording_waiting(waiting);
        }
        self.as_mut().refresh_recording_notice();
    }

    /// Teams' recording notice for what the recorder does and where we
    /// stand on consent (call_recording_notice).
    pub(super) fn refresh_recording_notice(mut self: Pin<&mut Self>) {
        use teams_cli::calling::recording_consent as rc;
        let p = self.rust().processing.clone();
        let key = rc::started_key(&p);
        if !key.is_empty() && calling::call_privacy_url().is_empty() {
            self.as_mut().ensure_call_privacy_url();
        }
        let me = core_user_mri().to_ascii_lowercase();
        // The tenant's privacy statement, else Teams' own (its recording
        // privacy link's default).
        let privacy = match calling::call_privacy_url().to_string() {
            u if u.is_empty() || u == api::directory::MICROSOFT_PRIVACY_STATEMENT => {
                rc::DEFAULT_PRIVACY_URL.to_string()
            }
            u => u,
        };
        let (mut details, consent) = self.rust().recording_consent;
        // Teams' AI archive wording is behind its ECS flag (off for the
        // test tenant on 2026-12-03: its notice said only "AI uses meeting
        // data to generate content.").
        details.ai_archive &= api::ecs::setting("calling", "enableCruxAiArchiveUFD")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let notice = rc::notice(
            &p,
            details,
            consent,
            &me,
            |id| self.known_name(id),
            &privacy,
        );
        let json = notice
            .map(|n| {
                serde_json::json!({ "key": key, "title": n.title, "text": n.text }).to_string()
            })
            .unwrap_or_default();
        let json = QString::from(json.as_str());
        if calling::call_recording_notice() != json {
            calling::set_call_recording_notice(json);
        }
    }

    /// What the meeting says of recording consent, and where we stand:
    /// while our agreement is needed and not given, Teams stops our camera
    /// and sharing and mutes us (ExplicitRecordingConsentMixin's
    /// _stopAVOutput).
    pub(super) fn show_recording_consent(
        mut self: Pin<&mut Self>,
        state: (
            teams_cli::calling::recording_consent::Details,
            teams_cli::calling::recording_consent::Consent,
        ),
    ) {
        self.as_mut().rust_mut().recording_consent = state;
        if calling::call_recording_consent_enabled() != state.0.enabled {
            calling::set_call_recording_consent_enabled(state.0.enabled);
        }
        let required = state.0.required(state.1);
        let was = calling::call_recording_consent_required();
        if required != was {
            tracing::info!(required, ?state, "recording consent");
            calling::set_call_recording_consent_required(required);
        }
        if required {
            // An unmute asked while the meeting muted us waits for the
            // meeting to let it; consent now comes first, so it goes.
            self.as_mut().rust_mut().unmute_pending = false;
        }
        if required && !was {
            if calling::call_camera_on() {
                self.as_mut().toggle_camera();
            }
            if calling::call_sharing() {
                self.as_mut().toggle_share();
            }
            if !calling::call_muted() {
                self.as_mut().toggle_mute();
            }
        }
        self.as_mut().refresh_recording_notice();
    }

    pub(super) fn reset_recording_consent(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().recording_consent = Default::default();
        self.as_mut().rust_mut().recording_names_asked.clear();
        calling::set_call_recording_consent_required(false);
        calling::set_call_recording_consent_enabled(false);
        calling::set_call_recording_notice(QString::default());
    }

    pub fn recording_consent(self: Pin<&mut Self>, agree: bool, action: &QString) {
        let action = action.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // The consent as the call that published it now stands; the
            // window shows it (and does what was asked) only while that
            // call is still the one shown (a waiting call may have been
            // taken meanwhile).
            let mut asked = String::new();
            let result = outgoing_op(|call| {
                asked = call.call_id().to_string();
                call.publish_recording_consent_op(agree)
            })
            .await
            .unwrap_or_else(|| Err(anyhow::anyhow!("No call")));
            let shown = move |this: &Pin<&mut qobject::CallBackend>| {
                this.rust().call_ids.placed.as_ref().map(|p| p.0.as_str()) == Some(asked.as_str())
            };
            let state = match result {
                Ok(state) => state,
                Err(e) => {
                    tracing::warn!("recording consent: {}", short_error(&e));
                    let _ = qt.queue(move |mut this| {
                        if shown(&this) {
                            this.as_mut().recording_consent_failed(agree)
                        }
                    });
                    return;
                }
            };
            // Then what we asked for: unmuting while the meeting still
            // holds its mute asks the meeting (its unmute link), which it
            // grants once we've agreed (measured 2026-12-03).
            let _ = qt.queue(move |mut this| {
                if !shown(&this) {
                    tracing::info!("recording consent: the call shown changed; nothing more done");
                    return;
                }
                this.as_mut().show_recording_consent(state);
                if !agree {
                    return;
                }
                match action.as_str() {
                    "mic" if calling::call_muted() => this.as_mut().toggle_mute(),
                    "camera" if !calling::call_camera_on() => this.as_mut().toggle_camera(),
                    a => {
                        if let Some(kind) = a.strip_prefix("share:") {
                            this.as_mut().start_share(&QString::from(kind));
                        } else if let Some(device) = a.strip_prefix("contentCamera:") {
                            this.as_mut().start_content_camera(&QString::from(device));
                        }
                    }
                }
            });
        });
    }

    pub fn meeting_action(self: Pin<&mut Self>, action: &QString) {
        let action = action.to_string();
        let link = self.call_meeting_link();
        let live_notes = self.rust().call_ai_facilitator_live_notes;
        let qt = self.qt_thread();
        let generation = call_generation();
        runtime().spawn(async move {
            // Teams' Turn on / Turn off Facilitator: the meeting's
            // Facilitator option first (organizers).
            if let ("facilitatorOn" | "facilitatorOff", Some(l)) = (action.as_str(), link.as_ref()) {
                let on = action == "facilitatorOn";
                let r = async {
                    let client = TeamsClient::new().await?;
                    api::meeting_options::set_facilitator(
                        &client,
                        l.tenant_id.as_deref().unwrap_or_default(),
                        l.organizer_id.as_deref().unwrap_or_default(),
                        &l.thread_id,
                        &l.message_id,
                        on,
                    )
                    .await
                }
                .await;
                match r {
                    Ok(v) => tracing::info!(on = v, "facilitator option saved"),
                    Err(e) => {
                        tracing::warn!("facilitator option: {}", short_error(&e));
                        let failed = action.clone();
                        let _ = qt.queue(move |this| this.meeting_action_failed(QString::from(failed.as_str())));
                        return;
                    }
                }
            }
            // Sent without the call slot; settings and states in the call's
            // queue.
            let result = match action.as_str() {
                // Off: Teams takes the Facilitator agent out of the call and
                // turns its settings off.
                "facilitatorOff" => {
                    // Both steps in the same meeting.
                    let mut asked = String::new();
                    let remove = call_slot().lock().await.outgoing.as_ref().and_then(|call| {
                        asked = call.call_id().to_string();
                        call.joined_roster()
                            .into_iter()
                            .find(|p| p.id.eq_ignore_ascii_case(teams_cli::calling::meeting_options::FACILITATOR_BOT))
                            .map(|bot| call.remove_request(&bot.id, "Facilitator"))
                    });
                    if let Some(remove) = remove
                        && let Err(e) = remove.await
                    {
                        tracing::warn!("removing Facilitator: {}", short_error(&e));
                    }
                    outgoing_op_in(&asked, |call| {
                        call.update_meeting_settings_op(serde_json::json!({
                            "groupCopilotDetails": { "enabled": false, "liveNotesEnabled": false, "speechEnabled": false }
                        }))
                    })
                    .await
                }
                // On: the option is enough; Facilitator needs the
                // transcript (the call window asks to start it).
                "facilitatorOn" => Some(Ok(())),
                "facilitatorVoiceOn" | "facilitatorVoiceOff" => {
                    outgoing_op(|call| {
                        call.update_meeting_settings_op(serde_json::json!({
                            "groupCopilotDetails": { "enabled": true, "liveNotesEnabled": live_notes, "speechEnabled": action == "facilitatorVoiceOn" }
                        }))
                    })
                    .await
                }
                "lock" | "unlock" => {
                    outgoing_op(|call| {
                        call.update_meeting_settings_op(serde_json::json!({ "lockMeeting": action == "lock" }))
                    })
                    .await
                }
                "lowerHands" => outgoing_op(|call| call.remove_state_for_everyone_op("raiseHands")).await,
                "stopSpotlights" => {
                    outgoing_op(|call| call.remove_state_for_everyone_op("spotlight")).await
                }
                _ => Some(Ok(())),
            };
            let Some(result) = result else {
                return;
            };
            if let Err(e) = result {
                tracing::warn!(action, "meeting action: {}", short_error(&e));
                // Teams: "Couldn't lock the meeting" with Try again.
                let failed = action.clone();
                let _ = qt.queue(move |this| {
                    // Shown in the meeting it was done in only.
                    if call_generation() == generation {
                        this.meeting_action_failed(QString::from(failed.as_str()))
                    }
                });
            }
        });
    }

    pub fn recorder_command(
        self: Pin<&mut Self>,
        command: &QString,
        language: &QString,
        audio_only: bool,
    ) {
        use teams_cli::calling::recorder::{Command, Meeting};
        let name = command.to_string();
        let transcribing = self.rust().processing.transcript.is_some();
        let cmd = match name.as_str() {
            "startTranscription" => Command::StartTranscription,
            "stopTranscription" => Command::StopTranscription,
            "startRecording" if transcribing => Command::StartRecordingOnly { audio_only },
            "startRecording" => Command::StartRecording { audio_only },
            "stopRecording" => Command::StopRecording,
            // Turn on Copilot for everyone (the meeting's Copilot "Only
            // during the meeting").
            "startCopilot" => Command::StartCopilot,
            "stopCopilot" => Command::StopCopilot,
            _ => return,
        };
        // The organizer as the roster names them (else us).
        let organizer = self
            .rust()
            .roster
            .iter()
            .find(|p| p.role.eq_ignore_ascii_case("organizer"))
            .map(|p| p.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(core_user_name);
        let language = language.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Some(info) = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .map(|c| c.meeting_info().unwrap_or_default())
            else {
                return;
            };
            let meeting = Meeting {
                title: info.title,
                ical_uid: info.ical_uid,
                organizer,
                spoken_language: language,
            };
            let result = match ensure_recorder(&meeting).await {
                Ok(()) => {
                    match outgoing_request(|call| call.recorder_command_request(cmd, &meeting))
                        .await
                    {
                        Some(r) => r,
                        None => return,
                    }
                }
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                tracing::warn!(command = %name, "recorder: {}", short_error(&e));
                let _ =
                    qt.queue(move |this| this.meeting_action_failed(QString::from(name.as_str())));
            }
        });
    }

    /// Add rows to the Transcript pane (`reset`: start over).
    pub(super) fn show_transcript(
        mut self: Pin<&mut Self>,
        rows: Vec<teams_cli::calling::transcript::Entry>,
        reset: bool,
    ) {
        if reset {
            self.as_mut().rust_mut().transcript.clear();
        }
        let now = teams_cli::clock::now_ms();
        teams_cli::calling::transcript::merge_live(
            &mut self.as_mut().rust_mut().transcript,
            rows,
            now,
        );
        let json = serde_json::to_string(&self.rust().transcript).unwrap_or_else(|_| "[]".into());
        if *calling::raw_transcript() != json {
            calling::set_call_transcript_json(QString::from(json.as_str()));
        }
    }

    /// The captions window's list: captions and ended RTT lines in time
    /// order, then the RTT lines being typed (yours last).
    pub(super) fn publish_captions(self: Pin<&mut Self>) {
        let me = core_user_mri();
        let mut rows = self.rust().captions.clone();
        rows.extend(teams_cli::calling::rtt::typing_order(
            &self.rust().rtt_typing,
            &me,
        ));
        let json = serde_json::to_string(&rows).unwrap_or_else(|_| "[]".into());
        if *calling::raw_captions() != json {
            calling::set_call_captions_json(QString::from(json.as_str()));
        }
    }

    /// Forget the last call's captions (a new call starts without them).
    pub(super) fn reset_captions(mut self: Pin<&mut Self>) {
        // A new call starts with notifications allowed.
        calling::set_call_notifications_muted(false);
        calling::set_call_chat_bubbles_suppressed(false);
        self.as_mut().rust_mut().captions.clear();
        self.as_mut().rust_mut().captions_published = false;
        self.as_mut().rust_mut().rtt_lines.clear();
        self.as_mut().rust_mut().rtt_typing.clear();
        self.as_mut().rust_mut().rtt_box.clear();
        calling::set_call_rtt_on(false);
        calling::set_call_rtt_initiator(false);
        calling::set_call_captions_json(QString::from("[]"));
        calling::set_call_captions_on(false);
        // The last meeting's spoken-language check doesn't carry over.
        calling::set_call_language_mismatch(QString::default());
    }

    pub(super) fn show_timers(
        mut self: Pin<&mut Self>,
        t: teams_cli::calling::meeting_timer::Timers,
        live: bool,
    ) {
        self.as_mut().rust_mut().agenda_seen = t.agenda.clone();
        let json = serde_json::json!({
            "adhoc": t.adhoc.0,
            "lastEditMs": t.adhoc.last_edit_ms(),
            "totalMs": t.adhoc.total_ms(),
            "agenda": t.agenda.0,
            "agendaLastEditMs": t.agenda.last_edit_ms(),
            "agendaTotalMs": t.agenda.total_ms(),
            "addAvailable": teams_cli::calling::agenda::add_available(t.agenda.0["sections"].as_array().map(Vec::as_slice).unwrap_or_default()),
            "skewMs": self.rust().timer_skew_ms,
            "sequence": t.sequence,
            "live": live,
            "facilitator": self.timer_facilitator(),
        });
        calling::set_call_timer_json(QString::from(json.to_string().as_str()));
    }

    /// Facilitator as the meeting timer sees it (Teams' `isFacilitatorOn`).
    pub(super) fn timer_facilitator(&self) -> bool {
        let cap = teams_cli::calling::meeting_options::MeetingCapability {
            facilitator: calling::call_ai_facilitator(),
            ..Default::default()
        };
        teams_cli::calling::meeting_options::facilitator_on(
            &cap,
            calling::call_meet_now(),
            teams_cli::calling::meeting_options::meet_now_agenda_disabled(),
        )
    }

    /// The timer strip's Facilitator flag after Facilitator was turned on
    /// or off (the timers themselves unchanged).
    pub(super) fn refresh_timer_facilitator(self: Pin<&mut Self>) {
        let on = self.timer_facilitator();
        let text = calling::call_timer_json().to_string();
        let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&text) else {
            return;
        };
        if v.get("facilitator").and_then(|f| f.as_bool()) == Some(on) {
            return;
        }
        tracing::info!(on, "meeting timer: Facilitator changed");
        v["facilitator"] = serde_json::json!(on);
        calling::set_call_timer_json(QString::from(v.to_string().as_str()));
    }

    pub fn meeting_timer(self: Pin<&mut Self>, action: &QString, arg: i32) {
        let action = action.to_string();
        let skew = self.rust().timer_skew_ms;
        runtime().spawn(async move {
            let slot = call_slot().lock().await;
            let Some(call) = slot.outgoing.as_ref() else {
                return;
            };
            let now = teams_cli::clock::now_ms();
            let t = &call.timers().adhoc;
            let next = match action.as_str() {
                "start" => t.start(),
                "pause" => t.pause(),
                "resume" => t.resume(),
                "reset" => t.reset(),
                "cancel" => t.cancel(),
                "cancelOverTime" => t.cancel_over_time(),
                "startWith" => {
                    t.start_with(i64::from(arg).clamp(0, teams_cli::calling::meeting_timer::MAX_MS))
                }
                "add" => t.add_minutes(i64::from(arg), now, skew),
                other => {
                    tracing::warn!(other, "meeting timer: unknown action");
                    return;
                }
            };
            let request = call.publish_timer_request(&next);
            drop(slot);
            if let Err(e) = request.await {
                tracing::warn!("meeting timer: {}", short_error(&e));
            }
        });
    }

    pub fn call_health_refresh(self: Pin<&mut Self>) {
        let state = teams_cli::calling::call_health::MediaState {
            microphone: !calling::call_muted() && calling::call_has_audio(),
            camera: calling::call_camera_on(),
            sharing: calling::call_sharing(),
            watching_share: !calling::call_share_mri().is_empty(),
        };
        // In English: the values go into the report sent to GitHub.
        let report = teams_cli::i18n::in_english(|| {
            health_sampler()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .report(&teams_cli::calling::call_health::current(), &state)
        });
        let json = serde_json::json!({ "values": report.values }).to_string();
        if calling::call_health_json().to_string() != json {
            calling::set_call_health_json(QString::from(json.as_str()));
        }
    }

    /// RTT turns on for this call: by you, or with someone's first words.
    /// The captions window opens on its card.
    pub(super) fn turn_rtt_on(mut self: Pin<&mut Self>, initiator: bool) {
        if calling::call_rtt_on() {
            return;
        }
        tracing::info!(initiator, "real-time text on");
        calling::set_call_rtt_initiator(initiator);
        calling::set_call_rtt_on(true);
        let now = teams_cli::clock::now_ms();
        teams_cli::calling::transcript::merge_captions(
            &mut self.as_mut().rust_mut().captions,
            vec![teams_cli::calling::rtt::intro(now)],
            now,
        );
        self.as_mut().publish_captions();
        self.ensure_call_privacy_url();
    }

    /// The organization's privacy statement for the call's notices (RTT,
    /// Copilot alone), as Teams links them; Microsoft's when the tenant
    /// names none.
    pub(super) fn ensure_call_privacy_url(self: Pin<&mut Self>) {
        if !calling::call_privacy_url().is_empty() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let url = match TeamsClient::new().await {
                Ok(client) => api::directory::privacy_statement_url(&client).await,
                Err(_) => api::directory::MICROSOFT_PRIVACY_STATEMENT.to_string(),
            };
            let _ = qt.queue(move |mut this| {
                calling::set_call_privacy_url(QString::from(url.as_str()));
                this.as_mut().refresh_recording_notice();
            });
        });
    }

    pub fn start_rtt(self: Pin<&mut Self>) {
        self.turn_rtt_on(true);
    }

    /// Show RTT lines as they changed.
    pub(super) fn show_rtt(
        mut self: Pin<&mut Self>,
        updates: Vec<teams_cli::calling::rtt::Update>,
    ) {
        if updates.is_empty() {
            return;
        }
        let now = teams_cli::clock::now_ms();
        let mut typing = std::mem::take(&mut self.as_mut().rust_mut().rtt_typing);
        let mut window = std::mem::take(&mut self.as_mut().rust_mut().captions);
        for u in &updates {
            teams_cli::calling::rtt::show(u, &mut typing, &mut window, now);
        }
        self.as_mut().rust_mut().rtt_typing = typing;
        self.as_mut().rust_mut().captions = window;
        self.publish_captions();
    }

    /// Send our RTT chunk and show it as typed (Teams shows its own at
    /// once rather than as it comes back).
    pub(super) fn send_rtt_chunk(mut self: Pin<&mut Self>, chunk: String) {
        let me = core_user_mri();
        let name = core_user_name();
        let now = teams_cli::clock::now_ms();
        let updates =
            self.as_mut()
                .rust_mut()
                .rtt_lines
                .receive(OWN_RTT_SOURCE, &me, &name, &chunk, now);
        self.as_mut().show_rtt(updates);
        let _ = rtt_outbox().send(chunk);
    }

    pub fn rtt_input(mut self: Pin<&mut Self>, text: &QString) -> bool {
        self.as_mut().rust_mut().rtt_box.changed(&text.to_string())
    }

    pub fn rtt_flush(mut self: Pin<&mut Self>) -> bool {
        if !calling::call_rtt_on() {
            return false;
        }
        match self.as_mut().rust_mut().rtt_box.flush() {
            Some(chunk) => {
                self.send_rtt_chunk(chunk);
                true
            }
            None => false,
        }
    }

    pub fn rtt_commit(mut self: Pin<&mut Self>, manual: bool) -> bool {
        match self.as_mut().rust_mut().rtt_box.commit(manual) {
            Ok(Some(chunk)) if calling::call_rtt_on() => {
                self.send_rtt_chunk(chunk);
                true
            }
            Ok(_) => true,
            Err(teams_cli::calling::rtt::OnlySpaces) => false,
        }
    }

    pub fn set_captions(mut self: Pin<&mut Self>, on: bool) {
        if calling::call_captions_on() == on {
            return;
        }
        calling::set_call_captions_on(on);
        let running = self.rust().processing.captions;
        if !on {
            // RTT's lines stay in the window.
            self.as_mut().rust_mut().captions.retain(|e| {
                matches!(
                    e.kind,
                    teams_cli::calling::transcript::Kind::RealTimeText
                        | teams_cli::calling::transcript::Kind::RealTimeTextIntro
                )
            });
            self.as_mut().publish_captions();
        }
        let was_published = self.rust().captions_published;
        let language = calling::call_captions_language().to_string();
        let organizer = self
            .rust()
            .roster
            .iter()
            .find(|p| p.role.eq_ignore_ascii_case("organizer"))
            .map(|p| p.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(core_user_name);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = if !on {
                // Teams sends no stop: the recorder stops captions once no
                // endpoint wants them.
                if was_published {
                    captions_pref(false).await
                } else {
                    Ok(())
                }
            } else if running {
                if !call_has_captions().await {
                    return;
                }
                captions_pref(true).await
            } else {
                let (title, ical_uid) = captions_meeting_info().await;
                let meeting = teams_cli::calling::recorder::Meeting {
                    title,
                    ical_uid,
                    organizer,
                    spoken_language: if language.is_empty() {
                        "en-us".into()
                    } else {
                        language
                    },
                };
                match ensure_recorder(&meeting).await {
                    Ok(()) => {
                        captions_command(
                            teams_cli::calling::recorder::Command::StartCaptions,
                            &meeting,
                        )
                        .await
                    }
                    Err(e) => Err(e),
                }
            };
            let published = on && running;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => this.as_mut().rust_mut().captions_published = published,
                Err(e) => {
                    tracing::warn!(on, "captions: {}", short_error(&e));
                    if on {
                        calling::set_call_captions_on(false);
                        this.meeting_action_failed(QString::from("startCaptions"));
                    }
                }
            });
        });
    }

    /// Once the recorder runs captions for a meeting where we turned them
    /// on, say so in our endpoint metadata (Teams' setStatus(started)).
    pub(super) fn publish_captions_if_started(mut self: Pin<&mut Self>) {
        if !(calling::call_captions_on()
            && self.rust().processing.captions
            && !self.rust().captions_published)
        {
            return;
        }
        self.as_mut().rust_mut().captions_published = true;
        runtime().spawn(async move {
            if let Err(e) = captions_pref(true).await {
                tracing::warn!("captions metadata: {}", short_error(&e));
            }
        });
    }

    pub fn set_captions_language(self: Pin<&mut Self>, language: &QString) {
        let language = language.to_string();
        calling::set_call_captions_language(QString::from(language.as_str()));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            if !call_has_captions().await {
                return;
            }
            let meeting = teams_cli::calling::recorder::Meeting {
                spoken_language: language,
                ..Default::default()
            };
            let result = captions_command(
                teams_cli::calling::recorder::Command::SetCaptionsLanguage,
                &meeting,
            )
            .await;
            if let Err(e) = result {
                tracing::warn!("captions language: {}", short_error(&e));
                let _ = qt
                    .queue(|this| this.meeting_action_failed(QString::from("setCaptionsLanguage")));
            }
        });
    }

    pub fn update_call_accessibility(self: Pin<&mut Self>, patch: &QString) {
        let Ok(patch) = serde_json::from_str::<serde_json::Value>(&patch.to_string()) else {
            return;
        };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::preferences::update_call_accessibility_settings(&client, &patch).await
            }
            .await;
            match result {
                Ok(all) => {
                    let json = all.to_string();
                    let _ = qt.queue(move |_| {
                        calling::set_call_accessibility_json(QString::from(json.as_str()))
                    });
                }
                Err(e) => tracing::warn!("accessibility settings: {}", short_error(&e)),
            }
        });
    }

    /// Read the calling accessibility settings; with "Always turn on
    /// captions" set, turn captions on once the meeting is joined.
    pub(super) fn load_call_accessibility(self: Pin<&mut Self>, start_captions: bool) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::preferences::call_accessibility_settings(&client).await
            }
            .await;
            let all = match result {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("accessibility settings: {}", short_error(&e));
                    api::preferences::call_accessibility_defaults()
                }
            };
            let auto = all
                .get("startCaptionsAutomatically")
                .and_then(|v| v.as_bool())
                == Some(true);
            let json = all.to_string();
            let _ = qt.queue(move |this| {
                calling::set_call_accessibility_json(QString::from(json.as_str()));
                if start_captions && auto {
                    tracing::info!("captions: always on");
                    this.set_captions(true);
                }
            });
        });
    }

    pub fn load_transcript(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // The meeting asked: its history isn't shown in another one
            // joined while the request was out.
            let mut asked = String::new();
            let Some(result) = outgoing_request(|call| {
                asked = call.call_id().to_string();
                call.transcript_history_request()
            })
            .await
            else {
                return;
            };
            match result {
                Ok(rows) => {
                    tracing::info!(rows = rows.len(), "transcript history");
                    let _ = qt.queue(move |this| {
                        let current = this.rust().call_ids.placed.as_ref().map(|p| p.0.as_str());
                        if current != Some(asked.as_str()) {
                            tracing::info!("transcript history: the meeting changed; not shown");
                            return;
                        }
                        this.show_transcript(rows, false)
                    });
                }
                Err(e) => tracing::warn!("transcript history: {}", short_error(&e)),
            }
        });
    }

    pub fn load_meeting_info(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            use teams_cli::calling::meeting_info as mi;
            let Some((info, dial)) = call_slot().lock().await.outgoing.as_ref().and_then(|c| {
                c.meeting_info()
                    .map(|i| (i, c.dial_in().map(|d| d.to_json())))
            }) else {
                return;
            };
            let event = if info.ical_uid.is_empty() {
                None
            } else {
                match async {
                    let client = TeamsClient::new().await?;
                    api::calendar::event_by_ical_uid(&client, &info.ical_uid).await
                }
                .await
                {
                    Ok(e) => e,
                    Err(e) => {
                        tracing::warn!("meeting info: {}", short_error(&e));
                        None
                    }
                }
            };
            let tz = teams_cli::clock::local_zone();
            let hours = match (info.start, info.end) {
                (Some(s), Some(e)) => mi::hours_text(s, e, &tz),
                _ => None,
            };
            let schedule = match (info.start, info.end) {
                (Some(s), Some(e)) => event
                    .as_ref()
                    .and_then(|ev| ev.recurrence.as_ref())
                    .and_then(|r| mi::recurrence_text(r, s, &tz))
                    .or_else(|| Some(mi::single_schedule_text(s, e, &tz))),
                _ => None,
            };
            let body = event
                .as_ref()
                .map(|e| e.body_html.clone())
                .unwrap_or_default();
            let copy = mi::copy_join_info(&body, &info.join_url);
            // "Nov 6, 3:00 PM", as the report dialog's meeting card shows it.
            let start_text = info
                .start
                .map(|t| {
                    let t = t.to_zoned_datetime(tz.clone());
                    format!(
                        "{}, {}",
                        teams_cli::clock::format(&t, "%b %-d"),
                        api::regional::short_time(&t)
                    )
                })
                .unwrap_or_default();
            let json = serde_json::json!({
                "title": info.title,
                // The scheduled times (the pre-join screen's date line while
                // we wait in the lobby).
                "start": info.start.map(teams_cli::clock::rfc3339).unwrap_or_default(),
                "end": info.end.map(teams_cli::clock::rfc3339).unwrap_or_default(),
                "startText": start_text,
                "hours": hours.unwrap_or_default(),
                "schedule": schedule.unwrap_or_default(),
                "location": info.location,
                "body": mi::body_for_display(&body),
                "canCopy": !copy.0.is_empty(),
                // Teams' dial-in block (the meeting's pstnDetails).
                "dial": dial,
            })
            .to_string();
            tracing::info!(
                has_event = event.is_some(),
                body = body.len(),
                "meeting info loaded"
            );
            let _ = qt.queue(move |mut this| {
                this.as_mut().rust_mut().meeting_join_info = copy;
                calling::set_call_meeting_info_json(QString::from(json.as_str()));
            });
        });
    }

    /// Teams' People pane, as it opens: the meeting's invitees from your
    /// calendar's event (useInvitedUsersFromCallingCalendar: each address
    /// resolved to a Teams user by mail, those without one left out, the
    /// organizer marked "Organizer") and, in a channel meeting, the
    /// channel's five most recent contributors (its Suggestions:
    /// membersConnection RECENT_CONTRIBUTORS, `first` 5).
    pub fn load_roster_extras(self: Pin<&mut Self>) {
        let thread = calling::call_thread_id().to_string();
        if thread.is_empty() || !calling::call_meeting() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let ical = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .and_then(|c| c.meeting_info())
                .map(|i| i.ical_uid)
                .unwrap_or_default();
            let client = match TeamsClient::new().await {
                Ok(c) => c,
                Err(e) => {
                    tracing::info!("roster extras: {}", short_error(&e));
                    return;
                }
            };
            let invited = async {
                if ical.is_empty() {
                    return Ok(Vec::new());
                }
                let Some((organizer, attendees)) =
                    api::calendar::meeting_invitees(&client, &ical).await?
                else {
                    return Ok(Vec::new());
                };
                let list = teams_cli::calling::roster::invitee_list(&organizer, attendees);
                let emails: Vec<String> = list.iter().map(|a| a.address.clone()).collect();
                let users = api::rooms::resolve(&client, &emails).await?;
                anyhow::Ok(teams_cli::calling::roster::invitees_json(&list, &users))
            };
            let suggestions = async {
                if !thread.ends_with("@thread.tacv2") && !thread.ends_with("@thread.skype") {
                    return Ok(Vec::new());
                }
                let people = api::channels::channel_people_first(&client, &thread, 5).await?;
                anyhow::Ok(
                    people
                        .into_iter()
                        .map(|(id, name)| serde_json::json!({ "id": id, "name": name }))
                        .collect::<Vec<_>>(),
                )
            };
            let (invited, suggestions) = tokio::join!(invited, suggestions);
            let mut invited = invited.unwrap_or_else(|e| {
                tracing::info!("roster invitees: {}", short_error(&e));
                Vec::new()
            });
            let mut suggestions = suggestions.unwrap_or_else(|e| {
                tracing::info!("roster suggestions: {}", short_error(&e));
                Vec::new()
            });
            // Their presence on their pictures, as Teams' rows show it.
            let mris: Vec<String> = invited
                .iter()
                .chain(suggestions.iter())
                .filter_map(|u| u["id"].as_str().map(str::to_string))
                .collect();
            if !mris.is_empty() {
                let presence = teams_cli::api::presence::get_presences(
                    &teams_cli::auth::token_hosts::http_client(),
                    &mris,
                )
                .await
                .unwrap_or_default();
                for u in invited.iter_mut().chain(suggestions.iter_mut()) {
                    if let Some(p) = presence.iter().find(|p| {
                        u["id"]
                            .as_str()
                            .is_some_and(|i| p.mri.eq_ignore_ascii_case(i))
                    }) {
                        u["presence"] = serde_json::json!(p.availability);
                    }
                }
            }
            tracing::info!(
                invited = invited.len(),
                suggestions = suggestions.len(),
                "roster extras"
            );
            let json =
                serde_json::json!({ "thread": thread, "invited": invited, "suggestions": suggestions })
                    .to_string();
            let _ = qt.queue(move |_| {
                if calling::call_thread_id().to_string() == thread {
                    calling::set_call_roster_extras_json(QString::from(json.as_str()));
                }
            });
        });
    }

    pub fn copy_meeting_join_info(self: Pin<&mut Self>) {
        let (html, text) = self.rust().meeting_join_info.clone();
        if let (Ok(t), Ok(h)) = (std::ffi::CString::new(text), std::ffi::CString::new(html)) {
            // SAFETY: two NUL-terminated strings, copied by Qt before returning.
            unsafe { ost_set_clipboard(t.as_ptr(), h.as_ptr()) };
        }
    }

    pub fn phone_number_check(&self, text: &QString) -> QString {
        let text = text.to_string();
        let plan = dial_plan();
        QString::from(
            serde_json::json!({ "enabled": plan.can_call(&text), "display": plan.display(&text) })
                .to_string()
                .as_str(),
        )
    }

    pub fn call_me_back(self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        let plan = dial_plan();
        if !plan.can_call(&text) {
            return;
        }
        let shown = plan.display(&text);
        let mri = plan.phone_mri(&text);
        if let Ok(mut n) = PHONE_NUMBER.lock() {
            *n = shown.clone();
        }
        let qt = self.qt_thread();
        let generation = call_generation();
        runtime().spawn(async move {
            let connecting = {
                let mut slot = call_slot().lock().await;
                let Some(call) = slot.outgoing.as_mut() else { return };
                phone_json(call, "connecting", &shown, "")
            };
            let _ = qt.queue(move |_| calling::set_call_phone_json(QString::from(connecting.as_str())));
            // In the call's queue, sent without the call slot.
            let Some(called) = outgoing_op(|call| call.call_me_back_op(&mri)).await else {
                return;
            };
            match called {
                Ok(()) => {
                    // Teams gives the call 120 s to connect.
                    let qt2 = qt.clone();
                    let shown2 = shown.clone();
                    runtime().spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(120)).await;
                        let mut slot = call_slot().lock().await;
                        let Some(call) = slot.outgoing.as_mut() else { return };
                        if call.call_me_pending().is_some() {
                            call.cancel_call_me();
                            tracing::info!("call me timed out");
                            let json = phone_json(call, "failed", &shown2, &tr("We could not complete the call. The user is unavailable at the moment."));
                            let _ = qt2.queue(move |_| calling::set_call_phone_json(QString::from(json.as_str())));
                        }
                    });
                }
                Err(e) => {
                    tracing::warn!("call me: {}", short_error(&e));
                    let mut slot = call_slot().lock().await;
                    // Shown only in the meeting it was asked in.
                    if call_generation() != generation {
                        return;
                    }
                    let Some(call) = slot.outgoing.as_mut() else { return };
                    let json = phone_json(call, "failed", &shown, &tr("We could not complete the call. The user is unavailable at the moment."));
                    let _ = qt.queue(move |_| {
                        if call_generation() == generation {
                            calling::set_call_phone_json(QString::from(json.as_str()))
                        }
                    });
                }
            }
        });
    }

    pub fn disconnect_phone_audio(self: Pin<&mut Self>) {
        let phone: serde_json::Value =
            serde_json::from_str(&calling::call_phone_json().to_string()).unwrap_or_default();
        let mri = self.rust().phone_mri.clone();
        let qt = self.qt_thread();
        let generation = call_generation();
        runtime().spawn(async move {
            // The meeting whose phone is disconnected: its phone state is
            // shown only while it's still the one shown.
            let (remove, asked) = {
                let slot = call_slot().lock().await;
                let Some(call) = slot.outgoing.as_ref() else {
                    return;
                };
                let remove = (!mri.is_empty())
                    .then(|| call.remove_request(&mri, phone["number"].as_str().unwrap_or("")));
                (remove, call.call_id().to_string())
            };
            if let Some(remove) = remove
                && let Err(e) = remove.await
            {
                tracing::warn!("disconnecting the phone: {}", short_error(&e));
            }
            tracing::info!("phone audio disconnected");
            let Some(json) = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .filter(|call| call.call_id() == asked)
                .map(|call| phone_json(call, "", "", ""))
            else {
                return;
            };
            let _ = qt.queue(move |mut this| {
                if call_generation() != generation {
                    return;
                }
                this.as_mut().rust_mut().phone_mri.clear();
                calling::set_call_phone_json(QString::from(json.as_str()));
            });
        });
    }

    pub fn fetch_prejoin_captcha(self: Pin<&mut Self>, kind: &QString) {
        use teams_cli::calling::join_checks::{CaptchaKind, fetch_captcha_signed_in};
        let kind = if kind.to_string() == "Audio" {
            CaptchaKind::Audio
        } else {
            CaptchaKind::Visual
        };
        calling::set_prejoin_captcha_json(QString::from(
            serde_json::json!({ "loading": true, "kind": kind.as_str() })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        // Only the newest request's answer counts (Refresh or a switch of
        // type while one is pending).
        let request = CAPTCHA_REQUESTS.fetch_add(1, Ordering::SeqCst) + 1;
        let current = move || CAPTCHA_REQUESTS.load(Ordering::SeqCst) == request;
        // (Teams' X-Client-UI-Language: its locale, English when untranslated.)
        let language = Some(teams_cli::i18n::locale())
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "en-US".to_string());
        runtime().spawn(async move {
            let fetched = fetch_captcha_signed_in(kind, &language).await;
            if !current() {
                return;
            }
            let json = match fetched {
                Ok(ch) => {
                    let json = serde_json::json!({ "loading": false, "kind": kind.as_str(), "dataUrl": ch.data_url() });
                    *PREJOIN_CAPTCHA.lock().unwrap_or_else(|e| e.into_inner()) = Some(ch);
                    json
                }
                Err(e) => {
                    tracing::warn!("pre-join CAPTCHA: {}", short_error(&e));
                    serde_json::json!({ "loading": false, "kind": kind.as_str(), "error": short_error(&e) })
                }
            };
            let _ = qt.queue(move |_| {
                if current() {
                    calling::set_prejoin_captcha_json(QString::from(json.to_string().as_str()));
                }
            });
        });
    }

    pub fn last_join_json(&self) -> QString {
        let (url, title) = &self.rust().last_join;
        QString::from(
            serde_json::json!({ "url": url.to_string(), "title": title.to_string() })
                .to_string()
                .as_str(),
        )
    }

    pub fn set_prejoin_answers(self: Pin<&mut Self>, captcha_solution: &QString, consent: bool) {
        let solution = captcha_solution.to_string();
        let captcha = (!solution.is_empty())
            .then(|| {
                PREJOIN_CAPTCHA
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                    .map(|ch| teams_cli::calling::join_checks::captcha_answer(ch, &solution))
            })
            .flatten();
        set_prejoin_answers(Some(teams_cli::calling::join_checks::JoinAnswers {
            captcha,
            consent,
        }));
    }

    pub fn check_prejoin_phone(self: Pin<&mut Self>, join_url: &QString) {
        let url = join_url.to_string();
        // (A new pre-join: nothing answered for another meeting carries over.)
        clear_prejoin_answers();
        calling::set_prejoin_phone_json(QString::from(r#"{"checked":false,"available":false}"#));
        calling::set_prejoin_event_json(QString::default());
        calling::set_prejoin_info_json(QString::default());
        // A meeting started now (Meet now) has nothing to preheat yet.
        if url.is_empty() {
            calling::set_prejoin_phone_json(QString::from(r#"{"checked":true,"available":false}"#));
            return;
        }
        // Teams joins the meeting hidden while its pre-join window is open
        // (its preheat): the meeting's details then say whether it offers
        // Phone audio. In another call too (ECS enablePreheatWhileCallIsActive,
        // on for this tenant): the preheated call sends and plays nothing.
        // A short link (…/meet/<ID>?p=…) is preheated by its meetingData,
        // as Teams' MeetingData calling intent is.
        if let Some(link) = outgoing::MeetingLink::parse_join(&url) {
            let qt = self.qt_thread();
            runtime().spawn(preheat_for_prejoin(qt, url, link));
            runtime().spawn(load_dial_plan());
            return;
        }
        // A link OST can't join (not a meetup-join link): the meeting's
        // invitation in your calendar says whether it has dial-in.
        let event_id = serde_json::from_str::<serde_json::Value>(&calendar::events_json())
            .ok()
            .and_then(|v| {
                v.as_array()?
                    .iter()
                    .find(|e| {
                        e["join_url"]
                            .as_str()
                            .is_some_and(|u| !u.is_empty() && u == url)
                    })
                    .and_then(|e| e["id"].as_str().map(str::to_string))
            });
        tracing::info!(
            found = event_id.is_some(),
            "pre-join phone audio: the meeting's calendar event"
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let dial = match event_id {
                Some(id) => match async {
                    let client = TeamsClient::new().await?;
                    api::calendar::event_body(&client, &id).await
                }
                .await
                {
                    Ok(body) => {
                        tracing::info!(
                            body = body.len(),
                            dial_block = body.contains("tel:"),
                            "pre-join invitation read"
                        );
                        teams_cli::calling::phone_audio::dial_in_from_invite(&body)
                    }
                    Err(e) => {
                        tracing::warn!("pre-join dial-in: {}", short_error(&e));
                        None
                    }
                },
                None => None,
            };
            tracing::info!(available = dial.is_some(), "pre-join phone audio checked");
            let json =
                serde_json::json!({ "checked": true, "available": dial.is_some() }).to_string();
            let _ =
                qt.queue(move |_| calling::set_prejoin_phone_json(QString::from(json.as_str())));
        });
        runtime().spawn(load_dial_plan());
    }

    pub fn join_prejoin_as_attendee(mut self: Pin<&mut Self>, join_url: &QString, title: &QString) {
        if !calling::call_state().is_empty() {
            return;
        }
        if self.rust().prejoin_picking {
            return;
        }
        // Teams joins anew with joinEventAsAttendee: the preheated call
        // (joined as a presenter) goes first (off the Qt thread: the call
        // slot's lock may be held across a request).
        self.as_mut().rust_mut().prejoin_picking = true;
        let join = new_prejoin_join();
        let qt = self.qt_thread();
        let (j, t) = (join_url.clone(), title.clone());
        runtime().spawn(async move {
            let preheat = call_slot().lock().await.preheat.take();
            if let Some(p) = preheat {
                p.stop.notify_one();
                dispose_preheat(p);
            }
            let _ = qt.queue(move |mut this| {
                this.as_mut().rust_mut().prejoin_picking = false;
                // Another call started meanwhile: no join, and no flag
                // left for a later one.
                if !calling::call_state().is_empty() || prejoin_stopped(join) {
                    return;
                }
                JOIN_AS_ATTENDEE.store(true, std::sync::atomic::Ordering::SeqCst);
                PREJOIN_FRESH_JOIN.store(join, std::sync::atomic::Ordering::SeqCst);
                this.as_mut().join_meeting(&j, &t);
            });
        });
    }

    pub fn join_meeting_from_prejoin(
        self: Pin<&mut Self>,
        join_url: &QString,
        title: &QString,
        mic_on: bool,
        with_audio: bool,
    ) {
        if !calling::call_state().is_empty() {
            return;
        }
        let join = new_prejoin_join();
        self.join_from_prejoin(join_url, title, mic_on, with_audio, join);
    }

    /// Join now for pre-join join `join` (again, once the preheat it
    /// waited for is up).
    pub(super) fn join_from_prejoin(
        mut self: Pin<&mut Self>,
        join_url: &QString,
        title: &QString,
        mic_on: bool,
        with_audio: bool,
        join: u64,
    ) {
        if !calling::call_state().is_empty() || prejoin_stopped(join) {
            return;
        }
        if self.rust().prejoin_picking {
            return;
        }
        // What the preheat is (still being placed, up, or not this
        // meeting's) is read under the call slot's lock, off the Qt thread.
        self.as_mut().rust_mut().prejoin_picking = true;
        let url = join_url.to_string();
        let qt = self.qt_thread();
        let (j, t) = (join_url.clone(), title.clone());
        runtime().spawn(async move {
            let pick = pick_prejoin_preheat(&url).await;
            let _ = qt.queue(move |mut this| {
                this.as_mut().rust_mut().prejoin_picking = false;
                this.join_meeting_picked(&j, &t, mic_on, with_audio, pick, join);
            });
        });
    }

    /// Join now while the preheated call is still being placed: wait (up
    /// to 15 s) for it, then Join now again.
    pub(super) fn wait_for_preheat(
        self: Pin<&mut Self>,
        join_url: &QString,
        title: &QString,
        mic_on: bool,
        with_audio: bool,
        join: u64,
    ) {
        tracing::info!("join meeting: waiting for the preheated call");
        let qt = self.qt_thread();
        let url = join_url.to_string();
        let (j, t) = (join_url.clone(), title.clone());
        runtime().spawn(async move {
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                // Cancelled meanwhile: no Join now again.
                if prejoin_stopped(join) {
                    tracing::info!("join meeting: stopped while waiting for the preheat");
                    return;
                }
                let mut slot = call_slot().lock().await;
                let still = slot
                    .preheat
                    .as_ref()
                    .is_some_and(|p| p.url == url && p.call.is_none() && p.cancel.is_some());
                if !still {
                    break;
                }
                if tokio::time::Instant::now() >= deadline {
                    // Too slow: withdraw it and join afresh.
                    if let Some(p) = slot.preheat.take() {
                        p.stop.notify_one();
                        dispose_preheat(p);
                    }
                    break;
                }
            }
            // (join_from_prejoin looks at the stop again: Cancel may have
            // come as the wait ended.)
            let _ = qt.queue(move |this| this.join_from_prejoin(&j, &t, mic_on, with_audio, join));
        });
    }

    /// Join now, once [`pick_prejoin_preheat`] has looked at the preheat.
    pub(super) fn join_meeting_picked(
        mut self: Pin<&mut Self>,
        join_url: &QString,
        title: &QString,
        mic_on: bool,
        with_audio: bool,
        pick: PrejoinPick,
        join: u64,
    ) {
        let url = join_url.to_string();
        let (mut call, breakout) = match pick {
            PrejoinPick::Placing => {
                self.wait_for_preheat(join_url, title, mic_on, with_audio, join);
                return;
            }
            PrejoinPick::Preheated(call, breakout) => {
                // Another call started while the preheat was looked at:
                // the preheated call is left, not promoted over it (nor
                // when Cancel stopped the join meanwhile).
                if !calling::call_state().is_empty() || prejoin_stopped(join) {
                    tracing::info!(
                        "join meeting: another call started meanwhile; leaving the preheated call"
                    );
                    let tag = call.call_tag().to_string();
                    runtime().spawn(async move {
                        call_slot().lock().await.left_tags.push(tag);
                        match call.leave().await {
                            Ok(()) => tracing::info!("left the preheated call"),
                            Err(e) => {
                                tracing::warn!("leaving the preheated call: {}", short_error(&e))
                            }
                        }
                    });
                    return;
                }
                (*call, breakout)
            }
            PrejoinPick::Fresh => {
                // No preheat to promote (Add this device, which Teams
                // doesn't preheat): a fresh join, held from its start when
                // it's without the computer's audio. (Not when another
                // call started meanwhile: the flag would outlive it.)
                if !calling::call_state().is_empty() || prejoin_stopped(join) {
                    return;
                }
                JOIN_WITHOUT_AUDIO.store(!with_audio, std::sync::atomic::Ordering::SeqCst);
                PREJOIN_FRESH_JOIN.store(join, std::sync::atomic::Ordering::SeqCst);
                self.join_meeting(join_url, title);
                return;
            }
        };
        let Some(link) = outgoing::MeetingLink::parse_join(&url) else {
            // (Never left behind: a preheated call that can't be joined
            // is left.)
            runtime().spawn(async move {
                if let Err(e) = call.leave().await {
                    tracing::warn!("leaving the preheated call: {}", short_error(&e));
                }
            });
            return;
        };
        calling::set_call_breakout_json(QString::default());
        if calling::call_held_meeting_json().is_empty() {
            calling::set_call_breakout_all_json(QString::default());
        }
        calling::set_call_breakout_room_json(QString::default());
        calling::set_call_breakout_rooms_json(QString::default());
        self.as_mut()
            .reset_meeting_view(&link, join_url, title, false);
        // The pre-join's mic, set on the preheated call's own mute now (it's
        // still held), the window so: a click while the join is on its way
        // reaches it and stays (TASK-1131).
        let muted = !mic_on || !with_audio;
        let mute = match call.mute_flag() {
            Some(flag) => begin_mute_of(flag, muted),
            None => begin_mute(muted),
        };
        calling::set_call_muted(muted);
        calling::set_call_state(QString::from("connecting"));
        tracing::info!(mic_on, with_audio, "join meeting (preheated)");
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // (The pre-join's answers to the meeting's checks, if any.)
            let answers = take_prejoin_answers();
            let joined = call
                .join_preheated_as_set(with_audio, answers.as_ref())
                .await;
            if joined.is_err() || prejoin_stopped(join) {
                end_start(&mute);
            }
            match joined {
                // Cancel stopped it while it was being promoted: leave.
                // (Cancel already ended the call view.)
                Ok(()) if prejoin_stopped(join) => {
                    tracing::info!("join meeting: stopped; leaving the joined call");
                    if let Err(e) = call.leave().await {
                        tracing::warn!("leaving the stopped join: {}", short_error(&e));
                    }
                }
                Ok(()) => {
                    let view = JoinedView::of(&call);
                    let in_lobby = call.in_lobby();
                    tracing::info!(
                        has_audio = view.has_audio,
                        in_lobby,
                        "meeting joined (preheated)"
                    );
                    seed_roster(&qt, &call);
                    let id = call.call_id().to_string();
                    let mut slot = call_slot().lock().await;
                    // Cancel came meanwhile: its hang-up found no call yet.
                    if prejoin_stopped(join) {
                        drop(slot);
                        tracing::info!("join meeting: stopped; leaving the joined call");
                        if let Err(e) = call.leave().await {
                            tracing::warn!("leaving the stopped join: {}", short_error(&e));
                        }
                        return;
                    }
                    slot.left_calls.retain(|left| *left != id);
                    let shown =
                        settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
                    show_started_mute(&qt, shown);
                    window_shows_audio(call.audio_on());
                    slot.outgoing = Some(call);
                    drop(slot);
                    spawn_call_stats_logger(qt.clone());
                    let _ = qt.queue(move |mut this| {
                        // Cancelled after that: Cancel hangs it up.
                        if prejoin_stopped(join) {
                            return;
                        }
                        // Rooms assigned while preheated: where Teams starts.
                        if let Some(b) = breakout {
                            calling::set_call_breakout_json(QString::from(b.as_str()));
                        }
                        this.as_mut().show_joined(view, in_lobby);
                        // A mute while the join was on its way: told.
                        this.as_mut().unmute_as_shown(id, true);
                    });
                }
                Err(e) => {
                    let msg = short_error(&e);
                    tracing::info!("preheated join failed: {msg}");
                    if let Err(e) = call.leave().await {
                        tracing::warn!("leaving the preheated call: {}", short_error(&e));
                    }
                    let _ = qt.queue(move |mut this| {
                        // Cancelled (Cancel ended the call view): no error.
                        if prejoin_stopped(join) {
                            return;
                        }
                        core_status(QString::from(
                            tr("Couldn't join the meeting: %1")
                                .replace("%1", &msg)
                                .as_str(),
                        ));
                        this.as_mut().end_call_ui();
                    });
                }
            }
        });
    }

    pub fn cancel_prejoin(self: Pin<&mut Self>) {
        // Join now closed the window and is still looking at the preheat
        // (pick_prejoin_preheat): the window closing is the join.
        if self.rust().prejoin_picking {
            return;
        }
        // Abandoned: its answers (a consent, a CAPTCHA) go with it.
        clear_prejoin_answers();
        runtime().spawn(async {
            let mut slot = call_slot().lock().await;
            // Join now is waiting for it: the window closing is the join.
            if slot.preheat.as_ref().is_some_and(|p| p.joining) {
                return;
            }
            let Some(p) = slot.preheat.take() else {
                return;
            };
            drop(slot);
            tracing::info!("pre-join closed: leaving its preheated call");
            p.stop.notify_one();
            dispose_preheat(p);
        });
    }

    pub fn stop_joining(mut self: Pin<&mut Self>) {
        tracing::info!("pre-join: Cancel while connecting");
        stop_prejoin_joins();
        // A preheat still being placed or waited on: withdrawn.
        runtime().spawn(async {
            let mut slot = call_slot().lock().await;
            let Some(p) = slot.preheat.take() else {
                return;
            };
            drop(slot);
            p.stop.notify_one();
            dispose_preheat(p);
        });
        // A fresh join being placed (or one already in): hung up as usual,
        // but without the ended call's window (Teams' pre-join Cancel just
        // goes back).
        if !calling::call_state().is_empty() {
            END_QUIETLY.store(true, std::sync::atomic::Ordering::SeqCst);
            self.as_mut().hang_up();
            END_QUIETLY.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }

    pub fn end_meeting(mut self: Pin<&mut Self>) {
        self.as_mut().end_call_ui();
        runtime().spawn(async {
            let mut slot = call_slot().lock().await;
            let Some(call) = slot.outgoing.take() else {
                return;
            };
            drop(slot);
            if let Err(e) = call.end_for_everyone().await {
                tracing::warn!("end meeting failed: {}", short_error(&e));
            }
        });
    }

    pub fn toggle_camera(mut self: Pin<&mut Self>) {
        let on = !calling::call_camera_on();
        // Your meeting policy turned video off (Teams' isVideoAllowedByPolicy,
        // TASK-0642): no camera starts, whatever asks (a video call or
        // meeting once connected, a shortcut); one on can still be turned off.
        if on && video_policy_off() {
            tracing::info!("camera: your meeting policy turned video off");
            return;
        }
        if on && calling::call_recording_consent_required() {
            self.as_mut()
                .recording_consent_asked(QString::from("camera"));
            return;
        }
        let device = camera_device();
        let qt = self.qt_thread();
        let generation = call_generation();
        // The call it's for: a token refresh may be awaited before the
        // camera is touched, and another call may be shown by then.
        let expected = shown_call_id(self.rust());
        // Camera turns overlap now (no lock is held while one is out): only
        // the latest one changes the window, or undoes a failed start.
        let turn = CAMERA_TURNS.fetch_add(1, Ordering::SeqCst) + 1;
        let latest = move || CAMERA_TURNS.load(Ordering::SeqCst) == turn;
        calling::set_call_camera_pending(on);
        runtime().spawn(async move {
            /// What follows once the call slot is let go.
            enum Next {
                /// The meeting is told; a failure turns the camera off
                /// again on that call (its queue).
                Describe(Describe, OpQueue),
                Reoffer,
                Done(anyhow::Result<Option<bool>>),
            }
            // The camera stops (or starts) first; a token refresh for the
            // re-offer is awaited only after.
            let next = {
                let mut guard = call_slot().lock().await;
                let slot = &mut *guard;
                let gone = |qt: &cxx_qt::CxxQtThread<qobject::CallBackend>| {
                    let _ = qt.queue(move |_| {
                        if latest() {
                            calling::set_call_camera_pending(false);
                        }
                    });
                };
                let Some(mut call) = MediaCall::of(slot) else {
                    gone(&qt);
                    return;
                };
                if !is_expected(&call, expected.as_deref()) {
                    tracing::info!("camera: the call changed; not turned");
                    gone(&qt);
                    return;
                }
                // As Teams does, the camera line sends only while the
                // camera is on: turning it on is offered first (it starts
                // once answered, in reoffer_reply); turning it off stops
                // it, then tells the call.
                if call.describes_media() {
                    // A meeting: the camera starts (or stops), then the
                    // meeting is told.
                    let queue = call.queue().clone();
                    let allowed = if on { video_allowed_now() } else { Ok(()) };
                    match allowed.and_then(|()| either!(&mut call, c => c.set_camera(on, device))) {
                        Ok(()) => Next::Describe(describe_of(slot), queue),
                        Err(e) => Next::Done(Err(e)),
                    }
                } else if call.can_reoffer() {
                    match if on { Ok(()) } else { call.set_camera(false) } {
                        Ok(()) => Next::Reoffer,
                        Err(e) => Next::Done(Err(e)),
                    }
                } else {
                    let allowed = if on { video_allowed_now() } else { Ok(()) };
                    Next::Done(
                        allowed
                            .and_then(|()| either!(&mut call, c => c.set_camera(on, device)))
                            .map(|()| Some(on)),
                    )
                }
            };
            let result = match next {
                Next::Describe(describe, queue) => match describe_media(describe).await {
                    // Recording consent may have become required meanwhile:
                    // the camera that just started stops again.
                    Ok(()) => {
                        if on && undo_unconsented(&queue, true, false).await {
                            Ok(Some(false))
                        } else {
                            Ok(Some(on))
                        }
                    }
                    Err(e) => {
                        if on
                            && latest()
                            && let Some(mut call) =
                                media_by_queue(&mut *call_slot().lock().await, &queue)
                        {
                            let _ = either!(&mut call, c => c.set_camera(false, None));
                        }
                        Err(e)
                    }
                },
                // In the call's queue, sent without the slot.
                Next::Reoffer => {
                    let auth = answered_call_auth().await;
                    media_op(|slot, queue| {
                        shown_media(slot, queue)
                            .filter(|c| is_expected(c, expected.as_deref()))
                            .map(|mut c| c.offer_media_op(&auth, Reoffer::Camera(on)))
                    })
                    .await
                    .unwrap_or_else(|| Err(anyhow::anyhow!("The call has ended")))
                    .map(|()| (!on).then_some(false))
                }
                Next::Done(result) => result,
            };
            let _ = qt.queue(move |mut this| {
                // The turn is over (a later one keeps its own pending).
                if latest() {
                    calling::set_call_camera_pending(false);
                }
                match result {
                    // Shown only for the call it was asked in.
                    _ if call_generation() != generation || !latest() => {}
                    Ok(Some(c)) => this.as_mut().show_call_camera(c),
                    Ok(None) => {}
                    Err(e) if on => this.as_mut().camera_start_failed(&e),
                    Err(e) => {
                        tracing::info!("camera: {}", short_error(&e));
                        core_status(QString::from(tr("Your camera failed").as_str()));
                    }
                }
            });
        });
    }

    /// The call's camera as it now is. On, it works (again), so "Your
    /// camera failed" goes.
    pub(super) fn show_call_camera(mut self: Pin<&mut Self>, on: bool) {
        calling::set_call_camera_on(on);
        // The policy as it is now, not as it was when the camera was asked
        // for (it may have loaded or changed meanwhile).
        if on && video_policy_off() {
            tracing::info!("camera: your meeting policy turned video off");
            self.as_mut().toggle_camera();
            return;
        }
        if on {
            // It works (again): a busy camera's count starts over.
            self.as_mut()
                .set_call_camera_busy(note_camera_start(call_generation(), false));
            self.clear_camera_failed();
        }
    }

    /// The call's camera didn't start (a camera turn, or a 1:1 call's
    /// re-offer answer): one another app has counts toward Teams' in-use
    /// reason and says so (Teams' toast), anything else is OST's "Your
    /// camera failed".
    pub(super) fn camera_start_failed(mut self: Pin<&mut Self>, e: &anyhow::Error) {
        tracing::info!("camera: {}", short_error(e));
        let busy = teams_cli::calling::camera::in_use_by_another_app(e);
        if busy {
            let shown = note_camera_start(call_generation(), true);
            self.as_mut().set_call_camera_busy(shown);
        }
        // Blocked by the desktop's privacy settings: where to allow it.
        let blocked = crate::backend::camera_blocked_text();
        core_status(QString::from(
            if busy {
                camera_busy_text()
            } else if !blocked.is_empty() {
                blocked
            } else {
                tr("Your camera failed")
            }
            .as_str(),
        ));
    }

    /// Take "Your camera failed", the busy camera's or the blocked camera's
    /// message (and nothing else) off the status bar.
    pub(super) fn clear_camera_failed(self: Pin<&mut Self>) {
        let shown = core_get(|b| b.status_text().to_string());
        if shown == tr("Your camera failed")
            || shown == camera_busy_text()
            || shown == crate::backend::camera_blocked_message()
        {
            core_status(QString::default());
        }
    }

    pub fn toggle_mute(mut self: Pin<&mut Self>) {
        let muted = !calling::call_muted();
        if !muted && calling::call_recording_consent_required() {
            self.as_mut().recording_consent_asked(QString::from("mic"));
            return;
        }
        let qt = self.qt_thread();
        self.as_mut().rust_mut().unmute_pending = false;
        MUTE_TURNS.fetch_add(1, Ordering::SeqCst);
        runtime().spawn(async move {
            let slot = call_slot().lock().await;
            if let Some(call) = slot.active.as_ref() {
                call.set_muted(muted);
            }
            // The meeting muted us: unmuting asks it first; the mic opens
            // when the roster says it let us (on_call_event). During a move
            // the call being left still sends: it's set too (TASK-1131).
            let route = mute_route(
                muted,
                slot.outgoing.as_ref().map(|c| c.is_server_muted()),
                slot.moved_from.as_ref().map(|c| c.is_server_muted()),
            );
            let ask = route.ask;
            if route.moved_from
                && let Some(call) = slot.moved_from.as_ref()
            {
                call.set_muted(muted);
            }
            if !ask {
                // What the window shows from now (a call shown meanwhile
                // takes it).
                window_shows_muted(muted);
            }
            // A consult call (the window's mute is its own while it's up).
            if let Some(call) = slot.consult.as_ref()
                && !ask
            {
                call.set_muted(muted);
            }
            // A call still starting (its request out, not yet in the
            // slot): its own mute, which its media uses from its first
            // frame (TASK-1131).
            // (An unmute the meeting must allow first doesn't.)
            if let Some(m) = starting_mute()
                && !ask
            {
                m.store(muted, Ordering::SeqCst);
            }
            // The main meeting's call waiting in its lobby while we're in a
            // room: a mute reaches it (an unmute waits for its admission,
            // with the checks there).
            if muted && let Some((call, _, _)) = slot.lobby_return.as_ref() {
                call.set_muted(true);
            }
            // Others see it, as in Teams (sent once the slot is let go).
            let publish = slot.outgoing.as_ref().map(|call| {
                if route.outgoing {
                    call.set_muted(muted);
                }
                call.publish_mute_request(muted)
            });
            // The window, queued while the slot is still ours: anything a
            // call's store or unmute_as_shown queues after this comes after
            // it, never under it (TASK-1131).
            let _ = qt.queue(move |mut this| {
                if ask {
                    // Not if consent became required meanwhile.
                    if !calling::call_recording_consent_required() {
                        this.as_mut().rust_mut().unmute_pending = true;
                    }
                } else {
                    // (Mirrored above, under the lock.)
                    calling::set_call_muted_shown(muted);
                }
            });
            drop(slot);
            if let Some(publish) = publish
                && let Err(e) = publish.await
            {
                tracing::warn!("mute state: {}", short_error(&e));
            }
        });
    }

    pub fn toggle_hold(self: Pin<&mut Self>) {
        let held = !calling::call_held();
        calling::set_call_held(held);
        // Resumed: a transfer that failed is behind it.
        if !held {
            calling::set_call_transfer("");
        }
        let qt = self.qt_thread();
        let generation = call_generation();
        // The call it's for (not one that replaced it meanwhile).
        let expected = shown_call_id(self.rust());
        // A failed turn is undone only if no later one was asked.
        static HOLD_TURNS: AtomicU64 = AtomicU64::new(0);
        let turn = HOLD_TURNS.fetch_add(1, Ordering::SeqCst) + 1;
        runtime().spawn(async move {
            if let Err(e) = set_first_held_in(expected.as_deref(), held).await {
                tracing::warn!("hold: {}", short_error(&e));
                let _ = qt.queue(move |_| {
                    // Undone only on the call it was asked in.
                    if call_generation() != generation || HOLD_TURNS.load(Ordering::SeqCst) != turn
                    {
                        return;
                    }
                    calling::set_call_held(!held);
                    core_status(QString::from(
                        tr("Hold: %1").replace("%1", &short_error(&e)).as_str(),
                    ));
                });
            }
        });
    }

    pub fn toggle_share(self: Pin<&mut Self>) {
        self.share_kind(teams_cli::calling::screencast::Source::Any);
    }

    pub fn set_share_sound(self: Pin<&mut Self>, on: bool) {
        static SOUND: std::sync::Mutex<Option<teams_cli::calling::system_sound::SystemSound>> =
            std::sync::Mutex::new(None);
        let mut sound = SOUND.lock().unwrap_or_else(|e| e.into_inner());
        if !on {
            *sound = None;
        } else if sound.is_none() {
            match teams_cli::calling::system_sound::SystemSound::start() {
                Ok(s) => *sound = Some(s),
                Err(e) => {
                    tracing::warn!("system sound: {}", short_error(&e));
                    drop(sound);
                    calling::set_call_share_sound(false);
                    return;
                }
            }
        }
        drop(sound);
        calling::set_call_share_sound(on);
    }

    pub fn content_camera_open(mut self: Pin<&mut Self>, device: &QString) -> bool {
        let device = device.to_string();
        let mut slot = content_camera().lock().unwrap_or_else(|e| e.into_inner());
        if slot
            .as_ref()
            .is_some_and(|c| c.device() == device && !c.ended())
        {
            return true;
        }
        *slot = None;
        if device.is_empty() {
            return false;
        }
        // Teams: "We'll stop sharing your video while you're doing this."
        if calling::call_camera_on()
            && camera_device().is_some_and(|c| teams_cli::calling::camera::same_camera(&c, &device))
        {
            tracing::info!("content camera: turning your video off (the same camera)");
            self.as_mut().toggle_camera();
        }
        match teams_cli::calling::content_camera::ContentCamera::start(&device) {
            Ok(c) => {
                *slot = Some(c);
                true
            }
            Err(e) => {
                tracing::warn!("content camera: {}", short_error(&e));
                false
            }
        }
    }

    pub fn start_content_camera(mut self: Pin<&mut Self>, device: &QString) {
        if calling::call_sharing() {
            return;
        }
        // Sharing content from a camera is sharing too: it waits on our
        // agreement to be recorded, then starts with that camera.
        if calling::call_recording_consent_required() {
            let action = format!("contentCamera:{}", String::from(device));
            self.as_mut()
                .recording_consent_asked(QString::from(action.as_str()));
            return;
        }
        // The dialog's camera, with its effects as they were (Teams'
        // Share), now the share's.
        if !self.as_mut().content_camera_open(device) {
            return;
        }
        let Some(starting) = ShareStarting::claim() else {
            tracing::info!("content from camera: a share is already starting");
            return;
        };
        let Some(camera) = content_camera()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        else {
            return;
        };
        camera.set_preview(false);
        // Control (Teams: give control is for screens and windows).
        self.as_mut().rust_mut().presenting.kind = None;
        self.as_mut().show_presenting();
        let action = format!("contentCamera:{}", String::from(device));
        let qt = self.qt_thread();
        // Offered only to the call it was asked in, and shown only there
        // (a token refresh is awaited first; another call may be shown by
        // then).
        let expected = shown_call_id(self.rust());
        let generation = call_generation();
        let turn = SHARE_TURNS.fetch_add(1, Ordering::SeqCst) + 1;
        let shown =
            move || call_generation() == generation && SHARE_TURNS.load(Ordering::SeqCst) == turn;
        runtime().spawn(async move {
            match offer_camera_content(camera, expected).await {
                Ok(true) => {
                    let _ = qt.queue(move |_| {
                        if shown() {
                            calling::set_call_sharing(true);
                        }
                    });
                    spawn_share_watch(qt.clone());
                }
                Ok(false) => {}
                Err(e) if e.is::<ConsentNeeded>() => {
                    let _ = qt.queue(move |mut this| {
                        if shown() {
                            this.as_mut()
                                .recording_consent_asked(QString::from(action.as_str()))
                        }
                    });
                }
                Err(e) => {
                    tracing::warn!("content from camera: {}", short_error(&e));
                    let _ = qt.queue(move |_| {
                        if shown() {
                            core_status(QString::from(tr("Couldn't share your content").as_str()));
                        }
                    });
                }
            }
            starting.release(&qt);
        });
    }

    pub fn start_share(self: Pin<&mut Self>, kind: &QString) {
        if calling::call_sharing() {
            return;
        }
        let kind = match kind.to_string().as_str() {
            "screen" => teams_cli::calling::screencast::Source::Screen,
            "window" => teams_cli::calling::screencast::Source::Window,
            _ => teams_cli::calling::screencast::Source::Any,
        };
        self.share_kind(kind);
    }

    pub(super) fn share_kind(
        mut self: Pin<&mut Self>,
        kind: teams_cli::calling::screencast::Source,
    ) {
        let on = !calling::call_sharing();
        // Your meeting policy's screen sharing, whatever asks (the call
        // window's Share, a presentation from Main, a consent's follow-up):
        // windows only, or nothing (TASK-0642).
        let kind = if on {
            match share_source_allowed(kind, &screen_sharing_mode()) {
                Some(allowed) => allowed,
                None => {
                    tracing::info!("share: your meeting policy turned it off");
                    return;
                }
            }
        } else {
            kind
        };
        if on && calling::call_recording_consent_required() {
            let action = format!("share:{}", share_source_name(kind));
            self.as_mut()
                .recording_consent_asked(QString::from(action.as_str()));
            return;
        }
        // One start at a time (a second Share while the first is starting
        // is ignored).
        let starting = if on {
            let Some(starting) = ShareStarting::claim() else {
                tracing::info!("share: one is already starting");
                return;
            };
            Some(starting)
        } else {
            None
        };
        if on {
            self.as_mut().rust_mut().presenting.kind = Some(kind);
            self.as_mut().show_presenting();
        }
        let qt = self.qt_thread();
        // The result is shown only for the call it was asked in (the call
        // shown may change while the picker or the request is out).
        let generation = call_generation();
        // Share turns overlap now: only the latest one changes the window.
        let turn = SHARE_TURNS.fetch_add(1, Ordering::SeqCst) + 1;
        let shown =
            move || call_generation() == generation && SHARE_TURNS.load(Ordering::SeqCst) == turn;
        // The call it's offered to: not one shown by the time the picker
        // closes.
        let expected = shown_call_id(self.rust());
        runtime().spawn(async move {
            let result = if on {
                offer_screen(kind, expected).await
            } else {
                stop_screen().await.map(|()| false)
            };
            if let Ok(true) = result {
                // Sharing in a meeting: it started at once. The policy is
                // checked again now it shows as sharing: it may have
                // changed while the meeting was being told (TASK-0642).
                let _ = qt.queue(move |_| {
                    if shown() {
                        calling::set_call_sharing(true);
                        enforce_media_policy();
                    }
                });
                spawn_share_watch(qt.clone());
            } else if let Err(e) = result.as_ref()
                && e.is::<ConsentNeeded>()
            {
                // A recording started while the picker was open: ask first.
                let action = format!("share:{}", share_source_name(kind));
                let _ = qt.queue(move |mut this| {
                    if shown() {
                        this.as_mut()
                            .recording_consent_asked(QString::from(action.as_str()))
                    }
                });
            } else if let Err(e) = result {
                tracing::warn!("share: {}", short_error(&e));
                let _ = qt.queue(move |_| {
                    if shown() {
                        core_status(QString::from(tr("Couldn't share your content").as_str()));
                    }
                });
            } else if !on {
                let _ = qt.queue(move |_| {
                    if shown() {
                        calling::set_call_sharing(false)
                    }
                });
            }
            if let Some(starting) = starting {
                starting.release(&qt);
            }
        });
    }

    pub fn admit_from_lobby(self: Pin<&mut Self>, id: &QString, name: &QString, not_bot: bool) {
        let (id, name) = (id.to_string(), name.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Some(result) =
                outgoing_request(|call| call.admit_request(&id, &name, not_bot)).await
            else {
                return;
            };
            if let Err(e) = result {
                tracing::warn!("admit failed: {}", short_error(&e));
            }
            refresh_lobby(qt).await;
        });
    }

    pub fn deny_from_lobby(self: Pin<&mut Self>, id: &QString, name: &QString) {
        let (id, name) = (id.to_string(), name.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Some(result) = outgoing_request(|call| call.remove_request(&id, &name)).await
            else {
                return;
            };
            if let Err(e) = result {
                tracing::warn!("deny failed: {}", short_error(&e));
            }
            refresh_lobby(qt).await;
        });
    }

    pub fn admit_all_from_lobby(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Some(result) = outgoing_request(|call| call.admit_all_request()).await else {
                return;
            };
            if let Err(e) = result {
                tracing::warn!("admit all failed: {}", short_error(&e));
            }
            refresh_lobby(qt).await;
        });
    }

    pub fn headset_state(&self, prejoin: bool, prejoin_muted: bool) {
        let state = calling::call_state().to_string();
        // Teams' appState: hooked until a call connects (a ringing call is
        // still on hook, "pulsing").
        let hooked = matches!(state.as_str(), "" | "ended" | "ringing");
        teams_cli::calling::hid_telephony::set_app_state(
            teams_cli::calling::hid_telephony::AppState {
                hooked,
                ringing: state == "ringing",
                muted: !hooked && calling::call_muted(),
                in_prejoin: prejoin,
                prejoin_muted,
                held: !hooked && calling::call_held(),
            },
        );
        // The Bluetooth headset's view of the call, and the app's mute as
        // its microphone gain (Teams' VoIP call coordinator reports).
        use std::sync::atomic::Ordering;
        match state.as_str() {
            "ringing" => HFP_INCOMING.store(true, Ordering::SeqCst),
            "calling" => HFP_INCOMING.store(false, Ordering::SeqCst),
            _ => {}
        }
        let incoming = HFP_INCOMING.load(Ordering::SeqCst);
        let phase = teams_cli::calling::hfp::Phase::of(&state, calling::call_held(), incoming);
        crate::hfp_calls::set_call(crate::hfp_calls::CallView {
            phase,
            incoming,
            peer: calling::call_peer().to_string(),
        });
        let in_call = matches!(
            state.as_str(),
            "calling" | "connecting" | "connected" | "lobby"
        );
        let muted = in_call && calling::call_muted();
        teams_cli::calling::hfp::sync_app_mute(in_call, muted);
    }

    pub fn headset_status(&self) -> QString {
        QString::from(
            serde_json::to_string(&teams_cli::calling::hid_telephony::status())
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn headset_take_control(&self) {
        teams_cli::calling::hid_telephony::take_control();
    }

    pub fn set_skin_tone(mut self: Pin<&mut Self>, tone: i32) {
        self.as_mut().rust_mut().skin_tone = u8::try_from(tone.clamp(0, 5)).unwrap_or(0);
    }

    pub fn toggle_hand(mut self: Pin<&mut Self>) {
        let up = !calling::call_hand_raised();
        calling::set_call_hand_raised(up);
        let qt = self.qt_thread();
        let tone = self.rust().skin_tone;
        // A failed turn is undone only in its meeting, and only if no later
        // one was asked.
        let generation = call_generation();
        static HAND_TURNS: AtomicU64 = AtomicU64::new(0);
        let turn = HAND_TURNS.fetch_add(1, Ordering::SeqCst) + 1;
        self.as_mut().rust_mut().hand_pending = Some((up, turn));
        let undo = move |mut this: Pin<&mut Self>| {
            if call_generation() != generation || this.rust().hand_pending != Some((up, turn)) {
                return;
            }
            this.as_mut().rust_mut().hand_pending = None;
            calling::set_call_hand_raised(this.rust().roster_hand);
            core_status(QString::from(
                if up {
                    tr("Couldn't raise your hand. Try again.")
                } else {
                    tr("Couldn't lower your hand. Try again.")
                }
                .as_str(),
            ));
        };
        let qt2 = qt.clone();
        runtime().spawn(async move {
            let result = outgoing_op(|call| call.raise_hand_op(up, tone))
                .await
                .unwrap_or_else(|| Err(anyhow::anyhow!("Raise hand is for meetings")));
            if let Err(e) = result {
                tracing::warn!("raise hand: {}", short_error(&e));
                let _ = qt.queue(undo);
                return;
            }
            // Teams rolls an unconfirmed change back after 10 s.
            tokio::time::sleep(HAND_CONFIRM_TIMEOUT).await;
            let _ = qt2.queue(move |this| {
                if this.rust().hand_pending == Some((up, turn)) {
                    tracing::warn!(up, "raise hand: the meeting didn't confirm it in 10 s");
                }
                undo(this)
            });
        });
    }

    pub fn transfer_call(
        self: Pin<&mut Self>,
        oid: &QString,
        to: &QString,
        topic: &QString,
        ring_back: bool,
    ) {
        let target = teams_cli::identity::user_mri(&oid.to_string());
        let how = teams_cli::calling::incoming::TransferHow {
            replaces: None,
            to_voicemail: to.to_string() == "voicemail",
            topic: Some(topic.to_string()).filter(|t| !t.trim().is_empty()),
            ring_back,
        };
        // Teams' Transferring state: the bar waits until the target takes
        // the call (transferCompletion) or doesn't.
        calling::set_call_transfer("transferring");
        let qt = self.qt_thread();
        let generation = call_generation();
        runtime().spawn(async move {
            let auth = answered_call_auth().await;
            let request = {
                let mut slot = call_slot().lock().await;
                // (set before it goes out: its acceptance may come first)
                slot.blind_transfer_out = !how.to_voicemail && !how.ring_back;
                match (slot.active.as_ref(), slot.outgoing.as_ref()) {
                    (Some(call), _) => {
                        loaded_auth(&auth).map(|auth| call.transfer_request(auth, &target, &how))
                    }
                    (None, Some(call)) => Ok(call.transfer_request(&target, &how)),
                    _ => Err(anyhow::anyhow!("No call")),
                }
            };
            let result = match request {
                Ok(request) => request.await,
                Err(e) => Err(e),
            };
            if result.is_err() {
                call_slot().lock().await.blind_transfer_out = false;
            }
            if let Err(e) = &result {
                tracing::warn!("transfer: {}", short_error(e));
            }
            tracing::info!(
                ok = result.is_ok(),
                voicemail = how.to_voicemail,
                topic = how.topic.is_some(),
                ring_back = how.ring_back,
                "transfer requested"
            );
            if result.is_err() {
                let _ = qt.queue(move |_| {
                    // (still this call's: not one that came after it)
                    if call_generation() == generation {
                        calling::set_call_transfer("failed");
                    }
                });
            }
        });
    }

    pub fn consult_call(self: Pin<&mut Self>, oid: &QString, name: &QString) {
        use teams_cli::calling::consult::{Action, Event, Person};
        let oid = oid.to_string().trim().to_ascii_lowercase();
        let name = name.to_string();
        let my_oid = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.object_id())
            .unwrap_or_default();
        let Some(chat) = outgoing::one_to_one_chat_id(&my_oid, &oid) else {
            core_status(QString::from(tr("Consult: not someone you can call")));
            return;
        };
        let mri = teams_cli::identity::user_mri(&oid);
        let was_held = calling::call_held();
        let qt = self.qt_thread();
        let tag = outgoing::new_call_tag();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
        runtime().spawn(async move {
            // The first call: the one held for the consult.
            let first = {
                let mut slot = call_slot().lock().await;
                let (next, action) = slot.consult_state.step(Event::Start(Person {
                    mri: mri.clone(),
                    name,
                }));
                if action != Action::HoldAndCall {
                    return;
                }
                let Some(first) = MediaCall::of(&mut slot).and_then(|c| media_call_id(&c)) else {
                    return;
                };
                slot.consult_state = next;
                slot.consult_tag = Some(tag.clone());
                slot.cancel_consult = Some(cancel_tx);
                publish_consult(&qt, &slot);
                first
            };
            if !was_held {
                // The hold is out without the slot: the first call may have
                // ended (and another taken its place) or the consult been
                // ended meanwhile. The consult goes on only if that call is
                // held and still the one shown, and the consult still ours.
                let held = set_first_held_in(Some(&first), true).await;
                let mut slot = call_slot().lock().await;
                let same = MediaCall::of(&mut slot).is_some_and(|c| is_expected(&c, Some(&first)));
                let ours = slot.consult_tag.as_deref() == Some(tag.as_str())
                    && matches!(
                        slot.consult_state,
                        teams_cli::calling::consult::Consult::Placing { .. }
                    );
                if let Err(e) = &held {
                    tracing::warn!("consult hold: {}", short_error(e));
                }
                if held.is_err() || !same || !ours {
                    tracing::info!(
                        held = held.is_ok(),
                        same,
                        ours,
                        "consult: the first call isn't held for it; not placed"
                    );
                    let resume = if ours {
                        slot.cancel_consult = None;
                        consult_ended(&qt, &mut slot)
                    } else {
                        None
                    };
                    drop(slot);
                    // Back off hold only on the call that was held for it.
                    if resume.is_some() && same {
                        resume_first(&qt, &first).await;
                    }
                    if ours {
                        let why = match &held {
                            Err(e) => short_error(e),
                            Ok(()) => "The call has ended".to_string(),
                        };
                        let msg = tr("Consult: %1").replace("%1", &why);
                        let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
                    }
                    return;
                }
                drop(slot);
                let _ = qt.queue(|_| calling::set_call_held(true));
            }
            // The consult call's mute: the window's, from its first frame,
            // and a click while it rings reaches it (TASK-1131).
            let mute = {
                let _slot = call_slot().lock().await;
                begin_mute(WINDOW_MUTED.load(Ordering::SeqCst))
            };
            tracing::info!("consult call placed");
            let result = teams_cli::calling::webrtc_audio::with_call_mute(
                mute.clone(),
                outgoing::place_call_tagged(&chat, &mri, &tag, cancel_rx),
            )
            .await;
            let mut slot = call_slot().lock().await;
            end_start(&mute);
            slot.cancel_consult = None;
            match result {
                Ok(call)
                    if matches!(
                        slot.consult_state,
                        teams_cli::calling::consult::Consult::Placing { .. }
                    ) =>
                {
                    tracing::info!(
                        replace = call.replace_link().is_some(),
                        "consult call answered"
                    );
                    let shown =
                        settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
                    show_started_mute(&qt, shown);
                    window_shows_audio(call.audio_on());
                    slot.consult = Some(call);
                    let (next, _) = slot.consult_state.step(Event::Answered);
                    slot.consult_state = next;
                    publish_consult(&qt, &slot);
                }
                Ok(call) => {
                    // The consult was ended while it rang.
                    drop(slot);
                    let _ = call.hang_up().await;
                }
                Err(e) => {
                    tracing::info!("consult call failed: {}", short_error(&e));
                    let msg = tr("Consult: %1").replace("%1", &short_error(&e));
                    let resume = consult_ended(&qt, &mut slot);
                    drop(slot);
                    if let Some(first) = resume {
                        resume_first(&qt, &first).await;
                    }
                    let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
                }
            }
        });
    }

    pub fn consult_transfer(self: Pin<&mut Self>) {
        use teams_cli::calling::consult::{Action, Event};
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let auth = answered_call_auth().await;
            let mut slot = call_slot().lock().await;
            let (next, action) = slot.consult_state.step(Event::Transfer);
            if action != Action::SendTransfer {
                return;
            }
            // A consult transfer ends on its completion, not its acceptance
            // (Teams' ConsultativeTransfer).
            slot.blind_transfer_out = false;
            // Teams' Transferring state for the held call (its outcome comes
            // back on transferCompletion).
            let _ = qt.queue(|_| calling::set_call_transfer("transferring"));
            let target = next.target().map(|t| t.mri.clone()).unwrap_or_default();
            slot.consult_state = next;
            publish_consult(&qt, &slot);
            let replaces = slot
                .consult
                .as_ref()
                .and_then(|c| c.replace_link().map(str::to_string));
            // The consult transferred (End consult may take it while the
            // transfer is out).
            let tag = slot.consult_tag.clone();
            tracing::info!(replaces = replaces.is_some(), "consult transfer");
            let how = teams_cli::calling::incoming::TransferHow {
                replaces,
                ..Default::default()
            };
            let request = match (slot.active.as_ref(), slot.outgoing.as_ref()) {
                (Some(call), _) => {
                    loaded_auth(&auth).map(|auth| call.transfer_request(auth, &target, &how))
                }
                (None, Some(call)) => Ok(call.transfer_request(&target, &how)),
                _ => Err(anyhow::anyhow!("No call")),
            };
            drop(slot);
            let result = match request {
                Ok(request) => request.await,
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                tracing::warn!("consult transfer: {}", short_error(&e));
                let mut slot = call_slot().lock().await;
                // Another consult since: it isn't this one's to change.
                if slot.consult_tag != tag {
                    return;
                }
                let (next, _) = slot.consult_state.step(Event::Failed);
                slot.consult_state = next;
                // Its consult call ended while the transfer was out (End
                // consult, or they hung up): the consult is over, and the
                // first call comes back off hold.
                let resume = if slot.consult.is_none() {
                    consult_ended(&qt, &mut slot)
                } else {
                    publish_consult(&qt, &slot);
                    None
                };
                drop(slot);
                if let Some(first) = resume {
                    resume_first(&qt, &first).await;
                }
                let msg = tr("Transfer failed");
                let _ = qt.queue(move |_| {
                    // (the call it was for is back, not transferring)
                    calling::set_call_transfer("");
                    core_status(QString::from(msg.as_str()));
                });
            }
        });
    }

    pub fn consult_merge(self: Pin<&mut Self>) {
        use teams_cli::calling::consult::{Action, Event};
        let first_peer = calling::call_peer_id().to_string();
        let first_name = calling::call_peer().to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // Who we are and the chat service's client (a token refresh,
            // the config's keyring read) before the call slot is locked.
            let my_mri = teams_cli::config::Config::load()
                .ok()
                .and_then(|c| c.self_mri())
                .context("Not signed in");
            let client = TeamsClient::new().await;
            let (target, first_leg, consult) = {
                let mut slot = call_slot().lock().await;
                let (next, action) = slot.consult_state.step(Event::Merge);
                if action != Action::SendMerge {
                    return;
                }
                let target = next.target().cloned().expect("a consult has a target");
                slot.consult_state = next;
                publish_consult(&qt, &slot);
                // The held call still holds the first person; take their
                // merge leg from its roster so the service moves them
                // silently (Teams' ReplaceParticipant), else they're
                // invited and ring.
                let first_leg = slot
                    .active
                    .as_ref()
                    .and_then(|c| c.remote_leg(&first_peer))
                    .or_else(|| {
                        slot.outgoing
                            .as_ref()
                            .and_then(|c| c.remote_leg(&first_peer))
                    })
                    .or_else(|| {
                        slot.roster_legs
                            .get(&first_peer.to_ascii_lowercase())
                            .cloned()
                    });
                // The consult it merges (another may follow if this one
                // ends while the chat is created).
                let consult = (
                    slot.consult_tag.clone(),
                    slot.consult.as_ref().map(|c| c.call_id().to_string()),
                );
                (target, first_leg, consult)
            };
            // Still this merge: the same consult call, still merging.
            let ours = move |slot: &CallSlot| {
                slot.consult_tag == consult.0
                    && slot.consult.as_ref().map(|c| c.call_id().to_string()) == consult.1
                    && matches!(
                        slot.consult_state,
                        teams_cli::calling::consult::Consult::Merging { .. }
                    )
            };
            // The chat and the merge go out without the call slot (the
            // consult stays merging meanwhile).
            let result = async {
                // Teams' getCallingConversationWith: the chat of everyone
                // in both calls, which the merged call takes as its group.
                let members = vec![my_mri?, first_peer.clone(), target.mri.clone()];
                let client = client?;
                let thread = api::create_group_chat(&client, &members, "").await?;
                tracing::info!(silent = first_leg.is_some(), "merging the held person in");
                let person = outgoing::MergePerson {
                    id: first_peer.clone(),
                    participant_id: uuid::Uuid::new_v4().to_string(),
                    display_name: Some(first_name.clone()).filter(|n| !n.is_empty()),
                    // Their leg in the held call: the service replaces it
                    // (silent); without it they are invited and ring.
                    replacement: first_leg.clone(),
                };
                let merge = {
                    let slot = call_slot().lock().await;
                    anyhow::ensure!(ours(&slot), "The consult ended");
                    slot.consult
                        .as_ref()
                        .map(|consult| consult.merge_in_request(&thread, &[person]))
                        .context("No consult call")?
                };
                merge.await?;
                anyhow::Ok(thread)
            }
            .await;
            let mut slot = call_slot().lock().await;
            // The consult may have ended while the merge was out (its
            // person hung up, and the first call was resumed): the calls
            // stay as they are.
            let still_merging = ours(&slot);
            match result {
                Ok(_) if !still_merging => {
                    tracing::info!("calls merged after the consult ended: nothing changes here");
                }
                Ok(thread) => {
                    tracing::info!("calls merged");
                    let (next, _) = slot.consult_state.step(Event::Done);
                    slot.consult_state = next;
                    slot.consult_tag = None;
                    // The consult call goes on as the group call; the held
                    // call is left.
                    let first_active = slot.active.take();
                    let first_outgoing = slot.outgoing.take();
                    // The held call's ends (it ends as we leave it, or as
                    // the service moves its person) aren't the group call's.
                    if let Some(c) = &first_active {
                        slot.supersede_answered(c.call_tag());
                    }
                    if let Some(call) = &first_outgoing {
                        slot.left_tags.push(call.call_tag().to_string());
                    }
                    slot.outgoing = slot.consult.take();
                    publish_consult(&qt, &slot);
                    drop(slot);
                    // A silent merge moves the person's leg out of the held
                    // call: leaving it before the service has done so loses
                    // the leg ("Replacement call was not found", measured),
                    // so leave it once the move is done.
                    let silent = first_leg.is_some();
                    runtime().spawn(async move {
                        if silent {
                            tokio::time::sleep(MERGE_LEAVE_DELAY).await;
                        }
                        if let Some(call) = first_outgoing {
                            let _ = call.hang_up().await;
                        }
                        if let Some(call) = first_active
                            && let Ok(auth) = CallAuth::load().await
                        {
                            let _ = auth.hang_up(call).await;
                        }
                        tracing::info!(silent, "left the held call after the merge");
                    });
                    let names = format!("{first_name}, {}", target.name);
                    let _ = qt.queue(move |_| {
                        calling::set_call_held(false);
                        calling::set_call_transfer("");
                        calling::set_call_peer(QString::from(names.as_str()));
                        calling::set_call_thread_id(QString::from(thread.as_str()));
                        core_status(QString::from(tr("Calls merged")));
                    });
                }
                Err(e) if !still_merging => {
                    tracing::info!("merge after the consult ended: {}", short_error(&e));
                }
                Err(e) => {
                    tracing::warn!("merge: {}", short_error(&e));
                    let (next, _) = slot.consult_state.step(Event::Failed);
                    slot.consult_state = next;
                    publish_consult(&qt, &slot);
                    let msg = tr("Couldn't merge calls");
                    let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
                }
            }
        });
    }

    /// Teams' roster people picker: ring `mri` into the call. A 1:1 call
    /// escalates first (Teams' CallEscalationService): the invitation names
    /// the group chat of everyone in the call, an existing one with exactly
    /// those people or a new one (getChatConversationWith), and the call
    /// goes on as that chat's group call. A group call invites into its own
    /// chat. Until they answer, they show as "Calling...".
    pub fn invite_to_call(self: Pin<&mut Self>, mri: &QString, name: &QString) {
        let (mri, name) = (mri.to_string(), name.to_string());
        let phone = is_phone_invitee(&mri);
        if mri.starts_with("4:") && !phone {
            tracing::info!("the picked number isn't a phone number; not rung");
        }
        if (teams_cli::identity::work_object_id(&mri).is_none() && !phone)
            || calling::call_state().to_string() != "connected"
        {
            return;
        }
        if phone {
            // A number (the picker's number row, TASK-0347): Teams first
            // asks whether it is a Teams user's
            // (beta/phone/numbers/{number}/teamsidentity) and rings that
            // user then; otherwise the number itself.
            let qt = self.qt_thread();
            // The call this is for: switching calls meanwhile drops it.
            let generation = CALL_GENERATION.load(Ordering::SeqCst);
            let peer = calling::call_peer_id().to_string();
            let thread = calling::call_thread_id().to_string();
            let placed_thread = self
                .rust()
                .call_ids
                .placed
                .as_ref()
                .map(|p| p.1.clone())
                .unwrap_or_default();
            let one_to_one = !calling::call_meeting();
            runtime().spawn(async move {
                let (user, me) = match mri.strip_prefix("4:").filter(|n| is_e164(n)) {
                    Some(number) => async {
                        let client = TeamsClient::new().await?;
                        let me = client.self_mri().unwrap_or_default();
                        let user = api::directory::phone_teams_identity(&client, number).await?;
                        anyhow::Ok((user, me))
                    }
                    .await
                    .unwrap_or_else(|e| {
                        tracing::debug!("number's Teams identity: {}", short_error(&e));
                        (None, String::new())
                    }),
                    None => (None, String::new()),
                };
                let teams_user = user.is_some();
                // (A 1:1 call placed from its chat may not know its other
                // person's id yet: its chat names them, as for escalation.)
                let peer = if one_to_one {
                    one_to_one_peer(
                        &peer,
                        &[placed_thread.as_str(), thread.as_str()],
                        teams_cli::identity::work_object_id(&me).unwrap_or_default(),
                    )
                } else {
                    String::new()
                };
                let Some(invitee) = dialed_number_invitee(&mri, user, &me, &peer) else {
                    tracing::info!("the number is yours or the other person's; not rung");
                    return;
                };
                tracing::info!(teams_user, "inviting a phone number");
                let _ = qt.queue(move |this| {
                    if CALL_GENERATION.load(Ordering::SeqCst) == generation {
                        this.invite_checked(invitee, name);
                    } else {
                        tracing::info!("the call changed before the number was rung; dropped");
                    }
                });
            });
            return;
        }
        self.invite_checked(mri, name);
    }

    /// [`Self::invite_to_call`] once the invitee is known: a person, or a
    /// number (`4:`) that isn't a Teams user's.
    pub(super) fn invite_checked(mut self: Pin<&mut Self>, mri: String, name: String) {
        if calling::call_state().to_string() != "connected" {
            return;
        }
        let mut invites: Vec<serde_json::Value> =
            serde_json::from_str(&calling::call_invites_json().to_string()).unwrap_or_default();
        let here = |m: &str| m.eq_ignore_ascii_case(&mri);
        // Retry on a row that says why they weren't added: rung again.
        invites.retain(|i| !(i["id"].as_str().is_some_and(here) && i.get("failed").is_some()));
        if invites.iter().any(|i| i["id"].as_str().is_some_and(here))
            || self.rust().roster.iter().any(|p| p.active && here(&p.id))
        {
            return;
        }
        invites.push(serde_json::json!({ "id": mri, "name": name }));
        calling::set_call_invites_json(QString::from(
            serde_json::Value::Array(invites).to_string().as_str(),
        ));
        // While a 1:1 call is turning into a group call, more people wait
        // for its group chat (else each would get a chat of its own).
        if self.rust().escalating {
            self.as_mut().rust_mut().queued_invites.push((mri, name));
            return;
        }
        self.start_invite(mri, name);
    }

    /// Send one invitation (see [`Self::invite_to_call`]).
    pub(super) fn start_invite(mut self: Pin<&mut Self>, mri: String, name: String) {
        let one_to_one = !calling::call_meeting();
        if one_to_one {
            self.as_mut().rust_mut().escalating = true;
        }
        let peer = calling::call_peer_id().to_string();
        let thread = calling::call_thread_id().to_string();
        // The placed call's chat (a 1:1 call's is its 1:1 chat).
        let placed_thread = self
            .rust()
            .call_ids
            .placed
            .as_ref()
            .map(|p| p.1.clone())
            .unwrap_or_default();
        // The chats that can be the call's: unnamed group chats, hidden
        // ones too (Teams' chatsWithUsers without a topic: with OST Test 1,
        // 2 and 3 in both "Release planning" and an unnamed chat they had
        // hidden, Teams took the unnamed one).
        let group_chats: Vec<String> = UNNAMED_GROUP_CHATS
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        // The call this is for: the chat lookup can take a while, and the
        // invitation goes to this call only.
        let generation = CALL_GENERATION.load(Ordering::SeqCst);
        let qt = self.qt_thread();
        // A group chat's call: someone who isn't in the chat is added to
        // it while they're rung, as Teams' CallingAddParticipantService
        // does (at the same time as the invitation, not before it; not in
        // a channel or a meeting's chat; never a number: Teams' `g` leaves
        // a PSTN invitee out of the chat).
        if !one_to_one && !thread.is_empty() && !is_phone_invitee(&mri) {
            let (qt, thread, mri) = (qt.clone(), thread.clone(), mri.clone());
            runtime().spawn(async move {
                // A call's start reads its chat a lot, and the chat service
                // throttles a thread's reads (429, "20Per10Secs" measured
                // right after a join): ask again as Teams' HTTP layer does.
                let result = retry_throttled(|| async {
                    let client = TeamsClient::new().await?;
                    api::msgactions::add_call_invitee_to_chat(&client, &thread, &mri).await
                })
                .await;
                match result {
                    Ok(added) => {
                        tracing::info!(added, "invitee and the call's chat");
                        if added {
                            let _ = qt.queue(move |mut this| {
                                if calling::call_thread_id().to_string() == thread {
                                    this.as_mut().load_call_chat_members();
                                }
                            });
                        }
                    }
                    Err(e) => {
                        tracing::warn!("add the invitee to the call's chat: {}", short_error(&e))
                    }
                }
            });
        }
        runtime().spawn(async move {
            let result = async {
                let thread = if one_to_one {
                    let client = TeamsClient::new().await?;
                    // The other person: the call's peer, else (a 1:1 call
                    // placed from its chat leaves no peer id behind) the
                    // other person of its 1:1 chat.
                    let me = client.self_mri().unwrap_or_default();
                    let peer = one_to_one_peer(
                        &peer,
                        &[placed_thread.as_str(), thread.as_str()],
                        teams_cli::identity::work_object_id(&me).unwrap_or_default(),
                    );
                    // (A number goes into the group chat Teams makes for
                    // the call too: its CallEscalationService asks for the
                    // chat with the peer, you and the invitee whoever that
                    // is; Teams desktop's chat for OST Test 2 and a number
                    // lists the number, 2026-12-06.)
                    let targets: Vec<serde_json::Value> = [&peer, &mri]
                        .into_iter()
                        .map(|m| {
                            invitee_target(m).with_context(|| {
                                format!(
                                    "Not a person in the organization ({})",
                                    m.split(':').next().unwrap_or_default()
                                )
                            })
                        })
                        .collect::<anyhow::Result<_>>()?;
                    picked_conversation(&client, &targets, &group_chats).await?
                } else {
                    thread
                };
                let people = std::slice::from_ref(&mri);
                let auth = answered_call_auth().await;
                // In the call's queue, sent without the call slot.
                let mut ended = false;
                let invited = media_op(|slot, queue| {
                    if CALL_GENERATION.load(Ordering::SeqCst) != generation {
                        ended = true;
                        return None;
                    }
                    Some(match shown_media(slot, queue)? {
                        MediaCall::Answered(call) => MediaOp::Answered(match loaded_auth(&auth) {
                            Ok(auth) => call.invite_people_op(auth, &thread, people),
                            Err(e) => Op::fail(e),
                        }),
                        MediaCall::Placed(call) => {
                            MediaOp::Placed(call.invite_people_op(&thread, people))
                        }
                    })
                })
                .await;
                if ended {
                    anyhow::bail!("The call ended before the invitation went out");
                }
                invited.context("No call to invite into")??;
                anyhow::Ok(thread)
            }
            .await;
            let _ = qt.queue(move |mut this| {
                if CALL_GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                match result {
                    Ok(thread) => {
                        tracing::info!(escalated = one_to_one, "invited into the call");
                        if one_to_one {
                            this.as_mut().call_escalated(&thread, &name);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("invite into the call: {}", short_error(&e));
                        this.as_mut().invite_ended(&mri);
                    }
                }
                if one_to_one {
                    this.as_mut().rust_mut().escalating = false;
                    // Those who waited: into the group call now (or, if
                    // it didn't escalate, the next one escalates it).
                    let queued = std::mem::take(&mut this.as_mut().rust_mut().queued_invites);
                    let mut rest = queued.into_iter();
                    while let Some((m, n)) = rest.next() {
                        this.as_mut().start_invite(m, n);
                        if this.rust().escalating {
                            this.as_mut().rust_mut().queued_invites.extend(rest);
                            break;
                        }
                    }
                }
            });
        });
    }

    /// A 1:1 call became a group call on `thread` (we invited `name`, or
    /// the other person invited someone: `name` empty): the window takes
    /// the group call's layout, People pane and chat, and Teams' title,
    /// the others' names.
    pub(super) fn call_escalated(mut self: Pin<&mut Self>, thread: &str, name: &str) {
        let peer = calling::call_peer().to_string();
        let title = [peer, name.to_string()]
            .into_iter()
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        calling::set_call_peer(QString::from(title.as_str()));
        self.as_mut().rust_mut().call_title_from_chat = true;
        calling::set_call_thread_id(QString::from(thread));
        calling::set_call_group(true);
        calling::set_call_meeting(true);
        self.as_mut().load_call_chat_members();
        CHAT.with(|c| c.reload_chats());
    }

    /// Someone we invited joined, declined or wasn't reached: they stop
    /// showing as "Calling...".
    /// Someone invited wasn't added: their row says why ("declined",
    /// "noResponse", "addingFailed") with Retry for a while, then goes
    /// (Teams' leaving participant).
    pub(super) fn invite_failed(self: Pin<&mut Self>, mri: &str, reason: &str) {
        let mut invites: Vec<serde_json::Value> =
            serde_json::from_str(&calling::call_invites_json().to_string()).unwrap_or_default();
        let mut found = false;
        for i in invites.iter_mut() {
            if i["id"]
                .as_str()
                .is_some_and(|m| m.eq_ignore_ascii_case(mri))
            {
                i["failed"] = serde_json::json!(reason);
                found = true;
            }
        }
        if !found {
            return;
        }
        calling::set_call_invites_json(QString::from(
            serde_json::Value::Array(invites).to_string().as_str(),
        ));
        let (qt, mri, generation) = (self.qt_thread(), mri.to_string(), call_generation());
        runtime().spawn(async move {
            tokio::time::sleep(INVITE_FAILED_SHOWN).await;
            let _ = qt.queue(move |this| {
                // (Unless they were rung again meanwhile.)
                let still = serde_json::from_str::<Vec<serde_json::Value>>(
                    &calling::call_invites_json().to_string(),
                )
                .unwrap_or_default()
                .iter()
                .any(|i| {
                    i["id"]
                        .as_str()
                        .is_some_and(|m| m.eq_ignore_ascii_case(&mri))
                        && i.get("failed").is_some()
                });
                if call_generation() == generation && still {
                    this.invite_ended(&mri)
                }
            });
        });
    }

    pub(super) fn invite_ended(self: Pin<&mut Self>, mri: &str) {
        let mut invites: Vec<serde_json::Value> =
            serde_json::from_str(&calling::call_invites_json().to_string()).unwrap_or_default();
        let before = invites.len();
        invites.retain(|i| {
            !i["id"]
                .as_str()
                .is_some_and(|m| m.eq_ignore_ascii_case(mri))
        });
        if invites.len() != before {
            calling::set_call_invites_json(QString::from(
                serde_json::Value::Array(invites).to_string().as_str(),
            ));
        }
    }

    pub fn consult_end(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let mut slot = call_slot().lock().await;
            if let Some(cancel) = slot.cancel_consult.take() {
                let _ = cancel.send(());
            }
            let call = slot.consult.take();
            let resume = consult_ended(&qt, &mut slot);
            drop(slot);
            if let Some(first) = resume {
                resume_first(&qt, &first).await;
            }
            if let Some(call) = call {
                tracing::info!("consult call ended");
                if let Err(e) = call.hang_up().await {
                    tracing::warn!("consult hang up failed: {}", short_error(&e));
                }
            }
        });
    }

    pub fn send_dtmf(self: Pin<&mut Self>, key: &QString) {
        let Some(k) = key.to_string().chars().next() else {
            return;
        };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let slot = call_slot().lock().await;
            let result = match (slot.active.as_ref(), slot.outgoing.as_ref()) {
                (Some(c), _) => c.send_dtmf(k),
                (None, Some(c)) => c.send_dtmf(k),
                _ => Err(anyhow::anyhow!("No call")),
            };
            drop(slot);
            if let Err(e) = result {
                let _ = qt.queue(move |_| {
                    core_status(QString::from(
                        tr("Dial pad: %1").replace("%1", &short_error(&e)).as_str(),
                    ));
                });
            }
        });
    }

    /// Invitations of the call shown are let go (it ended, or call
    /// waiting switched calls): their pending UI, queue and escalation.
    pub(super) fn forget_invites(mut self: Pin<&mut Self>) {
        calling::set_call_invites_json(QString::default());
        self.as_mut().rust_mut().escalating = false;
        self.as_mut().rust_mut().queued_invites.clear();
        // Invitations still on their way were for this call.
        CALL_GENERATION.fetch_add(1, Ordering::SeqCst);
        // So was a busy camera's count (note_camera_start, by generation).
        self.as_mut().set_call_camera_busy(false);
    }

    /// Show the call as over; the UI fades it out from "ended".
    pub(super) fn end_call_ui(mut self: Pin<&mut Self>) {
        teams_cli::calling::meeting_media::clear_control_role();
        // The call's meeting capability and compliance recorders end with
        // it (a compliance bot still recording when we left included).
        reset_meeting_policy_state();
        // Nobody controls our screen once the call is over (the injector
        // stops now, not when the window's sharing state catches up).
        presenting::set_control_granted(false);
        self.as_mut().forget_invites();
        calling::set_call_remote_frame(QString::default());
        calling::set_call_group(false);
        self.as_mut().rust_mut().call_title_from_chat = false;
        // A room ended (or was left): the main meeting's kept conversation
        // waits a little for the way back, then is left.
        leave_kept_main_later();
        self.as_mut().rust_mut().presenting_viewing = None;
        self.as_mut().rust_mut().presenting_known.clear();
        self.as_mut().rust_mut().presenting.control = Default::default();
        self.as_mut().content_reset();
        if calling::call_test() && calling::call_test_report().is_empty() {
            let watch = echo_watch()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            let mut report = watch.map(|w| w.report).unwrap_or_default();
            let (inputs, outputs) = teams_cli::calling::audio::list_devices();
            if inputs.is_empty() {
                report.note(teams_cli::calling::echo_report::Event::NoMics);
            }
            if outputs.is_empty() {
                report.note(teams_cli::calling::echo_report::Event::NoSpeakers);
            }
            let camera = test_camera();
            report.finish(camera.is_some(), calling::call_muted(), false);
            let (default_mic, default_speaker) = teams_cli::calling::audio::default_devices();
            let settings = load_settings();
            let chosen = |key: &str, default: Option<String>| {
                settings
                    .get(key)
                    .and_then(|v| v.as_str())
                    .filter(|d| !d.is_empty() && *d != "default")
                    .map(str::to_string)
                    .or(default)
            };
            let rows = teams_cli::calling::echo_report::rows(
                &report,
                chosen("micDevice", default_mic).as_deref(),
                chosen("speakerDevice", default_speaker).as_deref(),
                camera.map(|c| c.1).as_deref(),
            );
            tracing::info!(report = %rows, "test call report");
            calling::set_call_test_report(QString::from(rows.to_string().as_str()));
        }
        calling::set_call_held(false);
        calling::set_call_held_by_peer(false);
        // The next call's media path starts afresh (the reconnect watch).
        teams_cli::calling::call_health::forget_path();
        calling::set_call_e2ee(false);
        calling::set_call_e2ee_numbers(QString::default());
        calling::set_call_can_park(false);
        calling::set_call_park_code(QString::default());
        calling::set_call_transfer("");
        calling::set_call_held_call_json(QString::default());
        calling::set_call_held_calls_json(QString::default());
        calling::set_call_continues(false);
        calling::set_call_voicemail(false);
        calling::set_call_attendant_test(false);
        calling::set_call_can_dtmf(false);
        calling::set_call_hand_raised(false);
        // A raise or lower the ended call never confirmed, and its roster's
        // hand and speakers, end with it.
        self.as_mut().rust_mut().hand_pending = None;
        self.as_mut().rust_mut().roster_hand = false;
        calling::set_call_speakers_json(QString::default());
        if !calling::call_state().is_empty() {
            // (The pre-join's Cancel while Connecting: no ended call to
            // show, straight back to no call.)
            let quiet = END_QUIETLY.load(std::sync::atomic::Ordering::SeqCst);
            calling::set_call_state(QString::from(if quiet { "" } else { "ended" }));
        }
        calling::set_call_camera_on(false);
        self.as_mut().clear_camera_failed();
        calling::set_call_network_strength(QString::from("Good"));
        calling::set_call_can_video(false);
        calling::set_call_can_share(false);
        calling::set_call_sharing(false);
        calling::set_call_share_meeting(QString::default());
        calling::set_call_sharing_server_muted(false);
    }

    /// The call quality survey's opt-in (Settings ▸ Privacy: Surveys on,
    /// as Teams asks only then, and OST's "Ask me about call quality"),
    /// and whether the harness asks every time (--cqf-always or
    /// OST_CQF_ALWAYS=1, for tests on a machine whose settings file other
    /// instances share; it opts in too).
    pub(super) fn cqf_opt_in(&self) -> (bool, bool) {
        // Teams' synced userEnableSurveysNotification, on unless "false".
        let surveys_on = serde_json::from_str::<serde_json::Value>(&settings::settings_json())
            .ok()
            .and_then(|v| {
                v.pointer("/props/userEnableSurveysNotification")
                    .and_then(|x| x.as_str())
                    .map(|x| x != "false")
            })
            .unwrap_or(true);
        let always = cfg!(feature = "test-harness")
            && (std::env::args().any(|a| a == "--cqf-always")
                || std::env::var("OST_CQF_ALWAYS").as_deref() == Ok("1"));
        let opted_in = surveys_on
            && (always
                || load_settings()
                    .get("callQualitySurvey")
                    .and_then(|v| v.as_str())
                    == Some("true"));
        (opted_in, always)
    }

    pub fn call_quality_survey(mut self: Pin<&mut Self>, kind: &QString, video: bool) -> QString {
        use teams_cli::calling::quality_survey as cqf;
        if !teams_cli::policy::current().feedback_allowed() {
            return QString::default();
        }
        let kind = cqf::CallKind::parse(&kind.to_string());
        let (opted_in, always) = self.cqf_opt_in();
        let rand = |n: usize| (uuid::Uuid::new_v4().as_u128() % n.max(1) as u128) as usize;
        let roll = rand(1_000_000) as f64 / 1_000_000.0;
        let asked =
            opted_in && (cqf::sampled(kind, roll) || (always && kind.sampling_rate() > 0.0));
        tracing::info!(opted_in, asked, ?kind, "call quality survey");
        if !asked {
            return QString::default();
        }
        // The call's media as Call health last showed it.
        self.as_mut().rust_mut().cqf_metrics = Self::call_health_metrics();
        QString::from(cqf::questionnaire(kind, video, rand).to_string().as_str())
    }

    pub fn call_short_survey(
        mut self: Pin<&mut Self>,
        kind: &QString,
        connected_ms: i32,
        since_start_s: i32,
    ) -> QString {
        use teams_cli::calling::quality_survey as cqf;
        if !teams_cli::policy::current().feedback_allowed() {
            return QString::default();
        }
        let kind = cqf::CallKind::parse(&kind.to_string());
        let (opted_in, _) = self.cqf_opt_in();
        if !opted_in || !cqf::is_short_call(kind, connected_ms.max(0) as u64) {
            return QString::default();
        }
        let rand = |n: usize| (uuid::Uuid::new_v4().as_u128() % n.max(1) as u128) as usize;
        let Some(q) = cqf::short_questionnaire(kind, since_start_s.max(0) as u64, rand) else {
            return QString::default();
        };
        tracing::info!(?kind, connected_ms, "short call prompt");
        self.as_mut().rust_mut().cqf_metrics = Self::call_health_metrics();
        QString::from(q.to_string().as_str())
    }

    pub fn call_quality_details(
        &self,
        kind: &QString,
        duration_s: i32,
        reasons_json: &QString,
    ) -> QString {
        use teams_cli::calling::quality_survey as cqf;
        let reasons: Vec<String> =
            serde_json::from_str(&reasons_json.to_string()).unwrap_or_default();
        QString::from(
            cqf::report_details(
                cqf::CallKind::parse(&kind.to_string()),
                duration_s.max(0) as u64,
                &reasons,
                &self.cqf_metrics,
            )
            .as_str(),
        )
    }

    /// The call's chat members (a meeting's or group's thread).
    /// A meeting joined by its ID learns its chat only from the join's
    /// answer or, held in the lobby, from the update that admits us: take
    /// it then, with what an ordinary join knows from its link (Teams
    /// titles the meeting with the chat's topic): the title, the full
    /// join link (Controls, meeting options) and the chat's members.
    pub(super) fn adopt_meeting_chat(mut self: Pin<&mut Self>, thread: &str) {
        if thread.is_empty() || !calling::call_thread_id().is_empty() {
            return;
        }
        tracing::info!("the meeting's chat named after joining by its ID");
        calling::set_call_thread_id(QString::from(thread));
        self.as_mut().load_call_chat_members();
        let qt = self.qt_thread();
        let thread = thread.to_string();
        runtime().spawn(async move {
            // The join's answer names the meeting's full link (its
            // organizer and tenant) and subject, as Teams takes them from
            // the meeting's details: Controls works even when the chat
            // can't be read (throttled).
            let joined = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .and_then(|c| c.meeting_info());
            let join_link = joined.as_ref().and_then(|i| {
                outgoing::MeetingLink::for_chat(&thread, &i.full_join_url, &i.organizer_id, &i.tenant_id)
            });
            let join_title = joined.map(|i| i.title).filter(|t| !t.is_empty());
            let props = async {
                let client = TeamsClient::new().await?;
                api::tab_add::thread_properties(&client, &thread).await
            }
            .await;
            let (topic, link) = match props {
                Ok(props) => {
                    let topic = props["topic"]
                        .as_str()
                        .filter(|t| !t.is_empty())
                        .map(str::to_string);
                    // The chat's `meeting` property (JSON in a string):
                    // its join link, else the organizer and tenant.
                    let meeting: serde_json::Value = props["meeting"]
                        .as_str()
                        .and_then(|m| serde_json::from_str(m).ok())
                        .unwrap_or_default();
                    let s = |k: &str| meeting[k].as_str().unwrap_or_default();
                    (
                        topic.or(join_title),
                        join_link.or_else(|| {
                            outgoing::MeetingLink::for_chat(&thread, s("meetingJoinUrl"), s("organizerId"), s("tenantId"))
                        }),
                    )
                }
                Err(e) => {
                    tracing::info!(from_join = join_link.is_some(), "meeting chat properties: {}", short_error(&e));
                    (join_title, join_link)
                }
            };
            if topic.is_none() && link.is_none() {
                return;
            }
            let _ = qt.queue(move |mut this| {
                if calling::call_thread_id().to_string() != thread {
                    return;
                }
                if let Some(topic) = topic {
                    calling::set_call_peer(QString::from(topic.as_str()));
                }
                if let Some(link) = link {
                    let enc = |t: &str| t.replace(':', "%3a").replace('@', "%40");
                    let (o, t) = (
                        link.organizer_id.clone().unwrap_or_default(),
                        link.tenant_id.clone().unwrap_or_default(),
                    );
                    let url = format!(
                        "https://teams.microsoft.com/l/meetup-join/{}/{}?context=%7b%22Tid%22%3a%22{t}%22%2c%22Oid%22%3a%22{o}%22%7d",
                        enc(&link.thread_id),
                        link.message_id
                    );
                    this.as_mut().rust_mut().last_join.0 = QString::from(url.as_str());
                    calling::set_call_options_url(QString::from(
                        link.options_url().unwrap_or_default().as_str(),
                    ));
                    this.as_mut().load_meeting_controls();
                }
            });
        });
    }

    pub(super) fn load_call_chat_members(self: Pin<&mut Self>) {
        let thread = calling::call_thread_id().to_string();
        calling::set_call_chat_members_json(QString::from("[]"));
        // Another meeting's People pane extras go; this meeting's stay (an
        // invite reloads the chat's members, not the invitees).
        let extras_thread = serde_json::from_str::<serde_json::Value>(
            &calling::call_roster_extras_json().to_string(),
        )
        .ok()
        .and_then(|v| v["thread"].as_str().map(str::to_string))
        .unwrap_or_default();
        if extras_thread != thread {
            calling::set_call_roster_extras_json(QString::from("{}"));
        }
        if thread.is_empty() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = members_with_presence(&thread).await;
            let _ = qt.queue(move |this| {
                if calling::call_thread_id().to_string() != thread {
                    return;
                }
                match result {
                    Ok(text) => {
                        // An escalated call: titled with the others in
                        // its chat ("OST Test 2, OST Test 3").
                        if this.rust().call_title_from_chat {
                            let mut names: Vec<String> =
                                serde_json::from_str::<Vec<serde_json::Value>>(&text)
                                    .unwrap_or_default()
                                    .iter()
                                    .filter(|m| m["me"].as_bool() != Some(true))
                                    .filter_map(|m| m["name"].as_str().map(str::to_string))
                                    .filter(|n| !n.is_empty())
                                    .collect();
                            names.sort();
                            if !names.is_empty() {
                                calling::set_call_peer(QString::from(names.join(", ").as_str()));
                            }
                        }
                        calling::set_call_chat_members_json(QString::from(text.as_str()))
                    }
                    Err(e) => tracing::info!("call chat members unavailable: {}", short_error(&e)),
                }
            });
        });
    }

    pub fn report_meeting(self: Pin<&mut Self>, comment: &QString, reported_json: &QString) {
        let thread = calling::call_thread_id().to_string();
        self.send_meeting_report(thread, None, comment.to_string(), reported_json.to_string());
    }

    /// Send a meeting's security report: the call's (its id and meeting)
    /// when `chat_ical` is None, else a meeting chat's.
    pub(super) fn send_meeting_report(
        self: Pin<&mut Self>,
        thread: String,
        chat_ical: Option<String>,
        comment: String,
        reported_json: String,
    ) {
        let reported: Vec<String> = serde_json::from_str(&reported_json).unwrap_or_default();
        chat::set_report_result(QString::from("sending"));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let (call_id, ical) = match chat_ical {
                Some(ical) => (String::new(), ical),
                None => match call_slot().lock().await.outgoing.as_ref() {
                    Some(c) => (
                        c.call_id().to_string(),
                        c.meeting_info().map(|i| i.ical_uid).unwrap_or_default(),
                    ),
                    None => (String::new(), String::new()),
                },
            };
            let result = async {
                let client = TeamsClient::new().await?;
                api::msgactions::report_meeting(
                    &client, &thread, &call_id, &ical, &reported, &comment,
                )
                .await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("meeting report failed: {}", short_error(e));
            }
            let _ = qt.queue(move |_| {
                chat::set_report_result(QString::from(if result.is_ok() { "ok" } else { "error" }));
            });
        });
    }

    pub fn client_ring(&self) -> QString {
        QString::from(api::ecs::ring().as_str())
    }

    pub fn room_devices(&self) -> QString {
        let meeting_room_mode = load_settings()
            .get("pushToRoomAudio")
            .and_then(|v| v.as_str())
            != Some("false");
        let rooms = teams_cli::calling::room_devices::find(meeting_room_mode);
        QString::from(serde_json::to_string(&rooms).unwrap_or_default().as_str())
    }

    pub fn tenant_rooms(&self, query: &QString) {
        let query = query.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let q = query.trim().to_string();
            let result = async {
                let client = TeamsClient::new().await?;
                let rooms =
                    teams_cli::api::rooms::rooms(&client, (!q.is_empty()).then_some(q.as_str()))
                        .await?;
                anyhow::Ok(
                    rooms_json(
                        &client,
                        rooms
                            .into_iter()
                            .map(|r| (r.mri, r.name, r.email))
                            .collect(),
                    )
                    .await,
                )
            }
            .await;
            let json = match result {
                Ok(j) => j,
                Err(e) => {
                    tracing::info!("rooms: {}", short_error(&e));
                    "[]".to_string()
                }
            };
            tracing::info!(query_len = query.chars().count(), "rooms found");
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .tenant_rooms_ready(QString::from(query.as_str()), QString::from(json.as_str()))
            });
        });
    }

    pub fn better_together_answer(&self, accept: bool) {
        crate::better_together::answer(accept);
    }

    pub fn room_remote_open(&self, room_mri: &QString, room_name: &QString) {
        if !teams_cli::policy::current().teams_rooms_allowed() {
            return;
        }
        crate::room_remote::open(
            room_mri.to_string(),
            room_name.to_string(),
            calling::call_thread_id().to_string(),
        );
    }

    pub fn room_remote_command(&self, name: &QString) {
        crate::room_remote::command(name.to_string());
    }

    pub fn room_remote_close(&self) {
        crate::room_remote::close();
    }

    pub fn nearby_rooms(&self, scan: bool) -> QString {
        // Teams Rooms proximity turned off by the organization's policy: no
        // Bluetooth scan, no lookups.
        if !teams_cli::policy::current().teams_rooms_allowed() {
            return QString::from(
                r#"{"supported":false,"radioOn":false,"rooms":[],"managed":true}"#,
            );
        }
        crate::room_ble::set_scanning(scan);
        let (state, beacons) = crate::room_ble::snapshot();
        let names = room_names();
        let activity = ROOM_ACTIVITY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let unknown: Vec<String> = beacons
            .iter()
            .map(|b| b.mri.clone())
            .filter(|m| !names.contains_key(m))
            .collect();
        // Known rooms' presence is read again after 30 s (Teams' list
        // follows the rooms' presence).
        let stale: Vec<String> = beacons
            .iter()
            .map(|b| b.mri.clone())
            .filter(|m| {
                names.contains_key(m)
                    && activity
                        .get(m)
                        .is_none_or(|(_, at)| at.elapsed() > std::time::Duration::from_secs(30))
            })
            .collect();
        if !stale.is_empty() {
            // Marked read now so the next poll doesn't ask again.
            let mut a = ROOM_ACTIVITY.lock().unwrap_or_else(|e| e.into_inner());
            for m in &stale {
                let old = a.get(m).map(|x| x.0.clone()).unwrap_or_default();
                a.insert(m.clone(), (old, std::time::Instant::now()));
            }
        }
        if !unknown.is_empty() || !stale.is_empty() {
            runtime().spawn(async move {
                let Ok(client) = TeamsClient::new().await else {
                    return;
                };
                let all: Vec<String> = unknown.iter().chain(stale.iter()).cloned().collect();
                let presences = teams_cli::api::presence::get_presences(client.http(), &all)
                    .await
                    .unwrap_or_default();
                let found = if unknown.is_empty() {
                    Vec::new()
                } else {
                    teams_cli::api::directory::short_profiles(&client, &unknown)
                        .await
                        .unwrap_or_default()
                };
                let mut cache = ROOM_NAMES.lock().unwrap_or_else(|e| e.into_inner());
                for (mri, name) in found {
                    let status = presences
                        .iter()
                        .find(|p| p.mri == mri)
                        .map(|p| p.availability.clone())
                        .unwrap_or_default();
                    cache.insert(mri, (name, status));
                }
                for mri in &stale {
                    if let (Some(p), Some(entry)) =
                        (presences.iter().find(|p| &p.mri == mri), cache.get_mut(mri))
                    {
                        entry.1 = p.availability.clone();
                    }
                }
                let mut a = ROOM_ACTIVITY.lock().unwrap_or_else(|e| e.into_inner());
                for p in &presences {
                    a.insert(
                        p.mri.clone(),
                        (p.activity.clone(), std::time::Instant::now()),
                    );
                }
            });
        }
        let rooms: Vec<serde_json::Value> = beacons
            .iter()
            .filter_map(|b| {
                let (name, status) = names.get(&b.mri)?;
                let activity = activity.get(&b.mri).map(|a| a.0.clone()).unwrap_or_default();
                Some(serde_json::json!({"mri": b.mri, "name": name, "status": status, "activity": activity, "code": b.code, "adjacent": b.adjacent, "rssi": b.rssi}))
            })
            .collect();
        let v = serde_json::json!({"supported": state.supported, "radioOn": state.radio_on, "rooms": rooms});
        QString::from(v.to_string().as_str())
    }

    pub fn add_room_to_meeting(&self, mri: &QString, name: &QString, code: i32) {
        let (mri, name) = (mri.to_string(), name.to_string());
        // Teams looks the room up in its Bluetooth table when adding it,
        // however it was picked: heard nearby, its code goes along.
        let code = u16::try_from(code).ok().or_else(|| {
            crate::room_ble::snapshot()
                .1
                .into_iter()
                .find(|b| b.mri == mri)
                .and_then(|b| b.code)
        });
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // The room's address for our endpoint's meetingRoom (Teams
            // publishes {email, mri} once it adds the room).
            let email = match TeamsClient::new().await {
                Ok(client) => {
                    api::directory::short_profile_records(&client, std::slice::from_ref(&mri))
                        .await
                        .ok()
                        .and_then(|r| r.into_iter().next())
                        .and_then(|r| {
                            r.get("email")
                                .or_else(|| r.get("userPrincipalName"))
                                .and_then(|e| e.as_str())
                                .map(str::to_string)
                        })
                        .unwrap_or_default()
                }
                Err(_) => String::new(),
            };
            // In the call's queue, sent without the call slot; the
            // meetingRoom then goes to the same meeting.
            let generation = call_generation();
            let mut asked = String::new();
            let Some(added) = outgoing_op(|call| {
                asked = call.call_id().to_string();
                call.add_room_op(&mri, &name, code, false)
            })
            .await
            else {
                return;
            };
            if let Err(e) = added {
                tracing::warn!("adding the room: {}", short_error(&e));
                let text = short_error(&e);
                let _ = qt.queue(move |mut this| {
                    if call_generation() == generation {
                        this.as_mut()
                            .room_add_result(false, QString::from(text.as_str()))
                    }
                });
                return;
            }
            let meeting_room = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .filter(|call| call.call_id() == asked)
                .map(|call| call.publish_meeting_room_request(&mri, &email));
            if let Some(request) = meeting_room
                && let Err(e) = request.await
            {
                tracing::warn!("joined in the room: {}", short_error(&e));
            }
        });
    }

    pub fn prepare_sharing_bar(&self) -> bool {
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_toolbar_prepare(SHARING_BAR_TITLE.as_ptr()) }
    }

    pub fn place_sharing_bar(&self, x: i32, y: i32) {
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_toolbar_place(SHARING_BAR_TITLE.as_ptr(), x, y) }
    }

    /// Room mode: a room remote mutes or unmutes the room's mic (Teams
    /// Rooms' MuteToggleCommand; unmuting a room without audio turns its
    /// audio on).
    pub fn room_remote_set_muted(self: Pin<&mut Self>, mute: bool) {
        if !mute && !calling::call_has_audio() {
            self.turn_audio_on();
        } else if calling::call_muted() != mute {
            self.toggle_mute();
        }
    }

    /// Room mode: a room remote turns the speaker up or down a step of 10
    /// (Teams Rooms' VolumeCommand: up to the next ten, down to the one
    /// before, never below 1).
    pub fn room_remote_volume(self: Pin<&mut Self>, up: bool) {
        let now = teams_cli::calling::audio::speaker_volume() as i32;
        let next = teams_cli::api::room_remote::volume_step(now, up);
        tracing::info!(now, next, "room remote: speaker volume");
        teams_cli::calling::audio::set_speaker_volume(next as u32);
    }

    pub(super) fn show_captions(
        mut self: Pin<&mut Self>,
        rows: Vec<teams_cli::calling::transcript::Entry>,
    ) {
        let now = teams_cli::clock::now_ms();
        teams_cli::calling::transcript::merge_captions(
            &mut self.as_mut().rust_mut().captions,
            rows,
            now,
        );
        self.publish_captions();
    }

    /// Every 500 ms: Teams' sign language detection runs while we are a
    /// Signer in a meeting with the camera on (its model fetched on first
    /// need); its start / still signing / stop events go to the meeting on
    /// the data channel, and to our own tile (Teams' local echo).
    pub(super) fn sign_detection_tick(mut self: Pin<&mut Self>) {
        self.as_mut().sign_detection_step();
        // The call ended, or we are no longer a Signer: the ticker stops
        // (review H-7: it ran for the rest of the session). The next
        // meeting's sign language state starts it again.
        if (!self.rust().sign_signer || calling::call_state().to_string().is_empty())
            && let Some(run) = self.as_mut().rust_mut().sign_ticker.take()
        {
            run.store(false, std::sync::atomic::Ordering::SeqCst);
            tracing::info!("sign language detection ticker stopped");
        }
    }

    pub(super) fn sign_detection_step(mut self: Pin<&mut Self>) {
        use teams_cli::calling::sign_detection as sd;
        let on = self.rust().sign_signer
            && calling::call_camera_on()
            && calling::call_meeting()
            && calling::call_state().to_string() == "connected";
        if on != sd::enabled() {
            tracing::info!(on, ready = sd::ready(), "sign language detection");
            sd::set_enabled(on);
        }
        if on
            && !sd::ready()
            && self
                .as_mut()
                .rust_mut()
                .sign_model_retry
                .try_start(sd::now_ms())
        {
            let qt = self.qt_thread();
            runtime().spawn(async move {
                let result = sd::prepare(&cache_base()).await;
                let _ = qt.queue(move |mut this| {
                    let retry = &mut this.as_mut().rust_mut().sign_model_retry;
                    match result {
                        Ok(()) => retry.succeeded(),
                        Err(e) => {
                            let wait = retry.failed(sd::now_ms());
                            tracing::warn!(
                                failures = retry.failures(),
                                retry_in_s = wait / 1000,
                                "sign language detection unavailable: {}",
                                short_error(&e)
                            );
                        }
                    }
                });
            });
        }
        let messages = sd::tick(sd::now_ms());
        if messages.is_empty() {
            return;
        }
        let me = core_user_mri();
        for m in &messages {
            tracing::info!(
                signed = m.signed,
                duration_ms = m.duration_ms,
                "sign language event sent"
            );
            self.as_mut().set_signing(&me, m.signed);
        }
        runtime().spawn(async move {
            if let Some(call) = call_slot().lock().await.outgoing.as_ref() {
                for m in messages {
                    call.send_sign_language(m.signed, m.duration_ms);
                }
            }
        });
    }

    /// Teams' updateActiveSigners: `mri` is (or no longer is) actively
    /// signing.
    pub(super) fn set_signing(mut self: Pin<&mut Self>, mri: &str, detected: bool) {
        let mut set = self.rust().active_signers.clone();
        let had = set.iter().any(|m| m == mri);
        if detected == had {
            return;
        }
        if detected {
            set.push(mri.to_string());
        } else {
            set.retain(|m| m != mri);
        }
        tracing::info!(detected, signers = set.len(), "active signers");
        let json = serde_json::to_string(&set).unwrap_or_else(|_| "[]".into());
        self.as_mut().rust_mut().active_signers = set;
        calling::set_call_signing_json(QString::from(json.as_str()));
    }

    /// Someone's real-time text arrived from data source `source`.
    pub(super) fn receive_rtt(
        mut self: Pin<&mut Self>,
        source: u32,
        text: String,
        own_source: Option<u32>,
    ) {
        let (user_id, name) = self
            .rust()
            .roster
            .iter()
            .find(|p| p.data_sources.contains(&i64::from(source)))
            .map(|p| (p.id.clone(), p.name.clone()))
            .unwrap_or_default();
        let now = teams_cli::clock::now_ms();
        let updates = self
            .as_mut()
            .rust_mut()
            .rtt_lines
            .receive(source, &user_id, &name, &text, now);
        if !calling::call_rtt_on() && updates.iter().any(|u| !u.text.is_empty()) {
            self.as_mut().turn_rtt_on(false);
        }
        if !calling::call_rtt_on() {
            return;
        }
        // You, typing on another device: Teams empties this one's box.
        let me = core_user_mri();
        let mine_elsewhere = updates.iter().any(|u| {
            u.user_id.eq_ignore_ascii_case(&me)
                && Some(u.source) != own_source
                && !u.text.is_empty()
        });
        self.as_mut().show_rtt(updates);
        if mine_elsewhere && !self.rust().rtt_box.is_empty() {
            self.as_mut().rust_mut().rtt_box.clear();
            self.as_mut().rtt_input_cleared();
        }
    }

    pub fn content_camera_close(self: Pin<&mut Self>) {
        if content_camera()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .is_some()
        {
            tracing::info!("content camera: dialog closed");
        }
    }

    pub fn content_camera_apply(self: Pin<&mut Self>, effects: &QString) {
        let v: serde_json::Value = serde_json::from_str(&effects.to_string()).unwrap_or_default();
        let mut quad = ost_vfx::content_camera::NO_QUAD;
        if let Some(q) = v["normalizedQuad"].as_array() {
            for (i, x) in q.iter().take(8).enumerate() {
                quad[i] = x.as_f64().unwrap_or(0.0) as f32;
            }
        }
        let o = ost_vfx::content_camera::Options {
            quad_enabled: v["quadEnabled"].as_bool().unwrap_or(false),
            cleanup_enabled: v["cleanupEnabled"].as_bool().unwrap_or(false),
            zoom_enabled: v["zoomEnabled"].as_bool().unwrap_or(false),
            normalized_quad: quad,
        };
        if let Some(c) = content_camera()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            c.apply(o);
        }
    }

    pub fn content_camera_rotate(self: Pin<&mut Self>) {
        if let Some(c) = content_camera()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            c.rotate();
        }
    }

    pub fn content_camera_state(self: Pin<&mut Self>) -> QString {
        let slot = content_camera().lock().unwrap_or_else(|e| e.into_inner());
        let Some(c) = slot.as_ref() else {
            return QString::default();
        };
        let st = c.state();
        QString::from(
            serde_json::json!({
                "quadEnabled": st.quad_enabled,
                "cleanupEnabled": st.cleanup_enabled,
                "zoomEnabled": st.zoom_enabled,
                "quadDetails": {
                    "normalizedQuad": st.normalized_quad,
                    "quadStable": st.quad_stable,
                    "frameSize": { "width": st.frame_size.0, "height": st.frame_size.1 },
                },
                "rotation": st.rotation,
                "frames": c.frames(),
                "ended": c.ended(),
                "pending": c.pending(),
            })
            .to_string()
            .as_str(),
        )
    }

    pub fn set_join_muted(self: Pin<&mut Self>, muted: bool) {
        JOIN_MUTED.store(muted, Ordering::SeqCst);
    }

    pub fn use_no_audio(self: Pin<&mut Self>) {
        calling::set_call_has_audio(false);
        // Media only: nothing sent or played, the call stays as it is. Its
        // own state, not a hold: a resume (a call waiting, a breakout room)
        // mustn't bring the audio back.
        set_audio_choice(self.qt_thread(), false);
    }

    pub fn turn_audio_on(mut self: Pin<&mut Self>) {
        if calling::call_has_audio() {
            return;
        }
        calling::set_call_has_audio(true);
        // Only the audio comes back: a call on hold stays held, its media
        // back when resumed. (The mic opens only once it's both unmuted,
        // below, and with audio.)
        set_audio_choice(self.qt_thread(), true);
        // Teams' toggleMuteAudio from the escalation dialog unmutes the
        // mic as it turns the speaker on.
        if calling::call_muted() {
            self.as_mut().toggle_mute();
        }
    }

    /// A headset button, as Teams' HID service acts on it.
    pub(super) fn on_headset_action(
        mut self: Pin<&mut Self>,
        action: teams_cli::calling::hid_telephony::Action,
    ) {
        use teams_cli::calling::hid_telephony::{Action, AspEvent};
        let state = calling::call_state().to_string();
        let in_call = matches!(
            state.as_str(),
            "calling" | "connecting" | "connected" | "lobby"
        );
        tracing::info!(?action, state = %state, "headset button");
        match action {
            Action::Answer if state == "ringing" => self.accept_call(false),
            Action::Reject if state == "ringing" => self.decline_call(),
            Action::HangUp if in_call => self.hang_up(),
            Action::SetMuted(muted) => {
                if in_call {
                    // Without audio a headset's unmute does nothing: the
                    // audio comes back only from the call window.
                    if !muted && !calling::call_has_audio() {
                        tracing::info!("headset: unmute ignored in a call without audio");
                    } else if calling::call_muted() != muted {
                        self.toggle_mute();
                    }
                } else {
                    self.as_mut().headset_prejoin_mute(muted);
                }
            }
            Action::ToggleHold if state == "connected" => self.toggle_hold(),
            Action::TeamsButton { long: true, .. } => {
                // Teams' long press raises or lowers your hand in a
                // meeting that isn't on hold.
                if state == "connected" && calling::call_meeting() && !calling::call_held() {
                    self.toggle_hand();
                } else {
                    tracing::info!("headset: Teams button long press with no meeting");
                }
            }
            Action::TeamsButton { event, long: false } => {
                let what = match event {
                    AspEvent::MissedCall => "calls",
                    AspEvent::Voicemail => "voicemail",
                    _ => "front",
                };
                // Viewing it clears the device's notification.
                if matches!(event, AspEvent::MissedCall | AspEvent::Voicemail) {
                    teams_cli::calling::hid_telephony::push_notification(AspEvent::None);
                }
                self.as_mut().headset_teams_button(QString::from(what));
            }
            Action::TransferPrompt => self.as_mut().headset_transfer_prompt(),
            _ => tracing::info!("headset: nothing to do now"),
        }
    }

    /// Sign language mode in the meeting: publish `kind` ("dhhSigner" or
    /// "signLanguageInterpreter") with its content, or take it back ("").
    pub fn set_sign_language_state(
        mut self: Pin<&mut Self>,
        kind: &QString,
        content_json: &QString,
    ) {
        let kind = kind.to_string();
        // Teams detects signing only for a Signer (isVideoDHHSigner).
        let signer = kind == "dhhSigner";
        if signer && !self.rust().sign_signer {
            // Turned on again: a model that failed to download is tried
            // again at once.
            self.as_mut().rust_mut().sign_model_retry.reset();
        }
        self.as_mut().rust_mut().sign_signer = signer;
        if self.rust().sign_ticker.is_none() {
            let run = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            self.as_mut().rust_mut().sign_ticker = Some(run.clone());
            let qt = self.qt_thread();
            runtime().spawn(async move {
                let mut every = tokio::time::interval(std::time::Duration::from_millis(500));
                loop {
                    every.tick().await;
                    if !run.load(std::sync::atomic::Ordering::SeqCst)
                        || qt.queue(|this| this.sign_detection_tick()).is_err()
                    {
                        break;
                    }
                }
            });
        }
        let content: serde_json::Value =
            serde_json::from_str(&content_json.to_string()).unwrap_or_else(|_| json!({}));
        runtime().spawn(async move {
            let state = (!kind.is_empty()).then_some((kind.as_str(), content));
            if let Some(Err(e)) = outgoing_op(|call| call.sign_language_state_op(state)).await {
                tracing::warn!("sign language state: {}", short_error(&e));
            }
        });
    }

    /// Apply roster changes and publish the roster to QML; in a meeting,
    /// ask for the cameras that are on (as Teams' gallery does, in the
    /// roster's order).
    pub(super) fn apply_roster(
        mut self: Pin<&mut Self>,
        delta: Vec<teams_cli::calling::roster::Participant>,
    ) {
        // Someone who left ends their RTT line where it stood.
        let left: Vec<String> = delta
            .iter()
            .filter(|p| !p.active)
            .map(|p| p.id.clone())
            .collect();
        let mut ended = Vec::new();
        for id in &left {
            ended.extend(self.as_mut().rust_mut().rtt_lines.end_user(id));
        }
        self.as_mut().show_rtt(ended);
        let mut roster = std::mem::take(&mut self.as_mut().rust_mut().roster);
        let gone: Vec<teams_cli::calling::roster::Participant> = delta
            .iter()
            .filter(|p| !p.active)
            .filter_map(|p| roster.iter().find(|r| r.id == p.id).cloned())
            .collect();
        // Who waits in the lobby, from the roster as Teams keeps it: the
        // join response already lists people who waited before you.
        if calling::call_meeting() {
            let mut lobby = std::mem::take(&mut self.as_mut().rust_mut().lobby_people);
            if teams_cli::calling::roster::apply_lobby(&mut lobby, &delta) {
                tracing::info!(waiting = lobby.len(), "lobby from the roster");
                // Lobby polls asked so far (still out or not) are older than it.
                LOBBY_POLLS_SHOWN
                    .fetch_max(LOBBY_POLLS_ASKED.load(Ordering::SeqCst), Ordering::SeqCst);
            }
            self.as_mut().rust_mut().lobby_people = lobby;
        }
        let viewer = core_user_mri();
        let before = teams_cli::calling::roster::role_of(&roster, &viewer);
        teams_cli::calling::roster::apply(&mut roster, delta);
        // Demoted to attendee: the real names given while privileged go
        // (Codex).
        if teams_cli::calling::roster::drop_unmasked_if_demoted(&before, &mut roster, &viewer) {
            tracing::info!("roster: no longer a presenter; the real names shown go");
        }

        let json = serde_json::to_string(&roster).unwrap_or_else(|_| "[]".into());
        let me = core_user_mri().to_ascii_lowercase();
        // Teams Rooms' auto exit: an ad-hoc meeting nobody else is left in.
        // Its getInCallParticipants: everyone connected (people, guests,
        // phone numbers) but calling bots and the room's own endpoints.
        if core_get(|b| *b.room_mode())
            && self.rust().room_auto_exit
            && calling::call_state().to_string() == "connected"
        {
            let others = roster
                .iter()
                .filter(|p| p.id != me && p.active && !p.id.starts_with("28:"))
                .count();
            if teams_cli::calling::room_mode::adhoc_escalated(others) && !self.rust().room_escalated
            {
                tracing::info!(
                    others,
                    "room mode: the ad-hoc meeting escalated; it waits for its end"
                );
                self.as_mut().rust_mut().room_escalated = true;
            }
            if others > 0 {
                self.as_mut().rust_mut().room_saw_others = true;
            } else if self.rust().room_saw_others && !self.rust().room_escalated {
                tracing::info!(
                    "room mode: leaving ad-hoc call because no other participants left in the call"
                );
                self.as_mut().rust_mut().room_saw_others = false;
                self.as_mut().hang_up();
            }
        }
        let off = self.rust().incoming_video_off;
        let widths = self.rust().video_widths.clone();
        let focus = self.rust().video_focus.clone();
        let mut cameras: Vec<(String, i64, u32)> = roster
            .iter()
            .filter(|p| p.id != me && !off)
            .filter_map(|p| {
                let mut w = widths.get(&p.id).copied().unwrap_or(1280.0).round() as u32;
                // Teams' focused tiles (pinned, spotlighted, sign language
                // priority) ask for the main stream at its best.
                if focus.contains(&p.id) {
                    w = w.max(FOCUS_VIDEO_WIDTH);
                }
                p.video_source.map(|s| (p.id.clone(), s, w))
            })
            .collect();
        // They take the video slots first, then the tiles shown, in the
        // stage's order (the rest in roster order).
        let order = self.rust().video_order.clone();
        sort_cameras(&mut cameras, &focus, &order);
        // The presenter: whoever else shares their screen.
        let presenter = roster
            .iter()
            .find(|p| p.id != me && p.share_source.is_some())
            .map(|p| (p.id.clone(), p.share_source));
        let share_mri = presenter.as_ref().map(|p| p.0.clone()).unwrap_or_default();
        if calling::call_share_mri().to_string() != share_mri {
            calling::set_call_share_mri(QString::from(share_mri.as_str()));
        }
        let share_source = presenter.and_then(|p| p.1);
        // Give / take control: the presenter we watch; who left.
        let watched = roster
            .iter()
            .find(|p| p.id != me && p.share_source.is_some())
            .cloned();
        if let Some(w) = watched.as_ref() {
            let mine = roster
                .iter()
                .find(|p| p.id == me)
                .map(|p| p.data_sources.clone())
                .unwrap_or_default();
            if self.rust().presenting_viewing.is_none() {
                tracing::info!(presenter_data = ?w.data_sources, presenter_share_data = ?w.share_data_source, my_data = ?mine, "screen control: data sources");
            }
        }
        self.as_mut()
            .presenting_roster(&roster, &gone, watched.as_ref());
        // Presenters in Standout or Reporter send their camera with its
        // background cut out (decoded with Teams' implicit mask).
        let masked: Vec<i64> = roster
            .iter()
            .filter(|p| p.id != me)
            .filter(|p| {
                p.weather_person.as_deref().is_some_and(|w| {
                    serde_json::from_str::<teams_cli::calling::presenter_mode::Published>(w)
                        .is_ok_and(|l| l.mode().cuts_background())
                })
            })
            .filter_map(|p| p.video_source)
            .collect();
        // The attendance list: who else is here now.
        if calling::call_meeting() && !roster.is_empty() {
            let here: Vec<(String, String)> = roster
                .iter()
                .filter(|p| p.id != me && p.active)
                .map(|p| (p.id.clone(), p.name.clone()))
                .collect();
            let (mri, name) = (core_user_mri(), core_user_name());
            self.as_mut().rust_mut().attendance.update(
                (&mri, &name),
                &here,
                teams_cli::clock::local_now(),
            );
        }
        // Whoever we invited and is now in the call stops "Calling...".
        let joined: Vec<String> = roster
            .iter()
            .filter(|p| p.active)
            .map(|p| p.id.clone())
            .collect();
        self.as_mut().rust_mut().roster = roster;
        if !calling::call_invites_json().is_empty() {
            for id in &joined {
                self.as_mut().invite_ended(id);
            }
        }
        calling::set_call_roster_json(QString::from(json.as_str()));
        // Your role may have changed who sees the lobby.
        self.as_mut().publish_lobby();
        // Whiteboard, PowerPoint Live, Excel Live and Annotate others present.
        self.as_mut().content_from_roster();
        // The recording indicator names its starters from the roster.
        if !self.rust().processing.indicator_state().is_empty() {
            self.as_mut().show_recording_indicator();
        }
        if calling::call_meeting() {
            let qt = self.qt_thread();
            runtime().spawn(async move {
                let sources: Vec<(i64, u32)> = cameras.iter().map(|c| (c.1, c.2)).collect();
                let shown = {
                    let slot = call_slot().lock().await;
                    match (slot.outgoing.as_ref(), slot.active.as_ref()) {
                        (Some(call), _) => {
                            call.show_share(share_source);
                            call.show_videos(&sources)
                        }
                        // Invited into the meeting (a Teams Rooms device
                        // a cast added): the same, over its answer.
                        (None, Some(call)) => {
                            call.show_share(share_source);
                            call.show_videos(&sources)
                        }
                        (None, None) => return,
                    }
                };
                let keys: serde_json::Map<String, serde_json::Value> = cameras
                    .iter()
                    .filter_map(|(mri, src, _)| Some((mri.clone(), shown.get(src)?.clone().into())))
                    .collect();
                let masked_keys: Vec<String> = masked
                    .iter()
                    .filter_map(|s| shown.get(s).cloned())
                    .collect();
                teams_cli::calling::frames::set_implicit_masks(&masked_keys);
                let json = serde_json::Value::Object(keys).to_string();
                let _ = qt.queue(move |_| {
                    if calling::call_video_json().to_string() != json {
                        tracing::info!(videos = %json, "meeting videos");
                        calling::set_call_video_json(QString::from(json.as_str()));
                    }
                });
            });
        }
    }

    /// callLobbyJson from the people waiting, for those Teams shows the
    /// lobby to (not an attendee, not anonymous; your role from the roster).
    pub(super) fn publish_lobby(self: Pin<&mut Self>) {
        let me = core_user_mri().to_ascii_lowercase();
        let role = self
            .rust()
            .roster
            .iter()
            .find(|p| p.id == me)
            .map(|p| p.role.clone());
        let shown = teams_cli::calling::roster::sees_lobby(
            role.as_deref(),
            me.starts_with("8:teamsvisitor:"),
        );
        let people: Vec<serde_json::Value> = if shown {
            self.rust()
                .lobby_people
                .iter()
                .map(|p| json!({ "id": p.id, "name": p.name, "suspected": p.suspected }))
                .collect()
        } else {
            Vec::new()
        };
        let text = serde_json::to_string(&people).unwrap_or_else(|_| "[]".into());
        if calling::call_lobby_json().to_string() != text {
            calling::set_call_lobby_json(QString::from(text.as_str()));
        }
    }

    /// A 1:1 call on Teams' mixer (after a hold, TASK-0504): the other
    /// side's roster entry names their streams there. Their screen and
    /// camera are asked for by those sources (a no-op peer to peer), the
    /// camera shown from its receive slot, and give / take control names
    /// them by the mixer's data sources.
    pub(super) fn one_to_one_streams(
        mut self: Pin<&mut Self>,
        peer: teams_cli::calling::roster::Participant,
    ) {
        let share = peer.share_source;
        let camera = peer.video_source;
        self.as_mut().rust_mut().presenting.control.peer_roster = vec![peer.clone()];
        self.as_mut().presenting_roster(
            std::slice::from_ref(&peer),
            &[],
            share.is_some().then_some(&peer),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let slot = call_slot().lock().await;
            // Their camera too, in a receive slot there.
            let cameras: Vec<(i64, u32)> = camera.map(|c| (c, 1920)).into_iter().collect();
            let frames = match (slot.outgoing.as_ref(), slot.active.as_ref()) {
                (Some(call), _) => {
                    call.show_share(share);
                    call.show_videos(&cameras)
                }
                (None, Some(call)) => {
                    call.show_share(share);
                    call.show_videos(&cameras)
                }
                (None, None) => Default::default(),
            };
            drop(slot);
            let frame = camera
                .and_then(|c| frames.get(&c).cloned())
                .unwrap_or_default();
            let _ = qt.queue(move |_| {
                if calling::call_remote_frame().to_string() != frame {
                    tracing::info!(%frame, "1:1 camera frame");
                    calling::set_call_remote_frame(QString::from(frame.as_str()));
                }
            });
        });
    }

    pub fn channel_meet_now(self: Pin<&mut Self>, channel_id: &QString, title: &QString) {
        let channel = channel_id.to_string();
        if !calling::call_state().is_empty() || !channel.ends_with("@thread.tacv2") {
            return;
        }
        // (The pre-join's Meet now: its Cancel can stop it.)
        PREJOIN_FRESH_JOIN.store(new_prejoin_join(), std::sync::atomic::Ordering::SeqCst);
        self.start_group_call(channel, title.clone(), None);
    }

    pub fn channel_meet_now_in_thread(
        mut self: Pin<&mut Self>,
        channel_id: &QString,
        root_id: &QString,
        title: &QString,
    ) {
        let (channel, root) = (channel_id.to_string(), root_id.to_string());
        if !calling::call_state().is_empty()
            || !channel.ends_with("@thread.tacv2")
            || root.is_empty()
            || !root.bytes().all(|b| b.is_ascii_digit())
        {
            return;
        }
        self.as_mut().rust_mut().meet_now_root = root;
        PREJOIN_FRESH_JOIN.store(new_prejoin_join(), std::sync::atomic::Ordering::SeqCst);
        self.start_group_call(channel, title.clone(), None);
    }

    pub fn meet_now(self: Pin<&mut Self>) {
        let chat_id = chat::current_chat_id().to_string();
        let title = chat::current_chat_name();
        if !calling::call_state().is_empty() || !outgoing::is_group_chat(&chat_id) {
            return;
        }
        self.start_group_call(
            chat_id,
            title,
            Some(teams_cli::calling::signaling::GroupCallKind::Huddle),
        );
    }

    pub fn meeting_copilot_launch(self: Pin<&mut Self>, theme: &QString) {
        if !teams_cli::policy::current().copilot_allowed() {
            return;
        }
        let theme = theme.to_string();
        let subject = calling::call_peer().to_string();
        let link = outgoing::MeetingLink::parse(&self.rust().last_join.0.to_string());
        let thread = calling::call_thread_id().to_string();
        let transcript = calling::call_recording_state()
            .to_string()
            .contains("ranscrib");
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let (call_id, ical_uid, call_thread) = {
                let slot = call_slot().lock().await;
                slot.outgoing
                    .as_ref()
                    .map(|c| {
                        (
                            c.call_id().to_string(),
                            c.meeting_info().map(|i| i.ical_uid).unwrap_or_default(),
                            c.thread().to_string(),
                        )
                    })
                    .unwrap_or_default()
            };
            let client = TeamsClient::new().await.ok();
            let oid = client
                .as_ref()
                .and_then(|c| c.object_id())
                .unwrap_or_default();
            let tid = client
                .as_ref()
                .and_then(|c| c.tenant_id())
                .unwrap_or_default();
            let site = match &client {
                Some(c) => api::app_host::sharepoint_host(c).await,
                None => String::new(),
            };
            let m = api::meeting_copilot::Meeting {
                call_id,
                thread_id: link
                    .as_ref()
                    .map(|l| l.thread_id.clone())
                    .filter(|t| !t.is_empty())
                    .unwrap_or(if call_thread.is_empty() {
                        thread
                    } else {
                        call_thread
                    }),
                organizer_id: link
                    .as_ref()
                    .and_then(|l| l.organizer_id.clone())
                    .unwrap_or_else(|| oid.clone()),
                organizer_tenant: link
                    .as_ref()
                    .and_then(|l| l.tenant_id.clone())
                    .unwrap_or_else(|| tid.clone()),
                ical_uid,
                message_id: link
                    .as_ref()
                    .map(|l| l.message_id.clone())
                    .unwrap_or_else(|| "0".into()),
                subject,
                transcript_running: transcript,
                user_oid: oid,
                tenant_id: tid,
                my_site: site
                    .strip_suffix(".sharepoint.com")
                    .map(|t| format!("{t}-my.sharepoint.com"))
                    .unwrap_or_default(),
                culture: "en-us".into(),
                theme,
                app_session: uuid::Uuid::new_v4().to_string(),
                host_session: uuid::Uuid::new_v4().to_string(),
            };
            tracing::info!(
                has_call = !m.call_id.is_empty(),
                has_ical = !m.ical_uid.is_empty(),
                "meeting Copilot launch"
            );
            let v = api::meeting_copilot::launch(&m).to_string();
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .meeting_copilot_ready(QString::from(v.as_str()))
            });
        });
    }

    pub fn participant_action(
        self: Pin<&mut Self>,
        action: &QString,
        id: &QString,
        name: &QString,
        state_id: &QString,
    ) {
        let (action, id, name, state) = (
            action.to_string(),
            id.to_string(),
            name.to_string(),
            state_id.to_string(),
        );
        // An attendee's own mic or camera restriction: their states now,
        // and whether the meeting restricts every attendee's (bits 1 mic,
        // 2 camera).
        let them = self.rust().roster.iter().find(|p| p.id == id);
        let restrictions = them.map(|p| p.restrictions.clone()).unwrap_or_default();
        // Our display name override's sequence number (Teams sends it
        // back, 1 before the first rename).
        let rename_seq = them.and_then(|p| p.rename_seq).unwrap_or(1);
        let meeting_bits = calling::call_attendee_restrictions();
        let qt = self.qt_thread();
        let qt_late = qt.clone();
        let generation = call_generation();
        runtime().spawn(async move {
            // Sent without the call slot; published states (spotlight, a
            // lowered hand) in the call's queue.
            let mut muted = Vec::new();
            let result = match action.as_str() {
                "mute" => outgoing_request(|c| c.mute_participant_request(&id))
                    .await
                    .map(|r| r.map(|m| muted = m)),
                "spotlight" => outgoing_op(|c| c.spotlight_op(&id, None)).await,
                "unspotlight" => outgoing_op(|c| c.spotlight_op(&id, Some(&state))).await,
                "lowerHand" if !state.is_empty() => {
                    outgoing_op(|c| c.remove_state_op(&state, "Lower hand")).await
                }
                // Teams' Disable mic / Allow mic / Disable camera / Allow
                // camera on an attendee (its RestrictAudio …).
                "restrictAudio" | "unrestrictAudio" | "restrictVideo" | "unrestrictVideo" => {
                    let video = action.ends_with("Video");
                    let restrict = action.starts_with("restrict");
                    let meeting = meeting_bits & if video { 2 } else { 1 } != 0;
                    outgoing_op(|c| {
                        c.attendee_restriction_op(&id, video, restrict, meeting, &restrictions)
                    })
                    .await
                }
                "attendee" | "presenter" => {
                    outgoing_request(|c| c.set_role_request(&id, &action)).await
                }
                "remove" => outgoing_request(|c| c.remove_request(&id, &name)).await,
                // Edit display name (ourselves): the name for this meeting.
                "rename" => {
                    // Its result comes to the status callback; none in
                    // Teams' 45 s fails it too.
                    let op = uuid::Uuid::new_v4().to_string();
                    *PENDING_RENAME.lock().unwrap_or_else(|e| e.into_inner()) = op.clone();
                    let late = op.clone();
                    runtime().spawn(async move {
                        tokio::time::sleep(outgoing::PROPERTY_UPDATE_TIMEOUT).await;
                        // (Only in the call it was asked in.)
                        if take_pending_rename(&late) && call_generation() == generation {
                            tracing::info!("rename: no result in time");
                            let _ = qt_late.queue(move |_| {
                                if call_generation() == generation {
                                    core_status(QString::from(
                                        tr("Couldn't update display name.").as_str(),
                                    ))
                                }
                            });
                        }
                    });
                    let sent = outgoing_request(|c| c.rename_request(&name, rename_seq, &op)).await;
                    // Not sent (no call) or refused: nothing to wait for.
                    if !matches!(sent, Some(Ok(()))) {
                        take_pending_rename(&op);
                    }
                    sent.map(|r| {
                        r.map_err(|_| anyhow::anyhow!("{}", tr("Couldn't update display name.")))
                    })
                }
                // Someone still being rung: Teams' inline Cancel (its
                // CancelNudge) takes them off the call and the row goes.
                "cancelInvite" => {
                    let gone = id.clone();
                    let _ = qt.queue(move |this| {
                        if call_generation() == generation {
                            this.invite_ended(&gone)
                        }
                    });
                    cancel_invite(&id, &name).await
                }
                _ => Some(Ok(())),
            };
            let Some(result) = result else {
                return;
            };
            // Shown only in the meeting it was done in.
            if !muted.is_empty() {
                let _ = qt.queue(move |this| {
                    if call_generation() == generation {
                        this.show_server_muted(&muted)
                    }
                });
            }
            if let Err(e) = result {
                tracing::warn!(action, "participant action: {}", short_error(&e));
                let _ = qt.queue(move |_| {
                    if call_generation() == generation {
                        core_status(QString::from(short_error(&e).as_str()))
                    }
                });
            }
        });
    }

    pub fn send_reaction(self: Pin<&mut Self>, name: &QString, skin_tone: i32) {
        let name = name.to_string();
        let tone = u8::try_from(skin_tone.clamp(0, 5)).unwrap_or(0);
        runtime().spawn(async move {
            let Some(result) =
                outgoing_request(|call| call.send_reaction_request(&name, tone)).await
            else {
                return;
            };
            if let Err(e) = result {
                tracing::warn!("reaction failed: {}", short_error(&e));
            }
        });
    }

    pub fn set_video_widths(mut self: Pin<&mut Self>, json: &QString) {
        let (widths, order) = parse_video_widths(&json.to_string());
        if widths == self.rust().video_widths && order == self.rust().video_order {
            return;
        }
        self.as_mut().rust_mut().video_widths = widths;
        self.as_mut().rust_mut().video_order = order;
        // Later, not inside the QML binding update that called us (the
        // roster sets properties that binding depends on).
        let _ = self.qt_thread().queue(|this| this.apply_roster(Vec::new()));
    }

    pub fn set_video_focus(mut self: Pin<&mut Self>, json: &QString) {
        let focus: Vec<String> = serde_json::from_str(&json.to_string()).unwrap_or_default();
        if focus == self.rust().video_focus {
            return;
        }
        tracing::info!(count = focus.len(), "video focus");
        self.as_mut().rust_mut().video_focus = focus;
        let _ = self.qt_thread().queue(|this| this.apply_roster(Vec::new()));
    }

    pub fn set_incoming_video(mut self: Pin<&mut Self>, on: bool) {
        if self.rust().incoming_video_off != on {
            return;
        }
        self.as_mut().rust_mut().incoming_video_off = !on;
        tracing::info!(on, "incoming video");
        self.apply_roster(Vec::new());
    }

    pub fn send_live(self: Pin<&mut Self>, sources: &QString) {
        let qt = self.qt_thread();
        let sources: Vec<teams_cli::calling::live_event::LayoutSource> =
            serde_json::from_str::<serde_json::Value>(&sources.to_string())
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(|p| {
                    let s = |k: &str| {
                        p.get(k)
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string()
                    };
                    teams_cli::calling::live_event::LayoutSource {
                        id: s("id"),
                        participant_id: s("participantId"),
                        endpoint_id: s("endpointId"),
                        modality: if s("modality").is_empty() {
                            "VIDEO".into()
                        } else {
                            s("modality")
                        },
                    }
                })
                .collect();
        runtime().spawn(async move {
            let show = |busy: &'static str,
                        failed: &'static str,
                        e: teams_cli::calling::live_event::LiveEvent| {
                let text = event_json(&e, busy, failed);
                let _ =
                    qt.queue(move |_| calling::set_call_event_json(QString::from(text.as_str())));
            };
            let e = {
                let slot = call_slot().lock().await;
                let Some(call) = slot.outgoing.as_ref() else {
                    return;
                };
                call.event()
            };
            show("sendingLive", "", e);
            let mut asked = String::new();
            let Some(r) = outgoing_op(|call| {
                asked = call.call_id().to_string();
                call.set_meeting_layout_op(&sources)
            })
            .await
            else {
                return;
            };
            // Shown for the meeting it was sent in only.
            let Some(e) = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .filter(|c| c.call_id() == asked)
                .map(|c| c.event())
            else {
                return;
            };
            match r {
                Ok(()) => show("", "", e),
                Err(err) => {
                    tracing::warn!("send live: {}", short_error(&err));
                    show("", "sendLive", e)
                }
            }
        });
    }

    /// The green room's Start meeting (`live`) and End event for
    /// attendees, as Teams' meetingGoLive / meetingShowEndCurtain: the
    /// curtain state, three seconds, the new live state, the curtain
    /// removed. call_event_json shows "starting" / "ending" meanwhile and
    /// "start" / "end" in `failed` when it didn't work.
    pub fn restart_event(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let r = queued_op(
                |s| s.outgoing.as_mut(),
                OutgoingCall::queue,
                outgoing_by_queue,
                |call: &mut OutgoingCall| Some(call.restart_event_op()),
            )
            .await;
            match r {
                Some(Ok(())) => tracing::info!("event: restarting"),
                Some(Err(e)) => {
                    tracing::warn!("event restart: {}", short_error(&e));
                    let _ = qt
                        .queue(|_| core_status(QString::from(tr("Something went wrong").as_str())));
                }
                None => {}
            }
        });
    }

    pub fn set_event_live(self: Pin<&mut Self>, live: bool) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let show = |busy: &'static str,
                        failed: &'static str,
                        e: teams_cli::calling::live_event::LiveEvent| {
                let text = event_json(&e, busy, failed);
                let _ =
                    qt.queue(move |_| calling::set_call_event_json(QString::from(text.as_str())));
            };
            // The meeting it's done in: the later steps (after the
            // curtain's seconds) go to it, or nowhere.
            let mut asked = String::new();
            let mut event = None;
            let curtain = queued_op(
                |s| s.outgoing.as_mut(),
                OutgoingCall::queue,
                outgoing_by_queue,
                |call: &mut OutgoingCall| {
                    let e = call.event();
                    // Teams: no-op once live, ended or already changing.
                    if !e.staging || (live && e.phase != "staging") || (!live && e.phase != "live")
                    {
                        return None;
                    }
                    event = Some(e);
                    asked = call.call_id().to_string();
                    Some(call.publish_curtain_op(live))
                },
            )
            .await;
            let (Some(curtain), Some(event)) = (curtain, event) else {
                return;
            };
            show(if live { "starting" } else { "ending" }, "", event.clone());
            let curtain = match curtain {
                Ok(id) => id,
                Err(e) => {
                    tracing::warn!(live, "event curtain: {}", short_error(&e));
                    None
                }
            };
            tokio::time::sleep(std::time::Duration::from_secs(
                teams_cli::calling::live_event::CURTAIN_SECONDS,
            ))
            .await;
            let Some(r) = outgoing_op_in(&asked, |call| call.update_live_state_op(live)).await
            else {
                return;
            };
            if let Some(id) = curtain.as_deref()
                && let Some(Err(e)) =
                    outgoing_op_in(&asked, |call| call.remove_own_state_op(id)).await
            {
                tracing::warn!("event curtain removal: {}", short_error(&e));
            }
            let Some(e) = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .filter(|c| c.call_id() == asked)
                .map(|c| c.event())
            else {
                return;
            };
            match (r, e) {
                (Ok(()), e) => {
                    tracing::info!(live, "event live state requested");
                    show("", "", e);
                }
                (Err(err), e) => {
                    tracing::warn!(live, "event live state: {}", short_error(&err));
                    show("", if live { "start" } else { "end" }, e);
                }
            }
        });
    }

    pub fn set_attendee_restrictions(self: Pin<&mut Self>, bits: i32) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Some(result) = outgoing_op(|call| {
                call.update_meeting_settings_op(serde_json::json!({ "attendeeRestrictions": bits }))
            })
            .await
            else {
                return;
            };
            if let Err(e) = result {
                tracing::warn!(bits, "attendee restrictions: {}", short_error(&e));
                let _ = qt.queue(move |_| core_status(QString::from(short_error(&e).as_str())));
            }
        });
    }

    pub fn agenda_edit(self: Pin<&mut Self>, action: &QString, args: &QString) -> QString {
        use teams_cli::calling::agenda;
        let args: serde_json::Value = serde_json::from_str(&args.to_string()).unwrap_or_default();
        let seen = self.rust().agenda_seen.clone();
        // A held edit (a new topic being named) comes back with its
        // sections; otherwise the agenda as last received.
        let sections: Vec<serde_json::Value> = args["sections"]
            .as_array()
            .or_else(|| seen.0["sections"].as_array())
            .cloned()
            .unwrap_or_default();
        let index = args["index"].as_u64().unwrap_or(0) as usize;
        let now = teams_cli::clock::now_ms();
        let elapsed = seen.elapsed_ms(now, self.rust().timer_skew_ms);
        let action = action.to_string();
        let mut publish = true;
        let (next, new_index) = match action.as_str() {
            "add" => {
                publish = false;
                match agenda::add_topic(&sections, elapsed) {
                    Some((s, at)) => (Some(s), Some(at)),
                    None => (None, None),
                }
            }
            "rename" => {
                let draft = args["title"].as_str().unwrap_or_default();
                // A held new topic always goes out once named.
                let held = args["isNew"].as_bool().unwrap_or(false);
                (
                    agenda::rename(&sections, index, draft)
                        .or_else(|| held.then(|| sections.clone())),
                    None,
                )
            }
            "discussed" => (agenda::toggle_discussed(&sections, index), None),
            // A topic's lifecycle stage as the Facilitator would set it
            // (test aid: --agenda-test-stage).
            "stage" => {
                let mut s = sections.clone();
                match (s.get_mut(index), args["stage"].as_str()) {
                    (Some(t), Some(st)) => {
                        t["topicLifecycleStage"] = serde_json::json!(st);
                        (Some(s), None)
                    }
                    _ => (None, None),
                }
            }
            "delete" => (agenda::delete_topic(&sections, index), None),
            "move" => (
                agenda::move_topic(
                    &sections,
                    args["from"].as_u64().unwrap_or(0) as usize,
                    args["to"].as_u64().unwrap_or(0) as usize,
                ),
                None,
            ),
            "resize" => {
                publish = args["publish"].as_bool().unwrap_or(false);
                (
                    agenda::resize(
                        &sections,
                        args["divider"].as_u64().unwrap_or(0) as usize,
                        args["deltaMs"].as_f64().unwrap_or(0.0) as i64,
                    ),
                    None,
                )
            }
            "cancel" => (Some(Vec::new()), None),
            other => {
                tracing::warn!(other, "agenda: unknown edit");
                (None, None)
            }
        };
        let Some(next) = next else {
            return QString::default();
        };
        if publish {
            let timer = if action == "cancel" {
                agenda::cancel(&seen)
            } else {
                agenda::with_sections(&seen, next.clone())
            };
            tracing::info!(action, topics = next.len(), "agenda: publishing an edit");
            runtime().spawn(async move {
                if let Some(Err(e)) =
                    outgoing_request(|call| call.publish_agenda_request(&timer)).await
                {
                    tracing::warn!("agenda: {}", short_error(&e));
                }
            });
        }
        let mut out = serde_json::json!({ "sections": next });
        if let Some(i) = new_index {
            out["index"] = i.into();
        }
        QString::from(out.to_string().as_str())
    }

    pub fn timer_chime(&self) {
        teams_cli::calling::ringtone::chime();
    }

    pub fn download_attendance_list(self: Pin<&mut Self>) {
        let Some(dir) = download_dir() else { return };
        let bytes =
            teams_cli::calling::meeting_options::utf16le_with_bom(&self.rust().attendance.tsv());
        let msg =
            match teams_cli::api::files::save_unique(&dir, "meetingAttendanceList.csv", &bytes) {
                Ok(_) => {
                    tracing::info!("attendance list saved");
                    file_downloaded(true)
                }
                Err(e) => {
                    tracing::warn!("attendance list: {}", short_error(&e));
                    teams_cli::i18n::tr_id("The file didn't download.", "calling:k7tmqi8qv")
                }
            };
        core_status(QString::from(msg.as_str()));
    }

    pub fn load_calls(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                // Teams 26304 reads the call history service (each missed
                // call with its voicemail, TASK-0606), as many as ECS
                // callHistoryItemLimits.personal allows (100 unless set:
                // ost-test1 gets 3000); the call logs when it can't.
                let limit = api::ecs::setting("calling", "callHistoryItemLimits")
                    .and_then(|v| v.get("personal").and_then(|n| n.as_u64()))
                    .map_or(CALL_HISTORY_DEFAULT_LIMIT, |n| n as usize)
                    .clamp(1, CALL_HISTORY_LIMIT);
                let mut calls = match api::call_history_service(&client, limit).await {
                    Ok(calls) => calls,
                    Err(e) => {
                        tracing::warn!("call history service failed: {}", short_error(&e));
                        api::call_history(&client, limit).await?
                    }
                };
                enrich_calls(&client, &mut calls).await;
                anyhow::Ok(calls)
            }
            .await;
            match result {
                Ok(calls) => {
                    let text = serde_json::to_string(&calls).unwrap_or_else(|_| "[]".into());
                    let _ = qt.queue(move |mut this| {
                        this.as_mut().set_calls_json(shown_calls(&text)) // identity_mask: shown_calls
                    });
                }
                Err(e) => tracing::warn!("call history failed: {}", short_error(&e)),
            }
        });
    }

    /// Teams' people picker in the Transfer the call dialog (26334, the
    /// add-participant picker): before anything is typed, Teams' zero-query
    /// people (the top-N list the new chat form shows, with its second line:
    /// the uppercase alias, a guest's address; Guest tagged); you're left
    /// out. Teams' Suggested list comes from your pinned items
    /// ([`api::search::suggested_transfer_targets`]), read from its calling
    /// store's user preferences (`myUserPreferencesStore.getUserPreferences()
    /// .pinned`). In 26304 that store's query (`Mi`) never asks for
    /// `pinned` (it is only in the store's defaults, `{}`), so Teams' list is
    /// always empty, and so is OST's.
    pub fn load_transfer_people(self: Pin<&mut Self>) {
        let (my_mail, my_name) = (
            core_get(|b| b.user_mail().clone()).to_string(),
            core_get(|b| b.user_name().clone()).to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let people = async {
                let client = TeamsClient::new().await?;
                let me = client.object_id().unwrap_or_default();
                api::search::zero_state_people(&me, &my_mail, &my_name).await
            }
            .await
            .unwrap_or_else(|e| {
                tracing::debug!("transfer people: {}", short_error(&e));
                Vec::new()
            });
            let rows: Vec<serde_json::Value> = people
                .iter()
                .filter(|p| p["you"] != true)
                .map(|p| {
                    let name = p["plain_name"].as_str().or(p["name"].as_str()).unwrap_or_default();
                    serde_json::json!({ "id": p["oid"], "name": name, "sub": p["sub"], "guest": p["guest"] == true })
                })
                .collect();
            let text = serde_json::json!({ "people": rows, "suggested": [] }).to_string();
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .set_transfer_people_json(QString::from(text.as_str()))
            });
        });
    }

    pub fn load_voicemail(self: Pin<&mut Self>, internet_message_id: &QString) {
        // Only the voicemail asked for last is shown: an earlier one that
        // finishes later neither writes the audio file nor replaces it.
        static LATEST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        let latest = |k: &str| *LATEST.lock().unwrap_or_else(|e| e.into_inner()) == k;
        let key = internet_message_id.to_string();
        key.clone_into(&mut LATEST.lock().unwrap_or_else(|e| e.into_inner()));
        // Back to the one already loaded (another may be loading): it's
        // the latest again, kept as it is; one that failed loads again.
        let loaded = serde_json::from_str::<serde_json::Value>(&self.voicemail_json().to_string())
            .ok()
            .is_some_and(|j| j["key"].as_str() == Some(key.as_str()) && j.get("error").is_none());
        if loaded {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let vm = api::voicemail::by_internet_message_id(&client, &key)
                    .await?
                    .ok_or_else(|| anyhow::anyhow!("Voicemail not in the mailbox"))?;
                let (bytes, kind) = api::voicemail::audio(&client, &vm.id).await?;
                let ext = if kind.contains("wav") {
                    "wav"
                } else if kind.contains("mp4") || kind.contains("m4a") {
                    "m4a"
                } else {
                    "mp3"
                };
                if !latest(&key) {
                    return Ok(None);
                }
                // One at a time, in this profile's own part of OST's
                // private runtime folder, gone at sign-out (TASK-0996).
                let dir = teams_cli::private_fs::account_runtime_dir()?;
                let (path, mut f) =
                    teams_cli::private_files::create_new_in(&dir, &format!("voicemail.{ext}"))?;
                std::io::Write::write_all(&mut f, &bytes)?;
                anyhow::Ok(Some(serde_json::json!({
                    "key": key,
                    "transcript": vm.transcript,
                    "confidence": vm.confidence,
                    "durationS": vm.duration_s,
                    "isRead": vm.is_read,
                    "audio": path.to_string_lossy(),
                })))
            }
            .await;
            if !latest(&key) {
                return;
            }
            let json = match result {
                Ok(Some(v)) => v,
                Ok(None) => return,
                Err(e) => {
                    tracing::warn!("voicemail: {}", short_error(&e));
                    serde_json::json!({ "key": key, "error": true })
                }
            };
            let text = json.to_string();
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .set_voicemail_json(QString::from(text.as_str()))
            });
        });
    }

    pub fn load_call_recap(
        self: Pin<&mut Self>,
        thread_id: &QString,
        peer_mri: &QString,
        call_id: &QString,
    ) {
        // Each Calls view (the main window's, a popped-out one) keeps the
        // answer for the call it shows, by its key; none is dropped here.
        let key = call_id.to_string();
        let thread = thread_id.to_string();
        let peer = peer_mri.to_string();
        // (Every call gets Teams' Copilot area; only a call with a chat can
        // have a recording.)
        if key.is_empty() {
            let text = serde_json::json!({ "key": key, "recap": null }).to_string();
            self.set_call_recap_json(QString::from(text.as_str()));
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let found = async {
                let client = TeamsClient::new().await?;
                // Teams' Copilot area (every call's Details): Copilot by the
                // licence (useAIFeatureLicense for CallSummary, as OST's
                // other Copilot entry points read it), recap mode by Teams
                // Premium's isTPManagement, then Calling's flags.
                let license = api::ecs::license(&client).await;
                let flag = |k: &str| {
                    license
                        .as_ref()
                        .and_then(|l| l.get(k))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                };
                let copilot = teams_cli::policy::current().copilot_allowed() && flag("isCopilot");
                let calling = |k: &str| {
                    api::ecs::setting("calling", k)
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                };
                let area = call_summary_copilot(copilot, flag("isTPManagement"), calling);
                let new_recap = new_calls_recap_available(copilot, flag("isTPManagement"), calling);
                // A 1:1 call's log names no chat: it's the 1:1 chat with
                // its person.
                let thread = if thread.is_empty() {
                    let oid = |m: &str| m.rsplit(':').next().unwrap_or_default().to_string();
                    let me = oid(&client.self_mri().unwrap_or_default());
                    teams_cli::calling::outgoing::one_to_one_chat_id(&me, &oid(&peer))
                        .unwrap_or_default()
                } else {
                    thread
                };
                let recap = if thread.is_empty() {
                    None
                } else {
                    match api::messages::call_recap(&client, &thread, &key).await {
                        Ok(r) => r,
                        Err(e) => {
                            tracing::debug!("call recap: {}", short_error(&e));
                            None
                        }
                    }
                };
                // Its thumbnail cached as a chat's recap card's is.
                let mut view = api::messages::MessageView {
                    id: format!("call-{key}"),
                    recap,
                    ..Default::default()
                };
                localize_recap(&client, &mut view).await;
                anyhow::Ok(serde_json::json!({
                    "key": key, "recap": view.recap, "copilot": area, "thread": thread,
                    "newRecap": new_recap,
                }))
            }
            .await
            .unwrap_or_else(|e| {
                tracing::debug!("call recap: {}", short_error(&e));
                serde_json::json!({ "key": key, "recap": null })
            });
            let text = found.to_string();
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .set_call_recap_json(QString::from(text.as_str()))
            });
        });
    }

    pub fn remove_call(self: Pin<&mut Self>, message_id: &QString) {
        let id = message_id.to_string();
        // Gone from the list at once, as Teams does.
        let json = raw(&RAW_CALLS).clone();
        let mut calls: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap_or_default();
        calls.retain(|c| c["message_id"].as_str() != Some(id.as_str()));
        let text = serde_json::to_string(&calls).unwrap_or_else(|_| "[]".into());
        let mut this = self;
        this.as_mut().set_calls_json(shown_calls(&text)); // identity_mask: shown_calls
        let qt = this.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::remove_call(&client, &id).await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("remove call failed: {}", short_error(e));
            }
            let ok = result.is_ok();
            let _ = qt.queue(move |mut this| {
                if !ok {
                    this.as_mut().load_calls();
                }
                this.as_mut().call_action_done(QString::from("remove"), ok);
            });
        });
    }

    pub fn report_call(
        self: Pin<&mut Self>,
        message_id: &QString,
        reported: &QString,
        comment: &QString,
    ) {
        let (id, who, comment) = (
            message_id.to_string(),
            reported.to_string(),
            comment.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let who = (!who.is_empty()).then_some(who.as_str());
                api::report_call(&client, &id, who, &comment).await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("report call failed: {}", short_error(e));
            }
            let ok = result.is_ok();
            let _ = qt.queue(move |mut this| {
                this.as_mut().call_action_done(QString::from("report"), ok);
            });
        });
    }

    pub fn mark_call_read(mut self: Pin<&mut Self>, activity_id: &QString) {
        let id = activity_id.to_string();
        if id.is_empty() {
            return;
        }
        // The row is read at once.
        let json = raw(&RAW_CALLS).clone();
        let mut calls: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap_or_default();
        for c in calls
            .iter_mut()
            .filter(|c| c["activity_id"].as_str() == Some(id.as_str()))
        {
            c["unread"] = serde_json::Value::Bool(false);
        }
        let text = serde_json::to_string(&calls).unwrap_or_else(|_| "[]".into());
        self.as_mut().set_calls_json(shown_calls(&text)); // identity_mask: shown_calls
        // The Activity feed's copy too, when it is loaded (that marks it on
        // the service); else mark it here.
        let in_feed =
            serde_json::from_str::<Vec<serde_json::Value>>(&chat::activity_json().to_string())
                .unwrap_or_default()
                .iter()
                .any(|i| {
                    i["id"].as_str() == Some(id.as_str()) && i["unread"] == serde_json::json!(true)
                });
        if in_feed {
            CHAT.with(|b| b.mark_activity_item_read(activity_id));
            return;
        }
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::activity::mark_item_read(&client, &id).await
            }
            .await;
            if let Err(e) = result {
                tracing::warn!("missed call read failed: {}", short_error(&e));
            }
        });
    }

    /// The call's media as Call health shows it now (English: the values
    /// go into the report sent to GitHub).
    pub(super) fn call_health_metrics() -> Vec<(String, String)> {
        let state = teams_cli::calling::call_health::MediaState {
            microphone: true,
            camera: true,
            sharing: true,
            watching_share: true,
        };
        let report = teams_cli::i18n::in_english(|| {
            health_sampler()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .report(&teams_cli::calling::call_health::current(), &state)
        });
        let mut metrics: Vec<(String, String)> = report
            .values
            .into_iter()
            .map(|(k, v)| (k, v.value))
            .collect();
        metrics.sort();
        metrics
    }

    pub fn nsi_feedback_prompt(&self) -> bool {
        use teams_cli::calling::quality_survey as cqf;
        let (opted_in, always) = self.cqf_opt_in();
        let form_on = api::ecs::setting("calling", "renderLocalNSIFeedbackForm")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let ring = api::ecs::ring();
        let roll = (uuid::Uuid::new_v4().as_u128() % 1_000_000) as f64 / 1_000_000.0;
        // The harness asks every time, as it does for the survey.
        let asked = opted_in && (always || cqf::nsi_feedback_sampled(form_on, &ring, roll));
        tracing::info!(opted_in, form_on, ring, asked, "network indicator feedback");
        asked
    }

    pub fn call_media_path_age_ms(&self) -> i32 {
        teams_cli::calling::call_health::current()
            .path_age_ms()
            .map_or(-1, |a| a.min(i32::MAX as u64) as i32)
    }

    pub fn nsi_always_shown(&self) -> bool {
        api::ecs::setting("calling", "alwaysRenderLocalNetworkStrengthIndicator")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn nsi_feedback_details(&self, state_json: &QString) -> QString {
        let state: serde_json::Value =
            serde_json::from_str(&state_json.to_string()).unwrap_or_default();
        QString::from(
            teams_cli::calling::quality_survey::nsi_report_details(
                &state,
                &Self::call_health_metrics(),
            )
            .as_str(),
        )
    }

    pub fn better_together_devices(&self) -> QString {
        QString::from(crate::better_together::devices_json().as_str())
    }

    pub fn better_together_unpair(&self, endpoint_id: &QString) {
        crate::better_together::unpair(endpoint_id.to_string());
    }
}

/// Name a 1:1 call placed by id alone (a link, a notification, the test
/// harness: no chat title yet) from its person's profile, as a chat names
/// them; until then the stage draws "?" and asks for no picture
/// (TASK-0821).
fn name_unnamed_peer(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>, mri: String) {
    runtime().spawn(async move {
        let Ok(client) = TeamsClient::new().await else {
            return;
        };
        let Some(name) = api::messages::person_name(&client, &mri).await else {
            return;
        };
        let _ = qt.queue(move |_| {
            let (peer, peer_id) = (
                calling::call_peer().to_string(),
                calling::call_peer_id().to_string(),
            );
            if calling_logic::names_unnamed_peer(&peer, &peer_id, &mri) {
                calling::set_call_peer(QString::from(name.as_str()));
            }
        });
    });
}

/// A transfer to us (Teams' transfer request): the call to the target is
/// placed, the call we're transferred from hands over to it (its mute
/// comes along), Teams is told how it went, and the window shows the new
/// call. The decisions are in `calling_logic` (`transfer_call`,
/// `transferred_peer`, the completion codes).
pub(crate) async fn take_transfer(
    qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    request: teams_cli::calling::incoming::TransferRequest,
) {
    let auth = match CallAuth::load().await {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("transfer: {}", short_error(&e));
            return;
        }
    };
    let my_oid = teams_cli::config::Config::load()
        .ok()
        .and_then(|c| c.object_id())
        .unwrap_or_default();
    let (chat, extras) = calling_logic::transfer_call(&my_oid, &request);
    let tag = outgoing::new_call_tag();
    let (_cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
    // The new call's mute: the call we're transferred from's, from its
    // first frame, and a click while it's placed reaches it (TASK-1131).
    let mute = {
        let slot = call_slot().lock().await;
        begin_mute(slot.shown_mute())
    };
    let result = teams_cli::calling::webrtc_audio::with_call_mute(
        mute.clone(),
        outgoing::place_transfer_call(&chat, &request.target_mri, &extras, &tag, cancel_rx),
    )
    .await;
    if result.is_err() {
        end_start(&mute);
    }
    match result {
        Ok(call) => {
            // The call we're transferred from: its mute goes with us (Teams
            // keeps it; the window keeps showing it). First, before
            // anything else waits, as it is now; again at the hand-over
            // below, where a change made meanwhile counts.
            // (Under the slot's lock: a click is either before it or
            // after, TASK-1131.)
            let muted = {
                let slot = call_slot().lock().await;
                let muted = slot.shown_mute();
                call.set_muted(muted);
                muted
            };
            tracing::info!(muted, "transferred call connected");
            let e2ee = call.is_e2ee();
            let e2ee_numbers = call.e2ee_numbers().join(" ");
            let answered_by = call.answered_by().map(str::to_string);
            let mut slot = call_slot().lock().await;
            // The hand-over: the mute (the old call's, which the window
            // controlled until now), the conversation told when muted; the
            // calls we leave end on their own, their events not ours.
            let muted = slot.transfer_hand_over();
            let tell = call.take_over_mute(muted);
            // Nothing of a share in it carries over to the new call.
            shared_call_gone(&qt);
            settle_start(&mute, call.mute_flag().as_ref(), |m| call.set_muted(m));
            slot.outgoing = Some(call);
            // The window shows it, queued while the slot is still ours: a
            // mute change made from here on (toggle_mute works on the slot,
            // then queues its own update) comes after this one, never
            // under it.
            show_started_mute(&qt, muted);
            drop(slot);
            // Only now (the old call superseded, its events no longer ours,
            // the new one in its place) tell the transferor: it leaves the
            // old call on the acceptance (Teams' blind transfer), and its
            // end must not end the call we now have.
            if let Some(link) = &request.acceptance_link
                && let Err(e) =
                    teams_cli::calling::incoming::answer_transfer_request(&auth, link, None).await
            {
                tracing::warn!("transfer acceptance: {}", short_error(&e));
            }
            if let Some(link) = &request.completion_link
                && let Err(e) = teams_cli::calling::incoming::answer_transfer_request(
                    &auth,
                    link,
                    Some(calling_logic::TRANSFER_CONNECTED),
                )
                .await
            {
                tracing::warn!("transfer completion: {}", short_error(&e));
            }
            if let Err(e) = tell.await {
                tracing::warn!("transferred call's mute state: {}", short_error(&e));
            }
            let name =
                calling_logic::transferred_peer(&request.target_name, answered_by.as_deref());
            let mri = request.target_mri.clone();
            let _ = qt.queue(move |_| {
                calling::set_call_continues(true);
                calling::set_call_held(false);
                calling::set_call_held_by_peer(false);
                calling::set_call_e2ee(e2ee);
                calling::set_call_e2ee_numbers(QString::from(e2ee_numbers.as_str()));
                calling::set_call_peer(QString::from(name.as_str()));
                calling::set_call_peer_id(QString::from(mri.as_str()));
            });
        }
        Err(e) => {
            tracing::warn!("transferred call failed: {}", short_error(&e));
            // The call we were transferred from carries on (Teams'
            // onTransferFailed keeps it); the failed leg's late events (its
            // end, tagged) are its own, not the call shown's.
            call_slot().lock().await.left_tags.push(tag.clone());
            if let Some(link) = &request.completion_link {
                let _ = teams_cli::calling::incoming::answer_transfer_request(
                    &auth,
                    link,
                    Some(calling_logic::TRANSFER_FAILED),
                )
                .await;
            }
        }
    }
}

/// `setVideoWidths`' JSON: `[[mri, px], …]` in the stage's order (or an
/// object `{mri: px}`, unordered): the widths and the order.
pub(crate) fn parse_video_widths(
    json: &str,
) -> (std::collections::HashMap<String, f64>, Vec<String>) {
    let mut widths = std::collections::HashMap::new();
    let mut order = Vec::new();
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(serde_json::Value::Array(pairs)) => {
            for p in pairs {
                // (The first width for a tile wins.)
                if let (Some(id), Some(w)) = (p[0].as_str(), p[1].as_f64())
                    && !widths.contains_key(id)
                {
                    widths.insert(id.to_string(), w);
                    order.push(id.to_string());
                }
            }
        }
        Ok(serde_json::Value::Object(m)) => {
            for (id, w) in m {
                if let Some(w) = w.as_f64() {
                    widths.insert(id, w);
                }
            }
        }
        _ => {}
    }
    (widths, order)
}

/// Teams Rooms' handling of an incoming call (RigelCallHandler's
/// onCallStateNotified, then byomAutoAcceptService.acceptCall): fetch the
/// full invitation (its invitationData), decide within Teams' 4 seconds,
/// then accept by itself (the microphone on, the camera when video is
/// allowed; a meeting's invitation joins as a meeting) or ring on the
/// room's console for someone in the room to answer.
pub(crate) async fn room_incoming(
    qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    call_id: Option<String>,
    peer: String,
    peer_id: String,
    video: bool,
) {
    use teams_cli::calling::room_mode::Decision;
    let (conference, thread) = {
        let slot = call_slot().lock().await;
        match slot.ringing.as_ref().filter(|c| c.call_id() == call_id) {
            Some(c) => (c.is_conference(), c.thread_id()),
            None => return,
        }
    };
    let auto_exit = teams_cli::calling::room_mode::auto_exits_when_alone(thread.as_deref());
    let checked = tokio::time::timeout(std::time::Duration::from_secs(4), async {
        let auth = CallAuth::load().await.ok();
        // The early attach goes out without the slot; its reply is kept
        // on the call if it's still ringing.
        let probe = {
            let slot = call_slot().lock().await;
            let call = slot.ringing.as_ref().filter(|c| c.call_id() == call_id)?;
            auth.as_ref().and_then(|a| a.probe_video_request(call))
        };
        let probed = match probe {
            Some(request) => Some(request.await),
            None => None,
        };
        let mut slot = call_slot().lock().await;
        let call = slot.ringing.as_mut().filter(|c| c.call_id() == call_id)?;
        if let Some(probed) = probed {
            call.probed(probed);
        }
        let tenant = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.tenant_id());
        Some((
            crate::room_host::decide(call, tenant.as_deref()),
            call.has_video(),
            call.meeting_details().cloned(),
        ))
    })
    .await;
    let (decision, offered, details) = match checked {
        Ok(Some(d)) => d,
        // Taken or gone meanwhile.
        Ok(None) => return,
        Err(_) => {
            tracing::info!("room mode: auto-accept timed out");
            (Decision::Ring("Timed_out"), video, None)
        }
    };
    // Teams Rooms' auto exit goes by the meeting's details (its type and
    // schedule; a channel's Meet now is ad hoc too); without them, by its
    // chat.
    let kind = details
        .as_ref()
        .map(teams_cli::calling::room_mode::meeting_kind);
    if let Some(d) = &details {
        let keys: Vec<&String> = d
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        let (meeting_type, end_time) = (d.get("meetingType").cloned(), d.get("endTime").cloned());
        tracing::info!(
            ?kind,
            ?meeting_type,
            ?end_time,
            ?keys,
            "room mode: meeting details"
        );
    }
    // Teams Rooms' title for the call: from its conversation (the chat's
    // topic and kind, else who else is in it).
    let (title, thread_meeting) = match tokio::time::timeout(
        std::time::Duration::from_secs(4),
        room_call_title(thread.as_deref(), &peer, &peer_id),
    )
    .await
    {
        Ok(t) => t,
        Err(_) => (
            teams_cli::calling::room_mode::call_title(
                &teams_cli::calling::room_mode::CallConversation {
                    others: vec![peer.clone()],
                    ..Default::default()
                },
            ),
            None,
        ),
    };
    // Without the invitation's meeting details, the chat's meeting.
    let auto_exit = calling_logic::room_auto_exit(
        auto_exit,
        kind.as_ref().map(|k| k.adhoc),
        thread_meeting.as_ref().map(|m| m.meeting_type.as_str()),
    );
    let meeting_end = calling_logic::room_meeting_end(
        kind.and_then(|k| k.end),
        thread_meeting.as_ref().map(|m| m.end.as_str()),
    );
    tracing::info!(title_len = title.chars().count(), %meeting_end, auto_exit, "room mode: call title");
    let accept = calling_logic::room_accepts(&decision);
    if let Decision::Ring(reason) = decision {
        tracing::info!(reason, "room mode: ringing on the console");
    }
    let _ = qt.queue(move |mut this| {
        calling::set_call_peer(QString::from(peer.as_str()));
        calling::set_call_peer_id(QString::from(peer_id.as_str()));
        calling::set_call_video_offered(offered);
        calling::set_call_meeting(conference);
        calling::set_call_scheduled(false);
        calling::set_call_meet_now(false);
        calling::set_call_adhoc_meeting(false);
        calling::set_call_group(false);
        this.as_mut().rust_mut().roster.clear();
        this.as_mut().rust_mut().room_auto_exit = auto_exit;
        with_core(|b| b.set_room_meeting_end(QString::from(meeting_end.as_str())));
        // The meeting's chat: its calendar entry (end time) for Teams Rooms'
        // end-of-meeting auto exit.
        calling::set_call_thread_id(QString::from(thread.as_deref().unwrap_or_default()));
        this.as_mut().rust_mut().room_saw_others = false;
        this.as_mut().rust_mut().room_escalated = false;
        this.as_mut().rust_mut().room_call_title = title;
        calling::set_call_state(QString::from("ringing"));
        if let Some(video) = accept {
            tracing::info!(video, conference, "room mode: auto-accepting");
            this.as_mut().accept_call(video);
        }
    });
}

/// Our endpoint muted (or unmuted) by the meeting, from a rosterUpdate.
/// One that comes while we are still joining (no call in the slot yet,
/// such as the service muting us as we join after Mute all) is kept and
/// applied once the join shows (`replay_early_rosters`).
pub(crate) async fn own_server_mute(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    json: &str,
) {
    let mut slot = call_slot().lock().await;
    let Some(call) = slot.outgoing.as_ref() else {
        slot.keep_early_roster(std::time::Instant::now(), json);
        return;
    };
    // Our sharing server-muted (Share's disabled rules, share_gate): only
    // updates that list a shared-screen stream are read again.
    if let Some(ep) = call.endpoint_id()
        && json.contains("\"applicationsharing-video\"")
        && json.contains(ep)
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(json)
        && let Some(m) = teams_cli::calling::share_gate::own_sharing_server_muted(&v, ep)
    {
        let _ = qt.queue(move |_| {
            if calling::call_sharing_server_muted() != m {
                calling::set_call_sharing_server_muted(m);
            }
        });
    }
    let Some(server_muted) = call
        .endpoint_id()
        .and_then(|id| teams_cli::calling::roster::own_server_muted(json, id))
    else {
        return;
    };
    let was = call.is_server_muted();
    call.set_server_muted(server_muted);
    if server_muted != was {
        tracing::info!(server_muted, "the meeting changed our mute");
    }
    drop(slot);
    let _ = qt.queue(move |mut this| {
        if calling::call_muted_by_meeting() != server_muted {
            calling::set_call_muted_by_meeting(server_muted);
        }
        if alerts_muted_remotely(
            server_muted,
            calling::call_muted(),
            calling::call_has_audio(),
        ) {
            let n = calling::call_muted_remotely() + 1;
            calling::set_call_muted_remotely(n);
        }
        let turn = meeting_mute_turn(
            server_muted,
            calling::call_muted(),
            this.rust().unmute_pending,
            calling::call_recording_consent_required(),
        );
        if turn == MeetingMuteTurn::Mute {
            calling::set_call_muted(true);
            runtime().spawn(async {
                if let Some(call) = call_slot().lock().await.outgoing.as_ref() {
                    call.set_muted(true);
                }
            });
        } else if turn == MeetingMuteTurn::DropPending {
            this.as_mut().rust_mut().unmute_pending = false;
        } else if turn == MeetingMuteTurn::Unmute {
            this.as_mut().rust_mut().unmute_pending = false;
            calling::set_call_muted(false);
            // Then our own endpoint state says unmuted too.
            runtime().spawn(async {
                let published = outgoing_request(|call| {
                    call.set_muted(false);
                    call.publish_mute_request(false)
                })
                .await;
                if let Some(Err(e)) = published {
                    tracing::warn!("mute state: {}", short_error(&e));
                }
            });
        }
    });
}

/// The rosterUpdates that came while we were joining, applied to our own
/// mute once the join shows: only the joined call's (its callback tag),
/// never those of a join that failed or was withdrawn (the endpoint id is
/// the same from call to call).
async fn replay_early_rosters(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    let (early, tag) = {
        let mut slot = call_slot().lock().await;
        let tag = slot.outgoing.as_ref().map(|c| c.call_tag().to_string());
        (std::mem::take(&mut slot.early_rosters), tag)
    };
    let Some(tag) = tag else {
        return;
    };
    for json in early_rosters_for(early, &tag, std::time::Instant::now()) {
        own_server_mute(&qt, &json).await;
    }
}

/// The cameras in the order they take the receive slots: focused people
/// (pinned, spotlighted, sign language) first, then the tiles shown in
/// the stage's order, then everyone else as the roster lists them.
pub(crate) fn sort_cameras(cameras: &mut [(String, i64, u32)], focus: &[String], order: &[String]) {
    cameras.sort_by_key(|c| {
        (
            focus.iter().position(|f| *f == c.0).unwrap_or(usize::MAX),
            order.iter().position(|o| *o == c.0).unwrap_or(usize::MAX),
        )
    });
}

/// Whether a call ended because we withdrew it (hung up while it rang:
/// outgoing's 487 "Call cancelled"), which is no error to show.
fn call_was_cancelled(e: &anyhow::Error) -> bool {
    format!("{e:#}").contains("Call cancelled")
}

/// Whether Leave came for the call being answered: its cancel, kept as a
/// placing call's, was sent (not merely dropped as the answer finished).
fn left_while_answering(left: &mut tokio::sync::oneshot::Receiver<()>) -> bool {
    left.try_recv().is_ok()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod cancelled_call_tests {
    use super::{
        CANCEL_PLACING_TESTS, call_was_cancelled, clear_cancel_placing, left_while_answering,
        set_cancel_placing, take_cancel_placing,
    };

    #[test]
    fn a_withdrawn_call_is_no_error() {
        let e = anyhow::anyhow!("Call cancelled").context("outgoing call");
        assert!(call_was_cancelled(&e));
        assert!(!call_was_cancelled(&anyhow::anyhow!("486 Busy Here")));
    }

    /// A call being answered (waiting for the push channel, TASK-0803)
    /// keeps its Leave as a placing call does: Leave takes and sends it,
    /// and the answer is withdrawn; an answer nobody left isn't, and
    /// clears its own Leave when it's done.
    #[test]
    fn leave_withdraws_a_call_being_answered() {
        let _serial = CANCEL_PLACING_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (leave, mut left) = tokio::sync::oneshot::channel();
        let answering = set_cancel_placing(leave);
        assert!(!left_while_answering(&mut left));
        assert!(take_cancel_placing().is_some_and(|c| c.send(()).is_ok()));
        assert!(left_while_answering(&mut left));
        clear_cancel_placing(answering);

        let (leave, mut left) = tokio::sync::oneshot::channel();
        let answering = set_cancel_placing(leave);
        clear_cancel_placing(answering);
        assert!(take_cancel_placing().is_none());
        assert!(!left_while_answering(&mut left));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod stage_video_tests {
    use super::{parse_video_widths, sort_cameras};

    #[test]
    fn widths_keep_the_stage_order() {
        let (w, order) = parse_video_widths(r#"[["8:b",320],["8:a",640.5],["8:b",1]]"#);
        assert_eq!(order, ["8:b", "8:a"]);
        assert_eq!(w["8:a"], 640.5);
        assert_eq!(w["8:b"], 320.0);
        let (w, order) = parse_video_widths(r#"{"8:a":100}"#);
        assert!(order.is_empty());
        assert_eq!(w["8:a"], 100.0);
        assert!(parse_video_widths("nonsense").0.is_empty());
    }

    #[test]
    fn shown_tiles_take_the_slots_first() {
        let mut cams: Vec<(String, i64, u32)> = ["8:a", "8:b", "8:c", "8:d"]
            .iter()
            .enumerate()
            .map(|(i, m)| (m.to_string(), i as i64, 320))
            .collect();
        sort_cameras(&mut cams, &["8:c".into()], &["8:d".into(), "8:b".into()]);
        let ids: Vec<&str> = cams.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(ids, ["8:c", "8:d", "8:b", "8:a"]);
    }
}

/// How long Teams waits for the roster to confirm a raised or lowered hand
/// before it rolls the change back.
const HAND_CONFIRM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Teams' reply to a re-offer of ours (camera or screen). Returns false
/// when it isn't one (some other mediaAnswer), so the event is handled as
/// before.
pub(crate) async fn reoffer_reply(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    reply: anyhow::Result<teams_cli::calling::incoming::ReofferAnswer>,
) -> bool {
    let generation = call_generation();
    // The answer is taken by the call whose re-offer waits, at once (a
    // token refresh for its acknowledgement is awaited only after, and the
    // acknowledgement goes to that call only).
    let mut guard = call_slot().lock().await;
    let slot = &mut *guard;
    let pending = slot.share_pending.take();
    let Some(mut call) = MediaCall::of(slot).filter(|c| c.reoffer_pending()) else {
        slot.share_pending = pending;
        return false;
    };
    let answered = media_call_id(&call);
    // The answer's acknowledgement link: acknowledged once the slot is let go.
    let mut ack = None;
    // What a refusal dropped (the window shows only that change failing).
    let mut failed = None;
    let outcome = match reply {
        Ok(answer) => {
            ack = answer.ack.clone();
            call.take_reoffer_answer(&answer.sdp)
        }
        Err(e) => {
            failed = call.cancel_reoffer();
            // Glare: refused while its own renegotiation was in progress.
            // Ours goes again once theirs is answered (or shortly, if none
            // comes), as Teams does; what waits for it (a capture) waits on.
            if let Some(change) = failed
                && teams_cli::calling::incoming::is_glare(&e)
            {
                call.note_glare(change);
                slot.share_pending = pending;
                drop(guard);
                tracing::info!(?change, "re-offer refused for glare; it goes again");
                let qt = qt.clone();
                runtime().spawn(async move {
                    tokio::time::sleep(GLARE_FALLBACK).await;
                    resend_after_glare(&qt).await;
                });
                return true;
            }
            Err(e)
        }
    };
    // What the UI shows afterwards: (camera, sharing), when they change.
    // A camera that didn't start counts as Teams counts a busy camera.
    let mut camera_start = false;
    let step = outcome.map(|(change, taken)| {
        if !taken {
            failed = Some(change);
        }
        calling_logic::reoffer_step(change, taken, pending)
    });
    let result: anyhow::Result<(Option<bool>, Option<bool>)> = match step {
        // The policy as it is now: it may have changed while Teams answered.
        Ok(ReofferStep::StartShare(_)) if !share_still_allowed() => {
            tracing::info!("share: your meeting policy doesn't allow it");
            Err(anyhow::anyhow!(
                "Your meeting policy doesn't allow sharing this"
            ))
        }
        Ok(ReofferStep::StartShare((capture, frames))) => call
            .start_share(capture, frames)
            .map(|()| (None, Some(true))),
        Ok(ReofferStep::StartCamera) => {
            camera_start = true;
            // The policy as it is now: it may have changed while Teams
            // answered.
            video_allowed_now()
                .and_then(|()| call.set_camera(true))
                .map(|()| (Some(true), None))
        }
        Ok(ReofferStep::Show(camera, sharing)) => Ok((camera, sharing)),
        Ok(ReofferStep::Refused(why)) => Err(anyhow::anyhow!(why)),
        Ok(ReofferStep::Unmixed { asked, taken }) => {
            tracing::info!(asked, taken, "spatial audio: meeting audio renegotiated");
            Ok((None, None))
        }
        Err(e) => Err(e),
    };
    // A meeting is told what our camera and sharing lines now do, as Teams
    // does, so its roster shows them and others can ask for them.
    drop(guard);
    // The window shows it at once, for this call only (the call shown may
    // change while the acknowledgement is out).
    match result {
        Ok((camera, sharing)) => {
            tracing::info!(?camera, ?sharing, "media changed");
            let _ = qt.queue(move |mut this| {
                if call_generation() != generation {
                    return;
                }
                if let Some(c) = camera {
                    this.as_mut().show_call_camera(c);
                }
                if let Some(s) = sharing {
                    calling::set_call_sharing(s);
                    // (Checked again now it shows as sharing: TASK-0642.)
                    if s {
                        enforce_media_policy();
                    }
                }
            });
            if sharing == Some(true) {
                spawn_share_watch(qt.clone());
            }
        }
        Err(e) if camera_start => {
            let _ = qt.queue(move |mut this| {
                if call_generation() == generation {
                    this.as_mut().camera_start_failed(&e);
                }
            });
        }
        Err(e) => show_reoffer_refused(qt, generation, failed, &e),
    }
    if let Some(link) = ack {
        let auth = answered_call_auth().await;
        let ack = MediaCall::of(&mut *call_slot().lock().await)
            .filter(|c| answered.is_some() && media_call_id(c) == answered)
            .map(|c| c.acknowledge_answer_request(&auth, &link));
        match ack {
            Some(ack) => {
                if let Err(e) = ack.await {
                    tracing::warn!("re-offer: {}", short_error(&e));
                }
            }
            None => tracing::info!("re-offer: the call changed before its answer was acknowledged"),
        }
    }
    true
}

/// How long a re-offer refused for glare waits for the other side's own
/// re-offer (whose answer sends ours again at once) before it goes again
/// anyway: Teams retries once its in-progress negotiation completes, which
/// we see only when it is a re-offer to us.
const GLARE_FALLBACK: std::time::Duration = std::time::Duration::from_secs(2);

/// A re-offer of ours that came to nothing (refused, unanswered, or given up
/// after glare): the window says so. Sharing shows off only when it was our
/// screen's (or isn't known).
fn show_reoffer_refused(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    generation: u64,
    failed: Option<Reoffer>,
    e: &anyhow::Error,
) {
    tracing::warn!(?failed, "re-offer: {}", short_error(e));
    let text = short_error(e);
    let share = calling_logic::refusal_stops_sharing(failed);
    let _ = qt.queue(move |_| {
        if call_generation() != generation {
            return;
        }
        if share {
            calling::set_call_sharing(false);
        }
        core_status(QString::from(text.as_str()));
    });
}

/// `change` came to nothing (no answer in time, or given up after glare),
/// as the call refusing it: a capture waiting for it is let go and the
/// window says so, so the camera and Share work again (TASK-0906).
fn reoffer_came_to_nothing(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    generation: u64,
    change: Reoffer,
) {
    match calling_logic::reoffer_step(change, false, None::<()>) {
        ReofferStep::Refused(why) => {
            show_reoffer_refused(qt, generation, Some(change), &anyhow::anyhow!(why));
        }
        ReofferStep::Show(camera, sharing) => {
            let _ = qt.queue(move |mut this| {
                if call_generation() != generation {
                    return;
                }
                if let Some(c) = camera {
                    this.as_mut().show_call_camera(c);
                }
                if let Some(s) = sharing {
                    calling::set_call_sharing(s);
                }
            });
        }
        ReofferStep::Unmixed { asked, .. } => {
            tracing::info!(
                asked,
                "spatial audio: the meeting's audio wasn't renegotiated"
            );
        }
        ReofferStep::StartCamera | ReofferStep::StartShare(()) => {}
    }
}

/// No answer came to our re-offer `token` (never reused, even by a new media
/// session of the same call) on call `id` in
/// [`teams_cli::calling::webrtc_audio::REOFFER_ANSWER_TIMEOUT`]: it's
/// dropped as refused, as Teams drops its own (its MEDIA_FINAL_ANSWER_TIMEOUT
/// goes the way of a rejection), and the window says so. Nothing when it
/// was answered or replaced meanwhile.
pub(crate) async fn reoffer_timed_out(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    id: Option<String>,
    token: u64,
) {
    let generation = call_generation();
    let mut guard = call_slot().lock().await;
    let slot = &mut *guard;
    let Some(change) = MediaCall::of(slot)
        .filter(|c| media_call_id(c) == id)
        .and_then(|c| c.expire_reoffer(token))
    else {
        return;
    };
    if change == Reoffer::Share(true) {
        slot.share_pending = None;
    }
    drop(guard);
    tracing::warn!(
        ?change,
        secs = teams_cli::calling::webrtc_audio::REOFFER_ANSWER_TIMEOUT.as_secs(),
        "re-offer: no answer; dropped as refused"
    );
    reoffer_came_to_nothing(qt, generation, change);
}

/// A re-offer of ours dropped by glare goes again (the other side's own
/// re-offer was just answered, or it refused ours while renegotiating), up
/// to [`teams_cli::calling::webrtc_audio::GLARE_RETRIES`] times as Teams
/// does; then it's given up as refused. Nothing when none waits.
pub(crate) async fn resend_after_glare(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    let generation = call_generation();
    if !MediaCall::of(&mut *call_slot().lock().await).is_some_and(|c| c.glare_waiting()) {
        return;
    }
    let auth = answered_call_auth().await;
    // (what went again or was given up, given up, the call's queue)
    let mut what = None;
    let sent = media_op(|slot, queue| {
        let (change, again) = media_by_queue(slot, queue)?.take_glare_resend()?;
        what = Some((change, !again, queue.clone()));
        if !again {
            if change == Reoffer::Share(true) {
                slot.share_pending = None;
            }
            return None;
        }
        tracing::info!(?change, "glare: our re-offer goes again");
        Some(media_by_queue(slot, queue)?.offer_media_op(&auth, change))
    })
    .await;
    match (what, sent) {
        (Some((change, true, _)), _) => {
            tracing::warn!(
                ?change,
                "glare: our re-offer was refused every time; given up"
            );
            reoffer_came_to_nothing(qt, generation, change);
        }
        (Some((change, false, queue)), Some(Err(e))) => {
            tracing::warn!(
                ?change,
                "glare: our re-offer didn't go again: {}",
                short_error(&e)
            );
            // Its screen capture waited for it: let go of it on that call,
            // as a share's first re-offer that fails to go out does.
            if change == Reoffer::Share(true) {
                let mut slot = call_slot().lock().await;
                if MediaCall::of(&mut slot).is_some_and(|c| c.queue().same(&queue)) {
                    slot.share_pending = None;
                }
            }
            reoffer_came_to_nothing(qt, generation, change);
        }
        _ => {}
    }
}

/// What the hand shows once the roster says `roster` (raised or not)
/// while `pending` (raised, turn) waits for confirmation: the pending
/// state until the roster agrees, then the roster's. Returns (shown, the
/// pending change still waiting).
pub(crate) fn hand_after_roster(
    roster: bool,
    pending: Option<(bool, u64)>,
) -> (bool, Option<(bool, u64)>) {
    match pending {
        Some((want, turn)) if want != roster => (want, Some((want, turn))),
        _ => (roster, None),
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod hand_tests {
    use super::hand_after_roster;

    #[test]
    fn a_pending_hand_waits_for_the_roster() {
        // Raised, the roster still says lowered: stays raised, pending.
        assert_eq!(
            hand_after_roster(false, Some((true, 1))),
            (true, Some((true, 1)))
        );
        // The roster confirms it.
        assert_eq!(hand_after_roster(true, Some((true, 1))), (true, None));
        // Nothing pending: the roster's state (lowered by an organizer).
        assert_eq!(hand_after_roster(false, None), (false, None));
    }
}

/// Teams' Copilot area in a call's History details (26304, 187223's `fn`
/// and the context it reads): which button shows and what it opens.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct CallSummaryCopilot {
    /// "copilot", "recap", or "" for none.
    pub button: &'static str,
    /// What the button opens: "details" (the call's Copilot in Details, its
    /// `rn` pane; in recap mode its recap) or "bizChat" (Microsoft 365
    /// Copilot for the call).
    pub opens: &'static str,
    /// A second button opening Microsoft 365 Copilot for the call
    /// (meeting_collab_recap_m365_copilot_button).
    pub m365: bool,
    /// Teams shows its newer container (`un`, enableNewCallsRecap2) instead.
    pub newer: bool,
}

/// The rule: Teams' context gives isCopilotEnabled (the licence) and
/// isCopilotRecapModeEnabled (isTPManagement and Calling's
/// enableCopilotRecapInCallSummary). With enableNewCallsRecap2 and either,
/// the newer container shows instead. Otherwise a Copilot user gets
/// "Copilot": Microsoft 365 Copilot when enableBizChatCopilotForCallingDetails
/// is on and enableBizChatM365CopilotForCallDetails off, else the Copilot
/// pane, plus the Microsoft 365 Copilot button when that second flag is on.
/// A user in recap mode without Copilot gets "Recap" while
/// enableNewCallsRecap is off. Anyone else gets nothing.
pub(crate) fn call_summary_copilot(
    copilot: bool,
    tp_management: bool,
    calling: impl Fn(&str) -> bool,
) -> CallSummaryCopilot {
    let recap_mode = tp_management && calling("enableCopilotRecapInCallSummary");
    let none = CallSummaryCopilot {
        button: "",
        opens: "",
        m365: false,
        newer: false,
    };
    if calling("enableNewCallsRecap2") && (copilot || recap_mode) {
        return CallSummaryCopilot {
            newer: true,
            ..none
        };
    }
    if copilot {
        let m365 = calling("enableBizChatM365CopilotForCallDetails");
        let biz = !m365 && calling("enableBizChatCopilotForCallingDetails");
        return CallSummaryCopilot {
            button: "copilot",
            opens: if biz { "bizChat" } else { "details" },
            m365,
            newer: false,
        };
    }
    if recap_mode && !calling("enableNewCallsRecap") {
        return CallSummaryCopilot {
            button: "recap",
            opens: "details",
            ..none
        };
    }
    none
}

/// Whether Teams' newer recap shows a call's recording in its History
/// details (26304 context `isNewCallsRecapAvailable`: Copilot or Teams
/// Premium's isTPManagement, with Calling's enableNewCallsRecap): the
/// recording's chat card. Otherwise its older "Recording and transcript"
/// section (187223 `vt`): the recording and transcript tiles.
pub(crate) fn new_calls_recap_available(
    copilot: bool,
    tp_management: bool,
    calling: impl Fn(&str) -> bool,
) -> bool {
    (copilot || tp_management) && calling("enableNewCallsRecap")
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod call_summary_copilot_tests {
    use super::*;

    /// The newer recap (the chat card) needs Copilot or Teams Premium, and
    /// Calling's enableNewCallsRecap: ost-test1 (Copilot) saw the card,
    /// ost-test2 (neither) the older section (2026-12-13).
    #[test]
    fn the_newer_recap_needs_copilot_or_premium() {
        let on = |k: &str| k == "enableNewCallsRecap";
        let off = |_: &str| false;
        assert!(new_calls_recap_available(true, false, on));
        assert!(new_calls_recap_available(false, true, on));
        assert!(!new_calls_recap_available(false, false, on));
        assert!(!new_calls_recap_available(true, true, off));
    }

    /// One case of Teams' rule: the licence, isTPManagement and the Calling
    /// flags on, and what shows.
    struct Case {
        copilot: bool,
        tp: bool,
        on: &'static [&'static str],
        button: &'static str,
        opens: &'static str,
        m365: bool,
        newer: bool,
    }

    const fn case(
        copilot: bool,
        tp: bool,
        on: &'static [&'static str],
        button: &'static str,
        opens: &'static str,
        m365: bool,
        newer: bool,
    ) -> Case {
        Case {
            copilot,
            tp,
            on,
            button,
            opens,
            m365,
            newer,
        }
    }

    const BIZ: &str = "enableBizChatCopilotForCallingDetails";
    const M365: &str = "enableBizChatM365CopilotForCallDetails";
    const RECAP: &str = "enableCopilotRecapInCallSummary";
    const NEW: &str = "enableNewCallsRecap";
    const NEW2: &str = "enableNewCallsRecap2";

    /// Teams' rule over the licence, recap mode and Calling's flags.
    #[test]
    fn the_details_copilot_area_follows_teams_rule() {
        let cases = [
            // Copilot, no flags.
            case(true, false, &[], "copilot", "details", false, false),
            // ost-test1 on testpc1 (2026-12-12/13): one "Copilot" button,
            // opening Microsoft 365 Copilot for the call.
            case(true, false, &[BIZ], "copilot", "bizChat", false, false),
            case(true, false, &[M365], "copilot", "details", true, false),
            case(true, false, &[BIZ, M365], "copilot", "details", true, false),
            // Copilot with recap mode too: still Copilot.
            case(true, true, &[RECAP], "copilot", "details", false, false),
            // Recap mode without Copilot: Recap, unless enableNewCallsRecap.
            case(false, true, &[RECAP], "recap", "details", false, false),
            case(false, true, &[RECAP, NEW], "", "", false, false),
            // Teams Premium without Calling's recap flag: no recap mode.
            case(false, true, &[], "", "", false, false),
            // Neither.
            case(false, false, &[RECAP, BIZ], "", "", false, false),
            // The newer container takes over for Copilot or recap mode only.
            case(true, false, &[NEW2], "", "", false, true),
            case(false, true, &[NEW2, RECAP], "", "", false, true),
            case(false, false, &[NEW2], "", "", false, false),
        ];
        for (i, c) in cases.iter().enumerate() {
            let got = call_summary_copilot(c.copilot, c.tp, |k| c.on.contains(&k));
            assert_eq!(
                (got.button, got.opens, got.m365, got.newer),
                (c.button, c.opens, c.m365, c.newer),
                "case {i}"
            );
        }
    }
}

/// The main meeting's compliance recorders (the window's JSON) while the
/// organizer visits a breakout room and the meeting is held (TASK-0642):
/// kept from the meeting as the room's join clears the window, updated by
/// the held meeting's own events, and shown again on return.
pub(crate) fn held_main_compliance() -> std::sync::MutexGuard<'static, String> {
    static HELD: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// A call's meeting capability flags and compliance recorders (TASK-0642),
/// cleared at every call boundary: a call ending, and every new call
/// (placed, answered, a group call or meeting joined), so none carries over.
pub(crate) fn reset_meeting_policy_state() {
    calling::set_call_reactions_off(false);
    calling::set_call_presenter_limited(false);
    calling::set_call_identities_masked(false);
    calling::set_call_compliance_json(QString::default());
}

/// What your meeting policy allows a call now, from the account's settings
/// (`settings_json`): whether video is off (mt.callingPolicy
/// videoAllowedByPolicy false; Teams' isVideoAllowedByPolicy) and the
/// screen sharing mode (screenSharingMode; Teams' ScreenSharingService,
/// "EntireScreen" when it doesn't say) (TASK-0642).
///
/// Until the settings have loaded (just after sign-in, while they load, or
/// when they couldn't) the policy isn't known, and both fail closed: video
/// off and sharing "Disabled". Loaded, a work account always has the gates
/// (fetched, the last one cached for the account, or Teams' own fallback);
/// a personal account has none, and nothing is gated.
fn media_policy_of(settings: &str) -> (bool, String) {
    let loaded = serde_json::from_str::<serde_json::Value>(settings)
        .ok()
        .filter(|v| v["loaded"].as_bool() == Some(true));
    let Some(v) = loaded else {
        return (true, "Disabled".to_string());
    };
    let policy = &v["mt"]["callingPolicy"];
    let video_off = policy["videoAllowedByPolicy"].as_bool() == Some(false);
    let mode = policy["screenSharingMode"]
        .as_str()
        .unwrap_or("EntireScreen")
        .to_string();
    (video_off, mode)
}

/// Your meeting policy turned video off, or isn't known yet
/// ([`media_policy_of`]): no camera starts in a call (TASK-0642).
pub(crate) fn video_policy_off() -> bool {
    media_policy_of(&settings::settings_json()).0
}

/// The media policy as last known on the Qt thread, for code off it (a
/// share's picker finishing on the runtime): [`media_policy_of`] when the
/// settings last loaded, failing closed before.
fn media_policy_now() -> &'static std::sync::Mutex<(bool, String)> {
    static NOW: std::sync::OnceLock<std::sync::Mutex<(bool, String)>> = std::sync::OnceLock::new();
    NOW.get_or_init(|| std::sync::Mutex::new((true, "Disabled".to_string())))
}

/// The source kind of the screen share being started (from its picker to
/// Teams' answer of the re-offer that carries it); None for content from a
/// camera. The sinks that start sending check it against the policy as it
/// is then.
fn share_in_flight() -> &'static std::sync::Mutex<Option<teams_cli::calling::screencast::Source>> {
    static KIND: std::sync::Mutex<Option<teams_cli::calling::screencast::Source>> =
        std::sync::Mutex::new(None);
    &KIND
}

/// A share of `kind` is being started ([`share_in_flight`]).
pub(crate) fn set_share_in_flight(kind: Option<teams_cli::calling::screencast::Source>) {
    *share_in_flight().lock().unwrap_or_else(|e| e.into_inner()) = kind;
}

/// Whether the share being started is still allowed by the meeting policy
/// as it is now ([`media_policy_now`]), checked where sending starts:
/// offer_capture's start in a meeting, and the start once Teams answers
/// the re-offer (TASK-0642, Codex security review).
pub(crate) fn share_still_allowed() -> bool {
    match *share_in_flight().lock().unwrap_or_else(|e| e.into_inner()) {
        Some(kind) => share_source_allowed(kind, &screen_sharing_mode_now()) == Some(kind),
        None => true,
    }
}

/// Err when the meeting policy as last known ([`media_policy_now`]) has
/// video off: every point where a camera starts sending checks it, off the
/// Qt thread too, so a camera asked for before the policy changed can't
/// start after (TASK-0642, Codex security review).
pub(crate) fn video_allowed_now() -> anyhow::Result<()> {
    if media_policy_now()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .0
    {
        anyhow::bail!("Your meeting policy turned video off");
    }
    Ok(())
}

/// [`media_policy_now`]'s screen sharing mode.
pub(crate) fn screen_sharing_mode_now() -> String {
    media_policy_now()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .1
        .clone()
}

/// Your meeting policy's screen sharing ([`media_policy_of`]).
fn screen_sharing_mode() -> String {
    media_policy_of(&settings::settings_json()).1
}

/// The policy checked again where the media is, once it's known or has
/// changed (the settings loaded): a camera that's on with video now off by
/// policy goes off, and a share the policy no longer allows stops. A call
/// placed or answered before the policy was known can't keep media it
/// forbids (TASK-0642, Codex security review).
pub(crate) fn enforce_media_policy() {
    *media_policy_now().lock().unwrap_or_else(|e| e.into_inner()) =
        media_policy_of(&settings::settings_json());
    CALL.with(|mut c| {
        if calling::call_camera_on() && video_policy_off() {
            tracing::info!("camera: your meeting policy turned video off");
            c.as_mut().toggle_camera();
        }
        if calling::call_sharing()
            && let Some(kind) = c.rust().presenting.kind
            && share_source_allowed(kind, &screen_sharing_mode()) != Some(kind)
        {
            tracing::info!("share: your meeting policy doesn't allow it");
            c.as_mut().share_kind(kind);
        }
    });
}

/// What a share of `kind` may capture under the policy's screen sharing
/// `mode`, as Teams' isDesktopSharingAvailable (`=== "EntireScreen"`) and
/// isAppSharingAvailable (`!== "Disabled"`) allow it: a window only for
/// "SingleApplication" (the desktop's picker offers windows alone), none
/// for "Disabled".
pub(crate) fn share_source_allowed(
    kind: teams_cli::calling::screencast::Source,
    mode: &str,
) -> Option<teams_cli::calling::screencast::Source> {
    use teams_cli::calling::screencast::Source;
    match mode {
        "Disabled" => None,
        "SingleApplication" => (kind != Source::Screen).then_some(Source::Window),
        _ => Some(kind),
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod share_policy_tests {
    use super::media_policy_of;
    use super::share_source_allowed;

    #[test]
    fn the_media_policy_fails_closed_until_the_settings_have_loaded() {
        // Not loaded (no settings yet, a load still running or failed):
        // no video, no sharing.
        for settings in [
            "",
            "{}",
            "not json",
            r#"{"loaded":false,"mt":{"callingPolicy":{"videoAllowedByPolicy":true}}}"#,
        ] {
            assert_eq!(
                media_policy_of(settings),
                (true, "Disabled".to_string()),
                "{settings}"
            );
        }
        // Loaded: the policy's own gates.
        let work = r#"{"loaded":true,"mt":{"callingPolicy":{"videoAllowedByPolicy":false,"screenSharingMode":"SingleApplication"}}}"#;
        assert_eq!(
            media_policy_of(work),
            (true, "SingleApplication".to_string())
        );
        let open = r#"{"loaded":true,"mt":{"callingPolicy":{"videoAllowedByPolicy":true,"screenSharingMode":"EntireScreen"}}}"#;
        assert_eq!(media_policy_of(open), (false, "EntireScreen".to_string()));
        // A personal account's settings carry no policy: nothing gated.
        let personal = r#"{"loaded":true,"mt":{},"personal":{}}"#;
        assert_eq!(
            media_policy_of(personal),
            (false, "EntireScreen".to_string())
        );
    }
    use teams_cli::calling::screencast::Source;

    #[test]
    fn the_policy_decides_what_a_share_captures() {
        // Entire screen (and a policy that doesn't say): anything.
        for mode in ["EntireScreen", ""] {
            for kind in [Source::Any, Source::Screen, Source::Window] {
                assert_eq!(share_source_allowed(kind, mode), Some(kind));
            }
        }
        // Single application: windows only; a screen is refused.
        assert_eq!(
            share_source_allowed(Source::Screen, "SingleApplication"),
            None
        );
        assert_eq!(
            share_source_allowed(Source::Window, "SingleApplication"),
            Some(Source::Window)
        );
        assert_eq!(
            share_source_allowed(Source::Any, "SingleApplication"),
            Some(Source::Window)
        );
        // Disabled: nothing.
        for kind in [Source::Any, Source::Screen, Source::Window] {
            assert_eq!(share_source_allowed(kind, "Disabled"), None);
        }
    }
}

/// The call window's audio choice (Turn audio on, Don't use audio), set on
/// the call shown in its own task: only the last choice made is set (two
/// quick ones may run in either order), and the window's last word is the
/// call's own state then (a view shown meanwhile may have said otherwise),
/// for that call only.
fn set_audio_choice(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>, audio_on: bool) {
    let choice = next_audio_choice();
    runtime().spawn(async move {
        let slot = call_slot().lock().await;
        // A later choice is on its way: that one is set.
        if !last_audio_choice(choice) {
            return;
        }
        if let Some(call) = slot.outgoing.as_ref() {
            call.set_no_audio(!audio_on);
        }
        if let Some(call) = slot.active.as_ref() {
            call.set_no_audio(!audio_on);
        }
        // During a move the call being left still has its audio (TASK-1131).
        if let Some(call) = slot.moved_from.as_ref() {
            call.set_no_audio(!audio_on);
        }
        let shown = match (slot.active.as_ref(), slot.outgoing.as_ref()) {
            (Some(c), _) => c.call_id().map(|id| (id, c.audio_on())),
            (None, Some(c)) => Some((c.call_id().to_string(), c.audio_on())),
            _ => None,
        };
        let Some((id, now_on)) = shown else { return };
        // Decided here: mirrored under the lock, the window follows
        // (queued while the slot is held).
        window_shows_audio(now_on);
        let _ = qt.queue(move |this| {
            if last_audio_choice(choice)
                && shown_call_id(this.rust()).as_deref() == Some(id.as_str())
            {
                calling::set_call_has_audio_shown(now_on);
            }
        });
        drop(slot);
    });
}
