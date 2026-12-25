// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Call signaling module — parse incoming call invitations and manage call lifecycle.
//!
//! This handles signaling only (no media streaming).

pub mod active_speakers;
pub mod agenda;
pub mod ai_interpreter;
#[cfg(feature = "audio")]
pub mod apm;
#[cfg(feature = "audio")]
pub mod audio;
pub mod audio_codec;
#[cfg(feature = "audio")]
pub mod audio_test;
pub mod breakout;
pub mod call_health;
pub mod call_monitor;
pub mod call_request;
pub mod call_test;
pub mod call_toast;
#[cfg(feature = "video")]
pub mod camera;
#[cfg(feature = "video")]
pub mod camera_controls;
#[cfg(feature = "video")]
pub mod camera_mode;
#[cfg(feature = "video")]
pub mod camera_node;
#[cfg(feature = "video")]
pub mod camera_pw;
#[cfg(feature = "video")]
pub mod codec;
/// Teams' compliance-recording notice (TASK-0642).
pub mod compliance;
pub mod consult;
pub mod consumer;
#[cfg(feature = "video")]
pub mod content_camera;
pub mod content_sharing;
pub mod datachannel;
pub mod datapacket;
pub mod device_health;
#[cfg(feature = "video-capture")]
pub mod display;
pub mod e2ee;
pub mod echo_report;
pub mod frames;
/// Teams' OS-wide call keys (the GlobalShortcuts portal).
pub mod global_shortcuts;
/// Bluetooth (HFP) headset call controls (Teams' VoIP call coordinator).
pub mod hfp;
/// Headset call controls over HID telephony (Teams' Sync device buttons).
pub mod hid_telephony;
pub mod ice;
pub mod incoming;
pub mod join_checks;
pub mod live_event;
pub mod live_roster;
pub mod live_stream;
pub mod mcp;
pub mod media;
pub mod media_socket;
pub mod meeting_info;
pub mod meeting_media;
pub mod meeting_notes;
pub mod meeting_options;
pub mod meeting_timer;
pub mod mic_queue;
pub mod much;
pub mod muted_speech;
pub mod network_quality;
pub mod outgoing;
#[cfg(feature = "video")]
pub mod packet_pacer;
pub mod phone_audio;
pub mod phone_lines;
#[cfg(feature = "video")]
pub mod pixfmt;
#[cfg(feature = "audio")]
pub mod playout;
pub mod presenter_mode;
#[cfg(all(feature = "audio", target_os = "linux"))]
pub mod pw_defaults;
pub mod quality_survey;
pub mod recorder;
pub mod recording;
pub mod recording_consent;
pub mod relays;
#[cfg(feature = "screencast")]
pub mod remote_input;
pub mod reoffer_pace;
#[cfg(feature = "audio")]
pub mod ringtone;
pub mod room_devices;
pub mod room_mode;
pub mod roster;
pub mod rtcp;
pub mod rtp;
pub mod rtt;
pub mod rtx;
pub mod screen_control;
#[cfg(feature = "screencast")]
pub mod screencast;
pub mod sdp;
pub mod sdp_compress;
pub mod send_bwe;
pub mod share_gate;
pub mod shared_window;
pub mod sign_detection;
pub mod signaling;
pub mod spatial;
pub mod srtp;
#[cfg(feature = "audio")]
pub mod system_sound;
pub mod task_guard;
pub mod test_tone;
pub mod transcript;
pub mod turn;
pub mod twcc;
pub mod ubar;
#[cfg(all(feature = "video", target_os = "linux"))]
pub mod vaapi;
#[cfg(all(feature = "video", target_os = "linux"))]
pub mod vaapi_h264;
#[cfg(all(feature = "video", target_os = "linux"))]
pub mod vaapi_h264_dec;
#[cfg(all(feature = "video", target_os = "linux"))]
pub mod vaapi_jpeg;
pub mod video;
pub mod voice_isolation;
pub mod webrtc_audio;
#[cfg(feature = "video")]
pub mod webrtc_video;

use serde::Deserialize;

/// Links provided in a callInvitation for signaling actions.
#[derive(Debug, Clone, Deserialize)]
pub struct CallLinks {
    pub acceptance: Option<String>,
    pub end: Option<String>,
    #[serde(rename = "mediaAnswer")]
    pub media_answer: Option<String>,
    #[serde(rename = "p2pForkNotification")]
    pub p2p_fork_notification: Option<String>,
}

/// Media content (SDP blob) from the call invitation.
#[derive(Debug, Clone, Deserialize)]
pub struct MediaContent {
    pub blob: Option<String>,
    #[serde(rename = "contentType")]
    pub content_type: Option<String>,
}

/// Participant identity.
#[derive(Debug, Clone, Deserialize)]
pub struct Participant {
    pub id: Option<String>,
    #[serde(rename = "displayName")]
    pub display_name: Option<String>,
    #[serde(rename = "endpointId")]
    pub endpoint_id: Option<String>,
    #[serde(rename = "languageId")]
    pub language_id: Option<String>,
    #[serde(rename = "tenantId", default)]
    pub tenant_id: Option<String>,
}

