// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Outgoing 1:1 calls to Teams users, with WebRTC (DTLS-SRTP) audio.
//!
//! The call is created on the conversation service with our offer, the
//! callee is invited, and the callee's answer comes back over Trouter as a
//! callback on one of the links in our call invitation
//! (`…/callAgent/…/call/acceptance/`). Callbacks arrive through
//! [`crate::event_hub`], so the shared push connection must be running.

use anyhow::{Context, Result, bail};
use std::time::Duration;

use super::call_request::{Op, OpQueue, Request};
use super::signaling;
use super::webrtc_audio::{LocalAudio, WebRtcAudioSession, WebRtcOffer, WebRtcStats};
use crate::config::Config;
use crate::event_hub::{self, EventKind};

/// Most members a group call rings (Teams rings small groups only).
const MAX_RING: usize = 20;

/// How long the callee may ring before we give up.
const RING_TIMEOUT: Duration = Duration::from_secs(60);

/// A placed call that the callee answered.
pub struct OutgoingCall {
    http: reqwest::Client,
    /// A meeting's updateMediaDescriptions link, and the last request id.
    media_descriptions: Option<(String, std::sync::atomic::AtomicU64)>,
    /// Our leg moving to the meeting's call after a lobby admission.
    leg_move: LegMove,
    /// The call's id (our chain id): Teams tags each share and each time
    /// the camera goes on with it ([`MediaTags`]).
    call_id: String,
    /// The tag in this call's callback URLs (events carry it as callTag).
    call_tag: String,
    tags: MediaTags,
    /// The join response's roster (people and their streams).
    joined_roster: Vec<super::roster::Participant>,
    /// The compliance recorders already in the call when we joined (their
    /// bots' states in the join response's roster; TASK-0642).
    joined_compliance: Vec<super::compliance::ComplianceRecording>,
    /// Recorders seen only in reduced form before the call was ours.
    reduced_bots: Vec<String>,
    /// Recorders seen leaving before the call was ours, until seen again:
    /// one back after leaving loses its departure state (Codex).
    departed_bots: Vec<String>,
    skype_token: String,
    end_url: Option<String>,
    call_leg: Option<String>,
    media: Option<WebRtcAudioSession>,
    /// Our participant JSON and media-acknowledgement callback, for
    /// answering re-offers.
    me: (serde_json::Value, String),
    /// Our Trouter callback base: (surl, endpoint id).
    callbacks: (String, String),
    hold_link: Option<String>,
    resume_link: Option<String>,
    transfer_link: Option<String>,
    /// The callee's `links.replace` (what a consult then transfer names).
    replace_link: Option<String>,
    /// Who answered (`callAcceptance.acceptedBy.displayName`): the person
    /// a retrieved parked call brings back.
    answered_by: Option<String>,
    /// Where our own re-offers go (`links.mediaRenegotiation`).
    renegotiation_link: Option<String>,
    /// Each remote person's merge leg, from roster events (their
    /// `callLinks.replacement`), keyed by lowercase MRI: a silent merge
    /// names it so the service moves them instead of ringing.
    remote_legs: std::collections::HashMap<String, serde_json::Value>,
    /// Meetings: the conversation's publishState / removeState links
    /// (Raise hand), and the id of our raised hand.
    state_links: (Option<String>, Option<String>),
    hand: Option<String>,
    /// Our published Sign language mode state (sign_language_state).
    sign_state_id: Option<String>,
    state_seq: u64,
    /// The conversation's getAllParticipants link (who's already here).
    all_participants: Option<String>,
    /// Meetings: the conversation's admit and admitAll links (the lobby).
    admit_links: (Option<String>, Option<String>),
    /// The conversation's removeParticipant link (Deny, Remove).
    remove_link: Option<String>,
    /// The conversation's updateParticipantProperties link (marking a
    /// screened guest "not a bot" when admitting them).
    properties_link: Option<String>,
    /// The conversation's updateParticipantRole link (Make an attendee /
    /// Make a presenter).
    role_link: Option<String>,
    /// The conversation's updateMeetingSettings link (Lock the meeting,
    /// attendee mic and camera).
    settings_link: Option<String>,
    /// The conversation's notificationLinks link, and the callbacks the
    /// join registered (its `roster` and `links`): where and what Teams'
    /// UpdateConversationLinks registers again when its Trouter address
    /// changes (TASK-0914).
    notification_link: Option<String>,
    registered: serde_json::Value,
    /// Where the conversation sends this call's pushes ([`Relinked`]),
    /// shared with each [`LinksUpdate`]. `callbacks` is where new requests'
    /// callbacks go: the live session's, as soon as a newer one registered.
    relinked: std::sync::Arc<std::sync::Mutex<Relinked>>,
    /// The conversation's joinMeetingGroup and leaveMeetingGroup links
    /// (Interpreter's language groups).
    group_links: (Option<String>, Option<String>),
    /// What the meeting says of Interpreter (on, for all, its language
    /// groups).
    interpretation: super::ai_interpreter::MeetingState,
    /// What the meeting last said about itself (locked, attendee
    /// restrictions).
    capability: super::meeting_options::MeetingCapability,
    /// The meeting's call recorder: its command URL (Record and
    /// transcribe) and what it does (transcript, recording, captions,
    /// Copilot).
    recorder: super::recorder::Tracker,
    /// Teams' bar shows the AI indicator in this meeting.
    ai_indicator: bool,
    /// The meeting's recording consent (ExplicitRecordingConsent) and
    /// where we stand on it.
    recording_consent: (
        super::recording_consent::Details,
        super::recording_consent::Consent,
    ),
    /// The meeting is a Meet now (`meetingDetails.meetingType` "MeetNow").
    meet_now: bool,
    /// What the join response says about the meeting (Meeting info).
    meeting_info: Option<super::meeting_info::MeetingInfo>,
    /// The meeting's real-time activity feed `getArtifacts` link (the
    /// stored transcript).
    artifacts_link: Option<String>,
    /// The conversation controller (`conversationController`): deleting it
    /// ends the meeting for everyone.
    controller: Option<String>,
    /// The meeting's join link as Teams shares it (`meetingDetails`
    /// shortJoinUrl, else joinUrl): the People pane's Share invite.
    invite_url: Option<String>,
    /// The conversation's mute link (Mute all).
    mute_link: Option<String>,
    /// The conversation's updateEndpointMetadata link (whether we want
    /// live captions).
    metadata_link: Option<String>,
    /// The conversation's addParticipant link (inviting the meeting's
    /// recorder when it isn't in the call).
    add_participant_link: Option<String>,
    /// The conversation's updateMeetingStates link (the meeting timer).
    meeting_states_link: Option<String>,
    /// A town hall's or webinar's live state and green room
    /// (live_event.rs), as last reported.
    event: super::live_event::LiveEvent,
    /// The conversation's updateMeetingLiveState link (Start meeting, End
    /// event).
    live_state_link: Option<String>,
    /// The conversation's setMeetingLayout link (Send live, "On with
    /// preview").
    layout_link: Option<String>,
    /// The production layout's next sequence number (Teams' production
    /// studio counts its own and takes a higher one from the service).
    layout_seq: u64,
    /// The conversation's addParticipantAndModality link ("Call me").
    add_modality_link: Option<String>,
    /// The conversation's addModality link (content-sharing sessions:
    /// Whiteboard, PowerPoint Live, Excel Live, Annotate).
    content_link: Option<String>,
    /// The content-sharing session we present, once started.
    my_content: Option<super::content_sharing::Session>,
    /// Sessions others present that we joined (by correlation id).
    joined_content: std::collections::HashMap<String, super::content_sharing::Session>,
    /// The meeting's dial-in details (`meetingDetails.pstnDetails`).
    dial_in: Option<super::phone_audio::DialIn>,
    /// Whether the meeting offers phone audio (Teams' PSTN state).
    phone_audio: super::phone_audio::PhoneAudio,
    /// The phone "Call me" is calling (its participant id), until the
    /// meeting says it joined or failed.
    call_me: Option<String>,
    /// The room being added (Teams' join with a room), until the meeting answers.
    room_pending: Option<String>,
    /// People invited from the People pane (Teams' Invite someone), by
    /// MRI, until the call says they joined or couldn't be added.
    invited: Vec<String>,
    /// The conversation is a group call (`state.conversationType`
    /// groupCall), not a meeting.
    group_call: bool,
    /// The meeting's message id in its chat ("0" for a scheduled
    /// meeting, the post for a channel meeting): Teams' teamsMessageId.
    group_message_id: Option<String>,
    /// The meeting timer as last received.
    timers: super::meeting_timer::Timers,
    /// The meeting's notes as the call shares them (collabResources.notes,
    /// collabLeaders.notes).
    notes: super::meeting_notes::Notes,
    /// The meeting's organizer as `oid@tid` (the join response's
    /// meetingInfo), for the meeting-notes service.
    notes_organizer: String,
    /// The thread the call belongs to.
    thread_id: String,
    /// A meeting's lobby chat (`activeModalities.groupChat.lobbyThreadId`):
    /// where the organizer and people waiting in the lobby talk.
    lobby_thread: Option<String>,
    /// The conversation's unmute link: unmuting yourself after the meeting
    /// muted you.
    unmute_link: Option<String>,
    /// The meeting has muted our endpoint (its audio stream is
    /// serverMuted), as the roster last said.
    server_muted: std::sync::atomic::AtomicBool,
    /// The conversation's sendMessage link (meeting reactions).
    message_link: Option<String>,
    /// The conversation's updateEndpointState link (our mute, as others
    /// see it), and the last sequence number posted.
    endpoint_state: Option<(String, std::sync::atomic::AtomicU64)>,
    /// Held in the meeting's lobby until someone admits us.
    in_lobby: bool,
    /// The meeting has started (`state.isMeetingActivated`): Teams' lobby
    /// text says someone will let you in shortly, else when it starts.
    meeting_started: bool,
    /// The conversation's leave link (leaving a meeting before joining it,
    /// as Teams' pre-join Cancel does).
    leave_link: Option<String>,
    /// A town hall's attendee: the meeting streams to us instead of
    /// answering our call (live_stream.rs).
    streaming: bool,
    /// The stream Teams' player would play (the composition bot's), as the
    /// roster last offered it.
    stream: Option<super::live_stream::StreamChoice>,
    /// Joined hidden while the pre-join window is open (Teams' preheat):
    /// nothing is sent or played, and nobody sees us, until
    /// [`OutgoingCall::join_preheated`].
    preheated: bool,
    /// The join response's `meetingDetails` (with its PSTN state), for the
    /// pre-join's Phone audio.
    joined_details: Option<serde_json::Value>,
    /// What the meeting asks before it lets us in, read from the whole join
    /// response (our participant's flags, the roster), which
    /// `joined_details` doesn't keep.
    join_checks: super::join_checks::JoinChecks,
    /// This call's turn for operations that change it (hold and resume,
    /// re-offers, published states): see [`super::call_request`].
    ops: OpQueue,
}

/// Someone waiting in a meeting's lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyPerson {
    pub id: String,
    pub name: String,
    /// Teams' join shield flagged this anonymous guest as a bot: Teams
    /// lists them under "Suspected threats" with an Unverified badge.
    pub suspected: bool,
}

/// What a request to the call service needs, cloned out of the call so it
/// is sent without holding it (TASK-0490).
#[derive(Clone)]
struct Net {
    http: reqwest::Client,
    token: String,
}

impl Net {
    async fn post(
        &self,
        url: &str,
        body: &serde_json::Value,
        what: &str,
    ) -> Result<serde_json::Value> {
        cc_post(&self.http, &self.token, url, body, what).await
    }

    async fn put(
        &self,
        url: &str,
        body: &serde_json::Value,
        what: &str,
    ) -> Result<serde_json::Value> {
        cc_send(
            &self.http,
            reqwest::Method::PUT,
            &self.token,
            url,
            body,
            what,
        )
        .await
    }
}

