// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Meeting rosters: the `conversation/rosterUpdate` callbacks the
//! conversation service sends while you're in a group call or meeting.
//! Each update is a delta of participants by MRI; a participant whose
//! `state` is no longer `active` has left.

use serde::Serialize;

/// Every endpoint is in the lobby, none in the call (`modalityJoined`
/// "Lobby"): the person waits in the meeting's lobby.
fn lobby_only(p: &serde_json::Value) -> bool {
    let eps: Vec<&serde_json::Value> = p
        .get("endpoints")
        .and_then(|e| e.as_object())
        .map(|e| e.values().collect())
        .unwrap_or_default();
    !eps.is_empty()
        && eps
            .iter()
            .all(|ep| ep.get("call").is_none() && ep.get("lobby").is_some())
}

/// A participant's Sign language mode state (527114 SignerMixin): the
/// first published "dhhSigner" or "signLanguageInterpreter" state, with its
/// content as JSON (a person is never both).
pub fn sign_state(p: &serde_json::Value) -> Option<(String, String)> {
    p.get("publishedStates")?.as_array()?.iter().find_map(|s| {
        let t = s.get("stateType")?.as_str()?;
        (t == "dhhSigner" || t == "signLanguageInterpreter").then(|| {
            let c = match s.get("content") {
                Some(serde_json::Value::String(c)) => c.clone(),
                Some(c) => c.to_string(),
                None => "{}".to_string(),
            };
            (t.to_string(), c)
        })
    })
}

/// One person in the meeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Participant {
    /// `8:orgid:<oid>` for people in a tenant.
    pub id: String,
    pub name: String,
    /// The roster itself names them (Teams' participant displayName); the
    /// test call's Echo bot is named from its profile instead, and Teams'
    /// Announce active speaker calls it "Unknown".
    pub roster_named: bool,
    /// Teams' meeting role: "organizer", "presenter", "attendee"… (may be empty).
    pub role: String,
    /// A language interpreter (`advancedMeetingRole` "interpreter", Teams'
    /// interpretationDetails.isInterpreter): listed under Interpreters.
    pub interpreter: bool,
    /// Their display name override's sequence number, once they renamed
    /// themselves (Teams sends its own back when it renames again).
    pub rename_seq: Option<u64>,
    /// Their real name when the meeting hides attendee names (Teams'
    /// `details.nonMaskedDisplayName`, which organizers and presenters
    /// get): shown as "Attendee (name)" (TASK-0642).
    pub unmasked_name: Option<String>,
    /// The service hid their identity (`isIdentityMasked`, on them or
    /// their details): with the meeting's maskIdentitiesForRole, Teams
    /// names them "Attendee" whatever their role (170402's
    /// `dt(mask,…,self&&attendee,callParticipant.isIdentityMasked)`).
    pub identity_masked: bool,
    /// Still in the meeting.
    pub active: bool,
    /// Waiting in the meeting's lobby: every endpoint is in the lobby
    /// modality (Teams' remote participant state InLobby, which its People
    /// pane's "Waiting in lobby" lists).
    pub in_lobby: bool,
    /// Muted by the meeting (server mute) on every endpoint.
    pub server_muted: bool,
    /// How many of their devices are in the call (endpoints with a call):
    /// with more than one of yours, Teams offers "Leave on all my devices".
    pub devices: usize,
    /// Muted, as Teams shows it: no endpoint has an audio stream that is
    /// neither server-muted nor muted by its owner (`endpointState.state.
    /// isMuted`).
    pub muted: bool,
    /// Their audio is inactive: they put the call on hold (Teams' Hold
    /// moves the held side to a music bot and makes the holder inactive).
    pub on_hold: bool,
    /// Their raised hand's state id (Teams' "raiseHands" published state).
    pub hand: Option<String>,
    /// That state's `typeRank`: the service's order of raised hands, which
    /// Teams numbers them by (lowest first; its raiseHandsRank).
    pub hand_rank: Option<i64>,
    /// That state's skin tone (its `content.skinTone`, 0..=5): Teams draws
    /// their hand in it.
    pub hand_tone: u8,
    /// Their network strength as their client publishes it (Teams'
    /// `clientMediaUfd` state, content `{type: 78 NetworkStatusIndicator,
    /// value}`): 0 unknown, 1 good, 2 poor, 3 bad (Teams' QualityLevel);
    /// Teams draws their bars on their tile while it's poor or bad
    /// (TASK-0646).
    pub network: u8,
    /// The update carried published states (on the participant or an
    /// endpoint); one that only names someone keeps their network level.
    #[serde(skip)]
    pub states_known: bool,
    /// Their spotlight's state id (Teams' "spotlight" published state):
    /// spotlighted for everyone.
    pub spotlight: Option<String>,
    /// Their own mic and camera restrictions as an attendee: the published
    /// states of [`RESTRICTION_STATES`] on them, type to state id (Teams'
    /// restrictedParticipants / unrestrictedParticipants).
    pub restrictions: std::collections::BTreeMap<String, String>,
    /// Their presenter mode while they present (Teams' "weatherPerson"
    /// published state): its content, the layout JSON (`{mode, x, y,
    /// width, height, zOrder, background?}`).
    pub weather_person: Option<String>,
    /// Their sign language role in Sign language mode (Teams' published
    /// "dhhSigner" or "signLanguageInterpreter" state), and its content
    /// (a signer's `{interpreterIds, showSignerIdentificationToOthers}`).
    pub sign_role: Option<String>,
    pub sign_content: Option<String>,
    /// An anonymous guest (Teams shows its Unverified trust icon).
    pub guest: bool,
    /// A Teams Rooms device: an endpoint with `deviceType: "room"` (Teams'
    /// participant deviceType Room).
    pub room: bool,
    /// The Teams Room they joined in (an endpoint's
    /// `endpointMetadata.meetingRoom.mri`, which the laptop that added a
    /// nearby room publishes): Teams' mappedToMeetingRoom, which nests them
    /// under the room in People and makes them in-room attendees.
    pub meeting_room: Option<String>,
    /// A guest Teams' join shield flagged as a bot (Teams keeps the app
    /// avatar for them).
    pub suspected: bool,
    /// Their camera's stream (`main-video` sourceId) while it sends: what
    /// a meeting's source requests name.
    pub video_source: Option<i64>,
    /// Their audio stream's sourceId (dominant speaker updates name it).
    pub audio_source: Option<i64>,
    /// Their shared screen's stream (`applicationsharing-video` sourceId)
    /// while they present.
    pub share_source: Option<i64>,
    /// Their endpoints' data streams (`data` sourceIds): whose real-time
    /// text a data channel message is.
    #[serde(skip)]
    pub data_sources: Vec<i64>,
    /// The data stream of the endpoint that shares its screen: where give
    /// / take control's messages go.
    pub share_data_source: Option<i64>,
    /// The content-sharing sessions they present (Whiteboard, PowerPoint
    /// Live, Excel Live, Annotate): each endpoint's
    /// `contentSharing.sessionInformation`, as JSON
    /// (content_sharing::session_from_roster).
    pub content_sessions: Vec<String>,
    /// The update listed their endpoints' streams; one that didn't (Teams'
    /// first update after joining names people only) leaves the
    /// stream-derived fields as they were.
    #[serde(skip)]
    pub streams_known: bool,
    /// The endpoint in the call (the first with a call modality, else the
    /// first) and its participant id: what a production layout names
    /// (Teams' layout participant {id, participantId, endpointId, modality}).
    pub endpoint_id: String,
    pub participant_id: String,
}

/// The meeting's call recorder (transcription and recording).
pub const CALL_RECORDER_MRI: &str = "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5";

/// The roster marks this participant hidden (Teams leaves them out of the
/// People pane and the stage). Only a bot (an application, `28:`) can be
/// hidden: the flags below come from the participant's own endpoint
/// metadata and details, so a person's client could otherwise set them and
/// sit in a meeting unseen. Teams 26304 checks visibility only for bots
/// too (its `enableParticipantVisibilityCheckOnlyForBots`; TASK-0501).
fn is_hidden(mri: &str, p: &serde_json::Value) -> bool {
    // The call recorder is always hidden; not every update repeats its
    // endpoint's flag, which Teams keeps from an earlier one.
    if mri.eq_ignore_ascii_case(CALL_RECORDER_MRI) || is_blacklisted_bot(mri) {
        return true;
    }
    if !mri.starts_with("28:") {
        return false;
    }
    p.pointer("/details/hidden").and_then(|h| h.as_bool()) == Some(true)
        || p.get("endpoints").and_then(|e| e.as_object()).is_some_and(|eps| {
            eps.values().any(|ep| {
                ep.pointer("/endpointMetadata/__platform/ui/hidden").and_then(|h| h.as_bool()) == Some(true)
                    // Teams' streaming-bot filter: the bot's endpoint
                    // metadata names it a hidden participant.
                    || ep.pointer("/endpointMetadata/botData/hiddenParticipant").and_then(|h| h.as_bool()) == Some(true)
            })
        })
}

/// Teams' `blacklistedBots` (its prod configuration's default, read
/// 2026-11-18): service bots Teams leaves out of the stage and People, such
/// as the call recorder and a town hall's composition service
/// (`28:e32c9418-…`, "s04-prdnoamcompsvc", which streams the event to its
/// attendees). Teams' useFilterBlacklistedBots compares MRIs exactly.
pub const BLACKLISTED_BOTS: [&str; 64] = [
    "28:5f2511f1-6da9-41d9-80d9-af7da23a2c27",
    "28:accb0009-8d12-4cfe-969c-39b204e3ed0c",
    "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5",
    "28:4b25d9f8-18f5-4d09-a582-cd0a28f63181",
    "28:07331c9d-bd9a-4d00-bb00-9dcacd105691",
    "28:123425f9-0c72-4bd8-8814-7cb6b02dfc3f",
    "28:4be36d18-a394-4f94-ad18-fb20df412d7a",
    "28:4c072661-d231-483f-b32c-2d305791d32d",
    "28:e8f1f4bd-f39c-479f-8885-a69ded583534",
    "28:ae05be75-6c5a-47c0-97b8-8c84fd83880d",
    "28:0a18c351-466c-4293-87eb-7b08a096b0a1",
    "28:4c1a6ff1-c702-4652-9991-e0b36d310d19",
    "28:b1902c3e-b9f7-4650-9b23-5772bd429747",
    "28:a8011016-05a6-4f6e-b2b3-26543cf329a0",
    "4:*13",
    "28:f4693563-c70b-4e4d-bda6-01792aa21440",
    "28:e32c9418-a835-4eb1-bfb9-733fa74dd6e8",
    "28:cebb622a-9099-475d-9f85-0413cf0b19c7",
    "28:38b34208-9db4-425d-91e5-6f201eeaef40",
    "28:a53eec89-0b8a-4f98-9c56-8e99ce1c58a3",
    "28:3d59cb08-f597-4e49-9add-a05f9735152b",
    "28:8cf0f6d9-65dc-464b-a2cb-8f66a9767358",
    "28:b102ccd8-1925-448b-90a7-b083aba25074",
    "28:556b15e7-452c-4773-b728-6313eaa47b77",
    "28:494c14c2-d8bb-41e7-b463-4dd17c3fda60",
    "28:dod-global:494c14c2-d8bb-41e7-b463-4dd17c3fda60",
    "28:9fe5a0d5-c286-41f1-a014-67c755902881",
    "28:gcch-global:9fe5a0d5-c286-41f1-a014-67c755902881",
    "28:b5738585-9037-4ebd-8c03-d9a8bdbb537d",
    "28:gcch-global:b5738585-9037-4ebd-8c03-d9a8bdbb537d",
    "28:e9989ac1-1203-4f1e-a716-07abc621a240",
    "28:dod-global:e9989ac1-1203-4f1e-a716-07abc621a240",
    "28:c733a6ab-69c4-4b1d-b660-60048c4dce2f",
    "28:56aa0a8f-4cd3-446b-8146-0023476a5ff2",
    "28:bf9a6ad5-ccd4-4c41-ba31-87e67b045a9a",
    "28:0235a40d-f7c9-4028-a32b-13a50dd6e2fa",
    "28:dod-global:bf9a6ad5-ccd4-4c41-ba31-87e67b045a9a",
    "28:gcch-global:0235a40d-f7c9-4028-a32b-13a50dd6e2fa",
    "28:729cc3ee-79fa-4b21-8601-8b45e143623f",
    "28:badb39bd-1bdd-4a66-86de-2246b27cd138",
    "28:bleu-global:729cc3ee-79fa-4b21-8601-8b45e143623f",
    "28:delos-global:badb39bd-1bdd-4a66-86de-2246b27cd138",
    "28:fr-global:9d2127a4-a920-42c8-8be7-c5e3285f9188",
    "28:de-global:9d2127a4-a920-42c8-8be7-c5e3285f9188",
    "28:6b45c5b6-1c34-47c0-8980-11e98d47d23f",
    "28:c78e4215-e66c-4a70-8964-74992656de25",
    "28:8133db4c-c049-4346-9edd-273f164a9227",
    "28:dod-global:0468c4cf-7b80-4846-ab60-332bd6a9c47f",
    "28:dod-global:95939add-a568-4c86-89b1-0ae3cdbdeeee",
    "28:gcch-global:523206b9-49f4-4051-b9d3-07db3242884b",
    "28:gcch-global:3d00fc8a-a067-49a2-9ae7-4d214f9422a6",
    "28:gal-global:5f950626-8b3f-41ef-bb7e-3af032f46ee7",
    "28:gal-global:c8637bd1-81d1-4f05-b3da-08c30cdc6284",
    "28:ag08-global:9b96c71e-f4d4-4b03-b307-93f4171e17bd",
    "28:ag09-global:018434e7-ea81-43aa-b947-2cba6462f332",
    "28:30f2ee85-68d2-40a0-9fcd-3e4a759c8c34",
    "28:b8cd536a-fe8e-4088-a5b8-e298cc3f2577",
    "28:bfa8d8c3-fa5e-4ee9-88f5-ffce728a797c",
    "28:4062df8b-5499-49a2-abe0-29ad866b2c04",
    "28:gcch-global:56aa0a8f-4cd3-446b-8146-0023476a5ff2",
    "28:dod-global:56aa0a8f-4cd3-446b-8146-0023476a5ff2",
    "28:ag08-global:c8637bd1-81d1-4f05-b3da-08c30cdc6284",
    "28:ag09-global:c8637bd1-81d1-4f05-b3da-08c30cdc6284",
    "28:d123a3e6-7f0a-4bbd-91f2-6d0ad1707297",
];

