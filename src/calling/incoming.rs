// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Incoming calls: inspect an invitation, then answer, decline or hang up.
//!
//! This is the call flow the CLI used to run inline when auto-answering,
//! made reusable so a UI can ring first and let the user choose. Media runs
//! for as long as the returned [`ActiveCall`] is alive.

use std::time::Instant;

use anyhow::{Context, Result};

use super::call_request::{Applied, Op, OpQueue, Request};
use super::media::{MediaSession, MediaStats, VideoMediaSession};
use super::task_guard::AbortOnDrop;
use super::{CallNotification, ice, sdp, signaling, srtp, webrtc_audio};

/// A call invitation pushed over Trouter, not yet answered.
///
/// Two shapes exist. The legacy one carries a `callInvitation` (SDP offer
/// and acceptance links) directly. Current Teams sends a forked
/// `callNotification` (evt 107) with only `attach` / `reject` links: the
/// callee attaches to the call first and gets the `callInvitation` back.
#[derive(Debug, Clone)]
pub struct IncomingCall {
    notification: Option<CallNotification>,
    forked: Option<serde_json::Value>,
    /// A forked call's full invitation, fetched while it rings
    /// ([`CallAuth::probe_video`]) so we know whether it's a video call.
    attached: Option<CallNotification>,
    /// A group call's chat (`groupChat.threadId` of a multi-party
    /// invitation: `conversationInvitation.isMultiParty`, or
    /// `callNotification.conversationType` "groupCall"), measured
    /// 2026-11-18 on a Teams group chat's Audio call.
    group_thread: Option<String>,
    /// What Teams' toast says besides the caller (forwarded, delegated,
    /// a queue's call, private line, spam, topic), from the push and,
    /// once attached, the full invitation.
    context: super::call_toast::ToastContext,
}

/// A ringing call's group chat, when it is a group call.
fn group_thread_of(v: &serde_json::Value) -> Option<String> {
    let multi = v
        .pointer("/conversationInvitation/isMultiParty")
        .and_then(|b| b.as_bool())
        == Some(true)
        || v.pointer("/callNotification/conversationType")
            .and_then(|t| t.as_str())
            .is_some_and(|t| t.eq_ignore_ascii_case("groupCall"))
        // Teams for personal use's group chat call (its Audio call, captured
        // 2026-11-29 in a two-person group chat): not multi-party, no
        // conversation type, but the chat and its call's initiator.
        || v.pointer("/conversationInvitation/groupCallInitiator")
            .and_then(|t| t.as_str())
            .is_some_and(|t| !t.is_empty());
    let thread = v
        .pointer("/groupChat/threadId")
        .and_then(|t| t.as_str())
        .filter(|t| t.starts_with("19:") && t.ends_with("@thread.v2"))?;
    multi.then(|| thread.to_string())
}

impl IncomingCall {
    /// Parse a call event. Only invitations that can be answered qualify;
    /// other call-signalling events return `None`.
    pub fn parse(json: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        if v.pointer("/callNotification/links/attach")
            .and_then(|a| a.as_str())
            .is_some()
        {
            let group_thread = group_thread_of(&v);
            let context = super::call_toast::ToastContext::from_push(&v);
            return Some(Self {
                notification: None,
                forked: Some(v),
                attached: None,
                group_thread,
                context,
            });
        }
        let notification = super::parse_call_notification(json)?;
        notification
            .call_invitation
            .as_ref()?
            .links
            .as_ref()?
            .acceptance
            .as_ref()?;
        Some(Self {
            notification: Some(notification),
            forked: None,
            attached: None,
            group_thread: group_thread_of(&v),
            context: super::call_toast::ToastContext::from_push(&v),
        })
    }

    /// The group chat whose group call this is (Teams' group calls ring
    /// everyone in the chat); `None` for a 1:1 call.
    pub fn group_thread(&self) -> Option<&str> {
        self.group_thread.as_deref()
    }

    /// What Teams' incoming-call toast says about the call besides who
    /// calls.
    pub fn toast_context(&self) -> &super::call_toast::ToastContext {
        &self.context
    }

    /// The caller's display name, or "Unknown caller".
    pub fn caller_name(&self) -> String {
        self.caller_field("displayName")
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| crate::i18n::tr_id("Unknown caller", "calling:k7mbq3lf2"))
    }

    /// The callback tag its attach (the video probe) would have given it
    /// (TASK-0661): an invitation joined instead of answered leaves it, so
    /// its late events aren't the joined call's.
    pub fn callback_tag(&self) -> Option<String> {
        self.call_id().as_deref().and_then(call_tag_of)
    }

    /// The caller's MRI (for example `8:orgid:<oid>`).
    pub fn caller_id(&self) -> Option<String> {
        self.caller_field("id")
    }

    /// The service's call id, stable across the events of one call.
    pub fn call_id(&self) -> Option<String> {
        match (&self.notification, &self.forked) {
            (Some(n), _) => n.debug_content.as_ref().and_then(|d| d.call_id.clone()),
            (None, Some(v)) => str_at(v, "/debugContent/callId"),
            _ => None,
        }
    }

    /// The invitation's `invitationData` (a forked call's once attached,
    /// [`CallAuth::probe_video`]), as Teams' incoming call carries it.
    pub fn invitation_data(&self) -> Option<&serde_json::Value> {
        self.notification
            .as_ref()
            .or(self.attached.as_ref())
            .and_then(|n| n.call_invitation.as_ref())
            .and_then(|i| i.invitation_data.as_ref())
            .filter(|d| d.is_object())
    }

    /// The meeting the invitation is into, once attached (`meetingDetails`).
    /// The conversation's roster when the call was attached, as a roster
    /// update (`conversation/rosterUpdate/`) carries it.
    pub fn initial_roster_event(&self) -> Option<serde_json::Value> {
        let participants = self
            .attached
            .as_ref()
            .and_then(|n| n.initial_roster.clone())?;
        Some(
            serde_json::json!({ "callAgentPath": "conversation/rosterUpdate/", "body": { "type": "Delta", "participants": participants } }),
        )
    }

    pub fn meeting_details(&self) -> Option<&serde_json::Value> {
        self.attached
            .as_ref()
            .and_then(|n| n.meeting_details.as_ref())
    }

    /// The caller's tenant (`callNotification.from.tenantId`, else the
    /// invitation's `participants.from.tenantId`), for Teams' participant
    /// type (InTenant / Federated).
    pub fn caller_tenant(&self) -> Option<String> {
        self.forked
            .as_ref()
            .and_then(|v| str_at(v, "/callNotification/from/tenantId"))
            .or_else(|| {
                let n = self.notification.as_ref().or(self.attached.as_ref())?;
                n.participants.as_ref()?.from.as_ref()?.tenant_id.clone()
            })
    }

    /// The conversation's chat (`groupChat.threadId`): a group chat, a
    /// meeting's chat or a channel.
    pub fn thread_id(&self) -> Option<String> {
        self.forked
            .as_ref()
            .and_then(|v| str_at(v, "/groupChat/threadId"))
            .filter(|t| t.starts_with("19:"))
            .or_else(|| self.group_thread.clone())
    }

    /// Whether this is an invitation into a meeting or group conversation
    /// (Teams' teamsCallType Conference), not a 1:1 call.
    pub fn is_conference(&self) -> bool {
        self.group_thread.is_some()
            || self.forked.as_ref().is_some_and(|v| {
                v.pointer("/conversationInvitation/isMultiParty")
                    .and_then(|b| b.as_bool())
                    == Some(true)
                    || v.pointer("/callNotification/conversationType")
                        .and_then(|t| t.as_str())
                        .is_some_and(|t| !t.eq_ignore_ascii_case("p2p") && !t.is_empty())
            })
    }

    /// The early attach's reply ([`CallAuth::probe_video_request`]): the
    /// full invitation is kept for answering.
    pub fn probed(&mut self, attached: Result<CallNotification>) {
        match attached {
            Ok(n) => {
                if let Some(inv) = n.call_invitation.as_ref() {
                    self.context.merge_invitation(&serde_json::json!({
                        "spamProperties": inv.spam_properties,
                        "customContext": inv.custom_context,
                        "transferor": inv.transferor,
                    }));
                }
                self.attached = Some(n)
            }
            Err(e) => tracing::info!("Early attach failed: {:#}", e),
        }
    }

    /// Whether the caller offered video (known up front only for legacy
    /// invitations; forked ones reveal it after attaching).
    pub fn has_video(&self) -> bool {
        let modalities = self
            .notification
            .as_ref()
            .and_then(|n| n.call_invitation.as_ref())
            .and_then(|inv| inv.call_modalities.as_ref())
            .is_some_and(|mods| mods.iter().any(|m| m.eq_ignore_ascii_case("video")));
        // Forked calls: the attached invitation's offer says.
        let offered = self
            .attached
            .as_ref()
            .and_then(|n| {
                n.call_invitation
                    .as_ref()?
                    .media_content
                    .as_ref()?
                    .blob
                    .clone()
            })
            .and_then(|b| webrtc_audio::WebRtcOffer::parse(&b))
            .and_then(|o| o.video)
            .is_some_and(|v| v.sends);
        modalities || offered
    }

    fn caller_field(&self, field: &str) -> Option<String> {
        match (&self.notification, &self.forked) {
            (Some(n), _) => {
                let from = n.participants.as_ref()?.from.as_ref()?;
                match field {
                    "id" => from.id.clone(),
                    _ => from.display_name.clone(),
                }
            }
            (None, Some(v)) => str_at(v, &format!("/callNotification/from/{field}")),
            _ => None,
        }
    }
}

fn str_at(v: &serde_json::Value, pointer: &str) -> Option<String> {
    v.pointer(pointer)
        .and_then(|x| x.as_str())
        .map(str::to_string)
}

/// Call SDP (`kind` "sdp-…") goes to the log at debug level, without its
/// secrets (ICE passwords, SDES keys), so what a call offered and answered
/// shows when it fails. Developer aid: with `OST_TROUTER_DUMP_DIR` set,
/// every `kind` is kept for protocol work (owner-only files; off by
/// default).
pub(crate) fn debug_dump(kind: &str, text: &str) {
    if kind.starts_with("sdp") {
        tracing::debug!(
            kind,
            sdp = %crate::redact::scrub_secrets(text).replace("\r\n", "\n"),
            "call SDP"
        );
    }
    let Some(dir) = crate::dev_env("OST_TROUTER_DUMP_DIR") else {
        return;
    };
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    if let Ok(mut f) = opts.open(std::path::Path::new(&dir).join(format!("{kind}-{ts}.txt"))) {
        use std::io::Write;
        let _ = f.write_all(text.as_bytes());
    }
}

/// Who we are in call signalling.
#[derive(Clone)]
struct LocalParticipant {
    id: String,
    display_name: String,
    endpoint_id: String,
    participant_id: String,
    /// Our Trouter callback base, with this call's tag in it when it has
    /// one (`…/x<tag>/`): its events then carry it as `callTag`.
    trouter_surl: String,
    /// This call's callback tag ([`call_tag_of`]), as a placed
    /// call's ([`super::outgoing::new_call_tag`]).
    call_tag: Option<String>,
}

impl LocalParticipant {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "displayName": self.display_name,
            "endpointId": self.endpoint_id,
            "participantId": self.participant_id,
            "languageId": "en-US",
        })
    }

    /// A callback URL on our Trouter socket, as Teams builds them.
    fn callback(&self, path: &str) -> String {
        signaling::trouter_callback(&self.trouter_surl, &self.endpoint_id, path)
    }
}

/// Capabilities the Teams web client advertises for an answering endpoint.
const ENDPOINT_CAPABILITIES: u64 = 73463;

/// Whether a link from a call push is one of Teams' services (our Skype
/// token goes only there): https on teams.microsoft.com, skype.com or
/// trouter.io.
pub(crate) fn is_service_link(url: &str) -> bool {
    crate::auth::token_hosts::allowed(url, crate::auth::token_hosts::Audience::Teams)
}

/// The content type of our answer to a re-offer: the offer's own. A group
/// call's mixer re-offers `application/sdp-ngc-1.0` and ends the call
/// ("AnswerContentTypeNotConsistent") when the answer says otherwise.
fn reanswer_content_type(neg: &serde_json::Value) -> String {
    str_at(neg, "/mediaContent/contentType").unwrap_or_else(|| "application/sdp".into())
}

/// The content type an offer in the call came in, when it says: a call's
/// offers must keep to one, so ours follow the last (a hold's music mixer
/// offers `application/sdp-ngc-0.5` where calls start with
/// `application/sdp-ngc-1.0`, and a later re-offer of ours in 1.0 ends the
/// call with OfferContentTypeNotConsistent, TASK-0480).
fn offered_content_type(neg: &serde_json::Value) -> Option<String> {
    str_at(neg, "/mediaContent/contentType").filter(|t| !t.trim().is_empty())
}

/// Our re-offer's body (Teams' `mediaNegotiation`), in the call's offer
/// content type.
fn reoffer_body(
    sender: serde_json::Value,
    links: serde_json::Value,
    sdp: &str,
    modalities: serde_json::Value,
    content_type: &str,
) -> serde_json::Value {
    serde_json::json!({
        "mediaNegotiation": {
            "callModalities": modalities,
            "sender": sender,
            "links": links,
            "mediaContent": {
                "blob": sdp,
                "contentType": content_type,
                "newOffer": false,
                "escalationOccurring": false,
            },
        }
    })
}

/// Answer a re-offer from the other side. A plain re-offer (the same
/// media, directions changed) gets our earlier SDP mirrored. A new offer
/// (`newOffer`: Teams moving the call onto a media processor, as its Hold
/// does to play music, or escalating to a group call) gets a fresh answer,
/// and the media moves to a new session with ICE and DTLS against it.
/// `me`: our participant JSON and media-acknowledgement callback.
/// `controller`: in a meeting, our `clientContentForMediaController`
/// callbacks, which Teams repeats in each answer.
///
/// A meeting's processor moves the call to itself with a new offer when a
/// lobby admits us (TASK-0213): it offers the lines of our first offer
/// again — audio, camera, receive slots, sharing, data — under mids of its
/// own. Teams (pluginless, measured 2026-11-16) answers on a new peer
/// connection with every line, creates `main-channel` on it at once and
/// drops the old one once the new is connected; its media control plane
/// then starts over with a new `syn`. OST does the same: the new session
/// is a meeting session with its data channel, answering with the
/// processor's mids ([`webrtc_audio::MidMap`]).
/// Returns whether the other side has us on hold.
///
/// An operation on the call's media session (TASK-0490): the offer is read
/// and a re-answer made from the session now; the answer is sent, and a
/// new offer's session connects, without the call; the session changes
/// only in the apply steps.
pub(crate) fn answer_renegotiation_op(
    http: &reqwest::Client,
    skype_token: &str,
    session: &Option<webrtc_audio::WebRtcAudioSession>,
    me: Option<(serde_json::Value, String)>,
    controller: Option<serde_json::Value>,
    event: &serde_json::Value,
) -> Op<Option<webrtc_audio::WebRtcAudioSession>, bool> {
    match prepare_reanswer(session, me, controller, event) {
        Ok(prepared) => {
            let (http, token) = (http.clone(), skype_token.to_string());
            Op::staged(
                async move { send_reanswer(&http, &token, prepared).await },
                apply_reanswer,
            )
        }
        Err(e) => Op::fail(e),
    }
}

/// How long the answer to a peer's re-offer waits: a 1:1 call's re-offer
/// that asks for nothing but other video limits than the last one answered,
/// again and again, is answered later and later (TASK-1007,
/// [`super::reoffer_pace`]); anything else, and a new offer, at once.
pub fn reoffer_hold(
    session: &Option<webrtc_audio::WebRtcAudioSession>,
    event: &serde_json::Value,
) -> std::time::Duration {
    let Some(neg) = event
        .pointer("/body/mediaNegotiation")
        .or_else(|| event.get("mediaNegotiation"))
    else {
        return std::time::Duration::ZERO;
    };
    let new_offer = neg
        .pointer("/mediaContent/newOffer")
        .and_then(|v| v.as_bool())
        == Some(true);
    match (session, str_at(neg, "/mediaContent/blob")) {
        (Some(s), Some(offer)) if !new_offer => s.reoffer_hold(&offer),
        _ => std::time::Duration::ZERO,
    }
}

/// A peer's re-offer read, and what of our session answering it needs.
struct Reanswer {
    offer: String,
    url: String,
    neg: serde_json::Value,
    new_offer: bool,
    meeting: bool,
    from_mixer: bool,
    /// The re-answer, made from our session (an offer that isn't new).
    reanswer: Option<String>,
    /// What we send, for a meeting answer that names nothing.
    sharing: bool,
    camera: bool,
    me: Option<(serde_json::Value, String)>,
    controller: Option<serde_json::Value>,
}

fn prepare_reanswer(
    session: &Option<webrtc_audio::WebRtcAudioSession>,
    me: Option<(serde_json::Value, String)>,
    controller: Option<serde_json::Value>,
    event: &serde_json::Value,
) -> Result<Reanswer> {
    let neg = event
        .pointer("/body/mediaNegotiation")
        .or_else(|| event.get("mediaNegotiation"))
        .context("Not a renegotiation")?;
    let offer = str_at(neg, "/mediaContent/blob").context("Re-offer without SDP")?;
    let url = str_at(neg, "/links/mediaAnswer").context("Re-offer without a mediaAnswer link")?;
    let current = session.as_ref().context("No WebRTC media to renegotiate")?;
    debug_dump("sdp-reoffer", &offer);
    let new_offer = neg
        .pointer("/mediaContent/newOffer")
        .and_then(|v| v.as_bool())
        == Some(true);
    // Teams' mixer moving a 1:1 call to itself (a hold's music, TASK-0504):
    // Teams answers it as a meeting processor's offer (data channel, media
    // control plane), so a share after the hold reaches the other side.
    let from_mixer = neg
        .pointer("/mediaContent/fromMixer")
        .and_then(|v| v.as_bool())
        == Some(true);
    let reanswer = if new_offer {
        None
    } else {
        Some(current.answer_reoffer(&offer)?)
    };
    Ok(Reanswer {
        neg: neg.clone(),
        url,
        new_offer,
        meeting: current.is_meeting(),
        from_mixer,
        reanswer,
        sharing: current.is_sharing(),
        camera: current.camera_on(),
        me,
        controller,
        offer,
    })
}

/// A new offer's media, ready to start once the answer is taken.
type MovedMedia = (
    webrtc_audio::LocalAudio,
    webrtc_audio::WebRtcOffer,
    Option<webrtc_audio::MidMap>,
);

/// What the re-answer sent leaves to apply: our answer's SDP, a new
/// offer's media, the offer, and the content type it came in.
type SentReanswer = (String, Option<MovedMedia>, String, Option<String>);