/// A published state's id in a publishState reply.
fn published_state_id(reply: &serde_json::Value) -> Option<String> {
    reply
        .pointer("/publishStateResponse/stateId")
        .or_else(|| reply.pointer("/publishStateResponse/publishedState/stateId"))
        .or_else(|| reply.pointer("/stateId"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

/// Our participant with a language (`languageId`, unless it has one), as
/// some conversation requests name it.
fn with_language(me: &serde_json::Value, language: &str) -> serde_json::Value {
    let mut from = me.clone();
    if let Some(o) = from.as_object_mut() {
        o.entry("languageId").or_insert_with(|| language.into());
    }
    from
}

impl OutgoingCall {
    /// The Skype token this call's requests go with: the stored one while
    /// it is valid (a call can outlast the one it started with; a personal
    /// account's lasts 8 hours), else the one it started with.
    fn skype_token(&self) -> String {
        super::incoming::current_skype_token(&self.skype_token)
    }

    /// The call's operation queue (TASK-0490).
    pub fn queue(&self) -> &OpQueue {
        &self.ops
    }

    /// The call's media session (what a re-answer's operation changes).
    fn media_mut(&mut self) -> &mut Option<WebRtcAudioSession> {
        &mut self.media
    }

    /// Its media session's call health counts, while it has one (not
    /// while an operation has it out).
    pub fn media_health(&self) -> Option<std::sync::Arc<super::call_health::Media>> {
        self.media.as_ref().map(WebRtcAudioSession::health)
    }

    fn net(&self) -> Net {
        Net {
            http: self.http.clone(),
            token: self.skype_token(),
        }
    }

    /// Our Trouter callbacks, for a request sent later.
    fn callback_fn(&self) -> impl Fn(&str) -> String + Send + Sync + 'static + use<> {
        let (surl, epid) = self.callbacks.clone();
        move |p: &str| signaling::trouter_callback(&surl, &epid, p)
    }

    pub fn has_audio(&self) -> bool {
        self.media.is_some()
    }

    pub fn set_muted(&self, muted: bool) {
        if let Some(m) = &self.media {
            m.set_muted(muted);
        }
    }

    /// A meeting's lobby chat thread, if it has one.
    pub fn lobby_thread(&self) -> Option<&str> {
        self.lobby_thread.as_deref()
    }

    /// Our endpoint id (the roster lists our endpoint under it).
    pub fn endpoint_id(&self) -> Option<&str> {
        self.me.0.get("endpointId").and_then(|e| e.as_str())
    }

    /// The roster says whether the meeting has muted our endpoint.
    pub fn set_server_muted(&self, muted: bool) {
        self.server_muted
            .store(muted, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn is_server_muted(&self) -> bool {
        self.server_muted.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Tell the conversation we muted or unmuted, as Teams does: muting,
    /// and unmuting ourselves, go in our endpoint state
    /// (updateEndpointState); unmuting after the meeting muted us asks the
    /// meeting (its unmute link, `mediaTypes: ["audio"]`).
    pub fn publish_mute_request(&self, muted: bool) -> Request<()> {
        let net = self.net();
        if !muted
            && self.is_server_muted()
            && let Some(link) = self.unmute_link.clone()
        {
            let body = serde_json::json!({ "from": self.me.0, "mediaTypes": ["audio"] });
            return Box::pin(async move {
                net.post(&link, &body, "Unmute").await?;
                Ok(())
            });
        }
        let Some((link, seq)) = &self.endpoint_state else {
            return Box::pin(std::future::ready(Ok(())));
        };
        let n = seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let (link, body) = (link.clone(), endpoint_state_body(&self.me.0, muted, n));
        Box::pin(async move {
            net.post(&link, &body, "Endpoint state").await?;
            Ok(())
        })
    }

    pub fn is_muted(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_muted())
    }

    /// The call's own mute flag (its media's), if it has media.
    pub fn mute_flag(&self) -> Option<std::sync::Arc<std::sync::atomic::AtomicBool>> {
        self.media.as_ref().map(|m| m.mute_flag())
    }

    /// A call that takes over another (a transfer's new call): the
    /// microphone as the old call had it, set at once, and, when muted,
    /// the conversation told (Teams keeps your mute across a transfer, and
    /// the others see it). The returned request is the telling.
    pub fn take_over_mute(&self, muted: bool) -> Request<()> {
        self.set_muted(muted);
        if muted {
            self.publish_mute_request(true)
        } else {
            Box::pin(std::future::ready(Ok(())))
        }
    }

    /// Joined hidden by the pre-join window (Teams' preheat), not yet for
    /// real.
    pub fn is_preheated(&self) -> bool {
        self.preheated
    }

    /// The join response's meeting details (`{"meetingDetails": …}`), for
    /// the pre-join's PSTN state.
    pub fn joined_details(&self) -> Option<&serde_json::Value> {
        self.joined_details.as_ref()
    }

    /// What the meeting asks of us before it lets us in (its CAPTCHA, the
    /// pre-meeting consent), from the join's answer.
    pub fn join_checks(&self) -> super::join_checks::JoinChecks {
        self.join_checks.clone()
    }

    /// Join now on a preheated call, as Teams' joinPreheatedCall: our
    /// endpoint state with `preheatProperties: 0` (and `isMuted` when
    /// joining with the mic off) makes us visible (held in the lobby, the
    /// lobby sees us), then our endpoint metadata; then the computer's
    /// audio is unmuted, unless we join without it (`with_audio` false:
    /// Don't use audio, Phone audio). Nothing is renegotiated: the media is
    /// up already.
    pub async fn join_preheated(&mut self, muted: bool, with_audio: bool) -> Result<()> {
        self.join_preheated_with(muted, with_audio, None).await
    }

    /// [`Self::join_preheated`] with the pre-join's answers to the
    /// meeting's checks (its CAPTCHA, the pre-meeting consent).
    pub async fn join_preheated_with(
        &mut self,
        muted: bool,
        with_audio: bool,
        answers: Option<&super::join_checks::JoinAnswers>,
    ) -> Result<()> {
        if !self.preheated {
            return Ok(());
        }
        // Muted first (still held: nothing goes out).
        self.set_muted(muted);
        self.join_preheated_told(muted, with_audio, answers).await
    }

    /// [`Self::join_preheated_with`] with the mute as the call has it now
    /// (set by the caller before: a click while the join is on its way
    /// counts, TASK-1131), never set here.
    pub async fn join_preheated_as_set(
        &mut self,
        with_audio: bool,
        answers: Option<&super::join_checks::JoinAnswers>,
    ) -> Result<()> {
        let muted = self.is_muted();
        self.join_preheated_told(muted, with_audio, answers).await
    }

    /// The preheated join, telling the meeting `muted`.
    async fn join_preheated_told(
        &mut self,
        muted: bool,
        with_audio: bool,
        answers: Option<&super::join_checks::JoinAnswers>,
    ) -> Result<()> {
        if !self.preheated {
            return Ok(());
        }
        let (link, seq) = self
            .endpoint_state
            .as_ref()
            .context("The preheated call has no endpoint state link")?;
        let n = seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let mut body = preheat_join_body(&self.me.0, muted, n);
        if let Some(a) = answers {
            super::join_checks::apply_endpoint_state_answers(&mut body, a, 1);
        }
        cc_post(
            &self.http,
            &self.skype_token(),
            link,
            &body,
            "Join (preheated)",
        )
        .await?;
        self.preheated = false;
        // Sent after the join, as Teams does, but the join doesn't wait
        // for its answer (TASK-0498): nothing in the call depends on it.
        if let Some(link) = self.metadata_link.clone() {
            let body = serde_json::json!({
                "participants": { "from": self.me.0 },
                "endpointMetadata": { "holographicCapabilities": 3 },
            });
            let (http, token) = (self.http.clone(), self.skype_token());
            tokio::spawn(async move {
                if let Err(e) = cc_send(
                    &http,
                    reqwest::Method::PUT,
                    &token,
                    &link,
                    &body,
                    "Endpoint metadata",
                )
                .await
                {
                    tracing::warn!("endpoint metadata after the preheated join: {e:#}");
                }
            });
        }
        // Muted (before the join), then without audio (or not), and only
        // then out of the preheat's hold: not a frame of the mic in between.
        if let Some(m) = &self.media {
            m.set_no_audio(!with_audio);
            m.set_held(false);
        }
        tracing::info!(muted, with_audio, "joined the preheated call");
        Ok(())
    }

    /// Leave the meeting's conversation (and with it the call), as Teams'
    /// pre-join Cancel does for its preheated call: `POST links.leave`.
    pub async fn leave(mut self) -> Result<()> {
        self.media = None;
        let link = self.leave_link.clone().context("No leave link")?;
        cc_post(
            &self.http,
            &self.skype_token(),
            &link,
            &leave_body(&self.me.0),
            "Leave",
        )
        .await?;
        tracing::info!("left the meeting's conversation");
        Ok(())
    }

    /// Hold or resume the call with the call controller, then our media.
    pub async fn hold(&mut self, held: bool) -> Result<()> {
        self.hold_op(held).run(self).await
    }

    /// [`Self::hold`] as an operation (TASK-0490): the request is sent
    /// without the call; the resume link and our media's hold are applied
    /// once it answers.
    pub fn hold_op(&mut self, held: bool) -> Op<Self, ()> {
        let cb = self.callback_fn();
        let net = self.net();
        if held {
            let Some(link) = self.hold_link.clone() else {
                return Op::fail(anyhow::anyhow!("This call can't be put on hold"));
            };
            return Op::new(
                async move {
                    super::incoming::request_hold(
                        &net.http,
                        &net.token,
                        &link,
                        &cb("call/holdCompletion/"),
                    )
                    .await
                },
                |call: &mut Self, resume| {
                    call.resume_link = Some(resume?);
                    call.set_held(true);
                    Ok(())
                },
            );
        }
        if self.resume_link.is_none() && self.is_held() {
            // Held only here (a meeting held for a call waiting: the
            // service's hold is for 1:1 calls): resuming is ours alone.
            tracing::info!("resuming a call held locally");
            return Op::local(|call: &mut Self| {
                call.set_held(false);
                Ok(())
            });
        }
        let Some(link) = self.resume_link.clone() else {
            return Op::fail(anyhow::anyhow!("The call isn't on hold"));
        };
        // Held from outside meanwhile (a waiting call taken): the service
        // resumed, but our media stays held until the call is resumed again.
        let epoch = self.ops.hold_epoch();
        Op::new(
            async move {
                let completion = cb("call/resumeCompletion/");
                super::incoming::request_resume(&net.http, &net.token, &link, &completion).await
            },
            move |call: &mut Self, resumed| {
                super::incoming::settle_resume(&mut call.resume_link, resumed)?;
                if call.ops.hold_epoch() == epoch {
                    call.set_held(false);
                } else {
                    tracing::info!(
                        "resume answered after the call was held for another: it stays held"
                    );
                }
                Ok(())
            },
        )
    }

    /// Raise or lower your hand in a meeting (Teams' "raiseHands" state).
    pub async fn raise_hand(&mut self, up: bool) -> Result<()> {
        self.raise_hand_op(up, 0).run(self).await
    }

    /// [`Self::raise_hand`] as an operation: our hand's state id is kept
    /// once the publish answers. A raised hand carries your skin tone
    /// (Teams' toggleRaiseHands(callId, skinTone), 0..=5).
    pub fn raise_hand_op(&mut self, up: bool, skin_tone: u8) -> Op<Self, ()> {
        self.state_seq += 1;
        let from = self.me.0.clone();
        let net = self.net();
        if up {
            let Some(link) = self.state_links.0.clone() else {
                return Op::fail(anyhow::anyhow!("This meeting doesn't take raised hands"));
            };
            let body = serde_json::json!({
                "from": from,
                "publishedState": {
                    "content": { "skinTone": skin_tone.min(5) },
                    // Teams' publish levels are "user" and "endpoint"; a
                    // state about yourself has no scope.
                    "level": "user",
                    "stateType": "raiseHands",
                    "sequenceNumber": self.state_seq,
                },
            });
            return Op::new(
                async move { net.post(&link, &body, "Raise hand").await },
                |call: &mut Self, reply| {
                    // The roster may have named it while the reply was on
                    // its way (note_hand): a reply without it keeps that.
                    if let Some(id) = published_state_id(&reply?) {
                        call.hand = Some(id);
                    }
                    tracing::info!(has_id = call.hand.is_some(), "hand raised");
                    Ok(())
                },
            );
        }
        let Some(link) = self.state_links.1.clone() else {
            return Op::fail(anyhow::anyhow!("This meeting doesn't take raised hands"));
        };
        let Some(id) = self.hand.take() else {
            return Op::fail(anyhow::anyhow!("Your raised hand isn't known yet"));
        };
        let body = serde_json::json!({ "from": from, "sequenceNumber": self.state_seq, "scope": "specified", "stateIds": [id] });
        Op::request(async move {
            net.post(&link, &body, "Lower hand").await?;
            Ok(())
        })
    }

    /// Everyone already in the conversation (roster updates only carry
    /// changes, so people who joined before us need this, as Teams does).
    /// Who was in the conversation when we joined, with their streams
    /// (the join response's roster).
    pub fn joined_roster(&self) -> Vec<super::roster::Participant> {
        self.joined_roster.clone()
    }

    /// The compliance recorders' states from the join response, for those
    /// already in the call (later changes come in roster updates).
    pub fn joined_compliance(&self) -> Vec<super::compliance::ComplianceRecording> {
        self.joined_compliance.clone()
    }

    /// A recorder's newer state from an event that came before the call
    /// was ours (a preheated pre-join call's): kept with the join
    /// response's, so the joined call shows the state now, not the one it
    /// was placed with (TASK-0642, Codex).
    pub fn note_compliance(&mut self, json: &serde_json::Value) {
        let update = super::compliance::compliance_recordings(json);
        if !update.is_empty() {
            self.joined_compliance = super::compliance::merged(&self.joined_compliance, &update);
            for u in update.iter().filter(|u| u.state == "Left") {
                if !self.departed_bots.contains(&u.bot) {
                    self.departed_bots.push(u.bot.clone());
                }
            }
        }
        // A recorder back after leaving (named in reduced form again): its
        // departure's state goes, so the participant list's answer for it
        // counts once the call is ours, as the call shown's and a held
        // call's do (Codex).
        let back: Vec<String> = super::compliance::reduced_bots(json)
            .into_iter()
            .filter(|b| self.departed_bots.contains(b))
            .collect();
        if !back.is_empty() {
            self.joined_compliance = super::compliance::rejoined(&self.joined_compliance, &back);
            self.departed_bots.retain(|b| !back.contains(b));
        }
        // A recorder named only in reduced form: kept, to be asked about
        // once the call is ours (Codex).
        self.note_reduced_bots(json);
    }

    /// The recorders an event of this call's names only in reduced form,
    /// kept to be asked about when the call is the one shown: before it's
    /// ours (note_compliance) and while it's held (a main meeting held
    /// during a breakout room; Codex).
    pub fn note_reduced_bots(&mut self, json: &serde_json::Value) {
        for b in super::compliance::reduced_bots(json) {
            if !self.reduced_bots.contains(&b) {
                self.reduced_bots.push(b);
            }
        }
    }

    /// The recorders named only in reduced form before the call was ours
    /// (note_compliance): the participant list is asked about them when it
    /// is.
    pub fn reduced_bots(&self) -> Vec<String> {
        self.reduced_bots.clone()
    }

    pub async fn participants(&self) -> Result<Vec<super::roster::Participant>> {
        self.participants_request()?.await
    }

    /// [`participants`](Self::participants) prepared: the request is built
    /// from the call now and sent when the returned future runs, without
    /// the call (so the call can be stored, and shown connected, first:
    /// TASK-0497, TASK-0498).
    pub fn participants_request(
        &self,
    ) -> Result<
        impl std::future::Future<Output = Result<Vec<super::roster::Participant>>>
        + Send
        + 'static
        + use<>,
    > {
        let link = self
            .all_participants
            .clone()
            .context("No participant list for this call")?;
        let body = serde_json::json!({ "from": self.me.0, "scope": "call", "scenario": 0 });
        let (http, token) = (self.http.clone(), self.skype_token());
        Ok(async move {
            let reply = cc_post(&http, &token, &link, &body, "Participants").await?;
            Ok(Self::participants_from(&reply))
        })
    }

    /// The participant list (getAllParticipants) as the service answers it,
    /// for what roster form leaves out (a compliance recorder's endpoints,
    /// TASK-0642); prepared as participants_request is.
    pub fn participants_reply_request(
        &self,
    ) -> Result<impl std::future::Future<Output = Result<serde_json::Value>> + Send + 'static + use<>>
    {
        let link = self
            .all_participants
            .clone()
            .context("No participant list for this call")?;
        let body = serde_json::json!({ "from": self.me.0, "scope": "call", "scenario": 0 });
        let (http, token) = (self.http.clone(), self.skype_token());
        Ok(async move { cc_post(&http, &token, &link, &body, "Participants").await })
    }

    /// A getAllParticipants reply in roster form.
    fn participants_from(reply: &serde_json::Value) -> Vec<super::roster::Participant> {
        let list = reply
            .pointer("/response/participants")
            .or_else(|| reply.get("participants"))
            .cloned()
            .unwrap_or_default();
        // An array of {id, displayName, participantScreening}: put it in
        // roster-update form (keyed by MRI, with details and state).
        let by_mri: serde_json::Map<String, serde_json::Value> = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let id = p.get("id")?.as_str()?.to_string();
                let name = p
                    .get("displayName")
                    .and_then(|n| n.as_str())
                    .unwrap_or_default();
                let mut details = serde_json::json!({ "displayName": name });
                if let Some(screening) = p.get("participantScreening") {
                    details["propertyBag"] =
                        serde_json::json!({ "participantScreening": { "value": screening } });
                }
                Some((
                    id,
                    serde_json::json!({ "state": "active", "details": details }),
                ))
            })
            .collect();
        let event = serde_json::json!({ "callAgentPath": "conversation/rosterUpdate/", "body": { "participants": by_mri } });
        super::roster::roster_delta(&event.to_string()).unwrap_or_default()
    }

    /// Who is waiting in the meeting's lobby: (MRI, name), as Teams asks
    /// for them (getAllParticipants with scope "lobby").
    pub fn lobby_request(&self) -> Request<Vec<LobbyPerson>> {
        let link = self
            .all_participants
            .clone()
            .context("No participant list for this call");
        let body = serde_json::json!({ "from": self.me.0, "scope": "lobby", "scenario": 0 });
        let net = self.net();
        Box::pin(async move {
            let reply = net.post(&link?, &body, "Lobby").await?;
            tracing::debug!("lobby reply {reply}");
            Ok(lobby_people(&reply))
        })
    }

    /// Admit someone from the lobby (Teams' admit link). `not_bot`: the
    /// organizer ticked "This isn't a bot" for a suspected guest, so their
    /// screening is cleared afterwards, as Teams does.
    pub fn admit_request(&self, id: &str, name: &str, not_bot: bool) -> Request<()> {
        let link = self
            .admit_links
            .0
            .clone()
            .context("This meeting has no lobby to admit from");
        let cb = self.callback_fn();
        let body = serde_json::json!({
            "participants": { "from": self.me.0, "to": [{ "id": id, "displayName": name }] },
            "links": {
                "admitFailure": cb("conversation/admitParticipantFailure/"),
                "admitSuccess": cb("conversation/admitParticipantSuccess/"),
            },
            "debugContent": { "causeId": uuid::Uuid::new_v4().to_string() },
        });
        let not_bot = not_bot.then(|| self.mark_not_bot(id));
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Admit").await?;
            if let Some(not_bot) = not_bot {
                not_bot.await?;
            }
            Ok(())
        })
    }

    /// What we share, for everyone (Teams' updateScreensharerPropertyBag
    /// when screen sharing starts): our `screenSharerAttributes` — the
    /// source ("Monitor" or "Window") and the annotation window's size (the
    /// shared screen's), which viewers need to show Annotate over it.
    pub fn screen_sharer_attributes_request(
        &mut self,
        source: u8,
        size: Option<(u32, u32, u32)>,
    ) -> Request<()> {
        let Some(link) = self.properties_link.clone() else {
            return super::call_request::failed(anyhow::anyhow!(
                "This meeting can't update participants"
            ));
        };
        self.state_seq += 1;
        let op = uuid::Uuid::new_v4().to_string();
        let from = serde_json::json!({
            "id": self.me.0["id"],
            "endpointId": self.me.0["endpointId"],
            "participantId": self.me.0["participantId"],
        });
        let body = screen_sharer_body(
            from,
            source,
            size,
            self.state_seq,
            &op,
            &signaling::trouter_callback(
                &self.callbacks.0,
                &self.callbacks.1,
                "conversation/updateParticipantPropertiesStatus/",
            ),
        );
        let net = self.net();
        Box::pin(async move {
            net.post(&link, &body, "Screen sharer attributes").await?;
            tracing::info!(?size, "screen sharer attributes sent");
            Ok(())
        })
    }

    /// Our name for this meeting (Teams' Edit display name: its rename,
    /// an updateParticipantsProperties for ourselves with the
    /// `displayNameOverride` property; `seq` its current sequence number,
    /// 1 before the first). Teams sends `{from, to, links, operationId}`;
    /// `op` is that operation id, which the result names
    /// ([`property_results`]).
    pub fn rename_request(&self, name: &str, seq: u64, op: &str) -> Request<()> {
        let Some(link) = self.properties_link.clone() else {
            return super::call_request::failed(anyhow::anyhow!(
                "This meeting can't update participants"
            ));
        };
        let body = rename_body(
            &self.me.0,
            name,
            seq,
            op,
            &signaling::trouter_callback(
                &self.callbacks.0,
                &self.callbacks.1,
                "conversation/updateParticipantPropertiesStatus/",
            ),
        );
        let net = self.net();
        Box::pin(async move {
            net.post(&link, &body, "Rename").await?;
            Ok(())
        })
    }

    /// Clear a guest's bot screening (Teams' markParticipantAsNotBot: an
    /// updateParticipantsProperties for that participant).
    fn mark_not_bot(&self, id: &str) -> Request<()> {
        let link = self
            .properties_link
            .clone()
            .context("This meeting can't update participants");
        let op = uuid::Uuid::new_v4().to_string();
        let from = serde_json::json!({
            "id": self.me.0["id"],
            "endpointId": self.me.0["endpointId"],
            "participantId": self.me.0["participantId"],
        });
        let body = not_bot_body(
            from,
            id,
            &op,
            &crate::clock::now_iso_ms(),
            &signaling::trouter_callback(
                &self.callbacks.0,
                &self.callbacks.1,
                "conversation/updateParticipantPropertiesStatus/",
            ),
        );
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Not a bot").await?;
            Ok(())
        })
    }

    /// Deny someone in the lobby, or remove them from the meeting (Teams'
    /// removeParticipant with `to`).
    pub fn remove_request(&self, id: &str, name: &str) -> Request<()> {
        let link = self
            .remove_link
            .clone()
            .context("This call can't remove people");
        let cb = self.callback_fn();
        let body = serde_json::json!({
            "participants": { "from": self.me.0, "to": [{ "id": id, "displayName": name }] },
            "links": {
                "removeParticipantSuccess": cb("conversation/removeParticipantSuccess/"),
                "removeParticipantFailure": cb("conversation/removeParticipantFailure/"),
            },
        });
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Remove").await?;
            Ok(())
        })
    }

    /// Mute one participant (Teams' Mute participant: MuteSpecifiedSync on
    /// the conversation's mute link, scope "specified"). Returns who the
    /// reply says the meeting muted (the full result comes later, to the
    /// muteUnmuteAsync callback).
    pub fn mute_participant_request(&self, id: &str) -> Request<Vec<String>> {
        self.mute(&[id], "Mute participant")
    }

    /// Teams' mute of others (calling-pluginless muteAsync with ECS
    /// SkypeCalling enableAsyncMute on): POST the body to the conversation's
    /// mute link with a muteUnmuteAsync callback and an operation id. The
    /// service answers 202 at once and sends the result to the callback.
    fn mute(&self, ids: &[&str], what: &'static str) -> Request<Vec<String>> {
        let link = self
            .mute_link
            .clone()
            .context("This meeting can't mute others");
        let operation = uuid::Uuid::new_v4().to_string();
        let callback = mute_callback(&self.callbacks.0, &self.callbacks.1, &operation);
        let scope = if ids.is_empty() { "all" } else { "specified" };
        let body = mute_body(&self.me.0, scope, ids, &callback, &operation);
        let (net, call_id) = (self.net(), self.call_id.clone());
        Box::pin(async move {
            let reply = cc_send_in_call(
                &net.http,
                reqwest::Method::POST,
                &net.token,
                &link?,
                &body,
                what,
                Some(&call_id),
            )
            .await?;
            Ok(muted_by_reply(&reply))
        })
    }

    /// Change someone's meeting role (Teams' Make an attendee / Make a
    /// presenter: updateParticipantRole, scope "specified").
    pub fn set_role_request(&self, id: &str, role: &str) -> Request<()> {
        let link = self
            .role_link
            .clone()
            .context("This meeting can't change roles");
        let body = serde_json::json!({
            "from": {
                "id": self.me.0["id"],
                "endpointId": self.me.0["endpointId"],
                "participantId": self.me.0["participantId"],
                "languageId": self.me.0["languageId"],
            },
            "scope": "specified",
            "to": [{ "id": id, "meetingRole": role }],
        });
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Meeting role").await?;
            Ok(())
        })
    }

    /// A published state's request (its sequence number taken now), as an
    /// operation in the call's queue: states keep their order.
    fn state_request(
        &self,
        link: Option<String>,
        missing: &str,
        body: serde_json::Value,
        what: &'static str,
    ) -> Op<Self, ()> {
        let Some(link) = link else {
            return Op::fail(anyhow::anyhow!("{missing}"));
        };
        let net = self.net();
        Op::request(async move {
            net.post(&link, &body, what).await?;
            Ok(())
        })
    }

    /// Presenter modes (Standout, Side-by-side, Reporter): Teams' publishState
    /// "weatherPerson" at user level for everyone, its content the layout
    /// (`{mode, x, y, width, height, zOrder: 2, background?}`), so each
    /// receiver composites our camera over the shared screen. `None` takes
    /// it back (removeState, scope "all", that state type), as Teams does
    /// on Content only or when sharing stops.
    pub async fn weather_person(&mut self, layout: Option<serde_json::Value>) -> Result<()> {
        self.weather_person_op(layout).run(self).await
    }

    /// Tell the meeting your network strength (Teams' reportToRemote,
    /// TASK-0646): an endpoint-level `clientMediaUfd` state whose content is
    /// the quality event (an object, as others' clients read it); they draw
    /// your bars from it while it's poor or bad.
    pub fn network_state_op(&mut self, level: u8) -> Op<Self, ()> {
        self.state_seq += 1;
        let content = super::network_quality::report_content(self.participant_id(), level);
        let body = serde_json::json!({
            "from": self.me.0.clone(),
            "publishedState": {
                "content": content,
                "level": "endpoint",
                "stateType": super::roster::NETWORK_STATE,
                "sequenceNumber": self.state_seq,
            },
        });
        self.state_request(
            self.state_links.0.clone(),
            "This call doesn't take published states",
            body,
            "Network strength",
        )
    }

    /// [`Self::weather_person`] as an operation.
    pub fn weather_person_op(&mut self, layout: Option<serde_json::Value>) -> Op<Self, ()> {
        self.state_seq += 1;
        let from = self.me.0.clone();
        let missing = "This meeting doesn't take presenter modes";
        match layout {
            Some(content) => {
                let body = serde_json::json!({
                    "from": from,
                    "publishedState": {
                        "content": content,
                        "level": "user",
                        "stateType": "weatherPerson",
                        "sequenceNumber": self.state_seq,
                    },
                });
                self.state_request(self.state_links.0.clone(), missing, body, "Presenter mode")
            }
            None => {
                let body = serde_json::json!({
                    "from": from,
                    "sequenceNumber": self.state_seq,
                    "scope": "all",
                    "stateType": "weatherPerson",
                });
                self.state_request(self.state_links.1.clone(), missing, body, "Content only")
            }
        }
    }

    /// Sign language mode in this meeting (527114 SignerMixin): publish your
    /// role, "dhhSigner" (content `{interpreterIds, showSignerIdentification
    /// ToOthers}`) or "signLanguageInterpreter" (`{}`), at user level with no
    /// scope; the earlier state is removed first (scope "specified", its
    /// id), and `None` only removes it.
    pub async fn sign_language_state(
        &mut self,
        state: Option<(&str, serde_json::Value)>,
    ) -> Result<()> {
        self.sign_language_state_op(state).run(self).await
    }

    /// [`Self::sign_language_state`] as an operation: the new state's id is
    /// kept once the publish answers.
    pub fn sign_language_state_op(
        &mut self,
        state: Option<(&str, serde_json::Value)>,
    ) -> Op<Self, ()> {
        let from = self.me.0.clone();
        let missing = "This meeting doesn't take sign language states";
        let mut off = None;
        if let Some(id) = self.sign_state_id.take() {
            self.state_seq += 1;
            let Some(link) = self.state_links.1.clone() else {
                return Op::fail(anyhow::anyhow!("{missing}"));
            };
            let body = serde_json::json!({ "from": from, "sequenceNumber": self.state_seq, "scope": "specified", "stateIds": [id] });
            off = Some((link, body));
        }
        let mut on = None;
        if let Some((kind, content)) = state {
            self.state_seq += 1;
            let Some(link) = self.state_links.0.clone() else {
                // The removal still goes out (as before, it came first).
                let net = self.net();
                return Op::new(
                    async move {
                        if let Some((link, body)) = off {
                            net.post(&link, &body, "Sign language state off").await?;
                        }
                        Ok(())
                    },
                    move |_: &mut Self, r: Result<()>| {
                        r?;
                        Err(anyhow::anyhow!("{missing}"))
                    },
                );
            };
            let body = serde_json::json!({
                "from": from,
                "publishedState": { "content": content, "level": "user", "stateType": kind, "sequenceNumber": self.state_seq },
            });
            on = Some((link, body, kind.to_string()));
        }
        let net = self.net();
        Op::new(
            async move {
                if let Some((link, body)) = off {
                    net.post(&link, &body, "Sign language state off").await?;
                }
                match on {
                    Some((link, body, kind)) => {
                        let reply = net.post(&link, &body, "Sign language state").await?;
                        Ok(Some((kind, published_state_id(&reply))))
                    }
                    None => Ok(None),
                }
            },
            |call: &mut Self, published| {
                if let Some((kind, id)) = published? {
                    call.sign_state_id = id;
                    tracing::info!(
                        kind,
                        has_id = call.sign_state_id.is_some(),
                        "sign language state published"
                    );
                }
                Ok(())
            },
        )
    }

    /// Remove someone's published state by its id (Teams' removeState,
    /// scope "specified"): stop their spotlight, or lower their raised hand
    /// (Teams' lowerOtherParticipantsHand from their tile or roster row).
    pub async fn remove_state(&mut self, state_id: &str, what: &'static str) -> Result<()> {
        self.remove_state_op(state_id, what).run(self).await
    }

    /// [`Self::remove_state`] as an operation.
    pub fn remove_state_op(&mut self, state_id: &str, what: &'static str) -> Op<Self, ()> {
        self.state_seq += 1;
        let missing = format!("{what}: this meeting has no removeState link");
        let body = serde_json::json!({ "from": self.me.0.clone(), "sequenceNumber": self.state_seq, "scope": "specified", "stateIds": [state_id] });
        self.state_request(self.state_links.1.clone(), &missing, body, what)
    }

    /// Spotlight someone for everyone (Teams' publishState: "spotlight" at
    /// user level, scope "specified" with them), or stop (removeState of
    /// that state).
    pub async fn spotlight(&mut self, id: &str, state_id: Option<&str>) -> Result<()> {
        self.spotlight_op(id, state_id).run(self).await
    }

    /// [`Self::spotlight`] as an operation.
    pub fn spotlight_op(&mut self, id: &str, state_id: Option<&str>) -> Op<Self, ()> {
        if let Some(state) = state_id {
            return self.remove_state_op(state, "Stop spotlight");
        }
        self.state_seq += 1;
        let from = self.me.0.clone();
        // Teams (enableContentShareQueueInManagedMode, on): what of theirs
        // is on screen, the person (and not their screen share). An object,
        // as Teams' calling stack posts a state's content.
        let content = serde_json::json!({ "isParticipantSpotlighted": true, "isScreenShareSpotlighted": false });
        let body = serde_json::json!({
            "from": from,
            "publishedState": {
                "content": content,
                "level": "user",
                "stateType": "spotlight",
                "sequenceNumber": self.state_seq,
            },
            "scope": "specified",
            "to": [{ "id": id }],
        });
        self.state_request(
            self.state_links.0.clone(),
            "This meeting can't spotlight",
            body,
            "Spotlight",
        )
    }

    /// Restrict or allow one attendee's mic (`video` false) or camera:
    /// Teams' restrictAttendeeAudio / unrestrictAttendeeAudio and the video
    /// pair (its attendee restriction service), which publish a user-level
    /// state on them (content `{}`) or remove theirs
    /// ([`roster::restriction_change`]). `states` are their restriction
    /// states (type to state id), `meeting_restricted` whether the meeting
    /// restricts every attendee's mic (or camera).
    pub fn attendee_restriction_op(
        &mut self,
        id: &str,
        video: bool,
        restrict: bool,
        meeting_restricted: bool,
        states: &std::collections::BTreeMap<String, String>,
    ) -> Op<Self, ()> {
        let what = match (video, restrict) {
            (false, true) => "Disable mic",
            (false, false) => "Allow mic",
            (true, true) => "Disable camera",
            (true, false) => "Allow camera",
        };
        let (publish, state_type) =
            super::roster::restriction_change(video, restrict, meeting_restricted);
        if !publish {
            return match states.get(state_type) {
                Some(state) => self.remove_state_op(state, what),
                None => Op::fail(anyhow::anyhow!("{what}: they have no {state_type} state")),
            };
        }
        self.state_seq += 1;
        let body = serde_json::json!({
            "from": self.me.0.clone(),
            "publishedState": {
                "content": {},
                "level": "user",
                "stateType": state_type,
                "sequenceNumber": self.state_seq,
            },
            "scope": "specified",
            "to": [{ "id": id }],
        });
        self.state_request(
            self.state_links.0.clone(),
            "This meeting can't restrict attendees",
            body,
            what,
        )
    }

    /// Held in the meeting's lobby.
    pub fn in_lobby(&self) -> bool {
        self.in_lobby
    }

    /// The meeting has started (someone is in it).
    pub fn meeting_started(&self) -> bool {
        self.meeting_started
    }

    /// Our leg was moved to another call (admitted from the lobby, the
    /// lobby's call hands us to the meeting's): from now on the leg's links
    /// are the new ones, so hanging up, hold, transfers, sharing and our
    /// media descriptions go to the leg we're really on. Returns whether
    /// our media must now be described to the new leg
    /// ([`Self::describe_media`]): a description the old leg refused, or a
    /// camera or screen already sending (the meeting's processor knows our
    /// lines by its new mids).
    pub fn retarget(&mut self, links: LegLinks) -> bool {
        tracing::info!("call leg retargeted");
        self.call_leg = Some(links.call_leg);
        if links.hold.is_some() {
            self.hold_link = links.hold;
        }
        if links.transfer.is_some() {
            self.transfer_link = links.transfer;
        }
        if links.replacement.is_some() {
            self.replace_link = links.replacement;
        }
        if let Some(l) = links
            .renegotiation
            .filter(|l| super::incoming::is_service_link(l))
        {
            self.renegotiation_link = Some(l);
        }
        match (links.media_descriptions, self.media_descriptions.as_mut()) {
            (Some(l), Some((old, _))) => *old = l,
            // A 1:1 call moved to Teams' mixer (a hold, TASK-0504): the
            // mixer is a media processor, and it forwards our camera and
            // screen once they're described to it, as in a meeting (a
            // re-offer of the share is answered, but nothing reaches the
            // other side).
            (Some(l), None) => {
                tracing::info!(
                    "call moved to a media processor: our media is described from now on"
                );
                self.media_descriptions = Some((l, std::sync::atomic::AtomicU64::new(0)));
            }
            _ => {}
        }
        let sending = self.camera_on() || self.is_sharing();
        self.leg_move.finish(sending) && self.media_descriptions.is_some()
    }

    /// A 1:1 call moved to Teams' mixer by a hold: the mixer's
    /// updateMediaDescriptions link ([`processor_media_descriptions`]);
    /// from then on our camera and screen are described to it, as in a
    /// meeting (TASK-0504). Whether that just began (a meeting's own link
    /// stays; a moved leg's comes through [`Self::retarget`]).
    pub fn adopt_media_descriptions(&mut self, link: String) -> bool {
        if self.media_descriptions.is_some() {
            return false;
        }
        tracing::info!("call moved to a media processor: our media is described from now on");
        self.media_descriptions = Some((link, std::sync::atomic::AtomicU64::new(0)));
        true
    }

    /// Admitted from the lobby: take the conversation's links from the
    /// update that admitted us (the lobby's join response has only a few).
    pub fn admit_from_lobby(&mut self, update: &serde_json::Value) {
        // The service now moves our leg to the meeting's call (the
        // retarget, [`Self::retarget`]).
        self.leg_move.start();
        let body = update.to_string();
        let link = |name: &str| conversation_link(&body, name);
        self.state_links = (
            link("publishState").or(self.state_links.0.take()),
            link("removeState"),
        );
        self.all_participants = link("getAllParticipants");
        self.admit_links = (link("admit"), link("admitAll"));
        self.remove_link = link("removeParticipant");
        self.properties_link = link("updateParticipantProperties");
        self.role_link = link("updateParticipantRole");
        self.settings_link = link("updateMeetingSettings");
        // (Where UpdateConversationLinks registers the callbacks: the
        // meeting's now, not the lobby's.)
        self.notification_link = link("notificationLinks").or(self.notification_link.take());
        self.group_links = (
            link("joinMeetingGroup").or(self.group_links.0.take()),
            link("leaveMeetingGroup").or(self.group_links.1.take()),
        );
        self.mute_link = link("mute");
        self.metadata_link = link("updateEndpointMetadata").or(self.metadata_link.take());
        self.add_participant_link = link("addParticipant").or(self.add_participant_link.take());
        self.meeting_states_link = link("updateMeetingStates").or(self.meeting_states_link.take());
        self.live_state_link = link("updateMeetingLiveState").or(self.live_state_link.take());
        self.layout_link = link("setMeetingLayout").or(self.layout_link.take());
        if let Some(e) = super::live_event::live_event(update) {
            self.event = e;
        }
        self.add_modality_link =
            link("addParticipantAndModality").or(self.add_modality_link.take());
        self.content_link = link("addModality").or(self.content_link.take());
        self.apply_phone_audio(update);
        self.unmute_link = link("unmute");
        self.message_link = link("sendMessage");
        if let Some(l) = link("updateEndpointState") {
            self.endpoint_state = Some((l, std::sync::atomic::AtomicU64::new(0)));
        }
        if let Some(c) = controller_link(&body) {
            self.controller = Some(c);
        }
        if let Some(c) = super::meeting_options::meeting_capability_after(update, &self.capability)
        {
            self.capability = c;
        }
        self.lobby_thread = group_chat_field(&body, "lobbyThreadId").or(self.lobby_thread.take());
        // Joined by the meeting's ID while the lobby held us: its chat is
        // named now.
        if self.thread_id.is_empty()
            && let Some(t) = group_chat_field(&body, "threadId").filter(|t| t.starts_with("19:"))
        {
            tracing::info!("the meeting's chat is named on admission");
            self.thread_id = t;
        }
        self.in_lobby = false;
        tracing::info!(
            has_mute = self.mute_link.is_some(),
            has_admit = self.admit_links.0.is_some(),
            "admitted from the lobby"
        );
    }

    /// The meeting's lock and attendee restrictions, as last reported.
    pub fn capability(&self) -> super::meeting_options::MeetingCapability {
        self.capability
    }

    /// What the meeting's call recorder is doing now.
    pub fn processing(&self) -> super::roster::Processing {
        self.recorder.processing()
    }

    /// Note a roster update's call recorder state; true when what it does
    /// changed.
    pub fn apply_processing(&mut self, json: &serde_json::Value) -> bool {
        self.recorder.apply(json)
    }

    /// The meeting's recording consent and where we stand on it.
    pub fn recording_consent(
        &self,
    ) -> (
        super::recording_consent::Details,
        super::recording_consent::Consent,
    ) {
        self.recording_consent
    }

    /// Note what a conversation or roster update says of recording consent
    /// (the meeting's details, our published agreement); true when it
    /// changed.
    pub fn apply_recording_consent(&mut self, json: &serde_json::Value) -> bool {
        use super::recording_consent::Consent;
        let before = self.recording_consent;
        super::recording_consent::apply(&mut self.recording_consent.0, json);
        let me = self
            .me
            .0
            .get("id")
            .and_then(|i| i.as_str())
            .unwrap_or_default();
        // A roster update without our state keeps what we know: an answer
        // we gave stays given (Teams logs a change from agreed back to not
        // as invalid).
        if let Some(c) = super::recording_consent::own_consent(json, me)
            && (c != Consent::None || self.recording_consent.1 == Consent::None)
        {
            self.recording_consent.1 = c;
        }
        self.recording_consent != before
    }

    /// Agree (Yes) or not (No) to being recorded, as Teams'
    /// ExplicitRecordingConsentMixin does: our published state
    /// "consentToRecording" or "denyConsentToRecording".
    /// Returns the meeting's consent as it then stands (this call's).
    pub fn publish_recording_consent_op(
        &mut self,
        agree: bool,
    ) -> Op<
        Self,
        (
            super::recording_consent::Details,
            super::recording_consent::Consent,
        ),
    > {
        use super::recording_consent::Consent;
        let Some(link) = self.state_links.0.clone() else {
            return Op::fail(anyhow::anyhow!(
                "This meeting doesn't take recording consent"
            ));
        };
        self.state_seq += 1;
        let body = super::recording_consent::publish_body(&self.me.0, agree, self.state_seq);
        let net = self.net();
        Op::new(
            async move { net.post(&link, &body, "Recording consent").await },
            move |call: &mut Self, reply| {
                reply?;
                call.recording_consent.1 = if agree {
                    Consent::Agreed
                } else {
                    Consent::Declined
                };
                tracing::info!(agree, "recording consent published");
                Ok(call.recording_consent())
            },
        )
    }

    /// Teams' bar shows the AI indicator in this meeting.
    pub fn shows_ai_indicator(&self) -> bool {
        self.ai_indicator
    }

    /// The meeting is a Meet now.
    pub fn is_meet_now(&self) -> bool {
        self.meet_now
    }

    /// The meeting has a call recorder to command (Record and transcribe).
    pub fn has_recorder(&self) -> bool {
        self.recorder.has_recorder()
    }

    /// Ask the meeting's call recorder to start or stop the transcript or
    /// recording, as Teams' Record and transcribe menu does.
    pub fn recorder_command_request(
        &self,
        command: super::recorder::Command,
        meeting: &super::recorder::Meeting,
    ) -> Request<()> {
        let (net, recorder, me, call_id, meeting) = (
            self.net(),
            self.recorder.clone(),
            self.me.0.clone(),
            self.call_id.clone(),
            meeting.clone(),
        );
        Box::pin(async move {
            recorder
                .command(&net.http, &net.token, &me, &call_id, command, &meeting)
                .await
        })
    }

    /// Invite the meeting's recorder (Teams does when you start captions,
    /// the transcript or a recording and it isn't in the call yet). The
    /// roster then lists it with its command URL.
    pub fn add_recorder_request(&self, meeting: &super::recorder::Meeting) -> Request<()> {
        let Some(link) = self.add_participant_link.clone() else {
            return super::call_request::failed(anyhow::anyhow!("No addParticipant link"));
        };
        if !super::incoming::is_service_link(&link) {
            return super::call_request::failed(anyhow::anyhow!(
                "addParticipant: not a Teams service link"
            ));
        }
        let tc = self.callback_fn();
        let links = serde_json::json!({
            "addParticipantSuccess": tc("conversation/addParticipantSuccess/"),
            "addParticipantFailure": tc("conversation/addParticipantFailure/"),
        });
        let (http, me, meeting, call_id, thread) = (
            self.http.clone(),
            self.me.0.clone(),
            meeting.clone(),
            self.call_id.clone(),
            self.thread_id.clone(),
        );
        Box::pin(async move {
            super::recorder::invite(&http, &link, &me, &meeting, &call_id, &thread, links).await
        })
    }

    /// Merge another call's people into this one (Teams' P2PAndP2P merge):
    /// this call becomes a group call on `thread_id` (the chat of everyone
    /// in both calls) and each person is added with the leg they replace in
    /// the other call ([`merge_body`]). The other call is left afterwards.
    pub fn merge_in_request(&self, thread_id: &str, people: &[MergePerson]) -> Request<()> {
        let Some(link) = self.add_participant_link.clone() else {
            return super::call_request::failed(anyhow::anyhow!("No addParticipant link"));
        };
        if !super::incoming::is_service_link(&link) {
            return super::call_request::failed(anyhow::anyhow!(
                "addParticipant: not a Teams service link"
            ));
        }
        let from = with_language(&self.me.0, "en-US");
        let body = merge_body(&from, thread_id, people, self.callback_fn());
        tracing::info!(people = people.len(), "merging calls");
        let (http, call_id) = (self.http.clone(), self.call_id.clone());
        Box::pin(async move {
            let status = ic3_post(
                &http,
                &link,
                &call_id,
                &body,
                false,
                "Merging calls",
                "Merging calls failed",
            )
            .await?;
            tracing::info!(%status, "merge requested");
            Ok(())
        })
    }

    /// Tell the meeting whether we want live captions, as Teams does once
    /// they start or stop: `PUT updateEndpointMetadata` with our
    /// participant (and its language) and `transcriptionPrefs`.
    pub fn publish_captions_pref_request(&self, on: bool) -> Request<()> {
        let link = self
            .metadata_link
            .clone()
            .context("No endpoint metadata link");
        let body = serde_json::json!({
            "participants": { "from": with_language(&self.me.0, "en-us") },
            "endpointMetadata": { "transcriptionPrefs": { "closedCaptions": on } },
        });
        let net = self.net();
        Box::pin(async move {
            net.put(&link?, &body, "Endpoint metadata").await?;
            Ok(())
        })
    }

    /// After adding a nearby Teams Room (Cast, Room audio), say we joined
    /// in it, as Teams' endpoint does: `PUT updateEndpointMetadata` with
    /// our participant and `meetingRoom` {email, mri} (seen in the room's
    /// roster when Teams cast to OST Test Room, 2026-11-23). Everyone's
    /// roster then nests us under the room and counts us in the room.
    pub fn publish_meeting_room_request(&self, room_mri: &str, room_email: &str) -> Request<()> {
        let link = self
            .metadata_link
            .clone()
            .context("No endpoint metadata link");
        let body = serde_json::json!({
            "participants": { "from": with_language(&self.me.0, "en-us") },
            "endpointMetadata": { "holographicCapabilities": 3, "meetingRoom": { "email": room_email, "mri": room_mri } },
        });
        let (net, room) = (self.net(), room_mri.to_string());
        Box::pin(async move {
            net.put(&link?, &body, "Endpoint metadata").await?;
            tracing::info!(%room, "joined in the room (endpoint metadata)");
            Ok(())
        })
    }

    /// The meeting's stored transcript and transcript starts and stops
    /// (Teams' Transcript pane, on opening).
    pub fn transcript_history_request(&self) -> Request<Vec<super::transcript::Entry>> {
        let link = self
            .artifacts_link
            .clone()
            .context("The meeting has no transcript store");
        let (http, call_id) = (self.http.clone(), self.call_id.clone());
        Box::pin(async move { super::transcript::history(&http, &link?, &call_id).await })
    }

    /// Who answered the call, when the service named them.
    pub fn answered_by(&self) -> Option<&str> {
        self.answered_by.as_deref()
    }

    /// The tag in this call's callback URLs.
    pub fn call_tag(&self) -> &str {
        &self.call_tag
    }

    /// Whether this call's pushes can still reach OST: the conversation
    /// has its callbacks at the Trouter session connected now. A new
    /// session (the socket reconnected) has a new address: the call's
    /// updates (roster, mutes, recording) stop reaching OST until the
    /// conversation takes its callbacks there ([`Self::links_update_for`]).
    pub fn pushes_reach_live_session(&self) -> bool {
        crate::trouter::current_endpoint()
            .is_some_and(|(surl, epid)| callbacks_name_endpoint(&self.relinked().at, &surl, &epid))
    }

    /// The request that moves the conversation's callbacks to the Trouter
    /// session (`surl`, `epid`) registered since the call's were, as Teams
    /// does when its Trouter URL changes (calling-pluginless
    /// updateLinksToTrouter → updateConversationLinks →
    /// sendToUpdateConversationLinks, Teams 26304 and 26334): our
    /// participant, the roster's callback and the conversation's, built at
    /// the new address, POSTed to the conversation's notificationLinks
    /// link. From here on the call's new requests name the new address.
    /// None when its callbacks are there already (so it's asked once per
    /// address) or the conversation gave no notificationLinks link.
    pub fn links_update_for(&mut self, surl: &str, epid: &str) -> Option<LinksUpdate> {
        let to = (
            format!("{}/x{}/", surl.trim_end_matches('/'), self.call_tag),
            epid.to_string(),
        );
        if self.callbacks == to {
            return None;
        }
        let from = std::mem::replace(&mut self.callbacks, to.clone());
        self.relinked().asked = to.clone();
        self.registered = rebase_callbacks(&self.registered, &from, &to);
        self.me.1 = rebase_callback(&self.me.1, &from, &to);
        self.links_update_here()
    }

    /// The same UpdateConversationLinks at the call's callbacks as they
    /// are: also sent once when a meeting's first roster push never came
    /// (TASK-0876's case (a); Teams has no such re-send, but it's the
    /// request Teams registers a conversation's callbacks again with, and a
    /// meeting with no roster pushes can't show its recording). None without
    /// a notificationLinks link.
    pub fn links_update_here(&self) -> Option<LinksUpdate> {
        let link = self.notification_link.clone()?;
        let cb = self.callback_fn();
        let roster = match &self.registered["roster"] {
            serde_json::Value::Null => serde_json::json!({
                "type": "Delta",
                "rosterUpdate": cb("conversation/rosterUpdate/"),
            }),
            r => r.clone(),
        };
        let body = serde_json::json!({
            "participants": { "from": self.me.0 },
            "roster": roster,
            "links": self.registered["links"],
        });
        Some(LinksUpdate {
            link,
            body,
            http: self.http.clone(),
            token: self.skype_token(),
            to: self.callbacks.clone(),
            relinked: self.relinked.clone(),
        })
    }

    /// Whether a Trouter session newer than the call's callbacks is live:
    /// one that registered while the call was being joined (or moved), so
    /// [`Self::links_update_for`] has the conversation take them there.
    pub fn callbacks_behind_live_session(&self) -> bool {
        crate::trouter::current_endpoint()
            .is_some_and(|(surl, epid)| !callbacks_name_endpoint(&self.callbacks, &surl, &epid))
    }

    fn relinked(&self) -> std::sync::MutexGuard<'_, Relinked> {
        self.relinked.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The call's roster pushes counted when the conversation last took
    /// its callbacks at a new address ([`LinksUpdate::answered`]): a push
    /// after that is one there, however soon it came.
    pub fn pushes_at_relink(&self) -> u64 {
        self.relinked().pushes
    }

    /// How many times the conversation took the call's callbacks at a new
    /// Trouter address ([`LinksUpdate::answered`]).
    pub fn relinks(&self) -> u64 {
        self.relinked().count
    }

    /// The meeting conversation's own URL: its controller, else its leave
    /// link without `/leave`.
    pub fn conversation_url(&self) -> Option<String> {
        self.controller.clone().or_else(|| {
            let l = self.leave_link.as_deref()?;
            let (path, query) = l.split_once('?').unwrap_or((l, ""));
            let path = path.trim_end_matches('/').strip_suffix("/leave")?;
            Some(if query.is_empty() {
                path.to_string()
            } else {
                format!("{path}?{query}")
            })
        })
    }

    /// Leave the meeting as Teams leaves one it moves out of (`POST
    /// links.leave`), else hang up.
    pub async fn leave_or_hang_up(self) -> Result<()> {
        if self.leave_link.is_some() {
            self.leave().await
        } else {
            self.hang_up().await
        }
    }

    /// Our participant id in the call.
    pub fn participant_id(&self) -> &str {
        self.me.0["participantId"].as_str().unwrap_or_default()
    }

    /// The call's id (the chain id everyone in it shares).
    pub fn call_id(&self) -> &str {
        &self.call_id
    }

    /// The chat thread the call is in.
    pub fn thread(&self) -> &str {
        &self.thread_id
    }

    /// The meeting's message in its chat (Teams' teamsMessageId: "0" for
    /// a meeting).
    pub fn message_id(&self) -> &str {
        self.group_message_id.as_deref().unwrap_or("0")
    }

    /// The meeting organizer's object id (the join response's meetingInfo).
    pub fn organizer_oid(&self) -> Option<&str> {
        self.notes_organizer
            .split('@')
            .next()
            .filter(|o| !o.is_empty())
    }

    /// The meeting's title, times, location and calendar link (Meeting info).
    pub fn meeting_info(&self) -> Option<super::meeting_info::MeetingInfo> {
        self.meeting_info.clone()
    }

    /// The meeting's dial-in details, when it has them.
    pub fn dial_in(&self) -> Option<&super::phone_audio::DialIn> {
        self.dial_in.as_ref()
    }

    /// Whether the meeting offers phone audio.
    pub fn phone_audio(&self) -> super::phone_audio::PhoneAudio {
        self.phone_audio
    }

    /// Note a conversation update's meeting details (dial-in, PSTN
    /// capability); true when they changed. An update without dial-in
    /// details keeps the ones the join gave.
    pub fn apply_phone_audio(&mut self, json: &serde_json::Value) -> bool {
        let Some(mut p) = super::phone_audio::phone_audio(json, false) else {
            return false;
        };
        let d = super::phone_audio::dial_in(json).or_else(|| self.dial_in.clone());
        if d.is_some() && super::phone_audio::dial_in(json).is_none() {
            p.available = p.dial_in && p.dial_out;
        }
        let changed = p != self.phone_audio || d != self.dial_in;
        self.phone_audio = p;
        self.dial_in = d;
        changed
    }

    /// The phone "Call me" is calling, if any.
    pub fn call_me_pending(&self) -> Option<&str> {
        self.call_me.as_deref()
    }

    /// Teams' "Call me": ask the meeting to call `phone_mri` ("4:+1…") and
    /// put it in the meeting as our audio
    /// (`POST links.addParticipantAndModality`). The outcome comes back as
    /// an addParticipantSuccess / addParticipantFailure event.
    pub async fn call_me_back(&mut self, phone_mri: &str) -> Result<()> {
        self.call_me_back_op(phone_mri).run(self).await
    }

    /// [`Self::call_me_back`] as an operation. The phone is pending from
    /// the start (its outcome may come before the reply), and no longer if
    /// the request fails.
    pub fn call_me_back_op(&mut self, phone_mri: &str) -> Op<Self, ()> {
        if !crate::identity::is_phone_mri(phone_mri) {
            return Op::fail(anyhow::anyhow!("Not a phone number"));
        }
        let Some(link) = self.add_modality_link.clone() else {
            return Op::fail(anyhow::anyhow!("No addParticipantAndModality link"));
        };
        if !super::incoming::is_service_link(&link) {
            return Op::fail(anyhow::anyhow!(
                "addParticipantAndModality: not a Teams service link"
            ));
        }
        let tc = self.callback_fn();
        let links = serde_json::json!({
            "addParticipantSuccess": tc("conversation/addParticipantSuccess/"),
            "addParticipantFailure": tc("conversation/addParticipantFailure/"),
        });
        let from = with_language(&self.me.0, "en-us");
        let body = super::phone_audio::call_me_back_body(
            &from,
            phone_mri,
            &self.thread_id,
            self.group_message_id.as_deref(),
            links,
        );
        tracing::info!("call me back");
        let phone = phone_mri.to_string();
        self.call_me = Some(phone.clone());
        let (http, call_id) = (self.http.clone(), self.call_id.clone());
        Op::new(
            async move {
                ic3_post(
                    &http,
                    &link,
                    &call_id,
                    &body,
                    false,
                    "Call me",
                    "Call me failed",
                )
                .await
            },
            move |call: &mut Self, sent| match sent {
                Ok(status) => {
                    tracing::info!(%status, "call me back accepted");
                    Ok(())
                }
                Err(e) => {
                    if call.call_me.as_deref() == Some(phone.as_str()) {
                        call.call_me = None;
                    }
                    Err(e)
                }
            },
        )
    }

    /// Teams' "join with a room" (RoomAudio): once in the meeting, add the
    /// room account `room_mri` ("8:orgid:…") to it, as Teams'
    /// addRoomParticipant does. The conversation is asked to invite it
    /// (`POST links.addParticipantAndModality`) with Teams' invitation
    /// data: how the room was found (`proximitySource`: 1 Bluetooth, which
    /// Teams also sends for a room picked from a search, or 2 ultrasound),
    /// that a computer asks (`deviceType`), the Bluetooth beacon's
    /// validation code as `autoAcceptAuthorization` (a Teams Rooms device
    /// then joins by itself), and the meeting's organizer and tenant. The
    /// outcome comes back as addParticipantSuccess / addParticipantFailure.
    pub async fn add_room(
        &mut self,
        room_mri: &str,
        room_name: &str,
        validation_code: Option<u16>,
        ultrasound: bool,
    ) -> Result<()> {
        self.add_room_op(room_mri, room_name, validation_code, ultrasound)
            .run(self)
            .await
    }

    /// [`Self::add_room`] as an operation: the room is pending from the
    /// start, and no longer if the request fails.
    pub fn add_room_op(
        &mut self,
        room_mri: &str,
        room_name: &str,
        validation_code: Option<u16>,
        ultrasound: bool,
    ) -> Op<Self, ()> {
        if crate::identity::work_object_id(room_mri).is_none() {
            return Op::fail(anyhow::anyhow!("Not a room account"));
        }
        let Some(link) = self.add_modality_link.clone() else {
            return Op::fail(anyhow::anyhow!("No addParticipantAndModality link"));
        };
        if !super::incoming::is_service_link(&link) {
            return Op::fail(anyhow::anyhow!(
                "addParticipantAndModality: not a Teams service link"
            ));
        }
        let tc = self.callback_fn();
        let links = serde_json::json!({
            "addParticipantSuccess": tc("conversation/addParticipantSuccess/"),
            "addParticipantFailure": tc("conversation/addParticipantFailure/"),
        });
        let from = with_language(&self.me.0, "en-us");
        let meeting_info = self
            .notes_organizer
            .split_once('@')
            .map(|(o, t)| (o.to_string(), t.to_string()));
        let body = room_invite_body(
            &from,
            room_mri,
            room_name,
            &self.thread_id,
            self.group_message_id.as_deref(),
            validation_code,
            ultrasound,
            meeting_info,
            links,
        );
        tracing::info!(
            room = room_mri,
            code = validation_code.is_some(),
            "adding the room to the meeting"
        );
        let room = room_mri.to_string();
        self.room_pending = Some(room.clone());
        let (http, call_id) = (self.http.clone(), self.call_id.clone());
        Op::new(
            async move {
                ic3_post(
                    &http,
                    &link,
                    &call_id,
                    &body,
                    false,
                    "Add the room",
                    "Adding the room failed",
                )
                .await
            },
            move |call: &mut Self, sent| match sent {
                Ok(status) => {
                    tracing::info!(%status, "room invitation accepted by the conversation");
                    Ok(())
                }
                Err(e) => {
                    if call.room_pending.as_deref() == Some(room.as_str()) {
                        call.room_pending = None;
                    }
                    Err(e)
                }
            },
        )
    }

    /// Invite people into the call from the People pane, as Teams' roster
    /// people picker does (its `addParticipantsAsync`): `POST` the
    /// conversation's addParticipantAndModality link (`…/add`) with each
    /// person and the call's group chat ([`invite_body`]). The service
    /// rings them; a 1:1 call becomes a group call on `thread_id` (the
    /// chat of everyone in it). The outcome comes back as
    /// addParticipantSuccess / addParticipantFailure
    /// ([`Self::invite_outcome`]).
    pub async fn invite_people(&mut self, thread_id: &str, people: &[String]) -> Result<()> {
        self.invite_people_op(thread_id, people).run(self).await
    }

    /// [`Self::invite_people`] as an operation: the people are pending from
    /// the start (their outcomes may come before the reply), and no longer
    /// if the request fails; the call moves to `thread_id` once it's taken.
    pub fn invite_people_op(&mut self, thread_id: &str, people: &[String]) -> Op<Self, ()> {
        let Some(link) = self.add_modality_link.clone() else {
            return Op::fail(anyhow::anyhow!("No addParticipantAndModality link"));
        };
        if !super::incoming::is_service_link(&link) {
            return Op::fail(anyhow::anyhow!(
                "addParticipantAndModality: not a Teams service link"
            ));
        }
        let from = with_language(&self.me.0, "en-us");
        let to: Vec<(String, String)> = people
            .iter()
            .map(|m| (m.clone(), uuid::Uuid::new_v4().to_string()))
            .collect();
        // The call's meetingInfo (its join or create answer's).
        let meeting = self.notes_organizer.split_once('@');
        let body = invite_body(&from, thread_id, &to, meeting, self.callback_fn());
        tracing::info!(
            people = people.len(),
            meeting_info = meeting.is_some(),
            "inviting people into the call"
        );
        let added = note_invited(&mut self.invited, people);
        let (http, call_id, thread) = (
            self.http.clone(),
            self.call_id.clone(),
            thread_id.to_string(),
        );
        Op::new(
            async move {
                ic3_post(
                    &http,
                    &link,
                    &call_id,
                    &body,
                    true,
                    "Invite into the call",
                    "Inviting into the call failed",
                )
                .await
            },
            move |call: &mut Self, sent| match sent {
                Ok(status) => {
                    tracing::info!(%status, "invitation accepted by the conversation");
                    // A 1:1 call goes on as the group chat's call.
                    call.thread_id = thread;
                    Ok(())
                }
                Err(e) => {
                    call.invited.retain(|m| !added.contains(m));
                    Err(e)
                }
            },
        )
    }

    /// The join said the conversation is a group call (a group chat's
    /// call), not a meeting.
    pub fn is_group_call(&self) -> bool {
        self.group_call
    }

    /// The call's answer to someone we invited, if `event` is one: their
    /// MRI, and Ok when they joined or Err(Teams' message) when they
    /// couldn't be added (declined, no answer). Either way they stop being
    /// pending.
    pub fn invite_outcome(
        &mut self,
        event: &serde_json::Value,
    ) -> Option<(String, std::result::Result<(), String>)> {
        let (i, r) =
            self.invited.iter().enumerate().find_map(|(i, m)| {
                super::phone_audio::call_me_back_result(event, m).map(|r| (i, r))
            })?;
        Some((self.invited.remove(i), r))
    }

    /// The meeting's answer to adding the room, if `event` is it: Ok when
    /// the room joined, Err(Teams' message) when it couldn't.
    /// Ask the conversation service (`method` on `link`, a Teams service
    /// address) with the calling token and Teams' headers, plus a content
    /// session's chain id.
    fn content_request(
        &self,
        method: reqwest::Method,
        link: &str,
        body: &serde_json::Value,
        chain: &str,
    ) -> Request<String> {
        if !super::incoming::is_service_link(link) {
            return super::call_request::failed(anyhow::anyhow!(
                "content sharing: not a Teams service link"
            ));
        }
        let (http, call_id) = (self.http.clone(), self.call_id.clone());
        let (link, body, chain) = (link.to_string(), body.clone(), chain.to_string());
        Box::pin(async move {
            let config = Config::load()?;
            let ic3 = super::consumer::calling_token(&config).context("No calling (IC3) token")?;
            super::call_request::dev_delay("content sharing").await;
            let resp = http
                .request(method.clone(), &link)
                .headers(super::consumer::auth_headers(&ic3))
                .header(super::content_sharing::CHAIN_ID_HEADER, &chain)
                .header("x-microsoft-skype-chain-id", &call_id)
                .header(
                    "x-microsoft-skype-message-id",
                    uuid::Uuid::new_v4().to_string(),
                )
                .header("x-microsoft-skype-client", signaling::SKYPE_CLIENT_HEADER)
                .header("ms-teams-partition", signaling::TEAMS_PARTITION)
                .header("ms-teams-region", signaling::TEAMS_REGION)
                .header("ms-teams-ring", signaling::TEAMS_RING)
                .json(&body)
                .send()
                .await
                .context("content sharing")?;
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                bail!(
                    "content sharing {method} failed ({status}): {}",
                    crate::text::truncate_utf8(&text, 300)
                );
            }
            tracing::info!(%method, %status, "content sharing request");
            Ok(text)
        })
    }

    /// Our participant as content-sharing requests name it.
    fn content_from(&self) -> serde_json::Value {
        let mut from = self.me.0.clone();
        if let Some(o) = from.as_object_mut() {
            o.entry("languageId").or_insert_with(|| "en-US".into());
        }
        from
    }

    fn content_callback(&self) -> impl Fn(&str) -> String + '_ {
        let (surl, epid) = &self.callbacks;
        move |p: &str| signaling::trouter_callback(surl, epid, p)
    }

    /// Whether this call can present content-sharing sessions (the
    /// conversation gave its addModality link).
    pub fn can_share_content(&self) -> bool {
        self.content_link.is_some()
    }

    /// Start presenting `content` (Teams' sharing-content DTO) with an
    /// optional first state: `POST links.addModality`. The session is ours
    /// once `conversation/addModalitySuccess/` names its correlation id
    /// ([`OutgoingCall::content_started`]). Returns the correlation id.
    pub async fn start_content_sharing(
        &mut self,
        content: serde_json::Value,
        subject: &str,
        state: Option<&str>,
    ) -> Result<String> {
        self.start_content_sharing_op(content, subject, state)
            .run(self)
            .await
    }

    /// [`Self::start_content_sharing`] as an operation. The session is ours
    /// from the start (its addModalitySuccess may come before the reply),
    /// and the one before it is back if the request fails.
    pub fn start_content_sharing_op(
        &mut self,
        content: serde_json::Value,
        subject: &str,
        state: Option<&str>,
    ) -> Op<Self, String> {
        use super::content_sharing as cs;
        let Some(link) = self.content_link.clone() else {
            return Op::fail(anyhow::anyhow!(
                "This call can't share content (no addModality link)"
            ));
        };
        let correlation = uuid::Uuid::new_v4().to_string();
        let identifier = cs::encode_identifier(&content);
        let body = cs::add_modality_body(
            &self.content_from(),
            &identifier,
            subject,
            state,
            &self.content_callback(),
        );
        tracing::info!(kind = cs::content_type(&content), %correlation, "content sharing: adding the modality");
        let request = self.content_request(reqwest::Method::POST, &link, &body, &correlation);
        let earlier = self.my_content.replace(cs::Session {
            correlation_id: correlation.clone(),
            presenter: self
                .me
                .0
                .get("id")
                .and_then(|i| i.as_str())
                .unwrap_or_default()
                .to_ascii_lowercase(),
            content,
            identifier,
            subject: subject.to_string(),
            state: state.unwrap_or_default().to_string(),
            mine: true,
            ..Default::default()
        });
        Op::new(request, move |call: &mut Self, sent| match sent {
            Ok(_) => Ok(correlation),
            Err(e) => {
                if call
                    .my_content
                    .as_ref()
                    .is_some_and(|m| m.correlation_id == correlation)
                {
                    call.my_content = earlier;
                }
                Err(e)
            }
        })
    }

    /// Our session's addModalitySuccess (true: it started) or failure
    /// (Err: Teams' phrase), if `event` is either for it.
    pub fn content_started(
        &mut self,
        event: &serde_json::Value,
    ) -> Option<std::result::Result<super::content_sharing::Session, String>> {
        use super::content_sharing as cs;
        let mine = self.my_content.as_mut()?;
        if let Some((corr, session, links, state)) = cs::add_modality_success(event) {
            if !corr.is_empty() && corr != mine.correlation_id {
                return None;
            }
            mine.session_id = session;
            mine.links = links;
            if let Some(s) = state {
                mine.state = s;
            }
            tracing::info!(session = %mine.session_id, update = mine.links.update_state.is_some(), "content sharing started");
            return Some(Ok(mine.clone()));
        }
        if let Some(why) = cs::add_modality_failure(event) {
            tracing::warn!(%why, "content sharing failed");
            self.my_content = None;
            return Some(Err(why));
        }
        None
    }

    /// The session we present, if any.
    pub fn my_content(&self) -> Option<&super::content_sharing::Session> {
        self.my_content.as_ref()
    }

    /// Send our session's new state (`POST links.updateSessionState`).
    pub async fn update_content_state(&mut self, state: &str) -> Result<()> {
        self.update_content_state_op(state).run(self).await
    }

    /// [`Self::update_content_state`] as an operation (states keep their
    /// order in the call's queue).
    pub fn update_content_state_op(&mut self, state: &str) -> Op<Self, ()> {
        let from = self.content_from();
        let Some(mine) = self.my_content.as_mut() else {
            return Op::fail(anyhow::anyhow!("Not sharing content"));
        };
        let Some(link) = mine.links.update_state.clone() else {
            return Op::fail(anyhow::anyhow!(
                "The session has no updateSessionState link yet"
            ));
        };
        mine.sequence += 1;
        mine.state = state.to_string();
        let body = super::content_sharing::update_state_body(
            &from,
            mine.sequence,
            state,
            &uuid::Uuid::new_v4().to_string(),
        );
        let chain = mine.correlation_id.clone();
        let request = self.content_request(reqwest::Method::POST, &link, &body, &chain);
        Op::request(async move { request.await.map(|_| ()) })
    }

    /// Stop presenting (`DELETE links.contentSharingController`).
    pub async fn stop_content_sharing(&mut self) -> Result<()> {
        self.stop_content_sharing_op().run(self).await
    }

    /// [`Self::stop_content_sharing`] as an operation: the session stops
    /// being ours at once.
    pub fn stop_content_sharing_op(&mut self) -> Op<Self, ()> {
        let Some(mine) = self.my_content.take() else {
            return Op::local(|_| Ok(()));
        };
        let Some(link) = mine.links.controller.clone() else {
            return Op::fail(anyhow::anyhow!("The session has no controller link"));
        };
        let body = super::content_sharing::stop_body(&self.content_from());
        tracing::info!(correlation = %mine.correlation_id, "content sharing: stopping");
        let request =
            self.content_request(reqwest::Method::DELETE, &link, &body, &mine.correlation_id);
        Op::request(async move { request.await.map(|_| ()) })
    }

    /// Join a session someone else presents (from the roster), to get its
    /// state updates: `POST sessionInformation.contentSharingController`.
    pub async fn join_content(
        &mut self,
        session: super::content_sharing::Session,
    ) -> Result<super::content_sharing::Session> {
        self.join_content_op(session).run(self).await
    }

    /// [`Self::join_content`] as an operation: the session is ours to
    /// follow from the start (its updates may come before the join's
    /// reply), and forgotten again if the join fails.
    pub fn join_content_op(
        &mut self,
        session: super::content_sharing::Session,
    ) -> Op<Self, super::content_sharing::Session> {
        if let Some(s) = self.joined_content.get(&session.correlation_id) {
            let s = s.clone();
            return Op::local(move |_| Ok(s));
        }
        let Some(link) = session.join_link.clone() else {
            return Op::fail(anyhow::anyhow!("The session has no join link"));
        };
        let body =
            super::content_sharing::join_body(&self.content_from(), &self.content_callback());
        let request =
            self.content_request(reqwest::Method::POST, &link, &body, &session.correlation_id);
        self.joined_content
            .insert(session.correlation_id.clone(), session.clone());
        Op::new(request, move |call: &mut Self, reply| {
            settle_join(&mut call.joined_content, session, reply)
        })
    }

    /// A state update for a session we joined (newer than the last), or
    /// its end: (correlation id, Some(new state)) or (correlation id, None).
    pub fn content_event(&mut self, event: &serde_json::Value) -> Option<(String, Option<String>)> {
        use super::content_sharing as cs;
        if let Some((corr, state, seq)) = cs::session_update(event) {
            if let Some(s) = self.joined_content.get_mut(&corr) {
                if seq != 0 && seq <= s.sequence {
                    return None;
                }
                s.sequence = seq;
                s.state = state.clone();
            }
            return Some((corr, Some(state)));
        }
        if let Some(corr) = cs::session_end(event) {
            self.joined_content.remove(&corr);
            if self
                .my_content
                .as_ref()
                .is_some_and(|m| m.correlation_id == corr)
            {
                self.my_content = None;
            }
            return Some((corr, None));
        }
        None
    }

    /// Take over a session someone else presents (PowerPoint Live's Take
    /// control): `POST links.takeControl` from the session's join; once
    /// it answers the session is ours (its state goes out through our
    /// updateSessionState from then on).
    pub async fn take_content_control(
        &mut self,
        correlation: &str,
    ) -> Result<super::content_sharing::Session> {
        self.take_content_control_op(correlation).run(self).await
    }

    /// [`Self::take_content_control`] as an operation: the session becomes
    /// ours once the request answers.
    pub fn take_content_control_op(
        &mut self,
        correlation: &str,
    ) -> Op<Self, super::content_sharing::Session> {
        use super::content_sharing as cs;
        let Some(s) = self.joined_content.get(correlation) else {
            return Op::fail(anyhow::anyhow!("Not viewing that session"));
        };
        let Some(link) = s.links.take_control.clone() else {
            return Op::fail(anyhow::anyhow!("The session has no takeControl link"));
        };
        // Someone else taking it over while ours is out supersedes ours.
        let updates = s.presenter_updates;
        let body = cs::take_control_body(&self.content_from());
        tracing::info!(%correlation, "content sharing: taking control");
        let request = self.content_request(reqwest::Method::POST, &link, &body, correlation);
        let correlation = correlation.to_string();
        Op::new(request, move |call: &mut Self, reply| {
            let text = reply?;
            // The session as it is now (it may have moved on, or ended,
            // while the request was out).
            let now = call
                .joined_content
                .get(&correlation)
                .context("The presentation ended")?;
            anyhow::ensure!(
                now.presenter_updates == updates,
                "Someone else took control of the presentation"
            );
            let mut mine = call
                .joined_content
                .remove(&correlation)
                .context("The presentation ended")?;
            mine.mine = true;
            mine.presenter = call
                .me
                .0
                .get("id")
                .and_then(|i| i.as_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let c = v.get("contentSharing").unwrap_or(&v);
                mine.links.merge(cs::SessionLinks::from(
                    c.get("links").unwrap_or(&serde_json::Value::Null),
                ));
                // The reply's state, unless an update that came meanwhile
                // is newer.
                let seq = c.get("sequenceNumber").and_then(|n| n.as_u64());
                if let Some(st) = c
                    .get("sessionState")
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.is_empty())
                    && seq.is_none_or(|n| n >= mine.sequence)
                {
                    mine.state = st.to_string();
                }
                if let Some(n) = seq {
                    mine.sequence = mine.sequence.max(n);
                }
            }
            tracing::info!(
                update = mine.links.update_state.is_some(),
                "content sharing: we present now"
            );
            call.my_content = Some(mine.clone());
            Ok(mine)
        })
    }

    /// A session's presenter changed (someone took control): if it was
    /// ours, it becomes one we view. (correlation id, the new presenter,
    /// whether it was taken from us.)
    pub fn content_presenter(
        &mut self,
        event: &serde_json::Value,
    ) -> Option<(String, String, bool)> {
        let (corr, presenter) = super::content_sharing::update_presenter(event)?;
        let me = self
            .me
            .0
            .get("id")
            .and_then(|i| i.as_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if self
            .my_content
            .as_ref()
            .is_some_and(|m| m.correlation_id == corr)
            && presenter != me
        {
            let mut s = self.my_content.take()?;
            tracing::info!(%corr, "content sharing: someone took control");
            s.mine = false;
            s.presenter = presenter.clone();
            // We keep getting its updates (our session's callbacks).
            self.joined_content.insert(corr.clone(), s);
            return Some((corr, presenter, true));
        }
        if let Some(s) = self.joined_content.get_mut(&corr)
            && presenter != me
        {
            s.presenter_updates += 1;
            if s.presenter != presenter {
                s.presenter = presenter.clone();
                return Some((corr, presenter, false));
            }
        }
        None
    }

    /// What sends PowerPoint Live's pointer (laser, cursor) to everyone:
    /// proxied LiveInking messages (Teams' sendLiveInkingMessage), sent
    /// without holding the call.
    pub fn live_inking_sender(&self) -> Option<LiveInkingSender> {
        Some(LiveInkingSender {
            http: self.http.clone(),
            token: self.skype_token(),
            link: self.message_link.clone()?,
            me: self.me.0.clone(),
        })
    }

    /// Forget a joined session that left the roster.
    pub fn forget_content(&mut self, correlation: &str) {
        self.joined_content.remove(correlation);
    }

    pub fn room_outcome(
        &mut self,
        event: &serde_json::Value,
    ) -> Option<std::result::Result<String, String>> {
        let mri = self.room_pending.clone()?;
        let r = super::phone_audio::call_me_back_result(event, &mri)?;
        self.room_pending = None;
        Some(r.map(|()| mri))
    }

    /// The meeting's answer to "Call me", if `event` is it: Ok(the phone's
    /// id) when it joined, Err(Teams' message) when it failed. The pending
    /// number is forgotten either way.
    pub fn call_me_outcome(
        &mut self,
        event: &serde_json::Value,
    ) -> Option<std::result::Result<String, String>> {
        let mri = self.call_me.clone()?;
        let r = super::phone_audio::call_me_back_result(event, &mri)?;
        self.call_me = None;
        Some(r.map(|()| mri))
    }

    /// Stop waiting for a Call me (Teams gives it 120 s).
    pub fn cancel_call_me(&mut self) {
        self.call_me = None;
    }

    /// Note a conversation update; true when the meeting's lock or
    /// attendee restrictions changed.
    /// The meeting timer as last received.
    pub fn timers(&self) -> &super::meeting_timer::Timers {
        &self.timers
    }

    /// Take a conversation update's meeting timer; true when it's new.
    pub fn apply_timer(&mut self, json: &serde_json::Value) -> bool {
        let Some(state) = super::meeting_timer::Timers::find(json) else {
            return false;
        };
        match super::meeting_timer::Timers::from_state(state, &self.timers) {
            Some(t) if t.sequence != self.timers.sequence || t != self.timers => {
                self.timers = t;
                true
            }
            _ => false,
        }
    }

    /// What Teams' meeting-notes service is told about this meeting
    /// (getOrCreateMeetingNotes): its chat thread, organizer (`oid@tid`),
    /// title, join link and calendar id.
    pub fn notes_context(&self) -> serde_json::Value {
        let info = self.meeting_info.clone();
        let s = |f: fn(&super::meeting_info::MeetingInfo) -> &String| {
            info.as_ref().map(|i| f(i).clone()).unwrap_or_default()
        };
        serde_json::json!({
            "threadId": self.thread_id,
            "organizer": self.notes_organizer,
            "meetingTitle": info.as_ref().map(|i| super::meeting_info::notes_title(i).to_string()).unwrap_or_default(),
            "meetingUrl": s(|i| &i.join_url),
            "iCalUid": s(|i| &i.ical_uid),
        })
    }

    /// The meeting's notes as last received.
    pub fn notes(&self) -> &super::meeting_notes::Notes {
        &self.notes
    }

    /// Take a conversation update's notes states; true when they changed.
    pub fn apply_notes(&mut self, json: &serde_json::Value) -> bool {
        self.notes.apply(json)
    }

    /// Set meeting states for everyone (Teams' updateMeetingStates), such
    /// as the notes' claim and link.
    pub fn publish_meeting_states_request(
        &self,
        states: serde_json::Value,
        what: &'static str,
    ) -> Request<()> {
        let link = self
            .meeting_states_link
            .clone()
            .context("This call has no meeting states");
        let body = self.meeting_states_body(states);
        tracing::info!(what, "meeting states: publishing");
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, what).await?;
            Ok(())
        })
    }

    /// An updateMeetingStates body with `states`.
    fn meeting_states_body(&self, states: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "from": with_language(&self.me.0, "en-us"),
            "meetingStates": states,
            "updateMeetingStatesStatus": signaling::trouter_callback(
                &self.callbacks.0,
                &self.callbacks.1,
                "conversation/updateMeetingStatesStatus/",
            ),
            "operationId": uuid::Uuid::new_v4().to_string(),
        })
    }

    /// Change the meeting's ad-hoc timer for everyone (Teams'
    /// updateMeetingStates with the three timers' JSON); the change shows
    /// when the update comes back.
    pub fn publish_timer_request(&self, adhoc: &super::meeting_timer::Timer) -> Request<()> {
        self.publish_meeting_timers(self.timers.publish(adhoc), adhoc.state())
    }

    /// Change the meeting's agenda for everyone (an agenda edit).
    pub fn publish_agenda_request(&self, agenda: &super::meeting_timer::Timer) -> Request<()> {
        self.publish_meeting_timers(self.timers.publish_agenda(agenda), agenda.state())
    }

    fn publish_meeting_timers(&self, states: serde_json::Value, state: &str) -> Request<()> {
        let link = self
            .meeting_states_link
            .clone()
            .context("This meeting has no timer");
        let body = self.meeting_states_body(states);
        tracing::info!(
            state,
            sequence = self.timers.sequence,
            "meeting timer: publishing"
        );
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Meeting timer").await?;
            Ok(())
        })
    }

    /// Watching a town hall's stream (no media call).
    pub fn streaming(&self) -> bool {
        self.streaming
    }

    /// The town hall's stream as last offered.
    pub fn stream(&self) -> Option<&super::live_stream::StreamChoice> {
        self.stream.as_ref()
    }

    /// Note a roster update: our place in the stream (its lobby, or
    /// watching) and the stream on offer; true when either changed.
    pub fn apply_stream(&mut self, json: &serde_json::Value) -> bool {
        if !self.streaming {
            return false;
        }
        let me = self.me.0["id"].as_str().unwrap_or_default().to_string();
        let ep = self.me.0["endpointId"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let mut changed = false;
        if let Some(lobby) = super::live_stream::self_streaming(json, &me, &ep)
            && lobby != self.in_lobby
        {
            tracing::info!(lobby, "town hall stream: our place changed");
            self.in_lobby = lobby;
            changed = true;
        }
        if let Some(all) = super::live_stream::streams(json, &me) {
            // What's on offer, without its addresses' paths or keys.
            let summary: Vec<String> = all
                .iter()
                .map(|s| {
                    let host = s
                        .urls
                        .first()
                        .and_then(|u| url::Url::parse(u).ok())
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_default();
                    format!(
                        "{} primary={} host={} token={}",
                        s.delivery_pipeline_type,
                        s.is_primary,
                        host,
                        !s.key_authorization_token.is_empty()
                    )
                })
                .collect();
            tracing::info!(?summary, "town hall streams");
            let c = super::live_stream::choose_as_teams(&all);
            if self.stream.as_ref() != Some(&c) {
                tracing::info!(player = %c.player_type, has_url = c.url().is_some(), "town hall stream offered");
                self.stream = Some(c);
                changed = true;
            }
        }
        changed
    }

    /// The meeting as a town hall or webinar (its live state, green room,
    /// attendee view), as last reported.
    pub fn event(&self) -> super::live_event::LiveEvent {
        self.event.clone()
    }

    /// Note a conversation update's event facts; true when they changed.
    pub fn apply_event(&mut self, json: &serde_json::Value) -> bool {
        // The production layout comes on its own updates too; an update
        // without it keeps the last one (Teams keeps meetingLayoutDetails).
        let layout = super::live_event::production_layout(json);
        if let Some(l) = &layout {
            let raw = [
                "/body/layoutDetails",
                "/layoutDetails",
                "/body/conversationUpdate/layoutDetails",
            ]
            .iter()
            .find_map(|p| json.pointer(p))
            .map(|v| v.to_string().chars().take(3000).collect::<String>())
            .unwrap_or_default();
            tracing::info!(kind = %l.kind, seq = l.sequence, %raw, sources = ?l.participants.iter().map(|p| format!("{}:{}", p.participant_id, p.modality)).collect::<Vec<_>>(), "event production layout");
            if let Some(n) = json
                .pointer("/body/layoutDetails/sequenceNumber")
                .or_else(|| json.pointer("/layoutDetails/sequenceNumber"))
                .and_then(|v| v.as_u64())
            {
                self.layout_seq = self.layout_seq.max(n);
            }
        }
        let parsed = super::live_event::live_event(json).map(|mut e| {
            if layout.is_none() {
                e.layout = self.event.layout.clone();
            }
            if !super::live_event::names_breakout_managers(json) {
                e.breakout_managers = self.event.breakout_managers.clone();
            }
            if e.conversation_start.is_empty() {
                e.conversation_start = self.event.conversation_start.clone();
            }
            e
        });
        // An update without the meeting's capability still carries a new
        // layout, start time or breakout managers on its own.
        let parsed = parsed.or_else(|| {
            let start = super::live_event::conversation_start(json);
            let managers = super::live_event::breakout_managers(json);
            if layout.is_none() && start.is_none() && managers.is_none() {
                return None;
            }
            Some(super::live_event::LiveEvent {
                layout: layout.unwrap_or_else(|| self.event.layout.clone()),
                conversation_start: start.unwrap_or_else(|| self.event.conversation_start.clone()),
                breakout_managers: managers.unwrap_or_else(|| self.event.breakout_managers.clone()),
                ..self.event.clone()
            })
        });
        match parsed {
            Some(e) if e != self.event => {
                tracing::info!(phase = %e.phase, seq = e.seq, town_hall = e.town_hall, "event live state");
                self.event = e;
                true
            }
            _ => false,
        }
    }

    /// The curtain Teams shows while the event starts (`live`) or ends
    /// for attendees: a user-level "ufd" state; its state id.
    pub async fn publish_curtain(&mut self, live: bool) -> Result<Option<String>> {
        self.publish_curtain_op(live).run(self).await
    }

    /// [`Self::publish_curtain`] as an operation.
    pub fn publish_curtain_op(&mut self, live: bool) -> Op<Self, Option<String>> {
        let Some(link) = self.state_links.0.clone() else {
            return Op::fail(anyhow::anyhow!("This meeting can't start for attendees"));
        };
        self.state_seq += 1;
        let body = serde_json::json!({
            "from": self.me.0,
            "publishedState": super::live_event::curtain_state(live, &self.call_id, self.state_seq),
        });
        let net = self.net();
        Op::request(async move {
            let reply = net.post(&link, &body, "Stage curtain").await?;
            Ok(published_state_id(&reply))
        })
    }

    /// Remove a state we published (the curtain).
    pub async fn remove_own_state(&mut self, state_id: &str) -> Result<()> {
        self.remove_own_state_op(state_id).run(self).await
    }

    /// [`Self::remove_own_state`] as an operation.
    pub fn remove_own_state_op(&mut self, state_id: &str) -> Op<Self, ()> {
        let link = self.state_links.1.clone();
        if link.is_some() {
            self.state_seq += 1;
        }
        let body = serde_json::json!({ "from": self.me.0, "sequenceNumber": self.state_seq, "scope": "specified", "stateIds": [state_id] });
        self.state_request(
            link,
            "This meeting can't remove states",
            body,
            "Remove state",
        )
    }

    /// Send live ("On with preview"): put these sources on the live
    /// screen (Teams' setMeetingLayout with the production layout and the
    /// next layout sequence number, as its production studio counts them).
    pub async fn set_meeting_layout(
        &mut self,
        sources: &[super::live_event::LayoutSource],
    ) -> Result<()> {
        self.set_meeting_layout_op(sources).run(self).await
    }

    /// [`Self::set_meeting_layout`] as an operation (layouts keep their
    /// order and sequence numbers).
    pub fn set_meeting_layout_op(
        &mut self,
        sources: &[super::live_event::LayoutSource],
    ) -> Op<Self, ()> {
        let Some(link) = self.layout_link.clone() else {
            return Op::fail(anyhow::anyhow!("This meeting can't send a layout live"));
        };
        let status = signaling::trouter_callback(
            &self.callbacks.0,
            &self.callbacks.1,
            "conversation/setMeetingLayoutStatus/",
        );
        let op = uuid::Uuid::new_v4().to_string();
        let from = super::meeting_options::state_from(&self.me.0);
        self.layout_seq = self.layout_seq.max(self.event.layout.sequence);
        let seq = self.layout_seq;
        self.layout_seq += 1;
        // Teams names your own source by this call's endpoint (Ue: the
        // call's participantId and endpointId).
        let me_id = self.me.0["id"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let sources: Vec<super::live_event::LayoutSource> = sources
            .iter()
            .cloned()
            .map(|mut s| {
                if s.id.eq_ignore_ascii_case(&me_id) {
                    s.participant_id = self.me.0["participantId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string();
                    s.endpoint_id = self.me.0["endpointId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string();
                }
                s
            })
            .collect();
        let body = super::live_event::set_layout_body(
            &from,
            &format!("{}_Preview", self.call_id),
            &sources,
            seq,
            &status,
            &op,
        );
        tracing::info!(seq, sources = sources.len(), body = %body, "send live: setting the meeting layout");
        self.state_request(Some(link), "", body, "Meeting layout")
    }

    /// Start (`live`) or end the event for attendees: Teams'
    /// updateMeetingLiveState with the live state's sequence number.
    pub async fn update_live_state(&mut self, live: bool) -> Result<()> {
        self.update_live_state_op(live).run(self).await
    }

    /// [`Self::update_live_state`] as an operation.
    pub fn update_live_state_op(&mut self, live: bool) -> Op<Self, ()> {
        self.live_phase_op(if live { "live" } else { "ended" })
    }

    /// Teams' Restart event (an event's organizer, from Leave ▾): the
    /// live state to "restarting"; attendees rejoin as if for the first
    /// time.
    pub fn restart_event_op(&mut self) -> Op<Self, ()> {
        self.live_phase_op(super::live_event::RESTARTING)
    }

    /// updateMeetingLiveState to `phase`.
    fn live_phase_op(&mut self, phase: &str) -> Op<Self, ()> {
        let status = signaling::trouter_callback(
            &self.callbacks.0,
            &self.callbacks.1,
            "conversation/updateMeetingLiveStateStatus/",
        );
        let op = uuid::Uuid::new_v4().to_string();
        let from = super::meeting_options::state_from(&self.me.0);
        let body = super::live_event::live_state_body(&from, phase, self.event.seq, &status, &op);
        let link = self.live_state_link.clone();
        if link.is_some() {
            tracing::info!(phase, seq = self.event.seq, "event live state: updating");
        }
        self.state_request(
            link,
            "This meeting has no green room",
            body,
            "Meeting live state",
        )
    }

    /// A conversation update's Interpreter state; whether it changed.
    pub fn apply_interpretation(&mut self, json: &serde_json::Value) -> bool {
        match super::ai_interpreter::meeting_state(json) {
            Some(s) if s != self.interpretation => {
                self.interpretation = s;
                true
            }
            _ => false,
        }
    }

    pub fn interpretation(&self) -> &super::ai_interpreter::MeetingState {
        &self.interpretation
    }

    pub fn apply_capability(&mut self, json: &serde_json::Value) -> bool {
        // (An update that leaves Hide attendee names out keeps it.)
        match super::meeting_options::meeting_capability_after(json, &self.capability) {
            Some(c) if c != self.capability => {
                self.capability = c;
                true
            }
            _ => false,
        }
    }

    /// Change meeting settings (Teams' updateMeetingSettings): Lock the
    /// meeting `{"lockMeeting": true}`, attendee restrictions
    /// `{"attendeeRestrictions": bits}`.
    pub async fn update_meeting_settings(&mut self, settings: serde_json::Value) -> Result<()> {
        self.update_meeting_settings_op(settings).run(self).await
    }

    /// [`Self::update_meeting_settings`] as an operation.
    pub fn update_meeting_settings_op(&mut self, settings: serde_json::Value) -> Op<Self, ()> {
        let Some(link) = self.settings_link.clone() else {
            return Op::fail(anyhow::anyhow!("This meeting can't change its settings"));
        };
        self.state_seq += 1;
        let body = super::meeting_options::settings_body(&self.me.0, settings, self.state_seq);
        let net = self.net();
        // Teams' calling stack PUTs this one.
        Op::request(async move {
            net.put(&link, &body, "Meeting settings").await?;
            Ok(())
        })
    }

    /// Teams' Interpreter: turn it on for the meeting, or off for everyone
    /// (the organizer's Turn off for all).
    pub async fn set_ai_interpretation(&mut self, on: bool) -> Result<()> {
        self.set_ai_interpretation_op(on).run(self).await
    }

    /// [`Self::set_ai_interpretation`] as an operation.
    pub fn set_ai_interpretation_op(&mut self, on: bool) -> Op<Self, ()> {
        self.update_meeting_settings_op(super::ai_interpreter::settings(on))
    }

    /// Teams' consecutive interpretation: on for everyone in two languages.
    pub async fn set_ai_interpretation_turn_by_turn(
        &mut self,
        first: &str,
        second: &str,
    ) -> Result<()> {
        self.set_ai_interpretation_turn_by_turn_op(first, second)
            .run(self)
            .await
    }

    /// [`Self::set_ai_interpretation_turn_by_turn`] as an operation.
    pub fn set_ai_interpretation_turn_by_turn_op(
        &mut self,
        first: &str,
        second: &str,
    ) -> Op<Self, ()> {
        self.update_meeting_settings_op(super::ai_interpreter::turn_by_turn_settings(first, second))
    }

    /// Listen to a language's interpretation: join its meeting group
    /// (Teams' joinMeetingGroup), retrying as Teams does on 404/6011 and
    /// 500/5406 (6 times, 1.5 s apart). Returns the operation id; the
    /// result comes back as a joinMeetingGroupStatus event.
    pub fn join_meeting_group_request(&self, label: &str) -> Request<String> {
        let link = self
            .group_links
            .0
            .clone()
            .context("This meeting has no language groups");
        let op = uuid::Uuid::new_v4().to_string();
        let status = signaling::trouter_callback(
            &self.callbacks.0,
            &self.callbacks.1,
            "conversation/joinMeetingGroupStatus/",
        );
        let body = super::ai_interpreter::join_group_body(&self.me.0, label, &status, &op);
        let (net, label) = (self.net(), label.to_string());
        Box::pin(async move {
            let link = link?;
            let mut tries = 0;
            loop {
                match net.post(&link, &body, "Join meeting group").await {
                    Ok(_) => break,
                    Err(e) => {
                        let t = format!("{e:#}");
                        let again = (t.contains("404") && t.contains("6011"))
                            || (t.contains("500") && t.contains("5406"));
                        if !again || tries >= 6 {
                            return Err(e);
                        }
                        tries += 1;
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    }
                }
            }
            tracing::info!(%label, %op, "joined the meeting group");
            Ok(op)
        })
    }

    /// Stop listening to the interpretation: leave the language group.
    pub fn leave_meeting_group_request(&self, group: &str) -> Request<()> {
        let link = self
            .group_links
            .1
            .clone()
            .context("This meeting has no language groups");
        let op = uuid::Uuid::new_v4().to_string();
        let status = signaling::trouter_callback(
            &self.callbacks.0,
            &self.callbacks.1,
            "conversation/leaveMeetingGroupStatus/",
        );
        let body = super::ai_interpreter::leave_group_body(&self.me.0, group, &status, &op);
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Leave meeting group").await?;
            Ok(())
        })
    }

    /// Our AI voice choice for Interpreter (Teams' aiVoiceConsent
    /// participant property, scope self).
    pub async fn set_ai_voice_consent(&mut self, value: &str) -> Result<()> {
        self.set_ai_voice_consent_op(value).run(self).await
    }

    /// [`Self::set_ai_voice_consent`] as an operation.
    pub fn set_ai_voice_consent_op(&mut self, value: &str) -> Op<Self, ()> {
        let Some(link) = self.properties_link.clone() else {
            return Op::fail(anyhow::anyhow!("This meeting can't update participants"));
        };
        self.state_seq += 1;
        let op = uuid::Uuid::new_v4().to_string();
        let from = serde_json::json!({
            "id": self.me.0["id"],
            "endpointId": self.me.0["endpointId"],
            "participantId": self.me.0["participantId"],
        });
        let body = serde_json::json!({
            "from": from.clone(),
            "to": [{ "id": from["id"], "propertyBag": super::ai_interpreter::voice_consent_property(value, self.state_seq) }],
            "scope": "self",
            "links": { "updateParticipantPropertiesStatus": signaling::trouter_callback(&self.callbacks.0, &self.callbacks.1, "conversation/updateParticipantPropertiesStatus/") },
            "operationId": op,
        });
        self.state_request(Some(link), "", body, "AI voice consent")
    }

    /// Our MRI and endpoint id (for finding ourselves in the roster).
    pub fn my_endpoint(&self) -> (String, String) {
        (
            self.me.0["id"].as_str().unwrap_or_default().to_string(),
            self.me.0["endpointId"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    }

    /// Clear a state for everyone (Teams' removeState, scope "all"): Lower
    /// all hands ("raiseHands"), Stop all spotlights ("spotlight").
    pub async fn remove_state_for_everyone(&mut self, state_type: &str) -> Result<()> {
        self.remove_state_for_everyone_op(state_type)
            .run(self)
            .await
    }

    /// [`Self::remove_state_for_everyone`] as an operation.
    pub fn remove_state_for_everyone_op(&mut self, state_type: &str) -> Op<Self, ()> {
        let link = self.state_links.1.clone();
        if link.is_some() {
            self.state_seq += 1;
        }
        let body = super::meeting_options::remove_state_for_everyone_body(
            &self.me.0,
            state_type,
            self.state_seq,
        );
        self.state_request(
            link,
            "This meeting can't clear states",
            body,
            "Remove state for everyone",
        )
    }

    /// Teams' "Leave on all my devices": remove our other devices from the
    /// call (removeParticipant, scope "all" with this endpoint), then leave.
    pub fn remove_my_other_devices_request(&self) -> Request<()> {
        let link = self
            .remove_link
            .clone()
            .context("This call can't remove devices");
        let cb = self.callback_fn();
        let body = serde_json::json!({
            "participants": {
                "from": self.me.0,
                "scope": "all",
                "toEndpoints": [{ "id": self.me.0["id"], "endpointId": self.me.0["endpointId"] }],
            },
            "links": {
                "removeParticipantSuccess": cb("conversation/removeParticipantSuccess/"),
                "removeParticipantFailure": cb("conversation/removeParticipantFailure/"),
            },
        });
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Remove my other devices").await?;
            Ok(())
        })
    }

    /// Admit everyone waiting (Teams' admitAll link).
    pub fn admit_all_request(&self) -> Request<()> {
        let link = self
            .admit_links
            .1
            .clone()
            .context("This meeting has no lobby to admit from");
        let op = uuid::Uuid::new_v4().to_string();
        let body = serde_json::json!({
            "participants": { "from": self.me.0 },
            "links": { "admitAllStatus": signaling::trouter_callback(&self.callbacks.0, &self.callbacks.1, "conversation/admitAllStatus/") },
            "operationId": op,
            "debugContent": { "causeId": op },
        });
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Admit all").await?;
            Ok(())
        })
    }

    /// Our raised hand's state id, learned from the roster when the
    /// publish reply didn't carry it.
    /// Record each remote person's merge leg from a roster event, so a
    /// later merge can move them silently ([`roster_legs`]).
    pub fn note_roster_legs(&mut self, json: &str) {
        for (mri, leg) in roster_legs(json) {
            self.remote_legs.insert(mri, leg);
        }
    }

    /// The merge leg last seen for `mri` (an `8:orgid:` MRI).
    pub fn remote_leg(&self, mri: &str) -> Option<serde_json::Value> {
        self.remote_legs.get(&mri.to_ascii_lowercase()).cloned()
    }

    pub fn note_hand(&mut self, id: Option<String>) {
        if self.hand.is_none() {
            self.hand = id;
        }
    }

    /// Transfer the call to `target` (an `8:orgid:` MRI), as `how` says.
    pub fn transfer_request(
        &self,
        target: &str,
        how: &super::incoming::TransferHow,
    ) -> Request<()> {
        let link = self
            .transfer_link
            .clone()
            .context("This call can't be transferred");
        let mut details = self.me.0.clone();
        if let Some(o) = details.as_object_mut() {
            o.remove("displayName");
        }
        let (net, cb) = (self.net(), self.callback_fn());
        let (target, how) = (target.to_string(), how.clone());
        Box::pin(async move {
            super::incoming::request_transfer(
                &net.http, &net.token, &link?, &target, details, cb, &how,
            )
            .await
        })
    }

    /// Park the call (Teams' Park Call); the pickup code comes on
    /// `call/transferCompletion`.
    pub fn park_request(&self) -> Request<()> {
        let link = self
            .transfer_link
            .clone()
            .context("This call can't be parked");
        let mut details = self.me.0.clone();
        if let Some(o) = details.as_object_mut() {
            o.remove("displayName");
        }
        let me = details
            .get("id")
            .and_then(|i| i.as_str())
            .unwrap_or_default()
            .to_string();
        let (net, cb) = (self.net(), self.callback_fn());
        Box::pin(async move {
            super::incoming::request_park(&net.http, &net.token, &link?, &me, details, cb).await
        })
    }

    /// Where a transfer that replaces this call points (the callee's
    /// acceptance `links.replace`): what a consult then transfer names.
    pub fn replace_link(&self) -> Option<&str> {
        self.replace_link.as_deref()
    }

    /// Put the call on hold, or resume it (our media only).
    pub fn set_held(&self, held: bool) {
        if let Some(m) = &self.media {
            m.set_held(held);
        }
    }

    /// Whether our media is held (nothing sent or played).
    pub fn is_held(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_held())
    }

    /// Take the call's audio away, or bring it back (our media only): see
    /// [`WebRtcAudioSession::set_no_audio`]. Holds and
    /// resumes leave it as it is.
    pub fn set_no_audio(&self, no_audio: bool) {
        if let Some(m) = &self.media {
            m.set_no_audio(no_audio);
        }
    }

    /// Whether the call is without audio (nothing of the mic sent, nothing
    /// played, held or not).
    pub fn is_no_audio(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_no_audio())
    }

    /// Whether the call's audio is on, as the call window shows it: it
    /// has audio media and isn't without audio.
    pub fn audio_on(&self) -> bool {
        self.has_audio() && !self.is_no_audio()
    }

    /// The call is the one shown again (back from a breakout room, from a
    /// move that failed, from a held call's place): its mute and its audio
    /// as the window shows them (the choices made last; None, not known:
    /// left as they are), set in that order before it's resumed (`resume`)
    /// so not one frame goes out or is played the other way. (Unmuting
    /// here is the caller's to allow: a mute by the meeting, the recording
    /// consent.)
    pub fn shown_again(&self, muted: Option<bool>, audio_on: Option<bool>, resume: bool) {
        if let Some(m) = muted {
            self.set_muted(m);
        }
        if let Some(on) = audio_on {
            self.set_no_audio(!on);
        }
        if resume {
            self.set_held(false);
        }
    }

    /// Another session takes over the call's echo canceller (this call is
    /// dropped while another one runs): ending this one leaves it alone.
    pub fn supersede_media(&self) {
        if let Some(m) = &self.media {
            m.supersede();
        }
    }

    pub fn can_dtmf(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.can_dtmf())
    }

    /// The call is end-to-end encrypted (both sides asked for it).
    pub fn is_e2ee(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_e2ee())
    }

    /// Teams' verification numbers when the call is end-to-end encrypted.
    pub fn e2ee_numbers(&self) -> Vec<String> {
        self.media
            .as_ref()
            .map(|m| m.e2ee_numbers())
            .unwrap_or_default()
    }

    /// The call negotiated video we can send (camera button usable).
    /// In a meeting or group call: show these cameras (roster
    /// `main-video` sourceIds, most wanted first). Returns sourceId ->
    /// frame key for each that has a receive slot.
    pub fn show_videos(&self, sources: &[(i64, u32)]) -> std::collections::HashMap<i64, String> {
        self.media
            .as_ref()
            .map(|m| m.show_videos(sources))
            .unwrap_or_default()
    }

    /// In a meeting or group call: receive this presenter's screen, or stop.
    pub fn show_share(&self, source: Option<i64>) {
        if let Some(m) = &self.media {
            m.show_share(source);
        }
    }

    /// Send what we typed for real-time text since the last; false when
    /// the call has no meeting data channel.
    pub fn send_real_time_text(&self, text: &str) -> bool {
        self.media
            .as_ref()
            .is_some_and(|m| m.send_real_time_text(text))
    }

    /// Sign language mode: whether we are signing; false when the call
    /// has no meeting data channel.
    pub fn send_sign_language(&self, detected: bool, duration_ms: u64) -> bool {
        self.media
            .as_ref()
            .is_some_and(|m| m.send_sign_language(detected, duration_ms))
    }

    /// Our data source id in the meeting (whose real-time text is ours).
    pub fn data_source_id(&self) -> Option<u32> {
        self.media.as_ref().and_then(|m| m.data_source_id())
    }

    /// Give / take control of a shared screen; false when the call has no
    /// meeting data channel.
    pub fn screen_control(&self, c: super::meeting_media::ControlCommand) -> bool {
        self.media.as_ref().is_some_and(|m| m.screen_control(c))
    }

    /// The processor asks for one of our streams (controlVideoStreaming).
    pub fn control_video(&self, source_id: i64, fmt_params: &str) {
        if let Some(m) = &self.media {
            m.control_video(source_id, fmt_params);
        }
    }

    /// Whether this call's camera and screen go on and off by media
    /// descriptions (a meeting's or group call's media processor), not
    /// re-offers.
    pub fn describes_media(&self) -> bool {
        self.media_descriptions.is_some()
    }

    /// In a meeting: tell the conversation what our camera and sharing
    /// lines now do, as Teams posts UpdateMediaDescriptions when they
    /// change (the roster then shows our camera, so others ask for it).
    pub fn describe_media_request(&self, camera: bool, sharing: bool) -> Request<()> {
        let Some((link, seq)) = &self.media_descriptions else {
            return Box::pin(std::future::ready(Ok(())));
        };
        let request_id = seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let tag = self.tags.tag(&self.call_id, camera, sharing);
        // The processor's mids for our lines (its own after it moved the
        // call to itself).
        use super::meeting_media::{CAMERA_MID, SHARE_MID};
        let mids = match &self.media {
            Some(m) => (m.wire_mid(CAMERA_MID), m.wire_mid(SHARE_MID)),
            None => (CAMERA_MID.to_string(), SHARE_MID.to_string()),
        };
        let body = media_descriptions_body(
            camera,
            sharing,
            tag.as_deref(),
            request_id,
            (&mids.0, &mids.1),
        );
        let (net, link, leg_move) = (self.net(), link.clone(), self.leg_move.clone());
        // The leg it goes to: if the call moves to another leg while it's
        // out, the new leg is described as the move finishes, so the old
        // leg's failure is no longer this media's.
        let leg = leg_move.moves();
        Box::pin(async move {
            match net.post(&link, &body, "Media descriptions").await {
                // Just let in from the lobby: the service may already have
                // ended the leg it's moving us from ("Call is ended", 406)
                // while the new leg's links are on their way. The
                // description goes there once they come.
                Err(e) if leg_move.defer() => {
                    tracing::info!(
                        "media descriptions wait for the moved call leg: {}",
                        e.to_string().chars().take(160).collect::<String>()
                    );
                    Ok(())
                }
                Err(e) if leg_move.moves() != leg => {
                    tracing::info!(
                        "media descriptions: the old call leg's answer, after the move: {}",
                        e.to_string().chars().take(160).collect::<String>()
                    );
                    Ok(())
                }
                r => r.map(|_| ()),
            }
        })
    }

    pub fn can_send_video(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.can_send_video())
    }

    /// We can share our screen in this call (Share usable).
    pub fn can_share(&self) -> bool {
        self.share_blocker().is_none()
    }

    /// Why we can't share our screen in this call (`None`: we can).
    pub fn share_blocker(&self) -> Option<&'static str> {
        if self.renegotiation_link.is_none() {
            return Some("no mediaRenegotiation link");
        }
        match &self.media {
            None => Some("no WebRTC media"),
            Some(m) => m.share_blocker(),
        }
    }

    /// Whether we can change our media with re-offers (camera, screen).
    pub fn can_reoffer(&self) -> bool {
        self.renegotiation_link.is_some() && self.media.is_some()
    }

    /// Offer a change to what we send (camera or screen on or off); the
    /// answer comes back as a `call/mediaAnswer/` event for
    /// [`Self::take_reoffer_answer`].
    pub async fn offer_media(&mut self, change: super::webrtc_audio::Reoffer) -> Result<()> {
        self.offer_media_op(change).run(self).await
    }

    /// [`Self::offer_media`] as an operation: the re-offer is made now and
    /// sent without the call; a failed send takes it back.
    pub fn offer_media_op(&mut self, change: super::webrtc_audio::Reoffer) -> Op<Self, ()> {
        let Some(link) = self.renegotiation_link.clone() else {
            return Op::fail(anyhow::anyhow!("This call can't renegotiate media"));
        };
        let Some(m) = self.media.as_ref() else {
            return Op::fail(anyhow::anyhow!("No media to change"));
        };
        let sdp = match m.reoffer(change) {
            Ok(sdp) => sdp,
            Err(e) => return Op::fail(e),
        };
        let (camera, share) = m.negotiated_after(change);
        super::incoming::debug_dump("sdp-reoffer-ours", &sdp);
        let (net, cb, me) = (self.net(), self.callback_fn(), self.me.0.clone());
        let content_type = m.offer_content_type();
        Op::new(
            async move {
                super::incoming::request_reoffer(
                    &net.http,
                    &net.token,
                    &link,
                    me,
                    cb,
                    &sdp,
                    super::incoming::share_modalities(share, camera),
                    &content_type,
                )
                .await
            },
            |call: &mut Self, sent| {
                if sent.is_err() {
                    call.cancel_reoffer();
                }
                sent
            },
        )
    }

    /// Whether a re-offer of ours is waiting for its answer.
    pub fn reoffer_pending(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.reoffer_pending())
    }

    /// Whether the meeting sends each speaker's own audio (x-much2).
    pub fn unmixed(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.unmixed())
    }

    /// Whether spatial audio wants the other way than what's negotiated
    /// (Teams renegotiates its audio codec when spatial audio is turned on
    /// or off mid-meeting): the change to re-offer, if any.
    pub fn unmixed_change(&self) -> Option<super::webrtc_audio::Reoffer> {
        let m = self.media.as_ref()?;
        if !m.is_meeting() || self.renegotiation_link.is_none() {
            return None;
        }
        let want = super::spatial::wants_unmixed();
        (want != m.unmixed()).then_some(super::webrtc_audio::Reoffer::Unmixed(want))
    }

    /// The answer to our re-offer: what it was for, and whether it was
    /// taken.
    pub fn take_reoffer_answer(
        &mut self,
        answer: &str,
    ) -> Result<(super::webrtc_audio::Reoffer, bool)> {
        super::incoming::debug_dump("sdp-reanswer-theirs", answer);
        self.media
            .as_ref()
            .context("No media to change")?
            .take_reoffer_answer(answer)
    }

    /// Acknowledge the answer to our re-offer, as Teams does.
    pub fn acknowledge_answer_request(&self, link: &str) -> Request<()> {
        let (net, link) = (self.net(), link.to_string());
        Box::pin(async move {
            net.post(&link, &serde_json::Value::Null, "Media acknowledgement")
                .await?;
            Ok(())
        })
    }

    /// The other side refused our re-offer (or it wasn't sent): what it
    /// was for.
    pub fn cancel_reoffer(&self) -> Option<super::webrtc_audio::Reoffer> {
        self.media.as_ref().and_then(|w| w.cancel_reoffer())
    }

    /// Our re-offer waiting for its answer: its token and what it changes.
    pub fn pending_reoffer(&self) -> Option<(u64, super::webrtc_audio::Reoffer)> {
        self.media.as_ref().and_then(|w| w.pending_reoffer())
    }

    /// No answer came to our re-offer `token` in time: dropped as
    /// refused (what it was for), unless answered or replaced meanwhile.
    pub fn expire_reoffer(&self, token: u64) -> Option<super::webrtc_audio::Reoffer> {
        self.media.as_ref().and_then(|w| w.expire_reoffer(token))
    }

    /// The other side refused our re-offer for glare: it goes again once
    /// theirs is answered.
    pub fn note_glare(&self, change: super::webrtc_audio::Reoffer) {
        if let Some(w) = self.media.as_ref() {
            w.note_glare(change);
        }
    }

    /// Whether a re-offer of ours dropped by glare waits to go again.
    pub fn glare_waiting(&self) -> bool {
        self.media.as_ref().is_some_and(|w| w.glare_waiting())
    }

    /// Our re-offer dropped by glare: `(change, true)` to send it again now,
    /// `(change, false)` once given up.
    pub fn take_glare_resend(&self) -> Option<(super::webrtc_audio::Reoffer, bool)> {
        self.media.as_ref().and_then(|w| w.take_glare_resend())
    }

    /// Start sending a screen capture.
    #[cfg(feature = "screencast")]
    pub fn start_share(
        &mut self,
        capture: super::screencast::ScreenCapture,
        frames: std::sync::mpsc::Receiver<super::camera::YuvFrame>,
    ) -> Result<()> {
        self.media
            .as_mut()
            .context("No media to share on")?
            .start_share(capture, frames)
    }

    /// Stop sending our screen.
    pub fn stop_share(&mut self) {
        if let Some(m) = self.media.as_mut() {
            m.stop_share();
        }
    }

    /// Whether we're sending our screen.
    /// Our camera is sending.
    pub fn camera_on(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.camera_on())
    }

    pub fn is_sharing(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_sharing())
    }

    /// Whether our shared screen went away by itself.
    pub fn share_ended(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.share_ended())
    }

    /// Teams' network strength for this call (Good while there's no media).
    pub fn network_strength(&self) -> super::network_quality::Strength {
        self.media
            .as_ref()
            .map_or(super::network_quality::Strength::Good, |m| {
                m.network_strength()
            })
    }

    /// Turn the camera on or off.
    pub fn set_camera(&mut self, on: bool, device: Option<String>) -> Result<()> {
        self.media
            .as_mut()
            .context("No video in this call")?
            .set_camera(on, device)
    }

    /// Send a dial-pad key as a tone.
    pub fn send_dtmf(&self, key: char) -> Result<()> {
        self.media
            .as_ref()
            .context("No audio in this call")?
            .send_dtmf(key)
    }

    /// Answer the other side's re-offer (hold, resume, camera); returns
    /// whether it now has us on hold.
    pub async fn answer_renegotiation(&mut self, event: &serde_json::Value) -> Result<bool> {
        self.answer_renegotiation_op(event).run(self).await
    }

    /// How long the answer to this re-offer waits
    /// ([`super::incoming::reoffer_hold`]).
    pub fn reoffer_hold(&self, event: &serde_json::Value) -> std::time::Duration {
        super::incoming::reoffer_hold(&self.media, event)
    }

    /// The net, when the camera should go off now
    /// ([`super::webrtc_audio::WebRtcAudioSession::reoffer_net_due`]).
    pub fn reoffer_net_due(&self) -> Option<super::reoffer_pace::NetDue> {
        self.media.as_ref().and_then(|s| s.reoffer_net_due())
    }

    /// [`Self::answer_renegotiation`] as an operation: the answer is sent,
    /// and a new offer's media session connects, without the call.
    pub fn answer_renegotiation_op(&mut self, event: &serde_json::Value) -> Op<Self, bool> {
        let cb = self.callback_fn();
        let controller = serde_json::json!({
            "controlVideoStreaming": cb("call/controlVideoStreaming/"),
            "csrcInfo": cb("call/csrcInfo/"),
        });
        super::incoming::answer_renegotiation_op(
            &self.http,
            &self.skype_token(),
            &self.media,
            Some(self.me.clone()),
            Some(controller),
            event,
        )
        .map_call(Self::media_mut)
    }

    pub fn is_held_by_peer(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_held_by_peer())
    }

    pub async fn stats(&self) -> Option<WebRtcStats> {
        match &self.media {
            Some(m) => Some(m.stats().await),
            None => None,
        }
    }

    /// Send a meeting reaction ("like", "heart", "applause", "laugh",
    /// "surprised"): Teams' proxied Reaction message to everyone, with
    /// your skin tone for the reactions that take one (0: default).
    pub fn send_reaction_request(&self, name: &str, skin_tone: u8) -> Request<()> {
        let link = self
            .message_link
            .clone()
            .context("This meeting doesn't take reactions");
        let body = reaction_body(
            &self.me.0,
            name,
            &uuid::Uuid::new_v4().to_string(),
            &uuid::Uuid::new_v4().to_string(),
            skin_tone,
        );
        let net = self.net();
        Box::pin(async move {
            net.post(&link?, &body, "Reaction").await?;
            Ok(())
        })
    }

    /// Mute everyone else (Teams' Mute all: MuteAllSync on the
    /// conversation's mute link, scope "all" and no one named). Returns who
    /// the reply says the meeting muted.
    pub fn mute_all_request(&self) -> Request<Vec<String>> {
        self.mute(&[], "Mute all")
    }

    /// The meeting's link to share (Teams' Share invite).
    pub fn invite_url(&self) -> Option<&str> {
        self.invite_url.as_deref()
    }

    /// End the meeting for everyone (Teams' End meeting: a DELETE of the
    /// conversation controller saying ConversationEndForAllInitiated), then
    /// stop our media.
    pub async fn end_for_everyone(mut self) -> Result<()> {
        let url = self
            .controller
            .clone()
            .context("This call can't be ended for everyone")?;
        if !super::incoming::is_service_link(&url) {
            bail!("End meeting: not a Teams service link");
        }
        let resp = self
            .http
            .delete(&url)
            .header("X-Skypetoken", &self.skype_token())
            .json(&end_for_all_body(&self.me.0))
            .send()
            .await
            .context("End meeting failed to send")?;
        let status = resp.status();
        self.media = None;
        if !status.is_success() {
            bail!("End meeting failed: HTTP {status}");
        }
        tracing::info!("End meeting: HTTP {status}");
        Ok(())
    }

    /// Stop our media (nothing sent or played) and keep the leg: moving to
    /// another meeting, Teams leaves this one only once the next connects.
    pub fn stop_media(&mut self) {
        self.media = None;
    }

    /// Stop media and end the call for both sides.
    pub async fn hang_up(mut self) -> Result<()> {
        self.media = None;
        // A stream's watcher has no call leg: Teams leaves the conversation.
        if self.streaming && self.leave_link.is_some() {
            return self.leave().await;
        }
        // The leg and end links come in the callee's answer; our Skype
        // token goes only to Teams' services.
        let service = |l: &&String| super::incoming::is_service_link(l);
        if let Some(leg) = self.call_leg.as_ref().filter(service) {
            let body = serde_json::json!({
                "callEnd": { "code": 0, "subCode": 0, "phrase": "CallEndReasonLocalUserInitiated" }
            });
            let resp = self
                .http
                .delete(leg)
                .header("X-Skypetoken", &self.skype_token())
                .json(&body)
                .send()
                .await
                .context("Call end failed to send")?;
            if resp.status().is_success() {
                tracing::info!(tag = %self.call_tag, status = %resp.status(), "hung up the call leg");
                return Ok(());
            }
            tracing::info!("callLeg end returned {}, trying end link", resp.status());
        }
        if let Some(url) = self.end_url.as_ref().filter(service).cloned() {
            let sent = self
                .http
                .post(&url)
                .header("X-Skypetoken", &self.skype_token())
                .json(&serde_json::json!({}))
                .send()
                .await;
            match sent {
                Ok(resp) if resp.status().is_success() => return Ok(()),
                Ok(resp) => tracing::info!("call end returned {}, leaving instead", resp.status()),
                Err(e) => tracing::info!("call end failed to send ({e}), leaving instead"),
            }
        }
        // Last: leave the call's conversation (Teams' withdraw), so a call
        // whose answer brought no leg or end link still ends for both sides.
        if self.leave_link.as_ref().filter(service).is_some() {
            tracing::info!(tag = %self.call_tag, "ending the call by leaving its conversation");
            return self.leave().await;
        }
        bail!("No way to end this call")
    }
}