/// Whether Teams hides this participant as a blacklisted bot (ECS
/// `Calling.blacklistedBots` when it sets one, else Teams' default list).
pub fn is_blacklisted_bot(mri: &str) -> bool {
    match crate::api::ecs::setting("Calling", "blacklistedBots").and_then(|v| v.as_array().cloned())
    {
        Some(list) if !list.is_empty() => list.iter().any(|b| b.as_str() == Some(mri)),
        _ => BLACKLISTED_BOTS.contains(&mri),
    }
}

/// The sourceId of an endpoint stream labelled `label`, when it sends.
fn sending_source(streams: &[&serde_json::Value], label: &str) -> Option<i64> {
    streams
        .iter()
        .filter(|m| m.get("label").and_then(|l| l.as_str()) == Some(label))
        .find(|m| {
            matches!(
                m.get("direction").and_then(|d| d.as_str()),
                Some("sendrecv" | "sendonly")
            )
        })
        .and_then(|m| m.get("sourceId")?.as_i64())
}

/// The participants a roster update changes, or `None` for other events.
/// `json` is a call event as published on the event hub
/// (`{"callAgentPath": "conversation/rosterUpdate/", "body": {…}}`).
pub fn roster_delta(json: &str) -> Option<Vec<Participant>> {
    delta_on(json, "conversation/rosterUpdate")
}

/// The same, for a call we only watch (OST's `subscription/rosterUpdate/`
/// callback, kept apart from the call we're in).
pub fn subscription_roster_delta(json: &str) -> Option<Vec<Participant>> {
    delta_on(json, "subscription/rosterUpdate")
}

/// Teams' NetworkStatusIndicator quality event type.
const NETWORK_STATUS_INDICATOR: u64 = 78;

/// A participant's network strength from their `clientMediaUfd` published
/// states, on the participant or on any of their endpoints (Teams'
/// extractEndpointQuality: the worst one); 0 when none says.
pub fn network_of(p: &serde_json::Value) -> u8 {
    let states = |v: Option<&serde_json::Value>| -> Vec<serde_json::Value> {
        v.and_then(|s| s.as_array()).cloned().unwrap_or_default()
    };
    let mut all = states(p.get("publishedStates"));
    if let Some(eps) = p.get("endpoints").and_then(|e| e.as_object()) {
        for ep in eps.values() {
            all.extend(states(ep.get("publishedStates")));
        }
    }
    if let Some(eps) = p.get("endpointDetails").and_then(|e| e.as_array()) {
        for ep in eps {
            all.extend(states(ep.get("publishedStates")));
        }
    }
    all.iter()
        .filter(|s| s.get("stateType").and_then(|t| t.as_str()) == Some(NETWORK_STATE))
        .filter_map(|s| {
            let c = s.get("content")?;
            // (The content is JSON, sent as a string.)
            let c = match c {
                serde_json::Value::String(t) => {
                    serde_json::from_str::<serde_json::Value>(t).ok()?
                }
                other => other.clone(),
            };
            (c.get("type")?.as_u64()? == NETWORK_STATUS_INDICATOR)
                .then(|| c.get("value")?.as_u64())?
        })
        .max()
        .map_or(0, |v| v.min(3) as u8)
}

/// Whether a participant's update carries their endpoints' published
/// states (where clients publish their network level). Participant-level
/// states alone (a raised hand) say nothing about it.
pub fn states_present(p: &serde_json::Value) -> bool {
    p.get("endpoints")
        .and_then(|e| e.as_object())
        .is_some_and(|eps| eps.values().any(|ep| ep.get("publishedStates").is_some()))
        || p.get("endpointDetails")
            .and_then(|e| e.as_array())
            .is_some_and(|eps| eps.iter().any(|ep| ep.get("publishedStates").is_some()))
}

/// Teams' published state type for a client's media diagnostics.
pub const NETWORK_STATE: &str = "clientMediaUfd";

/// A roster participant's "raiseHands" published state.
fn hand_state(p: &serde_json::Value) -> Option<&serde_json::Value> {
    p.get("publishedStates")?
        .as_array()?
        .iter()
        .find(|s| s.get("stateType").and_then(|t| t.as_str()) == Some("raiseHands"))
}

fn delta_on(json: &str, prefix: &str) -> Option<Vec<Participant>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = v.get("callAgentPath")?.as_str()?;
    if !path.starts_with(prefix) {
        return None;
    }
    let participants = v.pointer("/body/participants")?.as_object()?;
    tracing::debug!(target: "teams_cli::calling::roster", "rosterUpdate {}", json);
    Some(
        participants
            .iter()
            // Service bots (28:…, such as Hold's music) aren't people, nor
            // is anyone the service marks hidden (the call recorder:
            // `details.hidden`, or its endpoint's `__platform.ui.hidden`).
            .filter(|(mri, p)| {
                !(mri.starts_with("28:")
                    && !mri.eq_ignore_ascii_case(super::signaling::ECHO_BOT_MRI)
                    && p.pointer("/details/displayName")
                        .and_then(|n| n.as_str())
                        .is_none_or(str::is_empty)
                    || is_hidden(mri, p))
            })
            .map(|(mri, p)| {
                let s = |ptr: &str| p.pointer(ptr).and_then(|x| x.as_str()).unwrap_or_default();
                let all_streams: Vec<&serde_json::Value> = p
                    .get("endpoints")
                    .and_then(|e| e.as_object())
                    .into_iter()
                    .flat_map(|e| e.values())
                    .filter_map(|ep| ep.pointer("/call/mediaStreams")?.as_array())
                    .flatten()
                    .collect();
                let streams: Vec<&serde_json::Value> = p
                    .get("endpoints")
                    .and_then(|e| e.as_object())
                    .into_iter()
                    .flat_map(|e| e.values())
                    .filter_map(|ep| ep.pointer("/call/mediaStreams")?.as_array())
                    .flatten()
                    .filter(|m| m.get("type").and_then(|t| t.as_str()) == Some("audio"))
                    .collect();
                // Teams' rule (calling-pluginless): someone is unmuted when an
                // endpoint's first audio stream isn't server-muted and the
                // endpoint itself isn't muted.
                let muted = !p
                    .get("endpoints")
                    .and_then(|e| e.as_object())
                    .into_iter()
                    .flat_map(|e| e.values())
                    .filter(|ep| ep.get("call").is_some())
                    .any(|ep| {
                        let audio = ep
                            .pointer("/call/mediaStreams")
                            .and_then(|m| m.as_array())
                            .into_iter()
                            .flatten()
                            .find(|m| m.get("type").and_then(|t| t.as_str()) == Some("audio"));
                        let server = audio
                            .and_then(|a| a.get("serverMuted"))
                            .and_then(|b| b.as_bool())
                            .unwrap_or(false);
                        let own = ep
                            .pointer("/endpointState/state/isMuted")
                            .and_then(|b| b.as_bool())
                            .unwrap_or(false);
                        !server && !own
                    });
                Participant {
                    id: mri.to_ascii_lowercase(),
                    roster_named: !s("/details/displayName").is_empty(),
                    // The test call's Echo bot is named in its profile
                    // ("Echo"), not always in the roster.
                    // The name they gave themselves for the meeting (Teams'
                    // Edit display name: their propertyBag's
                    // displayNameOverride), which Teams shows instead.
                    name: Some(s(
                        "/propertyBag/displayNameOverride/value/displayNameOverrideValue",
                    ))
                    .filter(|n| !n.trim().is_empty())
                    .map(str::to_string)
                    .or_else(|| phone_roster_name(mri, s("/details/displayName")))
                    .unwrap_or_else(|| {
                        Some(s("/details/displayName"))
                            .filter(|n| !n.is_empty())
                            .or_else(|| {
                                mri.eq_ignore_ascii_case(super::signaling::ECHO_BOT_MRI)
                                    .then_some("Echo")
                            })
                            .unwrap_or_default()
                            .to_string()
                    }),
                    role: [s("/meetingRole"), s("/advancedMeetingRole")]
                        .into_iter()
                        .find(|r| !r.is_empty())
                        .unwrap_or_default()
                        .to_string(),
                    interpreter: s("/advancedMeetingRole").eq_ignore_ascii_case("interpreter"),
                    rename_seq: p
                        .pointer("/propertyBag/displayNameOverride/sequenceNumber")
                        .and_then(|n| n.as_u64()),
                    unmasked_name: Some(s("/details/nonMaskedDisplayName"))
                        .filter(|n| !n.is_empty())
                        .or_else(|| Some(s("/nonMaskedDisplayName")).filter(|n| !n.is_empty()))
                        .map(str::to_string),
                    identity_masked: ["/isIdentityMasked", "/details/isIdentityMasked"]
                        .iter()
                        .any(|k| p.pointer(k).and_then(|v| v.as_bool()) == Some(true)),
                    // Someone waiting in the lobby (endpoints only in the
                    // lobby modality) isn't in the meeting yet.
                    active: s("/state") == "active" && !lobby_only(p),
                    in_lobby: s("/state") == "active" && lobby_only(p),
                    server_muted: !streams.is_empty()
                        && streams
                            .iter()
                            .all(|m| m.get("serverMuted").and_then(|b| b.as_bool()) == Some(true)),
                    muted,
                    devices: p
                        .get("endpoints")
                        .and_then(|e| e.as_object())
                        .map_or(0, |e| {
                            e.values().filter(|ep| ep.get("call").is_some()).count()
                        }),
                    hand: hand_state(p).map(|s| {
                        s.get("stateId")
                            .and_then(|i| i.as_str())
                            .unwrap_or("raised")
                            .to_string()
                    }),
                    hand_rank: hand_state(p).and_then(|s| s.get("typeRank")?.as_i64()),
                    network: network_of(p),
                    states_known: states_present(p) || network_of(p) > 0,
                    hand_tone: hand_state(p)
                        .and_then(|s| s.pointer("/content/skinTone")?.as_u64())
                        .map_or(0, |t| t.min(5) as u8),
                    spotlight: p
                        .get("publishedStates")
                        .and_then(|s| s.as_array())
                        .into_iter()
                        .flatten()
                        .find(|s| s.get("stateType").and_then(|t| t.as_str()) == Some("spotlight"))
                        .map(|s| {
                            s.get("stateId")
                                .and_then(|i| i.as_str())
                                .unwrap_or("spotlight")
                                .to_string()
                        }),
                    restrictions: p
                        .get("publishedStates")
                        .and_then(|s| s.as_array())
                        .into_iter()
                        .flatten()
                        .filter_map(|s| {
                            let t = s.get("stateType")?.as_str()?;
                            RESTRICTION_STATES.contains(&t).then(|| {
                                let id = s.get("stateId").and_then(|i| i.as_str()).unwrap_or(t);
                                (t.to_string(), id.to_string())
                            })
                        })
                        .collect(),
                    weather_person: p
                        .get("publishedStates")
                        .and_then(|s| s.as_array())
                        .into_iter()
                        .flatten()
                        .find(|s| {
                            s.get("stateType").and_then(|t| t.as_str()) == Some("weatherPerson")
                        })
                        .map(|s| match s.get("content") {
                            Some(serde_json::Value::String(c)) => c.clone(),
                            Some(c) => c.to_string(),
                            None => "{}".to_string(),
                        }),
                    sign_role: sign_state(p).map(|(t, _)| t),
                    sign_content: sign_state(p).map(|(_, c)| c),
                    share_data_source: p
                        .get("endpoints")
                        .and_then(|e| e.as_object())
                        .into_iter()
                        .flat_map(|e| e.values())
                        .filter_map(|ep| ep.pointer("/call/mediaStreams")?.as_array())
                        .find(|ms| {
                            sending_source(
                                &ms.iter().collect::<Vec<_>>(),
                                "applicationsharing-video",
                            )
                            .is_some()
                        })
                        .and_then(|ms| {
                            ms.iter()
                                .find(|m| m.get("type").and_then(|t| t.as_str()) == Some("data"))
                                .and_then(|m| m.get("sourceId")?.as_i64())
                        }),
                    content_sessions: {
                        log_sharer_attributes(mri, p);
                        super::content_sharing::presenter_sessions(p)
                    },
                    on_hold: !streams.is_empty()
                        && streams.iter().all(|m| {
                            m.get("direction").and_then(|d| d.as_str()) == Some("inactive")
                        }),
                    guest: mri.starts_with("8:teamsvisitor:"),
                    room: p
                        .get("endpoints")
                        .and_then(|e| e.as_object())
                        .is_some_and(|eps| {
                            eps.values().any(|ep| {
                                ep.get("deviceType").and_then(|d| d.as_str())
                                    == Some(super::room_mode::ROOM_DEVICE_TYPE)
                            })
                        }),
                    meeting_room: meeting_room_of(p),
                    suspected: mri.starts_with("8:teamsvisitor:")
                        && p.pointer("/details/propertyBag/participantScreening/value/isBot")
                            .and_then(|b| b.as_bool())
                            == Some(true),
                    streams_known: p
                        .get("endpoints")
                        .is_some_and(|e| e.as_object().is_some_and(|o| !o.is_empty())),
                    video_source: sending_source(&all_streams, "main-video"),
                    share_source: sending_source(&all_streams, "applicationsharing-video"),
                    audio_source: all_streams
                        .iter()
                        .find(|m| m.get("label").and_then(|l| l.as_str()) == Some("main-audio"))
                        .and_then(|m| m.get("sourceId")?.as_i64()),
                    data_sources: all_streams
                        .iter()
                        .filter(|m| m.get("type").and_then(|t| t.as_str()) == Some("data"))
                        .filter_map(|m| m.get("sourceId")?.as_i64())
                        .collect(),
                    endpoint_id: call_endpoint(p).0,
                    participant_id: call_endpoint(p).1,
                }
            })
            .collect(),
    )
}

