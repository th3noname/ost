// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The meeting-wide actions of Teams' People pane "More actions" menu, and
//! the state they change, as Teams' calling stack does them:
//!
//! - Lock the meeting / Unlock the meeting and Disable / Allow mic or camera
//!   for attendees post the conversation's `updateMeetingSettings` link with
//!   `{from, meetingSettings, sequenceNumber}`. Teams sends
//!   `{lockMeeting: bool}`, or `{attendeeRestrictions: <bitmap>}` with the
//!   bits Audio 1, Video 2 and Chat 4 (`toAttendeeRestrictionsBitmap`).
//! - The meeting reports both back in `meetingDetails.meetingCapability`
//!   (`lockMeeting`, `attendeeRestrictions`); Teams reads the restrictions
//!   as the bitmap or as one of the names `UnRestricted`, `DisableAudio`,
//!   `DisableVideo`, `DisableAv` and `DisableChat`.
//! - Lower all hands and Stop all spotlights post `removeState` with scope
//!   "all" and the state type (`raiseHands`, `spotlight`).
//! - Download attendance list writes the joins and leaves the client saw
//!   (Teams' `participantActions`) as `meetingAttendanceList.csv`: tab
//!   separated, UTF-16LE with a byte-order mark.
//! - Meeting AI (the bar's AI indicator): `meetingCapability.copilotMode`
//!   says whether AI is available in the meeting ("Enabled" or
//!   "EnabledWithTranscript"), `groupCopilotDetails.enabled` whether its
//!   Facilitator is; whether AI is on follows the meeting's transcript
//!   (`roster::Processing`). Teams shows the indicator in Meet now and
//!   private scheduled meetings, not in channel meetings, ad hoc or
//!   end-to-end encrypted calls ([`shows_ai_indicator`]).

use serde_json::Value;

/// Attendee restriction bits (Teams' modality enum).
pub const RESTRICT_AUDIO: u32 = 1;
pub const RESTRICT_VIDEO: u32 = 2;
pub const RESTRICT_CHAT: u32 = 4;

/// The Facilitator agent in a meeting's roster (Teams takes it out of the
/// call when Facilitator is turned off; captured 2026-11-16).
pub const FACILITATOR_BOT: &str = "28:8e55a7b1-6766-4f0a-8610-ecacfe3d569a";

/// What `meetingDetails.meetingCapability` says about the meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MeetingCapability {
    /// Locked: nobody else can join.
    pub locked: bool,
    /// The attendee restriction bitmap (audio 1, video 2, chat 4).
    pub attendee_restrictions: u32,
    /// AI is available in the meeting (`copilotMode` "Enabled" or
    /// "EnabledWithTranscript").
    pub copilot: bool,
    /// Copilot without a saved transcript: the meeting's Allow Copilot
    /// "Only during the meeting" (`copilotMode` "Enabled"). Teams then
    /// asks "Turn on Copilot for everyone?" before it starts Copilot.
    pub copilot_only: bool,
    /// Its Facilitator is enabled (`groupCopilotDetails.enabled`).
    pub facilitator: bool,
    /// Facilitator may speak (`groupCopilotDetails.speechEnabled`: More ▸
    /// Facilitator ▸ Enable voice).
    pub facilitator_speech: bool,
    /// `groupCopilotDetails.liveNotesEnabled`.
    pub facilitator_live_notes: bool,
    /// Everyone can present (`presenterOption` "Everyone" or
    /// "EveryoneInCompany"): Teams shows the meeting timer then.
    pub everyone_presents: bool,
    /// What it says about sharing (Share's disabled rules).
    pub share: super::share_gate::MeetingShare,
    /// People may change their display name for the meeting
    /// (`enableParticipantRenaming`: Teams' Edit display name).
    pub participant_renaming: bool,
    /// A watermark covers its video or shared screens
    /// (`waterMarkCapability.enabledForVideo` / `enabledForVbss`).
    pub watermark: bool,
    /// Prevent screen capture is on (`preventScreenCapture`, Teams
    /// Premium).
    pub prevent_screen_capture: bool,
    /// The meeting's Allow reactions (`allowTeamsMeetingReactions`), when
    /// it says (TASK-0642); [`MeetingCapability::reactions_allowed`] reads
    /// it as Teams does.
    pub reactions: Option<bool>,
    /// Its join link is a personal Teams one (`joinUrl` on
    /// teams.live.com).
    pub live_meeting: bool,
    /// The tenant limits what presenters may do
    /// (`isPresenterCapabilitiesReduced`, the tenant's
    /// LimitPresenterRolePermissions; TASK-0642).
    pub presenter_capabilities_reduced: bool,
    /// Attendee names are hidden from attendees (`maskIdentitiesForRole`,
    /// Hide attendee names; TASK-0642).
    pub mask_identities: bool,
    /// The meeting has live chat (`liveChatEnabled`: a town hall's or
    /// webinar's comment stream): Teams leaves its chat alone when you join
    /// (TASK-0894).
    pub live_chat: bool,
}