async fn send_reanswer(
    http: &reqwest::Client,
    skype_token: &str,
    r: Reanswer,
) -> Result<SentReanswer> {
    let Reanswer {
        offer,
        url,
        neg,
        new_offer,
        meeting,
        from_mixer,
        reanswer,
        sharing,
        camera,
        me,
        controller,
    } = r;
    let neg = &neg;
    let mut moved = None;
    let sdp = if let Some(sdp) = reanswer {
        sdp
    } else {
        let map = (meeting || from_mixer)
            .then(|| webrtc_audio::MidMap::for_meeting_offer(&offer))
            .flatten();
        let mut local = webrtc_audio::LocalAudio::prepare().await?;
        match map {
            Some(map) => {
                let canonical = map.to_ours(&offer);
                let mut parsed = webrtc_audio::WebRtcOffer::parse(&canonical)
                    .context("New offer without DTLS-SRTP")?;
                local.meeting = true;
                local.receive_video = true;
                local.twcc_id =
                    super::twcc::offered_extension_id(&offer).unwrap_or(super::twcc::EXTENSION_ID);
                let ours = local.answer_sdp_meeting(&canonical, &parsed);
                // What the processor sends on the slots and the sharing
                // line: the types we answered there.
                let slot_pt = parsed
                    .slots
                    .first()
                    .and_then(|s| webrtc_audio::answered_pt(&ours, &s.mid));
                let share_pt = parsed
                    .share_slot
                    .as_ref()
                    .and_then(|s| webrtc_audio::answered_pt(&ours, &s.mid));
                if let (Some(a), Some(b)) = (slot_pt.or(share_pt), share_pt.or(slot_pt)) {
                    local.answered_pts = Some((a, b));
                }
                for s in parsed.slots.iter_mut().chain(parsed.share_slot.iter_mut()) {
                    if let Some(pt) = webrtc_audio::answered_pt(&ours, &s.mid) {
                        s.pt = pt;
                    }
                }
                tracing::info!(
                    slots = parsed.slots.len(),
                    data = ?parsed.data_stream,
                    share = parsed.share_slot.is_some(),
                    twcc = local.twcc_id,
                    "answering the meeting processor's move as a meeting"
                );
                let wire = map.to_wire(&ours);
                moved = Some((local, parsed, Some(map)));
                wire
            }
            None => {
                let parsed = webrtc_audio::WebRtcOffer::parse(&offer)
                    .context("New offer without DTLS-SRTP")?;
                // As a call's first answer: the offered video is taken
                // (received, and sending when our camera is on), so the
                // camera carries on in the new session.
                let video = cfg!(feature = "video") && parsed.video.is_some();
                local.receive_video = video;
                local.camera_on = video && camera;
                local.take_offered_twcc(&parsed);
                let sdp = local.answer_sdp_with(&parsed, video);
                moved = Some((local, parsed, None));
                sdp
            }
        }
    };
    debug_dump("sdp-reanswer", &sdp);
    let content_type = reanswer_content_type(neg);
    // The type this offer came in: our own offers in the call follow it.
    let offered_type = offered_content_type(neg);
    tracing::info!(%content_type, new_offer, "answering a re-offer");
    // A meeting's answers say what the call carries, as Teams' do (the
    // processor's offers name nothing).
    let meeting_answer = meeting || moved.as_ref().is_some_and(|m| m.2.is_some());
    let modalities = match neg.get("callModalities") {
        Some(serde_json::Value::Array(a)) if meeting_answer && a.is_empty() => {
            share_modalities(sharing, camera)
        }
        Some(m) => m.clone(),
        None => serde_json::json!(["audio"]),
    };
    let mut answer = serde_json::json!({
        "callModalities": modalities,
        "mediaContent": { "blob": sdp, "contentType": content_type },
    });
    if let Some((sender, ack)) = me {
        answer["sender"] = sender;
        answer["links"] = serde_json::json!({ "mediaAcknowledgement": ack });
    }
    if let Some(c) = controller.filter(|_| meeting) {
        answer["clientContentForMediaController"] = c;
    }
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        &url,
        &serde_json::json!({ "mediaAnswer": answer }),
        "Re-answer",
    )
    .await?;
    Ok((sdp, moved, offer, offered_type))
}

/// A re-answer's new media session, connected but not installed yet: if
/// its call is gone before it is (the step that installs it is dropped),
/// it ends as superseded, leaving the echo canceller and the media state
/// to the call that goes on.
struct Unclaimed(Option<webrtc_audio::WebRtcAudioSession>);

impl Drop for Unclaimed {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            tracing::info!("a re-answer's new media session ends unused");
            session.supersede();
        }
    }
}

/// The re-answer was taken: a re-answered offer's type is noted; a new
/// offer's session starts (without the call), then takes over from the old
/// one.
fn apply_reanswer(
    session: &mut Option<webrtc_audio::WebRtcAudioSession>,
    sent: Result<SentReanswer>,
) -> Applied<Option<webrtc_audio::WebRtcAudioSession>, bool> {
    let (sdp, moved, offer, offered_type) = match sent {
        Ok(s) => s,
        Err(e) => return Applied::Done(Err(e)),
    };
    let Some((mut local, parsed, map)) = moved else {
        if let (Some(s), Some(t)) = (session.as_ref(), &offered_type) {
            s.set_offer_content_type(t);
        }
        return Applied::Done(Ok(session.as_ref().is_some_and(|s| s.is_held_by_peer())));
    };
    // The new session starts as the old one is (muted, held, without
    // audio): no frame of the microphone goes out before it takes over (and
    // is set again then).
    if let Some(s) = session.as_ref() {
        local.start_muted = s.is_muted();
        local.start_held = s.is_held();
        local.start_no_audio = s.is_no_audio();
    }
    Applied::Then(Op::new(
        async move {
            webrtc_audio::WebRtcAudioSession::start(local, parsed)
                .await
                .map(|s| Unclaimed(Some(s)))
        },
        move |session: &mut Option<webrtc_audio::WebRtcAudioSession>, fresh| {
            let Some(mut fresh) = fresh?.0.take() else {
                anyhow::bail!("No new media session");
            };
            // What the old session does now (the camera may have been
            // turned off or on while the new one connected).
            let (muted, held, no_audio) = session.as_ref().map_or((false, false, false), |s| {
                (s.is_muted(), s.is_held(), s.is_no_audio())
            });
            let camera = session
                .as_ref()
                .and_then(|current| current.camera_on().then(|| current.camera_device()));
            // A camera is one device: the old session lets it go first, or
            // the new one finds it busy and the camera is lost (it was on
            // while we waited in a lobby, TASK-0324).
            if camera.is_some()
                && let Some(old) = session.as_mut()
                && let Err(e) = old.set_camera(false, None)
            {
                tracing::debug!("camera kept by the old media session: {e:#}");
            }
            fresh.set_local_sdp(&sdp);
            if let Some(old) = session.as_ref() {
                fresh.take_reoffer_pace(old);
            }
            // End-to-end encryption as the new answer agreed it (as a
            // first answer's sets it).
            fresh.set_e2ee(
                sdp.lines()
                    .any(|l| l.trim_end() == webrtc_audio::E2EE_ATTRIBUTE),
            );
            fresh.set_muted(muted);
            fresh.set_no_audio(no_audio);
            fresh.set_held(held);
            // The offer that moved the media may itself hold us (sendonly or
            // inactive audio): the new session knows it, as a re-answer would.
            fresh.set_held_by_peer(webrtc_audio::offer_holds(&offer));
            if let Some(t) = &offered_type {
                fresh.set_offer_content_type(t);
            }
            if let Some(map) = map {
                fresh.set_mid_map(map);
            }
            // Our camera goes on sending from the new session.
            if let Some(device) = camera
                && let Err(e) = fresh.set_camera(true, device)
            {
                tracing::warn!("camera not taken over by the new media session: {e:#}");
            }
            tracing::info!(meeting = fresh.is_meeting(), "media moved to the new offer");
            // The old session (its socket, camera and tasks) stops here; the
            // call's echo canceller and send estimate are the new one's.
            if let Some(old) = session.as_ref() {
                old.supersede();
            }
            *session = Some(fresh);
            Ok(session.as_ref().is_some_and(|s| s.is_held_by_peer()))
        },
    ))
}

/// What a share re-offer says the call carries (Teams' media types).
pub(crate) fn share_modalities(sharing: bool, camera: bool) -> serde_json::Value {
    let mut m = vec!["Audio"];
    if camera {
        m.push("Video");
    }
    m.push(if sharing {
        "ScreenSharer"
    } else {
        "ScreenViewer"
    });
    serde_json::json!(m)
}

/// Offer a change to the call's media ourselves (Teams'
/// `mediaRenegotiation`), as Teams does to start or stop sharing a screen.
/// The answer comes back to our `call/mediaAnswer/` callback (or a
/// refusal to `call/rejection/`).
pub(crate) async fn request_reoffer(
    http: &reqwest::Client,
    skype_token: &str,
    link: &str,
    sender: serde_json::Value,
    cb: impl Fn(&str) -> String,
    sdp: &str,
    modalities: serde_json::Value,
    content_type: &str,
) -> Result<()> {
    if !is_service_link(link) {
        anyhow::bail!("The renegotiation link isn't a Teams service");
    }
    let links = serde_json::json!({
        "mediaAnswer": cb("call/mediaAnswer/"),
        "rejection": cb("call/rejection/"),
    });
    let body = reoffer_body(sender, links, sdp, modalities, content_type);
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        link,
        &body,
        "Re-offer",
    )
    .await?;
    Ok(())
}

/// The other side's answer to our re-offer, and where to acknowledge it
/// (Teams waits for the acknowledgement before it calls the change done).
#[derive(Debug, PartialEq)]
pub struct ReofferAnswer {
    pub sdp: String,
    pub ack: Option<String>,
}

/// The other side refused our re-offer (its `call/rejection/` reply).
#[derive(Debug)]
pub struct ReofferRefused {
    why: String,
    /// For glare: its own renegotiation was in progress.
    pub glare: bool,
}

impl std::fmt::Display for ReofferRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "The other side {}", self.why)
    }
}

impl std::error::Error for ReofferRefused {}

/// Whether `e` is the other side refusing our re-offer for glare.
pub fn is_glare(e: &anyhow::Error) -> bool {
    e.downcast_ref::<ReofferRefused>().is_some_and(|r| r.glare)
}

/// The other side's reply to our re-offer: `Some(Ok(answer))`, or
/// `Some(Err(..))` when it refused ([`ReofferRefused`]); `None` for other
/// events.
pub fn reoffer_reply(json: &str) -> Option<Result<ReofferAnswer>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = v.get("callAgentPath")?.as_str()?;
    if path.starts_with("call/mediaAnswer") {
        let blob = v
            .pointer("/body/mediaAnswer/mediaContent/blob")
            .and_then(|b| b.as_str())
            .map(str::to_string);
        let ack = str_at(&v, "/body/mediaAnswer/links/mediaAcknowledgement")
            .filter(|l| is_service_link(l));
        Some(
            blob.context("Answer without SDP")
                .map(|sdp| ReofferAnswer { sdp, ack }),
        )
    } else if path.starts_with("call/rejection") {
        let body = v.get("body").cloned().unwrap_or_default();
        let why = [
            "/mediaRejection/phrase",
            "/rejection/phrase",
            "/mediaNegotiationFailure/phrase",
        ]
        .iter()
        .find_map(|p| body.pointer(p).and_then(|x| x.as_str()))
        .map(str::to_string)
        .unwrap_or_else(|| {
            // Cut on a character (String::truncate panicked inside one,
            // TASK-0456).
            let s = body.to_string();
            format!("refused: {}", crate::text::truncate_utf8(&s, 300))
        });
        // Glare: refused because its own renegotiation is in progress
        // (Teams' GLARE_ERROR 491, MEDIA_GLARE_ERROR 3118,
        // "NegotiationIsInProgress"); ours goes again once theirs is done.
        let glare = ["/mediaRejection", "/rejection", "/mediaNegotiationFailure"]
            .iter()
            .filter_map(|p| body.pointer(p))
            .any(|r| {
                r.get("code").and_then(|c| c.as_u64()) == Some(491)
                    || r.get("subCode").and_then(|c| c.as_u64()) == Some(3118)
                    || r.get("phrase").and_then(|c| c.as_str()) == Some("NegotiationIsInProgress")
            });
        Some(Err(anyhow::Error::new(ReofferRefused { why, glare })))
    } else {
        None
    }
}

/// Put the other person on hold as Teams does (its "serverHoldV2"): the
/// call controller moves them onto music, and returns the resume link.
pub(crate) async fn request_hold(
    http: &reqwest::Client,
    skype_token: &str,
    hold_link: &str,
    completion: &str,
) -> Result<String> {
    let body = serde_json::json!({
        "hold": { "holdType": "musicOnHold", "links": { "holdCompletion": completion } }
    });
    let reply = cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        hold_link,
        &body,
        "Hold",
    )
    .await?;
    let resume =
        str_at(&reply, "/holdResponse/links/resume").context("Hold reply without a resume link")?;
    if !is_service_link(&resume) {
        anyhow::bail!("Hold reply's resume link isn't a Teams service");
    }
    Ok(resume)
}

/// Take the call off hold (the resume link from `request_hold`).
/// A held call's resume (the call controller's, sent with the resume
/// link) answered: the resume link is cleared only once that succeeded, so
/// a failed resume (a network error, a 5xx) can be tried again rather than
/// leaving the call on hold with no way back.
pub(crate) fn settle_resume(resume_link: &mut Option<String>, resumed: Result<()>) -> Result<()> {
    resumed?;
    *resume_link = None;
    Ok(())
}

pub(crate) async fn request_resume(
    http: &reqwest::Client,
    skype_token: &str,
    resume_link: &str,
    completion: &str,
) -> Result<()> {
    let body = serde_json::json!({ "resume": { "links": { "resumeCompletion": completion } } });
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        resume_link,
        &body,
        "Resume",
    )
    .await?;
    Ok(())
}

/// How a call is handed on (Teams' Transfer the call dialog, V2; its
/// callTransferService `transferCall`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransferHow {
    /// Consult then transfer: our consult call with the target (its
    /// `links.replace`), which the transferred call replaces.
    pub replaces: Option<String>,
    /// "Transfer to their work voicemail" (`transferCallToVoicemail`).
    pub to_voicemail: bool,
    /// "Include a call topic for the recipient": shown on their toast.
    pub topic: Option<String>,
    /// "Ring back if there's no answer." (safe transfer V2).
    pub ring_back: bool,
}

/// The longest call topic Teams' dialog takes ("0/48 characters").
pub const TRANSFER_TOPIC_MAX: usize = 48;

/// Teams' transfer request (`callTransfer`, as its calling stack builds
/// it, calling-pluginless `lG`: the target, our transferor details, the
/// acceptance and completion callbacks). A consult-then-transfer names the
/// consult call it replaces, `replacementDetails {replaces: <that call's
/// links.replace>}`, so the target's consult call is swapped for the
/// transferred one. A transfer to voicemail sets the target's
/// `endpointType: "voicemail"` and carries nothing else; an audio transfer
/// carries Teams' `transferContext` (`{customContext: {callDetails:
/// {callTopic}}}`, the topic the target's toast shows), and a safe one
/// (Ring back) `disableForwardingAndUnanswered: true`, so the call comes
/// back to us rather than going to their voicemail or forwarding.
pub fn transfer_body(
    target: &str,
    transferor: serde_json::Value,
    cb: impl Fn(&str) -> String,
    how: &TransferHow,
) -> Result<serde_json::Value> {
    let oid = crate::identity::work_object_id(target).context("Not a person to transfer to")?;
    if uuid::Uuid::parse_str(oid).is_err() {
        anyhow::bail!("Not a person to transfer to");
    }
    let mut body = serde_json::json!({
        "callTransfer": {
            "target": { "id": target },
            "transferor": { "details": transferor, "authorizationToken": null },
            "links": {
                "transferAcceptance": cb("call/transferAcceptance/"),
                "transferCompletion": cb("call/transferCompletion/"),
            },
        }
    });
    let t = &mut body["callTransfer"];
    if let Some(r) = &how.replaces {
        t["replacementDetails"] = serde_json::json!({ "replaces": r });
    } else if how.to_voicemail {
        t["target"]["endpointType"] = "voicemail".into();
    } else {
        let mut details = serde_json::json!({});
        if let Some(topic) = how
            .topic
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            details["callTopic"] = topic
                .chars()
                .take(TRANSFER_TOPIC_MAX)
                .collect::<String>()
                .into();
        }
        t["transferContext"] = serde_json::json!({ "customContext": { "callDetails": details } });
        if how.ring_back {
            t["disableForwardingAndUnanswered"] = true.into();
        }
    }
    Ok(body)
}

/// Teams' Park Call request (its web stack's `parkByTransfer` for
/// "teamPark": a transfer to ourselves naming the park type): the service
/// moves the other side to the park server and answers on
/// `call/transferCompletion` with `unparkContent.pickupCode`.
pub fn park_body(
    me: &str,
    transferor: serde_json::Value,
    cb: impl Fn(&str) -> String,
) -> serde_json::Value {
    serde_json::json!({
        "callTransfer": {
            "target": { "id": me },
            "transferor": { "details": transferor, "authorizationToken": null },
            "parkType": "teamPark",
            "links": {
                "transferAcceptance": cb("call/transferAcceptance/"),
                "transferCompletion": cb("call/transferCompletion/"),
            },
        }
    })
}

/// A park's pickup code from its `call/transferCompletion` (code 0 with
/// `unparkContent.pickupCode`).
pub fn park_pickup_code(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let body = v.get("body").unwrap_or(&v);
    let code = body.pointer("/unparkContent/pickupCode")?;
    code.as_str()
        .map(str::to_string)
        .or_else(|| code.as_i64().map(|c| c.to_string()))
}

/// Send a park request on a call's transfer link.
pub(crate) async fn request_park(
    http: &reqwest::Client,
    skype_token: &str,
    transfer_link: &str,
    me: &str,
    transferor: serde_json::Value,
    cb: impl Fn(&str) -> String,
) -> Result<()> {
    let body = park_body(me, transferor, cb);
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        transfer_link,
        &body,
        "Park",
    )
    .await?;
    Ok(())
}

/// Hand the call to someone else (Teams' Transfer): the call controller
/// rings `target` (an `8:orgid:` MRI) and connects them in our place (see
/// [`TransferHow`]: into the consult call we have with them, their
/// voicemail, with a topic or a ring back).
/// `transferor`: our participant details; `cb`: makes our callback URLs.
pub(crate) async fn request_transfer(
    http: &reqwest::Client,
    skype_token: &str,
    transfer_link: &str,
    target: &str,
    transferor: serde_json::Value,
    cb: impl Fn(&str) -> String,
    how: &TransferHow,
) -> Result<()> {
    let body = transfer_body(target, transferor, cb, how)?;
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        transfer_link,
        &body,
        "Transfer",
    )
    .await?;
    Ok(())
}

/// Who ended a call, from its end event (`callEnd.sender`, or a
/// conversation end's `callControllerTransactionEnd.sender`). The ends of
/// a call a consult transfer replaced name the transferor, which tells
/// them from the ends of the call that replaced it.
pub fn end_sender(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let body = v.get("body").unwrap_or(&v);
    [
        "/callEnd/sender/id",
        "/callControllerTransactionEnd/sender/id",
        "/sender/id",
    ]
    .iter()
    .find_map(|p| body.pointer(p).and_then(|s| s.as_str()))
    .map(str::to_string)
}