/// Meeting reactions in a call event (Teams' proxied "Reaction" messages on
/// `conversation/receiveMessage/`): (sender MRI, reaction name such as
/// "like", "heart", "applause", "laugh", "surprised").
/// Log a sharer's `screenSharerAttributes` (Teams' participant property
/// that sizes Annotate for viewers) when it is new, wherever the roster
/// carries it.
fn log_sharer_attributes(mri: &str, p: &serde_json::Value) {
    fn find(v: &serde_json::Value, depth: u8) -> Option<&serde_json::Value> {
        if depth > 5 {
            return None;
        }
        match v {
            serde_json::Value::Object(m) => m
                .get("screenSharerAttributes")
                .or_else(|| m.values().find_map(|x| find(x, depth + 1))),
            serde_json::Value::Array(a) => a.iter().find_map(|x| find(x, depth + 1)),
            _ => None,
        }
    }
    let Some(a) = find(p, 0) else { return };
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let key = format!("{mri}{a}");
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&key) {
        seen.push(key);
        tracing::info!(%mri, attributes = %a, "screen sharer attributes");
    }
}

/// Meeting reactions in a proxied message: (sender, reaction, skin tone
/// 0..=5).
pub fn meeting_reactions(json: &str) -> Option<Vec<(String, String, u8)>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("conversation/receiveMessage")
    {
        return None;
    }
    let body = v.get("body")?;
    let messages: Vec<&serde_json::Value> =
        match body.get("messageContent").and_then(|m| m.as_array()) {
            Some(list) => list.iter().collect(),
            None => vec![body],
        };
    let out: Vec<(String, String, u8)> = messages
        .into_iter()
        .filter(|m| m.get("type").and_then(|t| t.as_str()) == Some("Reaction"))
        .flat_map(|m| {
            let from = m
                .pointer("/from/id")
                .and_then(|i| i.as_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            m.pointer("/payload/values")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|r| {
                    let name = r.get("name")?.as_str()?.to_string();
                    let tone = r.pointer("/attributes/skinTone").map_or(0, |t| {
                        t.as_u64()
                            .or_else(|| t.as_str().and_then(|s| s.parse().ok()))
                            .unwrap_or(0)
                            .min(5) as u8
                    });
                    Some((name, tone))
                })
                .map(move |(name, tone)| (from.clone(), name, tone))
                .collect::<Vec<_>>()
        })
        .collect();
    Some(out)
}

/// How many wait in the lobby, when a roster update says
/// (`body.participantCounts.lobbyParticipants`).
pub fn lobby_count(json: &str) -> Option<u64> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("conversation/rosterUpdate")
    {
        return None;
    }
    v.pointer("/body/participantCounts/lobbyParticipants")?
        .as_u64()
}

/// Whether a roster update says the meeting muted our endpoint (its audio
/// stream is serverMuted): None when the update doesn't list it.
pub fn own_server_muted(json: &str, endpoint_id: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v
        .get("callAgentPath")?
        .as_str()?
        .starts_with("conversation/rosterUpdate")
    {
        return None;
    }
    v.pointer("/body/participants")?
        .as_object()?
        .values()
        .filter_map(|p| p.pointer(&format!("/endpoints/{endpoint_id}/call/mediaStreams")))
        .filter_map(|m| m.as_array())
        .flatten()
        .find(|m| m.get("type").and_then(|t| t.as_str()) == Some("audio"))
        .map(|m| {
            m.get("serverMuted")
                .and_then(|b| b.as_bool())
                .unwrap_or(false)
        })
}

/// What the meeting's call recorder is doing, from its endpoint's
/// `endpointMetadata.processingModes` (the hidden `28:` participant the
/// recorder joins as): the transcript (`realTimeTranscript`), recording
/// and Copilot's own transcript, each "Active" or "Inactive" with the
/// `userId` of whoever started it. Teams' AI indicator is on while the
/// transcript or Copilot runs; its recording indicator shows the
/// recording and transcript with who started them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Processing {
    /// Who started the running transcript (may be empty).
    pub transcript: Option<String>,
    /// Who started the running recording (may be empty).
    pub recording: Option<String>,
    pub copilot: bool,
    /// Live captions run (`closedCaptions`, started for anyone who turned
    /// them on).
    pub captions: bool,
    /// The recording waits for the meeting to go live (`recording` in the
    /// state "WaitingForMeetingLive": an auto-recorded event's green room).
    pub recording_waiting: bool,
    /// The transcript waits for the meeting to go live (the same state
    /// for `realTimeTranscript`).
    pub transcript_waiting: bool,
}

impl Processing {
    pub fn any(self, other: &Processing) -> Processing {
        Processing {
            transcript: self.transcript.or_else(|| other.transcript.clone()),
            recording: self.recording.or_else(|| other.recording.clone()),
            copilot: self.copilot || other.copilot,
            captions: self.captions || other.captions,
            recording_waiting: self.recording_waiting || other.recording_waiting,
            transcript_waiting: self.transcript_waiting || other.transcript_waiting,
        }
    }

    /// Teams' alert while the recorder waits for the meeting to go live
    /// (527114's recording and transcript alerts): both waiting,
    /// RecordingAndTranscriptWaitingForMeetingLive ("Recording and
    /// transcription will begin when the meeting starts"); only the
    /// transcript, TranscriptWaitingForMeetingLive; only the recording
    /// (and nothing running), RecordingWaitingForMeetingLive. "" when
    /// nothing waits.
    pub fn waiting_alert(&self) -> &'static str {
        match (self.recording_waiting, self.transcript_waiting) {
            (true, true) => "RecordingAndTranscript",
            (false, true) => "Transcript",
            (true, false) if self.transcript.is_none() => "Recording",
            _ => "",
        }
    }

    /// Teams' recording indicator state: "Transcribing", "Recording",
    /// "RecordingAndTranscribing", or "" when neither runs.
    pub fn indicator_state(&self) -> &'static str {
        match (self.recording.is_some(), self.transcript.is_some()) {
            (true, true) => "RecordingAndTranscribing",
            (true, false) => "Recording",
            (false, true) => "Transcribing",
            (false, false) => "",
        }
    }

    /// The recording indicator's tooltip (Teams' strings, in the app
    /// language), naming who started each with `name` (an MRI to a display
    /// name, "" if unknown).
    pub fn indicator_tooltip(&self, name: impl Fn(&str) -> String) -> String {
        use crate::i18n::{fill, tr_id};
        let who = |id: &Option<String>| id.as_deref().map(&name).unwrap_or_default();
        let (rec, tr) = (who(&self.recording), who(&self.transcript));
        let same = self.recording.as_deref().map(str::to_ascii_lowercase)
            == self.transcript.as_deref().map(str::to_ascii_lowercase);
        match (!rec.is_empty(), !tr.is_empty()) {
            (true, true) if same => fill(
                &tr_id(
                    "Recording and transcription started by %1.",
                    "calling:k7htcmvot",
                ),
                &[&tr],
            ),
            (true, true) => fill(
                &tr_id(
                    "Recording started by %1. Transcription started by %2.",
                    "calling:k4nbj3ibx",
                ),
                &[&rec, &tr],
            ),
            (true, false) => fill(
                &tr_id("Recording started by %1.", "calling:k6ptwcn2g"),
                &[&rec],
            ),
            (false, true) => fill(
                &tr_id("Transcription started by %1.", "calling:k5tqwoq2b"),
                &[&tr],
            ),
            (false, false) => match self.indicator_state() {
                "Transcribing" => tr_id("Transcription started", "calling:k22fflw0f"),
                "" => String::new(),
                _ => tr_id("Recording started", "calling:kd5hrbi0s"),
            },
        }
    }
}

/// The processing a roster update (or a join response, `{"roster":
/// {"participants": …}}`) reports, by participant: `Some` with the modes
/// for one whose endpoint carries them, `None` for one that left.
/// Participants the update names without endpoints are left out.
pub fn processing_updates(json: &serde_json::Value) -> Vec<(String, Option<Processing>)> {
    versioned_processing_updates(json)
        .into_iter()
        .map(|(id, m, _)| (id, m))
        .collect()
}

/// The same with each participant's roster `version`: updates can arrive
/// out of order, and the newer version wins (as Teams merges the roster).
pub fn versioned_processing_updates(
    json: &serde_json::Value,
) -> Vec<(String, Option<Processing>, u64)> {
    let participants = match json.get("callAgentPath").and_then(|p| p.as_str()) {
        Some(path) if path.starts_with("conversation/rosterUpdate") => {
            json.pointer("/body/participants")
        }
        Some(_) => None,
        None => json.pointer("/roster/participants"),
    };
    let Some(participants) = participants.and_then(|p| p.as_object()) else {
        return Vec::new();
    };
    participants
        .iter()
        .filter_map(|(mri, p)| {
            let id = mri.to_ascii_lowercase();
            let version = p.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
            if p.get("state")
                .and_then(|s| s.as_str())
                .is_some_and(|s| s != "active")
            {
                return Some((id, None, version));
            }
            let modes = p
                .get("endpoints")?
                .as_object()?
                .values()
                .find_map(|ep| ep.pointer("/endpointMetadata/processingModes"))?;
            let started_by = |k: &str| {
                let m = modes.get(k)?;
                (m.get("state").and_then(|s| s.as_str()) == Some("Active")).then(|| {
                    m.get("userId")
                        .and_then(|u| u.as_str())
                        .unwrap_or_default()
                        .to_string()
                })
            };
            let waiting = |k: &str| {
                modes
                    .pointer(&format!("/{k}/state"))
                    .and_then(|s| s.as_str())
                    == Some("WaitingForMeetingLive")
            };
            Some((
                id,
                Some(Processing {
                    transcript: started_by("realTimeTranscript"),
                    recording: started_by("recording"),
                    copilot: started_by("copilot").is_some(),
                    captions: started_by("closedCaptions").is_some(),
                    recording_waiting: waiting("recording"),
                    transcript_waiting: waiting("realTimeTranscript"),
                }),
                version,
            ))
        })
        .collect()
}