/// The meeting capability in a conversation response or update, if it
/// carries one.
pub fn meeting_capability(json: &Value) -> Option<MeetingCapability> {
    let (details, cap) = capability_object(json)?;
    let cap = cap.as_object()?;
    Some(read_capability(details, cap))
}

/// The update's capability with this PR's policy gates as before when the
/// update doesn't name them (`before`'s): Hide attendee names, presenter
/// limits and Allow reactions. Teams sends partial capability updates
/// (Facilitator's, say), and one that leaves a key out mustn't unmask a
/// meeting or lift a limit (TASK-0642, Codex). A response or update that
/// names a key sets it, even to off.
pub fn meeting_capability_after(
    json: &Value,
    before: &MeetingCapability,
) -> Option<MeetingCapability> {
    let (details, cap) = capability_object(json)?;
    let mut c = meeting_capability(json)?;
    let left_out = |key: &str| cap.get(key).is_none();
    if left_out("maskIdentitiesForRole") {
        c.mask_identities = before.mask_identities;
    }
    if left_out("isPresenterCapabilitiesReduced") {
        c.presenter_capabilities_reduced = before.presenter_capabilities_reduced;
    }
    if left_out("allowTeamsMeetingReactions") {
        c.reactions = before.reactions;
    }
    // (Whether reactions follow a personal meeting's default depends on
    // the meeting being a teams.live.com one: kept too when the update
    // has no join URL.)
    if details.get("joinUrl").is_none() {
        c.live_meeting = before.live_meeting;
    }
    Some(c)
}

/// The meeting details and their `meetingCapability`, where a response or
/// an update carries them.
fn capability_object(json: &Value) -> Option<(&Value, &Value)> {
    [
        "/meetingDetails",
        "/conversationResponse/meetingDetails",
        "/conversationUpdate/meetingDetails",
        "/conversation/meetingDetails",
        // A call event (`callAgentPath`, `body`).
        "/body/meetingDetails",
        "/body/conversationUpdate/meetingDetails",
    ]
    .iter()
    .find_map(|p| {
        let d = json.pointer(p)?;
        Some((d, d.get("meetingCapability")?))
    })
}