/// A call that replaces the one we're in (`call/replacement/`: someone we
/// consulted with transferred their caller to us, or a merge moved us):
/// the new call's invitation, to be answered at once (Teams'
/// onIncomingCallReplacement, `callType` "replaces"). The event's body is
/// the invitation itself.
pub fn replacement_invitation(json: &str) -> Option<IncomingCall> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = v.get("callAgentPath").and_then(|p| p.as_str())?;
    if !path.starts_with("call/replacement") {
        return None;
    }
    IncomingCall::parse(&v.get("body")?.to_string())
}

/// Someone transferring (or parking) the call we're in asks us to make the
/// new call (`call/transfer/` with `callTransfer`, captured 2026-11-17 when
/// Teams desktop parked a call with OST: target = the parker, `parkType`
/// "teamPark", `isConsultative`, `replacementDetails`, a transferor with the
/// service's authorization token, and acceptance and completion links).
#[derive(Debug, Clone, PartialEq)]
pub struct TransferRequest {
    pub target_mri: String,
    pub target_name: String,
    /// `{details, authorizationToken}`, sent back in the new call's
    /// `callInvitation.transferor`.
    pub transferor: serde_json::Value,
    /// The transferor's `transferContext`, sent back as
    /// `callInvitation.clientTransferContext`.
    pub transfer_context: Option<serde_json::Value>,
    /// "teamPark", "callPark"… for a park; None for a transfer.
    pub park_type: Option<String>,
    pub acceptance_link: Option<String>,
    pub completion_link: Option<String>,
}

/// Read a transfer request from a call event.
pub fn transfer_request(json: &str) -> Option<TransferRequest> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = v
        .get("callAgentPath")
        .and_then(|p| p.as_str())
        .unwrap_or_default();
    if !path.is_empty() && !path.starts_with("call/transfer/") {
        return None;
    }
    let t = v
        .pointer("/body/callTransfer")
        .or_else(|| v.get("callTransfer"))?;
    let target_mri = t.pointer("/target/id")?.as_str()?.to_string();
    let link = |k: &str| {
        t.pointer(&format!("/links/{k}"))
            .and_then(|l| l.as_str())
            .filter(|l| is_service_link(l))
            .map(str::to_string)
    };
    Some(TransferRequest {
        target_name: t
            .pointer("/target/displayName")
            .and_then(|n| n.as_str())
            .unwrap_or_default()
            .to_string(),
        transferor: t
            .get("transferor")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
        transfer_context: t.get("transferContext").filter(|c| !c.is_null()).cloned(),
        park_type: t
            .get("parkType")
            .and_then(|p| p.as_str())
            .filter(|p| !p.is_empty() && *p != "none")
            .map(str::to_string),
        acceptance_link: link("transferAcceptance"),
        completion_link: link("transferCompletion"),
        target_mri,
    })
}

/// Tell the transferor we took their transfer (`{transferAcceptance: {}}`)
/// or how it ended (`{transferCompletion: {code}}`, 0 when the new call
/// connected), as Teams' `signalTransferAcceptedAsync` /
/// `signalTransferCompletedAsync`.
pub async fn answer_transfer_request(
    auth: &CallAuth,
    link: &str,
    completion_code: Option<u64>,
) -> Result<()> {
    let body = match completion_code {
        None => serde_json::json!({ "transferAcceptance": {} }),
        Some(code) => serde_json::json!({ "transferCompletion": { "code": code } }),
    };
    cc_request(
        &auth.http,
        &auth.skype_token,
        reqwest::Method::POST,
        link,
        &body,
        "Transfer answer",
    )
    .await?;
    Ok(())
}

/// A transfer's outcome from `call/transferCompletion`: Some(Ok) when the
/// target took the call, Some(Err(phrase)) when it failed.
/// Whether an event is a transfer's acceptance (`call/transferAcceptance`,
/// `{transferAcceptance: {}}`): the one transferred has taken the call. A
/// blind transfer is done then (Teams resolves its BlindTransfer on it);
/// others wait for the completion ([`transfer_outcome`]).
pub fn transfer_accepted(json: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    let path = v
        .get("callAgentPath")
        .and_then(|p| p.as_str())
        .unwrap_or_default();
    path.starts_with("call/transferAcceptance")
        || (path.is_empty()
            && (v.pointer("/body/transferAcceptance").is_some()
                || v.get("transferAcceptance").is_some()))
}

pub fn transfer_outcome(json: &str) -> Option<std::result::Result<(), String>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = v
        .get("callAgentPath")
        .and_then(|p| p.as_str())
        .unwrap_or_default();
    let t = v
        .pointer("/body/transferCompletion")
        .or_else(|| v.get("transferCompletion"))
        .filter(|_| path.is_empty() || path.starts_with("call/transferCompletion"))?;
    let code = t.get("code").and_then(|c| c.as_u64()).unwrap_or(0);
    if code < 300 {
        Some(Ok(()))
    } else {
        Some(Err(t
            .get("phrase")
            .and_then(|p| p.as_str())
            .unwrap_or("Transfer failed")
            .to_string()))
    }
}

/// Teams' Hold moves the held side onto a media processor that plays
/// music; `call/retargetCompletion` tells which bot it went to. Returns
/// Some(on hold) for a retarget event.
pub fn retarget_hold(json: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let r = v
        .pointer("/body/retargetCompleted")
        .or_else(|| v.get("retargetCompleted"))?;
    let ok = r.get("code").and_then(|c| c.as_u64()).unwrap_or(0) < 300;
    Some(ok && r.get("audioBotType").and_then(|b| b.as_str()) == Some("audioPlayback"))
}

/// POST a JSON body to a call-controller link and return the JSON reply
/// (or `Null` for an empty one). Errors carry only the HTTP status.
async fn cc_request(
    http: &reqwest::Client,
    skype_token: &str,
    method: reqwest::Method,
    url: &str,
    body: &serde_json::Value,
    what: &str,
) -> Result<serde_json::Value> {
    if !is_service_link(url) {
        anyhow::bail!("{what}: not a Teams service link");
    }
    super::call_request::dev_delay(what).await;
    let resp = http
        .request(method, url)
        .header("X-Skypetoken", skype_token)
        .json(body)
        .send()
        .await
        .with_context(|| format!("{what} failed to send"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let message = format!("{what} failed: HTTP {status}");
        return Err(super::signaling::Refused::new(status, message).into());
    }
    tracing::info!("{what}: HTTP {status}");
    Ok(serde_json::from_str(&text).unwrap_or(serde_json::Value::Null))
}

/// Attach to a forked call: the reply holds the `callInvitation` (SDP offer
/// and links) that legacy notifications carried directly.
async fn attach(
    http: &reqwest::Client,
    skype_token: &str,
    forked: &serde_json::Value,
    me: &LocalParticipant,
) -> Result<CallNotification> {
    let attach_url = str_at(forked, "/callNotification/links/attach").context("No attach link")?;
    let conversation = str_at(forked, "/conversationInvitation/conversationController")
        .context("No conversation controller")?;
    let mut body = serde_json::json!({
        "attach": {
            "requireMediaContent": true,
            "links": { "end": me.callback("call/end/") },
        },
        "capabilities": null,
        "endpointCapabilities": ENDPOINT_CAPABILITIES,
        "additionalActions": [{
            "input": {
                "capabilities": null,
                "endpointCapabilities": ENDPOINT_CAPABILITIES,
                "conversationRequest": {
                    "roster": { "type": "Delta", "rosterUpdate": me.callback("conversation/rosterUpdate/") },
                    "links": {
                        "conversationEnd": me.callback("conversation/conversationEnd/"),
                        "conversationUpdate": me.callback("conversation/conversationUpdate/"),
                        "localParticipantUpdate": me.callback("conversation/localParticipantUpdate/"),
                        "addParticipantSuccess": me.callback("conversation/addParticipantSuccess/"),
                        "addParticipantFailure": me.callback("conversation/addParticipantFailure/"),
                        "receiveMessage": me.callback("conversation/receiveMessage/"),
                    },
                },
                "endpointMetadata": { "holographicCapabilities": 3 },
                "participants": { "from": me.json() },
            },
            "name": "join",
            "url": conversation,
            "waitForResponse": true,
        }],
    });
    if let Some(input) = body.pointer_mut("/additionalActions/0/input") {
        super::room_mode::mark_device(input);
    }
    super::consumer::mark_application(&mut body);
    if let Some(input) = body.pointer_mut("/additionalActions/0/input") {
        super::consumer::mark_application(input);
    }
    if let Some(etag) = str_at(forked, "/debugContent/ecsEtag") {
        body["debugContent"] = serde_json::json!({ "ecsEtag": etag });
    }
    let reply = cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        &attach_url,
        &body,
        "Call attach",
    )
    .await?;
    let shape: Vec<&String> = reply
        .as_object()
        .map(|o| o.keys().collect())
        .unwrap_or_default();
    tracing::info!(?shape, "attach reply");
    debug_dump("attach-reply", &reply.to_string());
    let invitation = reply
        .get("callInvitation")
        .cloned()
        .context("Attach reply has no callInvitation")?;
    let mut notification: CallNotification = serde_json::from_value(serde_json::json!({
        "callInvitation": invitation,
        // `to` is an object here, not the legacy list; only `from` is used.
        "participants": { "from": reply.pointer("/participants/from").cloned() },
        "debugContent": forked.get("debugContent").cloned(),
    }))
    .context("Unexpected callInvitation shape")?;
    // The forked notification's reject link ends a call that was never set up.
    if let Some(links) = notification
        .call_invitation
        .as_mut()
        .and_then(|i| i.links.as_mut())
        && links.end.is_none()
    {
        links.end = str_at(forked, "/callNotification/links/reject");
    }
    // The conversation join's answer describes the meeting (its type and
    // schedule), as a join's does.
    notification.meeting_details = find_key(&reply, "meetingDetails")
        .filter(|d| d.is_object())
        .cloned();
    // And who is in it already (a Teams Rooms device invited into a
    // meeting learns this way what is being presented there).
    notification.initial_roster = find_key(&reply, "roster")
        .and_then(|r| r.get("participants"))
        .filter(|p| p.is_object())
        .cloned();
    // The join's answer itself: the conversation's links (captions need
    // updateEndpointMetadata and addParticipant) and the recorder's state.
    notification.conversation = reply
        .get("additionalActionResponses")
        .and_then(|a| a.as_array())
        .and_then(|a| {
            a.iter()
                .find_map(|r| r.get("output").filter(|o| o.get("links").is_some()))
        })
        .cloned();
    Ok(notification)
}