/// Someone's endpoint in the call and its participant id (the roster's
/// endpoints are keyed by endpoint id; each names its participantId).
fn call_endpoint(p: &serde_json::Value) -> (String, String) {
    let eps: Vec<(&String, &serde_json::Value)> = p
        .get("endpoints")
        .and_then(|e| e.as_object())
        .map(|e| e.iter().collect())
        .unwrap_or_default();
    eps.iter()
        .find(|(_, ep)| ep.get("call").is_some())
        .or_else(|| eps.first())
        .map(|(id, ep)| {
            let pid = ep
                .get("participantId")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            (id.to_string(), pid.to_string())
        })
        .unwrap_or_default()
}

/// The Teams Room a participant joined in: the first endpoint whose
/// metadata names one (Teams' Mv: `endpointMetadata.meetingRoom.mri`).
fn meeting_room_of(p: &serde_json::Value) -> Option<String> {
    p.get("endpoints")?
        .as_object()?
        .values()
        .find_map(|ep| ep.pointer("/endpointMetadata/meetingRoom/mri")?.as_str())
        .filter(|m| !m.is_empty())
        .map(str::to_string)
}

/// Mark the people a mute reply names as muted by the meeting (Teams sets
/// their audio streams serverMuted from the reply). Returns whether
/// anyone changed.
pub fn mark_server_muted(roster: &mut [Participant], ids: &[String]) -> bool {
    let mut changed = false;
    for p in roster
        .iter_mut()
        .filter(|p| ids.iter().any(|id| id.eq_ignore_ascii_case(&p.id)))
    {
        changed |= !p.server_muted || !p.muted;
        p.server_muted = true;
        p.muted = true;
    }
    changed
}

/// Whom a participant list asked for as the call started (getAllParticipants)
/// adds to the roster once its answer comes: those the roster doesn't have,
/// except anyone a live roster update named since it was asked for. The
/// list is older than those updates: someone who left meanwhile stays gone,
/// and someone they added or changed is already as they say.
pub fn list_additions(
    roster: &[Participant],
    named_since: &std::collections::HashSet<String>,
    list: Vec<Participant>,
) -> Vec<Participant> {
    list.into_iter()
        .filter(|p| !roster.iter().any(|r| r.id == p.id) && !named_since.contains(&p.id))
        .collect()
}

/// What a participant list read after a call's pushes stopped reaching OST
/// (its Trouter address changed, TASK-0914) changes in its roster: who it
/// names that the roster doesn't have (as the list gives them), whose
/// meeting role it gives otherwise (only that changes), and, when the list
/// is the whole call (it names `me`), who it no longer names: they left.
/// Only a tenant's own people are taken out ([`list_names_for_certain`]):
/// anyone else the list may write differently, or leave out, while
/// they're still there; they stay until a push says otherwise. (People
/// waiting in the lobby aren't in the roster: the call's lobby list keeps
/// them.) Anyone a push named while the list was read (`named_since`) is
/// left as the push has them: the list is older (as [`list_additions`]).
pub fn list_changes(
    roster: &[Participant],
    list: &[Participant],
    me: &str,
    named_since: &std::collections::HashSet<String>,
) -> Vec<Participant> {
    let mut out = Vec::new();
    for p in list.iter().filter(|p| !named_since.contains(&p.id)) {
        match roster.iter().find(|r| r.id == p.id) {
            None => out.push(p.clone()),
            Some(r) if !p.role.is_empty() && !p.role.eq_ignore_ascii_case(&r.role) => {
                let mut changed = r.clone();
                changed.role = p.role.clone();
                out.push(changed);
            }
            Some(_) => {}
        }
    }
    if list.iter().any(|p| p.id == me) {
        for r in roster.iter().filter(|r| {
            r.active
                && r.id != me
                && !named_since.contains(&r.id)
                && list_names_for_certain(r)
                && !list.iter().any(|p| p.id == r.id)
        }) {
            let mut gone = r.clone();
            gone.active = false;
            out.push(gone);
        }
    }
    out
}

/// Whether a participant list (getAllParticipants) names this roster
/// participant the same way for certain, so that its leaving them out means
/// they left: a tenant's own person (`8:orgid:`) on their own devices. Not
/// a bot (`28:`, the call recorder), a phone number (`4:`), a guest or
/// visitor, a Teams Room or someone joined through one, nor anyone else
/// (`8:live:`, federated people): the list may write or leave them out
/// differently while they're still there.
fn list_names_for_certain(p: &Participant) -> bool {
    p.id.starts_with("8:orgid:") && !p.guest && !p.room && p.meeting_room.is_none()
}

/// Teams' per-attendee restriction states (its PublishStateType): mic off
/// for them alone, or allowed in a meeting whose attendees can't unmute;
/// camera likewise.
pub const RESTRICTION_STATES: [&str; 4] = [
    AUDIO_RESTRICTED,
    MODALITIES_UNRESTRICTED,
    VIDEO_RESTRICTED,
    VIDEO_UNRESTRICTED,
];
pub const AUDIO_RESTRICTED: &str = "attendeeAudioRestricted";
pub const MODALITIES_UNRESTRICTED: &str = "attendeeModalitiesUnrestricted";
pub const VIDEO_RESTRICTED: &str = "attendeeVideoRestricted";
pub const VIDEO_UNRESTRICTED: &str = "attendeeVideoUnrestricted";

/// What Teams publishes or removes to restrict (or allow) one attendee's
/// mic or camera (its restrictAttendeeAudio / unrestrictAttendeeAudio and
/// the video pair): in a meeting that restricts every attendee's mic, the
/// attendee's "unrestricted" state goes or comes; otherwise their
/// "restricted" state comes or goes. `(publish, state type)`.
pub fn restriction_change(
    video: bool,
    restrict: bool,
    meeting_restricted: bool,
) -> (bool, &'static str) {
    let (restricted, unrestricted) = if video {
        (VIDEO_RESTRICTED, VIDEO_UNRESTRICTED)
    } else {
        (AUDIO_RESTRICTED, MODALITIES_UNRESTRICTED)
    };
    match (restrict, meeting_restricted) {
        (true, true) => (false, unrestricted),
        (true, false) => (true, restricted),
        (false, true) => (true, unrestricted),
        (false, false) => (false, restricted),
    }
}

/// Apply a delta to a roster kept in join order.
/// Whether `role` may see the people a meeting hides (organizer,
/// co-organizer or presenter).
pub fn privileged(role: &str) -> bool {
    matches!(
        role.to_ascii_lowercase().as_str(),
        "organizer" | "coorganizer" | "presenter"
    )
}

/// `me`'s role in `roster` ("" when not in it).
pub fn role_of(roster: &[Participant], me: &str) -> String {
    roster
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(me))
        .map(|p| p.role.clone())
        .unwrap_or_default()
}

/// After a roster update: if `me` was privileged (`before`) and isn't now,
/// the real names they were given while they were (`unmasked_name`) go
/// from everyone, so they show only once the service gives them again
/// (TASK-0642, Codex). True when any went.
pub fn drop_unmasked_if_demoted(before: &str, roster: &mut [Participant], me: &str) -> bool {
    if !privileged(before) || privileged(&role_of(roster, me)) {
        return false;
    }
    let mut any = false;
    for p in roster.iter_mut().filter(|p| !p.id.eq_ignore_ascii_case(me)) {
        any |= p.unmasked_name.take().is_some();
    }
    any
}

pub fn apply(roster: &mut Vec<Participant>, delta: Vec<Participant>) {
    for mut p in delta {
        match roster.iter_mut().find(|x| x.id == p.id) {
            Some(x) => {
                if !p.streams_known {
                    p.room = x.room;
                    p.meeting_room = x.meeting_room.take();
                    p.video_source = x.video_source;
                    p.share_source = x.share_source;
                    p.audio_source = x.audio_source;
                    p.data_sources = std::mem::take(&mut x.data_sources);
                    p.share_data_source = x.share_data_source;
                    p.content_sessions = std::mem::take(&mut x.content_sessions);
                    p.server_muted = x.server_muted;
                    p.muted = x.muted;
                    p.devices = x.devices;
                    p.on_hold = x.on_hold;
                    p.streams_known = x.streams_known;
                }
                if p.endpoint_id.is_empty() {
                    p.endpoint_id = std::mem::take(&mut x.endpoint_id);
                    p.participant_id = std::mem::take(&mut x.participant_id);
                }
                // An update that only names someone (`{details:
                // {displayName}, state}`, seen right after an organizer
                // joins) doesn't repeat their meeting role; Teams keeps
                // it (its participant merges what an update carries).
                if p.role.is_empty() {
                    p.role = std::mem::take(&mut x.role);
                    p.interpreter = x.interpreter;
                    // (Nor their real name, nor their name for the
                    // meeting.)
                    if p.unmasked_name.is_none() {
                        p.unmasked_name = x.unmasked_name.take();
                    }
                    p.identity_masked |= x.identity_masked;
                    if p.rename_seq.is_none() && x.rename_seq.is_some() {
                        p.name = std::mem::take(&mut x.name);
                        p.rename_seq = x.rename_seq;
                    }
                }
                // Nor their network level, unless it carries their states.
                if !p.states_known {
                    p.network = x.network;
                }
                *x = p
            }
            None => roster.push(p),
        }
    }
    roster.retain(|p| p.active);
}

/// Who waits in the lobby, kept from the roster as Teams keeps it (its
/// People pane partitions the roster by InLobby): someone in the lobby
/// joins the list, someone admitted, denied or gone leaves it. The join
/// response's roster already lists those who waited before you joined.
/// Returns whether the list changed.
pub fn apply_lobby(lobby: &mut Vec<super::outgoing::LobbyPerson>, delta: &[Participant]) -> bool {
    let before = lobby.clone();
    for p in delta {
        if p.in_lobby {
            let person = super::outgoing::LobbyPerson {
                id: p.id.clone(),
                name: p.name.clone(),
                suspected: p.suspected,
            };
            match lobby.iter_mut().find(|w| w.id == p.id) {
                Some(w) => *w = person,
                None => lobby.push(person),
            }
        } else if p.streams_known || !p.active {
            // In the call (their endpoints say so) or gone. An update that
            // only names someone (no endpoints) says nothing either way.
            lobby.retain(|w| w.id != p.id);
        }
    }
    *lobby != before
}

/// Teams shows the lobby (Waiting in lobby, its toast) to people who can
/// let others in: not an attendee and not anonymous. `role` is your own
/// meeting role from the roster (None while it hasn't listed you).
pub fn sees_lobby(role: Option<&str>, anonymous: bool) -> bool {
    role.is_some_and(|r| !r.eq_ignore_ascii_case("attendee")) && !anonymous
}

/// Everyone in a conversation the join response's `roster` lists, with
/// their streams (later roster updates may name people without them).
pub fn joined(create_response: &str) -> Vec<Participant> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(create_response) else {
        return Vec::new();
    };
    let Some(participants) = v.pointer("/roster/participants") else {
        return Vec::new();
    };
    let event = serde_json::json!({
        "callAgentPath": "conversation/rosterUpdate/",
        "body": {"participants": participants},
    });
    roster_delta(&event.to_string()).unwrap_or_default()
}

/// The pre-join header's participant summary (Teams' numParticipantsNoBots
/// and numOrganizers of the preheated call, and its "In this meeting"
/// popover): who's in the call (not our own endpoint, no bots), how many
/// of them organize it, and how many wait in the lobby.
pub fn prejoin_people(roster: &[Participant], own_endpoint: Option<&str>) -> serde_json::Value {
    let here: Vec<&Participant> = roster
        .iter()
        .filter(|p| p.active && !p.in_lobby && !p.id.starts_with("28:"))
        .filter(|p| own_endpoint.is_none_or(|e| p.endpoint_id != e))
        .collect();
    serde_json::json!({
        "present": here.len(),
        "organizers": here.iter().filter(|p| p.role.eq_ignore_ascii_case("organizer")).count(),
        "lobby": roster.iter().filter(|p| p.in_lobby).count(),
        // (Whom the service masks, for the masking the pre-join screen
        // applies before the meeting's own is known: TASK-0642.)
        "people": here.iter().map(|p| serde_json::json!({ "id": p.id, "name": p.name, "role": p.role, "identity_masked": p.identity_masked, "unmasked_name": p.unmasked_name })).collect::<Vec<_>>(),
    })
}