fn read_capability(details: &Value, cap: &serde_json::Map<String, Value>) -> MeetingCapability {
    MeetingCapability {
        locked: cap
            .get("lockMeeting")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        attendee_restrictions: cap
            .get("attendeeRestrictions")
            .map(restriction_bits)
            .unwrap_or(0),
        copilot: matches!(
            cap.get("copilotMode").and_then(Value::as_str),
            Some("Enabled" | "EnabledWithTranscript")
        ),
        copilot_only: cap.get("copilotMode").and_then(Value::as_str) == Some("Enabled"),
        facilitator: cap
            .get("groupCopilotDetails")
            .and_then(|g| g.get("enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        facilitator_speech: cap
            .get("groupCopilotDetails")
            .and_then(|g| g.get("speechEnabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        facilitator_live_notes: cap
            .get("groupCopilotDetails")
            .and_then(|g| g.get("liveNotesEnabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        everyone_presents: matches!(
            cap.get("presenterOption").and_then(Value::as_str),
            Some("Everyone" | "EveryoneInCompany")
        ),
        share: super::share_gate::MeetingShare::from_capability(cap),
        participant_renaming: cap
            .get("enableParticipantRenaming")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        watermark: ["enabledForVideo", "enabledForVbss"].iter().any(|k| {
            cap.get("waterMarkCapability")
                .and_then(|w| w.get(*k))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        }),
        prevent_screen_capture: cap
            .get("preventScreenCapture")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        reactions: cap
            .get("allowTeamsMeetingReactions")
            .and_then(Value::as_bool),
        // Teams 26304's meeting details mapping (527114 `D2`):
        // `!!r?.joinUrl?.includes("teams.live.com")`.
        live_meeting: details
            .get("joinUrl")
            .and_then(Value::as_str)
            .is_some_and(|u| u.contains("teams.live.com")),
        // (Both tested for truth in Teams, as JavaScript does.)
        presenter_capabilities_reduced: cap
            .get("isPresenterCapabilitiesReduced")
            .is_some_and(truthy),
        mask_identities: cap.get("maskIdentitiesForRole").is_some_and(truthy),
        // (Tested for truth too: Teams' `!e.meetingDetails?.meetingCapability
        // ?.liveChatEnabled`.)
        live_chat: cap.get("liveChatEnabled").is_some_and(truthy),
    }
}

/// JavaScript's truth for a JSON value (Teams' `!!x`): false, null, 0,
/// NaN and "" are false; anything else, an empty object or list too, true.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

impl MeetingCapability {
    /// Whether React is on in this meeting, as Teams 26304's
    /// callingSupportService.allowMeetingReactions (527114) fills in the
    /// capability's allowMeetingReactions that useMeetingReactionsEnabled
    /// (module 104370) reads for a call with meeting details (`!!re`):
    /// `!t||!this.isTflUser?!!i:this.config.enableTflMeetingOptionsV2()&&t?i!==!1:this.config.enableMeetingReactions()`,
    /// `i` allowTeamsMeetingReactions and `t` a teams.live.com join link.
    /// So a work account's meeting that leaves it out has reactions off,
    /// and a personal account's teams.live.com one has them on unless it
    /// says false (config-life turns on enableTflMeetingOptionsV2 and
    /// enableMeetingReactions).
    pub fn reactions_allowed(&self, personal: bool) -> bool {
        if !(personal && self.live_meeting) {
            return self.reactions == Some(true);
        }
        let flag = |k: &str| {
            crate::api::ecs::setting("calling", k)
                .and_then(|v| v.as_bool())
                .unwrap_or(true)
        };
        if flag("enableTflMeetingOptionsV2") {
            self.reactions != Some(false)
        } else {
            flag("enableMeetingReactions")
        }
    }
}

/// The pre-join alert Teams shows above the pre-join for this meeting
/// (calling-app `fO`, ECS enableAlertForPreJoin on for the tenant), as on
/// a platform like OST's that can neither prevent screen capture nor
/// apply a watermark (Teams' isPreventScreenCaptureAllowed and
/// isWatermarkAllowed false): Prevent screen capture first
/// ("preventScreenCaptureAudioOnly"), then a watermark
/// ("watermarkAnonymous" for a guest who isn't signed in, else
/// "watermarkUnsupported"). Its streaming-join alerts (View-only,
/// WatermarkStreamingJoinAudioOnly) need ECS
/// enablePreJoinUxForStreamingAttendees off, and it's on.
pub fn prejoin_alert(cap: &MeetingCapability, anonymous: bool) -> Option<&'static str> {
    if cap.prevent_screen_capture {
        Some("preventScreenCaptureAudioOnly")
    } else if cap.watermark {
        Some(if anonymous {
            "watermarkAnonymous"
        } else {
            "watermarkUnsupported"
        })
    } else {
        None
    }
}

/// A join response's meeting type (`meetingDetails.meetingType`:
/// "Scheduled", "Recurring", "MeetNow", "Broadcast"…), or "".
pub fn meeting_type(json: &Value) -> &str {
    [
        "/meetingDetails/meetingType",
        "/conversationResponse/meetingDetails/meetingType",
        "/conversation/meetingDetails/meetingType",
    ]
    .iter()
    .find_map(|p| json.pointer(p))
    .and_then(Value::as_str)
    .unwrap_or_default()
}

/// Whether a join response's meeting is a Meet now (`meetingDetails.
/// meetingType` "MeetNow").
pub fn is_meet_now(json: &Value) -> bool {
    [
        "/meetingDetails/meetingType",
        "/conversationResponse/meetingDetails/meetingType",
        "/conversation/meetingDetails/meetingType",
    ]
    .iter()
    .find_map(|p| json.pointer(p))
    .and_then(Value::as_str)
        == Some("MeetNow")
}

/// Whether Facilitator is on for the meeting timer (Teams' useMeetingTimer
/// `isFacilitatorOn`): `groupCopilotDetails.enabled`, except in a Meet now
/// while ECS `meetingCollaboration.enableMeetNowFaAgendaTimerDisabled` is
/// on (it is for this tenant). Without it the strip shows no agenda (and
/// no Run of Show): turned off mid-meeting, Teams' strip falls back to the
/// ad-hoc timer.
pub fn facilitator_on(cap: &MeetingCapability, meet_now: bool, meet_now_disabled: bool) -> bool {
    cap.facilitator && !(meet_now && meet_now_disabled)
}

/// ECS `meetingCollaboration.enableMeetNowFaAgendaTimerDisabled`.
pub fn meet_now_agenda_disabled() -> bool {
    crate::api::ecs::setting("meetingCollaboration", "enableMeetNowFaAgendaTimerDisabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Whether Teams' bar shows the AI indicator in this meeting, from the
/// join response's `meetingDetails` (Teams' `CopilotIndicator` with its
/// meeting checks): Meet now meetings, and private scheduled meetings
/// with a calendar event; never channel meetings (not enabled for the
/// AI control), ad hoc calls or end-to-end encrypted meetings.
pub fn shows_ai_indicator(json: &Value) -> bool {
    let Some(d) = [
        "/meetingDetails",
        "/conversationResponse/meetingDetails",
        "/conversation/meetingDetails",
    ]
    .iter()
    .find_map(|p| json.pointer(p)) else {
        return false;
    };
    let flag = |k: &str| d.get(k).and_then(Value::as_bool).unwrap_or(false);
    let kind = d.get("meetingType").and_then(Value::as_str).unwrap_or("");
    if flag("isChannelMeeting") || kind.is_empty() || kind == "Adhoc" {
        return false;
    }
    if kind == "MeetNow" {
        return true;
    }
    let has_event = d
        .get("iCalUid")
        .and_then(Value::as_str)
        .is_some_and(|u| !u.is_empty());
    let e2ee = d
        .pointer("/meetingCapability/meetingEndToEndEncryptionEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // A "private" meeting is one not held in a channel; the conversation
    // service doesn't send Teams' client-side isPrivateMeeting.
    let private = d
        .get("isPrivateMeeting")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    private && has_event && !e2ee
}

/// Teams' `normalizeAttendeeRestrictions`: the bitmap, or a name.
fn restriction_bits(v: &Value) -> u32 {
    if let Some(n) = v.as_u64() {
        return u32::try_from(n).unwrap_or(0) & (RESTRICT_AUDIO | RESTRICT_VIDEO | RESTRICT_CHAT);
    }
    match v.as_str().unwrap_or("") {
        "DisableAudio" => RESTRICT_AUDIO,
        "DisableVideo" => RESTRICT_VIDEO,
        "DisableAv" => RESTRICT_AUDIO | RESTRICT_VIDEO,
        "DisableChat" => RESTRICT_CHAT,
        _ => 0,
    }
}

/// Teams' `from` for meeting state requests: who we are in the call.
pub fn state_from(me: &Value) -> Value {
    serde_json::json!({
        "id": me["id"],
        "displayName": me["displayName"],
        "endpointId": me["endpointId"],
        "participantId": me["participantId"],
        "languageId": me["languageId"],
    })
}

/// The `updateMeetingSettings` body.
pub fn settings_body(me: &Value, settings: Value, sequence: u64) -> Value {
    serde_json::json!({
        "from": state_from(me),
        "meetingSettings": settings,
        "sequenceNumber": sequence,
    })
}

/// The `removeState` body clearing a state type for everyone.
pub fn remove_state_for_everyone_body(me: &Value, state_type: &str, sequence: u64) -> Value {
    serde_json::json!({
        "from": state_from(me),
        "sequenceNumber": sequence,
        "scope": "all",
        "stateType": state_type,
    })
}

/// One line of the attendance list: who did what, when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attendance {
    pub id: String,
    pub name: String,
    pub action: AttendanceAction,
    pub at: jiff::ZonedDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttendanceAction {
    /// In the meeting when you joined.
    JoinedBefore,
    Joined,
    Left,
}

impl AttendanceAction {
    fn label(self) -> &'static str {
        match self {
            AttendanceAction::JoinedBefore => "Joined before",
            AttendanceAction::Joined => "Joined",
            AttendanceAction::Left => "Left",
        }
    }
}

/// The joins and leaves seen during a meeting, per person in first-seen
/// order, as Teams' roster keeps them (`participantActions`): an action is
/// noted only when it differs from that person's latest one.
#[derive(Debug, Default, Clone)]
pub struct AttendanceLog {
    people: Vec<(String, Vec<Attendance>)>,
    present: std::collections::HashSet<String>,
    started: bool,
}

impl AttendanceLog {
    fn note(&mut self, a: Attendance) {
        match self.people.iter_mut().find(|(id, _)| *id == a.id) {
            Some((_, list)) => {
                if list.last().map(|l| l.action) != Some(a.action) {
                    list.push(a);
                }
            }
            None => self.people.push((a.id.clone(), vec![a])),
        }
    }

    /// The roster changed: `here` is everyone else in the meeting now
    /// (id, name). The first call notes them as "Joined before" and you
    /// (`me`) as joined; later calls note who joined and who left.
    pub fn update(&mut self, me: (&str, &str), here: &[(String, String)], at: jiff::ZonedDateTime) {
        let ids: std::collections::HashSet<String> = here.iter().map(|(i, _)| i.clone()).collect();
        if !self.started {
            self.started = true;
            for (id, name) in here {
                self.note(Attendance {
                    id: id.clone(),
                    name: name.clone(),
                    action: AttendanceAction::JoinedBefore,
                    at: at.clone(),
                });
            }
            self.note(Attendance {
                id: me.0.into(),
                name: me.1.into(),
                action: AttendanceAction::Joined,
                at: at.clone(),
            });
            self.present = ids;
            return;
        }
        for (id, name) in here {
            if !self.present.contains(id) {
                self.note(Attendance {
                    id: id.clone(),
                    name: name.clone(),
                    action: AttendanceAction::Joined,
                    at: at.clone(),
                });
            }
        }
        let gone: Vec<String> = self.present.difference(&ids).cloned().collect();
        for id in gone {
            let name = self
                .people
                .iter()
                .find(|(i, _)| *i == id)
                .and_then(|(_, l)| l.last())
                .map(|a| a.name.clone())
                .unwrap_or_default();
            self.note(Attendance {
                id,
                name,
                action: AttendanceAction::Left,
                at: at.clone(),
            });
        }
        self.present = ids;
    }

    /// You left the meeting.
    pub fn leave(&mut self, me: (&str, &str), at: jiff::ZonedDateTime) {
        if self.started {
            self.note(Attendance {
                id: me.0.into(),
                name: me.1.into(),
                action: AttendanceAction::Left,
                at,
            });
        }
    }

    /// The list as Teams writes it: "Full Name\tUser Action\tTimestamp",
    /// then a line per action. Timestamps read as Teams formats them for
    /// en-US (`11/8/26, 10:21:33 AM`).
    pub fn tsv(&self) -> String {
        let mut out = String::from("Full Name\tUser Action\tTimestamp\n");
        for (_, list) in &self.people {
            for a in list {
                out.push_str(&format!(
                    "{}\t{}\t{}\n",
                    safe_cell(&a.name),
                    a.action.label(),
                    crate::clock::format(&a.at, "%-m/%-d/%y, %-I:%M:%S %p")
                ));
            }
        }
        out
    }
}

/// Teams' guard against spreadsheet formulas: every tab-, CR- or
/// LF-separated piece starting with one of `=+-@|%"` gets a leading space.
fn safe_cell(s: &str) -> String {
    let mut s = s.to_string();
    for sep in ['\t', '\r', '\n'] {
        s = s
            .split(sep)
            .map(|p| {
                if p.starts_with(['=', '+', '-', '@', '|', '%', '"']) {
                    format!(" {p}")
                } else {
                    p.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(&sep.to_string());
    }
    s
}

/// The file's bytes: UTF-16LE with a byte-order mark, as Teams saves it.
pub fn utf16le_with_bom(text: &str) -> Vec<u8> {
    let mut out = vec![0xff, 0xfe];
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn reads_the_meeting_capability_in_either_form() {
        let v: Value = serde_json::from_str(
            r#"{"conversationResponse":{"meetingDetails":{"meetingCapability":{"lockMeeting":true,"attendeeRestrictions":3}}}}"#,
        )
        .unwrap();
        assert_eq!(
            meeting_capability(&v),
            Some(MeetingCapability {
                locked: true,
                attendee_restrictions: 3,
                ..Default::default()
            })
        );
        let v: Value = serde_json::from_str(
            r#"{"meetingDetails":{"meetingCapability":{"attendeeRestrictions":"DisableVideo"}}}"#,
        )
        .unwrap();
        assert_eq!(
            meeting_capability(&v),
            Some(MeetingCapability {
                locked: false,
                attendee_restrictions: RESTRICT_VIDEO,
                ..Default::default()
            })
        );
        assert_eq!(
            meeting_capability(&serde_json::json!({"meetingDetails":{}})),
            None
        );
        let v = serde_json::json!({"meetingDetails":{"meetingCapability":{"copilotMode":"EnabledWithTranscript","groupCopilotDetails":{"enabled":true}}}});
        let c = meeting_capability(&v).unwrap();
        assert!(c.copilot && c.facilitator);
        let v =
            serde_json::json!({"meetingDetails":{"meetingCapability":{"copilotMode":"Disabled"}}});
        assert!(!meeting_capability(&v).unwrap().copilot);
    }

    #[test]
    fn a_partial_update_keeps_hide_attendee_names() {
        let masked = MeetingCapability {
            mask_identities: true,
            ..Default::default()
        };
        // Facilitator's update names only its own keys: the masking stays.
        let partial = serde_json::json!({"conversationUpdate": {"meetingDetails": {"meetingCapability": {"groupCopilotDetails": {"enabled": true}}}}});
        let c = meeting_capability_after(&partial, &masked).unwrap();
        assert!(c.mask_identities && c.facilitator);
        // An update that names it sets it, off too.
        let off = serde_json::json!({"meetingDetails": {"meetingCapability": {"maskIdentitiesForRole": null}}});
        assert!(
            !meeting_capability_after(&off, &masked)
                .unwrap()
                .mask_identities
        );
        let on = serde_json::json!({"meetingDetails": {"meetingCapability": {"maskIdentitiesForRole": "Attendee"}}});
        assert!(
            meeting_capability_after(&on, &MeetingCapability::default())
                .unwrap()
                .mask_identities
        );
        // And a meeting that never named it isn't masked.
        assert!(
            !meeting_capability_after(&partial, &MeetingCapability::default())
                .unwrap()
                .mask_identities
        );
        // Presenter limits and Allow reactions are kept the same way.
        let limited = MeetingCapability {
            presenter_capabilities_reduced: true,
            reactions: Some(true),
            ..Default::default()
        };
        let c = meeting_capability_after(&partial, &limited).unwrap();
        assert!(c.presenter_capabilities_reduced);
        assert_eq!(c.reactions, Some(true));
        let named = serde_json::json!({"meetingDetails": {"meetingCapability": {"isPresenterCapabilitiesReduced": false, "allowTeamsMeetingReactions": false}}});
        let c = meeting_capability_after(&named, &limited).unwrap();
        assert!(!c.presenter_capabilities_reduced);
        assert_eq!(c.reactions, Some(false));
        // A teams.live.com meeting stays one through an update with no
        // join URL (its reactions default follows it).
        let live = MeetingCapability {
            live_meeting: true,
            ..Default::default()
        };
        assert!(
            meeting_capability_after(&partial, &live)
                .unwrap()
                .live_meeting
        );
    }

    #[test]
    fn facilitator_for_the_timer() {
        let on = MeetingCapability {
            facilitator: true,
            ..Default::default()
        };
        assert!(facilitator_on(&on, false, true));
        assert!(!facilitator_on(&on, true, true));
        assert!(facilitator_on(&on, true, false));
        assert!(!facilitator_on(&MeetingCapability::default(), false, false));
        let cap = meeting_capability(&serde_json::json!({"conversationUpdate": {"meetingDetails": {"meetingCapability": {"groupCopilotDetails": {"enabled": false}}}}})).unwrap();
        assert!(!facilitator_on(&cap, false, false));
        assert!(is_meet_now(
            &serde_json::json!({"meetingDetails": {"meetingType": "MeetNow"}})
        ));
        assert!(!is_meet_now(
            &serde_json::json!({"meetingDetails": {"meetingType": "Scheduled"}})
        ));
    }

    #[test]
    fn the_pre_join_alert_follows_screen_capture_then_the_watermark() {
        let cap = |c: serde_json::Value| {
            meeting_capability(&serde_json::json!({ "meetingDetails": { "meetingCapability": c } }))
                .unwrap()
        };
        assert_eq!(prejoin_alert(&cap(serde_json::json!({})), false), None);
        let wm = cap(
            serde_json::json!({ "waterMarkCapability": { "enabledForVideo": false, "enabledForVbss": true } }),
        );
        assert!(wm.watermark);
        assert_eq!(prejoin_alert(&wm, false), Some("watermarkUnsupported"));
        assert_eq!(prejoin_alert(&wm, true), Some("watermarkAnonymous"));
        let psc = cap(
            serde_json::json!({ "preventScreenCapture": true, "waterMarkCapability": { "enabledForVideo": true } }),
        );
        assert_eq!(
            prejoin_alert(&psc, false),
            Some("preventScreenCaptureAudioOnly")
        );
        assert!(cap(serde_json::json!({ "enableParticipantRenaming": true })).participant_renaming);
        // TASK-0642: reactions, the presenter limits and hidden attendee
        // names, each absent as Teams 26304 reads it. Reactions: see
        // reactions_allowed (527114 allowMeetingReactions, `!!i` for a work
        // account). isPresenterCapabilitiesReduced: 879019's
        // `meetingCapability?.isPresenterCapabilitiesReduced&&meetingRole===Presenter`.
        // maskIdentitiesForRole: 855466's isMeetingAnonymized,
        // `!!e?.meetingDetails?.meetingCapability?.maskIdentitiesForRole`.
        // All three absent: off.
        let none = cap(serde_json::json!({}));
        assert_eq!(
            (
                none.reactions_allowed(false),
                none.presenter_capabilities_reduced,
                none.mask_identities
            ),
            (false, false, false)
        );
        let on = cap(serde_json::json!({ "allowTeamsMeetingReactions": true }));
        assert!(on.reactions_allowed(false));
        // A personal account in a teams.live.com meeting: on unless it
        // says false (`i!==!1`); in any other meeting, as a work account.
        let live = |c: serde_json::Value| {
            meeting_capability(&serde_json::json!({ "meetingDetails": {
                "joinUrl": "https://teams.live.com/meet/9300000000000?p=x", "meetingCapability": c } }))
            .unwrap()
        };
        assert!(live(serde_json::json!({})).live_meeting);
        assert!(live(serde_json::json!({})).reactions_allowed(true));
        assert!(
            !live(serde_json::json!({ "allowTeamsMeetingReactions": false }))
                .reactions_allowed(true)
        );
        assert!(!live(serde_json::json!({})).reactions_allowed(false));
        assert!(!none.live_meeting);
        assert!(!none.reactions_allowed(true));
        let set = cap(serde_json::json!({ "allowTeamsMeetingReactions": false,
            "isPresenterCapabilitiesReduced": true, "maskIdentitiesForRole": true }));
        assert_eq!(
            (
                set.reactions,
                set.presenter_capabilities_reduced,
                set.mask_identities
            ),
            (Some(false), true, true)
        );
        assert!(!set.reactions_allowed(false));
        // Truth as JavaScript's (`!!`): a role list or name counts too.
        assert!(cap(serde_json::json!({ "maskIdentitiesForRole": "Attendee" })).mask_identities);
        assert!(cap(serde_json::json!({ "maskIdentitiesForRole": ["attendee"] })).mask_identities);
        assert!(!cap(serde_json::json!({ "maskIdentitiesForRole": "" })).mask_identities);
        assert!(!cap(serde_json::json!({ "maskIdentitiesForRole": null })).mask_identities);
        assert!(
            !cap(serde_json::json!({ "isPresenterCapabilitiesReduced": 0 }))
                .presenter_capabilities_reduced
        );
    }

    #[test]
    fn ai_indicator_meetings() {
        let m = |d: Value| shows_ai_indicator(&serde_json::json!({ "meetingDetails": d }));
        assert!(m(
            serde_json::json!({"meetingType":"Scheduled","isPrivateMeeting":true,"iCalUid":"040000008200E0"})
        ));
        // As the conversation service sends it (no isPrivateMeeting).
        assert!(m(
            serde_json::json!({"meetingType":"Scheduled","isChannelMeeting":false,"iCalUid":"040000008200E0"})
        ));
        assert!(!m(
            serde_json::json!({"meetingType":"Scheduled","isPrivateMeeting":false,"iCalUid":"x"})
        ));
        assert!(m(serde_json::json!({"meetingType":"MeetNow"})));
        assert!(!m(
            serde_json::json!({"meetingType":"MeetNow","isChannelMeeting":true})
        ));
        assert!(!m(
            serde_json::json!({"meetingType":"Scheduled","isChannelMeeting":true,"isPrivateMeeting":false,"iCalUid":"x"})
        ));
        assert!(!m(serde_json::json!({"meetingType":"Adhoc"})));
        assert!(!m(
            serde_json::json!({"meetingType":"Scheduled","isPrivateMeeting":true,"iCalUid":""})
        ));
        assert!(!m(
            serde_json::json!({"meetingType":"Scheduled","isPrivateMeeting":true,"iCalUid":"x","meetingCapability":{"meetingEndToEndEncryptionEnabled":true}})
        ));
        assert!(!shows_ai_indicator(&serde_json::json!({})));
    }

    #[test]
    fn builds_teams_bodies() {
        let me = serde_json::json!({"id":"8:orgid:a","displayName":"A","endpointId":"e","participantId":"p","languageId":"en-US","extra":1});
        let b = settings_body(&me, serde_json::json!({"lockMeeting": true}), 4);
        assert_eq!(b["meetingSettings"]["lockMeeting"], true);
        assert_eq!(b["sequenceNumber"], 4);
        assert_eq!(b["from"]["participantId"], "p");
        assert!(b["from"].get("extra").is_none());
        let r = remove_state_for_everyone_body(&me, "raiseHands", 5);
        assert_eq!(r["scope"], "all");
        assert_eq!(r["stateType"], "raiseHands");
        assert!(r.get("stateIds").is_none());
    }

    #[test]
    fn attendance_list_as_teams_writes_it() {
        let t = |s| {
            crate::clock::local_single(jiff::civil::datetime(2026, 11, 8, 10, 21, s, 0)).unwrap()
        };
        let mut log = AttendanceLog::default();
        let g1 = ("8:guest:1".to_string(), "OST Guest 1".to_string());
        let g2 = ("8:guest:2".to_string(), "=Guest 2".to_string());
        log.update(
            ("8:orgid:me", "OST Test 1"),
            std::slice::from_ref(&g1),
            t(1),
        );
        log.update(
            ("8:orgid:me", "OST Test 1"),
            std::slice::from_ref(&g1),
            t(2),
        );
        log.update(
            ("8:orgid:me", "OST Test 1"),
            &[g1.clone(), g2.clone()],
            t(3),
        );
        log.update(
            ("8:orgid:me", "OST Test 1"),
            std::slice::from_ref(&g2),
            t(4),
        );
        log.leave(("8:orgid:me", "OST Test 1"), t(5));
        assert_eq!(
            log.tsv(),
            "Full Name\tUser Action\tTimestamp\n\
             OST Guest 1\tJoined before\t11/8/26, 10:21:01 AM\n\
             OST Guest 1\tLeft\t11/8/26, 10:21:04 AM\n\
             OST Test 1\tJoined\t11/8/26, 10:21:01 AM\n\
             OST Test 1\tLeft\t11/8/26, 10:21:05 AM\n \
             =Guest 2\tJoined\t11/8/26, 10:21:03 AM\n"
        );
        assert_eq!(&utf16le_with_bom("Fu")[..], &[0xff, 0xfe, b'F', 0, b'u', 0]);
    }
}