/// The call's requests awaited in place, on a call held throughout (the
/// command line, tests). The desktop takes the `*_request` and `*_op`
/// handles out of its call lock instead (TASK-0490).
impl OutgoingCall {
    pub async fn publish_mute(&self, muted: bool) -> Result<()> {
        self.publish_mute_request(muted).await
    }

    pub async fn lobby(&self) -> Result<Vec<LobbyPerson>> {
        self.lobby_request().await
    }

    pub async fn admit(&self, id: &str, name: &str, not_bot: bool) -> Result<()> {
        self.admit_request(id, name, not_bot).await
    }

    pub async fn screen_sharer_attributes(
        &mut self,
        source: u8,
        size: Option<(u32, u32, u32)>,
    ) -> Result<()> {
        self.screen_sharer_attributes_request(source, size).await
    }

    pub async fn remove(&self, id: &str, name: &str) -> Result<()> {
        self.remove_request(id, name).await
    }

    pub async fn mute_participant(&self, id: &str) -> Result<Vec<String>> {
        self.mute_participant_request(id).await
    }

    pub async fn mute_all(&self) -> Result<Vec<String>> {
        self.mute_all_request().await
    }

    pub async fn set_role(&self, id: &str, role: &str) -> Result<()> {
        self.set_role_request(id, role).await
    }