/// The first value under `key` anywhere in `v` (depth first).
fn find_key<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    match v {
        serde_json::Value::Object(o) => o
            .get(key)
            .or_else(|| o.values().find_map(|x| find_key(x, key))),
        serde_json::Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// An answered call. Dropping it stops the media; call [`ActiveCall::hang_up`]
/// to also end the call for the other side.
pub struct ActiveCall {
    notification: CallNotification,
    /// The accepted leg (the acceptance's callLeg link), for keep-alives
    /// and hang-up.
    call_leg: Option<String>,
    keep_alive: Option<AbortOnDrop<()>>,
    audio: Option<MediaSession>,
    /// Audio with a WebRTC (DTLS-SRTP) caller.
    webrtc: Option<webrtc_audio::WebRtcAudioSession>,
    video: Option<VideoMediaSession>,
    started: Instant,
    /// Who we are in a forked call (sender of re-answers).
    me: Option<LocalParticipant>,
    /// Hold's link, and Resume's once on hold.
    hold_link: Option<String>,
    resume_link: Option<String>,
    transfer_link: Option<String>,
    /// Where our own re-offers go (`links.mediaRenegotiation`).
    renegotiation_link: Option<String>,
    /// Each remote person's merge leg from roster events (their
    /// `callLinks.replacement`), keyed by lowercase MRI.
    remote_legs: std::collections::HashMap<String, serde_json::Value>,
    /// Content-sharing sessions others present that we joined (PowerPoint
    /// Live, Whiteboard: their state updates come to us), by correlation id.
    joined_content: std::collections::HashMap<String, super::content_sharing::Session>,
    /// A meeting we were invited into: where the meeting is told what our
    /// camera and sharing lines do (the acceptance's
    /// `updateMediaDescriptions`), and the requests' count.
    media_descriptions: Option<(String, std::sync::atomic::AtomicU64)>,
    /// The negotiation tags of what we describe (shares, camera).
    tags: super::outgoing::MediaTags,
    /// A meeting we were invited into (a Teams Room's): its call recorder
    /// (live captions), from the attach's join answer and the roster.
    recorder: super::recorder::Tracker,
    /// People we invited from the People pane, by MRI, until the call says
    /// they joined or couldn't be added.
    invited: Vec<String>,
    /// This call's turn for operations that change it (hold and resume,
    /// re-offers): see [`super::call_request`].
    ops: OpQueue,
}

impl Drop for ActiveCall {
    fn drop(&mut self) {
        if let Some(k) = self.keep_alive.take() {
            k.abort();
        }
    }
}

impl ActiveCall {
    /// The call's operation queue (TASK-0490).
    pub fn queue(&self) -> &OpQueue {
        &self.ops
    }

    /// The call's media session (what a re-answer's operation changes).
    fn media_mut(&mut self) -> &mut Option<webrtc_audio::WebRtcAudioSession> {
        &mut self.webrtc
    }

    /// Its media session's call health counts, while it has one (not
    /// while an operation has it out).
    pub fn media_health(&self) -> Option<std::sync::Arc<super::call_health::Media>> {
        self.webrtc
            .as_ref()
            .map(webrtc_audio::WebRtcAudioSession::health)
    }

    /// Pick up what the attach's join answer says about the meeting's
    /// recorder.
    fn with_conversation(mut self) -> Self {
        if let Some(c) = &self.notification.conversation {
            self.recorder = super::recorder::Tracker::from_join(c);
        }
        self
    }

    /// One of the meeting's conversation links (the attach's join answer:
    /// `updateEndpointMetadata`, `addParticipant`…), when we were invited
    /// into a meeting.
    fn conversation_link(&self, name: &str) -> Option<String> {
        self.notification
            .conversation
            .as_ref()?
            .pointer(&format!("/links/{name}"))?
            .as_str()
            .filter(|l| is_service_link(l))
            .map(str::to_string)
    }

    /// The call's participant list (getAllParticipants) as the service
    /// answers it, for what roster form leaves out (a compliance recorder's
    /// endpoints, TASK-0642), as a placed call's
    /// ([`super::outgoing::OutgoingCall::participants_reply_request`]).
    pub fn participants_reply_request(
        &self,
        auth: &CallAuth,
    ) -> Result<impl std::future::Future<Output = Result<serde_json::Value>> + Send + 'static + use<>>
    {
        let link = self
            .conversation_link("getAllParticipants")
            .context("No participant list for this call")?;
        let me = self.me.as_ref().context("Not in the call's conversation")?;
        let body = serde_json::json!({ "from": me.id, "scope": "call", "scenario": 0 });
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Ok(async move {
            cc_request(
                &http,
                &token,
                reqwest::Method::POST,
                &link,
                &body,
                "Participants",
            )
            .await
        })
    }

    /// We joined a meeting's conversation (invited into it, as a Teams
    /// Room is): its captions work as a joined meeting's do.
    pub fn in_meeting_conversation(&self) -> bool {
        self.conversation_link("updateEndpointMetadata").is_some() && self.me.is_some()
    }

    /// What the meeting's call recorder does now.
    pub fn processing(&self) -> super::roster::Processing {
        self.recorder.processing()
    }

    /// Note a roster update's recorder state; true when what it does
    /// changed.
    pub fn apply_processing(&mut self, json: &serde_json::Value) -> bool {
        self.recorder.apply(json)
    }

    /// The meeting's recorder is in the call with a command URL.
    pub fn has_recorder(&self) -> bool {
        self.recorder.has_recorder()
    }

    /// Who we are in the meeting, as its requests name us.
    fn me_json(&self) -> Result<serde_json::Value> {
        Ok(self
            .me
            .as_ref()
            .context("Not in a meeting's conversation")?
            .json())
    }

    /// The meeting's chat thread (the invitation's `meetingDetails` or
    /// group chat).
    fn meeting_thread(&self) -> Option<String> {
        self.notification
            .conversation
            .as_ref()
            .and_then(|c| {
                c.pointer("/meetingDetails/threadId")
                    .or_else(|| c.pointer("/groupChat/threadId"))
                    .or_else(|| find_key(c, "threadId"))
                    .and_then(|t| t.as_str())
                    .filter(|t| t.starts_with("19:"))
                    .map(str::to_string)
            })
            .or_else(|| {
                self.notification
                    .meeting_details
                    .as_ref()
                    .and_then(|d| d.get("threadId"))
                    .and_then(|t| t.as_str())
                    .map(str::to_string)
            })
    }

    /// The meeting's title and calendar id for a recorder command.
    pub fn recorder_meeting(&self) -> super::recorder::Meeting {
        let d = self.notification.meeting_details.as_ref();
        let s = |k: &str| {
            d.and_then(|d| d.get(k))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        super::recorder::Meeting {
            title: s("title"),
            ical_uid: s("iCalUid"),
            ..Default::default()
        }
    }

    /// Ask the meeting's call recorder for something (live captions), as
    /// a joined meeting does.
    pub fn recorder_command_request(
        &self,
        auth: &CallAuth,
        command: super::recorder::Command,
        meeting: &super::recorder::Meeting,
    ) -> Request<()> {
        let me = match self.me_json() {
            Ok(me) => me,
            Err(e) => return super::call_request::failed(e),
        };
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        let (recorder, call_id, meeting) = (
            self.recorder.clone(),
            self.call_id().unwrap_or_default(),
            meeting.clone(),
        );
        Box::pin(async move {
            recorder
                .command(&http, &token, &me, &call_id, command, &meeting)
                .await
        })
    }

    /// Merge a held call's person into this answered call (Teams' Merge
    /// Calls, its P2P-into-P2P merge): this call becomes a group call on
    /// `thread_id` (the chat of everyone in both calls) and each person is
    /// added with the leg they replace in the held call
    /// ([`super::outgoing::merge_body`]), as an outgoing call does
    /// ([`super::outgoing::OutgoingCall::merge_in_request`]). The held call
    /// is left afterwards.
    pub fn merge_in_request(
        &self,
        auth: &CallAuth,
        thread_id: &str,
        people: &[super::outgoing::MergePerson],
    ) -> Request<()> {
        let Some(link) = self.conversation_link("addParticipant") else {
            return super::call_request::failed(anyhow::anyhow!("No addParticipant link"));
        };
        let Some(me) = self.me.as_ref() else {
            return super::call_request::failed(anyhow::anyhow!("Not in the call's conversation"));
        };
        let mut from = me.json();
        from["languageId"] = "en-US".into();
        let body = super::outgoing::merge_body(&from, thread_id, people, |p| me.callback(p));
        tracing::info!(people = people.len(), "merging calls");
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Box::pin(async move {
            cc_request(
                &http,
                &token,
                reqwest::Method::POST,
                &link,
                &body,
                "Merging calls",
            )
            .await?;
            tracing::info!("merge requested");
            Ok(())
        })
    }

    /// Bring the meeting's recorder into the call (Teams does when it
    /// starts captions and the recorder isn't there yet).
    pub fn add_recorder_request(
        &self,
        auth: &CallAuth,
        meeting: &super::recorder::Meeting,
    ) -> Request<()> {
        let Some(link) = self.conversation_link("addParticipant") else {
            return super::call_request::failed(anyhow::anyhow!("No addParticipant link"));
        };
        let Some(me) = self.me.as_ref() else {
            return super::call_request::failed(anyhow::anyhow!("Not in a meeting's conversation"));
        };
        let links = serde_json::json!({
            "addParticipantSuccess": me.callback("conversation/addParticipantSuccess/"),
            "addParticipantFailure": me.callback("conversation/addParticipantFailure/"),
        });
        let (http, me, meeting) = (auth.http.clone(), me.json(), meeting.clone());
        let call_id = self.call_id().unwrap_or_default();
        let thread = self.meeting_thread().unwrap_or_default();
        Box::pin(async move {
            super::recorder::invite(&http, &link, &me, &meeting, &call_id, &thread, links).await
        })
    }

    /// Invite people into an answered call from the People pane, as Teams'
    /// roster people picker does: the conversation's
    /// addParticipantAndModality link (from the attach's join answer) with
    /// [`super::outgoing::invite_body`] naming the call's group chat
    /// `thread_id`.
    pub async fn invite_people(
        &mut self,
        auth: &CallAuth,
        thread_id: &str,
        people: &[String],
    ) -> Result<()> {
        self.invite_people_op(auth, thread_id, people)
            .run(self)
            .await
    }

    /// [`Self::invite_people`] as an operation: the people are pending from
    /// the start (their outcomes may come before the reply), and no longer
    /// if the request fails.
    pub fn invite_people_op(
        &mut self,
        auth: &CallAuth,
        thread_id: &str,
        people: &[String],
    ) -> Op<Self, ()> {
        let Some(link) = self.conversation_link("addParticipantAndModality") else {
            return Op::fail(anyhow::anyhow!("No addParticipantAndModality link"));
        };
        let Some(me) = self.me.as_ref() else {
            return Op::fail(anyhow::anyhow!("Not in the call's conversation"));
        };
        let mut from = me.json();
        from["languageId"] = "en-us".into();
        let to: Vec<(String, String)> = people
            .iter()
            .map(|m| (m.clone(), uuid::Uuid::new_v4().to_string()))
            .collect();
        // The call's meetingInfo: the attach's join answer's, else the
        // invitation's (a group call's inviter names it).
        let organizer = self
            .notification
            .conversation
            .as_ref()
            .and_then(super::outgoing::meeting_organizer)
            .or_else(|| {
                let data = self
                    .notification
                    .call_invitation
                    .as_ref()?
                    .invitation_data
                    .as_ref()?;
                super::outgoing::meeting_organizer(&serde_json::json!({
                    "meetingInfo": data.get("meetingInfo")?
                }))
            });
        let meeting = organizer.as_deref().and_then(|o| o.split_once('@'));
        let body = super::outgoing::invite_body(&from, thread_id, &to, meeting, |p| me.callback(p));
        tracing::info!(
            people = people.len(),
            meeting_info = meeting.is_some(),
            "inviting people into the call"
        );
        let added = super::outgoing::note_invited(&mut self.invited, people);
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Op::new(
            async move {
                cc_request(
                    &http,
                    &token,
                    reqwest::Method::POST,
                    &link,
                    &body,
                    "Invite into the call",
                )
                .await
            },
            move |call: &mut Self, sent| {
                if let Err(e) = sent {
                    call.invited.retain(|m| !added.contains(m));
                    return Err(e);
                }
                Ok(())
            },
        )
    }

    /// The call's answer to someone we invited, if `event` is one (as
    /// [`super::outgoing::OutgoingCall::invite_outcome`]).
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

    /// Remove someone from the call, or stop ringing someone we invited
    /// (Teams' removeParticipant with `to`, as
    /// [`super::outgoing::OutgoingCall::remove_request`]).
    pub fn remove_request(&self, auth: &CallAuth, id: &str, name: &str) -> Request<()> {
        let prepared = (|| {
            let link = self
                .conversation_link("removeParticipant")
                .context("This call can't remove people")?;
            let me = self.me.as_ref().context("Not in the call's conversation")?;
            let body = serde_json::json!({
                "participants": { "from": me.json(), "to": [{ "id": id, "displayName": name }] },
                "links": {
                    "removeParticipantSuccess": me.callback("conversation/removeParticipantSuccess/"),
                    "removeParticipantFailure": me.callback("conversation/removeParticipantFailure/"),
                },
            });
            anyhow::Ok((link, body))
        })();
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Box::pin(async move {
            let (link, body) = prepared?;
            cc_request(&http, &token, reqwest::Method::POST, &link, &body, "Remove").await?;
            Ok(())
        })
    }

    /// Tell the meeting whether we want live captions (`PUT
    /// updateEndpointMetadata` with our `transcriptionPrefs`), as a joined
    /// meeting does.
    pub fn publish_captions_pref_request(&self, auth: &CallAuth, on: bool) -> Request<()> {
        let prepared = (|| {
            let link = self
                .conversation_link("updateEndpointMetadata")
                .context("No endpoint metadata link")?;
            let body = serde_json::json!({
                "participants": { "from": self.me_json()? },
                "endpointMetadata": { "transcriptionPrefs": { "closedCaptions": on } },
            });
            anyhow::Ok((link, body))
        })();
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Box::pin(async move {
            let (link, body) = prepared?;
            cc_request(
                &http,
                &token,
                reqwest::Method::PUT,
                &link,
                &body,
                "Endpoint metadata",
            )
            .await?;
            Ok(())
        })
    }
    /// Invited into a meeting: show these cameras (roster `main-video`
    /// sourceIds, most wanted first); sourceId -> frame key for each that
    /// got a receive slot. Empty for a 1:1 call.
    pub fn show_videos(&self, sources: &[(i64, u32)]) -> std::collections::HashMap<i64, String> {
        self.webrtc
            .as_ref()
            .map(|w| w.show_videos(sources))
            .unwrap_or_default()
    }

    /// Invited into a meeting: receive this presenter's screen, or stop.
    pub fn show_share(&self, source: Option<i64>) {
        if let Some(w) = &self.webrtc {
            w.show_share(source);
        }
    }

    /// The processor asks for one of our streams (controlVideoStreaming).
    pub fn control_video(&self, source_id: i64, fmt_params: &str) {
        if let Some(w) = &self.webrtc {
            w.control_video(source_id, fmt_params);
        }
    }

    /// Our data source id in a meeting we were invited into, or in a 1:1
    /// call once its data channel runs.
    pub fn data_source_id(&self) -> Option<u32> {
        self.webrtc.as_ref().and_then(|w| w.data_source_id())
    }

    /// Give / take control of a shared screen, on the call's data channel
    /// (a 1:1 call's since TASK-0503); false when there is none.
    pub fn screen_control(&self, c: super::meeting_media::ControlCommand) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.screen_control(c))
    }

    /// Join a content-sharing session someone in the call presents (from
    /// the roster), to get its state updates, as a meeting join does:
    /// `POST sessionInformation.contentSharingController`. A Teams Rooms
    /// device invited into a meeting shows a cast PowerPoint this way.
    pub async fn join_content(
        &mut self,
        session: super::content_sharing::Session,
    ) -> Result<super::content_sharing::Session> {
        self.join_content_op(session).run(self).await
    }

    /// [`Self::join_content`] as an operation: the session is followed from
    /// the start (its updates may come before the join's reply), and
    /// forgotten again if the join fails.
    pub fn join_content_op(
        &mut self,
        session: super::content_sharing::Session,
    ) -> Op<Self, super::content_sharing::Session> {
        use super::content_sharing as cs;
        if let Some(s) = self.joined_content.get(&session.correlation_id) {
            let s = s.clone();
            return Op::local(move |_| Ok(s));
        }
        let Some(me) = self.me.clone() else {
            return Op::fail(anyhow::anyhow!("Not in a conversation"));
        };
        let Some(link) = session.join_link.clone() else {
            return Op::fail(anyhow::anyhow!("The session has no join link"));
        };
        if !is_service_link(&link) {
            return Op::fail(anyhow::anyhow!("content sharing: not a Teams service link"));
        }
        let body = cs::join_body(&me.json(), &|p| me.callback(p));
        let request = Self::join_content_post(
            link,
            body,
            session.correlation_id.clone(),
            self.call_id().unwrap_or_default(),
        );
        self.joined_content
            .insert(session.correlation_id.clone(), session.clone());
        Op::new(request, move |call: &mut Self, reply| {
            super::outgoing::settle_join(&mut call.joined_content, session, reply)
        })
    }

    /// The content session join's request (sent without the call).
    async fn join_content_post(
        link: String,
        body: serde_json::Value,
        correlation: String,
        call_id: String,
    ) -> Result<String> {
        use super::content_sharing as cs;
        let config = crate::config::Config::load()?;
        let ic3 = super::consumer::calling_token(&config).context("No calling (IC3) token")?;
        super::call_request::dev_delay("content sharing").await;
        let resp = crate::auth::token_hosts::http_client()
            .post(&link)
            .headers(super::consumer::auth_headers(&ic3))
            .header(cs::CHAIN_ID_HEADER, &correlation)
            .header("x-microsoft-skype-chain-id", call_id)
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
        tracing::info!(method = "POST", %status, "content sharing request");
        if !status.is_success() {
            anyhow::bail!("content sharing: {status}");
        }
        Ok(text)
    }

    /// Forget a session that ended.
    pub fn forget_content(&mut self, correlation: &str) {
        self.joined_content.remove(correlation);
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
            return Some((corr, None));
        }
        None
    }

    /// Record each remote person's merge leg from a roster event, for a
    /// later silent merge (Teams' `setParticipantCallLinks`).
    pub fn note_roster_legs(&mut self, json: &str) {
        for (mri, leg) in super::outgoing::roster_legs(json) {
            self.remote_legs.insert(mri, leg);
        }
    }

    /// This call's callback tag (its events carry it as `callTag`), when
    /// it was answered with one (TASK-0661).
    pub fn call_tag(&self) -> Option<&str> {
        self.me.as_ref()?.call_tag.as_deref()
    }

    /// The merge leg last seen for `mri`.
    pub fn remote_leg(&self, mri: &str) -> Option<serde_json::Value> {
        self.remote_legs.get(&mri.to_ascii_lowercase()).cloned()
    }

    /// The other party's MRI (who called us).
    pub fn peer_id(&self) -> Option<String> {
        self.notification
            .participants
            .as_ref()?
            .from
            .as_ref()?
            .id
            .clone()
    }

    /// The service's call id.
    pub fn call_id(&self) -> Option<String> {
        self.notification
            .debug_content
            .as_ref()
            .and_then(|d| d.call_id.clone())
    }

    /// When the call was answered.
    pub fn started(&self) -> Instant {
        self.started
    }

    /// Whether audio media is flowing (ICE and SRTP were set up).
    pub fn has_audio(&self) -> bool {
        self.audio.is_some() || self.webrtc.is_some()
    }

    pub fn set_muted(&self, muted: bool) {
        if let Some(a) = &self.audio {
            a.set_muted(muted);
        }
        if let Some(w) = &self.webrtc {
            w.set_muted(muted);
        }
    }

    pub fn is_muted(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| a.is_muted())
            || self.webrtc.as_ref().is_some_and(|w| w.is_muted())
    }

    /// The call's own mute flag (its WebRTC media's; none for the SDES
    /// media, whose mute is apart).
    pub fn mute_flag(&self) -> Option<std::sync::Arc<std::sync::atomic::AtomicBool>> {
        self.webrtc.as_ref().map(|w| w.mute_flag())
    }

    /// Hold or resume the call with the call controller (the other person
    /// hears Teams' hold music), then stop or restart our own audio.
    pub async fn hold(&mut self, auth: &CallAuth, held: bool) -> Result<()> {
        self.hold_op(auth, held).run(self).await
    }

    /// [`Self::hold`] as an operation (TASK-0490): the request is sent
    /// without the call; the resume link and our media's hold are applied
    /// once it answers.
    pub fn hold_op(&mut self, auth: &CallAuth, held: bool) -> Op<Self, ()> {
        let Some(me) = self.me.clone() else {
            return Op::fail(anyhow::anyhow!("Hold needs a Teams call"));
        };
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        if held {
            let Some(link) = self.hold_link.clone() else {
                return Op::fail(anyhow::anyhow!("This call can't be put on hold"));
            };
            let completion = me.callback("call/holdCompletion/");
            return Op::new(
                async move { request_hold(&http, &token, &link, &completion).await },
                |call: &mut Self, resume| {
                    call.resume_link = Some(resume?);
                    call.set_held(true);
                    Ok(())
                },
            );
        }
        if self.resume_link.is_none() && self.is_held() {
            // Held only here (a call waiting's hold the service refused):
            // resuming is ours alone.
            tracing::info!("resuming a call held locally");
            return Op::local(|call: &mut Self| {
                call.set_held(false);
                Ok(())
            });
        }
        let Some(link) = self.resume_link.clone() else {
            return Op::fail(anyhow::anyhow!("The call isn't on hold"));
        };
        let completion = me.callback("call/resumeCompletion/");
        // Held from outside meanwhile (a waiting call taken): the service
        // resumed, but our media stays held until the call is resumed again.
        let epoch = self.ops.hold_epoch();
        Op::new(
            async move { request_resume(&http, &token, &link, &completion).await },
            move |call: &mut Self, resumed| {
                settle_resume(&mut call.resume_link, resumed)?;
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

    /// Park the call (Teams' Park Call); the pickup code comes on
    /// `call/transferCompletion` ([`park_pickup_code`]).
    pub fn park_request(&self, auth: &CallAuth) -> Request<()> {
        let Some(me) = self.me.clone() else {
            return super::call_request::failed(anyhow::anyhow!("Park needs a Teams call"));
        };
        let Some(link) = self.transfer_link.clone() else {
            return super::call_request::failed(anyhow::anyhow!("This call can't be parked"));
        };
        let details = serde_json::json!({
            "id": me.id, "endpointId": me.endpoint_id,
            "participantId": me.participant_id, "languageId": "en-US",
        });
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Box::pin(async move {
            request_park(&http, &token, &link, &me.id, details, |p| me.callback(p)).await
        })
    }

    /// Transfer the call to `target` (an `8:orgid:` MRI), as `how` says.
    pub fn transfer_request(
        &self,
        auth: &CallAuth,
        target: &str,
        how: &TransferHow,
    ) -> Request<()> {
        let Some(me) = self.me.clone() else {
            return super::call_request::failed(anyhow::anyhow!("Transfer needs a Teams call"));
        };
        let Some(link) = self.transfer_link.clone() else {
            return super::call_request::failed(anyhow::anyhow!("This call can't be transferred"));
        };
        let details = serde_json::json!({
            "id": me.id, "endpointId": me.endpoint_id,
            "participantId": me.participant_id, "languageId": "en-US",
        });
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        let (target, how) = (target.to_string(), how.clone());
        Box::pin(async move {
            request_transfer(
                &http,
                &token,
                &link,
                &target,
                details,
                |p| me.callback(p),
                &how,
            )
            .await
        })
    }

    /// Put the call on hold, or resume it (our media only).
    pub fn set_held(&self, held: bool) {
        if let Some(w) = &self.webrtc {
            w.set_held(held);
        }
        if let Some(a) = &self.audio {
            a.set_muted(held || self.is_muted());
        }
    }

    /// Take the call's audio away, or bring it back (our media only): see
    /// [`webrtc_audio::WebRtcAudioSession::set_no_audio`]. Holds and
    /// resumes leave it as it is.
    pub fn set_no_audio(&self, no_audio: bool) {
        if let Some(w) = &self.webrtc {
            w.set_no_audio(no_audio);
        }
        if let Some(a) = &self.audio {
            a.set_muted(no_audio || self.is_held() || self.is_muted());
        }
    }

    /// Whether the call is without audio (nothing of the mic sent, nothing
    /// played, held or not).
    pub fn is_no_audio(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.is_no_audio())
    }

    /// Whether the call's audio is on, as the call window shows it: it
    /// has audio media and isn't without audio.
    pub fn audio_on(&self) -> bool {
        self.has_audio() && !self.is_no_audio()
    }

    /// The call is the one shown again (a held call's place): its audio as
    /// the window shows it, see [`OutgoingCall::shown_again`] (a 1:1
    /// call's resume is the service's, apart).
    ///
    /// [`OutgoingCall::shown_again`]: super::outgoing::OutgoingCall::shown_again
    pub fn shown_again(&self, muted: Option<bool>, audio_on: Option<bool>) {
        if let Some(m) = muted {
            self.set_muted(m);
        }
        if let Some(on) = audio_on {
            self.set_no_audio(!on);
        }
    }

    /// The call is end-to-end encrypted (both sides asked for it).
    pub fn is_e2ee(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.is_e2ee())
    }

    /// Teams' verification numbers when the call is end-to-end encrypted.
    pub fn e2ee_numbers(&self) -> Vec<String> {
        self.webrtc
            .as_ref()
            .map(|w| w.e2ee_numbers())
            .unwrap_or_default()
    }

    /// The other side has the call on hold.
    pub fn is_held_by_peer(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.is_held_by_peer())
    }

    /// Whether our media is held (nothing sent or played).
    pub fn is_held(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.is_held())
    }

    /// Another session takes over the call's echo canceller (this call is
    /// dropped while another one runs): ending this one leaves it alone.
    pub fn supersede_media(&self) {
        if let Some(w) = &self.webrtc {
            w.supersede();
        }
    }

    /// Answer the other side's re-offer (`call/mediaRenegotiation`: hold,
    /// resume, a camera turned on) so the call carries on. Returns whether
    /// it now has us on hold.
    pub async fn answer_renegotiation(
        &mut self,
        auth: &CallAuth,
        event: &serde_json::Value,
    ) -> Result<bool> {
        self.answer_renegotiation_op(auth, event).run(self).await
    }

    /// How long the answer to this re-offer waits ([`reoffer_hold`]).
    pub fn reoffer_hold(&self, event: &serde_json::Value) -> std::time::Duration {
        reoffer_hold(&self.webrtc, event)
    }

    /// The net, when the camera should go off now ([`webrtc_audio::WebRtcAudioSession::reoffer_net_due`]).
    pub fn reoffer_net_due(&self) -> Option<super::reoffer_pace::NetDue> {
        self.webrtc.as_ref().and_then(|s| s.reoffer_net_due())
    }

    /// [`Self::answer_renegotiation`] as an operation: the answer is sent,
    /// and a new offer's media session connects, without the call.
    pub fn answer_renegotiation_op(
        &mut self,
        auth: &CallAuth,
        event: &serde_json::Value,
    ) -> Op<Self, bool> {
        let me = self
            .me
            .as_ref()
            .map(|m| (m.json(), m.callback("call/mediaAcknowledgement/")));
        answer_renegotiation_op(&auth.http, &auth.skype_token, &self.webrtc, me, None, event)
            .map_call(Self::media_mut)
    }

    /// The call takes dial-pad tones.
    pub fn can_dtmf(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.can_dtmf())
    }

    /// We can share our screen in this call (Share usable).
    pub fn can_share(&self) -> bool {
        self.share_blocker().is_none()
    }

    /// Why we can't share our screen in this call (`None`: we can).
    pub fn share_blocker(&self) -> Option<&'static str> {
        if self.me.is_none() {
            return Some("answered without our participant (not a forked call)");
        }
        if self.renegotiation_link.is_none() {
            return Some("no mediaRenegotiation link");
        }
        match &self.webrtc {
            None => Some("no WebRTC media"),
            Some(w) => w.share_blocker(),
        }
    }

    /// Whether we can change our media with re-offers (camera, screen).
    pub fn can_reoffer(&self) -> bool {
        self.me.is_some() && self.renegotiation_link.is_some() && self.webrtc.is_some()
    }

    /// A 1:1 call moved to Teams' mixer by a hold: the mixer's
    /// updateMediaDescriptions link
    /// ([`super::outgoing::processor_media_descriptions`]); from then on
    /// our camera and screen are described to it, as in a meeting
    /// (TASK-0504). Whether that just began (a meeting's own link stays).
    pub fn adopt_media_descriptions(&mut self, link: String) -> bool {
        if self.media_descriptions.is_some() {
            return false;
        }
        tracing::info!("call moved to a media processor: our media is described from now on");
        self.media_descriptions = Some((link, std::sync::atomic::AtomicU64::new(0)));
        true
    }

    /// Whether this call's camera and screen go on and off by media
    /// descriptions (a meeting we were invited into), not re-offers.
    pub fn describes_media(&self) -> bool {
        self.media_descriptions.is_some() && self.webrtc.is_some()
    }

    /// In a meeting we were invited into: what to tell it about our
    /// camera and sharing lines (where, and Teams' UpdateMediaDescriptions
    /// body), as Teams' answer to the meeting's offer describes them and
    /// its later changes do (the roster then shows our camera sending, so
    /// the others' clients ask the processor for it). Post it with
    /// [`post_media_descriptions`].
    pub fn media_descriptions_request(&self) -> Option<(String, serde_json::Value)> {
        use std::sync::atomic::Ordering::Relaxed;
        let (Some((link, seq)), Some(w)) = (&self.media_descriptions, &self.webrtc) else {
            return None;
        };
        let (camera, sharing) = (w.camera_on(), w.is_sharing());
        let request_id = seq.fetch_add(1, Relaxed) + 1;
        let tag = self
            .tags
            .tag(&self.call_id().unwrap_or_default(), camera, sharing);
        use super::meeting_media::{CAMERA_MID, SHARE_MID};
        let mids = (w.wire_mid(CAMERA_MID), w.wire_mid(SHARE_MID));
        tracing::info!(
            camera,
            sharing,
            request_id,
            "describing our media to the meeting"
        );
        let body = super::outgoing::media_descriptions_body(
            camera,
            sharing,
            tag.as_deref(),
            request_id,
            (&mids.0, &mids.1),
        );
        Some((link.clone(), body))
    }

    /// Offer a change to what we send (camera or screen on or off); the
    /// answer comes back as a `call/mediaAnswer/` event for
    /// [`Self::take_reoffer_answer`].
    pub async fn offer_media(
        &mut self,
        auth: &CallAuth,
        change: webrtc_audio::Reoffer,
    ) -> Result<()> {
        self.offer_media_op(auth, change).run(self).await
    }

    /// [`Self::offer_media`] as an operation: the re-offer is made now and
    /// sent without the call; a failed send takes it back.
    pub fn offer_media_op(
        &mut self,
        auth: &CallAuth,
        change: webrtc_audio::Reoffer,
    ) -> Op<Self, ()> {
        let prepared = (|| {
            let me = self.me.clone().context("This needs a Teams call")?;
            let link = self
                .renegotiation_link
                .clone()
                .context("This call can't renegotiate media")?;
            let w = self.webrtc.as_ref().context("No media to change")?;
            let sdp = w.reoffer(change)?;
            let (camera, share) = w.negotiated_after(change);
            debug_dump("sdp-reoffer-ours", &sdp);
            anyhow::Ok((
                me,
                link,
                sdp,
                share_modalities(share, camera),
                w.offer_content_type(),
            ))
        })();
        let (me, link, sdp, modalities, content_type) = match prepared {
            Ok(p) => p,
            Err(e) => return Op::fail(e),
        };
        let (http, token) = (auth.http.clone(), auth.skype_token.clone());
        Op::new(
            async move {
                request_reoffer(
                    &http,
                    &token,
                    &link,
                    me.json(),
                    |p| me.callback(p),
                    &sdp,
                    modalities,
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
        self.webrtc.as_ref().is_some_and(|w| w.reoffer_pending())
    }

    /// The answer to our re-offer: what it was for, and whether it was
    /// taken.
    pub fn take_reoffer_answer(
        &mut self,
        answer: &str,
    ) -> Result<(super::webrtc_audio::Reoffer, bool)> {
        debug_dump("sdp-reanswer-theirs", answer);
        self.webrtc
            .as_ref()
            .context("No media to change")?
            .take_reoffer_answer(answer)
    }

    /// Acknowledge the other side's answer to our re-offer, as Teams does
    /// (an empty POST to the answer's `mediaAcknowledgement` link).
    pub fn acknowledge_answer_request(&self, auth: &CallAuth, link: &str) -> Request<()> {
        let (http, token, link) = (
            auth.http.clone(),
            auth.skype_token.clone(),
            link.to_string(),
        );
        Box::pin(async move {
            cc_request(
                &http,
                &token,
                reqwest::Method::POST,
                &link,
                &serde_json::Value::Null,
                "Media acknowledgement",
            )
            .await?;
            Ok(())
        })
    }

    /// The other side refused our re-offer (or it wasn't sent): what it
    /// was for.
    pub fn cancel_reoffer(&self) -> Option<super::webrtc_audio::Reoffer> {
        self.webrtc.as_ref().and_then(|w| w.cancel_reoffer())
    }

    /// Our re-offer waiting for its answer: its token and what it changes.
    pub fn pending_reoffer(&self) -> Option<(u64, super::webrtc_audio::Reoffer)> {
        self.webrtc.as_ref().and_then(|w| w.pending_reoffer())
    }

    /// No answer came to our re-offer `token` in time: dropped as
    /// refused (what it was for), unless answered or replaced meanwhile.
    pub fn expire_reoffer(&self, token: u64) -> Option<super::webrtc_audio::Reoffer> {
        self.webrtc.as_ref().and_then(|w| w.expire_reoffer(token))
    }

    /// The other side refused our re-offer for glare: it goes again once
    /// theirs is answered.
    pub fn note_glare(&self, change: super::webrtc_audio::Reoffer) {
        if let Some(w) = self.webrtc.as_ref() {
            w.note_glare(change);
        }
    }

    /// Whether a re-offer of ours dropped by glare waits to go again.
    pub fn glare_waiting(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.glare_waiting())
    }

    /// Our re-offer dropped by glare: `(change, true)` to send it again now,
    /// `(change, false)` once given up.
    pub fn take_glare_resend(&self) -> Option<(super::webrtc_audio::Reoffer, bool)> {
        self.webrtc.as_ref().and_then(|w| w.take_glare_resend())
    }

    /// Start sending a screen capture.
    #[cfg(feature = "screencast")]
    pub fn start_share(
        &mut self,
        capture: super::screencast::ScreenCapture,
        frames: std::sync::mpsc::Receiver<super::camera::YuvFrame>,
    ) -> Result<()> {
        self.webrtc
            .as_mut()
            .context("No media to share on")?
            .start_share(capture, frames)
    }

    /// Stop sending our screen.
    pub fn stop_share(&mut self) {
        if let Some(w) = self.webrtc.as_mut() {
            w.stop_share();
        }
    }

    /// Whether we're sending our screen.
    pub fn is_sharing(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.is_sharing())
    }

    /// Whether our shared screen went away by itself.
    pub fn share_ended(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.share_ended())
    }

    /// Send a dial-pad key as a tone.
    pub fn send_dtmf(&self, key: char) -> Result<()> {
        self.webrtc
            .as_ref()
            .context("This call doesn't take dial-pad tones")?
            .send_dtmf(key)
    }

    /// The call negotiated video we can send (camera button usable).
    pub fn can_send_video(&self) -> bool {
        self.webrtc.as_ref().is_some_and(|w| w.can_send_video())
    }

    /// Teams' network strength for this call (Good while there's no media).
    pub fn network_strength(&self) -> super::network_quality::Strength {
        self.webrtc
            .as_ref()
            .map_or(super::network_quality::Strength::Good, |m| {
                m.network_strength()
            })
    }

    /// Turn the camera on or off.
    pub fn set_camera(&mut self, on: bool, device: Option<String>) -> Result<()> {
        self.webrtc
            .as_mut()
            .context("No video in this call")?
            .set_camera(on, device)
    }

    pub async fn audio_stats(&self) -> Option<MediaStats> {
        if let Some(w) = &self.webrtc {
            let s = w.stats().await;
            return Some(MediaStats {
                packets_sent: s.packets_sent,
                packets_received: s.packets_received,
                bytes_received: s.bytes_received,
                ..Default::default()
            });
        }
        match &self.audio {
            Some(a) => Some(a.stats().await),
            None => None,
        }
    }

    pub async fn video_stats(&self) -> Option<super::media::VideoStats> {
        match &self.video {
            Some(v) => Some(v.stats().await),
            None => None,
        }
    }

    /// Stop media and end the call.
    pub async fn hang_up(mut self, http: &reqwest::Client, skype_token: &str) -> Result<()> {
        if let Some(a) = self.audio.as_mut() {
            a.stop().await;
        }
        if let Some(v) = self.video.as_mut() {
            v.stop().await;
        }
        self.webrtc = None;
        if let Some(k) = self.keep_alive.take() {
            k.abort();
        }
        // On the leg the acceptance gave (every answer is Teams' callAcceptance
        // now, TASK-0661), else on the invitation's end link.
        if let Some(url) = self.call_leg.clone() {
            let body = serde_json::json!({
                "callEnd": { "code": 0, "subCode": 0, "phrase": "CallEndReasonLocalUserInitiated" }
            });
            cc_request(
                http,
                skype_token,
                reqwest::Method::DELETE,
                &url,
                &body,
                "Call end",
            )
            .await?;
            return Ok(());
        }
        signaling::end_call(http, skype_token, &self.notification).await
    }
}

