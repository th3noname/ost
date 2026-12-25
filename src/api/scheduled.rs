// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Scheduled messages, as Teams' "Schedule message" sends them (measured on
//! winpc 2026-11-10, "OST TEST 90"): the message goes to the chat service's
//! drafts (`POST v1/users/ME/drafts`, a `ScheduledDraft` with its send
//! time), waits in your `48:drafts` stream until then, and is cancelled
//! with `DELETE v1/users/ME/drafts/{id}`.

use anyhow::Result;

use super::client::TeamsClient;
use super::messages::MessageView;
use super::outbox::Outgoing;

/// A message waiting to be sent.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Scheduled {
    /// The draft's id (to cancel it).
    pub id: String,
    /// The chat or channel it goes to.
    pub conversation: String,
    /// When it goes (epoch ms).
    pub send_at_ms: i64,
    /// The message as it will show.
    pub message: MessageView,
}

/// Teams' POST body: the message as it would be sent, marked as a draft of
/// the `48:drafts` stream, inside the scheduling envelope.
pub fn schedule_body(o: &Outgoing, send_at_ms: i64) -> serde_json::Value {
    let iso = crate::clock::ms_iso(send_at_ms).unwrap_or_default();
    let mut message = super::outbox::post_body(o);
    message["properties"]["draftId"] = o.client_message_id.clone().into();
    message["draftDetails"] = serde_json::json!({ "sendAt": iso });
    message["threadtype"] = "streamofdrafts".into();
    message["innerThreadId"] = o.conversation_id.clone().into();
    if message.get("crossPostChannels").is_none() {
        message["crossPostChannels"] = serde_json::json!([]);
    }
    serde_json::json!({
        "draftDetails": { "sendAt": send_at_ms.to_string() },
        "draftType": "ScheduledDraft",
        "innerThreadId": o.conversation_id,
        "message": message,
    })
}

/// A post for other channels too is never scheduled: Teams 26334 offers no
/// schedule once other channels are picked (its schedule hook, module
/// 520280, wants `!crossPostChannels?.length`), and a scheduled draft
/// carries no cross-posting (`post_body` sends `crossPostChannels: []`;
/// only an immediate send posts to the others), so it would go to this
/// channel alone (TASK-1079). Refused before any request.
fn ensure_one_channel(o: &Outgoing) -> Result<()> {
    anyhow::ensure!(
        o.cross_post_channels.is_empty(),
        "A post for other channels too can't be scheduled"
    );
    Ok(())
}

/// Schedule `o` to go at `send_at_ms`; the draft's id.
pub async fn schedule(client: &TeamsClient, o: &Outgoing, send_at_ms: i64) -> Result<String> {
    ensure_one_channel(o)?;
    let url = format!("{}/v1/users/ME/drafts", client.chat_service_url());
    let resp = client
        .chat_post(&url, &schedule_body(o, send_at_ms))
        .await?;
    let from_location = resp
        .headers()
        .get("location")
        .and_then(|l| l.to_str().ok())
        .and_then(|l| l.trim_end_matches('/').rsplit('/').next())
        .map(str::to_string);
    let body: serde_json::Value = resp.json().await.unwrap_or_default();
    Ok(from_location
        .or_else(|| {
            body.pointer("/message/id")
                .or_else(|| body.get("id"))
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| v.to_string())
                })
        })
        .unwrap_or_default())
}

/// Teams' PUT body for an edited scheduled message (measured, "OST TEST
/// 93"): the same envelope, the message carrying the draft's id (as its id
/// and draftId), the edit time and a new version.
pub fn edit_body(id: &str, o: &Outgoing, send_at_ms: i64, now_ms: i64) -> serde_json::Value {
    let mut b = schedule_body(o, send_at_ms);
    let m = &mut b["message"];
    m["id"] = id.into();
    m["properties"]["draftId"] = id.into();
    m["properties"]["edittime"] = now_ms.into();
    m["version"] = crate::clock::ms_iso(now_ms).unwrap_or_default().into();
    b
}