    pub async fn recorder_command(
        &self,
        command: super::recorder::Command,
        meeting: &super::recorder::Meeting,
    ) -> Result<()> {
        self.recorder_command_request(command, meeting).await
    }

    pub async fn add_recorder(&self, meeting: &super::recorder::Meeting) -> Result<()> {
        self.add_recorder_request(meeting).await
    }

    pub async fn merge_in(&self, thread_id: &str, people: &[MergePerson]) -> Result<()> {
        self.merge_in_request(thread_id, people).await
    }

    pub async fn publish_captions_pref(&self, on: bool) -> Result<()> {
        self.publish_captions_pref_request(on).await
    }

    pub async fn publish_meeting_room(&self, room_mri: &str, room_email: &str) -> Result<()> {
        self.publish_meeting_room_request(room_mri, room_email)
            .await
    }

    pub async fn transcript_history(&self) -> Result<Vec<super::transcript::Entry>> {
        self.transcript_history_request().await
    }

    pub async fn publish_recording_consent(&mut self, agree: bool) -> Result<()> {
        self.publish_recording_consent_op(agree)
            .run(self)
            .await
            .map(|_| ())
    }

    pub async fn publish_meeting_states(
        &self,
        states: serde_json::Value,
        what: &'static str,
    ) -> Result<()> {
        self.publish_meeting_states_request(states, what).await
    }

    pub async fn publish_timer(&self, adhoc: &super::meeting_timer::Timer) -> Result<()> {
        self.publish_timer_request(adhoc).await
    }

    pub async fn publish_agenda(&self, agenda: &super::meeting_timer::Timer) -> Result<()> {
        self.publish_agenda_request(agenda).await
    }

    pub async fn join_meeting_group(&self, label: &str) -> Result<String> {
        self.join_meeting_group_request(label).await
    }

    pub async fn leave_meeting_group(&self, group: &str) -> Result<()> {
        self.leave_meeting_group_request(group).await
    }

    pub async fn remove_my_other_devices(&self) -> Result<()> {
        self.remove_my_other_devices_request().await
    }

    pub async fn admit_all(&self) -> Result<()> {
        self.admit_all_request().await
    }

    pub async fn transfer(&self, target: &str, how: &super::incoming::TransferHow) -> Result<()> {
        self.transfer_request(target, how).await
    }

    pub async fn park(&self) -> Result<()> {
        self.park_request().await
    }

    pub async fn describe_media(&self, camera: bool, sharing: bool) -> Result<()> {
        self.describe_media_request(camera, sharing).await
    }

    pub async fn acknowledge_answer(&self, link: &str) -> Result<()> {
        self.acknowledge_answer_request(link).await
    }

    pub async fn send_reaction(&self, name: &str, skin_tone: u8) -> Result<()> {
        self.send_reaction_request(name, skin_tone).await
    }
}

/// The 1:1 chat id's other member as an MRI: `19:<a>_<b>@unq.gbl.spaces`
/// with `me` = one of the two object ids.
pub fn callee_mri_for_chat(chat_id: &str, my_oid: &str) -> Option<String> {
    let inner = chat_id
        .strip_prefix("19:")?
        .strip_suffix("@unq.gbl.spaces")?;
    let (a, b) = inner.split_once('_')?;
    let other = if a.eq_ignore_ascii_case(my_oid) {
        b
    } else if b.eq_ignore_ascii_case(my_oid) {
        a
    } else {
        return None;
    };
    Some(crate::identity::user_mri(other))
}

/// The 1:1 chat two people share (Teams' `19:<oid>_<oid>@unq.gbl.spaces`,
/// the two object ids in sorted order): where a call to someone is placed.
pub fn one_to_one_chat_id(my_oid: &str, other_oid: &str) -> Option<String> {
    let (a, b) = (my_oid.to_ascii_lowercase(), other_oid.to_ascii_lowercase());
    if uuid::Uuid::parse_str(&a).is_err() || uuid::Uuid::parse_str(&b).is_err() || a == b {
        return None;
    }
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    Some(format!("19:{x}_{y}@unq.gbl.spaces"))
}

/// Someone a merge moves into the call: their MRI, the participant id
/// their new leg gets, and (Teams' `replacementDetails`) the leg of theirs
/// it replaces in the other call when the roster gave its call links:
/// `{replaces: <endpoint callLinks.replacement>, replacementTargetParticipantId}`.
#[derive(Debug, Clone, PartialEq)]
pub struct MergePerson {
    pub id: String,
    pub participant_id: String,
    pub display_name: Option<String>,
    pub replacement: Option<serde_json::Value>,
}

/// Teams' merge request (its `addParticipantsAsync` with ReplaceParticipant
/// for a P2P-into-P2P merge): `{participants: {from, to: [{id,
/// displayName, participantId, replacementDetails}]}, groupContext: null,
/// groupChat: {threadId, messageId: null}, links: {addParticipantSuccess,
/// addParticipantFailure}}`.
pub fn merge_body(
    from: &serde_json::Value,
    thread_id: &str,
    people: &[MergePerson],
    cb: impl Fn(&str) -> String,
) -> serde_json::Value {
    let to: Vec<serde_json::Value> = people
        .iter()
        .map(|p| {
            let mut t = serde_json::json!({ "id": p.id, "participantId": p.participant_id });
            if let Some(n) = &p.display_name {
                t["displayName"] = n.clone().into();
            }
            if let Some(r) = &p.replacement {
                t["replacementDetails"] = r.clone();
            }
            t
        })
        .collect();
    serde_json::json!({
        "participants": { "from": from, "to": to },
        "participantInvitationData": {},
        "groupContext": null,
        "groupChat": { "threadId": thread_id, "messageId": null },
        "links": {
            "addParticipantSuccess": cb("conversation/addParticipantSuccess/"),
            "addParticipantFailure": cb("conversation/addParticipantFailure/"),
        },
    })
}

/// A call's `meetingInfo` organizer and tenant as `oid@tid`, from a join
/// or create answer (`meetingInfo` or `conversationResponse.meetingInfo`).
pub fn meeting_organizer(v: &serde_json::Value) -> Option<String> {
    let mi = ["/meetingInfo", "/conversationResponse/meetingInfo"]
        .iter()
        .find_map(|p| v.pointer(p))?;
    let o = mi.get("organizerId")?.as_str()?;
    let t = mi.get("tenantId")?.as_str()?;
    (!o.is_empty() && !t.is_empty()).then(|| format!("{o}@{t}"))
}

/// Teams' roster invitation (its `addParticipantsAsync` from the people
/// picker, captured from Teams on the web 2026-11-26): `{disableUnmute:
/// false, participants: {from, to: [{id, participantId}]},
/// participantInvitationData: {}, replacementDetails: null, groupContext:
/// null, groupChat: {threadId, messageId: null}, links:
/// {addParticipantSuccess, addParticipantFailure}}`. `to` pairs each MRI
/// with a fresh participant id. A call with a `meetingInfo` (a group
/// chat's call, a meeting) names it, as Teams'
/// `extendParticipantPayloadToAddMeetingInfo` does:
/// `participantInvitationData: {invitationData: {meetingInfo:
/// {organizerId, tenantId}}}` (captured from a group chat's call
/// 2026-11-27); a 1:1 call has none.
/// Note `people` as invited (each once, MRIs in any case); the ones newly
/// noted, to take back if the invitation fails.
pub(crate) fn note_invited(invited: &mut Vec<String>, people: &[String]) -> Vec<String> {
    let mut added = Vec::new();
    for m in people {
        if !invited.iter().any(|i| i.eq_ignore_ascii_case(m)) {
            invited.push(m.clone());
            added.push(m.clone());
        }
    }
    added
}

pub fn invite_body(
    from: &serde_json::Value,
    thread_id: &str,
    to: &[(String, String)],
    meeting_info: Option<(&str, &str)>,
    cb: impl Fn(&str) -> String,
) -> serde_json::Value {
    let to: Vec<serde_json::Value> = to
        .iter()
        .map(|(id, pid)| serde_json::json!({ "id": id, "participantId": pid }))
        .collect();
    let invitation = match meeting_info {
        Some((organizer, tenant)) => serde_json::json!({
            "invitationData": { "meetingInfo": { "organizerId": organizer, "tenantId": tenant } }
        }),
        None => serde_json::json!({}),
    };
    serde_json::json!({
        "disableUnmute": false,
        "participants": { "from": from, "to": to },
        "participantInvitationData": invitation,
        "replacementDetails": null,
        "groupContext": null,
        "groupChat": { "threadId": thread_id, "messageId": null },
        "links": {
            "addParticipantSuccess": cb("conversation/addParticipantSuccess/"),
            "addParticipantFailure": cb("conversation/addParticipantFailure/"),
        },
    })
}

/// Each remote participant's merge leg from a roster event (their
/// `endpointDetails[].callLinks.replacement`), keyed by lowercase MRI:
/// what a silent merge names so the service moves them instead of ringing.
pub fn roster_legs(json: &str) -> Vec<(String, serde_json::Value)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    if !v
        .get("callAgentPath")
        .and_then(|p| p.as_str())
        .is_some_and(|p| p.starts_with("conversation/rosterUpdate"))
    {
        return Vec::new();
    }
    let Some(parts) = v.pointer("/body/participants").and_then(|p| p.as_object()) else {
        return Vec::new();
    };
    parts
        .iter()
        .filter_map(|(mri, p)| {
            // A roster event keys endpoints by id (the parsed form uses
            // `endpointDetails`); each has a participantId and callLinks.
            let ep = p
                .get("endpoints")?
                .as_object()?
                .values()
                .find(|e| e.pointer("/callLinks/replacement").is_some())?;
            let replaces = ep.pointer("/callLinks/replacement")?.as_str()?;
            let leg = ep.get("participantId")?.as_str()?;
            Some((
                mri.to_ascii_lowercase(),
                serde_json::json!({ "replaces": replaces, "replacementTargetParticipantId": leg }),
            ))
        })
        .collect()
}

/// The leg a person has in a call, from a roster participant's
/// `endpointDetails[].callLinks.replacement` (Teams'
/// `setParticipantCallLinks`): what a merge names in `replacementDetails`.
pub fn leg_replacement(participant: &serde_json::Value) -> Option<serde_json::Value> {
    participant
        .get("endpointDetails")?
        .as_array()?
        .iter()
        .find_map(|e| {
            let replaces = e.pointer("/callLinks/replacement")?.as_str()?;
            let leg = e.get("participantId")?.as_str()?;
            Some(serde_json::json!({ "replaces": replaces, "replacementTargetParticipantId": leg }))
        })
}

/// POST `body` to a conversation link with the calling (IC3) token and the
/// headers Teams' calling stack puts on the call's requests (`chain`: its
/// chain id; `migration`: the Skype token migration header too). The
/// reply's status; `what` names a request that couldn't be sent, `failed`
/// one the service refused.
async fn ic3_post(
    http: &reqwest::Client,
    link: &str,
    chain: &str,
    body: &serde_json::Value,
    migration: bool,
    what: &'static str,
    failed: &'static str,
) -> Result<reqwest::StatusCode> {
    let config = Config::load()?;
    let ic3 = super::consumer::calling_token(&config).context("No calling (IC3) token")?;
    super::call_request::dev_delay(what).await;
    let mut req = http
        .post(link)
        .headers(super::consumer::auth_headers(&ic3))
        .header("x-microsoft-skype-chain-id", chain)
        .header(
            "x-microsoft-skype-message-id",
            uuid::Uuid::new_v4().to_string(),
        )
        .header("x-microsoft-skype-client", signaling::SKYPE_CLIENT_HEADER)
        .header("ms-teams-partition", signaling::TEAMS_PARTITION)
        .header("ms-teams-region", signaling::TEAMS_REGION)
        .header("ms-teams-ring", signaling::TEAMS_RING);
    if migration {
        req = req.header("x-ms-migration", "True");
    }
    let resp = req.json(body).send().await.context(what)?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        bail!(
            "{failed} ({status}): {}",
            crate::text::truncate_utf8(&text, 300)
        );
    }
    Ok(status)
}

/// POST JSON to a Teams service link; the JSON reply (Null when empty).
async fn cc_post(
    http: &reqwest::Client,
    skype_token: &str,
    url: &str,
    body: &serde_json::Value,
    what: &str,
) -> Result<serde_json::Value> {
    cc_send(http, reqwest::Method::POST, skype_token, url, body, what).await
}

/// The user's IC3 token for a conversation request. Teams' calling stack
/// signs its conversation requests with it (Skype token migration:
/// `Authorization: Bearer <token>` and `X-MS-Migration: True`; ECS
/// skypeTokenMigrationServiceInfo has Slimcore on CAE tokens for
/// ic3CaeResource https://ic3.teams.office.com), not the Skype token. The
/// call then acts for the user elsewhere: a Meet now's notes link is
/// committed to the collab service on their behalf, which a Skype-token
/// request fails (updateMeetingStates 500, subCode 6176, CollabCommitError
/// CrossTenantRequest; TASK-0212).
/// A personal account has no IC3 token: its requests carry the Skype token
/// (None here), as Teams for personal use's do.
async fn cc_bearer() -> Option<String> {
    let mut config = Config::load().ok()?;
    if super::consumer::is_personal_config(&config) {
        return None;
    }
    if super::consumer::calling_token_stale(&config) {
        crate::auth::oauth::refresh().await.ok()?;
        config = Config::load().ok()?;
    }
    config
        .get_ic3_token()
        .filter(|t| !t.is_expired())
        .map(|t| t.token)
}

/// A conversation request with the given method (Teams PUTs some, such as
/// updateMeetingSettings).
async fn cc_send(
    http: &reqwest::Client,
    method: reqwest::Method,
    skype_token: &str,
    url: &str,
    body: &serde_json::Value,
    what: &str,
) -> Result<serde_json::Value> {
    cc_send_in_call(http, method, skype_token, url, body, what, None).await
}