/// Decline a ringing call.
pub async fn decline(http: &reqwest::Client, skype_token: &str, call: &IncomingCall) -> Result<()> {
    match (&call.notification, &call.forked) {
        (Some(n), _) => signaling::end_call(http, skype_token, n).await,
        (None, Some(v)) => {
            let url = str_at(v, "/callNotification/links/reject").context("No reject link")?;
            let body = serde_json::json!({ "callEnd": { "code": 603, "subCode": 0, "phrase": "RejectCall" } });
            cc_request(
                http,
                skype_token,
                reqwest::Method::DELETE,
                &url,
                &body,
                "Call reject",
            )
            .await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Answer a call: send the SDP answer, start audio (and video when asked
/// for and offered), then accept. `microphone_on` is what the caller is told
/// about our microphone; the session itself starts unmuted unless it is false.
pub async fn answer(
    http: &reqwest::Client,
    skype_token: &str,
    call: IncomingCall,
    with_video: bool,
    microphone_on: bool,
) -> Result<ActiveCall> {
    let never = std::future::pending::<()>();
    answer_unless_left(http, skype_token, call, with_video, microphone_on, never).await
}

/// [`answer`], withdrawn when `left` (Leave) resolves while the answer
/// waits for the push channel: it then fails with "Call cancelled" and
/// nothing is sent (TASK-0803).
pub async fn answer_unless_left(
    http: &reqwest::Client,
    skype_token: &str,
    call: IncomingCall,
    with_video: bool,
    microphone_on: bool,
    left: impl std::future::Future,
) -> Result<ActiveCall> {
    // Teams answers every call with its own callbacks (calling-pluginless
    // `qV`: the callAcceptance's links, each `lt(session, path)` =
    // `${baseMessagingChannelUrl}/callAgent/${sessionId}/${uuid}${path}`),
    // a non-forked invitation too: its media answer and acceptance carry
    // our callbacks with the call's tag (TASK-0661).
    anyhow::ensure!(
        call.notification.is_some() || call.attached.is_some() || call.forked.is_some(),
        "Not a call invitation"
    );
    // Answered while the push channel is (re)connecting: the answer waits
    // for it, as a placed call does (TASK-0803); Leave stops the wait.
    let endpoint = tokio::select! {
        // (One already there goes first.)
        biased;
        endpoint = crate::trouter::endpoint_for_call() => endpoint?,
        _ = left => anyhow::bail!("Call cancelled"),
    };
    let me = Some(match call.forked.as_ref() {
        Some(v) => local_participant(Some(v), endpoint)?,
        None => local_participant_for(None, call.call_id().as_deref(), endpoint)?,
    });
    let notification = match (call.notification, call.attached, &call.forked, &me) {
        (Some(n), _, _, _) => n,
        (None, Some(n), _, _) => n,
        (None, None, Some(v), Some(me)) => attach(http, skype_token, v, me).await?,
        _ => anyhow::bail!("Not a call invitation"),
    };
    let blob = notification
        .call_invitation
        .as_ref()
        .and_then(|inv| inv.media_content.as_ref())
        .and_then(|mc| mc.blob.clone());

    // WebRTC callers (Teams web) secure media with DTLS-SRTP. (Research
    // builds: OST_SDES_ANSWER answers with SDES keys instead, the path an
    // offer without DTLS takes.)
    let sdes = crate::dev_env("OST_SDES_ANSWER").is_some();
    if let Some(offer) = blob
        .as_deref()
        .filter(|_| !sdes)
        .and_then(webrtc_audio::WebRtcOffer::parse)
    {
        let raw = blob.as_deref().unwrap_or_default();
        debug_dump("sdp-offer", raw);
        // Invited into a meeting (a Teams Rooms device a cast adds, someone
        // added to a meeting): the meeting's media processor offers its
        // meeting lines, which are answered as a meeting join's are.
        if let Some(map) = webrtc_audio::MidMap::for_meeting_offer(raw) {
            return answer_meeting_offer(
                http,
                skype_token,
                notification,
                me,
                raw,
                map,
                with_video,
                microphone_on,
            )
            .await;
        }
        return answer_webrtc(
            http,
            skype_token,
            notification,
            me,
            offer,
            with_video,
            microphone_on,
        )
        .await;
    }

    // An offer without DTLS-SRTP (SDES keys): answered on sockets bound
    // first, so the answer names their ports and a host candidate on them
    // (port 0 would refuse the stream, RFC 3264 section 6). No relay
    // candidate: this media goes straight from these sockets, never
    // through a TURN allocation.
    let mut audio_task = None;
    let mut video = None;
    let mut audio_failed = None;

    if let Some(blob) = blob {
        debug_dump("sdp-offer", &blob);
        match sdp::parse_sdp_offer(&blob) {
            Ok(offer) => {
                let local_ip = sdp::get_local_ip();
                let audio_socket = tokio::net::UdpSocket::bind("0.0.0.0:0")
                    .await
                    .context("Failed to bind the call's audio socket")?;
                let video_socket = if with_video && offer.video.is_some() {
                    Some(
                        tokio::net::UdpSocket::bind("0.0.0.0:0")
                            .await
                            .context("Failed to bind the call's video socket")?,
                    )
                } else {
                    None
                };
                let answer = sdes_answer(&local_ip, &audio_socket, video_socket.as_ref(), &offer)?;
                let remote_audio_crypto =
                    srtp::sdes_remote_keys(&offer.crypto_lines, &answer.audio_crypto_line);
                let remote_video_crypto = offer.video.as_ref().and_then(|v| {
                    answer
                        .video_crypto_line
                        .as_ref()
                        .and_then(|ours| srtp::sdes_remote_keys(&v.crypto_lines, ours))
                });
                let local_audio_crypto = srtp::parse_sdes_line(&answer.audio_crypto_line).ok();
                let local_video_crypto = answer
                    .video_crypto_line
                    .as_ref()
                    .and_then(|l| srtp::parse_sdes_line(l).ok());
                tracing::info!(
                    aes256gcm = matches!(local_audio_crypto, Some(srtp::SdesKeys::Aead(_))),
                    "SDES answer: SRTP suite"
                );

                // Protocol order: media answer before acceptance. A call
                // whose answer didn't go isn't accepted (it would connect
                // with no media).
                match &me {
                    Some(me) => {
                        send_media_answer_v2(
                            http,
                            skype_token,
                            &notification,
                            me,
                            &answer.sdp,
                            with_video,
                        )
                        .await
                    }
                    None => {
                        signaling::send_media_answer(http, skype_token, &notification, &answer.sdp)
                            .await
                    }
                }
                .context("Media answer failed")?;

                match (local_audio_crypto, remote_audio_crypto) {
                    (Some(local), Some(remote)) => {
                        let candidates = ice::parse_candidates_from_sdp(&blob);
                        if candidates
                            .iter()
                            .any(|c| c.transport == ice::Transport::Udp && c.component == 1)
                        {
                            let local_creds = ice::IceCredentials {
                                ufrag: answer.audio_ice_ufrag.clone(),
                                pwd: answer.audio_ice_pwd.clone(),
                            };
                            let remote_creds = ice::IceCredentials {
                                ufrag: offer.ice_ufrag.clone(),
                                pwd: offer.ice_pwd.clone(),
                            };
                            // ICE runs while we accept, as the peer only
                            // starts its checks once the call is accepted.
                            // Aborted if the accept below fails first.
                            audio_task = Some(AbortOnDrop::spawn(async move {
                                MediaSession::start_with_ice_on(
                                    audio_socket,
                                    &candidates,
                                    &local_creds,
                                    &remote_creds,
                                    &local,
                                    &remote,
                                )
                                .await
                            }));
                        } else {
                            tracing::warn!("No suitable audio ICE candidate found");
                        }
                    }
                    _ => tracing::warn!("Missing audio SRTP keying material; no audio"),
                }

                if let (Some(socket), Some(local), Some(remote)) =
                    (video_socket, local_video_crypto, remote_video_crypto)
                {
                    let cands = ice::parse_candidates_from_sdp_section(&blob, "video");
                    if let Some(addr) = ice::select_remote_candidate(&cands) {
                        match VideoMediaSession::start_on(socket, addr, &local, &remote).await {
                            Ok(v) => video = Some(v),
                            Err(e) => tracing::warn!("Video session failed: {:#}", e),
                        }
                    }
                }
            }
            Err(e) => tracing::warn!("Could not parse SDP offer: {:#}", e),
        }
    }

    let (leg, keep_alive) = accept_with_keep_alive(
        http,
        skype_token,
        &notification,
        me.as_ref(),
        with_video,
        microphone_on,
    )
    .await?;

    let audio = match audio_task {
        Some(task) => match task.await {
            Ok(Ok(session)) => {
                session.set_muted(!microphone_on);
                Some(session)
            }
            Ok(Err(e)) => {
                audio_failed = Some(e);
                None
            }
            Err(e) => {
                audio_failed = Some(anyhow::anyhow!("Audio session task failed: {e}"));
                None
            }
        },
        None => None,
    };

    let call = ActiveCall {
        notification,
        call_leg: leg.url,
        keep_alive,
        audio,
        webrtc: None,
        video,
        started: Instant::now(),
        me,
        hold_link: leg.hold,
        resume_link: None,
        transfer_link: leg.transfer,
        renegotiation_link: leg.renegotiation,
        remote_legs: std::collections::HashMap::new(),
        joined_content: std::collections::HashMap::new(),
        media_descriptions: None,
        tags: Default::default(),
        recorder: Default::default(),
        invited: Vec::new(),
        ops: OpQueue::default(),
    }
    .with_conversation();
    end_if_media_failed(call, audio_failed, http, skype_token).await
}

/// The SDES answer to `offer`, naming the ports of the sockets bound for
/// it (and a host candidate on the audio one). It takes the strongest SRTP
/// suite offered (AES-256-GCM when Teams offers it); their keys are the
/// offer's line of that suite.
fn sdes_answer(
    local_ip: &str,
    audio: &tokio::net::UdpSocket,
    video: Option<&tokio::net::UdpSocket>,
    offer: &sdp::SdpOfferInfo,
) -> Result<sdp::SdpAnswerResult> {
    let audio_port = audio.local_addr()?.port();
    let video_port = match video {
        Some(v) => v.local_addr()?.port(),
        None => 0,
    };
    Ok(sdp::generate_sdp_answer_full(
        local_ip,
        audio_port,
        video_port,
        offer,
        &[],
        &[],
    ))
}

/// Answer a DTLS-SRTP (WebRTC) offer: bundled audio (PCMU), plus the
/// caller's video when `with_video`.
async fn answer_webrtc(
    http: &reqwest::Client,
    skype_token: &str,
    notification: CallNotification,
    me: Option<LocalParticipant>,
    offer: webrtc_audio::WebRtcOffer,
    with_video: bool,
    microphone_on: bool,
) -> Result<ActiveCall> {
    let mut local = webrtc_audio::LocalAudio::prepare().await?;
    // Accept the caller's video whenever it's offered (Teams shows it even
    // to someone who answers with audio, and lets them turn their camera
    // on later); `with_video` only decides whether our camera starts on.
    let video = cfg!(feature = "video") && offer.video.is_some();
    local.receive_video = video;
    // Our video line sends from the start only when the camera starts on.
    local.camera_on = video && with_video;
    local.take_offered_twcc(&offer);
    let sdp = local.answer_sdp_with(&offer, video);
    debug_dump("sdp-answer", &sdp);
    match &me {
        Some(me) => send_media_answer_v2(http, skype_token, &notification, me, &sdp, false).await,
        None => signaling::send_media_answer(http, skype_token, &notification, &sdp).await,
    }
    .context("Media answer failed")?;
    // ICE and DTLS run while we accept: the caller starts its checks once
    // the call is accepted.
    // Aborted (its ICE and DTLS with it) if the accept below fails.
    // Answered muted: muted from the first frame.
    local.start_muted = !microphone_on;
    let media = AbortOnDrop::spawn(webrtc_audio::WebRtcAudioSession::start(local, offer));
    let (leg, keep_alive) = accept_with_keep_alive(
        http,
        skype_token,
        &notification,
        me.as_ref(),
        video,
        microphone_on,
    )
    .await?;
    let (webrtc, failed) = match media.await {
        Ok(Ok(session)) => {
            session.set_muted(!microphone_on);
            session.set_local_sdp(&sdp);
            // Teams asked for E2EE and our answer said yes (Teams then shows
            // the call end-to-end encrypted).
            session.set_e2ee(
                sdp.lines()
                    .any(|l| l.trim_end() == webrtc_audio::E2EE_ATTRIBUTE),
            );
            (Some(session), None)
        }
        Ok(Err(e)) => (None, Some(e)),
        Err(e) => (None, Some(anyhow::anyhow!("WebRTC audio task failed: {e}"))),
    };
    let call = ActiveCall {
        notification,
        call_leg: leg.url,
        keep_alive,
        audio: None,
        webrtc,
        video: None,
        started: Instant::now(),
        me,
        hold_link: leg.hold,
        resume_link: None,
        transfer_link: leg.transfer,
        renegotiation_link: leg.renegotiation,
        remote_legs: std::collections::HashMap::new(),
        joined_content: std::collections::HashMap::new(),
        media_descriptions: None,
        tags: Default::default(),
        recorder: Default::default(),
        invited: Vec::new(),
        ops: OpQueue::default(),
    }
    .with_conversation();
    end_if_media_failed(call, failed, http, skype_token).await
}

/// An answered call whose media didn't connect (ICE, DTLS, a certificate
/// that doesn't match the offer's fingerprint, or SRTP setup) is hung up
/// and the answer fails with why, as a call that can't connect ends:
/// it isn't left connected with no sound either way.
async fn end_if_media_failed(
    call: ActiveCall,
    failed: Option<anyhow::Error>,
    http: &reqwest::Client,
    skype_token: &str,
) -> Result<ActiveCall> {
    let Some(e) = failed else {
        return Ok(call);
    };
    tracing::warn!("call media failed, hanging up: {e:#}");
    if let Err(h) = call.hang_up(http, skype_token).await {
        tracing::info!("hanging up after the media failed: {h:#}");
    }
    Err(e.context("The call's media couldn't connect"))
}

/// Answer a meeting's media processor inviting us into the meeting (its
/// offer has the camera line, the receive slots, screen sharing and the
/// data line, as it offers a meeting join on the processor's move): the
/// same meeting answer a join makes, with the processor's mids, so the
/// meeting's cameras and a presenter's screen reach us over the receive
/// slots and the media control plane, as Teams answers such an invite.
#[allow(clippy::too_many_arguments)]
async fn answer_meeting_offer(
    http: &reqwest::Client,
    skype_token: &str,
    notification: CallNotification,
    me: Option<LocalParticipant>,
    raw: &str,
    map: webrtc_audio::MidMap,
    with_video: bool,
    microphone_on: bool,
) -> Result<ActiveCall> {
    let canonical = map.to_ours(raw);
    let mut parsed =
        webrtc_audio::WebRtcOffer::parse(&canonical).context("Meeting offer without DTLS-SRTP")?;
    let mut local = webrtc_audio::LocalAudio::prepare().await?;
    local.meeting = true;
    local.receive_video = true;
    local.camera_on = cfg!(feature = "video") && with_video;
    local.twcc_id = super::twcc::offered_extension_id(raw).unwrap_or(super::twcc::EXTENSION_ID);
    let ours = local.answer_sdp_meeting(&canonical, &parsed);
    let slot_pt = parsed
        .slots
        .first()
        .and_then(|s| webrtc_audio::answered_pt(&ours, &s.mid));
    let share_pt = parsed
        .share_slot
        .as_ref()
        .and_then(|s| webrtc_audio::answered_pt(&ours, &s.mid));
    if let (Some(a), Some(b)) = (slot_pt.or(share_pt), share_pt.or(slot_pt)) {
        local.answered_pts = Some((a, b));
    }
    for s in parsed.slots.iter_mut().chain(parsed.share_slot.iter_mut()) {
        if let Some(pt) = webrtc_audio::answered_pt(&ours, &s.mid) {
            s.pt = pt;
        }
    }
    tracing::info!(
        slots = parsed.slots.len(),
        data = ?parsed.data_stream,
        share = parsed.share_slot.is_some(),
        "answering the meeting's invitation as a meeting"
    );
    let sdp = map.to_wire(&ours);
    debug_dump("sdp-answer", &sdp);
    match &me {
        Some(me) => {
            send_meeting_media_answer(http, skype_token, &notification, me, &sdp, local.camera_on)
                .await
        }
        None => signaling::send_media_answer(http, skype_token, &notification, &sdp).await,
    }
    .context("Media answer failed")?;
    let camera_on = local.camera_on;
    // Answered muted: muted from the first frame.
    local.start_muted = !microphone_on;
    let media = AbortOnDrop::spawn(webrtc_audio::WebRtcAudioSession::start(local, parsed));
    let (leg, keep_alive) = accept_with_keep_alive(
        http,
        skype_token,
        &notification,
        me.as_ref(),
        camera_on,
        microphone_on,
    )
    .await?;
    let (webrtc, failed) = match media.await {
        Ok(Ok(session)) => {
            session.set_muted(!microphone_on);
            session.set_local_sdp(&sdp);
            session.set_mid_map(map);
            (Some(session), None)
        }
        Ok(Err(e)) => (None, Some(e)),
        Err(e) => (
            None,
            Some(anyhow::anyhow!("meeting media task failed: {e}")),
        ),
    };
    let call = ActiveCall {
        notification,
        call_leg: leg.url,
        keep_alive,
        audio: None,
        webrtc,
        video: None,
        started: Instant::now(),
        me,
        hold_link: leg.hold,
        resume_link: None,
        transfer_link: leg.transfer,
        renegotiation_link: leg.renegotiation,
        remote_legs: std::collections::HashMap::new(),
        joined_content: std::collections::HashMap::new(),
        media_descriptions: leg.media_descriptions.map(|l| (l, Default::default())),
        tags: Default::default(),
        recorder: Default::default(),
        invited: Vec::new(),
        ops: OpQueue::default(),
    }
    .with_conversation();
    end_if_media_failed(call, failed, http, skype_token).await
}

/// Post a meeting's media descriptions
/// ([`ActiveCall::media_descriptions_request`]).
pub async fn post_media_descriptions(
    auth: &CallAuth,
    link: &str,
    body: &serde_json::Value,
) -> Result<()> {
    cc_request(
        &auth.http,
        &auth.skype_token,
        reqwest::Method::POST,
        link,
        body,
        "Media descriptions",
    )
    .await?;
    Ok(())
}

/// Accept the call and, for forked calls, keep the accepted leg alive.
async fn accept_with_keep_alive(
    http: &reqwest::Client,
    skype_token: &str,
    notification: &CallNotification,
    me: Option<&LocalParticipant>,
    with_video: bool,
    microphone_on: bool,
) -> Result<(CallLeg, Option<AbortOnDrop<()>>)> {
    let leg = match me {
        Some(me) => accept_v2(http, skype_token, notification, me, with_video).await,
        None => {
            signaling::accept_call_with(http, skype_token, notification, with_video, microphone_on)
                .await
                .map(|()| CallLeg::default())
        }
    }
    .context("Call acceptance failed")?;
    // The call controller drops legs that stop sending keep-alives. The
    // task is the call's from here: dropped with the answer (cancelled
    // while the media connects) or the call, it stops.
    let keep_alive = leg.url.clone().map(|url| {
        let secs = leg
            .keep_alive_secs
            .unwrap_or(DEFAULT_KEEP_ALIVE_SECS)
            .clamp(15, 600);
        let (http, token) = (http.clone(), skype_token.to_string());
        AbortOnDrop::spawn(keep_leg_alive(
            http,
            token,
            url,
            std::time::Duration::from_secs(secs),
        ))
    });

    Ok((leg, keep_alive))
}

/// Keep a call leg alive every `every` until the leg is gone (404 or
/// 410: the call ended without us hearing). Each goes with the Skype token
/// stored now, renewed when due: a call can outlast the token it was
/// answered with (a personal account's lasts 8 hours). A refused token
/// (401) is renewed for the next one.
async fn keep_leg_alive(
    http: reqwest::Client,
    started_with: String,
    url: String,
    every: std::time::Duration,
) {
    if !is_service_link(&url) {
        tracing::warn!("Call keep-alive: not a Teams service link");
        return;
    }
    loop {
        tokio::time::sleep(every).await;
        let token = live_skype_token(&started_with).await;
        super::call_request::dev_delay("Call keep-alive").await;
        let sent = http
            .post(&url)
            .header("X-Skypetoken", &token)
            .json(&serde_json::json!({}))
            .send()
            .await;
        match sent.map(|r| r.status()) {
            Ok(status) if status.is_success() => {
                tracing::info!("Call keep-alive: HTTP {status}");
            }
            Ok(status) if matches!(status.as_u16(), 404 | 410) => {
                tracing::info!("Call keep-alive: HTTP {status}, the leg is gone; stopping");
                return;
            }
            Ok(status) if status == reqwest::StatusCode::UNAUTHORIZED => {
                tracing::warn!("Call keep-alive: HTTP {status}; renewing the token");
                if let Err(e) = crate::auth::oauth::refresh().await {
                    tracing::warn!("Call keep-alive: token renewal failed: {e:#}");
                }
            }
            Ok(status) => tracing::warn!("Call keep-alive failed: HTTP {status}"),
            Err(e) => tracing::warn!("Call keep-alive failed to send: {e}"),
        }
    }
}

/// The Skype token a call's request goes with now: the stored one while
/// it is valid (renewed first when due, as other requests renew it), else
/// the one the call started with.
pub(crate) async fn live_skype_token(started_with: &str) -> String {
    if let Err(e) = crate::auth::oauth::refresh_expired().await {
        tracing::debug!("token renewal for a call request: {e:#}");
    }
    current_skype_token(started_with)
}

/// [`live_skype_token`] without renewing: the stored token while it is
/// valid, else `started_with`. (Reading the stored sign-in is a check of
/// config.toml's metadata once it is loaded.)
pub(crate) fn current_skype_token(started_with: &str) -> String {
    crate::config::Config::shared()
        .ok()
        .and_then(|c| c.get_skype_token())
        .filter(|t| !t.is_expired() && !t.token.is_empty())
        .map(|t| t.token)
        .unwrap_or_else(|| started_with.to_string())
}

fn modalities(video: bool) -> serde_json::Value {
    if video {
        serde_json::json!(["Audio", "Video"])
    } else {
        serde_json::json!(["Audio"])
    }
}

/// Our identity for a forked call (its push): MRI and name from the
/// sign-in, the participant id the service assigned us, and the live
/// Trouter `endpoint` (`surl`, `epid`) under the call's tag.
fn local_participant(
    forked: Option<&serde_json::Value>,
    endpoint: (String, String),
) -> Result<LocalParticipant> {
    let participant_id = forked.and_then(|v| str_at(v, "/callNotification/to/participantId"));
    let call_id = forked.and_then(|v| str_at(v, "/debugContent/callId"));
    local_participant_for(participant_id, call_id.as_deref(), endpoint)
}

/// Our identity for a call by its assigned participant id (a new one when
/// the invitation names none), its call id (its callback tag) and our
/// Trouter `endpoint`.
fn local_participant_for(
    participant_id: Option<String>,
    call_id: Option<&str>,
    endpoint: (String, String),
) -> Result<LocalParticipant> {
    let config = crate::config::Config::load()?;
    let mri = config.self_mri().context("Signed-in user has no MRI")?;
    let (trouter_surl, endpoint_id) = endpoint;
    let participant_id = participant_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let call_tag = call_id.and_then(call_tag_of);
    let trouter_surl = match &call_tag {
        Some(tag) => {
            // Going into the callbacks of a request we send (the attach,
            // the video probe, the answer): this run's call from now on.
            // (call_tag_of itself only computes: comparing an invitation's
            // tag must not make it ours.)
            super::outgoing::note_call_tag(tag);
            tagged_surl(&trouter_surl, tag)
        }
        None => trouter_surl,
    };
    Ok(LocalParticipant {
        id: mri,
        display_name: config.display_name().unwrap_or_default(),
        endpoint_id,
        participant_id,
        trouter_surl,
        call_tag,
    })
}

/// An answered call's callback tag (TASK-0661): Teams' calling stack gives
/// each call its own callbacks, so two calls with the same person (their
/// Teams on two devices) are never mixed up; OST's placed calls have tags
/// for that, and so does an answered one. Made from its call id, so the
/// callbacks given as it's attached (the video probe) and as it's
/// answered carry the same one; a forked call's and a non-forked one's
/// alike.
fn call_tag_of(id: &str) -> Option<String> {
    let id = Some(id).filter(|i| !i.is_empty())?;
    // FNV-1a, 48 bits: 12 hex digits, as a placed call's tag.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(format!("{:012x}", h & 0xffff_ffff_ffff))
}

/// The Trouter callback base with a call's tag in it (`…/x<tag>/`), as a
/// placed call's.
fn tagged_surl(surl: &str, tag: &str) -> String {
    format!("{}/x{tag}/", surl.trim_end_matches('/'))
}

fn invitation_link(
    n: &CallNotification,
    pick: fn(&super::CallLinks) -> Option<String>,
) -> Option<String> {
    n.call_invitation.as_ref()?.links.as_ref().and_then(pick)
}

async fn send_media_answer_v2(
    http: &reqwest::Client,
    skype_token: &str,
    n: &CallNotification,
    me: &LocalParticipant,
    sdp: &str,
    video: bool,
) -> Result<()> {
    let url = invitation_link(n, |l| l.media_answer.clone()).context("No mediaAnswer link")?;
    let body = serde_json::json!({
        "mediaAnswer": {
            "callModalities": modalities(video),
            "sender": me.json(),
            "links": { "mediaAcknowledgement": me.callback("call/mediaAcknowledgement/") },
            "mediaContent": { "blob": sdp, "contentType": "application/sdp" },
        },
        "debugContent": { "endpointId": me.endpoint_id },
    });
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        &url,
        &body,
        "Media answer",
    )
    .await?;
    Ok(())
}

/// A meeting's answer also names our media controller callbacks
/// (`clientContentForMediaController`), as Teams' meeting answers do, so
/// the processor can ask for our streams.
async fn send_meeting_media_answer(
    http: &reqwest::Client,
    skype_token: &str,
    n: &CallNotification,
    me: &LocalParticipant,
    sdp: &str,
    video: bool,
) -> Result<()> {
    let url = invitation_link(n, |l| l.media_answer.clone()).context("No mediaAnswer link")?;
    let body = serde_json::json!({
        "mediaAnswer": {
            "callModalities": modalities(video),
            "sender": me.json(),
            "links": { "mediaAcknowledgement": me.callback("call/mediaAcknowledgement/") },
            "mediaContent": { "blob": sdp, "contentType": "application/sdp" },
            "clientContentForMediaController": {
                "controlVideoStreaming": me.callback("call/controlVideoStreaming/"),
                "csrcInfo": me.callback("call/csrcInfo/"),
            },
        },
        "debugContent": { "endpointId": me.endpoint_id },
    });
    cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        &url,
        &body,
        "Media answer",
    )
    .await?;
    Ok(())
}

async fn accept_v2(
    http: &reqwest::Client,
    skype_token: &str,
    n: &CallNotification,
    me: &LocalParticipant,
    video: bool,
) -> Result<CallLeg> {
    let url = invitation_link(n, |l| l.acceptance.clone()).context("No acceptance link")?;
    let body = serde_json::json!({
        "callAcceptance": {
            "acceptedBy": me.json(),
            "acceptedCallModalities": modalities(video),
            "capabilities": null,
            "endpointCapabilities": ENDPOINT_CAPABILITIES,
            "links": {
                "mediaRenegotiation": me.callback("call/mediaRenegotiation/"),
                "transfer": me.callback("call/transfer/"),
                "replacement": me.callback("call/replacement/"),
                "balanceUpdate": me.callback("call/balanceUpdate/"),
                "retargetCompletion": me.callback("call/retargetCompletion/"),
                "controlVideoStreaming": me.callback("call/controlVideoStreaming/"),
                "updateMediaDescriptions": me.callback("call/updateMediaDescriptions/"),
            },
        },
    });
    // (Teams for personal use names its application in the acceptance too.)
    let mut body = body;
    if super::consumer::is_personal() {
        body["callAcceptance"]["applicationType"] = super::consumer::APPLICATION_TYPE.into();
    }
    let reply = cc_request(
        http,
        skype_token,
        reqwest::Method::POST,
        &url,
        &body,
        "Call acceptance",
    )
    .await?;
    let ack = reply.get("callAcceptanceAcknowledgement").unwrap_or(&reply);
    let shape: Vec<&String> = ack
        .as_object()
        .map(|o| o.keys().collect())
        .unwrap_or_default();
    let links: Vec<&String> = ack
        .get("links")
        .and_then(|l| l.as_object())
        .map(|o| o.keys().collect())
        .unwrap_or_default();
    tracing::info!(?shape, ?links, "acceptance reply");
    Ok(CallLeg {
        url: str_at(ack, "/links/callLeg"),
        hold: str_at(ack, "/links/hold"),
        transfer: str_at(ack, "/links/transfer"),
        renegotiation: str_at(ack, "/links/mediaRenegotiation").filter(|l| is_service_link(l)),
        media_descriptions: str_at(ack, "/links/updateMediaDescriptions")
            .filter(|l| is_service_link(l)),
        keep_alive_secs: ack.get("callKeepAliveInterval").and_then(|v| v.as_u64()),
    })
}

/// The accepted call leg: where keep-alives and the hang-up go.
#[derive(Debug, Clone, Default)]
struct CallLeg {
    url: Option<String>,
    /// Where Hold goes (`links.hold`).
    hold: Option<String>,
    /// Where Transfer goes (`links.transfer`).
    transfer: Option<String>,
    /// Where our re-offers go (`links.mediaRenegotiation`).
    renegotiation: Option<String>,
    /// Where a meeting is told what our lines do
    /// (`links.updateMediaDescriptions`).
    media_descriptions: Option<String>,
    keep_alive_secs: Option<u64>,
}

/// Keep-alive period when the service does not name one.
const DEFAULT_KEEP_ALIVE_SECS: u64 = 45;

/// Whether a call event is the other side's re-offer.
pub fn is_renegotiation_event(json: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json).is_ok_and(|v| {
        v.get("callAgentPath")
            .and_then(|p| p.as_str())
            .is_some_and(|p| p.starts_with("call/mediaRenegotiation"))
            || v.pointer("/body/mediaNegotiation").is_some()
    })
}

/// Someone started Meet now in a group chat we're in: the call manager's
/// `HuddleMeetingStart` notification (evt 128), which Teams shows as a
/// toast with Join and Message.
/// `MeetingStart` is a scheduled meeting's (Teams' meeting-start toast and
/// its live meeting join bar, which also need `subject`, `messageId`,
/// `rsvp` and `meetingJoinUrl`: Teams' live-meeting-status-bar checks).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeetingStart {
    pub thread_id: String,
    pub call_id: String,
    /// The initiator's MRI and display name.
    pub initiator: String,
    pub initiator_name: String,
    /// A scheduled meeting (`MeetingStart`), not Meet now.
    pub scheduled: bool,
    pub subject: String,
    pub message_id: String,
    /// Your answer to the meeting, as the service has it.
    pub rsvp: String,
    pub join_url: String,
}