/// Change a scheduled message (its text or its time).
pub async fn edit(client: &TeamsClient, id: &str, o: &Outgoing, send_at_ms: i64) -> Result<()> {
    anyhow::ensure!(
        !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()),
        "Not a draft: {id}"
    );
    ensure_one_channel(o)?;
    let url = format!("{}/v1/users/ME/drafts/{id}", client.chat_service_url());
    let body = edit_body(id, o, send_at_ms, crate::clock::now_ms());
    client
        .chat_request(reqwest::Method::PUT, &url, &body)
        .await?;
    Ok(())
}

/// Cancel a scheduled message.
pub async fn cancel(client: &TeamsClient, id: &str) -> Result<()> {
    anyhow::ensure!(
        !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()),
        "Not a draft: {id}"
    );
    let url = format!("{}/v1/users/ME/drafts/{id}", client.chat_service_url());
    client
        .chat_request(reqwest::Method::DELETE, &url, &serde_json::Value::Null)
        .await?;
    Ok(())
}

/// What a scheduled draft holds besides its text, for its edit to keep
/// (TASK-0420): its recorded clips' HTML (`<p>&nbsp;</p><video …
/// AMSVideo …>…</video>`, as a send puts them), the media-store objects
/// they refer to, and its Loop component.
pub fn kept_parts(
    draft: &serde_json::Value,
    keep_clips: bool,
    keep_loop: bool,
) -> (String, Vec<String>, Option<super::outbox::LoopEmbed>) {
    let content = draft["content"].as_str().unwrap_or_default();
    let mut clips = String::new();
    if keep_clips {
        let mut rest = content;
        while let Some(start) = rest.find("<video") {
            let Some(len) = rest[start..].find("</video>") else {
                break;
            };
            let end = start + len + "</video>".len();
            let video = &rest[start..end];
            if video.contains("http://schema.skype.com/AMSVideo") {
                clips.push_str("<p>&nbsp;</p>");
                clips.push_str(video);
            }
            rest = &rest[end..];
        }
    }
    let refs = draft["amsreferences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r.as_str())
        .filter(|r| !r.is_empty() && clips.contains(r))
        .map(str::to_string)
        .collect();
    let loop_component = keep_loop
        .then(|| object(draft["properties"].get("cards")))
        .and_then(|cards| {
            cards.as_array()?.iter().find_map(|c| {
                (c["appId"] == "FluidEmbedCard").then(|| super::outbox::LoopEmbed {
                    component_url: c["content"]["componentUrl"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    card_client_id: c["cardClientId"].as_str().unwrap_or_default().to_string(),
                })
            })
        })
        .filter(|l| !l.component_url.is_empty() && !l.card_client_id.is_empty());
    (clips, refs, loop_component)
}

/// A field that the service may give as an object or as a JSON string.
fn object(v: Option<&serde_json::Value>) -> serde_json::Value {
    match v {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        Some(v) => v.clone(),
        None => serde_json::Value::Null,
    }
}

/// When a draft goes: `sendAt` as epoch ms (a number or its string) or an
/// ISO time.
fn send_at(details: &serde_json::Value) -> Option<i64> {
    let v = details.get("sendAt")?;
    v.as_i64().or_else(|| {
        let s = v.as_str()?;
        s.parse()
            .ok()
            .or_else(|| crate::clock::parse_instant(s).map(crate::clock::millis))
    })
}

/// The scheduled messages in a drafts list (`{"drafts": [...]}`; each
/// draft carries draftType, innerThreadId and draftDetails itself).
pub fn scheduled_from(page: &serde_json::Value, me: &str, own_name: &str) -> Vec<Scheduled> {
    let mut out = Vec::new();
    for m in page["drafts"].as_array().into_iter().flatten() {
        let props = &m["properties"];
        // Deleted (cancelled or sent) drafts stay in the stream, emptied.
        if m["content"].as_str().unwrap_or_default().is_empty() || props.get("deletetime").is_some()
        {
            continue;
        }
        let kind = props
            .get("draftType")
            .or_else(|| m.get("draftType"))
            .and_then(|k| k.as_str())
            .unwrap_or("ScheduledDraft");
        if kind != "ScheduledDraft" {
            continue;
        }
        let conversation = props
            .get("innerThreadId")
            .or_else(|| m.get("innerThreadId"))
            .and_then(|c| c.as_str())
            .unwrap_or_default()
            .to_string();
        let details = {
            let d = object(props.get("draftDetails"));
            if d.is_null() {
                object(m.get("draftDetails"))
            } else {
                d
            }
        };
        let (Some(send_at_ms), false) = (send_at(&details), conversation.is_empty()) else {
            continue;
        };
        let Some(message) = super::messages::message_view(m, me, own_name) else {
            continue;
        };
        out.push(Scheduled {
            id: m["id"].as_str().unwrap_or_default().to_string(),
            conversation,
            send_at_ms,
            message,
        });
    }
    out.sort_by_key(|s| s.send_at_ms);
    out
}

/// Your scheduled messages (all chats): `GET v1/users/ME/drafts`.
pub async fn list(client: &TeamsClient, me: &str, own_name: &str) -> Result<Vec<Scheduled>> {
    // (The 48:drafts stream can't be read as a conversation; the drafts
    // list is its own resource, read as the open chat reads it: a 404 kept,
    // TASK-0916.)
    let page = super::drafts::page(client).await?;
    Ok(scheduled_from(&page, me, own_name))
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    fn outgoing() -> Outgoing {
        Outgoing {
            conversation_id: "19:ef213c7c46cf4036b11608300e96fee4@thread.v2".into(),
            client_message_id: "1604876585425334945".into(),
            content: "<p>OST TEST 90 scheduled</p>".into(),
            display_name: "OST Test 1".into(),
            sender_mri: "8:orgid:4287e791-1b98-4963-8b94-281c50472683".into(),
            compose_time: "2026-11-10T14:35:03.399Z".into(),
            arrival_ms: 1_794_321_303_399,
            created_ms: 0,
            state: super::super::outbox::SendState::Sending,
            pipeline_status: None,
            failures: 0,
            queued: false,
            server_id: None,
            quote: None,
            importance: String::new(),
            mentions: String::new(),
            subject: String::new(),
            title: String::new(),
            banner_theme: None,
            banner_image: None,
            shared_in_main: false,
            threads_layout: false,
            ams_references: Vec::new(),
            blur_hash: Vec::new(),
            url_preview: None,
            url_preview_on_send: false,
            app_card: None,
            bot_message_back: false,
            loop_component: None,
            reply_permission: String::new(),
            cross_post_channels: Vec::new(),
            in_channel: false,
            local_files: Vec::new(),
        }
    }

    #[test]
    fn the_body_is_teams_scheduled_draft() {
        // As Teams sent "OST TEST 90" for 8:00 AM Pacific (16:00 UTC).
        let b = schedule_body(&outgoing(), 1_794_326_400_000);
        assert_eq!(b["draftType"], "ScheduledDraft");
        assert_eq!(b["draftDetails"]["sendAt"], "1794326400000");
        assert_eq!(
            b["innerThreadId"],
            "19:ef213c7c46cf4036b11608300e96fee4@thread.v2"
        );
        let m = &b["message"];
        assert_eq!(m["threadtype"], "streamofdrafts");
        assert_eq!(m["innerThreadId"], b["innerThreadId"]);
        assert_eq!(m["draftDetails"]["sendAt"], "2026-11-10T16:00:00.000Z");
        assert_eq!(m["properties"]["draftId"], "1604876585425334945");
        assert_eq!(m["clientmessageid"], "1604876585425334945");
        assert_eq!(m["content"], "<p>OST TEST 90 scheduled</p>");
        assert_eq!(m["crossPostChannels"], serde_json::json!([]));
    }

    #[test]
    fn a_reply_is_scheduled_in_its_thread() {
        // As Teams scheduled "OST TEST 420 scheduled reply from Teams" (winpc
        // 2026-12-01): the thread as the draft's innerThreadId, the message
        // the reply Teams would send (the channel as its conversation, its
        // replyChainId).
        let o = Outgoing {
            conversation_id: "19:7826@thread.tacv2;messageid=1796141107275".into(),
            ..outgoing()
        };
        let b = schedule_body(&o, 1_796_227_200_000);
        assert_eq!(
            b["innerThreadId"],
            "19:7826@thread.tacv2;messageid=1796141107275"
        );
        assert_eq!(b["draftDetails"]["sendAt"], "1796227200000");
        let m = &b["message"];
        assert_eq!(m["innerThreadId"], b["innerThreadId"]);
        assert_eq!(m["conversationid"], "19:7826@thread.tacv2");
        assert_eq!(
            m["conversationLink"],
            "blah/19:7826@thread.tacv2;messageid=1796141107275"
        );
        assert_eq!(m["replyChainId"], "1796141107275");
        assert_eq!(m["crossPostChannels"], serde_json::json!([]));
        assert_eq!(m["draftDetails"]["sendAt"], "2026-12-02T16:00:00.000Z");
    }

    #[test]
    fn an_edit_keeps_the_drafts_clip_and_loop() {
        let draft = serde_json::json!({
            "content": "<p>&nbsp;</p><video src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d9-abc/views/video\" cardId=\"c1\" itemscope itemtype=\"http://schema.skype.com/AMSVideo\" data-duration=\"PT7.9S\" width=\"1280\" height=\"720\">Video-Clip</video><p>OST TEST 420 text</p>",
            "amsreferences": ["0-wus-d9-abc", "0-other"],
            "properties": {"cards": "[{\"appId\":\"FluidEmbedCard\",\"cardClientId\":\"card-1\",\"content\":{\"componentUrl\":\"https://x/loop\"}}]"}
        });
        let (clips, refs, lp) = kept_parts(&draft, true, true);
        assert!(clips.starts_with("<p>&nbsp;</p><video "));
        assert!(clips.ends_with("</video>"));
        assert!(!clips.contains("OST TEST 420 text"));
        assert_eq!(refs, vec!["0-wus-d9-abc".to_string()]);
        let lp = lp.expect("loop kept");
        assert_eq!(lp.card_client_id, "card-1");
        assert_eq!(lp.component_url, "https://x/loop");
        let (clips, refs, lp) = kept_parts(&draft, false, false);
        assert!(clips.is_empty() && refs.is_empty() && lp.is_none());
    }

    #[test]
    fn an_edit_is_teams_put() {
        let b = edit_body(
            "1794323757462",
            &outgoing(),
            1_794_326_400_000,
            1_794_323_778_362,
        );
        assert_eq!(b["draftType"], "ScheduledDraft");
        assert_eq!(b["message"]["id"], "1794323757462");
        assert_eq!(b["message"]["properties"]["draftId"], "1794323757462");
        assert_eq!(
            b["message"]["properties"]["edittime"],
            1_794_323_778_362_i64
        );
        assert_eq!(b["message"]["version"], "2026-11-10T15:16:18.362Z");
        assert_eq!(
            b["message"]["draftDetails"]["sendAt"],
            "2026-11-10T16:00:00.000Z"
        );
    }

    #[test]
    fn scheduled_messages_come_from_the_drafts_stream() {
        // As the service listed "OST TEST 91" (scheduled from OST).
        let page = serde_json::json!({"drafts": [
            {"sequenceId": 2, "conversationid": "48:drafts", "draftType": "ScheduledDraft",
             "innerThreadId": "19:c@thread.v2", "draftDetails": {"sendAt": "1794326400000", "shouldCloneAmsReferences": true},
             "id": "1794321304556", "clientmessageid": "1327593053201991005", "messagetype": "RichText/Html",
             "content": "<p>OST TEST 90 scheduled</p>", "from": "https://x/contacts/8:orgid:me", "imdisplayname": "OST Test 1",
             "composetime": "2026-11-10T14:50:52.3010000Z", "originalarrivaltime": "2026-11-10T14:50:52.3010000Z",
             "properties": {"mentions": "[]", "cards": "[]", "draftId": "1327593053201991005"}},
            {"id": "1794321300000", "messagetype": "RichText/Html", "content": "",
             "from": "https://x/contacts/8:orgid:me", "properties": {"deletetime": "1794321399999"}},
        ]});
        let s = scheduled_from(&page, "8:orgid:me", "OST Test 1");
        assert_eq!(s.len(), 1, "cancelled drafts are left out");
        assert_eq!(s[0].id, "1794321304556");
        assert_eq!(s[0].conversation, "19:c@thread.v2");
        assert_eq!(s[0].send_at_ms, 1_794_326_400_000);
        assert_eq!(s[0].message.text, "OST TEST 90 scheduled");
    }
}

#[cfg(test)]
#[path = "scheduled_net_tests.rs"]
mod net_tests;