/// A conversation request; with the call's chain id it carries the headers
/// Teams' calling stack puts on each request of the call (its chain and
/// message ids, client, partition, region and ring, as on the join).
async fn cc_send_in_call(
    http: &reqwest::Client,
    method: reqwest::Method,
    skype_token: &str,
    url: &str,
    body: &serde_json::Value,
    what: &str,
    chain_id: Option<&str>,
) -> Result<serde_json::Value> {
    if !super::incoming::is_service_link(url) {
        bail!("{what}: not a Teams service link");
    }
    super::call_request::dev_delay(what).await;
    let message_id = uuid::Uuid::new_v4().to_string();
    let send = |bearer: Option<String>| {
        let mut req = http.request(method.clone(), url).json(body);
        if let Some(chain) = chain_id {
            req = req
                .header("x-microsoft-skype-chain-id", chain)
                .header("x-microsoft-skype-message-id", &message_id)
                .header("x-microsoft-skype-client", signaling::SKYPE_CLIENT_HEADER)
                .header("Referer", "https://teams.microsoft.com/")
                .header("ms-teams-partition", signaling::TEAMS_PARTITION)
                .header("ms-teams-region", signaling::TEAMS_REGION)
                .header("ms-teams-ring", signaling::TEAMS_RING);
        }
        match bearer {
            Some(t) => req.bearer_auth(t).header("X-MS-Migration", "True"),
            None => req.header("X-Skypetoken", skype_token),
        }
        .send()
    };
    let bearer = cc_bearer().await;
    let signed = bearer.is_some();
    let mut resp = send(bearer)
        .await
        .with_context(|| format!("{what} failed to send"))?;
    // A conversation that doesn't take the user's token yet (Teams asks
    // the service's WWW-Authenticate for the token types it takes): the
    // Skype token.
    if signed && resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        tracing::info!("{what}: the call refused the IC3 token, sending the Skype token");
        resp = send(None)
            .await
            .with_context(|| format!("{what} failed to send"))?;
    }
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        tracing::info!(
            "{what}: HTTP {status}: {}",
            text.chars().take(1500).collect::<String>()
        );
        bail!("{what} failed: HTTP {status}");
    }
    tracing::info!("{what}: HTTP {status}");
    Ok(serde_json::from_str(&text).unwrap_or(serde_json::Value::Null))
}

/// A content session join's reply, applied to the session as it stands
/// now: it was followed from when the join was sent, and updates that came
/// meanwhile are newer than the reply's. A failed join forgets it; one
/// that ended meanwhile is an error.
pub(crate) fn settle_join(
    joined: &mut std::collections::HashMap<String, super::content_sharing::Session>,
    mut session: super::content_sharing::Session,
    reply: Result<String>,
) -> Result<super::content_sharing::Session> {
    let correlation = session.correlation_id.clone();
    let text = match reply {
        Ok(text) => text,
        Err(e) => {
            joined.remove(&correlation);
            return Err(e);
        }
    };
    // The session as registered when the join was sent: if no update came
    // meanwhile, the reply's state is the latest even without a sequence
    // number.
    let (sent_sequence, sent_state) = (session.sequence, session.state.clone());
    joined_session(&mut session, &text);
    let now = joined
        .get_mut(&correlation)
        .context("The content session ended while it was joined")?;
    now.links = session.links;
    let untouched = now.sequence == sent_sequence && now.state == sent_state;
    if untouched || session.sequence > now.sequence {
        now.state = session.state;
        now.sequence = now.sequence.max(session.sequence);
    }
    tracing::info!(%correlation, kind = now.kind(), "content sharing: joined");
    Ok(now.clone())
}

/// What a content session's join answer (`text`) says of it: its links,
/// state and sequence number.
pub(crate) fn joined_session(session: &mut super::content_sharing::Session, text: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let cs = v.get("contentSharing").unwrap_or(&v);
    session.links = super::content_sharing::SessionLinks::from(
        cs.get("links").unwrap_or(&serde_json::Value::Null),
    );
    if let Some(st) = cs
        .get("sessionState")
        .and_then(|s| s.as_str())
        .filter(|s| !s.is_empty())
    {
        session.state = st.to_string();
    }
    if let Some(n) = cs.get("sequenceNumber").and_then(|n| n.as_u64()) {
        session.sequence = n;
    }
}

/// The people in a getAllParticipants reply: an array of {id, displayName,
/// participantScreening} or a map of roster entries keyed by MRI.
fn lobby_people(reply: &serde_json::Value) -> Vec<LobbyPerson> {
    let list = reply
        .pointer("/response/participants")
        .or_else(|| reply.get("participants"))
        .cloned()
        .unwrap_or_default();
    let person = |id: &str, p: &serde_json::Value| {
        let name = p
            .get("displayName")
            .or_else(|| p.pointer("/details/displayName"))
            .and_then(|n| n.as_str())
            .unwrap_or_default()
            .to_string();
        let flagged = p
            .pointer("/participantScreening/isBot")
            .or_else(|| p.pointer("/details/propertyBag/participantScreening/value/isBot"))
            .and_then(|b| b.as_bool())
            .unwrap_or(false);
        // Teams: only anonymous guests are screened (JOIN_SHIELD).
        LobbyPerson {
            id: id.to_string(),
            name,
            suspected: flagged && id.starts_with("8:teamsvisitor:"),
        }
    };
    match list {
        serde_json::Value::Array(a) => a
            .iter()
            .filter_map(|p| Some(person(p.get("id")?.as_str()?, p)))
            .collect(),
        serde_json::Value::Object(m) => m.iter().map(|(id, p)| person(id, p)).collect(),
        _ => Vec::new(),
    }
}

/// Teams' SendProxiedMessage body for a reaction (scope "all").
/// Sends PowerPoint Live's pointer as LiveInking messages
/// ([`OutgoingCall::live_inking_sender`]).
#[derive(Clone)]
pub struct LiveInkingSender {
    http: reqwest::Client,
    token: String,
    link: String,
    me: serde_json::Value,
}

impl LiveInkingSender {
    pub async fn send(&self, event_data: &str) -> Result<()> {
        let body = super::content_sharing::live_inking_body(
            &self.me,
            event_data,
            &uuid::Uuid::new_v4().to_string(),
        );
        cc_post(&self.http, &self.token, &self.link, &body, "LiveInking")
            .await
            .map(|_| ())
    }
}

/// The reactions that come in skin tones (Teams' 402023 ML).
pub const SKIN_TONE_REACTIONS: [&str; 6] =
    ["like", "applause", "okay", "wave", "handshake", "luck"];

/// A Reaction message: Teams' `{id, name, count: 1, attributes:
/// {skinTone}}` (sendMeetingReaction's attributes), the tone only for the
/// reactions that have one.
fn reaction_body(
    me: &serde_json::Value,
    name: &str,
    operation: &str,
    id: &str,
    skin_tone: u8,
) -> serde_json::Value {
    let tone = if SKIN_TONE_REACTIONS.contains(&name) {
        skin_tone.min(5)
    } else {
        0
    };
    serde_json::json!({
        "from": {
            "displayName": me["displayName"],
            "endpointId": me["endpointId"],
            "id": me["id"],
            "languageId": me.get("languageId").cloned().unwrap_or(serde_json::json!("")),
            "participantId": me["participantId"],
        },
        "messageContent": [{
            "operationId": operation,
            "payload": { "values": [{ "id": id, "name": name, "count": 1, "attributes": { "skinTone": tone } }] },
            "scope": "all",
            "to": [],
            "type": "Reaction",
        }],
    })
}

/// Teams' joinPreheatedCall endpoint state: `preheatProperties` 0 (and
/// `state.isMuted` when joining muted).
fn preheat_join_body(from: &serde_json::Value, muted: bool, seq: u64) -> serde_json::Value {
    let mut state = serde_json::json!({
        "endpointStateSequenceNumber": seq,
        "endpointProperties": { "preheatProperties": 0 },
    });
    if muted {
        state["state"] = serde_json::json!({ "isMuted": true });
    }
    serde_json::json!({ "from": from, "endpointState": state })
}

/// Teams' leave body (the pre-join's Cancel, and leaving a meeting).
fn leave_body(from: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "participants": { "from": from },
        "conversationTransactionEnd": { "reason": "noError", "code": 0, "phrase": "ConversationEndNoModalityConnected" },
        "callTransactionEnd": { "code": 0, "subCode": 0, "phrase": "CallEndReasonLocalUserInitiated", "resultCategories": ["Success"] },
    })
}

/// Teams' updateEndpointState body: who we are, and whether we're muted.
fn endpoint_state_body(from: &serde_json::Value, muted: bool, seq: u64) -> serde_json::Value {
    serde_json::json!({
        "from": from,
        "endpointState": {
            "state": { "isMuted": muted },
            "endpointStateSequenceNumber": seq,
        },
    })
}

/// The negotiation tags Teams puts on UpdateMediaDescriptions: a share
/// is "<callId>;ss_<n>" and the camera, each time it goes on,
/// "<callId>;v_<n>" (the roster then carries the tag as the stream's
/// `metadata.negotiationTag`, as it does for Teams' own camera). A
/// description that changes nothing keeps the ongoing share's tag, else
/// the camera's.
#[derive(Default)]
pub(crate) struct MediaTags {
    described_sharing: std::sync::atomic::AtomicBool,
    described_camera: std::sync::atomic::AtomicBool,
    shares: std::sync::atomic::AtomicU64,
    cameras: std::sync::atomic::AtomicU64,
}

impl MediaTags {
    /// The tag for a description saying `camera` and `sharing`.
    pub(crate) fn tag(&self, call_id: &str, camera: bool, sharing: bool) -> Option<String> {
        use std::sync::atomic::Ordering::Relaxed;
        let share_started = !self.described_sharing.swap(sharing, Relaxed) && sharing;
        let camera_started = !self.described_camera.swap(camera, Relaxed) && camera;
        if share_started {
            self.shares.fetch_add(1, Relaxed);
        }
        if camera_started {
            self.cameras.fetch_add(1, Relaxed);
        }
        let share = || format!("{call_id};ss_{}", self.shares.load(Relaxed));
        let video = || format!("{call_id};v_{}", self.cameras.load(Relaxed));
        if share_started {
            Some(share())
        } else if camera_started {
            Some(video())
        } else if sharing {
            Some(share())
        } else if camera {
            Some(video())
        } else {
            None
        }
    }
}

/// Teams' UpdateMediaDescriptions: what our camera and sharing lines do
/// (both are sendrecv in our offer; a line described sending must be, else
/// 1047 "Invalid MediaDescriptions"). Off, a line is "recvonly"; a shared
/// screen is "sendonly". `tag`: the description's negotiation tag
/// ([`MediaTags`]). `mids`: the camera's and sharing line's.
pub(crate) fn media_descriptions_body(
    camera: bool,
    sharing: bool,
    tag: Option<&str>,
    request_id: u64,
    (camera_mid, share_mid): (&str, &str),
) -> serde_json::Value {
    let camera = if camera {
        serde_json::json!({"mid": camera_mid, "direction": "sendrecv", "label": "main-video"})
    } else {
        serde_json::json!({"mid": camera_mid, "direction": "recvonly"})
    };
    let share = if sharing {
        serde_json::json!({"mid": share_mid, "direction": "sendonly", "label": "applicationsharing-video"})
    } else {
        serde_json::json!({"mid": share_mid, "direction": "recvonly"})
    };
    let mut descriptions =
        serde_json::json!({"descriptions": [camera, share], "requestId": request_id});
    if let Some(tag) = tag {
        descriptions["negotiationTag"] = tag.into();
    }
    serde_json::json!({"UpdateMediaDescriptions": {"mediaDescriptions": descriptions}})
}

/// Teams' body for muting others (calling-pluginless IV, as Teams sent it
/// in a meeting, 2026-11-25): who we are, the scope ("specified" for
/// MuteSpecifiedSync; "all" for MuteAllSync, which names no one and mutes
/// everyone but you), the people as `{id}` objects, audio only, and the
/// callback and operation id the result comes back with.
fn mute_body(
    me: &serde_json::Value,
    scope: &str,
    ids: &[&str],
    callback: &str,
    operation: &str,
) -> serde_json::Value {
    let people: Vec<serde_json::Value> = ids
        .iter()
        .map(|id| serde_json::json!({ "id": id }))
        .collect();
    serde_json::json!({
        "from": super::meeting_options::state_from(me),
        "scope": scope,
        "muteParticipants": people,
        "mediaTypes": ["audio"],
        "links": { "clientCallback": callback },
        "operationId": operation,
    })
}

/// Teams' UpdateConversationLinks for one call, at one new Trouter address
/// ([`OutgoingCall::links_update_for`]): sent without the call slot held,
/// and again as it is after a failure.
#[derive(Debug, Clone)]
pub struct LinksUpdate {
    link: String,
    body: serde_json::Value,
    http: reqwest::Client,
    token: String,
    to: (String, String),
    relinked: std::sync::Arc<std::sync::Mutex<Relinked>>,
}

/// Where a call's conversation sends its pushes, kept with the call and
/// each [`LinksUpdate`] it made: the answer is recorded wherever the call
/// is when it comes (shown, held, or out of both a moment while a breakout
/// room is left).
#[derive(Debug, Default)]
pub(crate) struct Relinked {
    /// The callback base (surl with our tag, endpoint id) the conversation
    /// last took our callbacks at (the join's, then each answer's).
    at: (String, String),
    /// Where they were last asked to go (the call's `callbacks`).
    asked: (String, String),
    /// How many times the conversation took them at a new address.
    count: u64,
    /// The call's roster pushes counted when it last did: any after that
    /// count as pushes there.
    pushes: u64,
}

impl Relinked {
    pub(crate) fn at(at: (String, String)) -> std::sync::Arc<std::sync::Mutex<Self>> {
        std::sync::Arc::new(std::sync::Mutex::new(Self {
            asked: at.clone(),
            at,
            ..Self::default()
        }))
    }
}

impl LinksUpdate {
    /// The conversation took the callbacks at [`Self::to`] (it answered):
    /// the call's pushes come to that session now. `pushes` is the call's
    /// roster pushes counted as the answer came. Only where they were last
    /// asked to go: an older answer that comes late doesn't take them back.
    pub fn answered(&self, pushes: u64) {
        let mut r = self.relinked.lock().unwrap_or_else(|e| e.into_inner());
        if r.at != self.to && r.asked == self.to {
            r.at = self.to.clone();
            r.count += 1;
            r.pushes = pushes;
        }
    }

    /// Where it moves the callbacks: (callback base, endpoint id).
    pub fn to(&self) -> &(String, String) {
        &self.to
    }

    /// What it sends.
    pub fn body(&self) -> &serde_json::Value {
        &self.body
    }

    /// POSTs it to the conversation's notificationLinks link: the
    /// conversation's answer (Teams reads it as a conversation response).
    pub async fn send(&self) -> Result<serde_json::Value> {
        cc_post(
            &self.http,
            &self.token,
            &self.link,
            &self.body,
            "UpdateConversationLinks",
        )
        .await
    }
}

/// A callback URL of ours at `from` (`…/callAgent/<endpoint>/<hash>/<path>`
/// under its callback base), built again at `to`; any other text as it is.
fn rebase_callback(url: &str, from: &(String, String), to: &(String, String)) -> String {
    let head = format!("{}callAgent/{}/", from.0, from.1);
    url.strip_prefix(&head)
        .and_then(|rest| rest.split_once('/'))
        .map(|(_hash, path)| signaling::trouter_callback(&to.0, &to.1, path))
        .unwrap_or_else(|| url.to_string())
}

/// Every callback URL of ours at `from` in `v`, built again at `to`.
fn rebase_callbacks(
    v: &serde_json::Value,
    from: &(String, String),
    to: &(String, String),
) -> serde_json::Value {
    match v {
        serde_json::Value::String(s) => serde_json::Value::String(rebase_callback(s, from, to)),
        serde_json::Value::Object(o) => o
            .iter()
            .map(|(k, x)| (k.clone(), rebase_callbacks(x, from, to)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        serde_json::Value::Array(a) => a.iter().map(|x| rebase_callbacks(x, from, to)).collect(),
        other => other.clone(),
    }
}

/// Whether a call's callbacks (`callbacks`: its callback base, the session's
/// `surl` with the call's `/x<tag>/` added, and the endpoint id) name the
/// Trouter session `surl`, `epid`.
fn callbacks_name_endpoint(callbacks: &(String, String), surl: &str, epid: &str) -> bool {
    callbacks.1 == epid
        && callbacks
            .0
            .strip_prefix(surl.trim_end_matches('/'))
            .is_some_and(|rest| rest.starts_with("/x"))
}

/// Teams' muteUnmuteAsync callback for one operation: the operation id is
/// the callback's own segment (`…/callAgent/<endpoint>/<operation>/
/// conversation/muteUnmuteAsync/`).
fn mute_callback(surl: &str, endpoint_id: &str, operation: &str) -> String {
    format!("{surl}callAgent/{endpoint_id}/{operation}/conversation/muteUnmuteAsync/")
}

/// One participant property's update result, from the event pushed to an
/// updateParticipantsProperties call's status callback (Teams'
/// handleUpdateParticipantsPropertiesCompletion: `{operationId,
/// participantInfos: [{participant: {id, key}, transactionEnd: {code,
/// subCode, phrase}}]}`). Teams resolves the property's update when its
/// `transactionEnd.code` is 0 (CODE.SUCCESS) and rejects it otherwise, so a
/// rename the service accepted (202) can still fail here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyResult {
    pub operation_id: String,
    pub participant: String,
    pub key: String,
    pub ok: bool,
    pub phrase: String,
}

/// Teams waits this long for a property update's result
/// (updateParticipantsPropertiesCompletionTimeoutSec) and then rejects it.
pub const PROPERTY_UPDATE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(45);

/// The results an updateParticipantPropertiesStatus event carries; None for
/// any other event.
pub fn property_results(json: &str) -> Option<Vec<PropertyResult>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("conversation/updateParticipantPropertiesStatus")
    {
        return None;
    }
    let body = v.get("body")?;
    let op = body["operationId"].as_str().unwrap_or_default();
    Some(
        body["participantInfos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| {
                let p = i.get("participant")?;
                Some(PropertyResult {
                    operation_id: op.to_string(),
                    participant: p.get("id")?.as_str()?.to_string(),
                    key: p.get("key")?.as_str()?.to_string(),
                    ok: i.pointer("/transactionEnd/code").and_then(|c| c.as_i64()) == Some(0),
                    phrase: i
                        .pointer("/transactionEnd/phrase")
                        .and_then(|c| c.as_str())
                        .unwrap_or_default()
                        .to_string(),
                })
            })
            .collect(),
    )
}

/// Who a mute result says the meeting muted, from the event pushed to the
/// muteUnmuteAsync callback (`{muteUnmuteResponseAsync, operationId}`);
/// None for any other event.
pub fn muted_by_async_result(json: &str) -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("conversation/muteUnmuteAsync")
    {
        return None;
    }
    Some(muted_by_reply(v.get("body")?))
}

/// Who a mute reply says the meeting muted. Its `muteUnmuteResponse` (the
/// callback's `muteUnmuteResponseAsync`) maps each MRI to their endpoints'
/// results (`{participantId, reason, serverMuteVersion}`); Teams marks an
/// endpoint's audio server-muted for each `reason` "success" at once,
/// before the roster says so (calling-pluginless
/// handleParticipantsMutedUpdated). The lowercased MRIs of everyone all of
/// whose listed endpoints succeeded.
fn muted_by_reply(reply: &serde_json::Value) -> Vec<String> {
    reply
        .get("muteUnmuteResponse")
        .or_else(|| reply.get("muteUnmuteResponseAsync"))
        .and_then(|m| m.as_object())
        .into_iter()
        .flatten()
        .filter(|(_, endpoints)| {
            endpoints.as_array().is_some_and(|e| {
                !e.is_empty()
                    && e.iter()
                        .all(|x| x.get("reason").and_then(|r| r.as_str()) == Some("success"))
            })
        })
        .map(|(mri, _)| mri.to_ascii_lowercase())
        .collect()
}

/// Teams' body for deleting the conversation controller (End meeting).
fn end_for_all_body(me: &serde_json::Value) -> serde_json::Value {
    let reason = serde_json::json!({
        "code": 0,
        "subCode": 0,
        "phrase": "ConversationEndForAllInitiated",
        "resultCategories": ["Success"],
    });
    serde_json::json!({
        "participants": { "from": me },
        "conversationTransactionEnd": { "reason": "noError", "code": 0, "phrase": "ConversationEndForAllInitiated" },
        "callTransactionEnd": reason,
    })
}

/// The meeting's link to share from the create response's meetingDetails:
/// the short one (teams.microsoft.com/meet/…) when there is one, as Teams
/// shares it, else the join URL.
fn invite_url(create_response: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(create_response).ok()?;
    let details = v
        .pointer("/meetingDetails")
        .or_else(|| v.pointer("/conversationResponse/meetingDetails"))?;
    if let Some(o) = details.as_object() {
        tracing::debug!(keys = ?o.keys().collect::<Vec<_>>(), capability = %o.get("meetingCapability").map(|c| c.to_string()).unwrap_or_default(), "meetingDetails");
    }
    ["shortJoinUrl", "joinUrl"]
        .iter()
        .filter_map(|k| details.get(*k).and_then(|u| u.as_str()))
        .find(|u| u.starts_with("https://teams.microsoft.com/"))
        .map(str::to_string)
}

/// The conversation controller URL from the create response.
fn controller_link(create_response: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(create_response).ok()?;
    v.pointer("/conversationController")
        .or_else(|| v.pointer("/conversationResponse/conversationController"))
        .and_then(|u| u.as_str())
        .filter(|u| super::incoming::is_service_link(u))
        .map(str::to_string)
}

/// Teams' updateParticipantsProperties body for our own screen sharer
/// attributes (scope "self").
/// (Teams sends `source` 1 for a screen, 2 for a window, and the screen's
/// logical width, work-area height and full height.)
fn screen_sharer_body(
    from: serde_json::Value,
    source: u8,
    size: Option<(u32, u32, u32)>,
    seq: u64,
    op: &str,
    status_link: &str,
) -> serde_json::Value {
    let size = size.map(|(w, h, full)| serde_json::json!({ "width": w, "height": h, "offset": 0, "fullHeight": full }));
    serde_json::json!({
        "from": from.clone(),
        "to": [{
            "id": from["id"],
            "propertyBag": {
                "screenSharerAttributes": {
                    "value": { "source": source, "annotationWindowSize": size },
                    "sequenceNumber": seq,
                },
            },
        }],
        "scope": "self",
        "links": { "updateParticipantPropertiesStatus": status_link },
        "operationId": op,
    })
}

/// Teams' updateParticipantsProperties body for our display name in the
/// meeting (its `_G` payload around `{id, propertyBag}` for ourselves).
fn rename_body(
    me: &serde_json::Value,
    name: &str,
    seq: u64,
    op: &str,
    status_link: &str,
) -> serde_json::Value {
    serde_json::json!({
        "from": { "id": me["id"], "endpointId": me["endpointId"], "participantId": me["participantId"] },
        "to": [{
            "id": me["id"],
            "propertyBag": {
                "displayNameOverride": {
                    "sequenceNumber": seq,
                    "value": { "displayNameOverrideValue": name },
                },
            },
        }],
        "links": { "updateParticipantPropertiesStatus": status_link },
        "operationId": op,
    })
}

/// Teams' updateParticipantsProperties body clearing a guest's screening.
fn not_bot_body(
    from: serde_json::Value,
    id: &str,
    op: &str,
    now: &str,
    status_link: &str,
) -> serde_json::Value {
    serde_json::json!({
        "from": from,
        "to": [{
            "id": id,
            "propertyBag": {
                "participantScreening": {
                    "value": { "isBot": false, "source": "JoinShield", "detectedAt": now, "markedBy": "admitter" },
                    "sequenceNumber": 1,
                },
            },
        }],
        "links": { "updateParticipantPropertiesStatus": status_link },
        "operationId": op,
    })
}

/// A conversation link (`leave`, `publishState`, `removeState`…) from the
/// create response.
fn conversation_link(create_response: &str, name: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(create_response).ok()?;
    v.pointer(&format!("/links/{name}"))
        .or_else(|| v.pointer(&format!("/conversationResponse/links/{name}")))
        .and_then(|u| u.as_str())
        .filter(|u| super::incoming::is_service_link(u))
        .map(str::to_string)
}

/// A field of the conversation's group chat (`activeModalities.groupChat`):
/// threadId, messageId, lobbyThreadId…
fn group_chat_field(create_response: &str, name: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(create_response).ok()?;
    ["", "/conversationResponse"]
        .iter()
        .find_map(|p| v.pointer(&format!("{p}/activeModalities/groupChat/{name}")))
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// The conversation's `leave` link from the create response.
fn leave_link(create_response: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(create_response).ok()?;
    v.pointer("/links/leave")
        .or_else(|| v.pointer("/conversationResponse/links/leave"))
        .and_then(|u| u.as_str())
        .map(str::to_string)
}

/// What the callee's answer told us.
#[derive(Default)]
struct Acceptance {
    /// No answer comes: the roster put us in the meeting's stream (a town
    /// hall's attendee, live_stream.rs), in its lobby (`in_lobby`) before
    /// the event starts.
    streaming: bool,
    /// The roster that put us in the stream (its streams).
    stream_roster: Option<serde_json::Value>,
    sdp: String,
    acknowledgement: Option<String>,
    call_leg: Option<String>,
    hold: Option<String>,
    transfer: Option<String>,
    /// What a transfer replacing this call names (`links.replace`).
    replace: Option<String>,
    /// `acceptedBy.displayName`.
    answered_by: Option<String>,
    /// An early `mediaAnswer` (the callee's media before it accepted):
    /// Teams treats it as provisional and takes the call's links (callLeg,
    /// replacement…) from the `callAcceptance` that follows.
    provisional: bool,
    /// Where our re-offers go (screen sharing).
    renegotiation: Option<String>,
    end: Option<String>,
    /// Where a meeting is told what our lines do (Teams' camera and screen
    /// changes go there).
    media_descriptions: Option<String>,
    /// A meeting holding us in its lobby: the media processor accepts the
    /// call with no call modalities (Teams then shows "Someone will let you
    /// in shortly"); admitting us brings the call modality.
    in_lobby: bool,
}

/// One answer while a placed call rings: an early (provisional) media
/// answer is kept and the call goes on ringing, however long; the
/// acceptance answers the call (with the early answer's SDP when it brought
/// none of its own).
fn answer_step(early: &mut Option<Acceptance>, a: Acceptance) -> Option<Acceptance> {
    if a.provisional {
        tracing::info!("early media answer; waiting for the acceptance");
        early.get_or_insert(a);
        return None;
    }
    let mut accepted = a;
    if accepted.sdp.trim().is_empty()
        && let Some(e) = early.take()
    {
        tracing::info!("the acceptance keeps the early answer's media");
        accepted.sdp = e.sdp;
    }
    Some(accepted)
}

/// Read a callee answer, a rejection, or a call end from a call event.
fn read_answer(json: &str) -> Option<std::result::Result<Acceptance, String>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let body = v.get("body").unwrap_or(&v);
    if super::incoming::is_call_end_event(json) {
        // callEnd {code, phrase} on call/end, or the same fields at the top
        // level on conversation/conversationEnd.
        let end = body.get("callEnd").unwrap_or(body);
        let code = end.get("code").and_then(|c| c.as_u64()).unwrap_or_default();
        let phrase = end
            .get("phrase")
            .and_then(|c| c.as_str())
            .unwrap_or("call ended");
        return Some(Err(format!("{phrase} ({code})")));
    }
    if let Some(r) = body.get("sessionRejection") {
        return Some(Err(format!("Call declined ({})", r)));
    }
    let blob = [
        "/callAcceptance/mediaContent/blob",
        "/mediaAnswer/mediaContent/blob",
        "/mediaContent/blob",
    ]
    .iter()
    .find_map(|p| body.pointer(p))
    .and_then(|b| b.as_str())
    // An acceptance after an early answer may leave the SDP out (the
    // early answer's stands); it still carries the call's links.
    .or_else(|| body.get("callAcceptance").map(|_| ""))?;
    let links = if body.get("callAcceptance").is_some() {
        body.pointer("/callAcceptance/links")
    } else {
        body.get("links")
    };
    let link = |name: &str| {
        links
            .and_then(|l| l.get(name))
            .and_then(|u| u.as_str())
            .map(str::to_string)
    };
    Some(Ok(Acceptance {
        sdp: blob.to_string(),
        acknowledgement: link("acknowledgement"),
        call_leg: link("callLeg"),
        hold: link("hold"),
        transfer: link("transfer"),
        replace: link("replace").or_else(|| link("replacement")),
        answered_by: body
            .pointer("/callAcceptance/acceptedBy/displayName")
            .and_then(|n| n.as_str())
            .filter(|n| !n.trim().is_empty())
            .map(str::to_string),
        provisional: body.get("mediaAnswer").is_some() && body.get("callAcceptance").is_none(),
        renegotiation: link("mediaRenegotiation"),
        end: link("end"),
        media_descriptions: link("updateMediaDescriptions"),
        in_lobby: body
            .pointer("/callAcceptance/acceptedCallModalities")
            .and_then(|m| m.as_array())
            .is_some_and(|m| m.is_empty()),
        ..Default::default()
    }))
}

/// The service ended a call before it was answered (`call/end` or
/// `conversation/conversationEnd`): its code, sub-code and phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallEnded {
    pub code: u64,
    pub sub_code: u64,
    pub phrase: String,
}

impl CallEnded {
    /// The end in a call end event, if it is one.
    pub fn from_event(json: &str) -> Option<Self> {
        if !super::incoming::is_call_end_event(json) {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let body = v.get("body").filter(|b| !b.is_null()).unwrap_or(&v);
        let end = body.get("callEnd").unwrap_or(body);
        let num = |k: &str| end.get(k).and_then(|c| c.as_u64()).unwrap_or_default();
        Some(Self {
            code: num("code"),
            sub_code: num("subCode"),
            phrase: end
                .get("phrase")
                .and_then(|p| p.as_str())
                .unwrap_or("call ended")
                .to_string(),
        })
    }

    /// Teams' "not allowed to join breakout room" end (403, sub-code
    /// 5745: "Conversation ending after breakout room is not open."),
    /// which it shows as "You don't have access to this room".
    pub fn not_allowed_in_breakout_room(&self) -> bool {
        self.code == 403 && self.sub_code == 5745
    }
}

impl std::fmt::Display for CallEnded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.phrase, self.code)
    }
}

impl std::error::Error for CallEnded {}

/// How long a failed or withdrawn call's late answer is watched for.
const LATE_LEG_WATCH: Duration = Duration::from_secs(30);

/// The callback tag a call event carries (`callTag`, from the
/// `…/x<tag>/callAgent/…` callback it came on).
fn event_call_tag(json: &str) -> Option<String> {
    if !json.contains("\"callTag\"") {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("callTag")?.as_str().map(str::to_string)
}

/// Whether a call event is another placed call's (it carries a tag that
/// isn't `tag`). Untagged events (invitations) may be anyone's.
fn is_other_calls_event(json: &str, tag: &str) -> bool {
    event_call_tag(json).is_some_and(|t| t != tag)
}

/// A call whose join failed (or was withdrawn) after its request went out:
/// watch its events a little longer and hang up the leg of an answer that
/// still comes, so none is left behind in the meeting.
fn end_late_leg(
    mut events: tokio::sync::broadcast::Receiver<event_hub::Event>,
    tag: String,
    http: reqwest::Client,
    skype_token: String,
) {
    tokio::spawn(async move {
        let deadline = tokio::time::sleep(LATE_LEG_WATCH);
        tokio::pin!(deadline);
        loop {
            let ev = tokio::select! {
                _ = &mut deadline => return,
                ev = events.recv() => ev,
            };
            let ev = match ev {
                Ok(ev) => ev,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return,
            };
            if ev.kind != EventKind::Call
                || event_call_tag(&ev.json).as_deref() != Some(tag.as_str())
            {
                continue;
            }
            let Some(Ok(late)) = read_answer(&ev.json) else {
                continue;
            };
            tracing::info!("a failed join's call was answered late; hanging it up");
            let service = |l: &&String| super::incoming::is_service_link(l);
            let ended = match (late.call_leg.as_ref().filter(service), late.end.as_ref().filter(service)) {
                (Some(leg), _) => http
                    .delete(leg)
                    .header("X-Skypetoken", &skype_token)
                    .json(&serde_json::json!({
                        "callEnd": { "code": 0, "subCode": 0, "phrase": "CallEndReasonLocalUserInitiated" }
                    }))
                    .send()
                    .await
                    .map(|r| r.status()),
                (None, Some(end)) => http
                    .post(end)
                    .header("X-Skypetoken", &skype_token)
                    .json(&serde_json::json!({}))
                    .send()
                    .await
                    .map(|r| r.status()),
                (None, None) => {
                    tracing::warn!("the late answer has no leg to end");
                    return;
                }
            };
            match ended {
                Ok(status) => tracing::info!(%status, "late call leg ended"),
                Err(e) => tracing::warn!("ending the late call leg: {e:#}"),
            }
            return;
        }
    });
}

/// While a placed call waits for its answer: the error of a request it sent
/// without waiting for the HTTP answer (`pending`, the echo bot's invite),
/// should that fail first. A request that succeeds, or no request, never
/// ends the wait. A finished request is taken out of `pending`, so
/// [`finish_late`] only sees one still out.
async fn failure_of(pending: &mut Option<tokio::task::JoinHandle<Result<()>>>) -> anyhow::Error {
    let result = match pending.as_mut() {
        Some(request) => request.await,
        None => return std::future::pending().await,
    };
    *pending = None;
    match result {
        Ok(Ok(())) => std::future::pending().await,
        Ok(Err(e)) => e,
        Err(e) => anyhow::anyhow!("{e}"),
    }
}

/// The call was answered while `pending` (see [`failure_of`]) was still
/// out: its HTTP answer is only logged when it comes. The acceptance is the
/// service's word that the participant is in the call; a late refusal of
/// the request that invited them doesn't undo it (the call's own events
/// end it if the service ends it).
fn finish_late(pending: Option<tokio::task::JoinHandle<Result<()>>>, what: &'static str) {
    let Some(request) = pending else {
        return;
    };
    tracing::info!("{what}: the call was answered before its HTTP answer came");
    tokio::spawn(async move {
        match request.await {
            Ok(Ok(())) => tracing::info!("{what}: answered after the call was accepted"),
            Ok(Err(e)) => tracing::warn!("{what} failed after the call was accepted: {e:#}"),
            Err(e) => tracing::warn!("{what}: {e}"),
        }
    });
}

/// Whether the join response holds our endpoint in the meeting's lobby:
/// its roster entry has the `lobby` modality and no `call` (the media
/// processor's acceptance carries no modalities either way, so it can't
/// tell).
fn endpoint_in_lobby(create_response: &str, endpoint_id: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(create_response) else {
        return false;
    };
    let Some(participants) = [
        "/roster/participants",
        "/conversationResponse/roster/participants",
    ]
    .iter()
    .find_map(|p| v.pointer(p))
    .and_then(|p| p.as_object()) else {
        return false;
    };
    participants
        .values()
        .filter_map(|p| p.pointer(&format!("/endpoints/{endpoint_id}")))
        .any(|ep| ep.get("lobby").is_some() && ep.get("call").is_none())
}

/// Our leg's move to the meeting's call after a lobby admission (Teams'
/// participant retarget): it starts with the admission and finishes with
/// the `call/mediaAcknowledgement` naming the new leg. Media descriptions
/// the old leg refuses meanwhile are owed to the new one. Clones share it
/// (a description sent without the call notes its refusal here).
#[derive(Default, Clone)]
struct LegMove(std::sync::Arc<LegMoveFlags>);

#[derive(Default)]
struct LegMoveFlags {
    moving: std::sync::atomic::AtomicBool,
    owed: std::sync::atomic::AtomicBool,
    /// Moves finished so far: a description sent before one went to the
    /// leg it moved from.
    moves: std::sync::atomic::AtomicU64,
}

impl LegMove {
    fn start(&self) {
        self.0
            .moving
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// A description failed: true when it's owed to the new leg instead
    /// (the leg is moving).
    fn defer(&self) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let moving = self.0.moving.load(Relaxed);
        if moving {
            self.0.owed.store(true, Relaxed);
        }
        moving
    }

    /// The leg moved: whether our media must be described to the new leg
    /// (a description is owed, or something of ours is sending).
    fn finish(&self, sending: bool) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        self.0.moves.fetch_add(1, Relaxed);
        self.0.moving.store(false, Relaxed);
        self.0.owed.swap(false, Relaxed) || sending
    }

    /// How many moves have finished.
    fn moves(&self) -> u64 {
        self.0.moves.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// A call leg's links after the service moved it to another call.
#[derive(Debug, PartialEq)]
pub struct LegLinks {
    pub call_leg: String,
    pub hold: Option<String>,
    pub transfer: Option<String>,
    /// What a transfer replacing this call names (`links.replacement`).
    pub replacement: Option<String>,
    pub renegotiation: Option<String>,
    pub media_descriptions: Option<String>,
}

/// A `call/mediaAcknowledgement` that moved our leg ("Participant retarget
/// was successful." when the lobby admits us): its new links. The plain
/// acknowledgements of our re-offers carry `callLeg: null` and give none.
pub fn leg_retarget(json: &str) -> Option<LegLinks> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("call/mediaAcknowledgement")
    {
        return None;
    }
    let links = v.pointer("/body/links")?;
    let link = |name: &str| links.get(name).and_then(|u| u.as_str()).map(str::to_string);
    Some(LegLinks {
        call_leg: link("callLeg")?,
        hold: link("hold"),
        transfer: link("transfer"),
        replacement: link("replacement").or_else(|| link("replace")),
        renegotiation: link("mediaRenegotiation"),
        media_descriptions: link("updateMediaDescriptions"),
    })
}

/// A media processor's acknowledgement of our media
/// (`call/mediaAcknowledgement/`) naming its updateMediaDescriptions link:
/// Teams' mixer took a 1:1 call over (a hold). Its `callLeg` is null
/// there, so [`leg_retarget`] doesn't take it.
pub fn processor_media_descriptions(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("call/mediaAcknowledgement")
    {
        return None;
    }
    v.pointer("/body/links/updateMediaDescriptions")?
        .as_str()
        .map(str::to_string)
}

/// A conversation update admitting us from a meeting's lobby (the call
/// modality appears in `activeModalities`): its body, whose links replace
/// the lobby's few.
pub fn lobby_admission(json: &str) -> Option<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = v.get("callAgentPath")?.as_str()?;
    if !path.starts_with("conversation/conversationUpdate") {
        return None;
    }
    let body = v.get("body")?;
    body.pointer("/activeModalities/call")
        .filter(|c| c.is_object())
        .map(|_| body.clone())
}