/// A `HuddleMeetingStart` or `MeetingStart` notification, if `json` is one
/// with what Teams needs to show it (a notification type and a call id).
/// `MeetingStartFromLobby` is left out, as Teams leaves it out.
pub fn meeting_start(json: &str) -> Option<MeetingStart> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let kind = v.get("notificationType")?.as_str()?;
    if kind != "HuddleMeetingStart" && kind != "MeetingStart" {
        return None;
    }
    let s = |k: &str| str_at(&v, k).unwrap_or_default();
    let m = MeetingStart {
        thread_id: s("/threadId"),
        call_id: s("/callId"),
        initiator: s("/groupCallInitiator"),
        initiator_name: s("/groupCallInitiatorDisplayName"),
        scheduled: kind == "MeetingStart",
        subject: s("/subject"),
        message_id: s("/messageId"),
        rsvp: s("/rsvp"),
        join_url: s("/meetingJoinUrl"),
    };
    (!m.call_id.is_empty() && !m.thread_id.is_empty()).then_some(m)
}

/// The group chat a call's conversation now goes on in, if `event` is a
/// conversationUpdate saying it turned multi-party (someone invited a
/// third person into a 1:1 call: `state.isMultiParty` with
/// `activeModalities.groupChat.threadId`, captured from Teams 2026-11-26).
pub fn escalated_to(event: &serde_json::Value) -> Option<String> {
    let path = event.get("callAgentPath")?.as_str()?;
    if !path.starts_with("conversation/conversationUpdate") {
        return None;
    }
    let body = event.get("body")?;
    if body.pointer("/state/isMultiParty")?.as_bool() != Some(true) {
        return None;
    }
    let thread = body
        .pointer("/activeModalities/groupChat/threadId")?
        .as_str()?;
    (thread.starts_with("19:") && thread.ends_with("@thread.v2")).then(|| thread.to_string())
}