/// Teams mutes you before you join a meeting that already has this many
/// people (ECS preJoinAutoMuteParticipantThreshold, 4 in prod;
/// shouldParticipantBeMuted: count >= threshold).
pub const AUTO_MUTE_THRESHOLD: usize = 4;

/// A meeting's invitees as Teams' People pane takes them from the
/// calendar event (useInvitedUsersFromCallingCalendar): the attendees in
/// the event's order, the organizer among them answering "organizer"
/// (added first when the event doesn't list them, as Graph's attendees
/// leave the organizer out), each address once.
pub fn invitee_list(
    organizer: &str,
    attendees: Vec<crate::api::calendar::Attendee>,
) -> Vec<crate::api::calendar::Attendee> {
    let mut out: Vec<crate::api::calendar::Attendee> = Vec::new();
    if !organizer.is_empty()
        && !attendees
            .iter()
            .any(|a| a.address.eq_ignore_ascii_case(organizer))
    {
        out.push(crate::api::calendar::Attendee {
            address: organizer.to_string(),
            response: "organizer".into(),
            ..Default::default()
        });
    }
    for mut a in attendees {
        if a.address.is_empty()
            || out
                .iter()
                .any(|o| o.address.eq_ignore_ascii_case(&a.address))
        {
            continue;
        }
        if a.address.eq_ignore_ascii_case(organizer) {
            a.response = "organizer".into();
        }
        out.push(a);
    }
    out
}

/// The invitees Teams lists: those whose address is a Teams user's (by
/// mail; the others are left out), named as their profile names them,
/// with their answer: `[{id, email, name, rsvp}]`.
pub fn invitees_json(
    list: &[crate::api::calendar::Attendee],
    users: &[crate::api::rooms::Room],
) -> Vec<serde_json::Value> {
    list.iter()
        .filter_map(|a| {
            let u = users
                .iter()
                .find(|u| u.email.eq_ignore_ascii_case(&a.address))?;
            Some(serde_json::json!({
                "id": u.mri.to_ascii_lowercase(),
                "email": u.email.to_ascii_lowercase(),
                "name": if u.name.is_empty() { a.name.clone() } else { u.name.clone() },
                "rsvp": a.response,
            }))
        })
        .collect()
}

/// Teams' static content CDN, where presenter mode backgrounds live.
const PRESENTER_BACKGROUND_HOST: &str = "statics.teams.cdn.office.net";

/// The address to load a presenter's background picture from (their
/// `weatherPerson` state's `background.url`, which the presenter writes
/// and every attendee shows): a path on Teams' static CDN, or an https
/// address on that host. Anything else (another host or scheme, user
/// info, a port, `//`, `..`, odd characters) gets `None` and isn't loaded.
pub fn presenter_background_url(url: &str) -> Option<String> {
    let url = url.trim();
    let address = if url.starts_with('/') && !url.starts_with("//") {
        format!("https://{PRESENTER_BACKGROUND_HOST}{url}")
    } else {
        url.to_string()
    };
    let u = url::Url::parse(&address).ok()?;
    let path_ok = u.path().split('/').all(|seg| seg != ".." && seg != ".")
        && !address.contains("..")
        && address
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/:.-_%?=&~+".contains(c));
    (u.scheme() == "https"
        && u.host_str() == Some(PRESENTER_BACKGROUND_HOST)
        && u.username().is_empty()
        && u.password().is_none()
        && u.port().is_none()
        && path_ok)
        .then(|| u.to_string())
}