/// Call a Teams user. Resolves once the callee answers and audio is set
/// up, or fails if they decline, do not answer, or the call fails.
/// Sending on (or dropping) `cancel` while the callee is still ringing
/// withdraws the call, so their ringing stops. A video call offers our
/// camera from the start (its line is sendrecv), as Teams' Video call does;
/// the camera then starts with `set_camera` once answered.
pub async fn place_call(
    thread_id: &str,
    callee_mri: &str,
    video: bool,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    // A one-on-one chat with a thread's id (`19:uni01_…@thread.v2`, every
    // personal account's 1:1 chat) doesn't name its other person: the
    // chat's members do.
    let resolved;
    let callee_mri = if callee_mri.is_empty() {
        resolved = thread_callee(thread_id).await?;
        resolved.as_str()
    } else {
        callee_mri
    };
    start(thread_id, Target::Person(callee_mri, video), cancel).await
}

/// The other person in a one-on-one chat whose id is a thread's.
pub async fn thread_callee(thread_id: &str) -> Result<String> {
    let client = crate::api::client::TeamsClient::new().await?;
    let others = crate::api::files::call_member_mris(&client, thread_id).await?;
    match others.as_slice() {
        [one] => Ok(one.clone()),
        _ => bail!("Not a one-on-one chat"),
    }
}

/// The call a transfer asks us to make (Teams' `onTransferRequested`: our
/// side of someone transferring or parking the call we're in): a 1:1 call
/// to the transfer's target carrying its `transferor` (with the service's
/// authorization token) and transfer context, with its own callback tag.
pub async fn place_transfer_call(
    thread_id: &str,
    target_mri: &str,
    extras: &signaling::CallExtras,
    call_tag: &str,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    start_tagged(
        thread_id,
        Target::PersonWith(target_mri, extras),
        Some(call_tag.to_string()),
        cancel,
    )
    .await
}

/// Retrieve a parked call with its pickup code (Teams' `startUnparkCall`:
/// a call to the park server, `4:*11`, with `unparkContent {pickupCode}`).
pub async fn unpark_call(
    thread_id: &str,
    pickup_code: i64,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    let extras = signaling::CallExtras {
        unpark_code: Some(pickup_code),
        ..Default::default()
    };
    start_tagged(
        thread_id,
        Target::PersonWith(signaling::CALL_PARK_MRI, &extras),
        None,
        cancel,
    )
    .await
}

/// Call a phone number (Teams' Calls app dial pad, `startCall` with a
/// PSTN dial-out target): a 1:1 call to the number's participant id
/// (`4:+14255550100`, normalized by your dial plan), audio only, with no
/// chat thread.
pub async fn call_phone(
    phone_mri: &str,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    anyhow::ensure!(
        crate::identity::is_phone_mri(phone_mri),
        "Not a phone number"
    );
    start_tagged(
        "",
        Target::PersonWith(phone_mri, &signaling::CallExtras::default()),
        None,
        cancel,
    )
    .await
}

/// Call your own voicemail (Teams' `startVoicemailCall`, from Settings ▸
/// Calls ▸ Record a greeting): a 1:1 call to yourself whose callee is your
/// voicemail endpoint, asking for its greeting resource, so the voicemail
/// service answers and lets you record your greeting.
pub async fn call_own_voicemail(
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    let config = Config::load()?;
    let me = config.self_mri().context("Signed-in user has no MRI")?;
    let extras = signaling::CallExtras {
        voicemail: Some(signaling::VOICEMAIL_GREETING.to_string()),
        ..Default::default()
    };
    start_tagged("", Target::PersonWith(&me, &extras), None, cancel).await
}

/// Teams' test call to your intelligent call delegation (its
/// `TestCallToPA` intent: a 1:1 call to yourself, no chat thread, audio
/// only, answered by your personal attendant).
pub async fn call_personal_attendant(
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    let config = Config::load()?;
    let me = config.self_mri().context("Signed-in user has no MRI")?;
    let extras = signaling::CallExtras {
        personal_attendant: true,
        ..Default::default()
    };
    start_tagged("", Target::PersonWith(&me, &extras), None, cancel).await
}

/// [`place_call`] with its callback tag chosen up front ([`new_call_tag`]):
/// a second call placed while another goes on (a consult call), whose
/// events must be told apart from the first call's from the start.
pub async fn place_call_tagged(
    thread_id: &str,
    callee_mri: &str,
    call_tag: &str,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    start_tagged(
        thread_id,
        Target::Person(callee_mri, false),
        Some(call_tag.to_string()),
        cancel,
    )
    .await
}

/// A Teams meeting, from its join link
/// (`https://teams.microsoft.com/l/meetup-join/<thread>/<message>?context=…`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetingLink {
    /// The meeting's chat thread, `19:meeting_…@thread.v2`.
    pub thread_id: String,
    /// `0` for scheduled meetings.
    pub message_id: String,
    /// From the link's context: the organizer's object id and the tenant.
    pub organizer_id: Option<String>,
    pub tenant_id: Option<String>,
    /// A meeting known only by its ID and passcode (Teams' MeetingData
    /// join: `{meetingCode, passcode, meetingUrl}`), its thread still
    /// unknown: `thread_id` is empty until the meeting names it.
    pub meeting_data: Option<serde_json::Value>,
}

impl MeetingLink {
    /// A meeting by its short link (`https://teams.microsoft.com/meet/
    /// <ID>?p=<passcode>`), joined as Teams' Join with an ID does: by
    /// `meetingData`, its thread unknown until it's named.
    ///
    /// Personal meetings' links are `https://teams.live.com/meet/<ID>?p=…`
    /// (Teams for personal use joins them the same way, by `meetingData`
    /// naming the link it was given).
    pub fn parse_short(url: &str) -> Option<Self> {
        let (base, rest) = [
            "https://teams.microsoft.com/meet/",
            super::consumer::MEET_LINK_BASE,
        ]
        .into_iter()
        .find_map(|b| url.strip_prefix(b).map(|r| (b, r)))?;
        let (code, query) = rest.split_once('?').unwrap_or((rest, ""));
        let code = code.trim_end_matches('/');
        if code.is_empty() || !code.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let pass = query
            .split('&')
            .find_map(|kv| kv.strip_prefix("p="))
            .and_then(crate::text::percent_decode_strict)
            .unwrap_or_default();
        Some(Self::by_code_at(base, code, &pass))
    }

    /// A meeting by its ID and passcode (see [`Self::parse_short`]): a
    /// personal account's on teams.live.com, as its Join with a meeting ID.
    pub fn by_code(code: &str, pass: &str) -> Self {
        let base = if super::consumer::is_personal() {
            super::consumer::MEET_LINK_BASE
        } else {
            "https://teams.microsoft.com/meet/"
        };
        Self::by_code_at(base, code, pass)
    }

    fn by_code_at(base: &str, code: &str, pass: &str) -> Self {
        Self {
            thread_id: String::new(),
            message_id: "0".into(),
            organizer_id: None,
            tenant_id: None,
            meeting_data: Some(serde_json::json!({
                "meetingCode": code,
                "passcode": if pass.is_empty() { serde_json::Value::Null } else { pass.into() },
                "meetingUrl": format!("{base}{code}?p={pass}"),
            })),
        }
    }

    /// The link names a meeting: by its thread, or by its ID (`meetingData`
    /// with a meeting code).
    pub fn names_a_meeting(&self) -> bool {
        !self.thread_id.is_empty()
            || self
                .meeting_data
                .as_ref()
                .and_then(|d| d.get("meetingCode"))
                .and_then(|c| c.as_str())
                .is_some_and(|c| !c.is_empty())
    }

    /// A join link of either kind ([`Self::parse`], [`Self::parse_short`]).
    pub fn parse_join(url: &str) -> Option<Self> {
        Self::parse(url).or_else(|| Self::parse_short(url))
    }

    pub fn parse(url: &str) -> Option<Self> {
        let rest = url
            .strip_prefix("https://teams.microsoft.com/l/meetup-join/")
            .or_else(|| url.strip_prefix("https://teams.live.com/l/meetup-join/"))?;
        let path = rest.split(['?', '#']).next()?;
        let (thread, message) = path.split_once('/')?;
        let thread = crate::text::percent_decode_strict(thread)?;
        let message = crate::text::percent_decode_strict(message.trim_end_matches('/'))?;
        // A scheduled meeting's chat (`@thread.v2`), or the channel a
        // channel meeting was started in (`@thread.tacv2`, the meeting
        // keyed by its post's message id).
        let body = thread.strip_prefix("19:").and_then(|t| {
            t.strip_suffix("@thread.v2")
                .or_else(|| t.strip_suffix("@thread.tacv2"))
        });
        let valid_thread = body.is_some_and(|b| {
            !b.is_empty()
                && b.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-=".contains(c))
        });
        if !valid_thread || message.is_empty() || !message.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // context={"Tid":"…","Oid":"…"}, percent-encoded.
        let context = url
            .split_once("context=")
            .and_then(|(_, c)| {
                crate::text::percent_decode_strict(c.split('&').next().unwrap_or_default())
            })
            .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok());
        let guid = |k: &str| {
            context
                .as_ref()
                .and_then(|c| c.get(k))
                .and_then(|v| v.as_str())
                .filter(|g| uuid::Uuid::parse_str(g).is_ok())
                .map(str::to_string)
        };
        Some(Self {
            thread_id: thread,
            message_id: message,
            organizer_id: guid("Oid"),
            tenant_id: guid("Tid"),
            meeting_data: None,
        })
    }

    /// A meeting chat's link with its organizer, from what the chat's
    /// `meeting` property (or the join answer's meetingChatProperties)
    /// names: its full join link, else one made from the organizer and
    /// tenant (GUIDs, as in a link's context).
    pub fn for_chat(thread: &str, join_url: &str, organizer: &str, tenant: &str) -> Option<Self> {
        let guid = |g: &str| uuid::Uuid::parse_str(g).is_ok();
        Self::parse(join_url)
            .filter(|l| l.thread_id == thread && l.organizer_id.is_some() && l.tenant_id.is_some())
            .or_else(|| {
                (thread.starts_with("19:") && guid(organizer) && guid(tenant)).then(|| Self {
                    thread_id: thread.to_string(),
                    message_id: "0".into(),
                    organizer_id: Some(organizer.to_string()),
                    tenant_id: Some(tenant.to_string()),
                    meeting_data: None,
                })
            })
    }

    /// Teams' meeting options page (Controls), when the link names the
    /// organizer and tenant.
    pub fn options_url(&self) -> Option<String> {
        let (o, t) = (self.organizer_id.as_ref()?, self.tenant_id.as_ref()?);
        Some(format!(
            "https://teams.microsoft.com/meetingOptions/?organizerId={o}&tenantId={t}&threadId={}&messageId={}&language=en-US",
            self.thread_id.replace(':', "%3A").replace('@', "%40"),
            self.message_id
        ))
    }

    /// The meeting's chat on Teams on the web (its Notes tab is there).
    pub fn chat_url(&self) -> String {
        format!(
            "https://teams.microsoft.com/l/chat/{}/conversations",
            self.thread_id.replace(':', "%3A").replace('@', "%40")
        )
    }
}

/// A new call's callback tag (`…/x<tag>/callAgent/…`): its events carry it
/// as `callTag`, so they can't be taken for another call's.
pub fn new_call_tag() -> String {
    let tag = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
    note_call_tag(&tag);
    tag
}

/// The callback tags this process gave its calls ([`new_call_tag`], and an
/// answered call's, made from its call id).
fn issued_call_tags() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static TAGS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    TAGS.get_or_init(Default::default)
}

/// Forgets the calls' callback tags given out so far (signing out: an
/// account's late call events aren't the next one's).
pub fn forget_call_tags() {
    if let Ok(mut t) = issued_call_tags().lock() {
        t.clear();
    }
}

/// Notes `tag` as one of this process's calls' callback tags.
pub fn note_call_tag(tag: &str) {
    if let Ok(mut t) = issued_call_tags().lock() {
        t.insert(tag.to_string());
    }
}

/// Whether this process gave a call the callback tag `tag`. The chat
/// socket's endpoint is kept across runs (TASK-0707), so Trouter can bring
/// a previous run's call events (OST quit or crashed in a call) to this one:
/// a tag it never gave isn't one of its calls.
pub fn call_tag_issued(tag: &str) -> bool {
    issued_call_tags().lock().is_ok_and(|t| t.contains(tag))
}

/// Join a Teams meeting (a breakout room is one too). Resolves once the
/// meeting's conference server answers and audio is set up; `cancel`
/// withdraws while it connects. `call_tag` (from [`new_call_tag`]) is the
/// call's callback tag, so the caller can tell its events, even after the
/// join failed, from those of the meeting it's in.
pub async fn join_meeting(
    link: &MeetingLink,
    call_tag: &str,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    join_meeting_with(link, call_tag, JoinHow::default(), cancel).await
}

/// How a meeting is joined beyond its link ([`join_meeting_with`]).
#[derive(Default, Clone, Copy)]
pub struct JoinHow<'a> {
    /// Wait this long after the conversation join for the meeting's
    /// `meetingData`, which the call then carries (Teams' moves into a
    /// breakout room send the room's code and passcode).
    pub meeting_data_wait: Option<Duration>,
    /// The meeting's conversation we kept without a call (the main
    /// meeting while in a breakout room): the call goes straight to it,
    /// with its `meetingData`, as Teams goes back to the main meeting.
    pub kept: Option<&'a KeptConversation>,
    /// Teams' Preview as Attendee: join a town hall as its attendees do
    /// (the meeting then streams to us).
    pub as_attendee: bool,
    /// Join without the computer's audio (Teams' joinCall with
    /// outgoingAudio and incomingAudio false: Add this device, Don't use
    /// audio): the media is held from its start, so nothing is sent or
    /// played before the call shows as connected.
    pub without_audio: bool,
    /// The pre-join's answers to the meeting's checks (its CAPTCHA, the
    /// pre-meeting consent).
    pub answers: Option<&'a super::join_checks::JoinAnswers>,
}

/// [`join_meeting`], the way `how` says.
pub async fn join_meeting_with(
    link: &MeetingLink,
    call_tag: &str,
    how: JoinHow<'_>,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    // (Going back to a kept conversation names it by its URL.)
    if how.kept.is_none() && !link.names_a_meeting() {
        bail!("The link names no meeting");
    }
    start_tagged(
        &link.thread_id,
        Target::Meeting(link, how),
        Some(call_tag.to_string()),
        cancel,
    )
    .await
}

/// A meeting's conversation we're in without a call: Teams keeps the main
/// meeting's this way while you're in one of its breakout rooms (captured
/// 2026-11-17: once the room's call is accepted it leaves the main
/// meeting and at once joins its conversation again without a call, a new
/// participant id), so the main meeting's updates keep coming; going back
/// posts the call straight to it.
pub struct KeptConversation {
    /// The meeting's join link.
    pub join_url: String,
    pub link: MeetingLink,
    controller: String,
    leave_link: Option<String>,
    participant_id: String,
    tag: String,
    meeting_data: Option<serde_json::Value>,
    me: serde_json::Value,
    http: reqwest::Client,
    skype_token: String,
}

impl KeptConversation {
    /// The Skype token the kept conversation's requests go with: the stored one while
    /// it is valid (it can outlast the one it started with; a personal
    /// account's lasts 8 hours), else the one it started with.
    fn skype_token(&self) -> String {
        super::incoming::current_skype_token(&self.skype_token)
    }

    /// The tag of its callbacks (its events carry it as `callTag`).
    pub fn call_tag(&self) -> &str {
        &self.tag
    }

    /// Keep what the conversation's update says (its `meetingData`).
    pub fn note_event(&mut self, json: &str) {
        if let Some(md) = signaling::meeting_data_of(json, Some(&self.tag)) {
            self.meeting_data = Some(md);
        }
    }

    /// Leave the conversation (`POST links.leave`).
    pub async fn leave(self) -> Result<()> {
        let link = self.leave_link.clone().unwrap_or_else(|| {
            let (path, query) = self
                .controller
                .split_once('?')
                .unwrap_or((&self.controller, ""));
            let path = path.trim_end_matches('/');
            if query.is_empty() {
                format!("{path}/leave")
            } else {
                format!("{path}/leave?{query}")
            }
        });
        cc_post(
            &self.http,
            &self.skype_token(),
            &link,
            &leave_body(&self.me),
            "Leave the kept conversation",
        )
        .await?;
        tracing::info!("left the main meeting's conversation");
        Ok(())
    }
}

/// Join a meeting's conversation again without a call, at its own URL
/// (`conversation_url`, from the call we just left there): see
/// [`KeptConversation`].
pub async fn keep_conversation(
    join_url: &str,
    link: &MeetingLink,
    conversation_url: &str,
) -> Result<KeptConversation> {
    let config = Config::load()?;
    let ic3_token = super::consumer::calling_token(&config).context("No calling (IC3) token")?;
    let skype_token = config.get_skype_token().context("Not signed in")?.token;
    let oid = config
        .object_id()
        .context("Signed-in user has no object id")?;
    let tenant_id = super::consumer::tenant_or_none(&config)?;
    let display_name = config.display_name().unwrap_or_default();
    // (The push channel waited for when it hasn't connected yet.)
    let (surl, endpoint_id) = crate::trouter::endpoint_for_call().await?;
    let tag = new_call_tag();
    let surl = format!("{}/x{tag}/", surl.trim_end_matches('/'));
    let caller_mri = config.self_mri().context("Signed-in user has no MRI")?;
    let participant_id = uuid::Uuid::new_v4().to_string();
    let chain_id = uuid::Uuid::new_v4().to_string();
    let message_id = uuid::Uuid::new_v4().to_string();
    let params = signaling::ConversationCallParams {
        ic3_token: &ic3_token,
        trouter_surl: &surl,
        caller_mri: &caller_mri,
        caller_display_name: &display_name,
        endpoint_id: &endpoint_id,
        participant_id: &participant_id,
        thread_id: &link.thread_id,
        chain_id: &chain_id,
        message_id: &message_id,
        caller_oid: &oid,
        tenant_id: &tenant_id,
    };
    let http = crate::auth::token_hosts::http_client();
    let organizer = link.organizer_id.as_deref().zip(link.tenant_id.as_deref());
    let (controller, leave_link) = signaling::join_conversation_without_call(
        &http,
        conversation_url,
        &params,
        &link.message_id,
        organizer,
    )
    .await?;
    tracing::info!(tag = %tag, "kept the main meeting's conversation (no call)");
    Ok(KeptConversation {
        join_url: join_url.to_string(),
        link: link.clone(),
        controller,
        leave_link,
        me: serde_json::json!({
            "id": caller_mri,
            "displayName": display_name,
            "endpointId": endpoint_id,
            "participantId": participant_id,
            "languageId": "en-US",
        }),
        participant_id,
        tag,
        meeting_data: None,
        http,
        skype_token,
    })
}

/// Join a Teams meeting the way Teams' pre-join window does while it is
/// open (its preheat, Teams on the web 2026-11-16): the conversation, then
/// the call with `preheatProperties: 1`. The call and its media come up,
/// but nobody sees us (the roster leaves our endpoint out; held in a
/// lobby, only we see ourselves there) and nothing is sent or played.
/// The meeting's details arrive as for a real join (its dial-in, so
/// pre-join knows about Phone audio). [`OutgoingCall::join_preheated`]
/// then joins for real; [`OutgoingCall::leave`] cancels. `call_tag` is
/// the tag for its callback URLs, so its events can be told apart before
/// it resolves.
pub async fn preheat_meeting(
    link: &MeetingLink,
    call_tag: &str,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    // A meeting named neither by its thread nor by its ID would be a new,
    // empty meeting of our own: the conversation service starts one for a
    // join that names nothing.
    if !link.names_a_meeting() {
        bail!("The link names no meeting");
    }
    start(
        &link.thread_id,
        Target::MeetingPreheat(link, call_tag),
        cancel,
    )
    .await
}

/// Teams' ECS `meetingJoin.joinOngoingMeetingInPreheatedFlow` (Teams
/// desktop's preheatService, read from its bundles 2026-11-17; default off,
/// on in ost-test1's settings): a pre-join's preheat of a meeting whose
/// call is going on joins that call (`call.join({conversationUrl,
/// conversationId})`, the active call Teams knows from the meeting chat's
/// `awareness_conversationLiveState`) instead of starting one
/// (`call.start`, the conversation first, then the call to it).
/// The `meetingData` a pre-join's preheat joins with: the going-on call's
/// (its liveness entry names it), else the link's own (a short
/// `…/meet/<ID>?p=…` link or Join with an ID: the meeting is known only by
/// its ID and passcode, so its conversation is joined by them, as Teams'
/// MeetingData join). Without it the preheat named no meeting and the
/// conversation service started a new one, which Join now then joined
/// (OST alone in a meeting of its own, the link's meeting going on
/// elsewhere).
fn preheat_meeting_data(
    live: Option<&serde_json::Value>,
    link: &MeetingLink,
) -> Option<serde_json::Value> {
    live.cloned().or_else(|| link.meeting_data.clone())
}

fn preheat_joins_ongoing() -> bool {
    crate::api::ecs::setting("meetingJoin", "joinOngoingMeetingInPreheatedFlow")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Where an ongoing call is joined: its conversation's URL (a service
/// link) and the meeting's `meetingData` the liveness entry names.
fn ongoing_join(live: &crate::api::LiveCall) -> Option<(&str, Option<&serde_json::Value>)> {
    super::incoming::is_service_link(&live.conversation_url)
        .then_some((live.conversation_url.as_str(), live.meeting_data.as_ref()))
}

/// Join with an ID: the meeting a meeting ID and passcode stand for, as
/// Teams' calling stack finds it (the conversation joined with
/// `meetingData {meetingCode, passcode, meetingUrl}`, then left), as a
/// join link OST's pre-join and join take.
pub async fn resolve_meeting_id(meeting_id: &str, passcode: &str) -> Result<(MeetingLink, String)> {
    let code: String = meeting_id.chars().filter(|c| !c.is_whitespace()).collect();
    let pass: String = passcode.chars().filter(|c| !c.is_whitespace()).collect();
    if code.is_empty() || !code.bytes().all(|b| b.is_ascii_digit()) {
        bail!("Not a meeting ID");
    }
    let mut config = Config::load()?;
    if super::consumer::calling_token_stale(&config) {
        crate::auth::oauth::refresh()
            .await
            .context("Token refresh failed")?;
        config = Config::load()?;
    }
    let ic3_token = super::consumer::calling_token(&config).context("No calling (IC3) token")?;
    let oid = config
        .object_id()
        .context("Signed-in user has no object id")?;
    let tenant_id = super::consumer::tenant_or_none(&config)?;
    let display_name = config.display_name().unwrap_or_default();
    let epconv_url =
        super::consumer::conversation_service_url(&config, config.get_region_gtms().as_ref())
            .context("No conversation service URL")?;
    // (The push channel waited for when it hasn't connected yet.)
    let (surl, endpoint_id) = crate::trouter::endpoint_for_call().await?;
    let surl = format!("{}/x{}/", surl.trim_end_matches('/'), new_call_tag());
    let caller_mri = config.self_mri().context("Signed-in user has no MRI")?;
    let participant_id = uuid::Uuid::new_v4().to_string();
    let chain_id = uuid::Uuid::new_v4().to_string();
    let message_id = uuid::Uuid::new_v4().to_string();
    let params = signaling::ConversationCallParams {
        ic3_token: &ic3_token,
        trouter_surl: &surl,
        caller_mri: &caller_mri,
        caller_display_name: &display_name,
        endpoint_id: &endpoint_id,
        participant_id: &participant_id,
        thread_id: "",
        chain_id: &chain_id,
        message_id: &message_id,
        caller_oid: &oid,
        tenant_id: &tenant_id,
    };
    let by_code = MeetingLink::by_code(&code, &pass);
    let data = by_code.meeting_data.clone().unwrap_or_default();
    let (thread, organizer, tenant, subject) = signaling::resolve_meeting_code(
        &crate::auth::token_hosts::http_client(),
        &epconv_url,
        &params,
        &data,
    )
    .await?;
    // The lobby holds us: the meeting names no thread until we're let
    // in, so it's joined by its meetingData, as Teams joins it.
    let Some(thread) = thread else {
        tracing::info!("join with an ID: no thread before the lobby; joining by meetingData");
        return Ok((by_code, subject));
    };
    Ok((
        MeetingLink {
            thread_id: thread,
            message_id: "0".into(),
            organizer_id: organizer,
            tenant_id: tenant,
            meeting_data: None,
        },
        subject,
    ))
}

/// Start or join a group chat's call (`19:…@thread.v2`), as Teams does:
/// Meet now (a huddle; members are nudged), Audio call (members are rung)
/// or Join (the chat's ongoing call).
pub async fn start_group_call(
    thread_id: &str,
    kind: signaling::GroupCallKind,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    if !is_group_chat(thread_id) {
        bail!("Not a group chat");
    }
    start(thread_id, Target::Group(kind), cancel).await
}

/// Start a meeting in a channel now (Teams' channel Meet now), or, from a
/// post's reply compose (Meet Now, `reply_root` the post), in that post's
/// thread: Teams keys that meeting by the post (its coordinates' messageId
/// and rootMessageId, `intentFromMeetupParameters`).
pub async fn start_channel_meeting(
    channel_id: &str,
    subject: &str,
    reply_root: Option<&str>,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    if !(channel_id.starts_with("19:") && channel_id.ends_with("@thread.tacv2")) {
        bail!("Not a channel");
    }
    if reply_root.is_some_and(|r| r.is_empty() || !r.bytes().all(|b| b.is_ascii_digit())) {
        bail!("Not a post");
    }
    start(
        channel_id,
        Target::ChannelMeeting(subject, reply_root),
        cancel,
    )
    .await
}

/// Teams' test call (Settings ▸ Devices ▸ Make a test call), as Teams'
/// `placeEchoBotCall`: make sure the chat with the Echo bot exists, start
/// a group call in it (scenario `UserInitiatedTestCall`, nobody rung) and
/// invite the bot, which plays its prompt, records you and plays it back.
pub async fn start_test_call(cancel: tokio::sync::oneshot::Receiver<()>) -> Result<OutgoingCall> {
    let config = Config::load()?;
    let oid = config
        .object_id()
        .context("Signed-in user has no object id")?;
    let thread = signaling::echo_thread_id(&oid);
    let me = config.self_mri().context("Signed-in user has no MRI")?;
    // The chat with the bot is looked up (and made, the first time) while
    // the call gets its media ready; the call is placed once that's done
    // (TASK-0497).
    let chat = {
        let thread = thread.clone();
        tokio::spawn(async move {
            let made = async {
                let client = crate::api::client::TeamsClient::new().await?;
                crate::api::ensure_unique_chat(&client, &thread, &me, signaling::ECHO_BOT_MRI, None)
                    .await
            };
            if let Err(e) = made.await {
                tracing::warn!("Echo chat: {:#}", e);
            }
        })
    };
    start(&thread, Target::Echo(chat), cancel).await
}

/// Group chats (not meetings, channels or 1:1 chats).
/// Teams' addRoomParticipant request: our participant inviting the room
/// account to the meeting with Teams' invitation data (see
/// `OutgoingCall::add_room`).
#[allow(clippy::too_many_arguments)]
pub fn room_invite_body(
    from: &serde_json::Value,
    room_mri: &str,
    room_name: &str,
    thread_id: &str,
    message_id: Option<&str>,
    validation_code: Option<u16>,
    ultrasound: bool,
    meeting_info: Option<(String, String)>,
    links: serde_json::Value,
) -> serde_json::Value {
    let mut invitation = serde_json::json!({
        "proximitySource": if ultrasound { 2 } else { 1 },
        "deviceType": "computer",
        "autoAcceptAuthorization": validation_code.map(|c| serde_json::json!({ "token": c })),
    });
    if let Some((organizer, tenant)) = meeting_info {
        invitation["meetingInfo"] =
            serde_json::json!({ "organizerId": organizer, "tenantId": tenant });
    }
    serde_json::json!({
        "participants": {
            "from": from,
            "to": [{ "id": room_mri, "displayName": room_name }],
        },
        "participantInvitationData": { "invitationData": invitation },
        "groupContext": null,
        "groupChat": { "threadId": thread_id, "messageId": message_id },
        "links": links,
    })
}

pub fn is_group_chat(thread_id: &str) -> bool {
    thread_id.starts_with("19:")
        && thread_id.ends_with("@thread.v2")
        && !thread_id.starts_with("19:meeting_")
}

enum Target<'a> {
    /// A 1:1 call to this MRI; a video call when true.
    Person(&'a str, bool),
    /// A 1:1 (audio) call carrying a transfer's or an unpark's extras.
    PersonWith(&'a str, &'a signaling::CallExtras),
    /// A group chat's call: Meet now, Audio call or Join.
    Group(signaling::GroupCallKind),
    /// The meeting a join link names (its message id on the thread and
    /// its organizer), joined as `JoinHow` says.
    Meeting(&'a MeetingLink, JoinHow<'a>),
    /// The same meeting joined preheated (pre-join), with the callback tag
    /// to use.
    MeetingPreheat(&'a MeetingLink, &'a str),
    /// A new meeting in a channel (Meet now), with this title; in this
    /// post's thread when given (a reply's Meet Now).
    ChannelMeeting(&'a str, Option<&'a str>),
    /// Teams' test call with the Echo bot, once its chat is known to exist
    /// (the task that makes sure of it).
    Echo(tokio::task::JoinHandle<()>),
}

/// A join's media as it starts (before its first frame): held (preheated),
/// without audio. (Its mute is the caller's flag: `with_call_mute`.)
fn media_start(local: &mut super::webrtc_audio::LocalAudio, held: bool, no_audio: bool) {
    local.start_held = held;
    local.start_no_audio = no_audio;
}

async fn start(
    thread_id: &str,
    target: Target<'_>,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    start_tagged(thread_id, target, None, cancel).await
}

/// The push channel's endpoint for a call being placed. Before it has
/// connected (OST has just started, or its socket is reconnecting) the call
/// waits for it, as Teams' calls do (each call request's `waitForTrouter`
/// step), showing as calling meanwhile; up to [`crate::trouter::ENDPOINT_WAIT`],
/// and Leave (`cancel`) stops the wait (TASK-0803).
async fn push_channel(cancel: &mut tokio::sync::oneshot::Receiver<()>) -> Result<(String, String)> {
    tokio::select! {
        // (One already there goes first.)
        biased;
        endpoint = crate::trouter::endpoint_for_call() => endpoint,
        _ = cancel => bail!("Call cancelled"),
    }
}

/// This call's own callback tag: a pre-join's given one; going back into
/// the conversation we kept, its callbacks' tag, so its conversation's
/// events and the call's are one call's; else the one given, or a new one.
fn call_tag_for(target: &Target<'_>, given: Option<String>) -> String {
    match target {
        Target::MeetingPreheat(_, tag) => tag.to_string(),
        Target::Meeting(_, JoinHow { kept: Some(k), .. }) => k.tag.clone(),
        _ => given.unwrap_or_else(new_call_tag),
    }
}

/// Our participant id in the call: into the conversation we kept, the
/// participant we are there; else a new one.
fn participant_id_for(target: &Target<'_>) -> String {
    match target {
        Target::Meeting(_, JoinHow { kept: Some(k), .. }) => k.participant_id.clone(),
        _ => uuid::Uuid::new_v4().to_string(),
    }
}

/// The call's chain id: joining a call that's going on (a meeting's, or a
/// chat's), Teams uses that call's id, the call's id for everyone in it
/// (shares are tagged with it). A new call gets a new id.
fn chain_id_for(ongoing_call_id: Option<&str>) -> String {
    ongoing_call_id
        .filter(|id| !id.is_empty())
        .map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_string)
}

/// What a call's target decides before the call is placed.
#[derive(Debug, Default, PartialEq, Eq)]
struct TargetPlan {
    /// Receive slots and a data line in the offer, as Teams offers for
    /// meetings and group calls (others' video comes as the media control
    /// plane asks), with video built in. 1:1 calls offer video their own
    /// way (Teams' calls do).
    meeting_media: bool,
    /// The call joins one that may be going on (a meeting's, or a chat's
    /// Join), whose id is then the chain id. A meeting known only by its
    /// ID has no thread to look up.
    joins_ongoing: bool,
    /// A group call names the chat's members (rung, or nudged for Meet
    /// now), from the chat as last read, as Teams does. Without them the
    /// call service would make it an ad hoc meeting that rings nobody.
    rings_members: bool,
    /// The meeting's message id on its thread (the call's group message).
    meeting_message_id: Option<String>,
    /// Joined preheated (the pre-join): held from its first frame.
    preheat: bool,
    /// Joined without the computer's audio: held from its first frame.
    without_audio: bool,
    /// A meeting's join, preheated or not.
    meeting_join: bool,
}

impl TargetPlan {
    /// The plan for a call to `target` in `thread_id` (empty for a meeting
    /// known only by its ID), `video` when OST is built with video.
    fn of(thread_id: &str, target: &Target<'_>, video: bool) -> Self {
        Self {
            meeting_media: video && !matches!(target, Target::Person(..) | Target::PersonWith(..)),
            joins_ongoing: !thread_id.is_empty()
                && matches!(
                    target,
                    Target::Meeting(..)
                        | Target::MeetingPreheat(..)
                        | Target::Group(signaling::GroupCallKind::Join)
                ),
            rings_members: matches!(
                target,
                Target::Group(signaling::GroupCallKind::Ring | signaling::GroupCallKind::Huddle)
            ),
            meeting_message_id: match target {
                Target::Meeting(link, _) | Target::MeetingPreheat(link, _) => {
                    Some(link.message_id.clone())
                }
                _ => None,
            },
            preheat: matches!(target, Target::MeetingPreheat(..)),
            without_audio: matches!(
                target,
                Target::Meeting(
                    _,
                    JoinHow {
                        without_audio: true,
                        ..
                    }
                )
            ),
            meeting_join: matches!(target, Target::Meeting(..) | Target::MeetingPreheat(..)),
        }
    }
}

/// What a placed call keeps from the service's answer to its create or
/// join request: the conversation's links and the meeting's details.
struct CallLinks {
    leave_url: Option<String>,
    state_links: (Option<String>, Option<String>),
    all_participants: Option<String>,
    admit_links: (Option<String>, Option<String>),
    remove_link: Option<String>,
    controller: Option<String>,
    invite_url: Option<String>,
    mute_link: Option<String>,
    unmute_link: Option<String>,
    metadata_link: Option<String>,
    add_participant_link: Option<String>,
    meeting_states_link: Option<String>,
    add_modality_link: Option<String>,
    content_link: Option<String>,
    group_message_id: Option<String>,
    dial_in: Option<super::phone_audio::DialIn>,
    phone_audio: super::phone_audio::PhoneAudio,
    timers: super::meeting_timer::Timers,
    notes_organizer: String,
    notes: super::meeting_notes::Notes,
    lobby_thread: Option<String>,
    message_link: Option<String>,
    endpoint_state: Option<(String, std::sync::atomic::AtomicU64)>,
    properties_link: Option<String>,
    role_link: Option<String>,
    settings_link: Option<String>,
    capability: Option<super::meeting_options::MeetingCapability>,
}