/// Whether a conversation (a join's response, or a conversationUpdate
/// event) says it is a group call, not a meeting: `state.conversationType`
/// "groupCall" (Teams' escalated 1:1 call, a group chat's call).
pub fn is_group_call(v: &serde_json::Value) -> bool {
    [
        "/state/conversationType",
        "/conversationResponse/state/conversationType",
        "/body/state/conversationType",
    ]
    .iter()
    .find_map(|p| v.pointer(p).and_then(|t| t.as_str()))
    .is_some_and(|t| t.eq_ignore_ascii_case("groupCall"))
}

/// Whether a call event says the call is over (remote hang-up, cancel
/// while ringing, or the conversation ending).
pub fn is_call_end_event(json: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    let path = v
        .get("callAgentPath")
        .and_then(|p| p.as_str())
        .unwrap_or_default();
    path.starts_with("call/end")
        || path.starts_with("conversation/conversationEnd")
        || v.get("callEnd").is_some()
        || v.pointer("/body/callEnd").is_some()
}

/// Why the service ended a call, when it says (Teams' calling stack maps
/// callEnd `code` 0 with these `subCode`s to its retry screens:
/// DeniedInLobby 5854, TimedOutInLobby 5855, RemovedFromConversation 5000
/// and RemovedFromCall 5300).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// Someone denied us from the lobby.
    DeniedInLobby,
    /// Nobody let us in from the lobby in time.
    TimedOutInLobby,
    /// Someone removed us from the call or meeting.
    Removed,
    /// This account's other device took the call over (Teams' "Transfer
    /// to this device" there: code 0, subCode 5027, its
    /// isMeetingTransferred).
    Transferred,
    /// The meeting wants a (new) CAPTCHA: the answer was wrong (403 /
    /// 6521) or missing (400 / 6500). Teams joins again with one
    /// (isCaptchaEnabledOnRetry).
    CaptchaRequired,
    /// The pre-meeting consent wasn't given (403 / 5859).
    ConsentRequired,
    /// An email-passcode user isn't on the invite list (403 / 5861).
    EmailNotInvited,
}

impl EndReason {
    /// The name the UI keys its screen on.
    pub fn key(self) -> &'static str {
        match self {
            EndReason::DeniedInLobby => "deniedFromLobby",
            EndReason::TimedOutInLobby => "notAdmittedForLongTime",
            EndReason::Removed => "removed",
            EndReason::Transferred => "transferred",
            EndReason::CaptchaRequired => "captchaRequired",
            EndReason::ConsentRequired => "consentRequired",
            EndReason::EmailNotInvited => "emailNotInvited",
        }
    }
}

/// The reason in a call end event (`call/end` or `conversationEnd`), if
/// it's one Teams shows a screen for.
pub fn end_reason(json: &str) -> Option<EndReason> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let body = v.get("body").filter(|b| !b.is_null()).unwrap_or(&v);
    let end = body.get("callEnd").unwrap_or(body);
    let code = end.get("code").and_then(|c| c.as_u64())?;
    let sub = end.get("subCode").and_then(|c| c.as_u64())?;
    // The meeting's checks (Teams' join denials, TASK-0625).
    if let Some(d) = super::join_checks::join_denial(code as i64, sub as i64) {
        return Some(match d {
            super::join_checks::JoinDenial::CaptchaFailed
            | super::join_checks::JoinDenial::CaptchaMissing => EndReason::CaptchaRequired,
            super::join_checks::JoinDenial::ConsentRequired => EndReason::ConsentRequired,
            super::join_checks::JoinDenial::EmailNotInvited => EndReason::EmailNotInvited,
        });
    }
    if code != 0 {
        return None;
    }
    match sub {
        5854 => Some(EndReason::DeniedInLobby),
        5855 => Some(EndReason::TimedOutInLobby),
        5000 | 5300 => Some(EndReason::Removed),
        5027 => Some(EndReason::Transferred),
        _ => None,
    }
}

/// The call's requests awaited in place, on a call held throughout (tests).
/// The desktop takes the `*_request` and `*_op` handles out of its call
/// lock instead (TASK-0490).
impl ActiveCall {
    pub async fn recorder_command(
        &self,
        auth: &CallAuth,
        command: super::recorder::Command,
        meeting: &super::recorder::Meeting,
    ) -> Result<()> {
        self.recorder_command_request(auth, command, meeting).await
    }

    pub async fn add_recorder(
        &self,
        auth: &CallAuth,
        meeting: &super::recorder::Meeting,
    ) -> Result<()> {
        self.add_recorder_request(auth, meeting).await
    }

    pub async fn publish_captions_pref(&self, auth: &CallAuth, on: bool) -> Result<()> {
        self.publish_captions_pref_request(auth, on).await
    }

    pub async fn park(&self, auth: &CallAuth) -> Result<()> {
        self.park_request(auth).await
    }

    pub async fn transfer(&self, auth: &CallAuth, target: &str, how: &TransferHow) -> Result<()> {
        self.transfer_request(auth, target, how).await
    }

    pub async fn acknowledge_answer(&self, auth: &CallAuth, link: &str) -> Result<()> {
        self.acknowledge_answer_request(auth, link).await
    }
}

/// The HTTP client and Skype token call signalling needs, loaded (and
/// renewed when expired) from the stored sign-in.
pub struct CallAuth {
    http: reqwest::Client,
    skype_token: String,
}

impl CallAuth {
    pub async fn load() -> Result<Self> {
        use crate::config::Config;
        let mut config = Config::load()?;
        if config.get_skype_token().is_none_or(|t| t.is_expired()) {
            crate::auth::oauth::refresh()
                .await
                .context("Token refresh failed")?;
            config = Config::load()?;
        }
        let skype_token = config.get_skype_token().context("Not signed in")?.token;
        Ok(Self {
            http: crate::auth::token_hosts::http_client(),
            skype_token,
        })
    }

    pub async fn answer(
        &self,
        call: IncomingCall,
        with_video: bool,
        microphone_on: bool,
    ) -> Result<ActiveCall> {
        answer(
            &self.http,
            &self.skype_token,
            call,
            with_video,
            microphone_on,
        )
        .await
    }

    /// [`Self::answer`], withdrawn when `left` (Leave) resolves while it
    /// waits for the push channel ([`answer_unless_left`]).
    pub async fn answer_unless_left(
        &self,
        call: IncomingCall,
        with_video: bool,
        microphone_on: bool,
        left: impl std::future::Future,
    ) -> Result<ActiveCall> {
        answer_unless_left(
            &self.http,
            &self.skype_token,
            call,
            with_video,
            microphone_on,
            left,
        )
        .await
    }

    pub async fn decline(&self, call: &IncomingCall) -> Result<()> {
        decline(&self.http, &self.skype_token, call).await
    }

    /// For a forked call (Teams web's), fetch the full invitation while it
    /// rings, as Teams does, so the toast can tell a video call; answering
    /// then reuses it. Returns whether the caller is sending video.
    pub async fn probe_video(&self, call: &mut IncomingCall) -> bool {
        if let Some(request) = self.probe_video_request(call) {
            call.probed(request.await);
        }
        call.has_video()
    }

    /// [`Self::probe_video`]'s request, prepared from the ringing call and
    /// sent without it (TASK-0490): None when there's nothing to fetch.
    /// Its reply goes to [`IncomingCall::probed`].
    pub fn probe_video_request(&self, call: &IncomingCall) -> Option<Request<CallNotification>> {
        if call.notification.is_some() || call.attached.is_some() {
            return None;
        }
        let v = call.forked.clone()?;
        let (http, token) = (self.http.clone(), self.skype_token.clone());
        Some(Box::pin(async move {
            // (Not waited for: a probe is only a head start; answering
            // attaches the call then.)
            let endpoint =
                crate::trouter::current_endpoint().context("Push channel is not connected")?;
            let me = local_participant(Some(&v), endpoint)?;
            attach(&http, &token, &v, &me).await
        }))
    }