/// Participants block from the invitation.
#[derive(Debug, Clone, Deserialize)]
pub struct Participants {
    pub from: Option<Participant>,
    pub to: Option<Vec<Participant>>,
}

/// Conversation request links.
#[derive(Debug, Clone, Deserialize)]
pub struct ConversationLinks {
    #[serde(rename = "conversationEnd")]
    pub conversation_end: Option<String>,
    #[serde(rename = "conversationUpdate")]
    pub conversation_update: Option<String>,
    #[serde(rename = "localParticipantUpdate")]
    pub local_participant_update: Option<String>,
}

/// Conversation request from the invitation.
#[derive(Debug, Clone, Deserialize)]
pub struct ConversationRequest {
    pub links: Option<ConversationLinks>,
}

/// Debug content with call/endpoint/operation IDs.
#[derive(Debug, Clone, Deserialize)]
pub struct DebugContent {
    #[serde(rename = "callId")]
    pub call_id: Option<String>,
    #[serde(rename = "endpointId")]
    pub endpoint_id: Option<String>,
    #[serde(rename = "operationId")]
    pub operation_id: Option<String>,
}

/// The core call invitation payload from a Trouter push.
#[derive(Debug, Clone, Deserialize)]
pub struct CallInvitation {
    #[serde(rename = "callModalities")]
    pub call_modalities: Option<Vec<String>>,
    pub links: Option<CallLinks>,
    #[serde(rename = "mediaContent")]
    pub media_content: Option<MediaContent>,
    /// What the inviter attached to its addParticipant (Teams'
    /// `participantInvitationData.invitationData`): for a room picked in
    /// Room audio, how it was found and the proximity code.
    #[serde(rename = "invitationData", default)]
    pub invitation_data: Option<serde_json::Value>,
    /// The service's spam verdict on a phone call (`riskLevel`,
    /// `stirAttestation`), which Teams' toast shows ("Spam suspected").
    #[serde(rename = "spamProperties", default)]
    pub spam_properties: Option<serde_json::Value>,
    /// The caller's own context (`callDetails.callTopic`: the toast's
    /// second line).
    #[serde(rename = "customContext", default)]
    pub custom_context: Option<serde_json::Value>,
    /// Who transferred or forwarded the call (`details`, `transferorType`).
    #[serde(default)]
    pub transferor: Option<serde_json::Value>,
}

/// Top-level envelope for a call notification pushed via Trouter.
#[derive(Debug, Clone, Deserialize)]
pub struct CallNotification {
    #[serde(rename = "callInvitation")]
    pub call_invitation: Option<CallInvitation>,
    pub participants: Option<Participants>,
    #[serde(rename = "conversationRequest")]
    pub conversation_request: Option<ConversationRequest>,
    #[serde(rename = "debugContent")]
    pub debug_content: Option<DebugContent>,
    /// A forked call's meeting, from its attach reply (`meetingDetails`:
    /// meetingType, schedule).
    #[serde(skip)]
    pub meeting_details: Option<serde_json::Value>,
    /// A forked call's conversation roster from its attach reply (the
    /// join's `roster.participants`): who is already in, with what they
    /// present, as a join's answer gives it.
    #[serde(skip)]
    pub initial_roster: Option<serde_json::Value>,
    /// A forked call's conversation join answer from its attach reply
    /// (`additionalActionResponses[0].output`): the meeting's conversation
    /// links (`updateEndpointMetadata`, `addParticipant`…) and roster, as
    /// a join's response has them.
    #[serde(skip)]
    pub conversation: Option<serde_json::Value>,
}

/// Simple call lifecycle state.
#[derive(Debug, Clone, PartialEq)]
pub enum CallState {
    Idle,
    Ringing,
    Accepting,
    Connected,
    Ended,
}

/// Try to parse a call notification from the Trouter event JSON.
///
/// The Trouter frame body is an HTTP-like request where the body is JSON.
/// We try to extract the JSON and deserialize it.
pub fn parse_call_notification(json_str: &str) -> Option<CallNotification> {
    // The JSON may be the full Trouter event envelope or just the body.
    // Try to find a JSON object containing "callInvitation".
    let v: serde_json::Value = serde_json::from_str(json_str).ok()?;

    // The Trouter event JSON has a nested structure. The call notification
    // may be at the top level or nested under a "body" field parsed as string.
    if v.get("callInvitation").is_some() {
        return serde_json::from_value(v).ok();
    }

    // Sometimes the body is a stringified JSON inside the event wrapper.
    // Look for common Trouter event wrapper patterns.
    if let Some(body) = v.get("body") {
        if let Some(body_str) = body.as_str() {
            return parse_call_notification(body_str);
        }
        if body.get("callInvitation").is_some() {
            return serde_json::from_value(body.clone()).ok();
        }
    }

    None
}