impl CallLinks {
    /// The links and details a call keeps from the service's answer to its
    /// create or join request (`body`), read before the callee answers.
    fn read(body: &str, meeting_join: bool, meeting_message_id: Option<String>) -> Self {
        let leave_url = leave_link(body);

        let state_links = (
            conversation_link(body, "publishState"),
            conversation_link(body, "removeState"),
        );
        let all_participants = conversation_link(body, "getAllParticipants");
        let admit_links = (
            conversation_link(body, "admit"),
            conversation_link(body, "admitAll"),
        );
        let remove_link = conversation_link(body, "removeParticipant");
        let controller = controller_link(body);
        let invite_url = invite_url(body);
        let mute_link = conversation_link(body, "mute");
        let unmute_link = conversation_link(body, "unmute");
        let metadata_link = conversation_link(body, "updateEndpointMetadata");
        let add_participant_link = conversation_link(body, "addParticipant");
        let meeting_states_link = conversation_link(body, "updateMeetingStates");
        let add_modality_link = conversation_link(body, "addParticipantAndModality");
        let content_link = conversation_link(body, "addModality");
        tracing::info!(content = content_link.is_some(), "content sharing link");
        let group_message_id = meeting_message_id.or_else(|| group_chat_field(body, "messageId"));
        let (dial_in, phone_audio) = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .map(|v| {
                let p = super::phone_audio::phone_audio(&v, false).unwrap_or_default();
                let d = super::phone_audio::dial_in(&v);
                tracing::info!(
                    available = p.available,
                    dial_in = p.dial_in,
                    dial_out = p.dial_out,
                    details = d.is_some(),
                    "phone audio"
                );
                (d, p)
            })
            .unwrap_or_default();
        let timers = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| {
                let t = super::meeting_timer::Timers::find(&v)?.clone();
                super::meeting_timer::Timers::from_state(&t, &Default::default())
            })
            .unwrap_or_default();
        let notes_organizer = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| meeting_organizer(&v))
            .unwrap_or_default();
        let notes = {
            let mut n = super::meeting_notes::Notes::default();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
                n.apply(&v);
                tracing::debug!(details = %super::meeting_notes::debug_summary(&v), "meeting join: notes states");
                tracing::info!(
                    collab = v
                        .pointer("/conversationResponse/meetingDetails/collabDetails")
                        .or_else(|| v.pointer("/meetingDetails/collabDetails"))
                        .is_some(),
                    notes = !n.resource_uri.is_empty(),
                    "meeting join: notes"
                );
            }
            n
        };
        if meeting_join && let Some(i) = body.find("\"breakoutDetails\"") {
            let tail: String = body[i..].chars().take(1200).collect();
            tracing::debug!(details = %tail, "meeting join: breakout details");
        }
        let lobby_thread = group_chat_field(body, "lobbyThreadId");
        tracing::debug!(?lobby_thread, "meeting lobby chat");
        let message_link = conversation_link(body, "sendMessage");
        let endpoint_state = conversation_link(body, "updateEndpointState")
            .map(|l| (l, std::sync::atomic::AtomicU64::new(0)));
        tracing::info!(has_invite = invite_url.is_some(), "meeting link");
        tracing::info!(
            has_controller = controller.is_some(),
            "conversation controller"
        );
        let properties_link = conversation_link(body, "updateParticipantProperties");
        let role_link = conversation_link(body, "updateParticipantRole");
        let settings_link = conversation_link(body, "updateMeetingSettings");
        if meeting_join {
            let names: Vec<String> = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| {
                    v.pointer("/links")
                        .or_else(|| v.pointer("/conversationResponse/links"))
                        .and_then(|l| l.as_object())
                        .map(|o| o.keys().cloned().collect())
                })
                .unwrap_or_default();
            tracing::info!(?names, "conversation links");
        }
        let capability = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| super::meeting_options::meeting_capability(&v));
        tracing::info!(
            ?capability,
            has_settings = settings_link.is_some(),
            "meeting capability"
        );
        Self {
            leave_url,
            state_links,
            all_participants,
            admit_links,
            remove_link,
            controller,
            invite_url,
            mute_link,
            unmute_link,
            metadata_link,
            add_participant_link,
            meeting_states_link,
            add_modality_link,
            content_link,
            group_message_id,
            dial_in,
            phone_audio,
            timers,
            notes_organizer,
            notes,
            lobby_thread,
            message_link,
            endpoint_state,
            properties_link,
            role_link,
            settings_link,
            capability,
        }
    }
}

/// A town hall's attendee isn't answered: the roster puts our endpoint in
/// the meeting's stream (Teams' configureStreamingMode).
fn streaming_acceptance(
    json: &serde_json::Value,
    caller_mri: &str,
    endpoint_id: &str,
) -> Option<Acceptance> {
    super::live_stream::self_streaming(json, caller_mri, endpoint_id).map(|lobby| Acceptance {
        streaming: true,
        in_lobby: lobby,
        stream_roster: Some(json.clone()),
        ..Default::default()
    })
}

/// One of the call's events while it waits for the answer: the answer (or
/// the stream a town hall's attendee is put in), the call's failure, or
/// None while it goes on waiting. `me` is our MRI and endpoint id.
fn waiting_step(
    json: &str,
    call_tag: &str,
    meeting_join: bool,
    me: (&str, &str),
    early: &mut Option<Acceptance>,
) -> Option<Result<Acceptance>> {
    // Another call's events (the meeting we're moving out of, or the main
    // meeting held under a breakout room) aren't ours.
    if is_other_calls_event(json, call_tag) {
        return None;
    }
    if meeting_join
        && json.contains("rosterUpdate")
        && let Some(a) = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| streaming_acceptance(&v, me.0, me.1))
    {
        tracing::info!(
            lobby = a.in_lobby,
            "the meeting streams to us (a town hall's attendee): streaming mode"
        );
        return Some(Ok(a));
    }
    tracing::debug!(payload = %json, "placed call: event while waiting for the answer");
    match read_answer(json)? {
        Ok(a) => answer_step(early, a).map(Ok),
        Err(reason) => Some(Err(match CallEnded::from_event(json) {
            Some(end) => {
                tracing::info!(code = end.code, sub_code = end.sub_code, phrase = %end.phrase, "the call ended before it was answered");
                anyhow::Error::new(end)
            }
            None => anyhow::anyhow!("{reason}"),
        })),
    }
}

/// A placed call once the callee has answered, as `start_tagged` holds it.
struct Placed<'a> {
    /// The service's answer to the create or join request.
    response: &'a str,
    params: &'a signaling::ConversationCallParams<'a>,
    call_tag: String,
    http: reqwest::Client,
    skype_token: String,
    meeting_media: bool,
    preheat: bool,
    links: CallLinks,
    /// The callbacks the create or join request registered (TASK-0914).
    registered: serde_json::Value,
}

impl Placed<'_> {
    /// The call, once the callee answered (`acceptance`), with its media
    /// (None for a stream's watcher, or media that didn't connect).
    fn answered(self, acceptance: Acceptance, media: Option<WebRtcAudioSession>) -> OutgoingCall {
        let Placed {
            response,
            params,
            call_tag,
            http,
            skype_token,
            meeting_media,
            preheat,
            links,
            registered,
        } = self;
        let thread_id = params.thread_id;
        let CallLinks {
            leave_url,
            state_links,
            all_participants,
            admit_links,
            remove_link,
            controller,
            invite_url,
            mute_link,
            unmute_link,
            metadata_link,
            add_participant_link,
            meeting_states_link,
            add_modality_link,
            content_link,
            group_message_id,
            dial_in,
            phone_audio,
            timers,
            notes_organizer,
            notes,
            lobby_thread,
            message_link,
            endpoint_state,
            properties_link,
            role_link,
            settings_link,
            capability,
        } = links;
        OutgoingCall {
            media_descriptions: acceptance
                .media_descriptions
                .clone()
                .filter(|_| meeting_media)
                .map(|l| (l, std::sync::atomic::AtomicU64::new(1))),
            leg_move: LegMove::default(),
            joined_roster: super::roster::joined(response),
            joined_compliance: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .as_ref()
                .map(super::compliance::compliance_recordings)
                .unwrap_or_default(),
            reduced_bots: Vec::new(),
            departed_bots: Vec::new(),
            call_id: params.chain_id.to_string(),
            call_tag,
            tags: MediaTags::default(),
            http,
            skype_token,
            end_url: acceptance.end,
            call_leg: acceptance.call_leg,
            media,
            me: (
                serde_json::json!({
                    "id": params.caller_mri,
                    "displayName": params.caller_display_name,
                    "endpointId": params.endpoint_id,
                    "participantId": params.participant_id,
                    "languageId": "en-US",
                }),
                signaling::trouter_callback(
                    params.trouter_surl,
                    params.endpoint_id,
                    "call/mediaAcknowledgement/",
                ),
            ),
            callbacks: (
                params.trouter_surl.to_string(),
                params.endpoint_id.to_string(),
            ),
            hold_link: acceptance.hold,
            resume_link: None,
            transfer_link: acceptance.transfer,
            replace_link: acceptance.replace,
            answered_by: acceptance.answered_by,
            renegotiation_link: acceptance
                .renegotiation
                .filter(|l| super::incoming::is_service_link(l)),
            remote_legs: std::collections::HashMap::new(),
            state_links,
            hand: None,
            sign_state_id: None,
            state_seq: 0,
            all_participants,
            admit_links,
            remove_link,
            properties_link,
            role_link,
            settings_link,
            notification_link: conversation_link(response, "notificationLinks"),
            registered,
            relinked: Relinked::at((
                params.trouter_surl.to_string(),
                params.endpoint_id.to_string(),
            )),
            group_links: (
                conversation_link(response, "joinMeetingGroup"),
                conversation_link(response, "leaveMeetingGroup"),
            ),
            interpretation: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .and_then(|v| super::ai_interpreter::meeting_state(&v))
                .unwrap_or_default(),
            capability: capability.unwrap_or_default(),
            recorder: serde_json::from_str::<serde_json::Value>(response)
                .map(|v| super::recorder::Tracker::from_join(&v))
                .unwrap_or_default(),
            meet_now: serde_json::from_str::<serde_json::Value>(response)
                .is_ok_and(|v| super::meeting_options::is_meet_now(&v)),
            recording_consent: serde_json::from_str::<serde_json::Value>(response)
                .map(|v| {
                    let d = super::recording_consent::details(&v).unwrap_or_default();
                    let c = super::recording_consent::own_consent(&v, params.caller_mri)
                        .unwrap_or_default();
                    tracing::info!(
                        enabled = d.enabled,
                        actively_required = d.actively_required,
                        recap = d.recap,
                        ai_archive = d.ai_archive,
                        ?c,
                        raw = ?v.pointer("/meetingDetails/recordingConsentDetails"),
                        "recording consent at join"
                    );
                    (d, c)
                })
                .unwrap_or_default(),
            ai_indicator: serde_json::from_str::<serde_json::Value>(response).is_ok_and(|v| {
                let shown = super::meeting_options::shows_ai_indicator(&v);
                tracing::info!(
                    shown,
                    kind = v
                        .pointer("/meetingDetails/meetingType")
                        .and_then(|t| t.as_str())
                        .unwrap_or(""),
                    channel = v
                        .pointer("/meetingDetails/isChannelMeeting")
                        .and_then(|t| t.as_bool())
                        .unwrap_or(false),
                    private = v
                        .pointer("/meetingDetails/isPrivateMeeting")
                        .and_then(|t| t.as_bool())
                        .unwrap_or(false),
                    "AI indicator"
                );
                shown
            }),
            meeting_info: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .and_then(|v| {
                    let keys: Vec<String> =
                        ["/meetingDetails", "/conversationResponse/meetingDetails"]
                            .iter()
                            .find_map(|p| v.pointer(p).and_then(|d| d.as_object()))
                            .map(|o| o.keys().cloned().collect())
                            .unwrap_or_default();
                    super::meeting_info::from_join_response(&v).inspect(|i| {
                        tracing::info!(
                            subject = !i.title.is_empty(),
                            instance_subject = !i.instance_subject.is_empty(),
                            ?keys,
                            "meeting info from the join"
                        )
                    })
                }),
            artifacts_link: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .and_then(|v| super::transcript::artifacts_link(&v)),
            controller,
            invite_url,
            mute_link,
            metadata_link,
            add_participant_link,
            meeting_states_link,
            event: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .and_then(|v| super::live_event::live_event(&v))
                .unwrap_or_default(),
            live_state_link: conversation_link(response, "updateMeetingLiveState"),
            layout_link: conversation_link(response, "setMeetingLayout"),
            layout_seq: 0,
            add_modality_link,
            content_link,
            my_content: None,
            joined_content: Default::default(),
            dial_in,
            phone_audio,
            call_me: None,
            room_pending: None,
            invited: Vec::new(),
            group_message_id,
            timers,
            notes,
            notes_organizer,
            // Joined by the meeting's ID: its chat as the join names it (in
            // the lobby, not until we're let in).
            thread_id: if thread_id.is_empty() {
                group_chat_field(response, "threadId")
                    .filter(|t| t.starts_with("19:"))
                    .unwrap_or_default()
            } else {
                thread_id.to_string()
            },
            unmute_link,
            lobby_thread,
            server_muted: std::sync::atomic::AtomicBool::new(false),
            message_link,
            endpoint_state,
            in_lobby: {
                let held = endpoint_in_lobby(response, params.endpoint_id);
                tracing::info!(
                    held,
                    acceptance_without_modalities = acceptance.in_lobby,
                    "lobby check"
                );
                held
            },
            meeting_started: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .and_then(|v| {
                    [
                        "/state/isMeetingActivated",
                        "/conversationResponse/state/isMeetingActivated",
                    ]
                    .iter()
                    .find_map(|p| v.pointer(p).and_then(|b| b.as_bool()))
                })
                .unwrap_or(true),
            group_call: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .is_some_and(|v| super::incoming::is_group_call(&v)),
            leave_link: leave_url,
            streaming: acceptance.streaming,
            stream: acceptance
                .stream_roster
                .clone()
                .or_else(|| serde_json::from_str::<serde_json::Value>(response).ok())
                .and_then(|v| super::live_stream::streams(&v, params.caller_mri))
                .map(|all| super::live_stream::choose_as_teams(&all)),
            preheated: preheat,
            joined_details: serde_json::from_str::<serde_json::Value>(response)
                .ok()
                .and_then(|v| {
                    ["/meetingDetails", "/conversationResponse/meetingDetails"]
                        .iter()
                        .find_map(|p| v.pointer(p).cloned())
                })
                .map(|d| serde_json::json!({ "meetingDetails": d })),
            join_checks: serde_json::from_str::<serde_json::Value>(response)
                .map(|v| super::join_checks::join_checks(&v, params.caller_mri))
                .unwrap_or_default(),
            ops: OpQueue::default(),
        }
    }
}