    pub async fn hang_up(&self, call: ActiveCall) -> Result<()> {
        call.hang_up(&self.http, &self.skype_token).await
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    /// An answered call's tag comes from its call id: the same for its
    /// attach and its answer, another for another call, none without one
    /// (TASK-0661); its callbacks go under it, as a placed call's.
    #[test]
    fn an_answered_calls_tag_is_its_call_ids() {
        let a = super::call_tag_of("0b7c2d6e-aaaa-4bbb-8ccc-0123456789ab").unwrap();
        assert_eq!(a.len(), 12);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(
            Some(a.clone()),
            super::call_tag_of("0b7c2d6e-aaaa-4bbb-8ccc-0123456789ab")
        );
        assert_ne!(
            Some(a.clone()),
            super::call_tag_of("0b7c2d6e-aaaa-4bbb-8ccc-0123456789ac")
        );
        assert_eq!(super::call_tag_of(""), None);
        let surl = super::tagged_surl("https://trouter.example/v4/f/abc/", &a);
        assert_eq!(surl, format!("https://trouter.example/v4/f/abc/x{a}/"));
        assert!(
            super::signaling::trouter_callback(&surl, "ep", "conversation/rosterUpdate/")
                .contains(&format!("/x{a}/callAgent/"))
        );
    }

    #[test]
    fn a_failed_resume_keeps_the_call_resumable() {
        let mut link = Some("https://cc.example/resume".to_string());
        // The controller refuses (or the network drops): still on hold,
        // with the link to try again.
        let r = super::settle_resume(&mut link, Err(anyhow::anyhow!("503")));
        assert!(r.is_err());
        assert_eq!(link.as_deref(), Some("https://cc.example/resume"));
        // The retry works, and only then is the link spent.
        super::settle_resume(&mut link, Ok(())).unwrap();
        assert_eq!(link, None);
    }

    #[test]
    fn personal_group_chat_call_is_a_group_call() {
        let v = serde_json::json!({
            "callNotification": {"links": {"attach": "https://x/attach"}},
            "groupChat": {"threadId": "19:ZNoXnHtUXAVWpplgRjN26tJ6XXQQ-b1KLo1karvsi841@thread.v2", "messageId": null},
            "conversationInvitation": {"isMultiParty": false, "groupCallInitiator": "8:live:.cid.ca2738c364862c6"}
        });
        assert_eq!(
            group_thread_of(&v).as_deref(),
            Some("19:ZNoXnHtUXAVWpplgRjN26tJ6XXQQ-b1KLo1karvsi841@thread.v2")
        );
        // A 1:1 call names no chat.
        let one = serde_json::json!({"groupChat": null, "conversationInvitation": {"isMultiParty": false}});
        assert_eq!(group_thread_of(&one), None);
    }

    use super::*;

    #[test]
    fn a_call_turning_multi_party_names_its_chat() {
        // Teams' conversationUpdate once a third person was invited into a
        // 1:1 call (trimmed).
        let ev = serde_json::json!({
            "callAgentPath": "conversation/conversationUpdate/",
            "body": {
                "activeModalities": { "groupChat": { "threadId": "19:04a491a10d8f4516b1a247d8b7c8c9d2@thread.v2", "messageId": "0" } },
                "state": { "isMultiParty": true, "isHostless": true }
            }
        });
        assert_eq!(
            escalated_to(&ev).as_deref(),
            Some("19:04a491a10d8f4516b1a247d8b7c8c9d2@thread.v2")
        );
        let mut one = ev.clone();
        one["body"]["state"]["isMultiParty"] = false.into();
        assert_eq!(escalated_to(&one), None);
        let mut other = ev.clone();
        other["callAgentPath"] = "subscription/conversationUpdate/".into();
        assert_eq!(escalated_to(&other), None);
        // A meeting's chat isn't a group call's.
        let mut meeting = ev.clone();
        meeting["body"]["activeModalities"]["groupChat"]["threadId"] = "19:x@thread.tacv2".into();
        assert_eq!(escalated_to(&meeting), None);
        // The later update names the conversation's type.
        assert!(!is_group_call(&ev));
        let mut typed = ev;
        typed["body"]["state"]["conversationType"] = "groupCall".into();
        assert!(is_group_call(&typed));
        assert!(is_group_call(
            &serde_json::json!({ "conversationResponse": { "state": { "conversationType": "groupCall" } } })
        ));
        assert!(!is_group_call(
            &serde_json::json!({ "state": { "conversationType": "meeting" } })
        ));
    }

    #[test]
    fn replacement_events_carry_the_new_invitation() {
        // Only the call/replacement path is a replacement.
        assert!(
            replacement_invitation(r#"{"callAgentPath":"call/transfer/","body":{}}"#).is_none()
        );
        assert!(
            replacement_invitation(
                r#"{"callAgentPath":"call/replacement/","body":{"callEnded":{}}}"#
            )
            .is_none()
        );
        // The replaced call's ends (measured) name the transferor.
        let end = r#"{"callAgentPath":"call/end/","body":{"callEnd":{"reason":"noError","sender":{"id":"8:orgid:b"},"code":0},"debugContent":null}}"#;
        assert_eq!(end_sender(end).as_deref(), Some("8:orgid:b"));
        let conv = r#"{"callAgentPath":"conversation/conversationEnd/","body":{"code":0,"subCode":5002,"sender":null,"callControllerTransactionEnd":{"sender":{"id":"8:orgid:b"}}}}"#;
        assert_eq!(end_sender(conv).as_deref(), Some("8:orgid:b"));
    }

    #[test]
    fn park_requests_and_pickup_codes_are_teams() {
        let me = serde_json::json!({ "id": "8:orgid:a", "endpointId": "e", "participantId": "p" });
        let b = park_body("8:orgid:a", me.clone(), |p| format!("cb/{p}"));
        assert_eq!(b["callTransfer"]["target"]["id"], "8:orgid:a");
        assert_eq!(b["callTransfer"]["parkType"], "teamPark");
        assert_eq!(b["callTransfer"]["transferor"]["details"], me);
        assert_eq!(
            b["callTransfer"]["links"]["transferCompletion"],
            "cb/call/transferCompletion/"
        );
        assert_eq!(park_pickup_code(r#"{"callAgentPath":"call/transferCompletion/","body":{"transferCompletion":{"code":0},"unparkContent":{"pickupCode":"42"}}}"#).as_deref(), Some("42"));
        assert_eq!(
            park_pickup_code(r#"{"body":{"unparkContent":{"pickupCode":17}}}"#).as_deref(),
            Some("17")
        );
        assert_eq!(
            park_pickup_code(r#"{"body":{"transferCompletion":{"code":0}}}"#),
            None
        );
    }

    /// A transfer's acceptance is told apart from its completion and
    /// from other call events.
    #[test]
    fn a_transfer_acceptance_is_told_from_its_completion() {
        let accepted = r#"{"body":{"debugContent":null,"transferAcceptance":{}},"callAgentPath":"call/transferAcceptance/","callTag":"c919a7f8169f"}"#;
        assert!(transfer_accepted(accepted));
        assert_eq!(transfer_outcome(accepted), None);
        let completed = r#"{"body":{"transferCompletion":{"code":0}},"callAgentPath":"call/transferCompletion/"}"#;
        assert!(!transfer_accepted(completed));
        assert_eq!(transfer_outcome(completed), Some(Ok(())));
        assert!(transfer_accepted(r#"{"transferAcceptance":{}}"#));
        assert!(!transfer_accepted(
            r#"{"callAgentPath":"call/end/","body":{"code":0}}"#
        ));
        assert!(!transfer_accepted("not json"));
    }

    #[test]
    fn transfer_and_park_requests_are_read_as_captured() {
        // Teams desktop parking a call with OST (2026-11-17), trimmed.
        let ev = r#"{"callAgentPath":"call/transfer/","body":{"callTransfer":{"target":{"id":"8:orgid:4287e791-1b98-4963-8b94-281c50472683","displayName":"OST Test 1","participantId":"p1"},"replacementDetails":{"replacementTargetParticipantId":"leg"},"isConsultative":true,"disableForwardingAndUnanswered":false,"transferor":{"details":{"id":"8:orgid:4287e791-1b98-4963-8b94-281c50472683"},"authorizationToken":"tok"},"sharedCorrelationId":"c","parkType":"teamPark","links":{"transferAcceptance":"https://api.flightproxy.teams.microsoft.com/api/v2/ep/cc/a","transferCompletion":"https://api.flightproxy.teams.microsoft.com/api/v2/ep/cc/c"}}}}"#;
        let r = transfer_request(ev).unwrap();
        assert_eq!(r.target_mri, "8:orgid:4287e791-1b98-4963-8b94-281c50472683");
        assert_eq!(r.target_name, "OST Test 1");
        assert_eq!(r.park_type.as_deref(), Some("teamPark"));
        assert_eq!(r.transferor["authorizationToken"], "tok");
        assert!(r.acceptance_link.is_some() && r.completion_link.is_some());
        assert!(r.transfer_context.is_none());
        // Other call events aren't transfer requests.
        assert!(transfer_request(r#"{"callAgentPath":"call/transferCompletion/","body":{"transferCompletion":{"code":0}}}"#).is_none());
    }

    #[test]
    fn transfers_are_teams_and_consult_names_the_call_it_replaces() {
        let me = serde_json::json!({ "id": "8:orgid:a", "endpointId": "e", "participantId": "p", "languageId": "en-US" });
        let t = "8:orgid:4287e791-1b98-4963-8b94-281c50472683";
        let blind = transfer_body(
            t,
            me.clone(),
            |p| format!("cb/{p}"),
            &TransferHow::default(),
        )
        .unwrap();
        assert_eq!(blind["callTransfer"]["target"]["id"], t);
        assert_eq!(blind["callTransfer"]["transferor"]["details"], me);
        assert!(blind["callTransfer"]["transferor"]["authorizationToken"].is_null());
        assert_eq!(
            blind["callTransfer"]["links"]["transferCompletion"],
            "cb/call/transferCompletion/"
        );
        assert!(blind["callTransfer"].get("replacementDetails").is_none());
        // Teams' blind transfer always carries the (empty) call details.
        assert_eq!(
            blind["callTransfer"]["transferContext"],
            serde_json::json!({ "customContext": { "callDetails": {} } })
        );
        assert!(
            blind["callTransfer"]
                .get("disableForwardingAndUnanswered")
                .is_none()
        );
        assert!(
            blind["callTransfer"]["target"]
                .get("endpointType")
                .is_none()
        );
        let consult = transfer_body(
            t,
            me.clone(),
            |p| format!("cb/{p}"),
            &TransferHow {
                replaces: Some("https://cc/consult/replace".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            consult["callTransfer"]["replacementDetails"],
            serde_json::json!({ "replaces": "https://cc/consult/replace" })
        );
        assert!(consult["callTransfer"].get("transferContext").is_none());
        // Their work voicemail: the target's endpoint type, nothing else.
        let vm = transfer_body(
            t,
            me.clone(),
            |p| format!("cb/{p}"),
            &TransferHow {
                to_voicemail: true,
                topic: Some("ignored".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            vm["callTransfer"]["target"],
            serde_json::json!({ "id": t, "endpointType": "voicemail" })
        );
        assert!(vm["callTransfer"].get("transferContext").is_none());
        // A topic (trimmed, at most 48 characters) and a ring back.
        let topic = transfer_body(
            t,
            me,
            |p| format!("cb/{p}"),
            &TransferHow {
                topic: Some(format!("  {}  ", "x".repeat(60))),
                ring_back: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            topic["callTransfer"]["transferContext"]["customContext"]["callDetails"]["callTopic"],
            "x".repeat(TRANSFER_TOPIC_MAX)
        );
        assert_eq!(
            topic["callTransfer"]["disableForwardingAndUnanswered"],
            true
        );
        assert!(
            transfer_body(
                "4:+14255550100",
                serde_json::json!({}),
                |p| p.to_string(),
                &TransferHow::default()
            )
            .is_err()
        );
    }

    #[test]
    fn meet_now_start_notifications_are_read() {
        // As the call manager pushed it when Randy started Meet now.
        let n = r#"{"threadId":"19:ef21@thread.v2","callId":"1478","messageId":"0","notificationType":"HuddleMeetingStart","conversationId":"1478","groupCallInitiator":"8:orgid:5050","groupCallInitiatorDisplayName":"Randy Northrup","status":"Active","conversationType":"huddleGroupCall"}"#;
        assert_eq!(
            meeting_start(n),
            Some(MeetingStart {
                thread_id: "19:ef21@thread.v2".into(),
                call_id: "1478".into(),
                initiator: "8:orgid:5050".into(),
                initiator_name: "Randy Northrup".into(),
                message_id: "0".into(),
                ..Default::default()
            })
        );
        let sched = n.replace("HuddleMeetingStart", "MeetingStart").replace(
            r#""status""#,
            r#""subject":"Sync","rsvp":"Accepted","status""#,
        );
        let sched = meeting_start(&sched).unwrap();
        assert!(sched.scheduled);
        assert_eq!(sched.subject, "Sync");
        assert_eq!(sched.rsvp, "Accepted");
        assert!(meeting_start(&n.replace("HuddleMeetingStart", "MeetingStartFromLobby")).is_none());
        assert!(meeting_start(&n.replace("\"callId\":\"1478\"", "\"callId\":\"\"")).is_none());
        assert!(meeting_start(r#"{"callInvitation":{}}"#).is_none());
    }

    #[test]
    fn reoffers_follow_the_calls_last_offer_content_type() {
        // TASK-0480 (OST Test 2 calling OST Test 3, 2026-12-03): the
        // callee's hold moved the call to the music mixer, whose offers came
        // in application/sdp-ngc-0.5; our share re-offer in sdp-ngc-1.0 then
        // ended the call (410/301028 OfferContentTypeNotConsistent).
        let mixer = serde_json::json!({"mediaContent":{"contentType":"application/sdp-ngc-0.5","blob":"v=0","newOffer":true,"fromMixer":true}});
        let t = offered_content_type(&mixer).unwrap();
        assert_eq!(t, "application/sdp-ngc-0.5");
        let body = reoffer_body(
            serde_json::json!({}),
            serde_json::json!({}),
            "v=0",
            serde_json::json!(["Audio", "ScreenSharer"]),
            &t,
        );
        assert_eq!(
            body.pointer("/mediaNegotiation/mediaContent/contentType")
                .and_then(|v| v.as_str()),
            Some("application/sdp-ngc-0.5")
        );
        // An offer that names no type leaves ours as it was.
        assert!(
            offered_content_type(&serde_json::json!({"mediaContent":{"blob":"v=0"}})).is_none()
        );
    }

    #[test]
    fn reanswer_keeps_the_offers_content_type() {
        // A Meet now mixer's re-offer, as it arrives after joining.
        let mixer: serde_json::Value = serde_json::from_str(
            r#"{"mediaContent":{"contentType":"application/sdp-ngc-1.0","blob":"v=0","newOffer":false,"fromMixer":true}}"#,
        )
        .unwrap();
        assert_eq!(reanswer_content_type(&mixer), "application/sdp-ngc-1.0");
        let plain: serde_json::Value =
            serde_json::from_str(r#"{"mediaContent":{"blob":"v=0"}}"#).unwrap();
        assert_eq!(reanswer_content_type(&plain), "application/sdp");
    }

    fn invitation(modalities: &str, name: &str) -> String {
        format!(
            r#"{{"callInvitation":{{"callModalities":{modalities},"links":{{"acceptance":"https://cc/accept","end":"https://cc/end"}}}},
               "participants":{{"from":{{"id":"8:orgid:abc","displayName":"{name}"}}}},
               "debugContent":{{"callId":"call-1"}}}}"#
        )
    }

    #[test]
    fn replies_to_our_reoffers_are_recognised() {
        let ok = r#"{"callAgentPath":"call/mediaAnswer/","body":{"mediaAnswer":{"mediaContent":{"blob":"v=0 answer"},"links":{"mediaAcknowledgement":"https://api.flightproxy.teams.microsoft.com/ack"}}}}"#;
        assert_eq!(
            reoffer_reply(ok).unwrap().unwrap(),
            ReofferAnswer {
                sdp: "v=0 answer".into(),
                ack: Some("https://api.flightproxy.teams.microsoft.com/ack".into())
            }
        );
        // An acknowledgement link that isn't Teams' is dropped.
        let elsewhere = ok.replace("api.flightproxy.teams.microsoft.com", "evil.example");
        assert_eq!(reoffer_reply(&elsewhere).unwrap().unwrap().ack, None);
        let no = r#"{"callAgentPath":"call/rejection/","body":{"mediaRejection":{"code":488,"phrase":"declined"}}}"#;
        assert!(
            reoffer_reply(no)
                .unwrap()
                .unwrap_err()
                .to_string()
                .contains("declined")
        );
        // A plain refusal isn't glare (TASK-0906).
        assert!(!is_glare(&reoffer_reply(no).unwrap().unwrap_err()));
        // Teams refusing it while its own renegotiation is in progress
        // (its mediaNegotiationFailure: GLARE_ERROR 491, MEDIA_GLARE_ERROR
        // 3118, "NegotiationIsInProgress") is, by any of the three.
        for failure in [
            r#"{"code":491,"subCode":3118,"phrase":"NegotiationIsInProgress"}"#,
            r#"{"code":491}"#,
            r#"{"subCode":3118}"#,
            r#"{"phrase":"NegotiationIsInProgress"}"#,
        ] {
            let glare = format!(
                r#"{{"callAgentPath":"call/rejection/","body":{{"mediaNegotiationFailure":{failure}}}}}"#
            );
            let e = reoffer_reply(&glare).unwrap().unwrap_err();
            assert!(is_glare(&e), "{failure}");
            assert!(e.to_string().starts_with("The other side"), "{e}");
        }
        let empty = r#"{"callAgentPath":"call/mediaAnswer/","body":{}}"#;
        assert!(reoffer_reply(empty).unwrap().is_err());
        assert!(!is_glare(&reoffer_reply(empty).unwrap().unwrap_err()));
        assert!(reoffer_reply(r#"{"callAgentPath":"call/end/","body":{}}"#).is_none());
        // A refusal with no phrase is quoted, cut at 300 bytes: an "é" across
        // byte 300 made String::truncate panic (TASK-0456).
        let long = format!(
            r#"{{"callAgentPath":"call/rejection/","body":{{"x":"{}é"}}}}"#,
            "a".repeat(293)
        );
        let e = reoffer_reply(&long).unwrap().unwrap_err().to_string();
        assert!(e.ends_with(&"a".repeat(293)), "{e}");
        assert_eq!(
            share_modalities(true, false),
            serde_json::json!(["Audio", "ScreenSharer"])
        );
        assert_eq!(
            share_modalities(false, true),
            serde_json::json!(["Audio", "Video", "ScreenViewer"])
        );
    }

    #[test]
    fn parses_caller_and_modalities() {
        let call =
            IncomingCall::parse(&invitation(r#"["Audio","Video"]"#, "Ada Lovelace")).unwrap();
        assert_eq!(call.caller_name(), "Ada Lovelace");
        assert_eq!(call.caller_id().as_deref(), Some("8:orgid:abc"));
        assert_eq!(call.call_id().as_deref(), Some("call-1"));
        assert!(call.has_video());
        let audio_only = IncomingCall::parse(&invitation(r#"["Audio"]"#, " ")).unwrap();
        assert!(!audio_only.has_video());
        assert_eq!(audio_only.caller_name(), "Unknown caller");
    }

    #[test]
    fn parses_forked_call_notifications() {
        let forked = r#"{"callNotification":{"from":{"id":"8:orgid:abc","displayName":"Grace Hopper"},
            "to":{"participantId":"p-1"},"links":{"attach":"https://cc/attach","reject":"https://cc/reject"}},
            "conversationInvitation":{"conversationController":"https://conv/1"},
            "debugContent":{"callId":"call-2"}}"#;
        let call = IncomingCall::parse(forked).unwrap();
        assert_eq!(call.caller_name(), "Grace Hopper");
        assert_eq!(call.caller_id().as_deref(), Some("8:orgid:abc"));
        assert_eq!(call.call_id().as_deref(), Some("call-2"));
        assert!(!call.has_video());
    }

    #[test]
    fn recognises_call_end_events() {
        assert!(is_call_end_event(
            r#"{"callAgentPath":"call/end/","body":{}}"#
        ));
        assert!(is_call_end_event(
            r#"{"callAgentPath":"conversation/conversationEnd/","body":null}"#
        ));
        assert!(is_call_end_event(r#"{"callEnd":{"code":487}}"#));
        assert_eq!(
            end_reason(
                r#"{"callAgentPath":"call/end/","body":{"callEnd":{"code":0,"subCode":5854,"phrase":"DeniedInLobby"}}}"#
            ),
            Some(EndReason::DeniedInLobby)
        );
        assert_eq!(
            end_reason(r#"{"callEnd":{"code":0,"subCode":5855}}"#),
            Some(EndReason::TimedOutInLobby)
        );
        assert_eq!(
            end_reason(
                r#"{"callAgentPath":"conversation/conversationEnd/","body":{"code":0,"subCode":5300}}"#
            ),
            Some(EndReason::Removed)
        );
        assert_eq!(
            end_reason(r#"{"callEnd":{"code":0,"subCode":5027}}"#),
            Some(EndReason::Transferred)
        );
        assert_eq!(EndReason::Transferred.key(), "transferred");
        assert_eq!(end_reason(r#"{"callEnd":{"code":0,"subCode":0}}"#), None);
        assert_eq!(
            end_reason(r#"{"callEnd":{"code":480,"subCode":5854}}"#),
            None
        );
        // The meeting's checks (TASK-0625).
        assert_eq!(
            end_reason(
                r#"{"callAgentPath":"call/end/","body":{"callEnd":{"code":403,"subCode":6521}}}"#
            ),
            Some(EndReason::CaptchaRequired)
        );
        assert_eq!(
            end_reason(r#"{"callEnd":{"code":400,"subCode":6500}}"#).map(|r| r.key()),
            Some("captchaRequired")
        );
        assert_eq!(
            end_reason(r#"{"callEnd":{"code":403,"subCode":5859}}"#),
            Some(EndReason::ConsentRequired)
        );
        assert_eq!(
            end_reason(r#"{"callEnd":{"code":403,"subCode":5861}}"#).map(|r| r.key()),
            Some("emailNotInvited")
        );
        assert!(is_renegotiation_event(
            r#"{"callAgentPath":"call/mediaRenegotiation/","body":{}}"#
        ));
        assert_eq!(
            retarget_hold(
                r#"{"body":{"retargetCompleted":{"code":0,"audioBotType":"audioPlayback"}}}"#
            ),
            Some(true)
        );
        assert_eq!(
            retarget_hold(
                r#"{"body":{"retargetCompleted":{"code":410,"audioBotType":"audioPlayback"}}}"#
            ),
            Some(false)
        );
        assert_eq!(
            retarget_hold(r#"{"body":{"retargetCompleted":{"code":0}}}"#),
            Some(false)
        );
        assert_eq!(retarget_hold(r#"{"body":{}}"#), None);
        assert_eq!(
            transfer_outcome(
                r#"{"callAgentPath":"call/transferCompletion/","body":{"transferCompletion":{"code":0}}}"#
            ),
            Some(Ok(()))
        );
        assert_eq!(
            transfer_outcome(
                r#"{"callAgentPath":"call/transferCompletion/","body":{"transferCompletion":{"code":480,"phrase":"No answer"}}}"#
            ),
            Some(Err("No answer".into()))
        );
        assert_eq!(
            transfer_outcome(r#"{"callAgentPath":"call/end/","body":{}}"#),
            None
        );
        assert!(!is_renegotiation_event(
            r#"{"callAgentPath":"call/end/","body":{}}"#
        ));
        assert!(is_service_link(
            "https://api.flightproxy.teams.microsoft.com/api/v2/ep/x/answer"
        ));
        assert!(is_service_link("https://cc-uswe-01.cc.skype.com/cc/v1/x"));
        assert!(!is_service_link(
            "http://api.flightproxy.teams.microsoft.com/x"
        ));
        assert!(!is_service_link(
            "https://teams.microsoft.com.evil.example/x"
        ));
        assert!(!is_service_link(
            "https://evil.example/?h=.teams.microsoft.com"
        ));
        assert!(!is_call_end_event(
            r#"{"callAgentPath":"call/mediaAcknowledgement/","body":{}}"#
        ));
        assert!(!is_call_end_event("nope"));
    }

    #[test]
    fn events_without_an_acceptance_link_are_not_invitations() {
        let no_accept = r#"{"callInvitation":{"links":{"end":"https://cc/end"}}}"#;
        assert!(IncomingCall::parse(no_accept).is_none());
        assert!(IncomingCall::parse(r#"{"callEnded":{}}"#).is_none());
    }
}

#[cfg(test)]
#[path = "incoming_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "incoming_reanswer_tests.rs"]
mod reanswer_tests;