/// A phone number's name in the roster (a `4:` participant, such as one
/// rung in from the People picker, TASK-0347): the number as Teams shows
/// it ("+1 805-555-0100") when the roster names it by the number or not at
/// all; None for anyone else, or a number the roster gives a real name.
pub fn phone_roster_name(mri: &str, shown: &str) -> Option<String> {
    let number = mri.strip_prefix("4:").filter(|n| !n.is_empty())?;
    let digits = |s: &str| super::phone_audio::remove_format_characters(s).replace('+', "");
    (shown.trim().is_empty() || digits(shown) == digits(number))
        .then(|| super::phone_audio::phone_display(number))
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    #[test]
    fn a_phone_number_is_named_as_teams_names_it() {
        use super::phone_roster_name;
        assert_eq!(
            phone_roster_name("4:+18055550100", ""),
            Some("+1 805-555-0100".to_string())
        );
        assert_eq!(
            phone_roster_name("4:+18055550100", "+18055550100"),
            Some("+1 805-555-0100".to_string())
        );
        assert_eq!(phone_roster_name("4:+18055550100", "Front desk"), None);
        assert_eq!(phone_roster_name("8:orgid:a", ""), None);
    }

    #[test]
    fn a_presenter_background_loads_only_from_teams_static_cdn() {
        use super::presenter_background_url as bg;
        assert_eq!(
            bg("/evergreen-assets/backgroundimages/presenter/1.jpg").as_deref(),
            Some(
                "https://statics.teams.cdn.office.net/evergreen-assets/backgroundimages/presenter/1.jpg"
            )
        );
        assert!(bg("https://statics.teams.cdn.office.net/x/2.png").is_some());
        for bad in [
            "@evil.example/x.jpg",
            ".evil.example/x.jpg",
            "//evil.example/x.jpg",
            "http://statics.teams.cdn.office.net/x.jpg",
            "https://evil.example/x.jpg",
            "http://127.0.0.1:8080/admin",
            "file:///etc/passwd",
            "https://statics.teams.cdn.office.net:444/x.jpg",
            "https://u@statics.teams.cdn.office.net/x.jpg",
            "/../../x.jpg",
            "/x.jpg\" onload=\"y",
            "",
        ] {
            assert_eq!(bg(bad), None, "{bad}");
        }
    }

    #[test]
    fn someone_in_the_lobby_is_not_in_the_meeting() {
        // As OST Test 2 waited (rosterUpdate, 2026-11-11).
        let waiting = serde_json::json!({"state":"active","endpoints":{"9e4d":{"lobby":{"mediaStreams":[]},"modalityJoined":"Lobby"}}});
        assert!(lobby_only(&waiting));
        let admitted =
            serde_json::json!({"state":"active","endpoints":{"9e4d":{"call":{"mediaStreams":[]}}}});
        assert!(!lobby_only(&admitted));
        assert!(!lobby_only(&serde_json::json!({"state":"active"})));
    }

    use super::*;

    /// TASK-0914: the participant list read once the call's callbacks moved
    /// to a new Trouter address adds who's new, changes only the role of
    /// whose role it gives otherwise, and, being the whole call (it names
    /// you), takes out who it no longer names.
    #[test]
    fn a_participant_list_read_after_a_gap_changes_the_roster() {
        let people = |ids: &[(&str, &str)]| {
            let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants":
                ids.iter().map(|(id, role)| (id.to_string(), serde_json::json!({
                    "state": "active", "details": {"displayName": id}, "meetingRole": role })))
                    .collect::<serde_json::Map<_, _>>()
            }});
            roster_delta(&ev.to_string()).unwrap()
        };
        let me = "8:orgid:me";
        let none = std::collections::HashSet::new();
        let roster = people(&[
            ("8:orgid:me", "organizer"),
            ("8:orgid:ann", "attendee"),
            ("8:orgid:bo", "attendee"),
        ]);
        // Bo left, Cy came, Ann is a presenter now.
        let list = people(&[
            ("8:orgid:me", "organizer"),
            ("8:orgid:ann", "presenter"),
            ("8:orgid:cy", ""),
        ]);
        let changes = list_changes(&roster, &list, me, &none);
        let summary: Vec<(&str, &str, bool)> = changes
            .iter()
            .map(|p| (p.id.as_str(), p.role.as_str(), p.active))
            .collect();
        assert_eq!(
            summary,
            [
                ("8:orgid:ann", "presenter", true),
                ("8:orgid:cy", "", true),
                ("8:orgid:bo", "attendee", false),
            ]
        );
        let mut after = roster.clone();
        apply(&mut after, changes);
        let ids: Vec<&str> = after.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["8:orgid:ann", "8:orgid:me", "8:orgid:cy"]);
        // A list without you isn't the whole call: nobody is taken out.
        let partial = people(&[("8:orgid:cy", "")]);
        let changes = list_changes(&roster, &partial, me, &none);
        assert!(changes.iter().all(|p| p.active), "{changes:?}");
        // Nothing new: nothing changes.
        assert!(list_changes(&roster, &roster, me, &none).is_empty());
    }

    /// TASK-0914 (Codex): a push that comes while the list is read doesn't
    /// throw the whole list away (it's read once per address, and whoever
    /// left in the gap would stay shown): only those the push named are
    /// left as it has them.
    #[test]
    fn a_push_while_the_list_is_read_keeps_only_those_it_named() {
        let people = |ids: &[(&str, &str)]| {
            let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants":
                ids.iter().map(|(id, role)| (id.to_string(), serde_json::json!({
                    "state": "active", "details": {"displayName": id}, "meetingRole": role })))
                    .collect::<serde_json::Map<_, _>>()
            }});
            roster_delta(&ev.to_string()).unwrap()
        };
        let me = "8:orgid:me";
        let roster = people(&[
            ("8:orgid:me", "organizer"),
            ("8:orgid:ann", "attendee"),
            ("8:orgid:bo", "attendee"),
            ("8:orgid:cy", "attendee"),
        ]);
        // Read before the push: Bo and Cy gone, Ann a presenter, Di new.
        let list = people(&[
            ("8:orgid:me", "organizer"),
            ("8:orgid:ann", "presenter"),
            ("8:orgid:di", ""),
        ]);
        // The push (newer) named Ann and Bo: Bo is back, Ann as it says.
        let named: std::collections::HashSet<String> =
            ["8:orgid:ann", "8:orgid:bo"].map(String::from).into();
        let changes = list_changes(&roster, &list, me, &named);
        let summary: Vec<(&str, bool)> =
            changes.iter().map(|p| (p.id.as_str(), p.active)).collect();
        // Cy, who left in the gap, goes; Di comes; Ann and Bo stay as the
        // push has them.
        assert_eq!(summary, [("8:orgid:di", true), ("8:orgid:cy", false)]);
    }

    /// TASK-0914: a list that leaves out anyone it may write differently
    /// (or not list at all) never takes them out: only a tenant's own
    /// people on their own devices can be known to have left from it.
    #[test]
    fn a_participant_list_takes_out_only_those_it_names_for_certain() {
        // (Each kind from one active person, its id set: a roster update
        // may leave some kinds out of its delta.)
        let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
            "8:orgid:base": { "state": "active", "details": {"displayName": "Base"} } }}});
        let base = roster_delta(&ev.to_string()).unwrap().remove(0);
        let person = |id: &str| {
            let mut p = base.clone();
            p.id = id.to_string();
            p
        };
        let me = "8:orgid:me";
        let mut guest = person("8:teamsvisitor:g1");
        guest.guest = true;
        let mut room = person("8:orgid:room1");
        room.room = true;
        let mut in_room = person("8:orgid:inroom");
        in_room.meeting_room = Some("8:orgid:room1".into());
        let mut flagged_guest = person("8:orgid:flagged");
        flagged_guest.guest = true;
        let roster = vec![
            person(me),
            person("8:orgid:bo"),
            person(CALL_RECORDER_MRI),
            person("4:+18055550100"),
            guest,
            room,
            in_room,
            flagged_guest,
            person("8:live:someone"),
            person("8:sfb:fed"),
        ];
        // The list names only you: of the others only Bo, a tenant's own
        // person, is taken out.
        let none = std::collections::HashSet::new();
        let list = vec![person(me)];
        let changes = list_changes(&roster, &list, me, &none);
        let gone: Vec<&str> = changes
            .iter()
            .filter(|p| !p.active)
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(gone, ["8:orgid:bo"]);
    }

    #[test]
    fn a_demoted_viewer_loses_the_real_names_they_were_given() {
        let mut roster = Vec::new();
        apply(
            &mut roster,
            roster_delta(&update("8:orgid:me", "Me", "active", "presenter")).unwrap(),
        );
        apply(
            &mut roster,
            roster_delta(&update("8:orgid:ann", "Attendee", "active", "attendee")).unwrap(),
        );
        roster[1].unmasked_name = Some("Ann Lee".into());
        let before = role_of(&roster, "8:orgid:ME");
        assert_eq!(before, "presenter");
        // Still a presenter: kept.
        assert!(!drop_unmasked_if_demoted(
            &before,
            &mut roster,
            "8:orgid:me"
        ));
        assert_eq!(roster[1].unmasked_name.as_deref(), Some("Ann Lee"));
        // Demoted to attendee: gone.
        roster[0].role = "attendee".into();
        assert!(drop_unmasked_if_demoted(&before, &mut roster, "8:orgid:me"));
        assert_eq!(roster[1].unmasked_name, None);
        assert!(privileged("Organizer") && privileged("coorganizer") && !privileged("attendee"));
    }

    #[test]
    fn others_network_is_their_published_client_media_state() {
        let state = |v: u64| {
            serde_json::json!({"stateType": "clientMediaUfd", "level": "endpoint",
            "content": format!("{{\"id\":\"p\",\"type\":78,\"value\":{v},\"mediaType\":0,\"isLocalSource\":true}}")})
        };
        let p = serde_json::json!({"endpoints": {"e1": {"publishedStates": [state(2)]}, "e2": {"publishedStates": [state(3)]}}});
        assert_eq!(network_of(&p), 3);
        let q = serde_json::json!({"publishedStates": [state(1), {"stateType": "raiseHands"}]});
        assert_eq!(network_of(&q), 1);
        // Another quality event, or none: unknown.
        let other = serde_json::json!({"publishedStates": [{"stateType": "clientMediaUfd", "content": "{\"type\":12,\"value\":3}"}]});
        assert_eq!(network_of(&other), 0);
        assert_eq!(network_of(&serde_json::json!({})), 0);
        // The meeting carries the content as an object too.
        let obj = serde_json::json!({"publishedStates": [{"stateType": "clientMediaUfd", "content": {"type": 78, "value": 2}}]});
        assert_eq!(network_of(&obj), 2);
        // An update that only names someone keeps their level; one with
        // their states (and none of this kind) says Good again.
        let ev = |p: serde_json::Value| {
            let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {"8:orgid:ann": p}}});
            roster_delta(&ev.to_string()).unwrap()
        };
        let mut roster = ev(
            serde_json::json!({"state": "active", "details": {"displayName": "Ann"},
            "endpoints": {"e1": {"publishedStates": [state(3)]}}}),
        );
        assert_eq!(roster[0].network, 3);
        apply(
            &mut roster,
            ev(serde_json::json!({"state": "active", "details": {"displayName": "Ann"}})),
        );
        assert_eq!(roster[0].network, 3);
        // Nor does a participant-level state such as a raised hand.
        apply(
            &mut roster,
            ev(
                serde_json::json!({"state": "active", "details": {"displayName": "Ann"},
                "publishedStates": [{"stateType": "raiseHands", "content": {"skinTone": 0}}]}),
            ),
        );
        assert_eq!(roster[0].network, 3);
        apply(
            &mut roster,
            ev(
                serde_json::json!({"state": "active", "details": {"displayName": "Ann"},
            "endpoints": {"e1": {"publishedStates": []}}}),
            ),
        );
        assert_eq!(roster[0].network, 0);
    }

    /// TASK-0497: the participant list is asked for once the call shows,
    /// and live roster updates can land before its answer.
    #[test]
    fn an_older_participant_list_does_not_undo_live_updates() {
        let people = |ids: &[(&str, &str)]| {
            let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants":
                ids.iter().map(|(id, state)| (id.to_string(), serde_json::json!({"state": state, "details": {"displayName": id}})))
                    .collect::<serde_json::Map<_, _>>()
            }});
            roster_delta(&ev.to_string()).unwrap()
        };
        // Ann was in the join's roster; Bo and Cy were in the meeting when
        // the list was asked for; Bo left before its answer came.
        let mut roster = people(&[("8:orgid:ann", "active")]);
        let mut named_since = std::collections::HashSet::new();
        let left = people(&[("8:orgid:bo", "inactive")]);
        named_since.extend(left.iter().map(|p| p.id.clone()));
        apply(&mut roster, left);
        let list = people(&[
            ("8:orgid:ann", "active"),
            ("8:orgid:bo", "active"),
            ("8:orgid:cy", "active"),
        ]);
        let added = list_additions(&roster, &named_since, list.clone());
        assert_eq!(
            added.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["8:orgid:cy"]
        );
        // Without live updates, everyone the roster lacks.
        let none = std::collections::HashSet::new();
        assert_eq!(list_additions(&roster, &none, list).len(), 2);
    }

    #[test]
    fn the_town_hall_composition_bot_is_hidden() {
        // The composition service in a town hall's roster (2026-11-17).
        let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
            "28:e32c9418-a835-4eb1-bfb9-733fa74dd6e8": {"state": "active", "details": {"displayName": "s04-prdnoamcompsvc"},
                "endpoints": {"e": {"call": {"mediaStreams": []}}}},
            "8:orgid:a": {"state": "active", "details": {"displayName": "A"}}
        }}});
        let d = roster_delta(&ev.to_string()).unwrap();
        assert_eq!(
            d.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            vec!["A"]
        );
        assert!(is_blacklisted_bot(
            "28:e32c9418-a835-4eb1-bfb9-733fa74dd6e8"
        ));
        assert!(!is_blacklisted_bot("8:orgid:a"));
    }

    #[test]
    fn the_room_a_laptop_joined_in_is_kept() {
        // Teams' caster after adding OST Test Room by Cast (the room's
        // attach roster, 2026-11-23): its endpoint names the room.
        let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
            "8:orgid:caster": {"state": "active", "details": {"displayName": "OST Test 1"},
                "endpoints": {"e": {"call": {"mediaStreams": []}, "endpointMetadata": {"holographicCapabilities": 3,
                    "meetingRoom": {"email": "room@example.com", "mri": "8:orgid:room"}}}}},
            "8:orgid:room": {"state": "active", "details": {"displayName": "OST Test Room"},
                "endpoints": {"r": {"call": {"mediaStreams": []}, "deviceType": "room"}}}
        }}});
        let mut roster = roster_delta(&ev.to_string()).unwrap();
        let caster = roster.iter().find(|p| p.id == "8:orgid:caster").unwrap();
        assert_eq!(caster.meeting_room.as_deref(), Some("8:orgid:room"));
        assert!(roster.iter().find(|p| p.id == "8:orgid:room").unwrap().room);
        // An update without endpoints keeps both.
        let names_only = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
            "8:orgid:caster": {"state": "active", "details": {"displayName": "OST Test 1"}},
            "8:orgid:room": {"state": "active", "details": {"displayName": "OST Test Room"}}
        }}});
        apply(&mut roster, roster_delta(&names_only.to_string()).unwrap());
        assert_eq!(
            roster
                .iter()
                .find(|p| p.id == "8:orgid:caster")
                .unwrap()
                .meeting_room
                .as_deref(),
            Some("8:orgid:room")
        );
        assert!(roster.iter().find(|p| p.id == "8:orgid:room").unwrap().room);
    }

    #[test]
    fn hidden_participants_are_left_out() {
        let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
            "28:bdd": {"state": "active", "details": {"displayName": "CallRecorder Bot"},
                "endpoints": {"e": {"endpointMetadata": {"__platform": {"ui": {"hidden": true}}}}}},
            "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5": {"state": "active", "details": {"displayName": "CallRecorder Bot"},
                "endpoints": {"e": {"call": {}}}},
            "8:orgid:a": {"state": "active", "details": {"displayName": "A"}}
        }}});
        let d = roster_delta(&ev.to_string()).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name, "A");
    }

    #[test]
    fn a_person_cant_hide_from_the_roster_with_their_own_metadata() {
        // Every flag a bot may hide with, set by people (their client
        // writes their endpoint metadata and details): they stay listed.
        let ev = serde_json::json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
            "8:orgid:ui": {"state": "active", "details": {"displayName": "Ui"},
                "endpoints": {"e": {"endpointMetadata": {"__platform": {"ui": {"hidden": true}}}}}},
            "8:orgid:bot": {"state": "active", "details": {"displayName": "Bot data"},
                "endpoints": {"e": {"endpointMetadata": {"botData": {"hiddenParticipant": true}}}}},
            "8:teamsvisitor:x": {"state": "active", "details": {"displayName": "Details", "hidden": true}},
            "28:streaming": {"state": "active", "details": {"displayName": "Stream bot"},
                "endpoints": {"e": {"endpointMetadata": {"botData": {"hiddenParticipant": true}}}}}
        }}});
        let mut names: Vec<String> = roster_delta(&ev.to_string())
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        names.sort();
        assert_eq!(names, ["Bot data", "Details", "Ui"]);
    }

    #[test]
    fn call_recorder_processing() {
        let bot = |state: &str, transcript: &str| {
            serde_json::json!({
                "callAgentPath": "conversation/rosterUpdate/",
                "body": {"participants": {
                    "28:BDD75849-e0a6": {"state": state, "details": {"displayName": null},
                        "endpoints": {"fca2": {"endpointMetadata": {"processingModes": {
                            "copilot": {"state": "Inactive"},
                            "realTimeTranscript": {"state": transcript, "userId": "8:orgid:a"},
                            "recording": {"state": "Inactive", "userId": ""}}}}}},
                    "8:orgid:a": {"state": "active", "details": {"displayName": "A"}}
                }}
            })
        };
        let u = processing_updates(&bot("active", "Active"));
        assert_eq!(
            u,
            vec![(
                "28:bdd75849-e0a6".to_string(),
                Some(Processing {
                    transcript: Some("8:orgid:a".into()),
                    ..Default::default()
                })
            )]
        );
        let u = processing_updates(&bot("active", "Inactive"));
        assert_eq!(u[0].1, Some(Processing::default()));
        let u = processing_updates(&bot("inactive", "Inactive"));
        assert_eq!(u[0].1, None);
        // An auto-recorded event's green room: the recorder waits for the
        // meeting to go live.
        let mut green = bot("active", "WaitingForMeetingLive");
        green["body"]["participants"]["28:BDD75849-e0a6"]["endpoints"]["fca2"]["endpointMetadata"]
            ["processingModes"]["recording"]["state"] = "WaitingForMeetingLive".into();
        let w = processing_updates(&green)[0].1.clone().unwrap();
        assert!(w.recording_waiting && w.transcript_waiting && w.transcript.is_none());
        assert_eq!(w.waiting_alert(), "RecordingAndTranscript");
        assert_eq!(
            processing_updates(&bot("active", "WaitingForMeetingLive"))[0]
                .1
                .clone()
                .unwrap()
                .waiting_alert(),
            "Transcript"
        );
        assert_eq!(
            processing_updates(&bot("active", "Active"))[0]
                .1
                .clone()
                .unwrap()
                .waiting_alert(),
            ""
        );
        // A join response's roster.
        let joined = serde_json::json!({"roster": {"participants": bot("active", "Active")["body"]["participants"].clone()}});
        assert!(
            processing_updates(&joined)[0]
                .1
                .clone()
                .unwrap()
                .transcript
                .is_some()
        );
        assert!(processing_updates(&serde_json::json!({"callAgentPath": "call/x"})).is_empty());
        let mut v = bot("active", "Active");
        v["body"]["participants"]["28:BDD75849-e0a6"]["version"] = 578.into();
        assert_eq!(versioned_processing_updates(&v)[0].2, 578);
    }

    #[test]
    fn recording_indicator_as_teams_words_it() {
        let name = |id: &str| match id {
            "8:orgid:a" => "OST Test 1".to_string(),
            "8:orgid:b" => "Randy".to_string(),
            _ => String::new(),
        };
        let p = |r: Option<&str>, t: Option<&str>| Processing {
            recording: r.map(Into::into),
            transcript: t.map(Into::into),
            ..Default::default()
        };
        assert_eq!(p(None, Some("8:orgid:a")).indicator_state(), "Transcribing");
        assert_eq!(
            p(None, Some("8:orgid:a")).indicator_tooltip(name),
            "Transcription started by OST Test 1."
        );
        assert_eq!(
            p(Some("8:orgid:a"), Some("8:orgid:a")).indicator_tooltip(name),
            "Recording and transcription started by OST Test 1."
        );
        assert_eq!(
            p(Some("8:orgid:b"), Some("8:orgid:a")).indicator_tooltip(name),
            "Recording started by Randy. Transcription started by OST Test 1."
        );
        assert_eq!(
            p(Some("8:orgid:b"), None).indicator_tooltip(name),
            "Recording started by Randy."
        );
        assert_eq!(p(Some("8:orgid:b"), None).indicator_state(), "Recording");
        assert_eq!(
            p(None, Some("")).indicator_tooltip(name),
            "Transcription started"
        );
        assert_eq!(
            p(Some(""), Some("")).indicator_tooltip(name),
            "Recording started"
        );
        assert_eq!(p(None, None).indicator_state(), "");
    }

    fn update(mri: &str, name: &str, state: &str, role: &str) -> String {
        serde_json::json!({
            "callAgentPath": "conversation/rosterUpdate/",
            "body": { "type": "Delta", "participants": { mri: {
                "state": state, "meetingRole": role,
                "details": { "displayName": name },
                "endpoints": { "e1": { "call": { "mediaStreams": [
                    { "type": "audio", "serverMuted": false },
                    { "type": "video", "serverMuted": true }
                ] } } }
            } } }
        })
        .to_string()
    }

    #[test]
    fn guests_and_their_screening_come_from_the_roster() {
        // As a meeting's rosterUpdate carried two admitted guests (trimmed).
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:teamsvisitor:311b":{"state":"active","details":{"displayName":"OST Guest 1",
                "propertyBag":{"participantScreening":{"sequenceNumber":1,"value":{"isBot":true,"source":"JoinShield"}}}}},
            "8:teamsvisitor:43cf":{"state":"active","details":{"displayName":"OST Guest 2",
                "propertyBag":{"participantScreening":{"sequenceNumber":2,"value":{"isBot":false,"markedBy":"admitter","source":"JoinShield"}}}}},
            "8:orgid:4287":{"state":"active","details":{"displayName":"OST Test 1"}}}}}"#;
        let people = roster_delta(json).unwrap();
        let by = |id: &str| people.iter().find(|p| p.id == id).unwrap().clone();
        assert!(by("8:teamsvisitor:311b").guest && by("8:teamsvisitor:311b").suspected);
        assert!(by("8:teamsvisitor:43cf").guest && !by("8:teamsvisitor:43cf").suspected);
        assert!(!by("8:orgid:4287").guest);
    }

    #[test]
    fn sending_cameras_and_audio_sources_come_from_the_streams() {
        // As the join roster listed a guest with the camera on, and Teams
        // desktop receiving only (trimmed).
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:teamsvisitor:43cf":{"state":"active","details":{"displayName":"OST Guest 2"},
                "endpoints":{"c129":{"call":{"mediaStreams":[
                    {"direction":"sendrecv","label":"main-audio","sourceId":2030,"type":"audio"},
                    {"direction":"sendrecv","label":"main-video","sourceId":2031,"type":"video"},
                    {"direction":"recvonly","label":"applicationsharing-video","sourceId":2041,"type":"applicationsharing-video"}]}}}},
            "8:orgid:4287":{"state":"active","details":{"displayName":"OST Test 1"},
                "endpoints":{"f648":{"call":{"mediaStreams":[
                    {"direction":"sendrecv","label":"main-audio","sourceId":201,"type":"audio"},
                    {"direction":"recvonly","label":"main-video","sourceId":202,"type":"video"},
                    {"direction":"sendrecv","label":"data","sourceId":213,"subTypes":[],"type":"data"}]}}}}}}}"#;
        let people = roster_delta(json).unwrap();
        let by = |id: &str| people.iter().find(|p| p.id == id).unwrap().clone();
        assert_eq!(by("8:orgid:4287").data_sources, vec![213]);
        assert!(by("8:teamsvisitor:43cf").data_sources.is_empty());
        assert_eq!(by("8:teamsvisitor:43cf").video_source, Some(2031));
        assert_eq!(by("8:teamsvisitor:43cf").audio_source, Some(2030));
        assert_eq!(
            by("8:orgid:4287").video_source,
            None,
            "a camera that's off isn't a source"
        );
        assert_eq!(by("8:orgid:4287").audio_source, Some(201));
    }

    #[test]
    fn muted_is_teams_rule_over_endpoints() {
        // As Guest 1 muted itself (endpointState), Guest 2 was muted by the
        // meeting (serverMuted), and Guest 3 was neither (trimmed).
        let ep = |server: bool, own: Option<bool>| {
            let state = own.map_or(String::new(), |m| {
                format!(r#","endpointState":{{"endpointStateSequenceNumber":11,"state":{{"isMuted":{m}}}}}"#)
            });
            format!(
                r#"{{"call":{{"mediaStreams":[{{"direction":"sendrecv","label":"main-audio","serverMuted":{server},"sourceId":1,"type":"audio"}}]}}{state}}}"#
            )
        };
        let json = format!(
            r#"{{"callAgentPath":"conversation/rosterUpdate/","body":{{"participants":{{
                "8:teamsvisitor:1":{{"state":"active","details":{{"displayName":"OST Guest 1"}},"endpoints":{{"a":{}}}}},
                "8:teamsvisitor:2":{{"state":"active","details":{{"displayName":"OST Guest 2"}},"endpoints":{{"b":{}}}}},
                "8:teamsvisitor:3":{{"state":"active","details":{{"displayName":"OST Guest 3"}},"endpoints":{{"c":{}}}}},
                "8:orgid:4":{{"state":"active","details":{{"displayName":"Two devices"}},"endpoints":{{"d":{},"e":{}}}}}}}}}}}"#,
            ep(false, Some(true)),
            ep(true, Some(false)),
            ep(false, Some(false)),
            ep(false, Some(true)),
            ep(false, None),
        );
        let people = roster_delta(&json).unwrap();
        let muted = |id: &str| people.iter().find(|p| p.id == id).unwrap().muted;
        assert!(muted("8:teamsvisitor:1"), "muted themselves");
        assert!(muted("8:teamsvisitor:2"), "muted by the meeting");
        assert!(!muted("8:teamsvisitor:3"));
        assert!(!muted("8:orgid:4"), "one endpoint still talks");
    }

    #[test]
    fn a_raised_hand_keeps_its_rank() {
        // As OST Test Room's hand went up in a test meeting (2026-12-08).
        let body = r#"{"participants":{"8:orgid:a":{"state":"active","details":{"displayName":"OST Test Room"},"publishedStates":[{"content":{"skinTone":0},"stateId":"e72e02b6","stateType":"raiseHands","typeRank":88100}]},"8:orgid:b":{"state":"active","details":{"displayName":"OST Test 3"}}}}"#;
        let delta = roster_delta(&format!(
            r#"{{"callAgentPath":"conversation/rosterUpdate/","body":{body}}}"#
        ))
        .unwrap();
        let a = delta.iter().find(|p| p.id == "8:orgid:a").unwrap();
        assert_eq!(a.hand.as_deref(), Some("e72e02b6"));
        assert_eq!(a.hand_rank, Some(88100));
        assert_eq!(a.hand_tone, 0);
        let b = delta.iter().find(|p| p.id == "8:orgid:b").unwrap();
        assert_eq!((b.hand.as_deref(), b.hand_rank), (None, None));
    }

    #[test]
    fn watched_calls_have_their_own_roster_updates() {
        let body = r#"{"participants":{"8:orgid:a":{"state":"active","details":{"displayName":"OST Test 1"}}}}"#;
        let watched = format!(r#"{{"callAgentPath":"subscription/rosterUpdate/","body":{body}}}"#);
        let ours = format!(r#"{{"callAgentPath":"conversation/rosterUpdate/","body":{body}}}"#);
        assert_eq!(
            subscription_roster_delta(&watched).unwrap()[0].name,
            "OST Test 1"
        );
        assert!(roster_delta(&watched).is_none(), "not the call we're in");
        assert!(subscription_roster_delta(&ours).is_none());
    }

    #[test]
    fn our_own_server_mute_comes_from_our_endpoint() {
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:4287":{"state":"active","endpoints":{
                "ours":{"call":{"mediaStreams":[{"label":"main-audio","serverMuted":true,"sourceId":1,"type":"audio"}]}},
                "other-device":{"call":{"mediaStreams":[]}}}}}}}"#;
        assert_eq!(own_server_muted(json, "ours"), Some(true));
        assert_eq!(
            own_server_muted(&json.replace("true", "false"), "ours"),
            Some(false)
        );
        assert_eq!(own_server_muted(json, "elsewhere"), None);
    }

    #[test]
    fn updates_without_streams_keep_what_the_join_roster_said() {
        let joined = joined(
            r#"{"roster":{"participants":{
            "8:teamsvisitor:43cf":{"state":"active","details":{"displayName":"OST Guest 2"},
                "endpoints":{"c129":{"call":{"mediaStreams":[
                    {"direction":"sendrecv","label":"main-audio","sourceId":2030},
                    {"direction":"sendrecv","label":"main-video","sourceId":2031}]}}}}}}}"#,
        );
        assert_eq!(joined[0].video_source, Some(2031));
        let mut r = Vec::new();
        apply(&mut r, joined);
        // Teams' first update after joining: names only.
        let names = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:teamsvisitor:43cf":{"state":"active","details":{"displayName":"OST Guest 2"}}}}}"#;
        apply(&mut r, roster_delta(names).unwrap());
        assert_eq!(r[0].video_source, Some(2031));
        assert_eq!(r[0].audio_source, Some(2030));
        // Their camera goes off: the update lists the stream as receiving.
        let off = names.replace(
            r#""details":{"displayName":"OST Guest 2"}"#,
            r#""details":{"displayName":"OST Guest 2"},"endpoints":{"c129":{"call":{"mediaStreams":[{"direction":"recvonly","label":"main-video","sourceId":2031}]}}}"#,
        );
        apply(&mut r, roster_delta(&off).unwrap());
        assert_eq!(r[0].video_source, None);
    }

    #[test]
    fn reactions_come_from_proxied_messages() {
        let json = r#"{"callAgentPath":"conversation/receiveMessage/","body":{"messageContent":[
            {"operationId":"o1","type":"Reaction","payload":{"values":[{"id":"r1","name":"like","count":1,"attributes":{}}]},
             "from":{"id":"8:orgid:ABC","participantId":"p","endpointId":"e"}},
            {"operationId":"o3","type":"Reaction","payload":{"values":[{"id":"r2","name":"applause","count":1,"attributes":{"skinTone":4}}]},
             "from":{"id":"8:orgid:DEF"}},
            {"operationId":"o2","type":"LiveInking","payload":{}}]}}"#;
        assert_eq!(
            meeting_reactions(json).unwrap(),
            vec![
                ("8:orgid:abc".to_string(), "like".to_string(), 0),
                ("8:orgid:def".to_string(), "applause".to_string(), 4)
            ]
        );
        assert!(
            meeting_reactions(r#"{"callAgentPath":"conversation/rosterUpdate/","body":{}}"#)
                .is_none()
        );
    }

    #[test]
    fn people_waiting_before_the_organizer_are_in_its_join_roster() {
        // The organizer's join response (OST calendar test, 2026-11-19):
        // OST Test 2 and OST Test 3 waited before it joined.
        let waiting = |name: &str| {
            serde_json::json!({"state":"active","advancedMeetingRole":"presenter","details":{"displayName":name},
                "endpoints":{"e1":{"lobby":{"mediaStreams":[]},"modalityJoined":"Lobby","endpointJoinTime":"x"}}})
        };
        let resp = serde_json::json!({"roster":{"participants":{
            "8:orgid:test3":waiting("OST Test 3"), "8:orgid:test2":waiting("OST Test 2")}}});
        let mut lobby = Vec::new();
        assert!(apply_lobby(&mut lobby, &joined(&resp.to_string())));
        // An update naming them only (as the call's participant list
        // does) leaves them waiting.
        let named = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:test2":{"state":"active","details":{"displayName":"OST Test 2"}}}}}"#;
        assert!(!apply_lobby(&mut lobby, &roster_delta(named).unwrap()));
        let mut names: Vec<&str> = lobby.iter().map(|w| w.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["OST Test 2", "OST Test 3"]);
        // Admitted: the roster moves them to the call; they leave the list.
        let admitted = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:test2":{"state":"active","details":{"displayName":"OST Test 2"},"endpoints":{"e1":{"call":{"mediaStreams":[]}}}}}}}"#;
        assert!(apply_lobby(&mut lobby, &roster_delta(admitted).unwrap()));
        assert_eq!(lobby.len(), 1);
        // Denied (or gone): inactive.
        let gone = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:test3":{"state":"inactive","details":{"displayName":"OST Test 3"}}}}}"#;
        assert!(apply_lobby(&mut lobby, &roster_delta(gone).unwrap()));
        assert!(lobby.is_empty());
        assert!(!apply_lobby(&mut lobby, &roster_delta(gone).unwrap()));
    }

    #[test]
    fn only_people_who_can_admit_see_the_lobby() {
        assert!(sees_lobby(Some("organizer"), false));
        assert!(sees_lobby(Some("presenter"), false));
        assert!(!sees_lobby(Some("attendee"), false));
        assert!(!sees_lobby(Some("presenter"), true));
        // Not listed yet.
        assert!(!sees_lobby(None, false));
    }

    #[test]
    fn lobby_counts_come_from_roster_updates() {
        // As the conversation service sent it with OST Guest 1 waiting.
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participantCounts":{"lobbyParticipants":1,"totalParticipants":2,"unverifiedUsersInLobby":1},"participants":{},"sequenceNumber":4,"type":"Delta"}}"#;
        assert_eq!(lobby_count(json), Some(1));
        assert_eq!(
            lobby_count(
                r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{}}}"#
            ),
            None
        );
    }

    #[test]
    fn an_update_that_only_names_someone_keeps_their_role() {
        // TASK-0325: right after an organizer joined, Teams sent their
        // entry with the role, then one with only the name and state
        // (captured 2026-11-26); the organizer's Lobby chat went with it.
        let mut r = Vec::new();
        apply(
            &mut r,
            roster_delta(&update("8:orgid:me", "Me", "active", "organizer")).unwrap(),
        );
        let named = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{"8:orgid:me":{"details":{"displayName":"Me"},"state":"active"}}}}"#;
        apply(&mut r, roster_delta(named).unwrap());
        assert_eq!(r[0].role, "organizer");
        // A role the update does carry still replaces it.
        apply(
            &mut r,
            roster_delta(&update("8:orgid:me", "Me", "active", "presenter")).unwrap(),
        );
        assert_eq!(r[0].role, "presenter");
    }

    #[test]
    fn rosters_follow_joins_and_leaves() {
        let mut r = Vec::new();
        apply(
            &mut r,
            roster_delta(&update("8:orgid:ME", "Me", "active", "organizer")).unwrap(),
        );
        apply(
            &mut r,
            roster_delta(&update("8:orgid:them", "Them", "active", "")).unwrap(),
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].id, "8:orgid:me");
        assert_eq!(r[0].role, "organizer");
        assert!(!r[1].server_muted);
        apply(
            &mut r,
            roster_delta(&update("8:orgid:them", "Them", "inactive", "")).unwrap(),
        );
        assert_eq!(r.len(), 1);
        assert!(roster_delta(r#"{"callAgentPath":"call/end/","body":{}}"#).is_none());
        assert!(roster_delta("not json").is_none());
    }

    #[test]
    fn a_mute_reply_marks_them_muted() {
        let mut r = Vec::new();
        apply(
            &mut r,
            roster_delta(&update("8:orgid:ME", "Me", "active", "organizer")).unwrap(),
        );
        apply(
            &mut r,
            roster_delta(&update("8:orgid:them", "Them", "active", "")).unwrap(),
        );
        r[1].muted = false;
        assert!(mark_server_muted(&mut r, &["8:orgid:THEM".to_string()]));
        assert!(r[1].server_muted && r[1].muted);
        assert!(!r[0].server_muted);
        assert!(!mark_server_muted(&mut r, &["8:orgid:them".to_string()]));
    }

    #[test]
    fn hold_shows_as_inactive_audio_and_bots_are_left_out() {
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "28:56aa0a8f-4cd3-446b-8146-0023476a5ff2":{"state":"active","details":{"displayName":null},
                "endpoints":{"e":{"call":{"mediaStreams":[{"type":"audio","direction":"sendrecv"}]}}}},
            "8:orgid:aaaa":{"state":"active","details":{"displayName":"Randy"},
                "endpoints":{"e":{"call":{"mediaStreams":[{"type":"audio","direction":"inactive"},{"type":"video","direction":"inactive"}]}}}}}}}"#;
        let d = roster_delta(json).unwrap();
        assert_eq!(d.len(), 1, "the music bot isn't a person");
        assert!(d[0].on_hold);
        let resumed = json.replacen(r#""direction":"inactive""#, r#""direction":"sendrecv""#, 1);
        assert!(!roster_delta(&resumed).unwrap()[0].on_hold);
    }

    #[test]
    fn an_attendees_own_restrictions_are_read_from_their_states() {
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:att":{"state":"active","meetingRole":"attendee","details":{"displayName":"Ann"},
                "publishedStates":[{"stateType":"attendeeAudioRestricted","stateId":"s1","content":"{}"},
                    {"stateType":"attendeeVideoUnrestricted","stateId":"s2"},
                    {"stateType":"raiseHands","stateId":"s3"}]}}}}"#;
        let d = roster_delta(json).unwrap();
        let r: Vec<_> = d[0]
            .restrictions
            .iter()
            .map(|(t, i)| (t.as_str(), i.as_str()))
            .collect();
        assert_eq!(
            r,
            [
                ("attendeeAudioRestricted", "s1"),
                ("attendeeVideoUnrestricted", "s2")
            ]
        );
    }

    #[test]
    fn a_masked_attendees_real_name_is_read_and_kept() {
        // Hidden attendee names: organizers and presenters get the real
        // name (details.nonMaskedDisplayName); a later name-only update
        // keeps it (TASK-0642).
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:ann":{"state":"active","meetingRole":"attendee","details":{"displayName":"Attendee",
                "isIdentityMasked":true,"nonMaskedDisplayName":"Ann Lee"}}}}}"#;
        let mut r = Vec::new();
        apply(&mut r, roster_delta(json).unwrap());
        assert_eq!(r[0].unmasked_name.as_deref(), Some("Ann Lee"));
        assert!(r[0].identity_masked);
        let later = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:ann":{"state":"active","details":{"displayName":"Attendee"}}}}}"#;
        apply(&mut r, roster_delta(later).unwrap());
        assert_eq!(r[0].unmasked_name.as_deref(), Some("Ann Lee"));
        assert!(r[0].identity_masked);
        // The flag on the participant itself counts too, whatever the
        // role; one the service didn't mask isn't.
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:bo":{"state":"active","meetingRole":"presenter","isIdentityMasked":true,"details":{"displayName":"Bo"}},
            "8:orgid:cy":{"state":"active","meetingRole":"attendee","details":{"displayName":"Cy"}}}}}"#;
        let mut r = Vec::new();
        apply(&mut r, roster_delta(json).unwrap());
        let by = |n: &str| r.iter().find(|p| p.name == n).unwrap().identity_masked;
        assert!(by("Bo"));
        assert!(!by("Cy"));
    }

    #[test]
    fn a_name_given_for_the_meeting_is_shown_and_kept() {
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:ann":{"state":"active","meetingRole":"attendee","details":{"displayName":"Ann Lee"},
                "propertyBag":{"displayNameOverride":{"sequenceNumber":3,"value":{"displayNameOverrideValue":"Ann (Facilities)"}}}}}}}"#;
        let mut r = Vec::new();
        apply(&mut r, roster_delta(json).unwrap());
        assert_eq!(
            (r[0].name.as_str(), r[0].rename_seq),
            ("Ann (Facilities)", Some(3))
        );
        // A name-only update keeps it.
        let named = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:ann":{"state":"active","details":{"displayName":"Ann Lee"}}}}}"#;
        apply(&mut r, roster_delta(named).unwrap());
        assert_eq!(r[0].name, "Ann (Facilities)");
        // Blank: their own name.
        let blank = json.replace("Ann (Facilities)", " ");
        apply(&mut r, roster_delta(&blank).unwrap());
        assert_eq!(r[0].name, "Ann Lee");
    }

    #[test]
    fn restricting_one_attendee_follows_the_meetings_restriction() {
        // Teams' restrictAttendeeAudio / unrestrictAttendeeAudio (and the
        // video pair): in a meeting that restricts attendees, their
        // "unrestricted" state is what changes.
        assert_eq!(
            restriction_change(false, true, false),
            (true, "attendeeAudioRestricted")
        );
        assert_eq!(
            restriction_change(false, false, false),
            (false, "attendeeAudioRestricted")
        );
        assert_eq!(
            restriction_change(false, true, true),
            (false, "attendeeModalitiesUnrestricted")
        );
        assert_eq!(
            restriction_change(false, false, true),
            (true, "attendeeModalitiesUnrestricted")
        );
        assert_eq!(
            restriction_change(true, true, false),
            (true, "attendeeVideoRestricted")
        );
        assert_eq!(
            restriction_change(true, false, true),
            (true, "attendeeVideoUnrestricted")
        );
        assert_eq!(
            restriction_change(true, true, true),
            (false, "attendeeVideoUnrestricted")
        );
        assert_eq!(
            restriction_change(true, false, false),
            (false, "attendeeVideoRestricted")
        );
    }

    #[test]
    fn interpreters_are_marked_and_kept_through_name_only_updates() {
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:int":{"state":"active","meetingRole":"attendee","advancedMeetingRole":"interpreter","details":{"displayName":"Ivy"}},
            "8:orgid:pre":{"state":"active","meetingRole":"presenter","details":{"displayName":"Pat"}}}}}"#;
        let mut r = Vec::new();
        apply(&mut r, roster_delta(json).unwrap());
        let ivy = r.iter().find(|p| p.id == "8:orgid:int").unwrap();
        assert!(ivy.interpreter && ivy.role == "attendee");
        assert!(
            !r.iter()
                .find(|p| p.id == "8:orgid:pre")
                .unwrap()
                .interpreter
        );
        // An update that only names them keeps the role and the flag.
        let named = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:int":{"state":"active","details":{"displayName":"Ivy R"}}}}}"#;
        apply(&mut r, roster_delta(named).unwrap());
        let ivy = r.iter().find(|p| p.id == "8:orgid:int").unwrap();
        assert!(ivy.interpreter && ivy.name == "Ivy R");
    }

    fn attendee(name: &str, address: &str, response: &str) -> crate::api::calendar::Attendee {
        crate::api::calendar::Attendee {
            name: name.into(),
            address: address.into(),
            response: response.into(),
            ..Default::default()
        }
    }

    #[test]
    fn invitees_put_the_organizer_first_and_list_each_address_once() {
        let list = invitee_list(
            "Org@x.com",
            vec![
                attendee("Two", "two@x.com", "accepted"),
                attendee("Two again", "TWO@x.com", "declined"),
                attendee("", "", "none"),
                attendee("Three", "three@x.com", "tentativelyAccepted"),
            ],
        );
        let got: Vec<(&str, &str)> = list
            .iter()
            .map(|a| (a.address.as_str(), a.response.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("Org@x.com", "organizer"),
                ("two@x.com", "accepted"),
                ("three@x.com", "tentativelyAccepted")
            ]
        );
        // An organizer the event lists answers "organizer" where it is.
        let listed = invitee_list(
            "org@x.com",
            vec![
                attendee("A", "a@x.com", "none"),
                attendee("Org", "ORG@x.com", "none"),
            ],
        );
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1].response, "organizer");
    }

    #[test]
    fn invitees_without_a_teams_account_are_left_out() {
        let list = vec![
            attendee("Two", "two@x.com", "accepted"),
            attendee("Outside", "someone@else.com", "none"),
        ];
        let users = vec![crate::api::rooms::Room {
            mri: "8:orgid:TWO".into(),
            name: "OST Test 2".into(),
            email: "Two@x.com".into(),
        }];
        let got = invitees_json(&list, &users);
        assert_eq!(
            got,
            vec![
                serde_json::json!({"id": "8:orgid:two", "email": "two@x.com", "name": "OST Test 2", "rsvp": "accepted"})
            ]
        );
    }

    #[test]
    fn prejoin_people_count_organizers_and_the_lobby() {
        let json = r#"{"callAgentPath":"conversation/rosterUpdate/","body":{"participants":{
            "8:orgid:o":{"state":"active","meetingRole":"organizer","details":{"displayName":"Org"},"endpoints":{"e1":{"call":{}}}},
            "8:orgid:b":{"state":"active","meetingRole":"presenter","details":{"displayName":"B"},"endpoints":{"e2":{"call":{}}}},
            "8:orgid:w":{"state":"active","details":{"displayName":"W"},"endpoints":{"e3":{"lobby":{}}}},
            "28:bot":{"state":"active","details":{"displayName":"Bot"},"endpoints":{"e4":{"call":{}}}}}}}"#;
        let v = prejoin_people(&roster_delta(json).unwrap(), Some("e2"));
        assert_eq!(v["present"], 1, "our own endpoint isn't counted");
        let v = prejoin_people(&roster_delta(json).unwrap(), None);
        assert_eq!(v["present"], 2);
        assert_eq!(v["organizers"], 1);
        assert_eq!(v["lobby"], 1);
        assert_eq!(v["people"].as_array().unwrap().len(), 2);
    }
}

#[cfg(test)]
#[path = "roster_counts_tests.rs"]
mod counts_tests;