async fn start_tagged(
    thread_id: &str,
    target: Target<'_>,
    call_tag: Option<String>,
    mut cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<OutgoingCall> {
    let mut config = Config::load()?;
    if config.get_skype_token().is_none_or(|t| t.is_expired())
        || super::consumer::calling_token_stale(&config)
    {
        crate::auth::oauth::refresh()
            .await
            .context("Token refresh failed")?;
        config = Config::load()?;
    }
    let skype_token = config.get_skype_token().context("Not signed in")?.token;
    let ic3_token = super::consumer::calling_token(&config).context("No calling (IC3) token")?;
    let oid = config
        .object_id()
        .context("Signed-in user has no object id")?;
    let tenant_id = super::consumer::tenant_or_none(&config)?;
    let display_name = config.display_name().unwrap_or_default();
    let epconv_url =
        super::consumer::conversation_service_url(&config, config.get_region_gtms().as_ref())
            .context("No conversation service URL")?;
    let (surl, endpoint_id) = push_channel(&mut cancel).await?;
    // This call's own callback base (`…/x<tag>/callAgent/…`): its events
    // say which call they're for, so a meeting we're leaving while joining
    // the next (breakout rooms) can't end the new one.
    let call_tag = call_tag_for(&target, call_tag);
    let TargetPlan {
        meeting_media,
        joins_ongoing,
        rings_members,
        meeting_message_id,
        preheat,
        without_audio,
        meeting_join,
    } = TargetPlan::of(thread_id, &target, cfg!(feature = "video"));
    let surl = format!("{}/x{call_tag}/", surl.trim_end_matches('/'));

    let mut local = LocalAudio::prepare().await?;
    let offer = if let (Target::Person(_, video), true) = (&target, cfg!(feature = "video")) {
        local.receive_video = true;
        local.camera_on = *video;
        local.offer_sdp_with_video()
    } else if meeting_media {
        local.receive_video = true;
        local.meeting = true;
        local.offer_sdp_meeting()
    } else {
        local.offer_sdp()
    };
    // Logged (and dumped) as it goes, so a call the service turns down at
    // once still shows what we offered.
    super::incoming::debug_dump("sdp-call-offer", &offer);
    let caller_mri = config.self_mri().context("Signed-in user has no MRI")?;
    let participant_id = participant_id_for(&target);
    let ongoing = if joins_ongoing {
        match crate::api::client::TeamsClient::new().await {
            Ok(client) => crate::api::thread_live_call(&client, thread_id)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!("Ongoing call unknown: {:#}", e);
                    None
                }),
            Err(e) => {
                tracing::warn!("Ongoing call unknown: {:#}", e);
                None
            }
        }
    } else {
        None
    };
    let chain_id = chain_id_for(ongoing.as_ref().map(|c| c.call_id.as_str()));
    let message_id = uuid::Uuid::new_v4().to_string();
    let params = signaling::ConversationCallParams {
        ic3_token: &ic3_token,
        trouter_surl: &surl,
        caller_mri: &caller_mri,
        caller_display_name: &display_name,
        endpoint_id: &endpoint_id,
        participant_id: &participant_id,
        thread_id,
        chain_id: &chain_id,
        message_id: &message_id,
        caller_oid: &oid,
        tenant_id: &tenant_id,
    };
    let http = crate::auth::token_hosts::http_client();

    // Listen before placing the call so the answer cannot be missed.
    let mut events = event_hub::subscribe();
    // A chat whose members can't be read fails the call (TargetPlan's
    // `rings_members`).
    let members: Vec<String> = if rings_members {
        let client = crate::api::client::TeamsClient::new()
            .await
            .context("Group members unavailable")?;
        crate::api::files::call_member_mris(&client, thread_id)
            .await
            .context("Group members unavailable")?
            .into_iter()
            .take(MAX_RING)
            .collect()
    } else {
        Vec::new()
    };
    // A request the call sent without waiting for its HTTP answer (the
    // echo bot's invite): see `failure_of` and `finish_late`.
    let mut invite: Option<tokio::task::JoinHandle<Result<()>>> = None;
    let (created, _joined) = match target {
        Target::Person(callee, _) => {
            signaling::create_1to1_call_to(&http, &epconv_url, &params, &offer, Some(callee))
                .await?
        }
        Target::PersonWith(callee, extras) => {
            signaling::create_1to1_call_with(&http, &epconv_url, &params, &offer, callee, extras)
                .await?
        }
        Target::Group(kind) => {
            signaling::create_group_call(&http, &epconv_url, &params, &offer, &members, kind)
                .await?
        }
        Target::Meeting(link, how) => {
            let organizer = link.organizer_id.as_deref().zip(link.tenant_id.as_deref());
            let opts = signaling::MeetingJoinOptions {
                preheat: false,
                meeting_data_wait: how.meeting_data_wait,
                // A meeting known by its ID only: its meetingData (Teams'
                // MeetingData join).
                meeting_data: how
                    .kept
                    .and_then(|k| k.meeting_data.clone())
                    .or_else(|| link.meeting_data.clone()),
                conversation_url: how.kept.map(|k| k.controller.as_str()),
                as_attendee: how.as_attendee,
                answers: how.answers.cloned(),
            };
            signaling::join_meeting(
                &http,
                &epconv_url,
                &params,
                &offer,
                &link.message_id,
                organizer,
                &opts,
            )
            .await?
        }
        Target::MeetingPreheat(link, _) => {
            let organizer = link.organizer_id.as_deref().zip(link.tenant_id.as_deref());
            // A meeting whose call is going on: with Teams' ECS
            // joinOngoingMeetingInPreheatedFlow (on for ost-test1) the
            // preheat joins that call where it is, as Teams' join of an
            // ongoing meeting does (preheatService joinExistingCall).
            let live = preheat_joins_ongoing()
                .then_some(ongoing.as_ref())
                .flatten()
                .and_then(ongoing_join);
            let opts = signaling::MeetingJoinOptions {
                preheat: true,
                conversation_url: live.map(|(url, _)| url),
                meeting_data: preheat_meeting_data(live.and_then(|(_, md)| md), link),
                ..Default::default()
            };
            if live.is_some() {
                tracing::info!(
                    "pre-join: the meeting is going on; preheating its call where it is"
                );
            }
            signaling::join_meeting(
                &http,
                &epconv_url,
                &params,
                &offer,
                &link.message_id,
                organizer,
                &opts,
            )
            .await?
        }
        Target::ChannelMeeting(subject, reply_root) => {
            signaling::create_channel_meeting(
                &http,
                &epconv_url,
                &params,
                &offer,
                subject,
                reply_root,
            )
            .await?
        }
        Target::Echo(chat) => {
            // (A failed check was logged; the call goes on as before.)
            let _ = chat.await;
            let created = signaling::create_echo_call(&http, &epconv_url, &params, &offer).await?;
            // The bot's callAcceptance comes through the push channel
            // about 0.4 s after the invite, its HTTP answer (202) about 8 s
            // after it (TASK-0497): the answer is awaited below alongside
            // the acceptance, not before it.
            let send = signaling::invite_echo_bot_request(
                &http,
                &created.0.conversation_controller,
                &params,
            )?;
            invite = Some(tokio::spawn(send));
            created
        }
    };
    let links = CallLinks::read(&created.response_body, meeting_join, meeting_message_id);
    tracing::info!(members = members.len(), "group call members named");
    tracing::info!("call placed; waiting for the answer");
    let joined_streaming = meeting_join
        .then(|| serde_json::from_str::<serde_json::Value>(&created.response_body).ok())
        .flatten()
        .and_then(|v| streaming_acceptance(&v, params.caller_mri, params.endpoint_id));

    let wait_answer = async {
        if let Some(a) = joined_streaming {
            return Ok(a);
        }
        // An early mediaAnswer (Teams desktop sends one as soon as it
        // rings) is provisional: the call is answered only by the
        // callAcceptance after it, which carries the call's links (callLeg,
        // end, renegotiation). The callee still rings meanwhile and runs no
        // DTLS until it accepts, so the call keeps ringing until then (or
        // RING_TIMEOUT), as Teams' does (TASK-0478).
        let mut early: Option<Acceptance> = None;
        loop {
            let ev = events.recv().await;
            let ev = match ev {
                Ok(ev) => ev,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(e) => bail!("Push channel closed: {e}"),
            };
            if ev.kind != EventKind::Call {
                continue;
            }
            let me = (params.caller_mri, params.endpoint_id);
            if let Some(answered) = waiting_step(&ev.json, &call_tag, meeting_join, me, &mut early)
            {
                return answered;
            }
        }
    };
    // Withdrawn before an answer: leave the conversation as Teams does, so
    // the callee stops ringing.
    let withdraw = |code: u16, reason: &'static str| {
        let (http, params, leave_url) = (&http, &params, links.leave_url.as_deref());
        async move {
            match leave_url {
                Some(url) => {
                    if let Err(e) = signaling::leave_conversation(http, url, params, code).await {
                        tracing::warn!("Withdrawing the call failed: {:#}", e);
                    }
                }
                None => tracing::warn!("No leave link; the callee may keep ringing"),
            }
            anyhow::anyhow!(reason)
        }
    };
    let acceptance = tokio::select! {
        answer = wait_answer => answer,
        // The invite was refused (or never reached the service) before an
        // answer: the call fails with its error, and we leave the
        // conversation it was placed in.
        e = failure_of(&mut invite) => {
            let _ = withdraw(0, "").await;
            Err(e)
        }
        _ = tokio::time::sleep(RING_TIMEOUT) => Err(withdraw(408, "No answer").await),
        _ = &mut cancel => Err(withdraw(487, "Call cancelled").await),
    };
    let acceptance = match acceptance {
        Ok(a) => a,
        Err(e) => {
            // The call request is out: its answer can still come after the
            // conversation ended or we withdrew, and would leave a call leg
            // behind. End any that does.
            end_late_leg(events, call_tag, http, skype_token);
            return Err(e);
        }
    };
    tracing::info!(in_lobby = acceptance.in_lobby, "callee answered");
    finish_late(invite, "Echo bot invite");

    // Teams acknowledges a meeting call's acceptance in its Trouter reply
    // only (captured joins, preheated or not, POST nothing to the
    // acknowledgement link); OST's reply carries the same links (with this
    // call's tag). Other calls are acknowledged here too, while the media
    // starts (ICE and DTLS don't wait on it; TASK-0497).
    let acknowledged = async {
        if let Some(ack) = &acceptance.acknowledgement
            && !meeting_join
            && let Err(e) = signaling::acknowledge_call_acceptance(&http, ack, &params).await
        {
            tracing::warn!("Acceptance acknowledgement failed: {:#}", e);
        }
    };
    // Teams posts nothing else to the call leg here (it is for keep-alives
    // and hang-up); a callback re-registration on it is not something the
    // web client does.

    super::incoming::debug_dump("sdp-call-answer", &acceptance.sdp);
    // TASK-0342 research: the processor's choice for our camera
    // (X-H264UC is 122) when a meeting offer puts it first. Any other call
    // sends H.264.
    #[cfg(feature = "video")]
    {
        let native = meeting_media && super::webrtc_audio::native_send();
        let pt = native
            .then(|| {
                super::webrtc_audio::answered_pt(&acceptance.sdp, super::meeting_media::CAMERA_MID)
            })
            .flatten();
        if native {
            tracing::info!(camera_pt = ?pt, "native send: the processor's answer");
        }
        super::webrtc_video::set_native_camera(pt == Some(super::webrtc_audio::PT_X_H264UC));
    }
    let parsed = if acceptance.streaming {
        None
    } else {
        WebRtcOffer::parse(&acceptance.sdp)
    };
    if let Some(answer) = &parsed {
        local.take_answered_twcc(answer);
    }
    // What we keep of our offer for re-answers: without the transport-wide
    // extension when the answer dropped it.
    let kept_offer = super::webrtc_audio::offer_to_keep(&offer, local.twcc);
    // Preheated: held from the first frame (as set_held below). Joined
    // without audio: without it from the first frame (it isn't a hold: a
    // resume mustn't bring it back).
    media_start(&mut local, preheat, without_audio);
    // Ok(None): a stream's watcher, which has no media of its own. An
    // error: the call's media didn't connect, and the call is ended below.
    let media = async {
        match parsed {
            None if acceptance.streaming => Ok(None),
            Some(answer) => match WebRtcAudioSession::start_as_offerer(local, answer.clone()).await
            {
                Ok(m) => {
                    m.set_local_sdp(&kept_offer);
                    // A 1:1 call's data line, when the callee took ours.
                    if !meeting_media {
                        m.open_answered_data_line(&offer, &acceptance.sdp);
                    }
                    // Preheated: Teams' call is muted with its speaker off
                    // until Join now. Joined without audio: so from the start.
                    if preheat {
                        m.set_held(true);
                    }
                    if without_audio {
                        m.set_no_audio(true);
                    }
                    // We asked for E2EE and the callee's answer said yes.
                    m.set_e2ee(
                        answer.e2ee
                            && offer
                                .lines()
                                .any(|l| l.trim_end() == super::webrtc_audio::E2EE_ATTRIBUTE),
                    );
                    Ok(Some(m))
                }
                Err(e) => Err(e),
            },
            // An acceptance with no media description at all (none came
            // before it either): kept as it was, without media.
            None if acceptance.sdp.trim().is_empty() => {
                tracing::warn!("Callee answered without media; no audio");
                Ok(None)
            }
            None => Err(anyhow::anyhow!("The answer has no DTLS-SRTP media")),
        }
    };
    let (media, ()) = tokio::join!(media, acknowledged);
    let (media, media_failed) = match media {
        Ok(m) => (m, None),
        Err(e) => (None, Some(e)),
    };

    let call = Placed {
        response: &created.response_body,
        params: &params,
        call_tag,
        http,
        skype_token,
        meeting_media,
        preheat,
        links,
        registered: created.registered.clone(),
    }
    .answered(acceptance, media);
    // Media that didn't connect (ICE, DTLS or SRTP setup failed): the call
    // is left, not kept connected with no sound either way.
    if let Some(e) = media_failed {
        tracing::warn!("call media failed, leaving the call: {e:#}");
        if let Err(h) = call.hang_up().await {
            tracing::info!("leaving after the media failed: {h:#}");
        }
        return Err(e.context("The call's media couldn't connect"));
    }
    Ok(call)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    /// Only the tags this process gave its calls are its calls' (TASK-0707:
    /// a kept chat endpoint can bring an earlier run's call events).
    #[test]
    fn a_call_tag_this_run_never_gave_out_isnt_issued() {
        use super::{call_tag_issued, new_call_tag, note_call_tag};
        let tag = new_call_tag();
        assert!(call_tag_issued(&tag));
        assert!(!call_tag_issued("0123456789ab"));
        note_call_tag("fedcba987654");
        assert!(call_tag_issued("fedcba987654"));
    }

    #[test]
    fn a_calls_pushes_reach_only_the_session_its_callbacks_name() {
        let ours = (
            "https://pub-ent-usea2-02-t.trouter.teams.microsoft.com:3443/v4/f/aaa/x1a2b/"
                .to_string(),
            "ep-1".to_string(),
        );
        let session = "https://pub-ent-usea2-02-t.trouter.teams.microsoft.com:3443/v4/f/aaa/";
        assert!(super::callbacks_name_endpoint(&ours, session, "ep-1"));
        assert!(super::callbacks_name_endpoint(
            &ours,
            session.trim_end_matches('/'),
            "ep-1"
        ));
        // A new session (another address, or the same address's endpoint
        // replaced): the call's pushes go elsewhere.
        let other = "https://pub-ent-usea2-02-t.trouter.teams.microsoft.com:3443/v4/f/bbb/";
        assert!(!super::callbacks_name_endpoint(&ours, other, "ep-1"));
        assert!(!super::callbacks_name_endpoint(&ours, session, "ep-2"));
        // An address that only starts like ours isn't ours.
        assert!(!super::callbacks_name_endpoint(
            &ours,
            "https://pub-ent-usea2-02-t.trouter.teams.microsoft.com:3443/v4/f/aa",
            "ep-1"
        ));
    }

    #[test]
    fn a_join_reply_settles_as_the_session_stands() {
        use super::super::content_sharing::Session;
        use std::collections::HashMap;
        let sent = Session {
            correlation_id: "c".into(),
            ..Default::default()
        };
        let joined = |now: Session| HashMap::from([("c".to_string(), now)]);
        // No update meanwhile: an unnumbered reply's state is taken.
        let mut map = joined(sent.clone());
        let reply = r#"{"sessionState":"{\"slide\":3}"}"#.to_string();
        let s = super::settle_join(&mut map, sent.clone(), Ok(reply.clone())).unwrap();
        assert_eq!(s.state, r#"{"slide":3}"#);
        // An update came meanwhile: it's newer than an unnumbered reply.
        let newer = Session {
            state: r#"{"slide":5}"#.into(),
            sequence: 4,
            ..sent.clone()
        };
        let mut map = joined(newer);
        let s = super::settle_join(&mut map, sent.clone(), Ok(reply)).unwrap();
        assert_eq!((s.state.as_str(), s.sequence), (r#"{"slide":5}"#, 4));
        // A numbered reply newer than the update wins.
        let reply = r#"{"sessionState":"{\"slide\":6}","sequenceNumber":7}"#.to_string();
        let s = super::settle_join(&mut map, sent.clone(), Ok(reply)).unwrap();
        assert_eq!((s.state.as_str(), s.sequence), (r#"{"slide":6}"#, 7));
        // A failed join forgets it; a join of an ended session is an error.
        assert!(super::settle_join(&mut map, sent.clone(), Err(anyhow::anyhow!("x"))).is_err());
        assert!(map.is_empty());
        assert!(super::settle_join(&mut map, sent, Ok("{}".into())).is_err());
    }

    #[test]
    fn room_invitation_as_teams_sends_it() {
        let b = room_invite_body(
            &serde_json::json!({"id": "8:orgid:me"}),
            "8:orgid:room",
            "OST Test Room",
            "19:meeting_x@thread.v2",
            Some("0"),
            Some(0x1234),
            false,
            Some(("o".into(), "t".into())),
            serde_json::json!({}),
        );
        assert_eq!(b["participants"]["to"][0]["id"], "8:orgid:room");
        let i = &b["participantInvitationData"]["invitationData"];
        assert_eq!(
            (i["proximitySource"].as_i64(), i["deviceType"].as_str()),
            (Some(1), Some("computer"))
        );
        assert_eq!(i["autoAcceptAuthorization"]["token"], 0x1234);
        assert_eq!(i["meetingInfo"]["tenantId"], "t");
        let b = room_invite_body(
            &serde_json::json!({}),
            "8:orgid:room",
            "",
            "19:x",
            None,
            None,
            true,
            None,
            serde_json::json!({}),
        );
        assert!(
            b["participantInvitationData"]["invitationData"]["autoAcceptAuthorization"].is_null()
        );
        assert_eq!(
            b["participantInvitationData"]["invitationData"]["proximitySource"],
            2
        );
    }

    use super::*;

    #[test]
    fn a_property_updates_result_says_whether_it_took() {
        // Teams' handleUpdateParticipantsPropertiesCompletion: code 0 is
        // success; anything else rejects (a rename then shows "Couldn't
        // update display name.").
        let event = serde_json::json!({
            "callAgentPath": "conversation/updateParticipantPropertiesStatus/",
            "body": { "operationId": "op-1", "participantInfos": [
                { "participant": { "id": "8:orgid:me", "key": "displayNameOverride" },
                  "transactionEnd": { "code": 403, "subCode": 5871, "phrase": "Renaming is disabled" } },
                { "participant": { "id": "8:orgid:me", "key": "screenSharerAttributes" },
                  "transactionEnd": { "code": 0, "phrase": "Success" } },
                { "participant": { "key": "displayNameOverride" }, "transactionEnd": { "code": 0 } }
            ] }
        })
        .to_string();
        let r = property_results(&event).unwrap();
        assert_eq!(r.len(), 2, "an entry without its participant is skipped");
        assert_eq!(
            r[0],
            PropertyResult {
                operation_id: "op-1".into(),
                participant: "8:orgid:me".into(),
                key: "displayNameOverride".into(),
                ok: false,
                phrase: "Renaming is disabled".into(),
            }
        );
        assert!(r[1].ok);
        assert_eq!(
            property_results(r#"{"callAgentPath":"conversation/rosterUpdate/","body":{}}"#),
            None
        );
        assert_eq!(PROPERTY_UPDATE_TIMEOUT.as_secs(), 45);
    }

    /// TASK-0497: the echo bot's invite runs alongside the wait for its
    /// acceptance. An acceptance that comes first wins and leaves the
    /// invite out; an invite that fails first fails the call with its
    /// error; one that succeeds first leaves the wait going.
    #[tokio::test]
    async fn an_answer_does_not_wait_for_the_invites_http_answer() {
        // The answer first, the invite still out.
        let (tx, rx) = tokio::sync::oneshot::channel::<Result<()>>();
        let mut invite = Some(tokio::spawn(async move { rx.await.unwrap() }));
        let answered = tokio::select! {
            e = failure_of(&mut invite) => Err(e),
            () = std::future::ready(()) => Ok("answered"),
        };
        assert_eq!(answered.unwrap(), "answered");
        assert!(invite.is_some(), "the invite is still out");
        // Its late refusal is only logged; the handle is consumed.
        finish_late(invite.take(), "test invite");
        tx.send(Err(anyhow::anyhow!("late 500"))).unwrap();
        tokio::task::yield_now().await;

        // The invite refused first: its error is the call's.
        let mut invite = Some(tokio::spawn(async {
            Err::<(), _>(anyhow::anyhow!("Echo bot invite failed (403): no"))
        }));
        let (_never, answer) = tokio::sync::oneshot::channel::<()>();
        let failed = tokio::select! {
            e = failure_of(&mut invite) => Err(e),
            _ = answer => Ok(()),
        };
        assert!(
            failed
                .unwrap_err()
                .to_string()
                .contains("Echo bot invite failed (403")
        );
        assert!(invite.is_none());

        // The invite succeeded first: the wait goes on until the answer.
        let mut invite = Some(tokio::spawn(async { Ok(()) }));
        let (answer_tx, answer) = tokio::sync::oneshot::channel::<()>();
        let answered = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            answer_tx.send(()).unwrap();
        };
        let (got, ()) = tokio::join!(
            async {
                tokio::select! {
                    e = failure_of(&mut invite) => Err(e),
                    _ = answer => Ok(()),
                }
            },
            answered
        );
        got.unwrap();
        assert!(invite.is_none(), "the finished invite was taken out");
        finish_late(invite, "test invite");

        // No request out: nothing ends the wait but the answer.
        let mut none = None;
        let got = tokio::select! {
            e = failure_of(&mut none) => Err(e),
            _ = tokio::time::sleep(Duration::from_millis(20)) => Ok(()),
        };
        got.unwrap();
    }

    #[test]
    fn merge_requests_are_teams() {
        let from = serde_json::json!({ "id": "8:orgid:a", "participantId": "p-a" });
        let people = [
            MergePerson {
                id: "8:orgid:b".into(),
                participant_id: "new-b".into(),
                display_name: Some("B".into()),
                replacement: Some(
                    serde_json::json!({ "replaces": "https://cc/leg-b/replacement", "replacementTargetParticipantId": "leg-b" }),
                ),
            },
            MergePerson {
                id: "8:orgid:c".into(),
                participant_id: "new-c".into(),
                display_name: None,
                replacement: None,
            },
        ];
        let b = merge_body(&from, "19:x@thread.v2", &people, |p| format!("cb/{p}"));
        assert_eq!(
            b["groupChat"],
            serde_json::json!({ "threadId": "19:x@thread.v2", "messageId": null })
        );
        assert!(b["groupContext"].is_null());
        assert_eq!(b["participants"]["from"], from);
        assert_eq!(
            b["participants"]["to"][0]["replacementDetails"]["replaces"],
            "https://cc/leg-b/replacement"
        );
        assert_eq!(b["participants"]["to"][0]["participantId"], "new-b");
        assert!(
            b["participants"]["to"][1]
                .get("replacementDetails")
                .is_none()
        );
        assert_eq!(
            b["links"]["addParticipantSuccess"],
            "cb/conversation/addParticipantSuccess/"
        );
        // The leg comes from the roster's endpoint call links.
        let p = serde_json::json!({ "id": "8:orgid:b", "endpointDetails": [{ "participantId": "leg-b", "callLinks": { "replacement": "https://cc/leg-b/replacement" } }] });
        assert_eq!(leg_replacement(&p), people[0].replacement);
        assert_eq!(
            leg_replacement(&serde_json::json!({ "endpointDetails": [{ "participantId": "x" }] })),
            None
        );
    }

    #[test]
    fn invitations_are_teams() {
        // Teams on the web inviting OST Test 2 into a 1:1 call from the
        // People pane (2026-11-26), less the ids.
        let from = serde_json::json!({ "id": "8:orgid:a", "displayName": "A", "endpointId": "e", "participantId": "p", "languageId": "en-us" });
        let b = invite_body(
            &from,
            "19:abc@thread.v2",
            &[("8:orgid:b".into(), "pid-b".into())],
            None,
            |p| format!("cb/{p}"),
        );
        assert_eq!(
            b,
            serde_json::json!({
                "disableUnmute": false,
                "participants": { "from": from, "to": [{ "id": "8:orgid:b", "participantId": "pid-b" }] },
                "participantInvitationData": {},
                "replacementDetails": null,
                "groupContext": null,
                "groupChat": { "threadId": "19:abc@thread.v2", "messageId": null },
                "links": {
                    "addParticipantSuccess": "cb/conversation/addParticipantSuccess/",
                    "addParticipantFailure": "cb/conversation/addParticipantFailure/"
                }
            })
        );
        // A group chat's call (Teams on the web inviting OST Test 2 into
        // OST Test 3's call in "OST TEST 348 invite", 2026-11-27).
        let b = invite_body(
            &from,
            "19:abc@thread.v2",
            &[("8:orgid:b".into(), "pid-b".into())],
            Some(("01c4860d", "2716d134")),
            |p| format!("cb/{p}"),
        );
        assert_eq!(
            b["participantInvitationData"],
            serde_json::json!({ "invitationData": { "meetingInfo": { "organizerId": "01c4860d", "tenantId": "2716d134" } } })
        );
        // A number picked from the People picker's number row (Teams on
        // the web as ost-test1 in a 1:1 call with OST Test 2, 2026-12-06,
        // TASK-0347): the same request with the number's 4: id and the
        // group chat that has the number in it.
        let b = invite_body(
            &from,
            "19:cf0fbb1a40c54d228be1567bbf0b0bf2@thread.v2",
            &[("4:+18055550100".into(), "pid-n".into())],
            None,
            |p| format!("cb/{p}"),
        );
        assert_eq!(
            b,
            serde_json::json!({
                "disableUnmute": false,
                "participants": { "from": from, "to": [{ "id": "4:+18055550100", "participantId": "pid-n" }] },
                "participantInvitationData": {},
                "replacementDetails": null,
                "groupContext": null,
                "groupChat": { "threadId": "19:cf0fbb1a40c54d228be1567bbf0b0bf2@thread.v2", "messageId": null },
                "links": {
                    "addParticipantSuccess": "cb/conversation/addParticipantSuccess/",
                    "addParticipantFailure": "cb/conversation/addParticipantFailure/"
                }
            })
        );
    }

    #[test]
    fn roster_legs_read_each_persons_merge_leg() {
        // A roster event keys endpoints by id (measured); the leg is the
        // endpoint's participantId + callLinks.replacement.
        let ev = serde_json::json!({
            "callAgentPath": "conversation/rosterUpdate/",
            "body": { "participants": {
                "8:orgid:B": { "details": {}, "endpoints": {
                    "ep1": { "participantId": "leg-b", "callLinks": { "replacement": "https://cc/leg-b/replacement" } }
                } },
                "8:orgid:C": { "details": {}, "endpoints": { "ep2": { "participantId": "leg-c" } } }
            } }
        });
        let legs: std::collections::HashMap<_, _> =
            roster_legs(&ev.to_string()).into_iter().collect();
        assert_eq!(
            legs["8:orgid:b"],
            serde_json::json!({ "replaces": "https://cc/leg-b/replacement", "replacementTargetParticipantId": "leg-b" })
        );
        assert!(!legs.contains_key("8:orgid:c"));
        // Not a roster event.
        assert!(roster_legs(r#"{"callAgentPath":"call/end/","body":{}}"#).is_empty());
    }

    #[test]
    fn one_to_one_chats_sort_the_two_ids() {
        let a = "9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5";
        let b = "4287e791-1b98-4963-8b94-281c50472683";
        let want = format!("19:{b}_{a}@unq.gbl.spaces");
        assert_eq!(one_to_one_chat_id(a, b).as_deref(), Some(want.as_str()));
        assert_eq!(one_to_one_chat_id(b, a).as_deref(), Some(want.as_str()));
        assert_eq!(callee_mri_for_chat(&want, a), Some(format!("8:orgid:{b}")));
        assert_eq!(one_to_one_chat_id(a, a), None);
        assert_eq!(one_to_one_chat_id(a, "nope"), None);
    }

    /// A breakout room joined before it opened ends the conversation with
    /// 403 / 5745 (Teams' NotAllowedToJoinBreakoutRoom); other ends keep
    /// their message.
    #[test]
    fn call_ended_reads_the_end() {
        let room = r#"{"callAgentPath":"conversation/conversationEnd/","callTag":"0f3a9b2c4d5e","body":{"code":403,"subCode":5745,"phrase":"Conversation ending after breakout room is not open."}}"#;
        let end = CallEnded::from_event(room).expect("an end");
        assert_eq!((end.code, end.sub_code), (403, 5745));
        assert!(end.not_allowed_in_breakout_room());
        assert_eq!(
            end.to_string(),
            "Conversation ending after breakout room is not open. (403)"
        );
        let denied = r#"{"callAgentPath":"call/end/","body":{"callEnd":{"code":0,"subCode":5854,"phrase":"DeniedInLobby"}}}"#;
        let end = CallEnded::from_event(denied).expect("an end");
        assert_eq!((end.code, end.sub_code), (0, 5854));
        assert!(!end.not_allowed_in_breakout_room());
        assert!(
            CallEnded::from_event(r#"{"callAgentPath":"call/acceptance/","body":{}}"#).is_none()
        );
        // An error made from it still reads as before and can be told apart.
        let e = anyhow::Error::new(CallEnded::from_event(room).unwrap());
        assert!(
            e.downcast_ref::<CallEnded>()
                .is_some_and(CallEnded::not_allowed_in_breakout_room)
        );
    }

    /// A call's answer is only ever taken from its own callbacks: the
    /// meeting we're moving out of (or the held main meeting) has its own
    /// tag; untagged events (invitations) stay anyone's.
    #[test]
    fn events_of_other_calls() {
        let ours = r#"{"callAgentPath":"call/acceptance/","callTag":"aaaaaaaaaaaa","body":{}}"#;
        let theirs = r#"{"callAgentPath":"conversation/conversationEnd/","callTag":"bbbbbbbbbbbb","body":{"code":0}}"#;
        let untagged = r#"{"callAgentPath":"call/end/","body":{}}"#;
        assert_eq!(event_call_tag(ours).as_deref(), Some("aaaaaaaaaaaa"));
        assert!(!is_other_calls_event(ours, "aaaaaaaaaaaa"));
        assert!(is_other_calls_event(theirs, "aaaaaaaaaaaa"));
        assert!(!is_other_calls_event(untagged, "aaaaaaaaaaaa"));
        let tag = new_call_tag();
        assert_eq!(tag.len(), 12);
        assert!(tag.chars().all(|c| c.is_ascii_hexdigit()));
    }

    /// Shapes from a Teams web guest held in the test meeting's lobby
    /// (2026-11-08): the media processor accepts with no call modalities;
    /// admission is a conversation update carrying the call modality.
    #[test]
    fn lobby_acceptance_and_admission() {
        let lobby = r#"{"callAgentPath":"call/acceptance/","body":{"callAcceptance":{"acceptedCallModalities":[],"links":{"acknowledgement":"https://cc.skype.com/ack"},"mediaContent":{"contentType":"application/sdp-ngc-1.0","blob":"v=0"}}}}"#;
        let a = read_answer(lobby).expect("answer").expect("accepted");
        assert!(a.in_lobby);
        let joined = lobby.replace(
            r#""acceptedCallModalities":[]"#,
            r#""acceptedCallModalities":["Audio"]"#,
        );
        assert!(
            !read_answer(&joined)
                .expect("answer")
                .expect("accepted")
                .in_lobby
        );
        let admitted = r#"{"callAgentPath":"conversation/conversationUpdate/","body":{"activeModalities":{"call":{"links":{}},"lobby":null},"links":{"mute":"https://conv.skype.com/mute","admit":"https://conv.skype.com/admit"}}}"#;
        let body = lobby_admission(admitted).expect("admission");
        assert_eq!(
            conversation_link(&body.to_string(), "mute").as_deref(),
            Some("https://conv.skype.com/mute")
        );
        let roster = r#"{"roster":{"participants":{"8:teamsvisitor:x":{"endpoints":{"ep1":{"lobby":{}}}},"8:orgid:y":{"endpoints":{"ep2":{"call":{}}}}}}}"#;
        assert!(endpoint_in_lobby(roster, "ep1"));
        assert!(!endpoint_in_lobby(roster, "ep2"));
        assert!(!endpoint_in_lobby(roster, "ep3"));
        let still_waiting = r#"{"callAgentPath":"conversation/conversationUpdate/","body":{"activeModalities":null}}"#;
        assert!(lobby_admission(still_waiting).is_none());
        assert!(lobby_admission(r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"activeModalities":{"call":{}}}}"#).is_none());
    }

    #[test]
    fn lobby_replies_mark_screened_guests() {
        // As the meeting's getAllParticipants (scope "lobby") answered.
        let reply = serde_json::json!({ "participants": [
            { "displayName": "OST Guest 1", "id": "8:teamsvisitor:8fec5b863b244e208df046cb684e190e",
              "participantScreening": { "detectedAt": "2026-11-08T01:29:46.0294623Z", "isBot": true, "source": "JoinShield" } },
            { "displayName": "Ada", "id": "8:teamsvisitor:aa" },
            { "displayName": "Bea", "id": "8:orgid:bb", "participantScreening": { "isBot": true } },
        ]});
        let people = lobby_people(&reply);
        assert_eq!(people.len(), 3);
        assert!(people[0].suspected);
        assert_eq!(people[0].name, "OST Guest 1");
        assert!(!people[1].suspected);
        // Only anonymous guests are screened.
        assert!(!people[2].suspected);
    }

    /// Teams' preheated join and its Cancel (Teams on the web, 2026-11-16).
    #[test]
    fn preheated_join_and_leave_bodies() {
        let me = serde_json::json!({ "id": "8:orgid:me", "displayName": "Me", "endpointId": "e", "participantId": "p", "languageId": "en-us" });
        assert_eq!(
            preheat_join_body(&me, false, 1),
            serde_json::json!({ "from": me, "endpointState": { "endpointStateSequenceNumber": 1, "endpointProperties": { "preheatProperties": 0 } } })
        );
        assert_eq!(
            preheat_join_body(&me, true, 1)["endpointState"]["state"],
            serde_json::json!({ "isMuted": true })
        );
        let leave = leave_body(&me);
        assert_eq!(leave["participants"]["from"], me);
        assert_eq!(
            leave["conversationTransactionEnd"]["phrase"],
            "ConversationEndNoModalityConnected"
        );
        assert_eq!(
            leave["callTransactionEnd"]["phrase"],
            "CallEndReasonLocalUserInitiated"
        );
    }

    #[test]
    fn reactions_go_to_everyone() {
        let me = serde_json::json!({ "id": "8:orgid:me", "displayName": "Me", "endpointId": "e", "participantId": "p" });
        let body = reaction_body(&me, "heart", "op", "r", 3);
        let m = &body["messageContent"][0];
        assert_eq!(m["type"], "Reaction");
        assert_eq!(m["scope"], "all");
        assert_eq!(m["payload"]["values"][0]["name"], "heart");
        // A heart has no skin tone; a like carries yours.
        assert_eq!(m["payload"]["values"][0]["attributes"]["skinTone"], 0);
        assert_eq!(body["from"]["id"], "8:orgid:me");
        let like = reaction_body(&me, "like", "op", "r", 3);
        assert_eq!(
            like["messageContent"][0]["payload"]["values"][0]["attributes"]["skinTone"],
            3
        );
    }

    #[test]
    fn endpoint_state_says_whether_we_are_muted() {
        let from = serde_json::json!({"id": "8:orgid:me", "displayName": "OST Test 1"});
        let b = endpoint_state_body(&from, true, 3);
        assert_eq!(b["from"]["id"], "8:orgid:me");
        assert_eq!(b["endpointState"]["state"]["isMuted"], true);
        assert_eq!(b["endpointState"]["endpointStateSequenceNumber"], 3);
    }

    #[test]
    fn the_mixers_acknowledgement_names_its_media_descriptions_link() {
        // Live (2026-12-03, Teams 26334): after a hold moved the call to
        // the mixer; its callLeg is null.
        let ack = r#"{"body":{"mediaAcknowledgement":{"reason":"noError","code":0,"subCode":0,"phrase":"Success"},"links":{"callLeg":null,"controlVideoStreaming":"https://cc/v1/mcProxy/b9/27/k27/1/controlVideoStreaming","applyChannelParameters":"https://cc/v1/mcProxy/b9/27/k27/1/applyChannelParameters","updateMediaDescriptions":"https://cc/v1/mcProxy/b9/27/k27/1/updateMediaDescriptions"},"debugContent":{}},"callAgentPath":"call/mediaAcknowledgement/"}"#;
        assert_eq!(
            processor_media_descriptions(ack).as_deref(),
            Some("https://cc/v1/mcProxy/b9/27/k27/1/updateMediaDescriptions")
        );
        assert!(leg_retarget(ack).is_none(), "no call leg to move to");
        let plain = r#"{"body":{"mediaAcknowledgement":{"code":0},"links":{"callLeg":null},"debugContent":{}},"callAgentPath":"call/mediaAcknowledgement/"}"#;
        assert!(processor_media_descriptions(plain).is_none());
    }

    #[test]
    fn media_descriptions_say_what_the_lines_do() {
        let b = media_descriptions_body(true, false, None, 2, ("1", "11"));
        let d = &b["UpdateMediaDescriptions"]["mediaDescriptions"];
        assert_eq!(d["requestId"], 2);
        assert_eq!(
            d["descriptions"],
            serde_json::json!([
                {"mid": "1", "direction": "sendrecv", "label": "main-video"},
                {"mid": "11", "direction": "recvonly"}
            ])
        );
        assert!(d.get("negotiationTag").is_none());
        // A share is "sendonly", tagged as Teams tags it.
        let s = media_descriptions_body(false, true, Some("f74ff03b;ss_2"), 3, ("1", "11"));
        let d = &s["UpdateMediaDescriptions"]["mediaDescriptions"];
        assert_eq!(
            d["descriptions"],
            serde_json::json!([
                {"mid": "1", "direction": "recvonly"},
                {"mid": "11", "direction": "sendonly", "label": "applicationsharing-video"}
            ])
        );
        assert_eq!(d["negotiationTag"], "f74ff03b;ss_2");
    }

    #[test]
    fn the_camera_and_each_share_are_tagged_as_teams_tags_them() {
        let t = MediaTags::default();
        assert_eq!(t.tag("c", false, false), None);
        // Camera on: v_1, and again while it stays on.
        assert_eq!(t.tag("c", true, false).as_deref(), Some("c;v_1"));
        assert_eq!(t.tag("c", true, false).as_deref(), Some("c;v_1"));
        // A share starts: ss_1, kept while it goes on.
        assert_eq!(t.tag("c", true, true).as_deref(), Some("c;ss_1"));
        assert_eq!(t.tag("c", true, true).as_deref(), Some("c;ss_1"));
        // Camera off and on during the share: v_2 for that change.
        assert_eq!(t.tag("c", false, true).as_deref(), Some("c;ss_1"));
        assert_eq!(t.tag("c", true, true).as_deref(), Some("c;v_2"));
        // The share stops; the next one is ss_2. The camera off and on
        // again is v_3.
        assert_eq!(t.tag("c", true, false).as_deref(), Some("c;v_2"));
        assert_eq!(t.tag("c", true, true).as_deref(), Some("c;ss_2"));
        assert_eq!(t.tag("c", false, false), None);
        assert_eq!(t.tag("c", true, false).as_deref(), Some("c;v_3"));
    }

    #[test]
    fn mute_all_names_everyone_else() {
        let me = serde_json::json!({ "id": "8:orgid:me", "displayName": "Me", "endpointId": "e",
            "participantId": "p", "languageId": "en-US" });
        let cb = mute_callback("https://t.example/x1/", "ep", "op1");
        assert_eq!(
            cb,
            "https://t.example/x1/callAgent/ep/op1/conversation/muteUnmuteAsync/"
        );
        let body = mute_body(&me, "all", &[], &cb, "op1");
        assert_eq!(body["scope"], "all");
        assert_eq!(body["muteParticipants"], serde_json::json!([]));
        assert_eq!(body["mediaTypes"], serde_json::json!(["audio"]));
        assert_eq!(body["from"], me);
        assert_eq!(body["links"]["clientCallback"], cb);
        assert_eq!(body["operationId"], "op1");
    }

    #[test]
    fn mute_participant_names_them_as_objects() {
        let me = serde_json::json!({ "id": "8:orgid:me", "displayName": "Me", "endpointId": "e",
            "participantId": "p", "languageId": "en-US", "extra": 1 });
        let body = mute_body(&me, "specified", &["8:orgid:them"], "cb", "op");
        assert_eq!(body["scope"], "specified");
        assert_eq!(
            body["muteParticipants"],
            serde_json::json!([{ "id": "8:orgid:them" }])
        );
        assert!(body["from"].get("extra").is_none());
        assert_eq!(body["from"]["participantId"], "p");
    }

    #[test]
    fn mute_reply_names_who_was_muted() {
        let reply = serde_json::json!({ "muteUnmuteResponse": {
            "8:orgid:A": [{ "participantId": "1", "reason": "success", "serverMuteVersion": 2 }],
            "8:orgid:b": [{ "participantId": "2", "reason": "success", "serverMuteVersion": 2 },
                          { "participantId": "3", "reason": "notSupported", "serverMuteVersion": 0 }],
            "8:orgid:c": [] } });
        assert_eq!(muted_by_reply(&reply), vec!["8:orgid:a".to_string()]);
        assert!(muted_by_reply(&serde_json::Value::Null).is_empty());
        // The async operation's reply is empty; its result comes to the
        // callback.
        assert!(muted_by_reply(&serde_json::json!({ "muteUnmuteResponse": {} })).is_empty());
        let event = serde_json::json!({ "callAgentPath": "conversation/muteUnmuteAsync/",
            "body": { "operationId": "op", "muteUnmuteResponseAsync": {
                "8:teamsvisitor:g": [{ "participantId": "1", "reason": "success", "serverMuteVersion": 3 }] } } });
        assert_eq!(
            muted_by_async_result(&event.to_string()),
            Some(vec!["8:teamsvisitor:g".to_string()])
        );
        assert_eq!(
            muted_by_async_result(r#"{"callAgentPath":"call/end/","body":{}}"#),
            None
        );
    }

    #[test]
    fn not_bot_update_clears_the_screening() {
        let body = not_bot_body(
            serde_json::json!({ "id": "8:orgid:me" }),
            "8:teamsvisitor:x",
            "op",
            "now",
            "cb",
        );
        let bag = &body["to"][0]["propertyBag"]["participantScreening"];
        assert_eq!(bag["value"]["isBot"], false);
        assert_eq!(bag["value"]["markedBy"], "admitter");
        assert_eq!(bag["sequenceNumber"], 1);
        assert_eq!(body["links"]["updateParticipantPropertiesStatus"], "cb");
    }

    #[test]
    fn callee_is_the_other_member_of_a_1to1_chat() {
        let chat = "19:aaaa-1_bbbb-2@unq.gbl.spaces";
        assert_eq!(
            callee_mri_for_chat(chat, "aaaa-1").as_deref(),
            Some("8:orgid:bbbb-2")
        );
        assert_eq!(
            callee_mri_for_chat(chat, "bbbb-2").as_deref(),
            Some("8:orgid:aaaa-1")
        );
        assert!(callee_mri_for_chat(chat, "cccc").is_none());
        assert!(callee_mri_for_chat("19:x@thread.v2", "aaaa-1").is_none());
    }

    #[test]
    fn group_chats_are_told_apart() {
        assert!(is_group_chat("19:abc@thread.v2"));
        assert!(!is_group_chat("19:meeting_abc@thread.v2"));
        assert!(!is_group_chat("19:abc@thread.tacv2"));
        assert!(!is_group_chat("19:a_b@unq.gbl.spaces"));
    }

    #[test]
    fn meeting_links_name_the_thread_and_message() {
        let url = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_YTQyMzZlY2ItMDdjNC00MzIzLTg0NTYtMDA1YzA4YjY3MmUy%40thread.v2/0?context=%7b%22Tid%22%3a%22t%22%7d";
        let m = MeetingLink::parse(url).unwrap();
        assert_eq!(
            m.thread_id,
            "19:meeting_YTQyMzZlY2ItMDdjNC00MzIzLTg0NTYtMDA1YzA4YjY3MmUy@thread.v2"
        );
        assert_eq!(m.message_id, "0");
        // "t" isn't a GUID: no organizer or tenant, so no options page.
        assert!(m.tenant_id.is_none() && m.options_url().is_none());
        let full = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_YTQy%40thread.v2/0?context=%7b%22Tid%22%3a%222716d134-5614-4856-a48d-2002edd9a570%22%2c%22Oid%22%3a%224287e791-1b98-4963-8b94-281c50472683%22%7d";
        let f = MeetingLink::parse(full).unwrap();
        assert_eq!(
            f.organizer_id.as_deref(),
            Some("4287e791-1b98-4963-8b94-281c50472683")
        );
        assert_eq!(
            f.options_url().unwrap(),
            "https://teams.microsoft.com/meetingOptions/?organizerId=4287e791-1b98-4963-8b94-281c50472683&tenantId=2716d134-5614-4856-a48d-2002edd9a570&threadId=19%3Ameeting_YTQy%40thread.v2&messageId=0&language=en-US"
        );
        // A meeting chat's (or the join answer's): the full link when it
        // is that chat's, else the organizer and tenant it names.
        let (o, t) = (
            "4287e791-1b98-4963-8b94-281c50472683",
            "2716d134-5614-4856-a48d-2002edd9a570",
        );
        assert_eq!(
            MeetingLink::for_chat("19:meeting_YTQy@thread.v2", full, "", ""),
            Some(f.clone())
        );
        let made = MeetingLink::for_chat("19:meeting_b@thread.v2", full, o, t).unwrap();
        assert_eq!(
            (
                made.thread_id.as_str(),
                made.message_id.as_str(),
                made.organizer_id.as_deref(),
                made.tenant_id.as_deref()
            ),
            ("19:meeting_b@thread.v2", "0", Some(o), Some(t))
        );
        assert!(MeetingLink::for_chat("19:meeting_b@thread.v2", full, "", t).is_none());
        assert!(MeetingLink::for_chat("19:meeting_b@thread.v2", "", "o&x=1", t).is_none());
        assert!(
            MeetingLink::parse("https://evil.example/l/meetup-join/19%3ameeting_x%40thread.v2/0")
                .is_none()
        );
        assert!(
            MeetingLink::parse(
                "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%22%40thread.v2/0"
            )
            .is_none()
        );
        assert!(
            MeetingLink::parse(
                "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/abc"
            )
            .is_none()
        );
        assert!(MeetingLink::parse("https://teams.microsoft.com/meet/299487569045?p=x").is_none());
        // A channel meeting: the channel's thread and the meeting post.
        let c = MeetingLink::parse("https://teams.microsoft.com/l/meetup-join/19%3aekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1%40thread.tacv2/1794372973956?context=%7b%22Tid%22%3a%222716d134-5614-4856-a48d-2002edd9a570%22%2c%22Oid%22%3a%224287e791-1b98-4963-8b94-281c50472683%22%7d").unwrap();
        assert_eq!(
            c.thread_id,
            "19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2"
        );
        assert_eq!(c.message_id, "1794372973956");
        assert!(
            MeetingLink::parse("https://teams.microsoft.com/l/meetup-join/19%3a%40thread.tacv2/1")
                .is_none()
        );
    }

    #[test]
    fn a_short_links_preheat_joins_its_meeting_by_its_id() {
        // The regression: a pre-join opened from a /meet/ link preheated a
        // call that named no meeting (no thread, no meetingData), so the
        // service started a new one and OST sat in it alone.
        let s = MeetingLink::parse_join("https://teams.microsoft.com/meet/27717937843796?p=Ab3dEf")
            .unwrap();
        assert!(s.names_a_meeting());
        assert_eq!(
            preheat_meeting_data(None, &s).unwrap()["meetingCode"],
            "27717937843796"
        );
        // A going-on call's own meetingData wins.
        let live = serde_json::json!({"meetingCode": "1", "passcode": "x"});
        assert_eq!(preheat_meeting_data(Some(&live), &s), Some(live));
        // A thread link has none to send.
        let t = MeetingLink::parse_join("https://teams.microsoft.com/l/meetup-join/19%3ameeting_YTZlMzU2NjQtMjA2Yy00OGI3LTllYzMtMmM3OWM4NjNlMzkz%40thread.v2/0").unwrap();
        assert!(t.names_a_meeting());
        assert_eq!(preheat_meeting_data(None, &t), None);
        // Nothing named: no preheat (it would be a new, empty meeting).
        let none = MeetingLink {
            thread_id: String::new(),
            message_id: "0".into(),
            organizer_id: None,
            tenant_id: None,
            meeting_data: None,
        };
        assert!(!none.names_a_meeting());
        // An ID that's empty names nothing either.
        assert!(
            !MeetingLink::by_code_at("https://teams.microsoft.com/meet/", "", "").names_a_meeting()
        );
        let mut null_data = none.clone();
        null_data.meeting_data = Some(serde_json::Value::Null);
        assert!(!null_data.names_a_meeting());
        // Refused before anything is asked of the service.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (_tx, rx) = tokio::sync::oneshot::channel();
        let err = rt.block_on(preheat_meeting(&none, "t", rx)).err().unwrap();
        assert!(err.to_string().contains("names no meeting"));
        let (_tx, rx) = tokio::sync::oneshot::channel();
        let err = rt.block_on(join_meeting(&none, "t", rx)).err().unwrap();
        assert!(err.to_string().contains("names no meeting"));
    }

    #[test]
    fn a_short_link_is_a_meeting_known_by_its_id() {
        let s =
            MeetingLink::parse_join("https://teams.microsoft.com/meet/280904668281902?p=FQ9mZD%3D")
                .unwrap();
        assert!(s.thread_id.is_empty());
        assert_eq!(s.message_id, "0");
        assert_eq!(
            s.meeting_data,
            Some(serde_json::json!({
                "meetingCode": "280904668281902",
                "passcode": "FQ9mZD=",
                "meetingUrl": "https://teams.microsoft.com/meet/280904668281902?p=FQ9mZD=",
            }))
        );
        // No passcode: null, as Teams sends it.
        let n = MeetingLink::parse_short("https://teams.microsoft.com/meet/123").unwrap();
        assert_eq!(n.meeting_data.unwrap()["passcode"], serde_json::Value::Null);
        assert!(MeetingLink::parse_short("https://teams.microsoft.com/meet/12a3?p=x").is_none());
        assert!(MeetingLink::parse_short("https://evil.example/meet/123?p=x").is_none());
        // A full link still parses as one, with no meetingData.
        let full = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_YTQy%40thread.v2/0";
        assert_eq!(MeetingLink::parse_join(full).unwrap().meeting_data, None);
    }

    #[test]
    fn reads_acceptance_and_rejection() {
        let ok = r#"{"callAgentPath":"call/acceptance/","body":{"callAcceptance":{"mediaContent":{"blob":"v=0"},"links":{"acknowledgement":"https://a","callLeg":"https://leg"}}}}"#;
        let a = read_answer(ok).unwrap().unwrap();
        assert_eq!(a.sdp, "v=0");
        assert_eq!(a.call_leg.as_deref(), Some("https://leg"));
        let end =
            r#"{"callAgentPath":"call/end/","body":{"callEnd":{"code":603,"phrase":"Declined"}}}"#;
        assert_eq!(read_answer(end).unwrap().err().unwrap(), "Declined (603)");
        assert!(read_answer(r#"{"callAgentPath":"call/progress/","body":{}}"#).is_none());
        // An early mediaAnswer is provisional; the acceptance carries the
        // call's links (callLeg, replacement) and who answered.
        let early = r#"{"callAgentPath":"call/mediaAnswer/","body":{"mediaAnswer":{"mediaContent":{"blob":"v=0"},"links":{"mediaAcknowledgement":"https://m"}}}}"#;
        assert!(read_answer(early).unwrap().unwrap().provisional);
        let accepted = r#"{"callAgentPath":"call/acceptance/","body":{"callAcceptance":{"acceptedBy":{"displayName":"OST Test 3"},"mediaContent":{"blob":"v=0"},"links":{"callLeg":"https://leg","replacement":"https://r"}}}}"#;
        let a = read_answer(accepted).unwrap().unwrap();
        assert!(!a.provisional);
        assert_eq!(a.replace.as_deref(), Some("https://r"));
        assert_eq!(a.answered_by.as_deref(), Some("OST Test 3"));
    }

    #[test]
    fn an_early_answer_never_answers_the_call() {
        // TASK-0478 (Teams desktop, 2026-12-03): a mediaAnswer 2 s after
        // the call is placed while it still rings; the callAcceptance only
        // when the user accepts (28 s later here). Taking the early answer
        // after a grace period started DTLS against a peer that runs none
        // before it accepts, and left the call without its leg and end
        // links (no Share, Leave failed).
        let early = r#"{"callAgentPath":"call/mediaAnswer/","body":{"mediaAnswer":{"mediaContent":{"blob":"v=0 early"},"links":{"mediaAcknowledgement":"https://m"}}}}"#;
        let mut kept = None;
        let a = read_answer(early).unwrap().unwrap();
        assert!(answer_step(&mut kept, a).is_none(), "still ringing");
        assert!(kept.is_some());
        // The acceptance answers it, with its links.
        let accepted = r#"{"callAgentPath":"call/acceptance/","body":{"callAcceptance":{"mediaContent":{"blob":"v=0 final"},"links":{"callLeg":"https://leg","end":"https://end","mediaRenegotiation":"https://reneg"}}}}"#;
        let a = answer_step(&mut kept, read_answer(accepted).unwrap().unwrap()).unwrap();
        assert_eq!(a.sdp, "v=0 final");
        assert_eq!(a.call_leg.as_deref(), Some("https://leg"));
        assert_eq!(a.end.as_deref(), Some("https://end"));
        assert_eq!(a.renegotiation.as_deref(), Some("https://reneg"));
        // An acceptance that leaves the SDP out keeps the early answer's.
        let mut kept = None;
        assert!(answer_step(&mut kept, read_answer(early).unwrap().unwrap()).is_none());
        let bare = r#"{"callAgentPath":"call/acceptance/","body":{"callAcceptance":{"links":{"callLeg":"https://leg"}}}}"#;
        let a = answer_step(&mut kept, read_answer(bare).unwrap().unwrap()).unwrap();
        assert_eq!(a.sdp, "v=0 early");
        assert_eq!(a.call_leg.as_deref(), Some("https://leg"));
        // Other events aren't answers.
        assert!(read_answer(r#"{"callAgentPath":"call/progress/","body":{}}"#).is_none());
    }

    #[test]
    fn a_retarget_gives_the_new_leg() {
        // Admitted from a meeting's lobby (OST Test 2, 2026-11-11): the
        // lobby call's leg moves to the meeting's call hub.
        let moved = r#"{"body":{"debugContent":{},"links":{"callLeg":"https://cc/v1/active/89306a7a/204715502/a4/","hold":"https://cc/v1/active/89306a7a/204715502/a4/hold","transfer":"https://cc/v1/active/89306a7a/204715502/a4/transfer","mediaRenegotiation":"https://cc/v1/active/89306a7a/204715502/a4/renegotiate","updateMediaDescriptions":"https://cc/v1/active/89306a7a/204715502/a4/updateMediaDescriptions"},"mediaAcknowledgement":{"code":0,"phrase":"Participant retarget was successful.","reason":"noError"}},"callAgentPath":"call/mediaAcknowledgement/"}"#;
        let links = leg_retarget(moved).unwrap();
        assert_eq!(
            links.call_leg,
            "https://cc/v1/active/89306a7a/204715502/a4/"
        );
        assert!(links.hold.unwrap().ends_with("/hold"));
        assert!(
            links
                .media_descriptions
                .unwrap()
                .ends_with("/a4/updateMediaDescriptions")
        );
        assert_eq!(links.replacement, None);
        // A lobby admission's (OST Test 3, 2026-11-27): the new leg's
        // replacement link too.
        let moved = r#"{"body":{"links":{"callLeg":"https://cc/v1/active/9fdc0b30/959/a4/1899","replacement":"https://cc/v1/callParticipant/9fdc0b30/13/k3/543/replacement","updateMediaDescriptions":"https://cc/v1/active/9fdc0b30/959/a4/1899/updateMediaDescriptions"},"mediaAcknowledgement":{"code":0,"subCode":10109,"phrase":"Participant retarget was successful."}},"callAgentPath":"call/mediaAcknowledgement/"}"#;
        let links = leg_retarget(moved).unwrap();
        assert_eq!(
            links.replacement.as_deref(),
            Some("https://cc/v1/callParticipant/9fdc0b30/13/k3/543/replacement")
        );
        // A plain acknowledgement moves nothing.
        let ack = r#"{"body":{"debugContent":{},"links":{"callLeg":null},"mediaAcknowledgement":{"code":0,"phrase":"Success"}},"callAgentPath":"call/mediaAcknowledgement/"}"#;
        assert!(leg_retarget(ack).is_none());
        assert!(
            leg_retarget(
                r#"{"callAgentPath":"call/acceptance/","body":{"links":{"callLeg":"x"}}}"#
            )
            .is_none()
        );
    }

    #[test]
    fn descriptions_refused_while_the_leg_moves_go_to_the_new_leg() {
        // Not moving: a failed description is a failure.
        let m = LegMove::default();
        assert!(!m.defer());
        assert!(!m.finish(false));
        // Let in from the lobby: the old leg refuses ("Call is ended"), so
        // the description is owed to the new leg, once.
        m.start();
        assert!(m.defer());
        assert!(m.finish(false));
        assert!(!m.defer());
        assert!(!m.finish(false));
        // A camera already sending is described to the new leg anyway.
        m.start();
        assert!(m.finish(true));
    }

    #[test]
    fn finds_the_leave_link() {
        assert_eq!(
            leave_link(r#"{"links":{"leave":"https://conv/leave"}}"#).as_deref(),
            Some("https://conv/leave")
        );
        assert!(leave_link(r#"{"links":{}}"#).is_none());
    }
}

#[cfg(test)]
#[path = "outgoing_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "outgoing_join_by_id_tests.rs"]
mod join_by_id_tests;

#[cfg(test)]
#[path = "outgoing_start_tests.rs"]
mod start_tests;
