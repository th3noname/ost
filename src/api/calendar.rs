// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Calendar events from Microsoft Graph (`/me/calendarView`).

use anyhow::{Context, Result, bail};

use super::client::TeamsClient;
use super::harness_guard::GuardedSend;

/// One calendar event, times in UTC (ISO 8601).
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct CalendarEvent {
    /// Graph's immutable id (the same id Outlook on the web uses, in URL
    /// form), so Teams' Outlook calls take it as is.
    pub id: String,
    pub subject: String,
    pub start_utc: String,
    pub end_utc: String,
    pub is_all_day: bool,
    pub location: String,
    pub organizer: String,
    pub organizer_address: String,
    pub is_online_meeting: bool,
    /// Teams meeting join link, when there is one.
    pub join_url: Option<String>,
    /// Free, tentative, busy, oof, workingElsewhere.
    pub show_as: String,
    /// The start of the description, as plain text.
    pub preview: String,
    /// You organise it (you can edit or cancel it).
    pub is_organizer: bool,
    pub ical_uid: String,
    /// singleInstance, occurrence, exception or seriesMaster.
    pub event_type: String,
    pub series_master_id: String,
    /// Your answer: none, organizer, tentativelyAccepted, accepted,
    /// declined, notResponded.
    pub response: String,
    pub response_requested: bool,
    pub attendees: Vec<Attendee>,
    pub is_cancelled: bool,
    pub categories: Vec<String>,
    pub sensitivity: String,
    /// A channel meeting's channel (`19:…@thread.tacv2`) and the post it
    /// lives in, from its join link.
    pub channel_id: String,
    pub channel_message_id: String,
    pub allow_new_time_proposals: bool,
    /// An unsent meeting (Graph `isDraft`): the Filter menu's Draft.
    pub is_draft: bool,
    /// What Outlook knows of the event that Graph doesn't say (its
    /// GetCalendarView item), for Teams' Filter menu: a meeting (IsMeeting),
    /// a scheduling poll's hold (EventPollMetadata `Type`: OrganizerHold or
    /// AttendeeHold, and your `VoteType`), a desk booking
    /// (CalendarEventClassifications DeskBooking) and the hybrid RSVP's
    /// requested attendance (RequestedAttendanceMode, e.g. InPersonRequired).
    pub is_meeting: Option<bool>,
    pub poll_hold: String,
    pub poll_vote: String,
    pub is_desk_booking: bool,
    pub attendance_mode: String,
    /// The calendar it's in, for events read from another calendar than
    /// your own (Split view): its Graph id, or `group:<id>`.
    pub calendar_id: String,
    /// Its charm (Outlook's event icon) as Outlook names it ("Plane"; empty
    /// for none), from Outlook's view.
    pub charm: String,
    /// Someone else's calendar seen through their free/busy: no details,
    /// only the time and how it's shown (Teams words the tile by `show_as`).
    pub free_busy: bool,
    /// A personal account's meeting chat (`skypeTeamsDataObject.cid`): its
    /// `teams.live.com/meet` link doesn't name it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub chat_id: String,
    /// A channel meeting you set up: its team's address (Graph names the
    /// team as its organizer; Teams' page shows you and edits it).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group_address: String,
}

/// One invitee and their answer.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Attendee {
    pub name: String,
    pub address: String,
    /// required, optional or resource.
    pub kind: String,
    /// none, accepted, tentativelyAccepted, declined, notResponded.
    pub response: String,
    /// The new time they proposed (UTC, ISO 8601), if any: Graph's
    /// `proposedNewTime`, as the organizer's event shows it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proposed_start: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proposed_end: String,
    /// A personal account's Teams contact invited by MRI (no address).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mri: String,
}

/// The most calendarView pages read (of 250 events: 5,000 events).
const MAX_VIEW_PAGES: usize = 20;

/// A calendarView, every page of it (Graph pages it at 250 events: a busy
/// week or month had the rest cut off), as one `{"value": [...]}`.
async fn calendar_view_get(client: &TeamsClient, path: &str) -> Result<serde_json::Value> {
    // Immutable ids, as Teams' calendar (Outlook on the web) asks for them.
    let get = move |p: String| async move {
        client
            .graph_get_with(&p, &[("Prefer", "IdType=\"ImmutableId\"")])
            .await?
            .json::<serde_json::Value>()
            .await
            .context("Calendar reply")
    };
    let first = get(path.to_string()).await?;
    Ok(view_pages(first, get).await)
}

/// `first` and the pages its `@odata.nextLink`s lead to, as one page.
async fn view_pages<F, Fut>(first: serde_json::Value, fetch: F) -> serde_json::Value
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = Result<serde_json::Value>>,
{
    let rows = super::drive::all_pages(first, super::drive::GRAPH_V1, MAX_VIEW_PAGES, fetch).await;
    serde_json::json!({ "value": rows })
}

/// Events overlapping `[start, end)` (UTC, `YYYY-MM-DDTHH:MM:SSZ`).
pub async fn calendar_view(
    client: &TeamsClient,
    start: &str,
    end: &str,
) -> Result<Vec<CalendarEvent>> {
    // A personal account's Graph token reaches only its OneDrive: Teams
    // for personal use reads the Outlook.com calendar through its middle
    // tier.
    if client.is_personal() {
        return personal_calendar_view(client, start, end).await;
    }
    let path = format!(
        "/me/calendarView?startDateTime={start}&endDateTime={end}&$top=250&$orderby=start/dateTime\
         &$select=id,subject,start,end,isAllDay,location,organizer,isOnlineMeeting,onlineMeeting,showAs,bodyPreview,isOrganizer,\
         iCalUId,type,seriesMasterId,responseStatus,responseRequested,attendees,isCancelled,categories,sensitivity,allowNewTimeProposals,isDraft\
         &$expand={}",
        super::tabs::encode_uri_component(&format!(
            "singleValueExtendedProperties($filter=id eq '{}')",
            super::channel_meetings::TEAMS_PROPERTY
        ))
    );
    let v = calendar_view_get(client, &path).await?;
    let mut events = parse_events(&v);
    mark_channel_organizer(&mut events, &v, client);
    if crate::auth::oauth::browser_sign_in() {
        match outlook_items(start, end).await {
            Ok(items) => merge_outlook_items(&mut events, &items),
            Err(e) => tracing::debug!("Outlook calendar view: {e:#}"),
        }
    }
    Ok(events)
}

/// A middle-tier request's credentials as headers: the bearer token, and
/// for a personal account its Skype token too (Teams free's middle tier
/// refuses either alone).
fn mt_headers(client: &TeamsClient, token: &str) -> reqwest::header::HeaderMap {
    let mut h = reqwest::header::HeaderMap::new();
    if let Ok(mut v) = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")) {
        v.set_sensitive(true);
        h.insert(reqwest::header::AUTHORIZATION, v);
    }
    if client.is_personal()
        && let Ok(skype) = client.skype_token_value()
        && let Ok(mut v) = reqwest::header::HeaderValue::from_str(&skype)
    {
        v.set_sensitive(true);
        h.insert("x-skypetoken", v);
    }
    h
}

/// A personal account's event (Teams free's middle tier, as its event
/// page reads it: `GET {mt}/v2.0/me/calendars/events/{objectId}`).
async fn personal_event(client: &TeamsClient, id: &str) -> Result<serde_json::Value> {
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/events"),
        crate::auth::token_hosts::Audience::Teams,
        &[id],
        &[],
    )?;
    let v: serde_json::Value = client
        .http()
        .get(url)
        .headers(mt_headers(client, &token))
        .send_read()
        .await?
        .error_for_status()
        .context("Event")?
        .json()
        .await
        .context("Failed to read the event")?;
    Ok(v.get("value").cloned().unwrap_or(v))
}

/// Delete (cancel) a personal account's event, as Teams for personal use
/// does.
async fn personal_event_delete(client: &TeamsClient, id: &str) -> Result<()> {
    if id.is_empty() {
        bail!("No event id");
    }
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/events"),
        crate::auth::token_hosts::Audience::Teams,
        &[id],
        &[],
    )?;
    let r = client
        .http()
        .delete(url)
        .headers(mt_headers(client, &token))
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!("The meeting wasn't cancelled ({status})");
    }
    Ok(())
}

/// An invitee's Remove from calendar (a cancelled meeting's), as Teams for
/// personal use does it (captured 2026-11-29, TASK-0394 and TASK-0397):
/// `DELETE {mt}/v2.0/me/calendars/events/{id}`, 204, where the event page
/// names the event by its iCalUID and the card by its objectId; the
/// organizer and other attendees are left alone.
pub async fn personal_remove_from_calendar(client: &TeamsClient, id: &str) -> Result<()> {
    if id.is_empty() {
        bail!("No event id");
    }
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = personal_event_url(&base, id)?;
    let r = client
        .http()
        .delete(url)
        .headers(mt_headers(client, &token))
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!("The event wasn't removed ({status})");
    }
    Ok(())
}

/// [`event_detail`] for a personal account, from its middle-tier event.
async fn personal_event_detail(client: &TeamsClient, id: &str) -> Result<serde_json::Value> {
    Ok(personal_detail_json(id, &personal_event(client, id).await?))
}

fn personal_detail_json(id: &str, v: &serde_json::Value) -> serde_json::Value {
    let s = |o: &serde_json::Value, k: &str| {
        o.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let attendees: Vec<Attendee> = v
        .get("attendees")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter(|a| s(a, "type") != "Organizer")
        .map(|a| Attendee {
            name: s(a, "name"),
            address: s(a, "address"),
            kind: s(a, "type").to_ascii_lowercase(),
            mri: a
                .get("mri")
                .and_then(|m| m.as_str())
                .map(personal_mri)
                .unwrap_or_default(),
            // (The event's answer is under `status`.)
            response: match a
                .pointer("/status/response")
                .and_then(|r| r.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| s(a, "response"))
                .as_str()
            {
                "Accept" | "Accepted" => "accepted".into(),
                "Tentative" | "TentativelyAccepted" => "tentativelyAccepted".into(),
                "Decline" | "Declined" => "declined".into(),
                _ => "none".into(),
            },
            ..Default::default()
        })
        .collect();
    serde_json::json!({
        "id": id,
        // Shown as rich text (the event page and form): through the one
        // sanitizer for HTML from outside (an invite's organizer wrote it).
        "body_html": crate::html_safe::sanitize(&s(v, "bodyContent")),
        "attendees": attendees,
        // (The middle tier's repeat isn't the form's Graph shape; the form
        // shows none and a save keeps the event's own.)
        "recurrence": serde_json::Value::Null,
        "conference_id": s(v, "teamsVtcConferenceId"),
        "created": "",
        "reminder": if v.get("isReminderSet").and_then(|r| r.as_bool()).unwrap_or(true) {
            v.get("reminderMinutesBeforeStart").and_then(|m| m.as_i64()).unwrap_or(15)
        } else {
            -1
        },
        "response_requested": v.get("isResponseRequested").and_then(|r| r.as_bool()).unwrap_or(true),
        "hide_attendees": false,
    })
}

/// [`send_event_update`] for a personal account, as Teams for personal
/// use saves its event page (captured 2026-11-28): `PUT
/// {mt}/v2.0/me/calendars/events/{objectId}?isOnlineMeeting=false` with
/// `{"updatedCalendarEvent": …}`, the form's event plus the event's own
/// ids and meeting links (204).
async fn personal_event_update(client: &TeamsClient, id: &str, form: &MeetingForm) -> Result<()> {
    if form.scope == "following" {
        bail!("Editing this and all following events isn't available for this account");
    }
    let mut id = id.to_string();
    let mut cur = personal_event(client, &id).await?;
    // All events in the series: the series' own event.
    if form.scope == "series"
        && let Some(master) = cur
            .get("seriesMasterId")
            .and_then(|m| m.as_str())
            .filter(|m| !m.is_empty())
            .map(str::to_string)
    {
        cur = personal_event(client, &master).await?;
        id = master;
    }
    let id = id.as_str();
    // A series edit opened from an occurrence carries that occurrence's
    // dates: the form's time of day and length go onto the series' own
    // first date (as the work path's update does).
    let rebased;
    let form = if form.scope == "series"
        && let Some(f) = on_series_date(form, &cur)
    {
        rebased = f;
        &rebased
    } else {
        form
    };
    let config = crate::config::Config::load()?;
    let me = Me {
        name: config.display_name().unwrap_or_default(),
        mail: cur
            .get("organizerAddress")
            .and_then(|a| a.as_str())
            .unwrap_or_default()
            .to_string(),
        mri: config.self_mri().unwrap_or_default(),
    };
    let body = personal_update_body(form, &me, &cur)?;
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/events"),
        crate::auth::token_hosts::Audience::Teams,
        &[id],
        &[("isOnlineMeeting", "false")],
    )?;
    let r = client
        .http()
        .put(url)
        .headers(mt_headers(client, &token))
        .json(&body)
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!("The event wasn't updated ({status})");
    }
    Ok(())
}

/// A personal account's event settings (show as, reminder, privacy,
/// response requests, categories) saved through the middle tier: the event
/// as it is with those fields changed, sent as Teams for personal use saves
/// its event page.
async fn personal_event_patch(
    client: &TeamsClient,
    id: &str,
    patch: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    let cur = personal_event(client, id).await?;
    let body = personal_patch_body(&cur, patch);
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/events"),
        crate::auth::token_hosts::Audience::Teams,
        &[id],
        &[("isOnlineMeeting", "false")],
    )?;
    let r = client
        .http()
        .put(url)
        .headers(mt_headers(client, &token))
        .json(&body)
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!("The event wasn't updated ({status})");
    }
    Ok(())
}

/// The middle tier's update for [`personal_event_patch`]: Graph's field
/// names in `patch` mapped onto the middle tier's event.
fn personal_patch_body(
    cur: &serde_json::Value,
    patch: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Value {
    let mut ev = serde_json::Map::new();
    for k in [
        "subject",
        "location",
        "bodyContent",
        "startTime",
        "endTime",
        "isAllDayEvent",
        "attendees",
        "organizerName",
        "doNotForward",
        "eventTimeZone",
        "utcOffset",
        "isAppointment",
        "showAs",
        "isOrganizer",
        "isPrivate",
        "isResponseRequested",
        "isReminderSet",
        "reminderMinutesBeforeStart",
        "categories",
        "objectId",
        "iCalUID",
        "schedulingServiceUpdateUrl",
        "skypeTeamsData",
        "eventType",
        "eventRecurrencePattern",
        "eventRecurrenceRange",
    ] {
        if let Some(v) = cur.get(k).filter(|v| !v.is_null()) {
            ev.insert(k.into(), v.clone());
        }
    }
    let upper_first = |t: &str| {
        let mut c = t.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect::<String>())
            .unwrap_or_default()
    };
    for (k, v) in patch {
        match k.as_str() {
            "showAs" => {
                ev.insert(
                    "showAs".into(),
                    upper_first(v.as_str().unwrap_or("busy")).into(),
                );
            }
            "sensitivity" => {
                ev.insert("isPrivate".into(), (v.as_str() == Some("private")).into());
            }
            "isReminderOn" => {
                ev.insert("isReminderSet".into(), v.clone());
            }
            "responseRequested" => {
                ev.insert("isResponseRequested".into(), v.clone());
            }
            "reminderMinutesBeforeStart" | "categories" => {
                ev.insert(k.clone(), v.clone());
            }
            _ => {}
        }
    }
    serde_json::json!({ "updatedCalendarEvent": ev })
}

/// `form` with its start and end moved onto the date the series `master`
/// starts on, keeping the form's time of day and length.
fn on_series_date(form: &MeetingForm, master: &serde_json::Value) -> Option<MeetingForm> {
    let fs = crate::clock::parse_rfc3339(&form.start).ok()?;
    let fe = crate::clock::parse_rfc3339(&form.end).ok()?;
    let ms = crate::clock::parse_instant(master.get("startTime")?.as_str()?)?;
    let (start, end) = on_series_day(&fs, &fe, ms, &form_zone(form))?;
    let mut f = form.clone();
    f.start = crate::clock::rfc3339_in(&start);
    f.end = crate::clock::rfc3339_in(&end);
    Some(f)
}

/// The zone the form's times are wall-clock times in: the middle tier's
/// name for your zone it sends ("PacificSt"), else the system's.
fn form_zone(form: &MeetingForm) -> jiff::tz::TimeZone {
    super::events_tz::zone_named(&form.time_zone).unwrap_or_else(crate::clock::local_zone)
}

/// A series' time of day kept on another date: the form's start (an
/// occurrence's) and its length moved onto the day `master` (the series'
/// start) falls on, both read in the series' zone `tz`. A series keeps its
/// wall-clock time across DST changes, so a summer occurrence's 10:00
/// is a winter start's 10:00, not the summer offset's 09:00.
fn on_series_day(
    fs: &jiff::ZonedDateTime,
    fe: &jiff::ZonedDateTime,
    master: jiff::Timestamp,
    tz: &jiff::tz::TimeZone,
) -> Option<(jiff::ZonedDateTime, jiff::ZonedDateTime)> {
    let wall = fs.timestamp().to_zoned_datetime(tz.clone());
    let master = master.to_zoned_datetime(tz.clone());
    let dt = master.date().to_datetime(wall.time());
    let start = match tz.to_ambiguous_timestamp(dt).offset() {
        // A time the day's fall-back change repeats: the reading at the
        // series' own offset (a series that starts in the repeated hour's
        // second pass stays there), else the earlier one.
        jiff::tz::AmbiguousOffset::Fold { before, after } => {
            let o = if after == master.offset() {
                after
            } else {
                before
            };
            o.to_timestamp(dt)
                .ok()
                .map(|t| t.to_zoned_datetime(tz.clone()))
        }
        // A time the day's spring-forward change skips: the moment it
        // would have been.
        _ => crate::clock::earliest(tz, dt).or_else(|| {
            tz.to_ambiguous_timestamp(dt)
                .compatible()
                .ok()
                .map(|t| t.to_zoned_datetime(tz.clone()))
        }),
    }?;
    let end = start
        .timestamp()
        .checked_add(fe.duration_since(fs))
        .ok()?
        .to_zoned_datetime(tz.clone());
    Some((start, end))
}

/// A personal account's MRI as Teams writes it: `8:live:.cid.` and the
/// cid in hex without leading zeros (the calendar pads it to 16 digits).
pub fn personal_mri(mri: &str) -> String {
    match mri.strip_prefix("8:live:.cid.") {
        Some(cid) if !cid.is_empty() && cid.chars().all(|c| c.is_ascii_hexdigit()) => {
            let t = cid.trim_start_matches('0');
            format!("8:live:.cid.{}", if t.is_empty() { "0" } else { t })
        }
        _ => mri.to_string(),
    }
}

fn personal_update_body(
    form: &MeetingForm,
    me: &Me,
    cur: &serde_json::Value,
) -> Result<serde_json::Value> {
    let mut ev = mt_event(form, me, None)?;
    if let Some(o) = ev.as_object_mut() {
        o.remove("clientOptimisticEventId");
        o.remove("meetingTemplateId");
        o.remove("sensitivityLabelId");
        // The details as they were unless the form changed them (the join
        // block lives in them).
        if !form.body_changed
            && let Some(b) = cur.get("bodyContent")
        {
            o.insert("bodyContent".into(), b.clone());
        }
        // The event's own ids and links, and the settings the form doesn't
        // edit (reminder, privacy, response requests): as they were.
        for k in [
            "objectId",
            "iCalUID",
            "schedulingServiceUpdateUrl",
            "skypeTeamsData",
            "isAppointment",
            "isPrivate",
            "isReminderSet",
            "reminderMinutesBeforeStart",
            "isResponseRequested",
            "doNotForward",
            "seriesMasterId",
        ] {
            if let Some(v) = cur.get(k) {
                o.insert(k.into(), v.clone());
            }
        }
        // A series keeps its type and repeat unless the form changed it.
        if form.recurrence.is_none() || !form.recurrence_changed {
            for k in [
                "eventType",
                "eventRecurrencePattern",
                "eventRecurrenceRange",
            ] {
                if let Some(v) = cur.get(k).filter(|v| !v.is_null()) {
                    o.insert(k.into(), v.clone());
                }
            }
        } else if form.recurrence_kept {
            // Its own rule as read (TASK-1015, TASK-1065): the pattern and
            // the range's kind as they were, with the form's moved start,
            // count, dates or end; without a repeat to keep, nothing is sent
            // rather than the form's lossy reading.
            let (Some(t), Some(p), Some(r)) = (
                cur.get("eventType").filter(|v| !v.is_null()),
                cur.get("eventRecurrencePattern").filter(|v| v.is_object()),
                cur.get("eventRecurrenceRange").filter(|v| v.is_object()),
            ) else {
                bail!(KEPT_REPEAT_REFUSED);
            };
            let range = mt_kept_range(
                r,
                o.get("eventRecurrenceRange")
                    .unwrap_or(&serde_json::Value::Null),
                form.recurrence_range_set,
            );
            let pattern = mt_kept_pattern(
                p,
                o.get("eventRecurrencePattern")
                    .unwrap_or(&serde_json::Value::Null),
                o.get("eventRecurrenceRange")
                    .unwrap_or(&serde_json::Value::Null),
                form.recurrence_interval_set,
                form.recurrence_start_set,
            )?;
            o.insert("eventType".into(), t.clone());
            o.insert("eventRecurrencePattern".into(), pattern);
            o.insert("eventRecurrenceRange".into(), range);
        }
        // The invitees: the form's once it holds the event's own (it was
        // filled from them); else the event's are kept beside any added,
        // so a save that never loaded them doesn't drop them.
        // (By address, or a Teams contact by MRI.)
        let address = |a: &serde_json::Value| {
            let addr = a
                .get("address")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if addr.is_empty() {
                personal_mri(a.get("mri").and_then(|x| x.as_str()).unwrap_or_default())
                    .to_ascii_lowercase()
            } else {
                addr
            }
        };
        let current: Vec<serde_json::Value> = cur
            .get("attendees")
            .and_then(|a| a.as_array())
            .into_iter()
            .flatten()
            .filter(|a| a.get("type").and_then(|t| t.as_str()) != Some("Organizer"))
            .cloned()
            .map(|mut a| {
                // The event names a Teams contact by a zero-padded cid
                // ("8:live:.cid.0ca2…"), which the save can't resolve
                // (FailedToInviteFewAttendees, Teams on the web too,
                // 2026-11-29): their MRI as Teams writes it.
                if let Some(m) = a.get("mri").and_then(|m| m.as_str()).map(personal_mri) {
                    a["mri"] = m.into();
                }
                a
            })
            .collect();
        let in_form: Vec<String> = form
            .attendees
            .iter()
            .map(|a| {
                if a.address.is_empty() {
                    personal_mri(&a.mri).to_ascii_lowercase()
                } else {
                    a.address.to_ascii_lowercase()
                }
            })
            .filter(|k| !k.is_empty())
            .collect();
        let loaded = current.iter().any(|a| in_form.contains(&address(a)));
        if !loaded && let Some(list) = o.get_mut("attendees").and_then(|a| a.as_array_mut()) {
            for a in current {
                if !in_form.contains(&address(&a)) {
                    list.push(a);
                }
            }
        }
    }
    Ok(serde_json::json!({ "updatedCalendarEvent": ev }))
}

/// A personal account's events overlapping `[start, end)`, as Teams for
/// personal use reads them: `GET {mt}/v2.0/me/calendars/default/calendarView
/// ?StartDate=…&EndDate=…&shouldDecryptData=false` (its Outlook.com
/// calendar; captured 2026-11-28).
async fn personal_calendar_view(
    client: &TeamsClient,
    start: &str,
    end: &str,
) -> Result<Vec<CalendarEvent>> {
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/default/calendarView"),
        crate::auth::token_hosts::Audience::Teams,
        &[],
        &[
            ("StartDate", start),
            ("EndDate", end),
            ("shouldDecryptData", "false"),
        ],
    )?;
    let req = client.http().get(url);
    let v: serde_json::Value = client
        .middle_tier_auth(req, &token)
        .send_guarded()
        .await?
        .error_for_status()
        .context("Calendar")?
        .json()
        .await
        .context("Calendar reply")?;
    Ok(parse_mt_events(&v))
}

/// Graph's event type for the middle tier's `eventType`.
fn personal_event_type(t: &str) -> &'static str {
    match t {
        "Occurrence" => "occurrence",
        "Exception" => "exception",
        "SeriesMaster" | "RecurringMaster" => "seriesMaster",
        _ => "singleInstance",
    }
}

/// An all-day event's date as a floating local midnight
/// ("2026-11-27T00:00:00"): the date as written when the time is its own
/// midnight ("2026-11-27T00:00:00+00:00" is the 27th everywhere), else
/// the date the moment falls on here (a local midnight sent in UTC).
fn all_day_date(t: &str) -> String {
    let Ok(z) = crate::clock::parse_rfc3339(t) else {
        return t
            .split('.')
            .next()
            .unwrap_or(t)
            .trim_end_matches('Z')
            .to_string();
    };
    let date = if z.time() == jiff::civil::Time::midnight() {
        z.date()
    } else {
        crate::clock::local(z.timestamp()).date()
    };
    crate::clock::format(
        date.to_datetime(jiff::civil::Time::midnight()),
        "%Y-%m-%dT%H:%M:%S",
    )
}

/// The event a create call answered with, as the calendar shows it
/// (TASK-0768): the middle tier's (its objectId) or Graph's (an id and a
/// start), with what the form sent that the answer leaves out (the
/// invitees; you organise it). None for another of your calendars (its own
/// reads show it), for a channel meeting (the answer is the team's
/// calendar's event, which your calendar's reads don't name: they bring
/// your copy), for a series (the answer is its master; reads show its
/// occurrences, under ids and iCalUIds of their own) or an answer without
/// an event.
pub fn created_event(v: &serde_json::Value, form: &MeetingForm) -> Option<CalendarEvent> {
    if !form.calendar_id.is_empty() || form.channel.is_some() || form.recurrence.is_some() {
        return None;
    }
    let list = serde_json::json!({ "value": [v] });
    let mut e = if v.get("objectId").is_some_and(|x| x.is_string()) {
        parse_mt_events(&list).into_iter().next()
    } else if v.get("id").is_some_and(|x| x.is_string()) && v.get("start").is_some() {
        parse_events(&list).into_iter().next()
    } else {
        None
    }?;
    // (A work account's copy under Graph's immutable id, as its reads and
    // actions name it: [`with_immutable_id`].)
    if let Some(id) = v
        .get("immutableId")
        .and_then(|x| x.as_str())
        .filter(|x| !x.is_empty())
    {
        e.id = id.to_string();
    }
    e.is_organizer = true;
    if e.attendees.is_empty() {
        e.attendees = form
            .attendees
            .iter()
            .map(|a| Attendee {
                name: a.name.clone(),
                address: a.address.clone(),
                kind: a.kind.to_lowercase(),
                response: "none".into(),
                mri: a.mri.clone(),
                ..Default::default()
            })
            .collect();
    }
    Some(e)
}

/// The middle tier's calendar events (Teams free's calendarView).
fn parse_mt_events(v: &serde_json::Value) -> Vec<CalendarEvent> {
    let s = |e: &serde_json::Value, k: &str| {
        e.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    // "2026-11-27T19:00:00+00:00" -> "2026-11-27T19:00:00Z".
    let utc = |t: String| {
        crate::clock::parse_instant(&t)
            .map(|i| crate::clock::format(i, "%Y-%m-%dT%H:%M:%SZ"))
            .unwrap_or(t)
    };
    let lower_first = |t: String| -> String {
        let mut c = t.chars();
        c.next()
            .map(|f| f.to_lowercase().chain(c).collect())
            .unwrap_or_default()
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .map(|e| {
            let flag = |k: &str| e.get(k).and_then(|b| b.as_bool()).unwrap_or(false);
            // (The middle tier's own name for it, and Graph's.)
            let all_day = flag("isAllDayEvent") || flag("isAllDay");
            let response = match s(e, "myResponseType").as_str() {
                "Organizer" => "organizer",
                "Accept" | "Accepted" => "accepted",
                "Tentative" | "TentativelyAccepted" => "tentativelyAccepted",
                "Decline" | "Declined" => "declined",
                "NotResponded" => "notResponded",
                _ => "none",
            };
            CalendarEvent {
                id: s(e, "objectId"),
                subject: s(e, "subject"),
                // An all-day event's dates are its own days (floating local
                // midnights, as the work calendar's are), not UTC instants.
                start_utc: if all_day {
                    all_day_date(&s(e, "startTime"))
                } else {
                    utc(s(e, "startTime"))
                },
                end_utc: if all_day {
                    all_day_date(&s(e, "endTime"))
                } else {
                    utc(s(e, "endTime"))
                },
                is_all_day: all_day,
                location: s(e, "location"),
                organizer: s(e, "organizerName"),
                organizer_address: s(e, "organizerAddress"),
                is_online_meeting: flag("isOnlineMeeting"),
                join_url: Some(s(e, "skypeTeamsMeetingUrl")).filter(|u| !u.is_empty()),
                show_as: lower_first(s(e, "showAs")),
                preview: s(e, "bodyPreview"),
                is_organizer: flag("isOrganizer"),
                ical_uid: s(e, "iCalUID"),
                event_type: personal_event_type(&s(e, "eventType")).into(),
                series_master_id: s(e, "seriesMasterId"),
                response: response.into(),
                response_requested: flag("isResponseRequested"),
                is_cancelled: flag("isCancelled"),
                // (Graph's names for the middle tier's isPrivate, so the form
                // and the menu can show and clear it.)
                sensitivity: if flag("isPrivate") {
                    "private"
                } else {
                    "normal"
                }
                .into(),
                chat_id: e
                    .pointer("/skypeTeamsDataObject/cid")
                    .and_then(|c| c.as_str())
                    .filter(|c| c.starts_with("19:"))
                    .unwrap_or_default()
                    .to_string(),
                categories: e
                    .get("categories")
                    .and_then(|c| c.as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_string))
                    .collect(),
                ..Default::default()
            }
        })
        .collect()
}

/// A channel meeting you set up, as Teams' calendar treats it: Graph's
/// copy in your calendar names the team as its organizer (isOrganizer
/// false), and the meeting's SkypeTeamsProperties name you (`uid`). Teams
/// shows you as the organizer and opens its editable page; the team's
/// address is kept as `group_address`.
/// Whether an event's SkypeTeamsProperties put it in a channel (its `cid`
/// a channel's thread, not a meeting chat's).
/// An invitation's organizer as Teams' meeting apps name them: `{mri:
/// "8:orgid:<id>", name, address}` from Graph's user by the event's
/// organizer address, or null.
async fn invitation_organizer(client: &TeamsClient, v: &serde_json::Value) -> serde_json::Value {
    let address = v
        .pointer("/organizer/emailAddress/address")
        .and_then(|a| a.as_str())
        .unwrap_or_default();
    if !address.contains('@') || address.contains(['/', '?', '#']) {
        return serde_json::Value::Null;
    }
    let path = format!(
        "/users/{}?$select=id,displayName,mail",
        super::tabs::encode_uri_component(address)
    );
    let u: serde_json::Value = match client.graph_get(&path).await {
        Ok(r) => r.json().await.unwrap_or_default(),
        Err(e) => {
            tracing::debug!("Invitation organizer: {e:#}");
            return serde_json::Value::Null;
        }
    };
    match u
        .get("id")
        .and_then(|i| i.as_str())
        .filter(|i| uuid::Uuid::parse_str(i).is_ok())
    {
        Some(id) => serde_json::json!({
            "mri": format!("8:orgid:{id}"),
            "name": u["displayName"],
            "address": u.get("mail").filter(|m| m.is_string()).cloned().unwrap_or_else(|| serde_json::json!(address)),
        }),
        None => serde_json::Value::Null,
    }
}

/// The meeting's chat thread from its SkypeTeamsProperties (`cid`):
/// "19:…@thread.v2" (a channel's @thread.tacv2 / @thread.skype), or "" when
/// it has none. An invitation's page reads the meeting's tabs from it
/// (TASK-0863).
fn teams_thread(e: &serde_json::Value) -> String {
    let props: serde_json::Value = e
        .pointer("/singleValueExtendedProperties/0/value")
        .and_then(|v| v.as_str())
        .and_then(|v| serde_json::from_str(v).ok())
        .unwrap_or_default();
    props
        .get("cid")
        .and_then(|c| c.as_str())
        .filter(|c| {
            c.starts_with("19:")
                && !c.contains(['/', '?', '#', ' '])
                && ["@thread.v2", "@thread.tacv2", "@thread.skype"]
                    .iter()
                    .any(|t| c.ends_with(t))
        })
        .unwrap_or_default()
        .to_string()
}

fn in_a_channel(e: &serde_json::Value) -> bool {
    let props: serde_json::Value = e
        .pointer("/singleValueExtendedProperties/0/value")
        .and_then(|v| v.as_str())
        .and_then(|v| serde_json::from_str(v).ok())
        .unwrap_or_default();
    props
        .get("cid")
        .and_then(|c| c.as_str())
        .is_some_and(|c| c.ends_with("@thread.tacv2") || c.ends_with("@thread.skype"))
}

fn mark_channel_organizer(
    events: &mut [CalendarEvent],
    v: &serde_json::Value,
    client: &TeamsClient,
) {
    let Some(mri) = client.self_mri().filter(|m| !m.is_empty()) else {
        return;
    };
    let raw = v
        .get("value")
        .and_then(|x| x.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();
    set_channel_organizer(
        events,
        raw,
        &mri,
        &client.display_name().unwrap_or_default(),
        &client.user_principal_name().unwrap_or_default(),
    );
}

fn set_channel_organizer(
    events: &mut [CalendarEvent],
    raw: &[serde_json::Value],
    mri: &str,
    name: &str,
    mail: &str,
) {
    for (e, r) in events.iter_mut().zip(raw) {
        // (A cancelled copy stays the cancellation it is.)
        if e.is_organizer
            || e.is_cancelled
            || e.channel_id.is_empty()
            || !super::channel_meetings::teams_uid(r).eq_ignore_ascii_case(mri)
        {
            continue;
        }
        e.is_organizer = true;
        e.group_address = std::mem::take(&mut e.organizer_address);
        let me = e
            .attendees
            .iter()
            .find(|a| !mail.is_empty() && a.address.eq_ignore_ascii_case(mail));
        e.organizer = me
            .map(|a| a.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| name.to_string());
        e.organizer_address = me
            .map(|a| a.address.clone())
            .unwrap_or_else(|| mail.to_string());
        let team = e.group_address.to_lowercase();
        e.attendees.retain(|a| a.address.to_lowercase() != team);
    }
}

/// One of your calendars as Teams' calendar pane lists it, in the groups
/// Teams' hosted calendar (Outlook's GetCalendarFoldersV2) puts them in:
/// My calendars (Calendar, United States holidays, Birthdays, ones you
/// made), your teammates' (`Team: <manager>`), Other calendars (web
/// subscriptions), People's calendars (ones added from the directory),
/// then your Microsoft 365 groups' (Groups).
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct CalendarInfo {
    /// Graph's calendar id, `group:<group id>`, or `linked:<address>` for
    /// someone else's calendar (shown from their free/busy).
    pub id: String,
    pub name: String,
    /// The group's name as Outlook gives it (for a group of your own).
    pub section: String,
    /// The group: "mine" (My calendars), "other" (Other calendars),
    /// "people" (People's calendars), "groups" (Microsoft 365 groups), or
    /// "custom" (any other group, e.g. teammates', named by `section`).
    pub section_kind: String,
    /// The group's id (Outlook's GroupId; "groups" for Microsoft 365 groups).
    pub group_id: String,
    pub is_default: bool,
    /// Its colour (Graph's hexColor; empty for the default).
    pub color: String,
    /// Whether you can share it (Teams' "…" Share lists these).
    pub can_share: bool,
    /// Outlook's entry for it in its group (its ItemId as a REST id) and
    /// its place there (DisplayOrder): Arrange by name moves entries.
    pub entry_id: String,
    pub order: String,
    /// Graph's owner address (someone else's calendar you added).
    #[serde(skip)]
    owner: String,
}

/// One of Outlook's calendar groups as Teams' pane lists them (Show all
/// shows the empty ones too), in Outlook's order (DisplayOrder).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct CalendarGroup {
    /// The group's ItemId (EWS) and change key: Rename and Delete name it
    /// so; reorder takes its REST form.
    pub item_id: String,
    pub change_key: String,
    /// Outlook's GroupId (the calendars' `group_id`).
    pub group_id: String,
    pub name: String,
    /// "mine", "other", "people", "custom" (yours) or "team" (your
    /// teammates', GroupType 4).
    pub kind: String,
    pub order: String,
}

/// Outlook's calendar groups from GetCalendarFoldersV2, in its order.
pub fn calendar_groups_from(owa: &serde_json::Value) -> Vec<CalendarGroup> {
    let mut out: Vec<CalendarGroup> = owa["CalendarGroups"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| CalendarGroup {
            item_id: g
                .pointer("/ItemId/Id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            change_key: g
                .pointer("/ItemId/ChangeKey")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            group_id: g["GroupId"].as_str().unwrap_or_default().to_string(),
            name: g["GroupName"].as_str().unwrap_or_default().to_string(),
            kind: match g["GroupType"].as_i64().unwrap_or(-1) {
                4 => "team".to_string(),
                t => section_kind(t).to_string(),
            },
            order: g["DisplayOrder"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    out.sort_by(|a, b| a.order.cmp(&b.order));
    out
}

/// Arrange by name as Teams' pane does it: the entries in name order, each
/// one not already next moved after the one before it (Outlook's reorder:
/// `PreviousDisplayOrder` the one before, `NextDisplayOrder` the entry now
/// after that one). `entries` are (entry id, order, name). Returns the
/// moves as (entry id, previous, next); `place` gives each move's new
/// order back (the reorder's answer) for the moves after it.
pub fn arrange_moves(
    entries: &[(String, String, String)],
    mut place: impl FnMut(&str, Option<&str>, Option<&str>) -> Option<String>,
) -> Vec<(String, Option<String>, Option<String>)> {
    let mut current: Vec<(String, String)> = entries
        .iter()
        .map(|(i, o, _)| (i.clone(), o.clone()))
        .collect();
    current.sort_by(|a, b| a.1.cmp(&b.1));
    let mut sorted: Vec<&(String, String, String)> = entries.iter().collect();
    sorted.sort_by_key(|e| e.2.to_lowercase());
    let mut prev: Option<String> = None;
    let mut moves = Vec::new();
    for (id, _, _) in sorted {
        // The entry that comes after `prev` now.
        let next = current
            .iter()
            .find(|(_, o)| prev.as_ref().is_none_or(|p| o > p))
            .cloned();
        if next.as_ref().is_some_and(|(i, _)| i == id) {
            prev = next.map(|n| n.1);
            continue;
        }
        let next_order = next.map(|n| n.1);
        let new = place(id, prev.as_deref(), next_order.as_deref());
        moves.push((id.clone(), prev.clone(), next_order));
        let Some(new) = new else { break };
        if let Some(c) = current.iter_mut().find(|(i, _)| i == id) {
            c.1 = new.clone();
        }
        current.sort_by(|a, b| a.1.cmp(&b.1));
        prev = Some(new);
    }
    moves
}

/// Outlook's well-known calendar groups (GetCalendarFoldersV2 GroupType).
fn section_kind(group_type: i64) -> &'static str {
    match group_type {
        0 => "mine",
        1 => "other",
        2 => "people",
        _ => "custom",
    }
}

/// A Graph (REST) id from Outlook's EWS id: the same bytes in URL-safe
/// base64, compared without padding.
fn rest_folder_id(ews: &str) -> String {
    ews.replace('/', "-").replace('+', "_")
}

fn same_id(a: &str, b: &str) -> bool {
    !a.is_empty() && a.trim_end_matches('=') == b.trim_end_matches('=')
}

/// Teams' pane from Outlook's calendar groups and Graph's calendars: each
/// group in Outlook's order, your calendars by their Graph id (matched by
/// folder id, else by name), someone else's as `linked:<address>`.
fn calendars_in_groups(
    graph: &[CalendarInfo],
    owa: &serde_json::Value,
    my_address: &str,
) -> Vec<CalendarInfo> {
    let mut out: Vec<CalendarInfo> = Vec::new();
    let mut used = vec![false; graph.len()];
    for g in owa["CalendarGroups"].as_array().into_iter().flatten() {
        let kind = section_kind(g["GroupType"].as_i64().unwrap_or(-1));
        let group_id = g["GroupId"].as_str().unwrap_or_default();
        let group_name = g["GroupName"].as_str().unwrap_or_default();
        for c in g["Calendars"].as_array().into_iter().flatten() {
            let name = c["CalendarName"].as_str().unwrap_or_default();
            let linked = c["__type"]
                .as_str()
                .is_some_and(|t| t.starts_with("LinkedCalendarEntry"));
            let owner = c["OwnerEmailAddress"].as_str().unwrap_or_default();
            let color = c["HexColorString"]
                .as_str()
                .filter(|h| c["HexColor"].as_i64().unwrap_or(0) != 0 && h.starts_with('#'))
                .unwrap_or_default()
                .to_string();
            let info = |id: String, base: Option<&CalendarInfo>| CalendarInfo {
                id,
                name: name.to_string(),
                section: group_name.to_string(),
                section_kind: kind.to_string(),
                group_id: group_id.to_string(),
                is_default: c["IsDefaultCalendar"].as_bool().unwrap_or(false),
                color: if color.is_empty() {
                    base.map(|b| b.color.clone()).unwrap_or_default()
                } else {
                    color.clone()
                },
                can_share: base.is_some_and(|b| b.can_share),
                entry_id: c
                    .pointer("/ItemId/Id")
                    .and_then(|i| i.as_str())
                    .map(rest_folder_id)
                    .unwrap_or_default(),
                order: c["DisplayOrder"].as_str().unwrap_or_default().to_string(),
                owner: String::new(),
            };
            if linked && !owner.is_empty() && !owner.eq_ignore_ascii_case(my_address) {
                if !out
                    .iter()
                    .any(|o| o.id.eq_ignore_ascii_case(&format!("linked:{owner}")))
                {
                    out.push(info(format!("linked:{}", owner.to_ascii_lowercase()), None));
                }
                continue;
            }
            let folder = c
                .pointer("/CalendarFolderId/Id")
                .and_then(|i| i.as_str())
                .map(rest_folder_id)
                .unwrap_or_default();
            let hit = graph
                .iter()
                .enumerate()
                .find(|(i, x)| !used[*i] && same_id(&x.id, &folder))
                .or_else(|| {
                    graph
                        .iter()
                        .enumerate()
                        .find(|(i, x)| !used[*i] && x.name == name)
                });
            match hit {
                Some((i, base)) => {
                    used[i] = true;
                    out.push(info(base.id.clone(), Some(base)));
                }
                None if !folder.is_empty() => out.push(info(folder, None)),
                None => {}
            }
        }
    }
    // Graph's calendars Outlook didn't group (none expected): My calendars;
    // someone else's are the linked entries above.
    for (i, g) in graph.iter().enumerate() {
        let theirs = !g.owner.is_empty()
            && !my_address.is_empty()
            && !g.owner.eq_ignore_ascii_case(my_address);
        if !used[i] && !theirs && !out.iter().any(|o| o.id == g.id) {
            out.push(g.clone());
        }
    }
    out
}

/// Outlook's calendar groups (GetCalendarFoldersV2, as Teams' hosted
/// calendar asks for them).
async fn calendar_folders() -> Result<serde_json::Value> {
    owa_action(
        "GetCalendarFoldersV2",
        &serde_json::json!({
            "__type": "GetCalendarFoldersRequestV2:#Exchange",
            "ShouldReturnLinkedCalendarEntryV2": false,
            "IncludeOrganizationCalendars": true,
            "Header": { "__type": "JsonRequestHeaders:#Exchange", "RequestServerVersion": "V2018_01_08" },
        }),
    )
    .await
}

/// A Microsoft 365 group's calendar under Groups (`group:<group id>`).
fn group_calendar(id: &str, name: &str) -> CalendarInfo {
    CalendarInfo {
        id: format!("group:{id}"),
        name: name.to_string(),
        section: "Groups".into(),
        section_kind: "groups".into(),
        group_id: "groups".into(),
        ..Default::default()
    }
}

/// Teams' hosted calendar asks Outlook for your groups' sets this way
/// (GetUserUnifiedGroups; its HostedCalendarFunctionalBoot read on winpc
/// and the request captured from it, TASK-0375): your favourites (FilterType 1), then the rest (2), each by
/// SortType 4, newest first.
fn user_unified_groups_request() -> serde_json::Value {
    let set = |filter: i64| serde_json::json!({ "FilterType": filter, "SortType": 4, "SortDirection": "Descending" });
    serde_json::json!({
        "__type": "GetUserUnifiedGroupsJsonRequest:#Exchange",
        "Header": { "__type": "JsonRequestHeaders:#Exchange", "RequestServerVersion": "V2018_01_08" },
        "Body": {
            "__type": "GetUserUnifiedGroupsRequest:#Exchange",
            "RequestedGroupsSets": [set(1), set(2)],
        },
    })
}

/// The Groups section from Outlook's GetUserUnifiedGroups answer as the
/// hosted calendar builds it (HostedCalendarFunctionalBoot, read on winpc
/// 2026-11-27): every set's groups in order (favourites first), each one
/// that has a mail address, a name and a mailbox, once. Outlook already
/// leaves out what Teams doesn't list: for ost-test1, of three unified
/// groups only OST Test Team (Secure Coast Network Solutions is hidden from
/// Outlook clients; OST Test Community isn't returned either). OST reads a
/// group's events from Graph, so it keys them by the directory id.
fn unified_group_calendars(v: &serde_json::Value) -> Vec<CalendarInfo> {
    let mut out: Vec<CalendarInfo> = Vec::new();
    let sets = v
        .pointer("/Body/GroupsSets")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten();
    let text = |g: &serde_json::Value, k: &str| g[k].as_str().unwrap_or_default().to_string();
    for g in sets.flat_map(|s| s["Groups"].as_array().into_iter().flatten()) {
        let (id, name) = (text(g, "ExternalDirectoryObjectId"), text(g, "DisplayName"));
        if id.is_empty()
            || name.is_empty()
            || text(g, "SmtpAddress").is_empty()
            || text(g, "MailboxGuid").is_empty()
        {
            continue;
        }
        let c = group_calendar(&id, &name);
        if !out.iter().any(|o| o.id.eq_ignore_ascii_case(&c.id)) {
            out.push(c);
        }
    }
    out
}

/// Your groups' calendars as Teams lists them: Outlook's
/// GetUserUnifiedGroups (with a browser sign-in), else Graph's unified
/// groups you're a member of, without the ones hidden from Outlook clients
/// (Graph gives `hideFromOutlookClients` only for one group at a time).
async fn group_calendars(client: &TeamsClient) -> Vec<CalendarInfo> {
    if crate::auth::oauth::browser_sign_in() {
        match owa_action("GetUserUnifiedGroups", &user_unified_groups_request()).await {
            Ok(v) if v.pointer("/Body/GroupsSets").is_some() => return unified_group_calendars(&v),
            Ok(_) => tracing::debug!("calendar groups: GetUserUnifiedGroups gave no sets"),
            Err(e) => tracing::debug!("calendar groups: {e:#}"),
        }
    }
    let Ok(r) = client
        .graph_get("/me/memberOf/microsoft.graph.group?$select=id,displayName,groupTypes&$top=100")
        .await
    else {
        return Vec::new();
    };
    let Ok(g) = r.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let unified: Vec<CalendarInfo> = g["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| {
            x["groupTypes"]
                .as_array()
                .is_some_and(|t| t.iter().any(|t| t.as_str() == Some("Unified")))
        })
        .map(|x| {
            group_calendar(
                x["id"].as_str().unwrap_or_default(),
                x["displayName"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    let hidden = futures::future::join_all(unified.iter().map(|c| async move {
        let id = c.id.trim_start_matches("group:");
        let r = client
            .graph_get(&format!("/groups/{id}?$select=hideFromOutlookClients"))
            .await
            .ok()?;
        r.json::<serde_json::Value>().await.ok()?["hideFromOutlookClients"].as_bool()
    }))
    .await;
    unified
        .into_iter()
        .zip(hidden)
        .filter(|(_, h)| *h != Some(true))
        .map(|(c, _)| c)
        .collect()
}

pub async fn calendars(client: &TeamsClient) -> Result<Vec<CalendarInfo>> {
    Ok(calendars_and_groups(client).await?.0)
}

/// Your calendars and Outlook's calendar groups (empty with a Graph-only
/// sign-in).
pub async fn calendars_and_groups(
    client: &TeamsClient,
) -> Result<(Vec<CalendarInfo>, Vec<CalendarGroup>)> {
    let mut groups = Vec::new();
    let v: serde_json::Value = client
        .graph_get(
            "/me/calendars?$select=id,name,hexColor,isDefaultCalendar,canShare,owner&$top=100",
        )
        .await?
        .json()
        .await?;
    let mut out: Vec<CalendarInfo> = v["value"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| CalendarInfo {
            id: c["id"].as_str().unwrap_or_default().to_string(),
            name: c["name"].as_str().unwrap_or_default().to_string(),
            section: "My calendars".into(),
            section_kind: "mine".into(),
            group_id: String::new(),
            is_default: c["isDefaultCalendar"].as_bool().unwrap_or(false),
            color: c["hexColor"].as_str().unwrap_or_default().to_string(),
            can_share: c["canShare"].as_bool().unwrap_or(false),
            entry_id: String::new(),
            order: String::new(),
            owner: c["owner"]["address"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        })
        .collect();
    // Outlook's groups (with a browser sign-in): the pane as Teams shows it.
    if crate::auth::oauth::browser_sign_in() {
        match calendar_folders().await {
            Ok(owa) => {
                let me = client.user_principal_name().unwrap_or_default();
                out = calendars_in_groups(&out, &owa, &me);
                groups = calendar_groups_from(&owa);
            }
            Err(e) => tracing::debug!("calendar groups: {e:#}"),
        }
    }
    out.extend(group_calendars(client).await);
    Ok((out, groups))
}

/// A calendar group's More options (Teams' pane, captured in Teams on the
/// web 2026-12-09): New calendar group (`CreateCalendarGroup`
/// `{newGroupName}`), Rename (`RenameCalendarGroup` `{groupId: ItemId,
/// newGroupName}`), Delete (`DeleteCalendarGroup` `{groupId}`), and Move
/// up / Move down (`POST outlook/api/v2.0/me/calendarGroups/{id}/reorder`
/// with the neighbours' `PreviousDisplayOrder` / `NextDisplayOrder`).
pub async fn calendar_group_action(op: &str, a: &serde_json::Value) -> Result<serde_json::Value> {
    let s = |k: &str| a[k].as_str().unwrap_or_default().trim().to_string();
    let id_ok = |id: &str| {
        !id.is_empty()
            && id.len() < 400
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+/=-_".contains(&b))
    };
    match op {
        "createGroup" | "renameGroup" => {
            let name = s("name");
            anyhow::ensure!(
                !name.is_empty() && name.chars().count() <= 255,
                "A group needs a name"
            );
            if op == "createGroup" {
                return owa_group_answer(
                    owa_action(
                        "CreateCalendarGroup",
                        &serde_json::json!({ "newGroupName": name }),
                    )
                    .await?,
                );
            }
            anyhow::ensure!(id_ok(&s("id")) && id_ok(&s("changeKey")), "Not a group");
            owa_group_answer(
                owa_action(
                    "RenameCalendarGroup",
                    &serde_json::json!({ "groupId": { "__type": "ItemId:#Exchange", "Id": s("id"), "ChangeKey": s("changeKey") }, "newGroupName": name }),
                )
                .await?,
            )
        }
        "deleteGroup" => {
            anyhow::ensure!(id_ok(&s("id")), "Not a group");
            owa_group_answer(
                owa_action(
                    "DeleteCalendarGroup",
                    &serde_json::json!({ "groupId": s("id") }),
                )
                .await?,
            )
        }
        "moveGroup" | "moveCalendar" => {
            let id = rest_folder_id(&s("id"));
            anyhow::ensure!(id_ok(&id), "Not a group");
            let what = if op == "moveGroup" {
                "calendarGroups"
            } else {
                "calendars"
            };
            outlook_rest_post(
                &format!("/api/v2.0/me/{what}/{id}/reorder"),
                &reorder_body(a["prev"].as_str(), a["next"].as_str()),
            )
            .await
        }
        "arrangeGroup" => {
            let entries: Vec<(String, String, String)> = a["calendars"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| (s_of(c, "entry_id"), s_of(c, "order"), s_of(c, "name")))
                .filter(|(i, o, _)| id_ok(i) && !o.is_empty())
                .collect();
            // One move at a time: each waits for its new order, which the
            // ones after it are placed by.
            let mut list = entries.clone();
            let mut moved = 0;
            loop {
                let mut first = None;
                arrange_moves(&list, |id, p, n| {
                    first = Some((id.to_string(), p.map(str::to_string), n.map(str::to_string)));
                    None
                });
                let Some((id, p, n)) = first else { break };
                anyhow::ensure!(moved < entries.len(), "Arrange by name didn't settle");
                let answer = outlook_rest_post(
                    &format!("/api/v2.0/me/calendars/{}/reorder", rest_folder_id(&id)),
                    &reorder_body(p.as_deref(), n.as_deref()),
                )
                .await?;
                let new = answer["DisplayOrder"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                anyhow::ensure!(!new.is_empty(), "Outlook didn't say where it went");
                if let Some(e) = list.iter_mut().find(|e| e.0 == id) {
                    e.1 = new;
                }
                moved += 1;
            }
            Ok(serde_json::json!({ "moved": moved }))
        }
        _ => bail!("Not a group action: {op}"),
    }
}

fn s_of(v: &serde_json::Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

fn reorder_body(prev: Option<&str>, next: Option<&str>) -> serde_json::Value {
    let mut b = serde_json::Map::new();
    let hex = |o: &str| !o.is_empty() && o.len() < 64 && o.bytes().all(|c| c.is_ascii_hexdigit());
    if let Some(p) = prev.filter(|p| hex(p)) {
        b.insert("PreviousDisplayOrder".into(), p.into());
    }
    if let Some(n) = next.filter(|n| hex(n)) {
        b.insert("NextDisplayOrder".into(), n.into());
    }
    serde_json::Value::Object(b)
}

/// Outlook's group actions answer `{WasSuccessful, ErrorCode}`.
fn owa_group_answer(v: serde_json::Value) -> Result<serde_json::Value> {
    if v["WasSuccessful"].as_bool() == Some(false) {
        bail!("Outlook refused it ({})", v["ErrorCode"]);
    }
    Ok(v)
}

/// A POST to Outlook's REST API as the hosted calendar sends it (its
/// token, mailbox anchor and browser User-Agent).
async fn outlook_rest_post(path: &str, body: &serde_json::Value) -> Result<serde_json::Value> {
    anyhow::ensure!(
        path.starts_with("/api/v2.0/me/") && !path.contains(".."),
        "Not an Outlook path"
    );
    outlook_ready().await;
    let (token, _) = crate::auth::oauth::brokered_token(
        HOSTED_CALENDAR_APP,
        "https://outlook.office.com",
        "https://outlook.office.com/.default",
        None,
    )
    .await?;
    let cfg = crate::config::Config::load().ok();
    let tenant = cfg.as_ref().and_then(|c| c.tenant_id()).unwrap_or_default();
    let anchor = cfg
        .as_ref()
        .and_then(|c| c.object_id())
        .map(|o| format!("OID:{o}@{tenant}"))
        .unwrap_or_default();
    let resp = crate::auth::token_hosts::http_client()
        .post(format!("https://outlook.office.com{path}"))
        .bearer_auth(token)
        .header("x-anchormailbox", anchor)
        .header("user-agent", OWA_USER_AGENT)
        // (Outlook's reorder needs its ReorderCalendars behaviour, as the
        // page asks for it.)
        .header(
            "prefer",
            "exchange.behavior=\"ReorderCalendars\", IdType=\"ImmutableId\"",
        )
        .json(body)
        .send_guarded()
        .await
        .context("Outlook didn't answer")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!(
            "Outlook said {status}: {}",
            text.chars().take(200).collect::<String>()
        );
    }
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

/// Events overlapping `[start, end)` in one of your calendars, or a group's.
pub async fn calendar_view_of(
    client: &TeamsClient,
    calendar: &str,
    start: &str,
    end: &str,
) -> Result<Vec<CalendarEvent>> {
    if let Some(address) = calendar.strip_prefix("linked:") {
        let mut events = free_busy_of(client, address, start, end).await?;
        for e in &mut events {
            e.calendar_id = calendar.to_string();
        }
        return Ok(events);
    }
    let base = match calendar.strip_prefix("group:") {
        Some(g) if !g.is_empty() && g.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') => {
            format!("/groups/{g}/calendarView")
        }
        Some(_) => bail!("Not a group id"),
        None => format!("/me/calendars/{}/calendarView", event_path_id(calendar)?),
    };
    let path = format!(
        "{base}?startDateTime={start}&endDateTime={end}&$top=250&$orderby=start/dateTime\
         &$select=id,subject,start,end,isAllDay,location,organizer,isOnlineMeeting,onlineMeeting,showAs,bodyPreview,isOrganizer,\
         iCalUId,type,seriesMasterId,responseStatus,responseRequested,attendees,isCancelled,categories,sensitivity,allowNewTimeProposals,isDraft"
    );
    let v = calendar_view_get(client, &path).await?;
    let mut events = parse_events(&v);
    for e in &mut events {
        e.calendar_id = calendar.to_string();
    }
    Ok(events)
}

/// Someone else's calendar as Teams shows a person's calendar you added:
/// their free/busy (Teams' hosted calendar asks Outlook's
/// GetUserAvailabilityInternal; Graph's getSchedule gives the same), each
/// block with its show-as and, where they share it, its subject and place.
pub async fn free_busy_of(
    client: &TeamsClient,
    address: &str,
    start: &str,
    end: &str,
) -> Result<Vec<CalendarEvent>> {
    if address.is_empty() || !address.contains('@') || address.contains(['/', '?', '#', ' ']) {
        bail!("Not an address");
    }
    let floating = |t: &str| t.trim_end_matches('Z').to_string();
    let v: serde_json::Value = client
        .graph_post(
            "/me/calendar/getSchedule",
            &serde_json::json!({
                "schedules": [address],
                "startTime": { "dateTime": floating(start), "timeZone": "UTC" },
                "endTime": { "dateTime": floating(end), "timeZone": "UTC" },
                "availabilityViewInterval": 30,
            }),
        )
        .await?
        .json()
        .await?;
    Ok(parse_schedule_items(&v))
}

fn parse_schedule_items(v: &serde_json::Value) -> Vec<CalendarEvent> {
    let utc = |t: &str| {
        let t = t.split('.').next().unwrap_or(t);
        if t.is_empty() || t.ends_with('Z') {
            t.to_string()
        } else {
            format!("{t}Z")
        }
    };
    v["value"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["scheduleItems"].as_array().cloned().unwrap_or_default())
        .map(|i| CalendarEvent {
            subject: i["subject"].as_str().unwrap_or_default().to_string(),
            location: i["location"].as_str().unwrap_or_default().to_string(),
            start_utc: utc(i["start"]["dateTime"].as_str().unwrap_or_default()),
            end_utc: utc(i["end"]["dateTime"].as_str().unwrap_or_default()),
            show_as: i["status"].as_str().unwrap_or("busy").to_string(),
            sensitivity: if i["isPrivate"].as_bool().unwrap_or(false) {
                "private".into()
            } else {
                "normal".into()
            },
            free_busy: true,
            ..Default::default()
        })
        .collect()
}

/// Make a calendar of your own (`POST /me/calendars`), and delete one.
pub async fn create_calendar(client: &TeamsClient, name: &str) -> Result<String> {
    let v: serde_json::Value = client
        .graph_post("/me/calendars", &serde_json::json!({ "name": name }))
        .await?
        .json()
        .await?;
    Ok(v["id"].as_str().unwrap_or_default().to_string())
}

pub async fn delete_calendar(client: &TeamsClient, id: &str) -> Result<()> {
    client
        .graph_delete(&format!("/me/calendars/{}", event_path_id(id)?))
        .await?;
    Ok(())
}

/// The same range from Outlook's own calendar view (GetCalendarView, as
/// Teams' calendar reads it), by item id.
async fn outlook_items(
    start: &str,
    end: &str,
) -> Result<std::collections::HashMap<String, serde_json::Value>> {
    let local = |t: &str| {
        format!(
            "{}.000",
            t.trim_end_matches('Z').split('.').next().unwrap_or(t)
        )
    };
    let body = serde_json::json!({
        "__type": "GetCalendarViewJsonRequest:#Exchange",
        "Header": {
            "__type": "JsonRequestHeaders:#Exchange",
            "RequestServerVersion": "V2018_01_08",
            "TimeZoneContext": { "__type": "TimeZoneContext:#Exchange", "TimeZoneDefinition": { "__type": "TimeZoneDefinitionType:#Exchange", "Id": "UTC" } }
        },
        "Body": {
            "__type": "GetCalendarViewRequest:#Exchange",
            "CalendarId": { "__type": "TargetFolderId:#Exchange", "BaseFolderId": { "__type": "DistinguishedFolderId:#Exchange", "Id": "calendar" } },
            "RangeStart": local(start), "RangeEnd": local(end),
            "ClientSupportsIrm": true, "OptimizeExtendedPropertyLoading": true, "IncludeSkypeTeamsProperties": true
        }
    });
    let v = owa_action("GetCalendarView", &body).await?;
    Ok(v.pointer("/Body/Items")
        .and_then(|i| i.as_array())
        .into_iter()
        .flatten()
        .filter_map(|i| Some((i.pointer("/ItemId/Id")?.as_str()?.to_string(), i.clone())))
        .collect())
}

/// Outlook's view of each event, matched by its immutable id (Graph's is
/// the same id, URL-safe).
fn merge_outlook_items(
    events: &mut [CalendarEvent],
    items: &std::collections::HashMap<String, serde_json::Value>,
) {
    for e in events.iter_mut() {
        let Some(i) = items.get(&ews_id(&e.id)) else {
            continue;
        };
        e.is_meeting = i.get("IsMeeting").and_then(|b| b.as_bool());
        let poll: std::collections::HashMap<&str, &str> = i
            .get("EventPollMetadata")
            .and_then(|m| m.as_str())
            .unwrap_or_default()
            .split('|')
            .filter_map(|kv| kv.split_once(':'))
            .collect();
        if i.get("EventPollFinalizedChoice")
            .is_none_or(|c| c.is_null())
        {
            e.poll_hold = poll.get("Type").copied().unwrap_or_default().to_string();
        }
        e.poll_vote = poll
            .get("VoteType")
            .copied()
            .unwrap_or_default()
            .to_string();
        e.is_desk_booking = i
            .get("CalendarEventClassifications")
            .and_then(|c| c.as_array())
            .is_some_and(|c| c.iter().any(|x| x.as_str() == Some("DeskBooking")));
        e.attendance_mode = i
            .get("RequestedAttendanceMode")
            .and_then(|m| m.as_str())
            .unwrap_or_default()
            .to_string();
        // The charm is `CharmId` in Outlook's view (a number: an event made
        // in Outlook's form, as Teams' New event form, gets the one its
        // title suggests, e.g. 57 Exam for "test", and its `Charm` stays
        // "None"); the tile menu's charm is `Charm`.
        let charm = |v: Option<&serde_json::Value>| match v {
            Some(serde_json::Value::String(c)) if c != "None" && !c.is_empty() && c != "0" => {
                Some(c.clone())
            }
            Some(serde_json::Value::Number(n)) if n.as_i64().is_some_and(|n| n > 0) => {
                Some(n.to_string())
            }
            _ => None,
        };
        e.charm = charm(i.get("CharmId"))
            .or_else(|| charm(i.get("Charm")))
            .unwrap_or_default();
    }
}

/// Set an event's charm, as Teams' calendar does (Outlook's UpdateItem,
/// the item's Charm field).
pub async fn set_charm(id: &str, charm: i64) -> Result<()> {
    let body = serde_json::json!({
        "__type": "UpdateItemJsonRequest:#Exchange",
        "Header": { "__type": "JsonRequestHeaders:#Exchange", "RequestServerVersion": "V2018_01_08" },
        "Body": {
            "__type": "UpdateItemRequest:#Exchange",
            "ItemChanges": [{
                "__type": "ItemChange:#Exchange",
                "ItemId": { "__type": "ItemId:#Exchange", "Id": ews_id(event_path_id(id)?) },
                "Updates": [{
                    "__type": "SetItemField:#Exchange",
                    "Path": { "__type": "PropertyUri:#Exchange", "FieldURI": "Charm" },
                    "Item": { "__type": "CalendarItem:#Exchange", "Charm": charm }
                }]
            }],
            "ConflictResolution": "AlwaysOverwrite",
            "MessageDisposition": "SaveOnly",
            "SendCalendarInvitationsOrCancellations": "SendToNone"
        }
    });
    let v = owa_action("UpdateItem", &body).await?;
    let code = v
        .pointer("/Body/ResponseMessages/Items/0/ResponseCode")
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    if code != "NoError" {
        bail!("Outlook didn't set the charm: {code}");
    }
    Ok(())
}

/// Change what the tile's menu changes on an event of yours: Show as,
/// categories, Private (Graph's showAs, categories, sensitivity).
pub async fn patch_event(client: &TeamsClient, id: &str, patch: &serde_json::Value) -> Result<()> {
    let mut body = serde_json::Map::new();
    // (Outlook's event form also saves the reminder and its Response
    // options' switches as they change.)
    for k in [
        "showAs",
        "categories",
        "sensitivity",
        "isReminderOn",
        "reminderMinutesBeforeStart",
        "responseRequested",
        "hideAttendees",
    ] {
        if let Some(v) = patch.get(k) {
            body.insert(k.into(), v.clone());
        }
    }
    // A dragged event's new times (the calendar's move and resize):
    // `{dateTime, timeZone}` each.
    for k in ["start", "end"] {
        if let Some(v) = patch.get(k) {
            let ok = v["dateTime"]
                .as_str()
                .is_some_and(|t| t.len() >= 16 && t.as_bytes()[..4].iter().all(u8::is_ascii_digit))
                && v["timeZone"].as_str().is_some_and(|z| !z.is_empty());
            if !ok {
                bail!("Not a time: {v}");
            }
            body.insert(
                k.into(),
                serde_json::json!({ "dateTime": v["dateTime"], "timeZone": v["timeZone"] }),
            );
        }
    }
    if body.is_empty() {
        bail!("Nothing to change");
    }
    if client.is_personal() {
        return personal_event_patch(client, id, &body).await;
    }
    client
        .graph_patch(
            &format!("/me/events/{}", event_path_id(id)?),
            &serde_json::Value::Object(body),
        )
        .await?;
    Ok(())
}

/// Create an event in your calendar (`start`/`end` in UTC,
/// `YYYY-MM-DDTHH:MM:SSZ`); with `teams_meeting` it gets a Teams meeting
/// link, as Teams' New meeting does. Attendees are e-mail addresses.
pub async fn create_event(
    client: &TeamsClient,
    subject: &str,
    start: &str,
    end: &str,
    attendees: &[String],
    teams_meeting: bool,
) -> Result<CalendarEvent> {
    let body = new_event_body(subject, start, end, attendees, teams_meeting)?;
    let v: serde_json::Value = client
        .graph_post("/me/events", &body)
        .await?
        .json()
        .await
        .context("Create event reply")?;
    parse_events(&serde_json::json!({ "value": [v] }))
        .into_iter()
        .next()
        .context("Create event reply had no event")
}

/// Change an event's title and time (UTC). For a meeting you organise,
/// Outlook sends the attendees the update.
pub async fn update_event(
    client: &TeamsClient,
    id: &str,
    subject: &str,
    start: &str,
    end: &str,
) -> Result<()> {
    let mut body = new_event_body(subject, start, end, &[], false)?;
    // Leave the invitees as they are.
    if let Some(o) = body.as_object_mut() {
        o.remove("attendees");
    }
    client
        .graph_patch(&format!("/me/events/{}", event_path_id(id)?), &body)
        .await?;
    Ok(())
}

/// Delete an event; for a meeting you organise this cancels it for
/// everyone, as Teams' Delete does.
pub async fn delete_event(client: &TeamsClient, id: &str) -> Result<()> {
    if client.is_personal() {
        return personal_event_delete(client, id).await;
    }
    client
        .graph_delete(&format!("/me/events/{}", event_path_id(id)?))
        .await?;
    Ok(())
}

/// A meeting's calendar event as its Meeting info pane needs it: the body
/// (HTML) and, for a series, its recurrence (Graph's `pattern` and
/// `range`).
#[derive(Debug, Clone, Default)]
pub struct MeetingEvent {
    pub subject: String,
    pub body_html: String,
    pub recurrence: Option<serde_json::Value>,
}

/// Whether `uid` can be an iCalUId: any UID RFC 5545 allows (Exchange's
/// are hex; Google's, Zoom's and other calendars' carry `@`, `-`, `.`
/// and `_`), short of control characters and path dots.
fn ical_uid_ok(uid: &str) -> bool {
    !uid.is_empty()
        && uid.len() <= 1024
        && !uid.chars().any(char::is_control)
        && uid != "."
        && uid != ".."
}

/// Graph's `$filter` for an event by its iCalUId, encoded for the query
/// (its quotes doubled, as an OData string needs).
fn ical_uid_filter(uid: &str) -> Result<String> {
    if !ical_uid_ok(uid) {
        bail!("Not an iCalUId");
    }
    let filter = format!("iCalUId eq '{}'", uid.replace('\'', "''"));
    Ok(url::form_urlencoded::byte_serialize(filter.as_bytes())
        .collect::<String>()
        .replace('+', "%20"))
}

/// Your calendar's event for a meeting, by its iCalUId (Teams' calendar
/// service `userEventUsingICalUId`). For a series this is the series.
pub async fn event_by_ical_uid(
    client: &TeamsClient,
    ical_uid: &str,
) -> Result<Option<MeetingEvent>> {
    let path = format!(
        "/me/events?$filter={}&$select=subject,body,recurrence,type&$top=1",
        ical_uid_filter(ical_uid)?
    );
    let v: serde_json::Value = client
        .graph_get(&path)
        .await?
        .json()
        .await
        .context("Failed to read the meeting's calendar event")?;
    Ok(v.pointer("/value/0").map(|e| MeetingEvent {
        subject: e
            .get("subject")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        body_html: e
            .pointer("/body/content")
            .and_then(|c| c.as_str())
            .unwrap_or_default()
            .to_string(),
        recurrence: e.get("recurrence").filter(|r| !r.is_null()).cloned(),
    }))
}

/// A meeting's invitees from your calendar's event, by its iCalUId: the
/// organizer's address and the attendees with their answers (Teams'
/// useInvitedUsersFromCallingCalendar, which the People pane's "Others
/// invited" lists). None when the meeting isn't in your calendar.
pub async fn meeting_invitees(
    client: &TeamsClient,
    ical_uid: &str,
) -> Result<Option<(String, Vec<Attendee>)>> {
    let path = format!(
        "/me/events?$filter={}&$select=attendees,organizer&$top=1",
        ical_uid_filter(ical_uid)?
    );
    let v: serde_json::Value = client
        .graph_get(&path)
        .await?
        .json()
        .await
        .context("Failed to read the meeting's invitees")?;
    Ok(v.pointer("/value/0").map(invitees_of))
}

/// An event's organizer address and attendees (Graph's event).
pub fn invitees_of(e: &serde_json::Value) -> (String, Vec<Attendee>) {
    let organizer = e
        .pointer("/organizer/emailAddress/address")
        .and_then(|a| a.as_str())
        .unwrap_or_default()
        .to_string();
    (organizer, attendees_of(e))
}

/// Your calendar event's id for a meeting, by its iCalUId (Teams'
/// meetingEventRedemption); "" when it isn't in your calendar.
pub async fn event_id_by_ical_uid(client: &TeamsClient, ical_uid: &str) -> Result<String> {
    let v: serde_json::Value = client
        .graph_get(&format!(
            "/me/events?$filter={}&$select=id&$top=1",
            ical_uid_filter(ical_uid)?
        ))
        .await?
        .json()
        .await
        .context("Failed to read the meeting's calendar event")?;
    Ok(v.pointer("/value/0/id")
        .and_then(|i| i.as_str())
        .unwrap_or_default()
        .to_string())
}

/// A calendar event's body (HTML), by its id: a Teams meeting's
/// invitation, with its dial-in block when the meeting has one.
pub async fn event_body(client: &TeamsClient, id: &str) -> Result<String> {
    let v: serde_json::Value = client
        .graph_get(&format!("/me/events/{}?$select=body", event_path_id(id)?))
        .await?
        .json()
        .await
        .context("Failed to read the calendar event")?;
    Ok(v.pointer("/body/content")
        .and_then(|c| c.as_str())
        .unwrap_or_default()
        .to_string())
}

/// Graph event ids are base64url-ish; refuse anything else in a path.
pub(crate) fn event_path_id(id: &str) -> Result<&str> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_=".contains(&b))
    {
        anyhow::bail!("Not an event id");
    }
    Ok(id)
}

fn new_event_body(
    subject: &str,
    start: &str,
    end: &str,
    attendees: &[String],
    teams_meeting: bool,
) -> Result<serde_json::Value> {
    let bare = |t: &str| -> Result<String> {
        let t = t.trim_end_matches('Z');
        if t.len() < 16 || !t.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
            anyhow::bail!("Not a UTC time: {t}");
        }
        Ok(t.to_string())
    };
    let mut body = serde_json::json!({
        "subject": if subject.trim().is_empty() { "New meeting" } else { subject.trim() },
        "start": { "dateTime": bare(start)?, "timeZone": "UTC" },
        "end": { "dateTime": bare(end)?, "timeZone": "UTC" },
        "attendees": attendees.iter().filter(|a| a.contains('@')).map(|a| serde_json::json!({
            "emailAddress": { "address": a },
            "type": "required"
        })).collect::<Vec<_>>(),
    });
    if teams_meeting {
        body["isOnlineMeeting"] = serde_json::json!(true);
        body["onlineMeetingProvider"] = serde_json::json!("teamsForBusiness");
    }
    Ok(body)
}

fn parse_events(v: &serde_json::Value) -> Vec<CalendarEvent> {
    let s = |e: &serde_json::Value, p: &str| {
        e.pointer(p)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    // Graph sends "2026-11-05T15:00:00.0000000" in UTC when no time zone
    // is requested; mark it as UTC so clients parse it right.
    let utc = |t: String| {
        if t.is_empty() || t.ends_with('Z') {
            t
        } else {
            format!("{}Z", t.split('.').next().unwrap_or(&t))
        }
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .map(|e| {
            let join_url = e
                .pointer("/onlineMeeting/joinUrl")
                .and_then(|x| x.as_str())
                .map(str::to_string);
            let (channel_id, channel_message_id) = join_url
                .as_deref()
                .and_then(crate::calling::outgoing::MeetingLink::parse)
                .filter(|l| l.thread_id.ends_with("@thread.tacv2"))
                .map(|l| (l.thread_id, l.message_id))
                .unwrap_or_default();
            let all_day = e.get("isAllDay").and_then(|b| b.as_bool()).unwrap_or(false);
            let floating = |t: String| {
                t.split('.')
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches('Z')
                    .to_string()
            };
            CalendarEvent {
                id: s(e, "/id"),
                subject: s(e, "/subject"),
                // An all-day event's dates are its own days, not UTC instants:
                // local midnights (no Z), as Teams draws them.
                start_utc: if all_day {
                    floating(s(e, "/start/dateTime"))
                } else {
                    utc(s(e, "/start/dateTime"))
                },
                end_utc: if all_day {
                    floating(s(e, "/end/dateTime"))
                } else {
                    utc(s(e, "/end/dateTime"))
                },
                is_all_day: all_day,
                location: s(e, "/location/displayName"),
                organizer: s(e, "/organizer/emailAddress/name"),
                organizer_address: s(e, "/organizer/emailAddress/address"),
                is_online_meeting: e
                    .get("isOnlineMeeting")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false),
                join_url,
                show_as: s(e, "/showAs"),
                preview: s(e, "/bodyPreview"),
                is_organizer: e
                    .get("isOrganizer")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false),
                ical_uid: s(e, "/iCalUId"),
                event_type: s(e, "/type"),
                series_master_id: s(e, "/seriesMasterId"),
                // Follow is Outlook's Tentative with attendance Follow: free, and
                // the subject marked "Following: ".
                response: match s(e, "/responseStatus/response") {
                    r if r == "tentativelyAccepted"
                        && s(e, "/subject").starts_with("Following: ") =>
                    {
                        "following".to_string()
                    }
                    r => r,
                },
                response_requested: e
                    .get("responseRequested")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(true),
                attendees: attendees_of(e),
                is_cancelled: e
                    .get("isCancelled")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false),
                categories: e
                    .get("categories")
                    .and_then(|c| c.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| c.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                sensitivity: s(e, "/sensitivity"),
                channel_id,
                channel_message_id,
                allow_new_time_proposals: e
                    .get("allowNewTimeProposals")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false),
                is_draft: e.get("isDraft").and_then(|b| b.as_bool()).unwrap_or(false),
                ..Default::default()
            }
        })
        .collect()
}

/// A Graph dateTime (UTC unless its zone says otherwise) as UTC ISO 8601.
fn graph_utc(t: &str, zone: &str) -> String {
    if t.is_empty() || !(zone.is_empty() || zone.eq_ignore_ascii_case("UTC")) {
        return String::new();
    }
    format!(
        "{}Z",
        t.split('.').next().unwrap_or(t).trim_end_matches('Z')
    )
}

fn attendees_of(e: &serde_json::Value) -> Vec<Attendee> {
    let s = |a: &serde_json::Value, p: &str| {
        a.pointer(p)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    e.get("attendees")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .map(|a| Attendee {
            name: s(a, "/emailAddress/name"),
            address: s(a, "/emailAddress/address"),
            kind: s(a, "/type"),
            response: s(a, "/status/response"),
            proposed_start: graph_utc(
                &s(a, "/proposedNewTime/start/dateTime"),
                &s(a, "/proposedNewTime/start/timeZone"),
            ),
            proposed_end: graph_utc(
                &s(a, "/proposedNewTime/end/dateTime"),
                &s(a, "/proposedNewTime/end/timeZone"),
            ),
            mri: String::new(),
        })
        .collect()
}

/// The path of an event in `calendar`: yours (`""` or one of your
/// calendars' ids, as `/me/events`), or a team's group calendar
/// (`group:<id>`, the Meetings pane's channel meetings).
pub fn event_path_in(calendar: &str, id: &str) -> Result<String> {
    match calendar.strip_prefix("group:") {
        Some(g) if !g.is_empty() && g.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') => {
            Ok(format!("/groups/{g}/events/{}", event_path_id(id)?))
        }
        Some(_) => bail!("Not a group id"),
        None => Ok(format!("/me/events/{}", event_path_id(id)?)),
    }
}

/// An event as its page needs it: the body (HTML), the invitees with
/// their answers and, for a series, its recurrence; `calendar` as
/// [`event_path_in`] takes it.
pub async fn event_detail(
    client: &TeamsClient,
    calendar: &str,
    id: &str,
) -> Result<serde_json::Value> {
    if client.is_personal() {
        return personal_event_detail(client, id).await;
    }
    let group = calendar.starts_with("group:");
    // (Its SkypeTeamsProperties too: a channel meeting's organizer is the
    // person in its `uid`, not the team Graph names.)
    let path = format!(
        "{}?$select=body,attendees,recurrence,onlineMeeting,type,seriesMasterId,createdDateTime,isReminderOn,reminderMinutesBeforeStart,responseRequested,hideAttendees,isAllDay,showAs,organizer,isOrganizer&$expand={}",
        event_path_in(calendar, id)?,
        super::tabs::encode_uri_component(&format!(
            "singleValueExtendedProperties($filter=id eq '{}')",
            super::channel_meetings::TEAMS_PROPERTY
        ))
    );
    // (A group calendar's ids are the ones its calendarView gave, not
    // immutable ones.)
    let prefer: &[(&str, &str)] = if group {
        &[]
    } else {
        &[("Prefer", "IdType=\"ImmutableId\"")]
    };
    let resp = client.graph_get_with(&path, prefer).await?;
    let v: serde_json::Value = resp.json().await.context("Failed to read the event")?;
    // An occurrence has no recurrence of its own: its series' (what
    // Outlook's form shows on Edit series).
    let mut recurrence = v
        .get("recurrence")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    if recurrence.is_null()
        && let Some(master) = v
            .get("seriesMasterId")
            .and_then(|m| m.as_str())
            .filter(|m| !m.is_empty())
        && let Ok(r) = client
            .graph_get_with(
                &format!("{}?$select=recurrence", event_path_in(calendar, master)?),
                prefer,
            )
            .await
    {
        let m: serde_json::Value = r.json().await.unwrap_or_default();
        recurrence = m
            .get("recurrence")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
    }
    // A channel meeting (the team is its organizer in Graph): who set it
    // up, as Teams' Tracking names them.
    let uid = super::channel_meetings::teams_uid(&v);
    let oid = crate::identity::work_object_id(&uid).filter(|o| uuid::Uuid::parse_str(o).is_ok());
    let organizer = if let Some(oid) = oid.filter(|_| in_a_channel(&v)) {
        let u: serde_json::Value = match client
            .graph_get(&format!("/users/{oid}?$select=displayName,mail"))
            .await
        {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(e) => {
                tracing::debug!("Channel meeting organizer {oid}: {e:#}");
                serde_json::Value::Null
            }
        };
        serde_json::json!({ "mri": uid, "name": u["displayName"], "address": u["mail"] })
    } else if !teams_thread(&v).is_empty()
        && v.get("isOrganizer").and_then(|o| o.as_bool()) == Some(false)
    {
        // An invitation's Teams meeting: its organizer by their address (the
        // meeting's apps, Meeting Whiteboard among them, go by their id;
        // TASK-0863). None when Graph can't name them (another tenant's).
        invitation_organizer(client, &v).await
    } else {
        serde_json::Value::Null
    };
    Ok(serde_json::json!({
        "id": id,
        "teams_organizer": organizer,
        "teams_thread": teams_thread(&v),
        "body_html": crate::html_safe::sanitize(v.pointer("/body/content").and_then(|c| c.as_str()).unwrap_or_default()),
        "attendees": attendees_of(&v),
        "recurrence": recurrence,
        "conference_id": v.pointer("/onlineMeeting/conferenceId").and_then(|c| c.as_str()).unwrap_or_default(),
        // Outlook's event form: "Sent on …" (when the event was made),
        // the reminder (minutes, -1 off), Response options' switches.
        "created": v.get("createdDateTime").and_then(|c| c.as_str()).unwrap_or_default(),
        "reminder": if v.get("isReminderOn").and_then(|r| r.as_bool()).unwrap_or(true) { v.get("reminderMinutesBeforeStart").and_then(|m| m.as_i64()).unwrap_or(15) } else { -1 },
        "response_requested": v.get("responseRequested").and_then(|r| r.as_bool()).unwrap_or(true),
        "hide_attendees": v.get("hideAttendees").and_then(|r| r.as_bool()).unwrap_or(false),
        // (A team calendar's meeting is listed without it.)
        "is_all_day": v.get("isAllDay").and_then(|r| r.as_bool()).unwrap_or(false),
        // (and without its Show as: Teams' team event page shows the event's)
        "show_as": v.get("showAs").and_then(|r| r.as_str()).unwrap_or_default(),
    }))
}

/// Answer an invitation (the card's Accept / Tentative / Decline, Follow,
/// the event page's RSVP with note) as Teams' calendar does: Outlook on the
/// web's `RespondToCalendarEvent` (measured 2026-11-17) with the event's
/// immutable id (the occurrence, or the series for "All events in the
/// series"), `Response`, `SendResponse` ("Email organizer"), the note as
/// `<div>…</div>`, and `Attendance` (Teams desktop's calendar bundle:
/// AttendanceType None 0, InPerson 1, Online 2, Follow 3; Follow is
/// `Tentative` with attendance Follow). The token is the hosted calendar's
/// (client ceb96695…, through Teams' broker), so it needs the browser
/// sign-in; on a device-code sign-in OST answers through Graph
/// (`/me/events/{id}/accept|tentativelyAccept|decline`), which has no Follow.
pub async fn respond(
    client: &TeamsClient,
    ev: &RsvpTarget,
    response: &str,
    send_response: bool,
    note: &str,
) -> Result<()> {
    respond_with_time(client, ev, response, send_response, note, None).await
}

/// An event's people, its organizer and attendees ({organizer, attendees}
/// as Graph or Teams' middle tier names them): what the test harness checks
/// before it sends anything to them (TASK-0841).
pub async fn event_people(client: &TeamsClient, id: &str) -> Result<serde_json::Value> {
    let v: serde_json::Value = if client.is_personal() {
        personal_event(client, id).await?
    } else {
        match work_event_people(client, id).await {
            Ok(v) => v,
            // An id Graph won't read as an immutable one: the REST id the
            // middle tier's create answers with, which OST's own schedule
            // result carries (TASK-0869: 400 ErrorInvalidIdMalformed, so a
            // test run's cancel of a meeting it had just made was refused).
            // Read under its immutable id instead.
            Err(e) if bad_request(&e) => {
                let immutable = immutable_of_rest(client, id).await.with_context(|| {
                    format!("The event's people: its id wasn't read ({e:#}), nor translated")
                })?;
                work_event_people(client, &immutable).await?
            }
            Err(e) => return Err(e),
        }
    };
    Ok(event_people_of(&v))
}

/// A work account's event's organizer and attendees from Graph, by its
/// immutable id (as OST's calendar reads give it).
async fn work_event_people(client: &TeamsClient, id: &str) -> Result<serde_json::Value> {
    client
        .graph_get_with(
            &format!(
                "/me/events/{}?$select=organizer,attendees",
                event_path_id(id)?
            ),
            &[("Prefer", "IdType=\"ImmutableId\"")],
        )
        .await?
        .json()
        .await
        .context("The event's people")
}

/// Whether Graph answered 400 (an id it can't read in that form).
fn bad_request(e: &anyhow::Error) -> bool {
    e.downcast_ref::<crate::api::client::HttpError>()
        .is_some_and(|h| h.status == 400)
}

/// An event's immutable id from its REST id (the middle tier's
/// `objectId`), by Graph's translateExchangeIds.
async fn immutable_of_rest(client: &TeamsClient, rest: &str) -> Result<String> {
    let v = client
        .graph_translate_exchange_ids(&[event_path_id(rest)?], "restId", "restImmutableEntryId")
        .await?;
    v.pointer("/value/0/targetId")
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .map(|t| t.replace('/', "-").replace('+', "_"))
        .context("No id for the event")
}

/// Just an event's organizer and attendees (a personal event's organizer
/// is its `organizerAddress`).
fn event_people_of(v: &serde_json::Value) -> serde_json::Value {
    let organizer = match v.get("organizerAddress").and_then(|a| a.as_str()) {
        Some(a) if v["organizer"].is_null() => serde_json::json!({ "address": a }),
        _ => v["organizer"].clone(),
    };
    serde_json::json!({ "organizer": organizer, "attendees": v["attendees"] })
}

/// A team's members' addresses ([{address}]: their mail, else their sign-in
/// name), for the test harness's check before a channel meeting goes to the
/// team (TASK-0841). A member with neither reads as unknown@invalid, which
/// the check refuses.
pub async fn team_member_addresses(
    client: &TeamsClient,
    team_id: &str,
) -> Result<serde_json::Value> {
    if team_id.is_empty() || !team_id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        bail!("Not a team id");
    }
    // (Every page: a later one may hold the member who isn't a test
    // account. A team too big to read whole is refused by the caller.)
    let mut path = format!("/groups/{team_id}/members?$select=mail,userPrincipalName&$top=999");
    let mut all = Vec::new();
    for _ in 0..MEMBER_PAGES {
        let v: serde_json::Value = client
            .graph_get(&path)
            .await?
            .json()
            .await
            .context("The team's members")?;
        if let Some(list) = team_members_of(&v).as_array() {
            all.extend(list.iter().cloned());
        }
        match v["@odata.nextLink"].as_str() {
            Some(next) => path = graph_relative(next)?,
            None => return Ok(serde_json::Value::Array(all)),
        }
    }
    bail!("The team has more than {} pages of members", MEMBER_PAGES)
}

/// How many pages of a team's members [`team_member_addresses`] reads.
const MEMBER_PAGES: usize = 20;

/// A Graph nextLink as a path for [`TeamsClient::graph_get`].
fn graph_relative(link: &str) -> Result<String> {
    [
        "https://graph.microsoft.com/v1.0",
        "https://graph.microsoft.com/beta",
    ]
    .iter()
    .find_map(|b| link.strip_prefix(b))
    .filter(|p| p.starts_with('/'))
    .map(str::to_string)
    .context("Not a Graph link")
}

/// A team calendar's event's people (organizer and attendees), by its id
/// or its iCalUId (hex): the harness check's (TASK-0841). An iCalUId that
/// finds no event is an error, never "no one".
pub async fn group_event_people(
    client: &TeamsClient,
    group_id: &str,
    event: &str,
) -> Result<serde_json::Value> {
    if group_id.is_empty() || !group_id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        bail!("Not a team id");
    }
    if event.len() >= 32 && event.bytes().all(|b| b.is_ascii_hexdigit()) {
        let v: serde_json::Value = client
            .graph_get(&format!(
                "/groups/{group_id}/events?$filter=iCalUId eq '{event}'&$select=organizer,attendees&$top=50"
            ))
            .await?
            .json()
            .await
            .context("The event's people")?;
        return people_found(&v);
    }
    let v: serde_json::Value = client
        .graph_get(&format!(
            "/groups/{group_id}/events/{}?$select=organizer,attendees",
            event_path_id(event)?
        ))
        .await?
        .json()
        .await
        .context("The event's people")?;
    Ok(event_people_of(&v))
}

/// The people of the events a Graph list found; an error when it found
/// none.
fn people_found(v: &serde_json::Value) -> Result<serde_json::Value> {
    let found: Vec<serde_json::Value> = v["value"]
        .as_array()
        .into_iter()
        .flatten()
        .map(event_people_of)
        .collect();
    if found.is_empty() {
        bail!("No event with that iCalUId");
    }
    Ok(serde_json::Value::Array(found))
}

/// An event's people by its iCalUId (what Teams' middle tier names an
/// event by): every copy in your calendar with that iCalUId, their
/// organizers and attendees, as [`event_people`] reads one.
pub async fn event_people_by_ical(
    client: &TeamsClient,
    ical_uid: &str,
) -> Result<serde_json::Value> {
    if ical_uid.is_empty() || !ical_uid.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("Not an iCalUId");
    }
    // (A personal account's calendar is the middle tier's, which takes
    // the iCalUId as the event's id; its Graph token reaches only
    // OneDrive.)
    if client.is_personal() {
        let v = personal_event(client, ical_uid).await?;
        return Ok(serde_json::Value::Array(vec![event_people_of(&v)]));
    }
    let v: serde_json::Value = client
        .graph_get(&format!(
            "/me/events?$filter=iCalUId eq '{ical_uid}'&$select=organizer,attendees&$top=50"
        ))
        .await?
        .json()
        .await
        .context("The event's people")?;
    people_found(&v)
}

/// A team's group id from its group mailbox (the middle tier's
/// groups/smtp:…).
pub async fn group_id_of_mail(client: &TeamsClient, mail: &str) -> Result<String> {
    if !mail.contains('@') || mail.contains('\'') || mail.chars().any(char::is_whitespace) {
        bail!("Not a group mailbox");
    }
    let v: serde_json::Value = client
        .graph_get(&format!("/groups?$filter=mail eq '{mail}'&$select=id"))
        .await?
        .json()
        .await
        .context("The team's group")?;
    v.pointer("/value/0/id")
        .and_then(|i| i.as_str())
        .map(str::to_string)
        .context("No team has that mailbox")
}

/// [`team_member_addresses`] from Graph's answer.
fn team_members_of(v: &serde_json::Value) -> serde_json::Value {
    let list: Vec<serde_json::Value> = v["value"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            let a = ["mail", "userPrincipalName"]
                .iter()
                .find_map(|k| m[*k].as_str().filter(|a| a.contains('@')))
                .unwrap_or("unknown@invalid");
            serde_json::json!({ "address": a })
        })
        .collect();
    serde_json::Value::Array(list)
}

/// Propose a new time, as Teams' calendar does from an invitation
/// ("Tentative and propose new time", "Decline and propose new time"):
/// Outlook's `RespondToCalendarEvent` with `ProposedStartTime` and
/// `ProposedEndTime` (local times in the mailbox's zone) beside the answer.
/// The organizer's event then carries the proposal (Graph's attendee
/// `proposedNewTime`) and they get a "New time proposed" response.
pub async fn propose_new_time(
    client: &TeamsClient,
    ev: &RsvpTarget,
    response: &str,
    start: &str,
    end: &str,
    send_response: bool,
    note: &str,
) -> Result<()> {
    if !matches!(response, "Tentative" | "Decline") {
        bail!("A proposal goes with Tentative or Decline");
    }
    if !crate::auth::oauth::browser_sign_in() {
        bail!("Proposing a new time needs the browser sign-in (Outlook's calendar service)");
    }
    let s = crate::clock::parse_rfc3339(start).context("Proposed start")?;
    let e = crate::clock::parse_rfc3339(end).context("Proposed end")?;
    if e <= s {
        bail!("The proposed end is before its start");
    }
    match respond_with_time(
        client,
        ev,
        response,
        send_response,
        note,
        Some((s.clone(), e.clone())),
    )
    .await
    {
        Ok(()) => Ok(()),
        // Outlook didn't take it: Graph's tentativelyAccept / decline with
        // `proposedNewTime` sends the same proposal.
        Err(err) => {
            tracing::warn!("proposal through Outlook failed ({err:#}); sending it through Graph");
            let verb = if response == "Decline" {
                "decline"
            } else {
                "tentativelyAccept"
            };
            let utc =
                |d: &jiff::ZonedDateTime| crate::clock::format(d.timestamp(), "%Y-%m-%dT%H:%M:%S");
            let body = serde_json::json!({
                "comment": note.trim(),
                "sendResponse": send_response,
                "proposedNewTime": {
                    "start": { "dateTime": utc(&s), "timeZone": "UTC" },
                    "end": { "dateTime": utc(&e), "timeZone": "UTC" }
                }
            });
            client
                .graph_post(
                    &format!("/me/events/{}/{verb}", event_path_id(&ev.id)?),
                    &body,
                )
                .await?;
            Ok(())
        }
    }
}

/// The words [`respond`] takes (`response`): what the app's RSVP menus
/// and the harness's meeting check send must be one of these.
pub const RSVP_RESPONSES: [&str; 4] = ["Accept", "Tentative", "Decline", "Follow"];

/// An RSVP word ([`RSVP_RESPONSES`]) as Outlook's response and Teams'
/// attendance: Follow is Tentative with attendance 3.
fn rsvp_word(response: &str) -> Result<(&str, u8)> {
    Ok(match response {
        "Accept" | "Tentative" | "Decline" => (response, 0),
        "Follow" => ("Tentative", 3),
        other => bail!("Not a response: {other}"),
    })
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod rsvp_word_tests {
    // Every word respond is documented to take is taken, and a lowercase
    // one isn't (the meeting check sent "decline" and was refused,
    // TASK-0890's live run, 2026-12-19).
    #[test]
    fn respond_takes_exactly_its_rsvp_words() {
        for w in super::RSVP_RESPONSES {
            assert!(super::rsvp_word(w).is_ok(), "{w}");
        }
        for w in ["decline", "accept", "tentative", "Declined", ""] {
            assert!(super::rsvp_word(w).is_err(), "{w}");
        }
        assert_eq!(super::rsvp_word("Follow").unwrap(), ("Tentative", 3));
    }
}

async fn respond_with_time(
    client: &TeamsClient,
    ev: &RsvpTarget,
    response: &str,
    send_response: bool,
    note: &str,
    proposed: Option<(jiff::ZonedDateTime, jiff::ZonedDateTime)>,
) -> Result<()> {
    let (owa_response, attendance) = rsvp_word(response)?;
    // (A personal account answers as Teams for personal use does, through
    // its middle tier; it has no Outlook on the web session.)
    if client.is_personal() {
        if proposed.is_some() {
            bail!("Proposing a new time isn't available for this account");
        }
        return personal_respond(client, &ev.id, response, send_response, note).await;
    }
    if crate::auth::oauth::browser_sign_in() {
        // Teams 26334's own pages (the one beside Activity, the meeting
        // chat's) answer through its calendar service, which also updates
        // the meeting chat's RSVP state (TASK-0899): that first; Outlook's
        // request (the hosted calendar's) when it can't take the answer, for
        // an event without an iCalUId, and for a proposed time.
        // Outlook answers only after the service's definite no (an HTTP
        // error status) or when nothing was sent. A request that got no answer (a timeout, a lost
        // connection) may have been applied, and Outlook answering again
        // would send the organizer a second response: the event's own
        // answer says whether it was, else the error stands.
        if proposed.is_none() && ical_uid_ok(&ev.ical_uid) {
            let asked = crate::clock::now_ms();
            match respond_mt_outcome(client, ev, response, send_response, note).await {
                Ok(MtAnswer::Taken) => {
                    tracing::info!(response, "answered through Teams' calendar service");
                    return Ok(());
                }
                Ok(MtAnswer::Refused(why) | MtAnswer::NotSent(why)) => tracing::warn!(
                    "Teams' calendar service didn't take the answer ({why}); answering through Outlook"
                ),
                Err(err) => {
                    if answered_as(client, ev, response, asked).await {
                        tracing::info!(
                            response,
                            "Teams' calendar service didn't confirm the answer, but the event has it"
                        );
                        return Ok(());
                    }
                    return Err(err.context("Your response may not have been sent"));
                }
            }
        }
        let id = event_path_id(&ev.id)?;
        let tz = mailbox_time_zone().await;
        let mut body = respond_body(
            &ews_id(id),
            owa_response,
            attendance,
            send_response,
            note,
            &tz,
        );
        if let Some((s, e)) = &proposed {
            // As Outlook on the web writes them: local wall-clock times
            // (the request's TimeZoneContext names the zone), milliseconds.
            let local = |d: &jiff::ZonedDateTime| crate::clock::format(d, "%Y-%m-%dT%H:%M:%S%.3f");
            body["Body"]["ProposedStartTime"] = serde_json::json!(local(s));
            body["Body"]["ProposedEndTime"] = serde_json::json!(local(e));
        }
        owa_action("RespondToCalendarEvent", &body).await?;
        tracing::info!(
            response,
            attendance,
            proposed = proposed.is_some(),
            "answered through Outlook (RespondToCalendarEvent)"
        );
        return Ok(());
    }
    if proposed.is_some() {
        bail!("Proposing a new time needs the browser sign-in");
    }
    tracing::info!(
        response,
        "answer through Teams' calendar service (device-code sign-in)"
    );
    respond_mt(client, ev, response, send_response, note).await
}

/// A personal account's answer, as Teams for personal use's RSVP sends it
/// from the event's card or page (captured on teams.live.com 2026-11-29,
/// TASK-0397): `PUT {mt}/v2.0/me/calendars/events/{objectId}/respond` with
/// [`personal_respond_body`], 204. (Its menu has no Follow.)
async fn personal_respond(
    client: &TeamsClient,
    id: &str,
    response: &str,
    send_response: bool,
    note: &str,
) -> Result<()> {
    if id.is_empty() {
        bail!("No event id");
    }
    let body = personal_respond_body(response, send_response, note)?;
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = personal_respond_url(&base, id)?;
    let r = client
        .http()
        .put(url)
        .headers(mt_headers(client, &token))
        .json(&body)
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        // (Outlook.com's reason, e.g. a suspended account's
        // ErrorAccountSuspend, is in the answer.)
        let why: String = r
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        bail!("Your response wasn't sent ({status}): {why}");
    }
    Ok(())
}

/// `{mt}/v2.0/me/calendars/events/{id}` (an objectId or an iCalUID).
fn personal_event_url(base: &str, id: &str) -> Result<reqwest::Url> {
    crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/events"),
        crate::auth::token_hosts::Audience::Teams,
        &[id],
        &[],
    )
}

/// `{mt}/v2.0/me/calendars/events/{objectId}/respond` (no query).
fn personal_respond_url(base: &str, id: &str) -> Result<reqwest::Url> {
    crate::auth::token_hosts::service_url(
        &format!("{base}/v2.0/me/calendars/events"),
        crate::auth::token_hosts::Audience::Teams,
        &[id, "respond"],
        &[],
    )
}

/// Teams for personal use's RSVP body: `{responseType: Accept |
/// TentativelyAccept | Decline, sendResponse, comment}` (no attendance).
fn personal_respond_body(
    response: &str,
    send_response: bool,
    note: &str,
) -> Result<serde_json::Value> {
    let kind = match response {
        "Accept" => "Accept",
        "Tentative" => "TentativelyAccept",
        "Decline" => "Decline",
        other => bail!("Not a response for this account: {other}"),
    };
    Ok(
        serde_json::json!({ "responseType": kind, "sendResponse": send_response, "comment": note.trim() }),
    )
}

/// What an answer is about: the event (its Graph id), and for Teams' own
/// calendar service its iCalUId, type and start (UTC).
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct RsvpTarget {
    pub id: String,
    pub ical_uid: String,
    /// singleInstance, occurrence, exception or seriesMaster.
    pub event_type: String,
    pub start_utc: String,
}

/// Teams' own calendar's answer (its event page, calv2: `PUT
/// {mt}/v2.0/me/calendars/events/{iCalUId}/respond?eventType=…&eventStartDateTime=…`,
/// `{responseType: Accept|TentativelyAccept|Decline, sendResponse, comment,
/// attendance: None|Follow}`, from Teams' calendar service bundle).
async fn respond_mt(
    client: &TeamsClient,
    ev: &RsvpTarget,
    response: &str,
    send_response: bool,
    note: &str,
) -> Result<()> {
    match respond_mt_outcome(client, ev, response, send_response, note).await? {
        MtAnswer::Taken => Ok(()),
        MtAnswer::Refused(why) | MtAnswer::NotSent(why) => bail!("{why}"),
    }
}

/// How Teams' calendar service took an answer: taken; refused with an HTTP
/// error status (its status and reason); or not sent at all (no token for
/// it). A request that got no answer is the `Err` of
/// [`respond_mt_outcome`].
#[derive(Debug, PartialEq, Eq)]
enum MtAnswer {
    Taken,
    Refused(String),
    NotSent(String),
}

/// Whether the event's own answer (Graph's responseStatus) is `response`,
/// given since `asked` (ms; 30 s allowed for the clocks): after a request
/// that got no answer. An earlier answer, even the same one, doesn't say
/// this one (its note, its mail to the organizer) went; and Follow can't be
/// told from a tentative answer there: never.
async fn answered_as(client: &TeamsClient, ev: &RsvpTarget, response: &str, asked: i64) -> bool {
    let want = match response {
        "Accept" => "accepted",
        "Tentative" => "tentativelyAccepted",
        "Decline" => "declined",
        _ => return false,
    };
    let Ok(id) = event_path_id(&ev.id) else {
        return false;
    };
    let Ok(r) = client
        .graph_get(&format!("/me/events/{id}?$select=responseStatus"))
        .await
    else {
        return false;
    };
    let v: serde_json::Value = r.json().await.unwrap_or_default();
    let when = v
        .pointer("/responseStatus/time")
        .and_then(|t| t.as_str())
        .and_then(crate::clock::parse_instant)
        .map(crate::clock::millis);
    v.pointer("/responseStatus/response")
        .and_then(|r| r.as_str())
        == Some(want)
        && when.is_some_and(|t| t >= asked - 30_000)
}

async fn respond_mt_outcome(
    client: &TeamsClient,
    ev: &RsvpTarget,
    response: &str,
    send_response: bool,
    note: &str,
) -> Result<MtAnswer> {
    let (kind, attendance) = match response {
        "Accept" => ("Accept", "None"),
        "Tentative" => ("TentativelyAccept", "None"),
        "Decline" => ("Decline", "None"),
        "Follow" => ("TentativelyAccept", "Follow"),
        other => bail!("Not a response: {other}"),
    };
    let uid = &ev.ical_uid;
    if !ical_uid_ok(uid) {
        bail!("Not an iCalUId");
    }
    let event_type = match ev.event_type.as_str() {
        "occurrence" => "Occurrence",
        "exception" => "Exception",
        "seriesMaster" => "RecurringMaster",
        _ => "Single",
    };
    // (An all-day event's start is its floating local midnight.)
    let start = event_instant(&ev.start_utc)
        .map(|d| crate::clock::format(d, "%Y-%m-%dT%H:%M:%S.000Z"))
        .unwrap_or_default();
    // (Nothing sent yet: the service's address or token unknown.)
    let (base, token) = match crate::api::tabs::middle_tier(client).await {
        Ok(t) => t,
        Err(err) => return Ok(MtAnswer::NotSent(format!("{err:#}"))),
    };
    let url = crate::auth::token_hosts::service_url(
        &base,
        crate::auth::token_hosts::Audience::Teams,
        &["v2.0", "me", "calendars", "events", uid, "respond"],
        &[("eventType", event_type), ("eventStartDateTime", &start)],
    )?;
    let r = client
        .http()
        .put(url)
        .headers(mt_headers(client, &token))
        .json(&serde_json::json!({ "responseType": kind, "sendResponse": send_response, "comment": note.trim(), "attendance": attendance }))
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        return Ok(MtAnswer::Refused(format!(
            "{status}: {}",
            r.text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        )));
    }
    Ok(MtAnswer::Taken)
}

fn respond_body(
    ews_id: &str,
    response: &str,
    attendance: u8,
    send_response: bool,
    note: &str,
    tz: &str,
) -> serde_json::Value {
    let mut b = serde_json::json!({
        "__type": "RespondToCalendarEventJsonRequest:#Exchange",
        "Header": {
            "__type": "JsonRequestHeaders:#Exchange",
            "RequestServerVersion": "V2018_01_08",
            "TimeZoneContext": {
                "__type": "TimeZoneContext:#Exchange",
                "TimeZoneDefinition": { "__type": "TimeZoneDefinitionType:#Exchange", "Id": tz }
            }
        },
        "Body": {
            "__type": "RespondToCalendarEventRequest:#Exchange",
            "EventId": { "__type": "ItemId:#Exchange", "Id": ews_id },
            "Response": response,
            "SendResponse": send_response,
            "ProposedStartTime": "",
            "ProposedEndTime": "",
            "Attendance": attendance,
            "Mode": 0
        }
    });
    if !note.trim().is_empty() {
        let esc = note
            .trim()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\n', "<br>");
        b["Body"]["Notes"] = serde_json::json!({ "__type": "BodyContentType:#Exchange", "BodyType": "HTML", "Value": format!("<div>{esc}</div>") });
    }
    b
}

/// Graph's URL-safe immutable id as Exchange writes it (standard base64,
/// padded).
pub(crate) fn ews_id(rest_id: &str) -> String {
    let mut s = rest_id.replace('-', "/").replace('_', "+");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    s
}

/// The hosted Outlook calendar's app in Teams (its broker token request:
/// `brk-multihub://outlook.office.com`, scope `https://outlook.office.com/.default`).
pub const HOSTED_CALENDAR_APP: &str = "ceb96695-e468-48ba-ba21-35e2a242d396";

/// A browser's User-Agent, as the hosted calendar's web view sends (Outlook
/// on the web fails every action without one).
pub(crate) const OWA_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36 Edg/134.0.0.0";

/// The errors Outlook's start-up answers for a mailbox with no language or
/// time zone yet, one never opened in Outlook on the web (the hosted
/// calendar's "langtz" errors, owa.hostedcalendar 2026-12-14).
const LANG_TZ_ERRORS: [&str; 3] = [
    "OwaInvalidTimezoneException",
    "OwaInvalidOperationException",
    "OwaInvalidUserLanguageException",
];

/// The start-up's answers asked again, as the hosted calendar's
/// StartupData `shouldRetry` (0 is no answer at all).
fn startup_retries(status: u16) -> bool {
    matches!(status, 0 | 204 | 404 | 408 | 449 | 507) || status >= 500
}

/// What the start-up's answer says (status, X-OWA-Error, body) means: done,
/// the language and time zone to save, asked again, or a failure.
#[derive(Debug, PartialEq, Eq)]
enum StartupAnswer {
    Ready,
    LanguageAndTimeZone,
    Again,
    Failed,
}

fn startup_answer(status: u16, owa_error: &str, body: &str) -> StartupAnswer {
    if LANG_TZ_ERRORS
        .iter()
        .any(|e| owa_error.contains(e) || body.contains(e))
    {
        return StartupAnswer::LanguageAndTimeZone;
    }
    // (A 200 is the start-up only with JSON, as the page's check.)
    if status == 200
        && owa_error.is_empty()
        && serde_json::from_str::<serde_json::Value>(body).is_ok()
    {
        return StartupAnswer::Ready;
    }
    if status == 200 || startup_retries(status) {
        StartupAnswer::Again
    } else {
        StartupAnswer::Failed
    }
}

/// The language and time zone `lang.owa` saves: the app's language as a
/// browser names it ("en-US", "de-DE"), as the page posts
/// navigator.language, and the system's zone (IANA), as the page posts
/// Intl's.
fn lang_post_body(locale: &str, zone: &str) -> String {
    // (As the page writes it, "tzid=America/Los_Angeles" with its slash;
    // but form-encoded otherwise, where the page's template isn't safe: a
    // zone's "+" would arrive as a space, "Etc/GMT+5" as "Etc/GMT 5".)
    let form = |v: &str| {
        url::form_urlencoded::byte_serialize(v.as_bytes())
            .collect::<String>()
            .replace("%2F", "/")
    };
    format!(
        "localeName={}&tzid={}&saveLanguageAndTimezone=1",
        form(&browser_language(locale)),
        form(zone)
    )
}

/// The app's language as a browser names it ("en-US", "de-DE"): English
/// when no catalogue is in use.
fn browser_language(locale: &str) -> String {
    if locale.is_empty() {
        return "en-US".to_string();
    }
    let mut parts: Vec<String> = locale.split('-').map(str::to_string).collect();
    if let Some(last) = parts.last_mut().filter(|p| p.len() == 2) {
        *last = last.to_ascii_uppercase();
    }
    parts.join("-")
}

/// The Accept-Language a browser in that language sends ("en-US,en;q=0.9").
fn browser_accept_language(locale: &str) -> String {
    let lang = browser_language(locale);
    match lang.split_once('-') {
        Some((primary, _)) => format!("{lang},{primary};q=0.9"),
        None => lang,
    }
}

/// The cookies Outlook's start-up answers set (`name=value` of each
/// Set-Cookie), kept for the start-up's next requests as the page's
/// browser keeps them; a cookie set again replaces the earlier one.
fn keep_cookies(jar: &mut Vec<(String, String)>, set_cookies: &[String]) {
    for c in set_cookies {
        let pair = c.split(';').next().unwrap_or_default().trim();
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        jar.retain(|(n, _)| n != name);
        jar.push((name.to_string(), value.trim().to_string()));
    }
}

/// The Cookie header for the kept cookies.
fn cookie_header(jar: &[(String, String)]) -> String {
    jar.iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The page's X-OWA-CANARY: Outlook's canary cookie (its -PRD and -BF ones
/// after it, comma-joined), or the page's placeholder without one.
fn owa_canary(jar: &[(String, String)]) -> String {
    let find = |suffix: &str| {
        jar.iter()
            .find(|(n, v)| {
                let up = n.to_ascii_uppercase();
                !v.is_empty()
                    && up.starts_with("X-OWA-CANARY")
                    && match suffix {
                        "" => !up.starts_with("X-OWA-CANARY-"),
                        s => up.starts_with(&format!("X-OWA-CANARY-{s}")),
                    }
            })
            .map(|(_, v)| v.clone())
    };
    match find("") {
        Some(mut c) => {
            for s in ["PRD", "BF"] {
                if let Some(v) = find(s) {
                    c.push(',');
                    c.push_str(&v);
                }
            }
            c
        }
        None => "X-OWA-CANARY_cookie_is_null_or_empty".to_string(),
    }
}

/// An answer's Set-Cookie headers.
fn set_cookies(headers: &reqwest::header::HeaderMap) -> Vec<String> {
    headers
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect()
}

/// Names only, for the log (never a cookie's value).
fn cookie_names(jar: &[(String, String)]) -> String {
    jar.iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// One start-up's requests as Teams' page sends them: its token and
/// anchor, the app's language, and the cookies Outlook's answers set (the
/// page's credentials).
struct OutlookBoot {
    http: reqwest::Client,
    token: String,
    anchor: String,
    locale: String,
    jar: Vec<(String, String)>,
}

impl OutlookBoot {
    async fn new() -> Result<Self> {
        let (token, _) = crate::auth::oauth::brokered_token(
            HOSTED_CALENDAR_APP,
            "https://outlook.office.com",
            "https://outlook.office.com/.default",
            None,
        )
        .await?;
        let cfg = crate::config::Config::load().ok();
        let tenant = cfg.as_ref().and_then(|c| c.tenant_id()).unwrap_or_default();
        let anchor = cfg
            .as_ref()
            .and_then(|c| c.object_id())
            .map(|o| format!("OID:{o}@{tenant}"))
            .unwrap_or_default();
        Ok(Self {
            http: crate::auth::token_hosts::http_client(),
            token,
            anchor,
            locale: crate::i18n::locale(),
            jar: Vec::new(),
        })
    }

    /// StartupData (`bO` empty the first time): its status, X-OWA-Error
    /// and body (status 0: no answer at all).
    async fn startup(&mut self, bo: &str) -> (u16, String, String) {
        let url = if bo.is_empty() {
            "https://outlook.office.com/owa/startupdata.ashx?app=Calendar&n=0".to_string()
        } else {
            format!("https://outlook.office.com/owa/startupdata.ashx?bO={bo}&app=Calendar&n=0")
        };
        let req = self
            .http
            .post(url)
            .bearer_auth(&self.token)
            .header("x-anchormailbox", &self.anchor)
            .header("user-agent", OWA_USER_AGENT)
            .header("action", "StartupData")
            .header("x-owa-actionsource", "StartupData")
            .header("x-req-source", "Calendar")
            .header("x-owa-hosted-ux", "true")
            .header("x-owa-host-app", "teams_desktop")
            .header("x-owa-correlationid", uuid::Uuid::new_v4().to_string())
            .header("x-message-count", "0")
            .header("x-calendar-folders", "1")
            .header("x-calendar-view", "0")
            .header("x-scenarioguid", "accountPolicy")
            .header(
                "prefer",
                "exchange.behavior=\"IncludeThirdPartyOnlineMeetingProviders\"",
            )
            .header("origin", "https://outlook.office.com")
            .header("accept", "*/*")
            .header("accept-language", browser_accept_language(&self.locale));
        let req = if self.jar.is_empty() {
            req
        } else {
            req.header("cookie", cookie_header(&self.jar))
        };
        match req.send_guarded().await {
            Ok(r) => {
                keep_cookies(&mut self.jar, &set_cookies(r.headers()));
                let status = r.status().as_u16();
                let err = r
                    .headers()
                    .get("x-owa-error")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string();
                (status, err, r.text().await.unwrap_or_default())
            }
            Err(e) => {
                tracing::debug!("Outlook start-up: {e:#}");
                (0, String::new(), String::new())
            }
        }
    }

    /// The language and time zone post (`lang.owa`) as the page's fetch:
    /// its headers, the cookies so far and the canary from them, the body
    /// as the page writes it. Its status, X-OWA-Error and the first 300
    /// characters of its answer.
    async fn post_language(&mut self, zone: &str) -> Result<(u16, String, String)> {
        let post = self
            .http
            .post("https://outlook.office.com/owa/lang.owa?app=Calendar")
            .bearer_auth(&self.token)
            .header("x-anchormailbox", &self.anchor)
            .header("user-agent", OWA_USER_AGENT)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("x-owa-canary", owa_canary(&self.jar))
            .header("x-owa-hosted-ux", "true")
            .header("x-owa-host-app", "teams_desktop")
            .header("origin", "https://outlook.office.com")
            .header("accept", "*/*")
            .header("accept-language", browser_accept_language(&self.locale))
            .body(lang_post_body(&self.locale, zone));
        let post = if self.jar.is_empty() {
            post
        } else {
            post.header("cookie", cookie_header(&self.jar))
        };
        let r = post
            .send_guarded()
            .await
            .context("Outlook's language post")?;
        let status = r.status().as_u16();
        let err = r
            .headers()
            .get("x-owa-error")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        keep_cookies(&mut self.jar, &set_cookies(r.headers()));
        let text: String = r
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        Ok((status, err, text))
    }
}

/// What Teams' hosted calendar needs from Outlook's start-up before it
/// shows the weather (its weather settings' `isSupported`, owa.94462
/// module 862632 and the privacy modules under it, read 2026-12-14,
/// 2026-12-23 and 2026-12-24), for a work account:
/// - `flight`: `cal-mf-calendarWeatherDetails` in the start-up's
///   `applicationSettings` ▸ `settings` ▸ `Features` (name to boolean; cal59
///   found it there for test2). None when there are no `Features` there:
///   the flights are unknown;
/// - `privacy`: the privacy settings feature, the flight
///   `settings-privacySettings` or `applicationSettings` ▸ `settings` ▸
///   `PrivacySettings` ▸ `enabled` (off when missing, the page's default).
///   With it off, neither privacy check applies (modules 392665 and 62254
///   return false at once);
/// - `roaming`: with the feature on, the flight
///   `settings-privacySettingsRoaming` or `PrivacySettings` ▸
///   `roamingEnabled`. Then Teams reads the settings from local storage or
///   Outlook's roaming service and checks two organization policies OST
///   can't see, so it counts as hiding the weather;
/// - `connected`: with the feature on and not roaming, "optional connected
///   experiences": PrimeSettings ▸ `PrivacyConfiguration` ▸ `settings` ▸
///   `enableOptionalConnectedExperiences` when it's a boolean, otherwise on
///   unless the flight `settings-privacyRepromptV2` is on (module 395644).
///   Its organization policy passes when not roaming (module 998966).
///
/// "Experiences that download online content" is checked only for a
/// personal account, or with roaming on, so it isn't read. Only these
/// values are kept, nothing else of the start-up's answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeatherGate {
    pub flight: Option<bool>,
    pub privacy: bool,
    pub roaming: bool,
    pub connected: bool,
}

const WEATHER_FLIGHT: &str = "cal-mf-calendarWeatherDetails";
const PRIVACY_FLIGHT: &str = "settings-privacySettings";
const PRIVACY_ROAMING_FLIGHT: &str = "settings-privacySettingsRoaming";
const PRIVACY_REPROMPT_FLIGHT: &str = "settings-privacyRepromptV2";

impl WeatherGate {
    /// The gate from StartupData's answer, and whether its `Features` were
    /// found (for the log).
    pub(crate) fn from_startup(body: &serde_json::Value) -> (Self, bool) {
        let settings = &body["applicationSettings"]["settings"];
        let features = settings.get("Features").filter(|f| f.is_object());
        let flag = |name: &str| features.is_some_and(|f| feature_on(f, name));
        let section = &settings["PrivacySettings"];
        let privacy = flag(PRIVACY_FLIGHT) || section["enabled"].as_bool() == Some(true);
        let roaming = privacy
            && (flag(PRIVACY_ROAMING_FLIGHT) || section["roamingEnabled"].as_bool() == Some(true));
        let reprompt = privacy && flag(PRIVACY_REPROMPT_FLIGHT);
        let connected = body
            .pointer("/owaUserConfig/PrimeSettings/Items")
            .and_then(|v| v.as_array())
            .and_then(|items| {
                items
                    .iter()
                    .find(|i| i["Id"].as_str() == Some("PrivacyConfiguration"))
            })
            .and_then(|i| i["Value"]["settings"]["enableOptionalConnectedExperiences"].as_bool())
            .unwrap_or(!reprompt);
        (
            Self {
                flight: features.map(|f| feature_on(f, WEATHER_FLIGHT)),
                privacy,
                roaming,
                connected,
            },
            features.is_some(),
        )
    }

    /// Whether Teams would offer the weather: the flight on, and with the
    /// privacy feature on, settings not roaming and optional connected
    /// experiences on. Unknown flights hide it.
    pub(crate) fn allows(&self) -> bool {
        self.flight == Some(true) && (!self.privacy || (!self.roaming && self.connected))
    }
}

/// Whether a flight is on in `Features` (names in any case, as the hosted
/// calendar lowercases them).
fn feature_on(features: &serde_json::Value, name: &str) -> bool {
    features.as_object().is_some_and(|m| {
        m.iter()
            .any(|(k, v)| k.eq_ignore_ascii_case(name) && v.as_bool() == Some(true))
    })
}

/// Test builds: the start-up answer's names that sound like privacy or
/// connected-experience settings or policies, with their value when it's a
/// boolean (otherwise its kind), for the live check of where Teams' gate
/// reads them. Names and booleans only.
#[cfg(feature = "dev-hooks")]
#[cfg_attr(ost_coverage, coverage(off))]
fn privacy_names(v: &serde_json::Value, path: &str, out: &mut Vec<String>) {
    let named = |s: &str| {
        let s = s.to_ascii_lowercase();
        [
            "privacy",
            "connectedexperience",
            "optionalconnected",
            "experiencesdownloading",
        ]
        .iter()
        .any(|w| s.contains(w))
    };
    let kind = |x: &serde_json::Value| match x {
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => "null".into(),
        serde_json::Value::Number(_) => "number".into(),
        serde_json::Value::String(_) => "string".into(),
        serde_json::Value::Array(_) => "list".into(),
        serde_json::Value::Object(_) => "object".into(),
    };
    if out.len() >= 60 || path.matches('/').count() > 7 {
        return;
    }
    match v {
        serde_json::Value::Object(m) => {
            if let Some(id) = m.get("Id").and_then(|i| i.as_str()).filter(|i| named(i)) {
                out.push(format!("{path} Id={id}"));
            }
            for (k, x) in m {
                let p = format!("{path}/{k}");
                if named(k) {
                    out.push(format!("{p}={}", kind(x)));
                }
                privacy_names(x, &p, out);
            }
        }
        serde_json::Value::Array(a) => {
            for (i, x) in a.iter().enumerate().take(200) {
                privacy_names(x, &format!("{path}/{i}"), out);
            }
        }
        _ => {}
    }
}

/// The weather's gate from this run's Outlook start-up (None: none made).
#[cfg(not(test))]
static WEATHER_GATE: std::sync::Mutex<Option<WeatherGate>> = std::sync::Mutex::new(None);

fn set_weather_gate(g: WeatherGate) {
    #[cfg(not(test))]
    if let Ok(mut w) = WEATHER_GATE.lock() {
        *w = Some(g);
    }
    #[cfg(test)]
    test_boot::GATE.with(|w| w.set(Some(g)));
}

fn weather_gate() -> Option<WeatherGate> {
    #[cfg(not(test))]
    {
        WEATHER_GATE.lock().ok().and_then(|w| *w)
    }
    #[cfg(test)]
    {
        test_boot::GATE.with(|w| w.get())
    }
}

/// Calendar settings ▸ Weather (`WeatherEnabled`: 1 Disabled, 2 Enabled,
/// 0 FirstRun, as the hosted calendar names them): on unless the user
/// turned it off; unknown is off.
fn weather_setting_on(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Number(n) => matches!(n.as_u64(), Some(0 | 2)),
        serde_json::Value::String(s) => s == "Enabled" || s == "FirstRun",
        _ => false,
    }
}

/// The system's time zone as the page's Intl names it (IANA).
fn system_zone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into())
}

/// Outlook on the web's start-up for this mailbox, made once before the
/// first Outlook request, as Teams' hosted calendar boots before its first
/// action (owa.hostedcalendar, captured as OST Test 6 2026-12-14):
/// `startupdata.ashx` (StartupData). When it answers that the mailbox has
/// no language or time zone yet (one never opened in Outlook on the web,
/// whose every action then answers an empty 204), they are saved as the
/// page does (`lang.owa`, `saveLanguageAndTimezone=1`) and StartupData is
/// asked again (`bO=1`); its retry answers are asked again, up to three
/// times.
async fn outlook_boot() -> Result<()> {
    let mut boot = OutlookBoot::new().await?;
    let mut bo = "";
    let mut saved = false;
    for n in 0..4 {
        let (status, err, body) = boot.startup(bo).await;
        let what = startup_answer(status, &err, &body);
        tracing::info!(try_n = n, status, error = %err, ?what, cookies = %cookie_names(&boot.jar), "Outlook start-up");
        match what {
            StartupAnswer::Ready => {
                // (Only the weather's gate is kept from the answer.)
                let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
                let (gate, features) = WeatherGate::from_startup(&v);
                tracing::info!(flight = ?gate.flight, privacy = gate.privacy, roaming = gate.roaming, connected = gate.connected, features, "Outlook start-up: the weather's gate");
                #[cfg(feature = "dev-hooks")]
                {
                    let mut names = Vec::new();
                    privacy_names(&v, "", &mut names);
                    tracing::info!(names = %names.join(" | "), "Outlook start-up: privacy names");
                }
                set_weather_gate(gate);
                return Ok(());
            }
            StartupAnswer::LanguageAndTimeZone if !saved => {
                let zone = system_zone();
                // (As the page: saved unless Outlook names an error or
                // answers 400 or more, a 204 is saved; either way the
                // start-up is asked again, as the page asks it after its
                // post however that went.)
                match boot.post_language(&zone).await {
                    Ok((status, lang_err, text)) if !lang_err.is_empty() || status >= 400 => {
                        tracing::warn!(status, error = %lang_err, zone, cookies = %cookie_names(&boot.jar), answer = %text, "Outlook refused the language and time zone post; asking the start-up again");
                    }
                    Ok((status, _, _)) => {
                        tracing::info!(
                            status,
                            zone,
                            "Outlook: the mailbox's language and time zone saved"
                        );
                    }
                    Err(e) => tracing::warn!(
                        "Outlook: the language and time zone post: {e:#}; asking the start-up again"
                    ),
                }
                saved = true;
                bo = "1";
            }
            StartupAnswer::LanguageAndTimeZone | StartupAnswer::Again => {
                // (A moment more each time; saving takes Outlook a moment.)
                if n < 3 {
                    let step = if saved { 1000 } else { 250 };
                    tokio::time::sleep(std::time::Duration::from_millis(step * (n as u64 + 1)))
                        .await;
                }
            }
            StartupAnswer::Failed => bail!("Outlook's start-up: {status} {err}"),
        }
    }
    bail!("Outlook's start-up didn't answer")
}

/// The language and time zone post on its own, after a StartupData for
/// its cookies: the test harness's check of the post, and a test mailbox
/// left without a language (OST Test 5 after TASK-0809's 417). Test
/// builds only: the product only needs the start-up, as Teams' page.
/// {status, zone, locale}.
#[cfg(any(test, feature = "dev-hooks"))]
#[cfg_attr(ost_coverage, coverage(off))]
pub async fn save_outlook_language_and_time_zone() -> Result<serde_json::Value> {
    let mut boot = OutlookBoot::new().await?;
    let (startup, startup_err, _) = boot.startup("").await;
    let zone = system_zone();
    let (status, err, text) = boot.post_language(&zone).await?;
    tracing::info!(startup, startup_error = %startup_err, status, error = %err, zone, cookies = %cookie_names(&boot.jar), "Outlook: the language and time zone post, on its own");
    if !err.is_empty() || status >= 400 {
        bail!("Outlook refused the language and time zone post: {status} {err} {text}");
    }
    Ok(serde_json::json!({
        "status": status,
        "zone": zone,
        "locale": browser_language(&boot.locale),
    }))
}

/// How long Outlook requests wait for the start-up before they go ahead
/// without it (it never holds OST up longer), and how long a failed one
/// rests before a later request tries it again (never in a loop).
const BOOT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(15);
const BOOT_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(300);

/// Where Outlook's start-up is: made, or when it last failed.
struct BootState {
    ready: bool,
    failed_at: Option<std::time::Instant>,
}

const NOT_BOOTED: BootState = BootState {
    ready: false,
    failed_at: None,
};

/// Whether a request should make the start-up now: not once it's made, nor
/// within [`BOOT_RETRY_AFTER`] of a failed one.
fn boot_due(st: &BootState, now: std::time::Instant) -> bool {
    !st.ready
        && st
            .failed_at
            .is_none_or(|t| now.duration_since(t) >= BOOT_RETRY_AFTER)
}

/// [`outlook_boot`] within [`BOOT_DEADLINE`]; whether it was made.
async fn boot_within_deadline() -> bool {
    match tokio::time::timeout(BOOT_DEADLINE, outlook_boot()).await {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            tracing::warn!("Outlook start-up: {e:#}; going ahead without it");
            false
        }
        Err(_) => {
            tracing::warn!(
                "Outlook start-up: no answer in {} s; going ahead without it",
                BOOT_DEADLINE.as_secs()
            );
            false
        }
    }
}

/// Outlook's start-up ([`outlook_boot`]) before OST's first Outlook
/// request, once it's made. Requests that come meanwhile wait for it, at
/// most [`BOOT_DEADLINE`]; a failed one is logged, the requests go ahead
/// (each then fails as Outlook answers it), and it's tried again only by a
/// request [`BOOT_RETRY_AFTER`] later. Tests make it only when they ask
/// for it ([`boot_outlook_in_tests`]), on their own thread, as the test
/// server's route is.
async fn outlook_ready() {
    #[cfg(not(test))]
    {
        static BOOT: tokio::sync::Mutex<BootState> = tokio::sync::Mutex::const_new(NOT_BOOTED);
        let mut st = BOOT.lock().await;
        if !boot_due(&st, std::time::Instant::now()) {
            return;
        }
        if boot_within_deadline().await {
            st.ready = true;
        } else {
            st.failed_at = Some(std::time::Instant::now());
        }
    }
    #[cfg(test)]
    {
        if !test_boot::WANTED.with(|w| w.get())
            || !test_boot::STATE.with(|s| boot_due(&s.borrow(), std::time::Instant::now()))
        {
            return;
        }
        let made = boot_within_deadline().await;
        test_boot::STATE.with(|s| {
            let mut s = s.borrow_mut();
            if made {
                s.ready = true;
            } else {
                s.failed_at = Some(std::time::Instant::now());
            }
        });
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod test_boot {
    thread_local! {
        pub static WANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        pub static STATE: std::cell::RefCell<super::BootState> = const { std::cell::RefCell::new(super::NOT_BOOTED) };
        pub static GATE: std::cell::Cell<Option<super::WeatherGate>> = const { std::cell::Cell::new(None) };
    }
}

/// Tests: make Outlook's start-up before this thread's first Outlook request.
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn boot_outlook_in_tests() {
    test_boot::WANTED.with(|w| w.set(true));
    test_boot::STATE.with(|s| *s.borrow_mut() = NOT_BOOTED);
    test_boot::GATE.with(|g| g.set(None));
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod boot_tests {
    use super::*;

    #[test]
    fn the_start_up_reads_its_answers_as_the_hosted_calendar() {
        use StartupAnswer::*;
        assert_eq!(startup_answer(200, "", "{\"owaUserConfig\":{}}"), Ready);
        // A 200 without JSON is asked again, as the page's check.
        assert_eq!(startup_answer(200, "", "<html>"), Again);
        for e in LANG_TZ_ERRORS {
            let named = format!("Microsoft.Exchange.Clients.Owa2.Server.Core.{e}");
            assert_eq!(startup_answer(500, &named, ""), LanguageAndTimeZone, "{e}");
            assert_eq!(
                startup_answer(200, "", &format!("{{\"ErrorCode\":\"{e}\"}}")),
                LanguageAndTimeZone,
                "{e}"
            );
        }
        for status in [204, 404, 408, 449, 507, 500, 503, 0] {
            assert_eq!(startup_answer(status, "", ""), Again, "{status}");
        }
        for status in [400, 401, 403] {
            assert_eq!(startup_answer(status, "", ""), Failed, "{status}");
        }
    }

    #[test]
    fn the_start_ups_settings_check_keeps_the_settings_it_saves() {
        let v = mailbox_settings_summary(
            r#"{"archiveFolder":"x","timeZone":"Pacific Standard Time","language":{"locale":"en-US","displayName":"English (United States)"},"dateFormat":"M/d/yyyy","timeFormat":"h:mm tt","workingHours":{}}"#,
        );
        assert_eq!(v["timeZone"], "Pacific Standard Time");
        assert_eq!(v["language"]["locale"], "en-US");
        assert_eq!(v["dateFormat"], "M/d/yyyy");
        assert!(v.get("archiveFolder").is_none());
        assert_eq!(mailbox_settings_summary("")["empty"], true);
    }

    #[test]
    fn the_start_up_is_made_once_and_a_failed_one_rests_before_it_is_tried_again() {
        let now = std::time::Instant::now();
        assert!(boot_due(&NOT_BOOTED, now));
        let made = BootState {
            ready: true,
            failed_at: None,
        };
        assert!(!boot_due(&made, now));
        let failed = BootState {
            ready: false,
            failed_at: Some(now),
        };
        assert!(!boot_due(&failed, now));
        assert!(!boot_due(&failed, now + BOOT_RETRY_AFTER / 2));
        assert!(boot_due(&failed, now + BOOT_RETRY_AFTER));
    }

    #[test]
    fn the_start_up_posts_the_language_and_time_zone_as_a_browser_names_them() {
        // (As the page's template writes them: the zone with its slash.)
        assert_eq!(
            lang_post_body("", "America/Los_Angeles"),
            "localeName=en-US&tzid=America/Los_Angeles&saveLanguageAndTimezone=1"
        );
        assert_eq!(
            lang_post_body("de-de", "Europe/Berlin"),
            "localeName=de-DE&tzid=Europe/Berlin&saveLanguageAndTimezone=1"
        );
        // A zone's "+" (and anything else a form would change) encoded.
        assert_eq!(
            lang_post_body("", "Etc/GMT+5"),
            "localeName=en-US&tzid=Etc/GMT%2B5&saveLanguageAndTimezone=1"
        );
        assert_eq!(browser_language("sr-latn-rs"), "sr-latn-RS");
        assert_eq!(browser_accept_language(""), "en-US,en;q=0.9");
        assert_eq!(browser_accept_language("ja-jp"), "ja-JP,ja;q=0.9");
    }

    #[test]
    fn the_start_up_keeps_outlooks_cookies_and_its_canary_as_the_page() {
        let mut jar = Vec::new();
        keep_cookies(
            &mut jar,
            &[
                "OIDC=1; path=/; secure; HttpOnly".to_string(),
                "X-OWA-CANARY=abc123; path=/; secure".to_string(),
                "UC=u1; path=/".to_string(),
            ],
        );
        assert_eq!(cookie_header(&jar), "OIDC=1; X-OWA-CANARY=abc123; UC=u1");
        assert_eq!(owa_canary(&jar), "abc123");
        // Set again: the newer one.
        keep_cookies(&mut jar, &["UC=u2; path=/".to_string()]);
        assert_eq!(cookie_header(&jar), "OIDC=1; X-OWA-CANARY=abc123; UC=u2");
        keep_cookies(&mut jar, &["X-OWA-CANARY-PRD=p9; path=/".to_string()]);
        assert_eq!(owa_canary(&jar), "abc123,p9");
        assert_eq!(cookie_names(&jar), "OIDC,X-OWA-CANARY,UC,X-OWA-CANARY-PRD");
        // No canary cookie: the page's placeholder.
        assert_eq!(owa_canary(&[]), "X-OWA-CANARY_cookie_is_null_or_empty");
        let mut odd = Vec::new();
        keep_cookies(&mut odd, &["nonsense".to_string(), "=x".to_string()]);
        assert!(odd.is_empty());
    }

    /// A start-up answer as Outlook gives Teams' hosted calendar (its shape
    /// from cal59, test2, 2026-12-24: a top-level `features` list of other
    /// things, the flights in `applicationSettings` ▸ `settings` ▸
    /// `Features`), with the given flights (name, on) and optional connected
    /// experiences (None: left out) and `PrivacySettings` section.
    fn startup_with(
        flights: &[(&str, bool)],
        connected: Option<serde_json::Value>,
        privacy_section: Option<serde_json::Value>,
    ) -> serde_json::Value {
        let mut features = serde_json::Map::new();
        features.insert("mini-copilot-features-enabled".into(), true.into());
        features.insert("acct-connected-settings".into(), false.into());
        for (name, on) in flights {
            features.insert((*name).into(), (*on).into());
        }
        let mut settings = serde_json::json!({"enableContentDownloadingExperiences": null});
        if let Some(c) = connected {
            settings["enableOptionalConnectedExperiences"] = c;
        }
        let mut app =
            serde_json::json!({"Features": features, "ToDo": {"isToDoFeaturesEnabled": true}});
        if let Some(p) = privacy_section {
            app["PrivacySettings"] = p;
        }
        serde_json::json!({
            "owaUserConfig": {"UserOptions": {"WeatherEnabled": 2},
                "PrimeSettings": {"Items": [
                    {"Id": "AppBarTiles", "Value": []},
                    {"Id": "PrivacyConfiguration", "Value": {"settings": settings,
                        "policy": {"allowOptionalConnectedExperiences": null}}},
                ]}},
            "features": [{"name": "a"}, {"name": "b"}],
            "applicationSettings": {"settings": app},
        })
    }

    /// TASK-0799: the weather only where Teams' hosted calendar offers it.
    #[test]
    fn the_weathers_gate_is_read_from_the_start_up_as_teams_reads_it() {
        let on = |b: &serde_json::Value| WeatherGate::from_startup(b);
        let w = (WEATHER_FLIGHT, true);
        // test2's own answer (cal59): the flight on, no privacy feature,
        // connected experiences null. The privacy checks don't apply.
        let (g, found) = on(&startup_with(&[w], Some(serde_json::Value::Null), None));
        assert!(found);
        assert_eq!(
            g,
            WeatherGate {
                flight: Some(true),
                privacy: false,
                roaming: false,
                connected: true
            }
        );
        assert!(g.allows());
        let privacy = (PRIVACY_FLIGHT, true);
        let section = |enabled: bool, roaming: bool| {
            Some(serde_json::json!({"enabled": enabled, "roamingEnabled": roaming}))
        };
        for (body, allows, why) in [
            (
                startup_with(&[], Some(true.into()), None),
                false,
                "no flight",
            ),
            (
                startup_with(&[(WEATHER_FLIGHT, false)], Some(true.into()), None),
                false,
                "flight off",
            ),
            // Without the privacy feature, connected experiences off doesn't matter.
            (
                startup_with(&[w], Some(false.into()), None),
                true,
                "privacy feature off",
            ),
            (
                startup_with(&[w], Some(false.into()), section(false, true)),
                true,
                "roaming without the feature",
            ),
            (
                startup_with(&[w, privacy], Some(true.into()), None),
                true,
                "connected on",
            ),
            (
                startup_with(&[w, privacy], Some(false.into()), None),
                false,
                "connected off",
            ),
            (
                startup_with(&[w], Some(false.into()), section(true, false)),
                false,
                "the feature from its settings section",
            ),
            // Unset: on, unless the reprompt flight is on.
            (
                startup_with(&[w, privacy], None, None),
                true,
                "connected unset",
            ),
            (
                startup_with(&[w, privacy], Some("yes".into()), None),
                true,
                "connected not a boolean",
            ),
            (
                startup_with(&[w, privacy, (PRIVACY_REPROMPT_FLIGHT, true)], None, None),
                false,
                "unset, reprompt on",
            ),
            (
                startup_with(
                    &[w, privacy, (PRIVACY_ROAMING_FLIGHT, true)],
                    Some(true.into()),
                    None,
                ),
                false,
                "settings roam",
            ),
            (
                startup_with(&[w], Some(true.into()), section(true, true)),
                false,
                "roaming from the settings section",
            ),
        ] {
            assert_eq!(on(&body).0.allows(), allows, "{why}");
        }
        // No Features where Teams reads them: the flights are unknown. The
        // top-level `features` list, or Features one level up, aren't them.
        for body in [
            serde_json::json!({"owaUserConfig": {}, "features": [{"name": WEATHER_FLIGHT}]}),
            serde_json::json!({"applicationSettings": {"Features": {WEATHER_FLIGHT: true}}}),
            serde_json::json!({"applicationSettings": {"settings": {"Features": [WEATHER_FLIGHT]}}}),
            serde_json::Value::Null,
        ] {
            let (g, found) = on(&body);
            assert_eq!((g.flight, found), (None, false), "{body}");
            assert!(!g.allows());
        }
        // Flight names in any case, as the hosted calendar lowercases them.
        let b = startup_with(&[("CAL-MF-calendarweatherdetails", true)], None, None);
        assert!(on(&b).0.allows());
        // Features neither a map nor a list: no flight is on.
        assert!(!feature_on(
            &serde_json::json!("CAL-MF-calendarWeatherDetails"),
            WEATHER_FLIGHT
        ));
        assert!(!feature_on(&serde_json::Value::Null, WEATHER_FLIGHT));
    }

    #[test]
    fn the_weather_setting_is_on_unless_the_user_turned_it_off() {
        for (v, on) in [
            (serde_json::json!(0), true),
            (serde_json::json!(2), true),
            (serde_json::json!(1), false),
            (serde_json::json!(3), false),
            (serde_json::json!("Enabled"), true),
            (serde_json::json!("FirstRun"), true),
            (serde_json::json!("Disabled"), false),
            (serde_json::Value::Null, false),
            (serde_json::json!(true), false),
        ] {
            assert_eq!(weather_setting_on(&v), on, "{v}");
        }
    }

    #[test]
    fn the_week_offers_the_weather_only_through_the_gate() {
        let open = WeatherGate {
            flight: Some(true),
            privacy: true,
            roaming: false,
            connected: true,
        };
        let shut = WeatherGate {
            connected: false,
            ..open
        };
        let config = |w: serde_json::Value| {
            serde_json::json!({"UserOptions": {"WeatherEnabled": w, "WeatherUnit": 1,
            "WeatherLocations": [{"Name": "Seattle"}]}})
        };
        let enabled = |c: &serde_json::Value, g| {
            week_options(c, &serde_json::Value::Null, g)["weather"]["enabled"].as_bool()
        };
        assert_eq!(enabled(&config(2.into()), Some(open)), Some(true));
        assert_eq!(enabled(&config(0.into()), Some(open)), Some(true));
        // The user's "Disabled" always hides it.
        assert_eq!(enabled(&config(1.into()), Some(open)), Some(false));
        assert_eq!(enabled(&config(2.into()), Some(shut)), Some(false));
        assert_eq!(enabled(&config(2.into()), None), Some(false));
        let w = week_options(&config(2.into()), &serde_json::Value::Null, Some(open));
        assert_eq!(w["weather"]["unit"], 1);
        assert_eq!(w["weather"]["locations"][0]["Name"], "Seattle");
    }
}

/// The mailbox's settings Outlook's start-up saves (Graph
/// `mailboxSettings`: timeZone, language, date and time formats), for the
/// test harness's checks of it (TASK-0809). Test builds only.
#[cfg(any(test, feature = "dev-hooks"))]
#[cfg_attr(ost_coverage, coverage(off))]
pub async fn mailbox_settings_for_test(client: &TeamsClient) -> Result<serde_json::Value> {
    let text = client
        .graph_get("/me/mailboxSettings")
        .await?
        .text()
        .await?;
    Ok(mailbox_settings_summary(&text))
}

/// The settings the start-up saves, out of Graph's `mailboxSettings`
/// answer (it has much else, and the harness logs a line): timeZone,
/// language, the date and time formats; a mailbox never opened in Outlook
/// on the web answers empty.
#[cfg(any(test, feature = "dev-hooks"))]
#[cfg_attr(ost_coverage, coverage(off))]
fn mailbox_settings_summary(text: &str) -> serde_json::Value {
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(v) => serde_json::json!({
            "timeZone": v["timeZone"],
            "language": v["language"],
            "dateFormat": v["dateFormat"],
            "timeFormat": v["timeFormat"],
        }),
        Err(_) => serde_json::json!({ "empty": text.trim().is_empty() }),
    }
}

/// One Outlook on the web service action as Teams' hosted calendar sends
/// it: the request JSON URL-encoded in `x-owa-urlpostdata`, an empty body,
/// and its headers (`action`, `x-owa-actionsource`, `x-req-source:
/// Calendar`, `x-owa-hosted-ux: true`, a session and correlation id, the
/// tenant, `prefer: IdType="ImmutableId"…`).
pub async fn owa_action(action: &str, body: &serde_json::Value) -> Result<serde_json::Value> {
    if !action.bytes().all(|b| b.is_ascii_alphanumeric()) {
        bail!("Not an action: {action}");
    }
    outlook_ready().await;
    let (token, _) = crate::auth::oauth::brokered_token(
        HOSTED_CALENDAR_APP,
        "https://outlook.office.com",
        "https://outlook.office.com/.default",
        None,
    )
    .await?;
    let tenant = crate::config::Config::load()
        .ok()
        .and_then(|c| c.tenant_id())
        .unwrap_or_default();
    static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let session = SESSION.get_or_init(|| uuid::Uuid::new_v4().to_string());
    let anchor = crate::config::Config::load()
        .ok()
        .and_then(|c| c.object_id())
        .map(|o| format!("OID:{o}@{tenant}"))
        .unwrap_or_default();
    // encodeURIComponent, as the page encodes it: a space is %20 (a "+"
    // would reach the service as a plus: "Pacific+Standard+Time").
    let data = url::form_urlencoded::byte_serialize(body.to_string().as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    // A small request goes in the X-OWA-UrlPostData header, a large one
    // (GetCalendarEvent, an UpdateCalendarEvent with pictures in its body)
    // as the request's body, as the page sends them (captured 2026-11-24).
    let (data, payload) = if data.len() > 4096 {
        (String::new(), body.to_string())
    } else {
        (data, String::new())
    };
    let req = crate::auth::token_hosts::http_client()
        .post(format!(
            "https://outlook.office.com/owa/service.svc?action={action}&app=Calendar"
        ))
        .bearer_auth(token)
        .header("x-anchormailbox", anchor)
        .header("user-agent", OWA_USER_AGENT)
        .header("action", action)
        .header("x-owa-actionsource", action)
        .header("x-req-source", "Calendar")
        .header("x-owa-hosted-ux", "true")
        .header("x-owa-host-app", "teams_desktop")
        .header("origin", "https://outlook.office.com")
        .header("x-owa-sessionid", session.as_str())
        .header("x-owa-correlationid", uuid::Uuid::new_v4().to_string())
        .header("x-tenantid", tenant)
        .header(
            "prefer",
            "IdType=\"ImmutableId\", exchange.behavior=\"IncludeThirdPartyOnlineMeetingProviders\"",
        )
        .header("content-type", "application/json; charset=utf-8");
    let req = if data.is_empty() {
        req
    } else {
        req.header("x-owa-urlpostdata", data)
    };
    let resp = req
        .body(payload)
        .send_guarded()
        .await
        .with_context(|| format!("{action} failed"))?;
    let status = resp.status();
    let err = resp
        .headers()
        .get("x-owa-error")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let text = resp.text().await.unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let class = v
        .pointer("/Body/ResponseClass")
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    tracing::debug!(action, %status, class, code = v.pointer("/Body/ResponseCode").and_then(|c| c.as_str()).unwrap_or_default(), "Outlook action answered");
    // An empty 204 is no answer: Outlook didn't take the action, not a
    // success (every action of a mailbox never opened in Outlook on the
    // web, until its start-up saves its language and time zone: OST Test 3,
    // 4 and 6, TASK-0809).
    if status == reqwest::StatusCode::NO_CONTENT && text.trim().is_empty() {
        bail!("{action}: Outlook gave no answer (204)");
    }
    if !status.is_success() || class == "Error" {
        let msg = v
            .pointer("/Body/MessageText")
            .or_else(|| v.pointer("/Body/FaultMessage"))
            .or_else(|| v.pointer("/Body/ExceptionName"))
            .and_then(|c| c.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("{err} {}", text.chars().take(300).collect::<String>()));
        bail!("{action}: {status} {msg}");
    }
    Ok(v)
}

/// Whether an Outlook action's answer confirms it (TASK-0836): its
/// `ResponseCode` (in the first response message, or on the body itself as
/// `CancelCalendarEvent` puts it, with or without the `Body` wrapper) is
/// `NoError`, or it has none and its `ResponseClass` says `Success`. Any
/// other code fails with that code; an answer with neither (empty, a page,
/// another shape) fails too, as nothing says Outlook did it. `what` is what
/// was asked ("cancel the event").
pub(crate) fn owa_confirmed(v: &serde_json::Value, what: &str) -> Result<()> {
    let first = |paths: &[&str]| {
        paths
            .iter()
            .find_map(|p| v.pointer(p).and_then(|c| c.as_str()))
    };
    let code = first(&[
        "/Body/ResponseMessages/Items/0/ResponseCode",
        "/Body/ResponseCode",
        "/ResponseMessages/Items/0/ResponseCode",
        "/ResponseCode",
    ]);
    let class = first(&[
        "/Body/ResponseMessages/Items/0/ResponseClass",
        "/Body/ResponseClass",
        "/ResponseMessages/Items/0/ResponseClass",
        "/ResponseClass",
    ]);
    match (code, class) {
        (Some("NoError"), _) | (None, Some("Success")) => Ok(()),
        (Some(code), _) => bail!("Outlook didn't {what}: {code}"),
        (None, _) => bail!("Outlook didn't confirm that it could {what}"),
    }
}

/// One Outlook web service request (`https://outlook.office.com/<path>`) as
/// Teams' hosted calendar sends it: its token (the hosted calendar's app,
/// through Teams' broker), `x-anchormailbox`, the session id,
/// `x-outlook-client: owa` and a browser User-Agent. Its settings live
/// there: `ows/v1.0/OutlookOptions` (Time scale, the day count),
/// `ows/v1/OutlookCloudSettings/settings` (the Filter menu's
/// `calendar_filters`) and `ows/v1/SaveCalendarView` (Saved views).
pub async fn ows(
    method: reqwest::Method,
    path: &str,
    body: Option<&serde_json::Value>,
) -> Result<serde_json::Value> {
    if !ows_path_ok(path) {
        bail!("Not an Outlook service path: {path}");
    }
    outlook_ready().await;
    let (token, _) = crate::auth::oauth::brokered_token(
        HOSTED_CALENDAR_APP,
        "https://outlook.office.com",
        "https://outlook.office.com/.default",
        None,
    )
    .await?;
    let tenant = crate::config::Config::load()
        .ok()
        .and_then(|c| c.tenant_id())
        .unwrap_or_default();
    let anchor = crate::config::Config::load()
        .ok()
        .and_then(|c| c.object_id())
        .map(|o| format!("OID:{o}@{tenant}"))
        .unwrap_or_default();
    static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let session = SESSION.get_or_init(|| uuid::Uuid::new_v4().to_string());
    let mut req = crate::auth::token_hosts::http_client()
        .request(method.clone(), format!("https://outlook.office.com/{path}"))
        .bearer_auth(token)
        .header("x-anchormailbox", anchor)
        .header("user-agent", OWA_USER_AGENT)
        .header("x-outlook-client", "owa")
        .header("x-owa-sessionid", session.as_str())
        .header("x-owa-hosted-ux", "true")
        .header("x-owa-host-app", "teams_desktop")
        .header("x-req-source", "Calendar")
        .header(
            "prefer",
            "IdType=\"ImmutableId\", exchange.behavior=\"IncludeThirdPartyOnlineMeetingProviders\"",
        )
        .header("origin", "https://outlook.office.com");
    if let Some(b) = body {
        req = req.json(b);
    }
    let resp = req
        .send_guarded()
        .await
        .with_context(|| format!("{method} {path} failed"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!(
            "{method} {path}: {status} {}",
            text.chars().take(300).collect::<String>()
        );
    }
    Ok(serde_json::from_str(&text).unwrap_or(serde_json::Value::Null))
}

/// The calendar's own settings as Teams' calendar keeps them: Time scale
/// (minutes) and the Day view's day count (CalendarSurfaceOptions'
/// `timeScaleSetting` and `numDaysInDayRange`; 0 means the default, 30 and
/// 1), the Filter menu's unchecked values (`calendar_filters`, an array of
/// `[filterType, [values]]`; null when you never set it), your saved views,
/// and your categories (name and preset colour).
pub async fn calendar_prefs(client: &TeamsClient) -> Result<serde_json::Value> {
    let options = ows(reqwest::Method::GET, "ows/v1.0/OutlookOptions", None).await;
    let surface = options
        .as_ref()
        .ok()
        .and_then(|v| v.get("options").and_then(|o| o.as_array()).cloned())
        .unwrap_or_default()
        .into_iter()
        .find(is_surface_options)
        .unwrap_or(serde_json::Value::Null);
    if let Err(e) = &options {
        tracing::warn!("calendar options: {e:#}");
    }
    let filters = ows(
        reqwest::Method::GET,
        "ows/v1/OutlookCloudSettings/settings/?settingname=calendar_filters",
        None,
    )
    .await
    .map_err(|e| tracing::warn!("calendar filters: {e:#}"))
    .ok()
    .and_then(|v| cloud_setting_value(&v, "calendar_filters"));
    // The mini month's month count (Teams' chevron under it: one or two).
    let mini_months = ows(
        reqwest::Method::GET,
        "ows/v1/OutlookCloudSettings/settings/?settingname=calendar_minimonthcount",
        None,
    )
    .await
    .ok()
    .and_then(|v| cloud_setting_value(&v, "calendar_minimonthcount"))
    .and_then(|v| v.as_u64())
    .filter(|n| *n == 1 || *n == 2)
    .unwrap_or(1);
    // Outlook's "Add online meeting to all meetings" (Calendar settings,
    // Events and invitations: the `onlinemeetings_enabledbydefault` cloud
    // setting, its value "true" or "false"). Teams' New event form turns
    // its Teams meeting on when someone is invited only while it's on
    // (the hosted calendar's isOnlineMeetingByDefault, TASK-1016). Null
    // when it can't be read or was never set: what Teams does then isn't
    // measured yet, so the form keeps turning it on for people invited.
    let online_by_default = ows(
        reqwest::Method::GET,
        "ows/v1/OutlookCloudSettings/settings/?settingname=onlinemeetings_enabledbydefault",
        None,
    )
    .await
    .map_err(|e| tracing::debug!("online meetings by default: {e:#}"))
    .ok()
    .and_then(|v| cloud_setting_on(&v, "onlinemeetings_enabledbydefault"));
    // Your working hours (where the calendar opens on a week without
    // today: the first working day's start).
    let working_hours = match client.graph_get("/me/mailboxSettings/workingHours").await {
        Ok(r) => r.json::<serde_json::Value>().await.unwrap_or_default(),
        Err(e) => {
            tracing::debug!("working hours: {e:#}");
            serde_json::Value::Null
        }
    };
    // Your calendar's week as Outlook keeps it (Calendar settings: "Show the
    // first day of the week as", Work hours and location, "Show week
    // numbers"): the hosted calendar boots with them in UserOptions.
    // (The weather's gate comes from Outlook's start-up, made before this
    // first Outlook request.)
    let week = match owa_action("GetOwaUserConfiguration", &serde_json::json!({})).await {
        Ok(v) => week_options(&v, &working_hours, weather_gate()),
        Err(e) => {
            tracing::debug!("calendar week options: {e:#}");
            week_options(&serde_json::Value::Null, &working_hours, weather_gate())
        }
    };
    let views = ows(reqwest::Method::GET, "ows/v1/SaveCalendarView", None)
        .await
        .map_err(|e| tracing::warn!("saved views: {e:#}"))
        .ok()
        .and_then(|v| v.get("savedViews").cloned())
        .unwrap_or(serde_json::json!([]));
    let categories: Vec<serde_json::Value> =
        match client.graph_get("/me/outlook/masterCategories").await {
            Ok(r) => r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v.get("value").and_then(|c| c.as_array()).cloned())
                .unwrap_or_default()
                .into_iter()
                .map(|c| serde_json::json!({ "name": c["displayName"], "color": c["color"] }))
                .collect(),
            Err(e) => {
                tracing::warn!("categories: {e:#}");
                Vec::new()
            }
        };
    // Your calendar's folder id as Outlook names it (saved views keep it).
    let calendar_id = match client.graph_get("/me/calendar?$select=id").await {
        Ok(r) => r
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v["id"].as_str().map(ews_id))
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    let n = |k: &str, default: u64| {
        surface
            .get(k)
            .and_then(|x| x.as_u64())
            .filter(|x| *x > 0)
            .unwrap_or(default)
    };
    Ok(serde_json::json!({
        "timeScale": n("timeScaleSetting", 30),
        "numDays": n("numDaysInDayRange", 1),
        "filters": filters,
        "savedViews": views,
        "categories": categories,
        "miniMonths": mini_months,
        "onlineByDefault": online_by_default,
        "workingHours": {
            "days": working_hours["daysOfWeek"],
            "start": working_hours["startTime"],
            "end": working_hours["endTime"],
        },
        "week": week,
        "calendarId": calendar_id,
        "objectId": crate::config::Config::load().ok().and_then(|c| c.object_id()).unwrap_or_default(),
        "tenantId": crate::config::Config::load().ok().and_then(|c| c.tenant_id()).unwrap_or_default(),
        // A Copilot licence (authz licenseDetails isCopilot): the calendar's
        // Copilot entry points.
        "copilot": client.license_details().and_then(|l| l.get("isCopilot").and_then(|b| b.as_bool())).unwrap_or(false),
    }))
}

/// The calendar's week from Outlook's user configuration
/// (`GetOwaUserConfiguration` → `UserOptions`: `WeekStartDay` 0 Sunday …
/// 6 Saturday, `ShowWeekNumbers`, `FirstWeekOfYear` and `WorkingHours`
/// `{WorkDays (a bitmask from Sunday 1 to Saturday 64),
/// WorkHoursStartTimeInMinutes, WorkHoursEndTimeInMinutes}`, read from
/// Teams' hosted calendar 2026-12-09), or, without it, Graph's working
/// hours with a Sunday week: `{weekStart, workDays: [0..6], workStart,
/// workEnd (minutes), weekNumbers, firstWeekOfYear}`.
pub fn week_options(
    config: &serde_json::Value,
    graph_hours: &serde_json::Value,
    gate: Option<WeatherGate>,
) -> serde_json::Value {
    let opts = &config["UserOptions"];
    let wh = &opts["WorkingHours"];
    let mask = wh["WorkDays"].as_u64().filter(|m| (1..128).contains(m));
    let days: Vec<u64> = match mask {
        Some(m) => (0..7).filter(|d| m & (1 << d) != 0).collect(),
        None => {
            const NAMES: [&str; 7] = [
                "sunday",
                "monday",
                "tuesday",
                "wednesday",
                "thursday",
                "friday",
                "saturday",
            ];
            let named: Vec<u64> = graph_hours["daysOfWeek"]
                .as_array()
                .map(|a| {
                    let mut v: Vec<u64> = a
                        .iter()
                        .filter_map(|d| d.as_str())
                        .filter_map(|d| NAMES.iter().position(|n| n.eq_ignore_ascii_case(d)))
                        .map(|i| i as u64)
                        .collect();
                    v.sort_unstable();
                    v.dedup();
                    v
                })
                .unwrap_or_default();
            if named.is_empty() {
                vec![1, 2, 3, 4, 5]
            } else {
                named
            }
        }
    };
    // "08:00:00.0000000" as minutes.
    let graph_minutes = |k: &str| {
        let t = graph_hours[k].as_str()?;
        let mut p = t.split(':').map(|x| x.parse::<f64>().ok());
        Some((p.next()?? * 60.0 + p.next()??) as u64)
    };
    let minutes = |k: &str, graph: &str, default: u64| {
        wh[k]
            .as_u64()
            .filter(|m| *m <= 1440)
            .or_else(|| graph_minutes(graph))
            .unwrap_or(default)
    };
    let (start, end) = (
        minutes("WorkHoursStartTimeInMinutes", "startTime", 480),
        minutes("WorkHoursEndTimeInMinutes", "endTime", 1020),
    );
    serde_json::json!({
        "weekStart": opts["WeekStartDay"].as_u64().filter(|d| *d < 7).unwrap_or(0),
        "workDays": days,
        "workStart": start,
        "workEnd": if end > start { end } else { 1440 },
        "weekNumbers": opts["ShowWeekNumbers"].as_bool().unwrap_or(false),
        "firstWeekOfYear": opts["FirstWeekOfYear"].as_u64().unwrap_or(0),
        // Calendar settings ▸ Weather, where Teams would offer it (the
        // start-up's gate); otherwise off, and no forecast is asked for.
        "weather": {
            "enabled": weather_setting_on(&opts["WeatherEnabled"]) && gate.is_some_and(|g| g.allows()),
            "unit": opts["WeatherUnit"].as_u64().unwrap_or(0),
            "locations": opts["WeatherLocations"].as_array().cloned().unwrap_or_default(),
        },
    })
}

fn is_surface_options(o: &serde_json::Value) -> bool {
    o.get("feature")
        .is_some_and(|f| f.as_u64() == Some(15) || f.as_str() == Some("CalendarSurfaceOptions"))
        || o.get("timeScaleSetting").is_some()
}

/// An OutlookCloudSettings boolean as Outlook reads it (`"true" ===
/// value.toLowerCase()`): on for "true" in any case or true, off for any
/// other value; None when the setting isn't there.
fn cloud_setting_on(v: &serde_json::Value, name: &str) -> Option<bool> {
    let list = v
        .as_array()
        .or_else(|| v.get("value").and_then(|x| x.as_array()))?;
    let s = list.iter().find(|s| {
        s["name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })?;
    Some(
        s["value"].as_bool() == Some(true)
            || s["value"]
                .as_str()
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("true")),
    )
}

/// One OutlookCloudSettings value by name (a JSON setting parsed).
fn cloud_setting_value(v: &serde_json::Value, name: &str) -> Option<serde_json::Value> {
    let list = v
        .as_array()
        .or_else(|| v.get("value").and_then(|x| x.as_array()))?;
    let s = list.iter().find(|s| {
        s["name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })?;
    match &s["value"] {
        serde_json::Value::String(t) => serde_json::from_str(t).ok(),
        other if !other.is_null() => Some(other.clone()),
        _ => None,
    }
}

/// Keep the Filter menu's unchecked values, as Teams' calendar saves them:
/// the `calendar_filters` roaming setting, registered with the global
/// scope (type JSON, its value the `[filterType, [values]]` entries as a
/// string; the account scope answers "Requested scope doesn't match
/// registered scope: Global").
pub async fn set_calendar_filters(filters: &serde_json::Value) -> Result<()> {
    let body = serde_json::json!([{
        "itemClass": "RoamingSetting",
        "name": "calendar_filters",
        "scope": "global",
        "type": "JSON",
        "value": filters.to_string(),
    }]);
    ows(
        reqwest::Method::PATCH,
        "ows/v1/OutlookCloudSettings/settings/global",
        Some(&body),
    )
    .await?;
    Ok(())
}

/// The mini month's month count, as Teams' chevron under it keeps it: the
/// `calendar_minimonthcount` roaming setting (global scope, an Int).
pub async fn set_mini_month_count(count: u8) -> Result<()> {
    if !(1..=2).contains(&count) {
        bail!("The mini month shows one or two months");
    }
    let body = serde_json::json!([{
        "itemClass": "RoamingSetting",
        "name": "calendar_minimonthcount",
        "scope": "global",
        "type": "Int",
        "value": count.to_string(),
    }]);
    ows(
        reqwest::Method::PATCH,
        "ows/v1/OutlookCloudSettings/settings/global",
        Some(&body),
    )
    .await?;
    Ok(())
}

/// Change CalendarSurfaceOptions fields (`timeScaleSetting`,
/// `numDaysInDayRange`) as Teams' calendar does: the whole feature's
/// options with the change, PATCHed (POSTed the first time) to
/// `ows/v1.0/OutlookOptions/CalendarSurfaceOptions` with a correlation id.
pub async fn set_surface_options(change: &serde_json::Value) -> Result<()> {
    let all = ows(reqwest::Method::GET, "ows/v1.0/OutlookOptions", None)
        .await
        .unwrap_or_default();
    let current = all
        .get("options")
        .and_then(|o| o.as_array())
        .and_then(|l| l.iter().find(|o| is_surface_options(o)).cloned());
    let existed = current
        .as_ref()
        .is_some_and(|c| c.get("lastModifiedDateTime").is_some());
    let mut options = current.unwrap_or_else(|| serde_json::json!({ "feature": 15 }));
    if let (Some(o), Some(c)) = (options.as_object_mut(), change.as_object()) {
        for k in [
            "feature@is.Queryable",
            "feature@odata.type",
            "createdDateTime",
            "lastModifiedDateTime",
        ] {
            o.remove(k);
        }
        for (k, v) in c {
            o.insert(k.clone(), v.clone());
        }
    }
    let body = serde_json::json!({ "correlationId": uuid::Uuid::new_v4().to_string(), "options": options });
    let method = if existed {
        reqwest::Method::PATCH
    } else {
        reqwest::Method::POST
    };
    ows(
        method,
        "ows/v1.0/OutlookOptions/CalendarSurfaceOptions",
        Some(&body),
    )
    .await?;
    Ok(())
}

/// Save a calendar view (Saved views ▸ Save current view, or Edit) as
/// Teams' calendar does: `PUT ows/v1/SaveCalendarView` with the view
/// (`id`, `viewName`, `viewIcon`, `selectedCalendarIds`, `dateRangeType`,
/// `splitView`, `numDaysInDayRange`, `chosenHotkey`, and `filterState` as
/// the filters' entries in a string). A new view gets its id here.
pub async fn save_calendar_view(view: &serde_json::Value) -> Result<serde_json::Value> {
    let mut v = view.clone();
    if v.get("id")
        .and_then(|i| i.as_str())
        .is_none_or(str::is_empty)
    {
        v["id"] = serde_json::json!(uuid::Uuid::new_v4().to_string());
    }
    if let Some(f) = v
        .get("filterState")
        .filter(|f| !f.is_string() && !f.is_null())
        .cloned()
    {
        v["filterState"] = serde_json::json!(f.to_string());
    }
    ows(reqwest::Method::PUT, "ows/v1/SaveCalendarView", Some(&v)).await?;
    Ok(v)
}

/// Delete a saved view (`DELETE ows/v1/SaveCalendarView/{id}`).
pub async fn delete_calendar_view(id: &str) -> Result<()> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        bail!("Not a saved view id");
    }
    ows(
        reqwest::Method::DELETE,
        &format!("ows/v1/SaveCalendarView/{id}"),
        None,
    )
    .await?;
    Ok(())
}

/// Your mailbox's time zone (its Windows name, e.g. "Pacific Standard
/// Time"); "UTC" while it can't be read. Only an answer is kept: a failed
/// read (offline, a token not ready yet) is asked again next time.
pub async fn mailbox_time_zone() -> String {
    static TZ: tokio::sync::OnceCell<String> = tokio::sync::OnceCell::const_new();
    let read = TZ
        .get_or_try_init(|| async {
            let client = TeamsClient::new().await?;
            let v: serde_json::Value = client
                .graph_get("/me/mailboxSettings/timeZone")
                .await?
                .json()
                .await?;
            mailbox_zone_of(&v).context("The mailbox has no time zone")
        })
        .await;
    match read {
        Ok(t) => t.clone(),
        Err(e) => {
            tracing::debug!("mailbox time zone: {e:#}");
            "UTC".into()
        }
    }
}

/// The zone in Graph's `mailboxSettings/timeZone` answer, if it names one.
fn mailbox_zone_of(v: &serde_json::Value) -> Option<String> {
    v.get("value")
        .and_then(|t| t.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// The organizer, as Teams' scheduling form names them.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Me {
    pub name: String,
    pub mail: String,
    pub mri: String,
}

/// You as the organizer, your mail and name from Graph when the sign-in
/// didn't give them.
pub async fn organizer(client: &TeamsClient, me: &Me) -> Me {
    if !me.mail.is_empty() && !me.name.is_empty() {
        return me.clone();
    }
    let mut out = me.clone();
    if let Ok(r) = client.graph_get("/me?$select=mail,displayName,id").await {
        let v: serde_json::Value = r.json().await.unwrap_or_default();
        if out.mail.is_empty() {
            out.mail = v["mail"].as_str().unwrap_or_default().to_string();
        }
        if out.name.is_empty() {
            out.name = v["displayName"].as_str().unwrap_or_default().to_string();
        }
        if out.mri.is_empty() {
            out.mri = v["id"]
                .as_str()
                .map(crate::identity::work_user_mri)
                .unwrap_or_default();
        }
    }
    out
}

/// How many days Teams' form asks free/busy for (from the meeting's day).
const AVAILABILITY_DAYS: i64 = 5;

/// Free/busy for people as Teams' form asks for it (`PUT
/// {mt}/v2.0/me/calendars/schedules`, "AttendeeAvailabilityOnly"): each
/// address's strongest status over `[start, end)` (RFC 3339), and your time
/// zone as the middle tier names it ("PacificSt", the form's
/// eventTimeZone).
pub async fn availability(
    client: &TeamsClient,
    me: &Me,
    people: &[(String, String)],
    start: &str,
    end: &str,
) -> Result<(serde_json::Value, String)> {
    let me = &organizer(client, me).await;
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let mut attendees = vec![
        serde_json::json!({"type": "Organizer", "address": me.mail, "name": me.name, "mri": me.mri, "role": "Admin"}),
    ];
    for (mail, name) in people {
        attendees.push(
            serde_json::json!({"type": "Required", "address": mail, "name": name, "role": "Admin"}),
        );
    }
    let s = crate::clock::parse_rfc3339(start)?;
    let e = crate::clock::parse_rfc3339(end)?;
    // As Teams asks: UTC with milliseconds, the day's start, whole days.
    let utc =
        |d: &jiff::ZonedDateTime| crate::clock::format(d.timestamp(), "%Y-%m-%dT%H:%M:%S.000Z");
    // The day's start at the time's own offset.
    let day0 =
        crate::clock::single(s.time_zone(), s.date().at(0, 0, 0, 0)).unwrap_or_else(|| s.clone());
    // Teams' form asks for five days from the meeting's day (its
    // availability provider's getStatus, captured on winpc 2026-11-29:
    // numberOfDays 5, the local midnight to five days on), or the meeting's
    // own days when it is longer.
    let days = ((e.duration_since(&day0).as_hours() + 23) / 24).max(AVAILABILITY_DAYS);
    let body = serde_json::json!({
        "attendees": attendees,
        "minimumSuggestionQuality": "Good",
        "numberOfDays": days.max(1),
        "requestType": "AttendeeAvailabilityOnly",
        "startDate": utc(&day0), "startTime": utc(&day0), "startDateTimeZone": "Utc",
        "meetingDurationInMinutes": e.duration_since(&s).as_mins().max(0),
        "endTime": utc(&(&day0 + crate::clock::days(days.max(1))))
    });
    let v: serde_json::Value = client
        .http()
        .put(format!("{base}/v2.0/me/calendars/schedules"))
        .headers(mt_headers(client, &token))
        .json(&body)
        .send_guarded()
        .await?
        .error_for_status()
        .context("Availability")?
        .json()
        .await?;
    let mut out = serde_json::Map::new();
    let mut tz = String::new();
    for u in v.as_array().into_iter().flatten() {
        let who = u
            .get("userPrincipalName")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_lowercase();
        if who == me.mail.to_lowercase() {
            tz = u
                .get("timeZone")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string();
        }
        out.insert(who, serde_json::json!(busiest(u, &s, &e)));
    }
    Ok((serde_json::Value::Object(out), tz))
}

/// The strongest status overlapping `[s, e)`, as Teams' attendee chips
/// show it.
fn busiest(
    u: &serde_json::Value,
    s: &jiff::ZonedDateTime,
    e: &jiff::ZonedDateTime,
) -> &'static str {
    let named = |st: &str| match st {
        "Oof" => ("Oof", 4),
        "Busy" => ("Busy", 3),
        "Tentative" => ("Tentative", 2),
        "WorkingElsewhere" => ("WorkingElsewhere", 1),
        _ => ("Free", 0),
    };
    let mut best = ("Free", 0);
    for ev in u
        .get("freeBusyEvents")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        let t = |k: &str| {
            ev.get(k)
                .and_then(|x| x.as_str())
                .and_then(|x| crate::clock::parse_rfc3339(x).ok())
        };
        let (Some(a), Some(b)) = (t("startTime"), t("endTime")) else {
            continue;
        };
        if a < *e && b > *s {
            let n = named(
                ev.get("freeBusyStatus")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default(),
            );
            if n.1 > best.1 {
                best = n;
            }
        }
    }
    best.0
}

/// A local time with its offset ("2026-11-17T15:00:00-08:00") as UTC
/// ("2026-11-17T23:00:00").
pub fn offset_to_utc(t: &str) -> Result<String> {
    let b = t.as_bytes();
    let num = |a: usize, n: usize| -> Result<i64> {
        t.get(a..a + n)
            .and_then(|x| x.parse::<i64>().ok())
            .with_context(|| format!("Not a time: {t}"))
    };
    if b.len() < 19 {
        bail!("Not a time: {t}");
    }
    let (y, mo, d, h, mi, se) = (
        num(0, 4)?,
        num(5, 2)?,
        num(8, 2)?,
        num(11, 2)?,
        num(14, 2)?,
        num(17, 2)?,
    );
    // The offset after the seconds (and any fraction): Z, +HH:MM or -HH:MM.
    let rest = &t[19..];
    let rest = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let off = if rest.is_empty() || rest == "Z" {
        0
    } else {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let hh: i64 = rest
            .get(1..3)
            .and_then(|x| x.parse().ok())
            .with_context(|| format!("Not a time: {t}"))?;
        let mm: i64 = rest.get(4..6).and_then(|x| x.parse().ok()).unwrap_or(0);
        sign * (hh * 60 + mm)
    };
    // Days from the civil date (Howard Hinnant's days_from_civil), then back.
    let days = |y: i64, m: i64, d: i64| {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    };
    let mins = days(y, mo, d) * 1440 + h * 60 + mi - off;
    let (z, m_of_day) = (mins.div_euclid(1440), mins.rem_euclid(1440));
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dd = doy - (153 * mp + 2) / 5 + 1;
    let mm = if mp < 10 { mp + 3 } else { mp - 9 };
    let yy = yoe + era * 400 + if mm <= 2 { 1 } else { 0 };
    Ok(format!(
        "{yy:04}-{mm:02}-{dd:02}T{:02}:{:02}:{se:02}",
        m_of_day / 60,
        m_of_day % 60
    ))
}

/// The zone a new event on another of your calendars goes in: none for a
/// single timed event (it goes in UTC); for a repeating or all-day one the
/// form's, else the system's, the zone the form's times, weekdays and dates
/// are in, as [`mt_event_in`] takes it (Codex on #882: in the mailbox's
/// instead, a Wednesday 07:00 weekly on a UTC system with a Pacific mailbox
/// went as Tuesday 23:00 Pacific on Wednesdays, so on Thursdays). A system
/// zone without a name is no zone, and [`graph_event_from_form`] refuses
/// the event.
fn other_calendar_zone(form: &MeetingForm, system: &jiff::tz::TimeZone) -> String {
    if !form.all_day && form.recurrence.is_none() {
        String::new()
    } else if form.time_zone.is_empty() {
        system.iana_name().unwrap_or_default().to_string()
    } else {
        form.time_zone.clone()
    }
}

/// The form with its first meeting on the repeat's start date, when the
/// person picked one after the event's day (the Custom repeat's Start):
/// the event's start and end moved by those days at the same time of day
/// in `frame`, the zone the form's times and dates are in (across a clock
/// change too), so the event's day and the repeat's start date agree, as
/// Graph's recurrenceRange wants. A start date before the event's day
/// keeps the event's day; a repeat ending before the first meeting is
/// refused. Codex on #882: the start date was dropped and the series began
/// on the event's day. (Graph's path only: the middle tier's is sent as
/// 0.6.2 sent it.)
fn on_range_start<'a>(
    form: &'a MeetingForm,
    frame: &jiff::tz::TimeZone,
) -> Result<std::borrow::Cow<'a, MeetingForm>> {
    let Some(r) = &form.recurrence else {
        return Ok(std::borrow::Cow::Borrowed(form));
    };
    let range_day = |k: &str| {
        r.pointer(&format!("/range/{k}"))
            .and_then(|d| d.as_str())
            .and_then(|d| d.get(..10))
            .and_then(|d| crate::clock::parse_date(d, "%Y-%m-%d"))
    };
    let instant =
        |t: &str| crate::clock::parse_instant(t).with_context(|| format!("Not a time: {t}"));
    let day = frame.to_datetime(instant(&form.start)?).date();
    let days = range_day("startDate").map_or(0, |d| crate::clock::days_between(day, d).max(0));
    let first = crate::clock::add_days(day, days);
    if range_day("endDate").is_some_and(|until| until < first) {
        bail!("The repeat ends before its first meeting");
    }
    if days == 0 {
        return Ok(std::borrow::Cow::Borrowed(form));
    }
    // (A wall-clock time `days` later; in an hour a clock change skips, the
    // time after it, jiff's compatible reading.)
    let moved = |t: &str| -> Result<jiff::Timestamp> {
        let at = frame.to_datetime(instant(t)?);
        let at = crate::clock::add_days(at.date(), days).to_datetime(at.time());
        Ok(frame.to_ambiguous_timestamp(at).compatible()?)
    };
    let text = |t: jiff::Timestamp| crate::clock::rfc3339_in(&t.to_zoned_datetime(frame.clone()));
    let start = moved(&form.start)?;
    // An all-day event's end is its last day's midnight; a timed one's is
    // as long after its start as before.
    let end = if form.all_day {
        moved(&form.end)?
    } else {
        let length = instant(&form.end)?.duration_since(instant(&form.start)?);
        start.checked_add(length)?
    };
    let mut form = form.clone();
    form.start = text(start);
    form.end = text(end);
    Ok(std::borrow::Cow::Owned(form))
}

/// A new event for Graph from the form (another of your calendars):
/// subject, details, times, all day, place, people, show as, a Teams
/// meeting. A single timed event's times go in UTC, the instants the form
/// gives, as they always have. A repeating or all-day one goes in local
/// times in `zone` (the form's zone, any name
/// [`super::events_tz::windows_id`] reads), named by a Windows id whose
/// Windows zone keeps that zone's time: Graph reads a repeat's weekdays and
/// dates, and an all-day event's days, in the event's zone, and a series
/// keeps its time of day across daylight saving changes only in a zone
/// that has them. (Sent in UTC, a Wednesday 17:00 Pacific weekly repeated
/// on Tuesdays and moved an hour in March, TASK-1004.) Such an event in a
/// zone without a Windows id is refused, never sent as UTC.
pub fn graph_event_from_form(form: &MeetingForm, zone: &str) -> Result<serde_json::Value> {
    let (start, end, windows) = if form.all_day || form.recurrence.is_some() {
        let windows = super::events_tz::windows_id(zone)
            .with_context(|| format!("Outlook has no time zone for {zone:?}"))?;
        // (The zone Windows means by that id: what Graph reads the times
        // in.)
        let tz = super::events_tz::windows_zone(windows)
            .with_context(|| format!("Outlook has no time zone for {zone:?}"))?;
        let local = |t: &str| -> Result<String> {
            let at = crate::clock::parse_rfc3339(t).with_context(|| format!("Not a time: {t}"))?;
            Ok(crate::clock::format(
                &at.timestamp().to_zoned_datetime(tz.clone()),
                "%Y-%m-%dT%H:%M:%S",
            ))
        };
        // An all-day event: midnight to midnight of the form's days, in
        // the same zone.
        if form.all_day {
            let day = |t: &str| {
                t.get(..10)
                    .filter(|d| crate::clock::parse_date(d, "%Y-%m-%d").is_some())
                    .map(|d| format!("{d}T00:00:00"))
                    .with_context(|| format!("Not a date: {t}"))
            };
            (day(&form.start)?, day(&form.end)?, windows)
        } else {
            (local(&form.start)?, local(&form.end)?, windows)
        }
    } else {
        // (A single timed event in the repeated hour of a daylight saving
        // change, 01:30-07:00 to 01:00-08:00, keeps its order only as
        // instants: Codex on #882.)
        (
            offset_to_utc(&form.start)?,
            offset_to_utc(&form.end)?,
            "UTC",
        )
    };
    let mut body = serde_json::json!({
        "subject": form.subject,
        "body": { "contentType": "html", "content": form.body_html },
        "start": { "dateTime": start, "timeZone": windows },
        "end": { "dateTime": end, "timeZone": windows },
        "isAllDay": form.all_day,
        "attendees": form.attendees.iter().filter(|a| a.address.contains('@')).map(|a| serde_json::json!({
            "emailAddress": { "address": a.address, "name": a.name },
            "type": if a.kind.eq_ignore_ascii_case("optional") { "optional" } else { "required" },
        })).collect::<Vec<_>>(),
    });
    if !form.location.is_empty() {
        body["location"] = serde_json::json!({ "displayName": form.location });
    }
    let show = match form.show_as.to_lowercase().as_str() {
        "free" => "free",
        "tentative" => "tentative",
        "oof" | "outofoffice" => "oof",
        "workingelsewhere" => "workingElsewhere",
        "busy" => "busy",
        _ => "",
    };
    if !show.is_empty() {
        body["showAs"] = serde_json::json!(show);
    }
    if !form.categories.is_empty() {
        body["categories"] = serde_json::json!(form.categories);
    }
    if form.is_private {
        body["sensitivity"] = serde_json::json!("private");
    }
    if let Some(m) = form.reminder {
        body["isReminderOn"] = serde_json::json!(m >= 0);
        if m >= 0 {
            body["reminderMinutesBeforeStart"] = serde_json::json!(m);
        }
    }
    // A daily or weekly repeat (Teams' patternType 1 and 2) as Graph's.
    if let Some(r) = &form.recurrence {
        // The form sends {pattern: {patternType, daily | weekly}, range:
        // {startDate, endDate}} with local ISO dates (the middle tier's
        // shape); Graph's dates are the day only.
        let p = r.get("pattern").unwrap_or(r);
        let day = |v: &serde_json::Value| {
            v.as_str()
                .filter(|d| !d.is_empty())
                .map(|d| d.get(..10).unwrap_or(d).to_string())
        };
        const DAYS: [&str; 7] = [
            "sunday",
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
        ];
        // The range's dates are local dates in the event's zone: its start
        // date the first meeting's (Graph: it must be the start's date; a
        // later one the form picked has moved the event, `on_range_start`),
        // its end date the form's last day (Graph's endDate is the last
        // day a meeting may fall on, as the form's "until" means).
        let first_day = start.get(..10).unwrap_or_default().to_string();
        // The form's weekdays and last day are dates where its times are
        // (the system's zone, by the start's own date); a start near
        // midnight can fall on the day before or after in the event's
        // zone, and the repeat's weekdays and last day move with it (Codex
        // on #882: a Wednesday 07:00 weekly on a UTC system is Tuesday
        // 23:00 in Pacific, so it repeats on Tuesdays there).
        let date = |d: &str| crate::clock::parse_date(d.get(..10)?, "%Y-%m-%d");
        let shift = match (form.all_day, date(&form.start), date(&first_day)) {
            (false, Some(theirs), Some(ours)) => crate::clock::days_between(theirs, ours),
            _ => 0,
        };
        let range = |kind: &str| {
            let mut v = serde_json::json!({ "type": kind, "startDate": first_day, "recurrenceTimeZone": windows });
            if let Some(e) = day(&r["range"]["endDate"]) {
                let e = date(&e).map_or(e, |d| {
                    crate::clock::format(crate::clock::add_days(d, shift), "%Y-%m-%d")
                });
                v["endDate"] = serde_json::json!(e);
            }
            v
        };
        let end_kind = if day(&r["range"]["endDate"]).is_some() {
            "endDate"
        } else {
            "noEnd"
        };
        match p["patternType"].as_u64() {
            Some(1) => {
                body["recurrence"] = serde_json::json!({ "pattern": { "type": "daily", "interval": p["daily"]["interval"].as_u64().unwrap_or(1) }, "range": range(end_kind) })
            }
            Some(2) => {
                let days: Vec<&str> = p["weekly"]["daysOfTheWeek"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|d| d.as_u64())
                    .filter(|d| *d < 7)
                    .filter_map(|d| DAYS.get((d as i64 + shift).rem_euclid(7) as usize).copied())
                    .collect();
                body["recurrence"] = serde_json::json!({ "pattern": { "type": "weekly", "interval": p["weekly"]["interval"].as_u64().unwrap_or(1), "daysOfWeek": days }, "range": range(end_kind) });
            }
            _ => bail!("This repeat can't go to another calendar yet"),
        }
    }
    if form.online {
        body["isOnlineMeeting"] = serde_json::json!(true);
        body["onlineMeetingProvider"] = serde_json::json!("teamsForBusiness");
    }
    Ok(body)
}

/// The scheduling form's fields (as MeetingForm.qml sends them).
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MeetingForm {
    /// A new event's calendar when not your default one (the form's
    /// calendar picker): its Graph id.
    pub calendar_id: String,
    pub subject: String,
    /// Local times with their offset (`2026-11-17T15:00:00-08:00`).
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub attendees: Vec<FormAttendee>,
    pub location: String,
    pub body_html: String,
    pub online: bool,
    pub channel: Option<FormChannel>,
    /// Teams' {pattern, range} (patternType 1 daily … 5 yearly).
    pub recurrence: Option<serde_json::Value>,
    pub show_as: String,
    /// A new event's categories, reminder (minutes before; -1 none) and
    /// Private (the New event form's Categories ▾, Reminder ▾, Private ▾).
    pub categories: Vec<String>,
    pub reminder: Option<i64>,
    pub is_private: bool,
    pub editing_id: String,
    pub send_personal_invites: bool,
    /// The middle tier's name for your time zone ("PacificSt").
    pub time_zone: String,
    /// The meeting template ("" for Teams' "default"; New ▸ Virtual
    /// appointment uses [`VIRTUAL_APPOINTMENT_TEMPLATE`]).
    pub template_id: String,
    /// A virtual appointment's external guests (its clients), who get
    /// Teams' tailored invitation instead of being attendees.
    pub guests: Vec<FormGuest>,
    /// Whether the details changed since the form opened (an update sends
    /// only what changed, as Teams' event page does).
    pub body_changed: bool,
    /// Whether the repeat changed since the form opened: an update then
    /// sends the series its new recurrence (Outlook's "Edit series").
    pub recurrence_changed: bool,
    /// The series' own rule as read stays (TASK-1065): with
    /// `recurrence_changed`, its pattern (a relative monthly or yearly one,
    /// its first day of the week) and its range's kind and count go out as
    /// the loaded event has them, which the form shows lossily ("the fourth
    /// Thursday" as a day of the month, "12 times" as no end). MeetingForm
    /// sets it while the rule's unit and weekdays are the ones read, and
    /// while only the Start date moved (TASK-1015: the range's start, and its
    /// end for a range that ends on a date, are the form's).
    pub recurrence_kept: bool,
    /// With `recurrence_kept`: an end date was set or removed, so the range
    /// is the form's (an end date or none) under the kept pattern; without
    /// it the range's kind stays (a numbered one keeps its count).
    pub recurrence_range_set: bool,
    /// With `recurrence_kept`: the count (Repeat every) was changed, so the
    /// kept pattern takes the form's; without it the pattern's own count
    /// stays.
    pub recurrence_interval_set: bool,
    /// With `recurrence_kept`: the start was changed in Set recurrence, so a
    /// series by date (every month on day 24, every year on December 24)
    /// takes the new start's day (and month), as the form shows it; a
    /// relative or weekly one keeps its own rule (TASK-1065).
    pub recurrence_start_set: bool,
    /// Who gets the update when only the attendees changed (Outlook's
    /// "Send update" prompt): 0 not asked, 1 all attendees, 2 only those
    /// added or removed.
    pub target_audience: u8,
    /// Which events of a series the update is for, as Outlook's form edits
    /// them: "occurrence" (this event), "following" (this and all
    /// following events) or "series" (all events in the series); "" for
    /// an event that isn't a series'.
    pub scope: String,
    /// What else Outlook's form sends with it (only what changed):
    /// Response options, Rebook declined rooms, the Copilot reschedule
    /// switch, Loop components' links ([`super::event_form::form_updates`]).
    #[serde(default)]
    pub outlook: serde_json::Value,
    /// The Teams meeting made for this form already (the scheduling
    /// service's answer, `value`): Teams for personal use makes it when its
    /// Meeting options open, sets the options on it, and Save books it.
    #[serde(default)]
    pub scheduling_event: Option<serde_json::Value>,
    /// The places as the form lists them (Teams' location chips on a
    /// channel meeting's page), in order; `None` when the form sends only
    /// `location`.
    pub locations: Option<Vec<String>>,
    /// The rooms (their addresses) the form keeps; with `locations`, a
    /// room whose chip was removed comes off the meeting.
    pub rooms: Option<Vec<String>>,
}

/// Teams' Virtual appointment template (Calendar ▸ New ▸ Virtual
/// appointment, measured 2026-11-19).
pub const VIRTUAL_APPOINTMENT_TEMPLATE: &str = "firstparty_e514e598-fba6-4e1f-b8b3-138dd3bca748";

/// A virtual appointment's external guest (name and email, both
/// required in Teams' form).
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FormGuest {
    pub display_name: String,
    pub email_address: String,
}

/// What Teams' form sends for a virtual appointment's guests
/// (`virtualAppointmentInfo`, captured 2026-11-19).
pub fn virtual_appointment_info(guests: &[FormGuest]) -> serde_json::Value {
    serde_json::json!({
        "appointmentClients": guests.iter().map(|g| serde_json::json!({ "displayName": g.display_name.trim(), "emailAddress": g.email_address.trim() })).collect::<Vec<_>>(),
        "eTag": "",
        "isSmsEligible": false,
        "settings": { "allowClientToJoinUsingBrowser": true, "notifications": [], "organizerLocale": "en-us" },
    })
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct FormAttendee {
    pub address: String,
    pub name: String,
    /// A personal account's Teams contact, invited by MRI (Teams for
    /// personal use's attendee without an address).
    #[serde(default)]
    pub mri: String,
    /// "Required" or "Optional".
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FormChannel {
    pub team_id: String,
    pub team_name: String,
    pub channel_id: String,
    pub channel_name: String,
}

/// The calendar event Teams' form sends to the middle tier (measured
/// 2026-11-17: Send with attendees, Save without, a channel meeting).
fn mt_event(form: &MeetingForm, me: &Me, group_mail: Option<&str>) -> Result<serde_json::Value> {
    mt_event_in(form, me, group_mail, &crate::clock::local_zone())
}

/// A new event's form with its zone as the middle tier reads it: the form's
/// times are the system's wall-clock times with the system's offset, but the
/// middle tier reads them as wall-clock times in the form's `eventTimeZone`
/// (your mailbox's, from its free/busy answer) and drops the offset: with
/// the system on New York and the mailbox on Pacific, a 1:30 PM meeting was
/// booked for 1:30 PM Pacific, three hours late (tz4, 2026-12-24). So the
/// event goes in a zone that keeps the system's time, with its start and end
/// written as their moments there:
/// - the Teams key TASK-1011 chooses for the system's zone as of the event's
///   start ([`super::events_tz::teams_key_of`], for America/Vancouver and
///   America/Edmonton since 2026's changes one that keeps their time), kept
///   only when its zone has the system's offsets over the event's own span
///   ([`super::events_tz::same_offsets_over`]); the form as it is when
///   that's the mailbox's;
/// - with none, a single meeting at its moments in the mailbox's zone, and a
///   repeating one refused before anything is sent.
///
/// A repeat's weekdays and dates stay the form's, the system's days. An
/// all-day event keeps its days, at midnight in the mailbox's zone, where the
/// middle tier reads them (as it is when OST doesn't know that zone).
fn in_event_zone<'a>(
    form: &'a MeetingForm,
    system: &jiff::tz::TimeZone,
) -> Result<std::borrow::Cow<'a, MeetingForm>> {
    use std::borrow::Cow;
    if form.time_zone.is_empty() {
        return Ok(Cow::Borrowed(form));
    }
    let parse =
        |t: &str| crate::clock::parse_rfc3339(t).with_context(|| format!("Not a time: {t}"));
    let (start, end) = (parse(&form.start)?, parse(&form.end)?);
    let written = |t: &jiff::ZonedDateTime, tz: &jiff::tz::TimeZone| {
        crate::clock::format(
            &t.timestamp().to_zoned_datetime(tz.clone()),
            "%Y-%m-%dT%H:%M:%S%:z",
        )
    };
    let with = |zone: &str, s: String, e: String| {
        if zone == form.time_zone && s == form.start && e == form.end {
            return Cow::Borrowed(form);
        }
        let mut f = form.clone();
        zone.clone_into(&mut f.time_zone);
        f.start = s;
        f.end = e;
        Cow::Owned(f)
    };
    if form.all_day {
        let Some(zone) = super::events_tz::zone_named(&form.time_zone) else {
            return Ok(Cow::Borrowed(form));
        };
        let midnight = |t: &str| -> Result<String> {
            let day = t
                .get(..10)
                .and_then(|d| crate::clock::parse_date(d, "%Y-%m-%d"))
                .with_context(|| format!("Not a date: {t}"))?;
            let at = crate::clock::earliest(&zone, day.to_datetime(jiff::civil::Time::midnight()))
                .with_context(|| format!("Not a time: {t}"))?;
            Ok(crate::clock::format(&at, "%Y-%m-%dT%H:%M:%S%:z"))
        };
        return Ok(with(
            &form.time_zone,
            midnight(&form.start)?,
            midnight(&form.end)?,
        ));
    }
    let from = start.timestamp();
    let until = match &form.recurrence {
        None => end.timestamp(),
        Some(r) => r
            .pointer("/range/endDate")
            .and_then(|d| d.as_str())
            .and_then(|d| d.get(..10))
            .and_then(|d| crate::clock::parse_date(d, "%Y-%m-%d"))
            .and_then(|d| crate::clock::as_utc(d.to_datetime(jiff::civil::Time::midnight())))
            .map_or_else(
                || from + crate::clock::days(731),
                |t| t + crate::clock::days(1),
            ),
    };
    // (A form whose offset isn't the system's: made in the mailbox's zone
    // when that zone has its offset, so the middle tier reads it right as it
    // is; else the system's zone changed since, and a repeat's weekdays are
    // the old zone's.)
    if start.offset() != system.to_offset(from) {
        // (A mailbox zone OST doesn't know: the form as it is, as before.)
        let Some(mailbox) = super::events_tz::zone_named(&form.time_zone) else {
            return Ok(Cow::Borrowed(form));
        };
        if mailbox.to_offset(from) == start.offset()
            && mailbox.to_offset(end.timestamp()) == end.offset()
        {
            return Ok(Cow::Borrowed(form));
        }
        if form.recurrence.is_some() {
            bail!("Your computer's time zone changed. Open the form again. Nothing was sent.");
        }
    }
    // (The key TASK-1011 chooses for the system's zone as of the event's
    // start, kept only when its zone has the system's offsets over the
    // event's own span: a repeat to its end, or two years.)
    let keeps = |k: &&'static str| {
        super::events_tz::zone_for_key(k)
            .is_some_and(|z| super::events_tz::same_offsets_over(system, &z, from, until))
    };
    let key = system
        .iana_name()
        .and_then(|n| super::events_tz::teams_key_of(n, system.clone(), from))
        .or_else(|| super::events_tz::keeps_same_time_from(system, from))
        .filter(keeps);
    let Some(key) = key else {
        if form.recurrence.is_some() {
            bail!(
                "Outlook has no time zone that keeps {}'s time for this repeat. Make the meeting without a repeat, or in Outlook. Nothing was sent.",
                system.iana_name().unwrap_or("your computer's zone")
            );
        }
        let zone = super::events_tz::zone_named(&form.time_zone)
            .with_context(|| format!("Outlook has no time zone for {:?}", form.time_zone))?;
        return Ok(with(
            &form.time_zone,
            written(&start, &zone),
            written(&end, &zone),
        ));
    };
    let zone = super::events_tz::zone_for_key(key)
        .with_context(|| format!("Outlook has no time zone for {key:?}"))?;
    // (A system on UTC: "UTC", as the middle tier's event always named it,
    // unless that's the mailbox's own "Utc".)
    let name = if key == form.time_zone || key != "Utc" {
        key
    } else {
        "UTC"
    };
    Ok(with(name, written(&start, &zone), written(&end, &zone)))
}

/// [`mt_event`] with the system's zone `system`.
fn mt_event_in(
    form: &MeetingForm,
    me: &Me,
    group_mail: Option<&str>,
    system: &jiff::tz::TimeZone,
) -> Result<serde_json::Value> {
    let start = crate::clock::parse_rfc3339(&form.start)
        .with_context(|| format!("Not a time: {}", form.start))?;
    crate::clock::parse_rfc3339(&form.end).with_context(|| format!("Not a time: {}", form.end))?;
    // The event's zone by the middle tier's name: the form's (its
    // availability answer's); without it (that read failed, or a mailbox
    // with no zone answers none) the system's, whose local times the form
    // sends, by its Teams key ("Utc" only for a system on UTC). The middle
    // tier reads a repeat's weekdays and an all-day event's days in that
    // zone, so one that has neither name is refused (TASK-1004: sent in
    // UTC, a weekly evening meeting repeated on the day before). A single
    // timed event without the form's zone goes in UTC, as it always has.
    let zoned = form.recurrence.is_some() || form.all_day;
    let system_key = if form.time_zone.is_empty() && zoned {
        // (By the zone given, not this box's tzdata for its name: TASK-1011.)
        system
            .iana_name()
            .and_then(|n| super::events_tz::teams_key_of(n, system.clone(), jiff::Timestamp::now()))
    } else {
        None
    };
    if form.time_zone.is_empty() && system_key.is_none() && zoned {
        bail!(
            "Outlook has no time zone for {:?}",
            system.iana_name().unwrap_or_default()
        );
    }
    let system_tz = system_key.and_then(super::events_tz::zone_for_key);
    // (A system on UTC: "UTC", the name this event always had without one.)
    let zone = if form.time_zone.is_empty() {
        system_key.filter(|k| *k != "Utc").unwrap_or("UTC")
    } else {
        form.time_zone.as_str()
    };
    // (Offsets: the form's own; else the system zone's at the start; an
    // event in UTC is at offset 0.)
    let utc_offset = match (form.time_zone.is_empty(), &system_tz) {
        (false, _) => i64::from(start.offset().seconds()) / 60,
        (true, Some(tz)) => i64::from(tz.to_offset(start.timestamp()).seconds()) / 60,
        (true, None) => 0,
    };
    let people: Vec<&FormAttendee> = form
        .attendees
        .iter()
        .filter(|a| a.address.contains('@'))
        .collect();
    let mut attendees = vec![serde_json::json!({
        "address": me.mail, "mri": me.mri, "name": me.name, "role": "Admin", "type": "Organizer"
    })];
    for a in &people {
        attendees.push(serde_json::json!({
            "address": a.address,
            "name": if a.name.is_empty() { &a.address } else { &a.name },
            "role": "Admin",
            "type": if a.kind == "Optional" { "Optional" } else { "Required" }
        }));
    }
    // A Teams contact by MRI, as Teams for personal use invites one
    // (captured 2026-11-29: type, name, mri and role User).
    for a in form
        .attendees
        .iter()
        .filter(|a| !a.address.contains('@') && a.mri.starts_with("8:"))
    {
        attendees.push(serde_json::json!({
            "type": if a.kind == "Optional" { "Optional" } else { "Required" },
            "name": a.name,
            "mri": personal_mri(&a.mri),
            "role": "User"
        }));
    }
    // (Anyone invited besides you: by address or a Teams contact by MRI.)
    let invited = attendees.len() > 1;
    if let Some(g) = group_mail {
        attendees.push(serde_json::json!({"address": g, "role": "User", "type": "Required"}));
    }
    let id = (0..5)
        .map(|_| rand_u32().to_string())
        .collect::<Vec<_>>()
        .join("-");
    // The middle tier reads the times as wall-clock times in
    // eventTimeZone: the form's as they are, else (a repeating or all-day
    // event) in the system's zone, else in UTC.
    let in_zone = |t: &str| {
        if !form.time_zone.is_empty() {
            return t.to_string();
        }
        crate::clock::parse_instant(t)
            .map(|d| match &system_tz {
                Some(tz) => {
                    crate::clock::format(&d.to_zoned_datetime(tz.clone()), "%Y-%m-%dT%H:%M:%S%:z")
                }
                None => crate::clock::format(d, "%Y-%m-%dT%H:%M:%S+00:00"),
            })
            .unwrap_or_else(|| t.to_string())
    };
    let mut ev = serde_json::json!({
        "attendees": attendees,
        "bodyContent": form.body_html,
        "clientOptimisticEventId": id,
        "doNotForward": false,
        "emptyBodyPlaceholder": "Scheduled a meeting",
        "endTime": in_zone(&form.end),
        "eventTimeZone": zone,
        "eventType": if form.recurrence.is_some() { "RecurringMaster" } else { "Single" },
        "isAllDayEvent": form.all_day,
        "isOrganizer": true,
        "isPrivate": form.is_private && form.channel.is_none(),
        "isReminderSet": form.reminder.is_none_or(|m| m >= 0),
        "isResponseRequested": true,
        "joinMeetingLabel": "Join Microsoft Teams Online Meeting",
        "location": form.location,
        "meetingTemplateId": if form.template_id.is_empty() { "default" } else { form.template_id.as_str() },
        "organizerAddress": me.mail,
        "organizerName": me.name,
        "primarySpokenLanguage": "en-us",
        "reminderMinutesBeforeStart": form.reminder.filter(|m| *m >= 0).unwrap_or(15),
        "sensitivityLabelId": "",
        "showAs": if form.show_as.is_empty() { "Busy" } else { &form.show_as },
        "startTime": in_zone(&form.start),
        "subject": form.subject.trim(),
        "utcOffset": utc_offset,
    });
    if let Some(r) = &form.recurrence {
        ev["eventRecurrencePattern"] = r.get("pattern").cloned().unwrap_or_default();
        ev["eventRecurrenceRange"] = r.get("range").cloned().unwrap_or_default();
    }
    if let Some(c) = &form.channel {
        // (Teams 26334's New meeting window for a channel has Category ▾.)
        ev["categories"] = serde_json::json!(form.categories);
        ev["mailboxAddress"] = serde_json::json!(group_mail.unwrap_or_default());
        ev["skypeTeamsData"] = serde_json::json!(
            serde_json::json!({"cid": c.channel_id, "uid": me.mri, "type": 0}).to_string()
        );
    } else {
        // A virtual appointment is a meeting with its guests, never an
        // appointment (Teams sends isAppointment false with no attendees).
        ev["isAppointment"] = serde_json::json!(!invited && form.guests.is_empty());
        if !form.categories.is_empty() {
            ev["categories"] = serde_json::json!(form.categories);
        }
        ev["skypeTeamsData"] = serde_json::json!(
            serde_json::json!({"uid": me.mri, "type": 0, "private": true}).to_string()
        );
        ev["TransactionId"] = serde_json::json!(id);
    }
    if !form.guests.is_empty() {
        ev["virtualAppointmentInfo"] = virtual_appointment_info(&form.guests);
    }
    Ok(ev)
}

fn rand_u32() -> u32 {
    let u = uuid::Uuid::new_v4();
    let b = u.as_bytes();
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Schedule a meeting as Teams' form does (its Send or Save):
/// - a channel meeting goes to the team's group calendar
///   (`POST {mt}/v2.0/groups/smtp:<group>/calendars/default/events?isOnlineMeeting=true`),
///   and the service posts it in the channel;
/// - an online meeting first gets its Teams meeting (`POST
///   {mt}/beta/me/calendarEvents/privateMeeting/schedulingService/create`),
///   then `POST {mt}/v2.0/me/calendars/default/events?isOnlineMeeting=true`
///   with both;
/// - anything else is a plain event in your calendar.
///
/// Answers the middle tier's event (objectId, join links).
pub async fn schedule(
    client: &TeamsClient,
    form: &MeetingForm,
    me: &Me,
) -> Result<serde_json::Value> {
    let me = &organizer(client, me).await;
    // The form's eventTimeZone is the middle tier's name for your zone, as
    // its free/busy answer gives it (the form asks when it opens).
    let mut owned;
    let form = if form.time_zone.is_empty() {
        owned = form.clone();
        if let Ok((_, tz)) = availability(client, me, &[], &form.start, &form.end).await {
            owned.time_zone = tz;
        }
        &owned
    } else {
        form
    };
    // (The zone the middle tier reads the form's times in: tz4.)
    let zoned = in_event_zone(form, &crate::clock::local_zone())?;
    let form = &*zoned;
    // Another of your calendars (the form's picker): Graph's create in it.
    if !form.calendar_id.is_empty() && form.channel.is_none() {
        // (The zone the form's local times and dates are in. The middle
        // tier below gets the form as 0.6.2 sent it, its range included.)
        let system = crate::clock::local_zone();
        let moved = on_range_start(form, &system)?;
        let form = &*moved;
        let body = graph_event_from_form(form, &other_calendar_zone(form, &system))?;
        let v: serde_json::Value = client
            .graph_post(
                &format!("/me/calendars/{}/events", event_path_id(&form.calendar_id)?),
                &body,
            )
            .await?
            .json()
            .await
            .context("Create event reply")?;
        return Ok(v);
    }
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let post = |url: String, body: serde_json::Value| {
        let token = token.clone();
        async move {
            let r = client
                .http()
                .post(&url)
                .headers(mt_headers(client, &token))
                .json(&body)
                .send_guarded()
                .await?;
            let status = r.status();
            let text = r.text().await.unwrap_or_default();
            if !status.is_success() {
                bail!("{status}: {}", text.chars().take(300).collect::<String>());
            }
            Ok::<serde_json::Value, anyhow::Error>(serde_json::from_str(&text).unwrap_or_default())
        }
    };
    if let Some(c) = &form.channel {
        let mail = group_mail(client, &c.team_id).await?;
        let ev = mt_event(form, me, Some(&mail))?;
        let url = format!(
            "{base}/v2.0/groups/smtp:{mail}/calendars/default/events?isOnlineMeeting=true&shouldDecryptData=false"
        );
        return Ok(post(url, ev)
            .await?
            .get("value")
            .cloned()
            .unwrap_or_default());
    }
    let ev = mt_event(form, me, None)?;
    let body = if form.online {
        // (Made already when a personal account's Meeting options opened.)
        let sse = match form.scheduling_event.as_ref().filter(|e| e.is_object()) {
            Some(e) => e.clone(),
            None => post(
                format!("{base}/beta/me/calendarEvents/privateMeeting/schedulingService/create"),
                serde_json::json!({"isStreamEnabled": false, "meetingType": "Scheduled"}),
            )
            .await?
            .get("value")
            .cloned()
            .unwrap_or_default(),
        };
        serde_json::json!({"calendarEvent": ev, "schedulingServiceEvent": sse})
    } else {
        serde_json::json!({"calendarEvent": ev})
    };
    let url = format!(
        "{base}/v2.0/me/calendars/default/events?isOnlineMeeting={}&shouldDecryptData=true",
        form.online
    );
    Ok(post(url, body)
        .await?
        .get("value")
        .cloned()
        .unwrap_or_default())
}

/// A made event's Teams meeting link: the middle tier's
/// `skypeTeamsMeetingUrl`, Graph's `onlineMeeting.joinUrl`.
pub fn join_url_of(made: &serde_json::Value) -> Option<String> {
    [
        made.get("skypeTeamsMeetingUrl"),
        made.pointer("/onlineMeeting/joinUrl"),
        made.get("joinUrl"),
    ]
    .into_iter()
    .flatten()
    .filter_map(|u| u.as_str())
    .find(|u| !u.is_empty())
    .map(str::to_string)
}

/// [`schedule`], then the options picked in the form's Options pane set on
/// the new meeting (TASK-1091): its answer gains `meetingOptions`
/// ([`meeting_options::NewMeetingOptions`]) when any were picked. The
/// event is made once; options that couldn't be set are named, never a
/// reason to make it again.
pub async fn schedule_with_options(
    client: &TeamsClient,
    form: &MeetingForm,
    me: &Me,
    options: &[(&str, serde_json::Value)],
) -> Result<serde_json::Value> {
    let mut made = schedule(client, form, me).await?;
    if !options.is_empty() {
        let got = match join_url_of(&made) {
            Some(url) => super::meeting_options::set_for_new_meeting(client, &url, options).await,
            None => super::meeting_options::NewMeetingOptions {
                failed: options.iter().map(|(n, _)| n.to_string()).collect(),
                error: "The new event has no Teams meeting".into(),
                ..Default::default()
            },
        };
        // (An answer without the event still carries what came of them.)
        if !made.is_object() {
            made = serde_json::json!({});
        }
        made["meetingOptions"] = serde_json::to_value(got).unwrap_or_default();
        // (Its own subject: answers can come in any order.)
        made["meetingOptions"]["subject"] = form.subject.trim().into();
    }
    Ok(made)
}

/// A personal account's new meeting, made as Teams for personal use makes
/// it when its New meeting form's Meeting options open (captured
/// 2026-11-29): `POST {mt}/beta/me/calendarEvents/privateMeeting/
/// schedulingService/create` with `{isStreamEnabled: false, meetingType:
/// "Scheduled"}`. Answers its `value` (links.join, groupContext,
/// meetingUrl…), which Save then books ([`MeetingForm::scheduling_event`]).
pub async fn personal_meeting_create(client: &TeamsClient) -> Result<serde_json::Value> {
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let v: serde_json::Value = client
        .http()
        .post(format!(
            "{base}/beta/me/calendarEvents/privateMeeting/schedulingService/create"
        ))
        .headers(mt_headers(client, &token))
        .json(&serde_json::json!({"isStreamEnabled": false, "meetingType": "Scheduled"}))
        .send_guarded()
        .await?
        .error_for_status()
        .context("New meeting")?
        .json()
        .await?;
    v.get("value")
        .filter(|e| e.pointer("/links/join").is_some_and(|j| j.is_string()))
        .cloned()
        .context("The new meeting has no link")
}

/// Cast's meetings step (cast-app's CastWizard, read 2026-11-19): your
/// Teams meetings from 60 minutes ago to 60 minutes ahead (Teams reads its
/// calendar cache for that window), all-day ones first, then by start and
/// subject; cancelled ones and ones without a Teams link left out.
pub fn cast_meetings(events: &[CalendarEvent], now: jiff::Timestamp) -> Vec<&CalendarEvent> {
    // All-day events' times are floating local midnights.
    let at = |s: &str| event_instant(s);
    let (from, to) = (
        now - jiff::SignedDuration::from_mins(60),
        now + jiff::SignedDuration::from_mins(60),
    );
    let mut out: Vec<&CalendarEvent> = events
        .iter()
        .filter(|e| !e.is_cancelled && e.join_url.as_deref().is_some_and(|u| !u.is_empty()))
        .filter(|e| match (at(&e.start_utc), at(&e.end_utc)) {
            (Some(s), Some(en)) => s < to && en > from,
            _ => false,
        })
        .collect();
    out.sort_by(|a, b| {
        b.is_all_day
            .cmp(&a.is_all_day)
            .then(a.start_utc.cmp(&b.start_utc))
            .then(a.subject.cmp(&b.subject))
    });
    out
}

/// The calendar's Meet now ("Start a meeting now" ▸ Start meeting, or Get
/// a link to share): a meeting made now (`POST
/// {mt}/beta/me/calendarEvents/privateMeeting/schedulingService/create`,
/// meetingType "MeetNow"). Answers its join link.
pub async fn meet_now(client: &TeamsClient, subject: &str) -> Result<String> {
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    // (A personal account's: Teams free's middle tier, which wants its
    // Skype token too; its link is `https://teams.live.com/meet/<ID>?p=…`.)
    let req = client.http().post(format!(
        "{base}/beta/me/calendarEvents/privateMeeting/schedulingService/create"
    ));
    let v: serde_json::Value = client
        .middle_tier_auth(req, &token)
        .json(&serde_json::json!({"meetingType": "MeetNow", "isStreamEnabled": false, "subject": subject, "unhideChatThread": true}))
        .send_guarded()
        .await?
        .error_for_status()
        .context("Meet now")?
        .json()
        .await?;
    let link = v
        .pointer("/value/links/join")
        .and_then(|j| j.as_str())
        .map(str::to_string)
        .context("Meet now gave no join link")?;
    // A personal meeting's link (`teams.live.com/meet/<ID>?p=…`) doesn't
    // name its chat: the answer's groupContext does.
    if let Some(thread) = v
        .pointer("/value/groupContext/threadId")
        .and_then(|t| t.as_str())
        .filter(|t| t.starts_with("19:meeting_"))
    {
        MEET_NOW_THREADS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(link.clone(), thread.to_string());
    }
    Ok(link)
}

/// The chats of the Meet nows made here, by their join links.
static MEET_NOW_THREADS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, String>>,
> = std::sync::LazyLock::new(Default::default);

/// A meeting link's chat: from a meetup-join link, or for a Meet now made
/// here, from its answer.
pub fn meeting_thread_of(join_url: &str) -> Option<String> {
    crate::calling::breakout::thread_of_join_url(join_url).or_else(|| {
        MEET_NOW_THREADS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(join_url)
            .cloned()
    })
}

/// One of your meeting links, as Teams for personal use's Meet app lists
/// them (Meet ▸ Meeting links): a Meet now chat of yours that has its
/// link.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct MeetingLinkItem {
    pub thread_id: String,
    pub title: String,
    pub join_url: String,
    /// When it was made (UTC, RFC 3339).
    pub created: String,
}

/// Your meeting links among `thread_ids` (meeting chats you created): their
/// threads' `meeting` property (`GET {chatsvc}/v1/threads?threadIds=…`, as
/// Teams for personal use reads them), keeping Meet nows with a join link,
/// newest first.
pub async fn meeting_links(
    client: &TeamsClient,
    thread_ids: &[String],
) -> Result<Vec<MeetingLinkItem>> {
    let mut out = Vec::new();
    for chunk in thread_ids
        .iter()
        .filter(|t| t.starts_with("19:meeting_") && t.ends_with("@thread.v2"))
        .collect::<Vec<_>>()
        .chunks(20)
    {
        let ids: Vec<&str> = chunk.iter().map(|t| t.as_str()).collect();
        let url = crate::auth::token_hosts::service_url(
            &format!("{}/v1/threads", client.chat_service_url()),
            crate::auth::token_hosts::Audience::Teams,
            &[],
            &[("view", "msnp24Equivalent"), ("threadIds", &ids.join(","))],
        )?;
        let v: serde_json::Value = client
            .chat_get(url.as_str())
            .await?
            .json()
            .await
            .context("Threads reply")?;
        out.extend(parse_meeting_links(&v));
    }
    out.sort_by(|a, b| b.created.cmp(&a.created));
    Ok(out)
}

fn parse_meeting_links(v: &serde_json::Value) -> Vec<MeetingLinkItem> {
    let threads = v
        .get("threads")
        .or_else(|| v.get("value"))
        .and_then(|t| t.as_array())
        .cloned()
        .unwrap_or_else(|| v.as_array().cloned().unwrap_or_default());
    threads
        .iter()
        .filter_map(|t| {
            let props = t.get("properties")?;
            let meeting: serde_json::Value = match props.get("meeting")? {
                serde_json::Value::String(s) => serde_json::from_str(s).ok()?,
                o => o.clone(),
            };
            if meeting.get("meetingType").and_then(|m| m.as_str()) != Some("MeetNow")
                || meeting.get("isCancelled").and_then(|c| c.as_bool()) == Some(true)
            {
                return None;
            }
            let join_url = meeting.get("meetingJoinUrl")?.as_str()?.to_string();
            let s = |o: &serde_json::Value, k: &str| {
                o.get(k)
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let title = Some(s(props, "topic"))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| s(&meeting, "subject"));
            Some(MeetingLinkItem {
                thread_id: s(t, "id"),
                title,
                join_url,
                // (epoch milliseconds, as the chat service writes it)
                created: s(props, "createdat")
                    .parse::<i64>()
                    .ok()
                    .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
                    .map(crate::clock::iso_secs)
                    .unwrap_or_else(|| s(&meeting, "startTime")),
            })
        })
        .collect()
}

/// The meeting chat's `meeting` property after Teams'
/// instantMeetingService.updateInstantMeetingInfo: the subject, meetingType
/// "MeetNow" and, for a Meet now that is being started (not only a link to
/// share), its start and end both set to `started_at` (Teams'
/// `startTime = endTime = new Date`). Teams Rooms reads that end: a room
/// left alone in it leaves once its auto exit applies.
pub fn instant_meeting_property(
    meeting: &serde_json::Value,
    title: &str,
    started_at: Option<&str>,
) -> serde_json::Value {
    let mut m = meeting.clone();
    if !m.is_object() {
        m = serde_json::json!({});
    }
    m["subject"] = title.into();
    m["meetingType"] = "MeetNow".into();
    if let Some(t) = started_at {
        m["startTime"] = t.into();
        m["endTime"] = t.into();
    }
    m
}

/// How long [`update_instant_meeting`] waits before asking again for a
/// chat the chat service doesn't have yet (ms; 7.5 s in all).
const INSTANT_MEETING_CHAT_WAITS: [u64; 4] = [500, 1000, 2000, 4000];

/// An error's HTTP status, when it was one.
fn http_status(e: &anyhow::Error) -> Option<u16> {
    e.chain()
        .find_map(|c| c.downcast_ref::<super::client::HttpError>())
        .map(|h| h.status)
}

/// Teams' update of a Meet now's chat right after making it
/// (updateInstantMeetingInfo): the chat's topic, then its `meeting`
/// property (`PUT {chatsvc}/v1/threads/{id}/properties?name=meeting`, the
/// property as JSON text). `started` is a Meet now being joined now (Start
/// meeting, Cast's Just cast), not "Get a link to share".
pub async fn update_instant_meeting(
    client: &TeamsClient,
    join_url: &str,
    title: &str,
    started: bool,
) -> Result<()> {
    let thread = meeting_thread_of(join_url).context("Not a meeting link")?;
    let url = format!(
        "{}/v1/threads/{}?view=msnp24Equivalent",
        client.chat_service_url(),
        super::path_segment(&thread)
    );
    // The meeting was made a moment ago and its chat may not be in the chat
    // service yet: a 404 is asked again after a short wait, a few times
    // (TASK-0976: "Meet now chat update failed: HTTP 404" right after a
    // Meet now was made and joined).
    let mut waits = INSTANT_MEETING_CHAT_WAITS.iter();
    let v: serde_json::Value = loop {
        match client.chat_get(&url).await {
            Ok(r) => break r.json().await.context("Thread reply")?,
            Err(e) => match waits.next() {
                Some(ms) if http_status(&e) == Some(404) => {
                    tracing::debug!(ms, "Meet now chat not there yet");
                    tokio::time::sleep(std::time::Duration::from_millis(*ms)).await;
                }
                _ => return Err(e.context("The Meet now's chat")),
            },
        }
    };
    let meeting: serde_json::Value = match v.pointer("/properties/meeting") {
        Some(serde_json::Value::String(s)) => {
            serde_json::from_str(s).context("The chat's meeting property")?
        }
        Some(o @ serde_json::Value::Object(_)) => o.clone(),
        _ => bail!("The chat has no meeting property"),
    };
    let now = crate::clock::now_iso_ms();
    let updated = instant_meeting_property(&meeting, title, started.then_some(now.as_str()));
    super::msgactions::set_chat_topic(client, &thread, title.trim())
        .await
        .context("The Meet now's chat topic")?;
    let prop_url = format!(
        "{}/v1/threads/{}/properties?name=meeting",
        client.chat_service_url(),
        super::path_segment(&thread)
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &prop_url,
            &serde_json::json!({ "meeting": updated.to_string() }),
        )
        .await?;
    Ok(())
}

/// A team's group mailbox (its calendar's `smtp:` address).
async fn group_mail(client: &TeamsClient, team_id: &str) -> Result<String> {
    if team_id.is_empty() || !team_id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        bail!("Not a team id");
    }
    let v: serde_json::Value = client
        .graph_get(&format!("/groups/{team_id}?$select=mail"))
        .await?
        .json()
        .await?;
    v.get("mail")
        .and_then(|m| m.as_str())
        .filter(|m| m.contains('@'))
        .map(str::to_string)
        .context("The team has no mailbox")
}

/// Graph's immutable id as the middle tier names the event (its REST id,
/// as the scheduling form's objectId).
async fn rest_id(client: &TeamsClient, immutable: &str) -> Result<String> {
    let v: serde_json::Value = client
        .graph_post(
            "/me/translateExchangeIds",
            &serde_json::json!({ "inputIds": [event_path_id(immutable)?], "sourceIdType": "restImmutableEntryId", "targetIdType": "restId" }),
        )
        .await?
        .json()
        .await?;
    let id = v
        .pointer("/value/0/targetId")
        .and_then(|t| t.as_str())
        .context("No id for the event")?;
    Ok(id.replace('/', "-").replace('+', "_"))
}

/// A work account's new event under the id its calendar reads give it: the
/// middle tier's create answers with its REST id (`objectId`), while Graph's
/// reads, and so opening or cancelling the event, use the immutable id (the
/// reverse of [`rest_id`]). Sets the answer's `immutableId`, or leaves the
/// answer as it was when the translation fails (the next read brings the
/// event under its own id).
pub async fn with_immutable_id(client: &TeamsClient, answer: &mut serde_json::Value) {
    let Some(object_id) = answer
        .get("objectId")
        .and_then(|x| x.as_str())
        .map(str::to_string)
    else {
        return;
    };
    let id = immutable_of_rest(client, &object_id).await;
    match id {
        Ok(id) => answer["immutableId"] = serde_json::json!(id),
        Err(e) => tracing::warn!("new event's immutable id: {e:#}"),
    }
}

/// Send an update for a meeting you organise, as Teams' form does (its
/// Send update: `PUT {mt}/v2.0/me/calendars/events/{objectId}?isOnlineMeeting=…`
/// with `{updatedCalendarEvent}`, from Teams' calendar service bundle);
/// the service sends the attendees the update.
pub async fn update_meeting(
    client: &TeamsClient,
    id: &str,
    form: &MeetingForm,
    me: &Me,
    join_url: &str,
    event_type: &str,
) -> Result<()> {
    let object_id = rest_id(client, id).await?;
    let me = &organizer(client, me).await;
    let mut ev = mt_event(form, me, None)?;
    ev["objectId"] = serde_json::json!(object_id);
    // The meeting's chat (Teams sends it in skypeTeamsData; without it the
    // service answers "Conversation id cannot be null").
    if let Some(link) = crate::calling::outgoing::MeetingLink::parse(join_url) {
        ev["skypeTeamsData"] = serde_json::json!(serde_json::json!({"cid": link.thread_id, "rid": 0, "mid": 0, "uid": me.mri, "private": !link.thread_id.ends_with("@thread.tacv2"), "type": 0}).to_string());
    }
    if let Some(t) = match event_type {
        "occurrence" => Some("Occurrence"),
        "exception" => Some("Exception"),
        "seriesMaster" => Some("RecurringMaster"),
        _ => None,
    } {
        ev["eventType"] = serde_json::json!(t);
    }
    if let Some(o) = ev.as_object_mut() {
        o.remove("TransactionId");
    }
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let r = client
        .http()
        .put(format!(
            "{base}/v2.0/me/calendars/events/{object_id}?isOnlineMeeting={}",
            form.online
        ))
        .headers(mt_headers(client, &token))
        .json(&serde_json::json!({ "updatedCalendarEvent": ev }))
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!(
            "{status}: {}",
            r.text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        );
    }
    Ok(())
}

/// Send an update for an event you organise, as Teams' event page does
/// (Outlook's form in the hosted calendar, for plain events and Teams
/// meetings alike; captured 2026-11-23): Outlook's `UpdateCalendarEvent`
/// with what changed (`SetItemField`s on the item) and the attendees added
/// and removed; Exchange sends the attendees the update. A changed repeat
/// goes to the series (Outlook's "Edit series"): the series master's id,
/// its `Recurrence`, and the times on the series' own start date. "This
/// and all following events" goes to the occurrence with `EventScope` 2:
/// Exchange ends the series before it and starts a new series from it.
pub async fn send_event_update(client: &TeamsClient, id: &str, form: &MeetingForm) -> Result<()> {
    if client.is_personal() {
        return personal_event_update(client, id, form).await;
    }
    let select = "$select=subject,start,end,isAllDay,location,showAs,attendees,type,seriesMasterId,recurrence,originalStartTimeZone";
    let get = |path_id: String| async move {
        client
            .graph_get_with(
                &format!("/me/events/{path_id}?{select}"),
                &[("Prefer", "IdType=\"ImmutableId\", outlook.timezone=\"UTC\"")],
            )
            .await?
            .json::<serde_json::Value>()
            .await
            .context("Failed to read the event")
    };
    let mut path_id = event_path_id(id)?.to_string();
    let mut cur = get(path_id.clone()).await?;
    // All events in the series (or a new repeat for it) go to the series
    // master; this and all following events to the occurrence itself.
    if (form.scope == "series"
        || (form.scope != "following" && form.recurrence_changed && form.recurrence.is_some()))
        && let Some(master) = cur
            .get("seriesMasterId")
            .and_then(|m| m.as_str())
            .filter(|m| !m.is_empty())
    {
        path_id = event_path_id(master)?.to_string();
        cur = get(path_id.clone()).await?;
    }
    // This and all following events, its rule kept as read: the series' own
    // rule is its master's (Graph gives an occurrence no recurrence).
    if form.recurrence_changed
        && form.recurrence_kept
        && cur.get("recurrence").is_none_or(|r| r.is_null())
        && let Some(master) = cur
            .get("seriesMasterId")
            .and_then(|m| m.as_str())
            .filter(|m| !m.is_empty())
    {
        let m = get(event_path_id(master)?.to_string()).await?;
        if let Some(r) = m.get("recurrence").filter(|r| r.is_object()) {
            cur["recurrence"] = r.clone();
        }
    }
    let tz = mailbox_time_zone().await;
    let body = update_event_request(&ews_id(&path_id), &cur, form, &tz)?;
    let v = owa_action("UpdateCalendarEvent", &body).await?;
    owa_confirmed(&v, "update the event")
}

/// The `UpdateCalendarEvent` request for [`send_event_update`]: the event as
/// Graph has it (`cur`, times in UTC) against the form.
fn update_event_request(
    ews: &str,
    cur: &serde_json::Value,
    form: &MeetingForm,
    tz: &str,
) -> Result<serde_json::Value> {
    let item_id = serde_json::json!({ "__type": "ItemId:#Exchange", "Id": ews });
    let set = |field: &str, item: serde_json::Value| {
        let mut it = serde_json::json!({ "__type": "CalendarItem:#Exchange" });
        if let (Some(o), Some(i)) = (it.as_object_mut(), item.as_object()) {
            o.extend(i.clone());
        }
        serde_json::json!({ "__type": "SetItemField:#Exchange", "Path": { "__type": "PropertyUri:#Exchange", "FieldURI": field }, "Item": it })
    };
    let mut updates = Vec::new();
    let cs = |p: &str| cur.pointer(p).and_then(|x| x.as_str()).unwrap_or_default();
    // Times: the form's, with their offset, in the mailbox's zone context.
    let start = crate::clock::parse_rfc3339(&form.start)
        .with_context(|| format!("Not a time: {}", form.start))?;
    let end = crate::clock::parse_rfc3339(&form.end)
        .with_context(|| format!("Not a time: {}", form.end))?;
    let utc = |t: &str| {
        crate::clock::parse_naive(t.split('.').next().unwrap_or(t), "%Y-%m-%dT%H:%M:%S")
            .and_then(crate::clock::as_utc)
    };
    let same_time = utc(cs("/start/dateTime")) == Some(start.timestamp())
        && utc(cs("/end/dateTime")) == Some(end.timestamp());
    let all_day = cur
        .get("isAllDay")
        .and_then(|b| b.as_bool())
        .unwrap_or(false);
    let ews_time = |t: &jiff::ZonedDateTime| crate::clock::format(t, "%Y-%m-%dT%H:%M:%S%.3f%:z");
    if form.subject.trim() != cs("/subject") {
        updates.push(set(
            "Subject",
            serde_json::json!({ "Subject": form.subject.trim() }),
        ));
    }
    // A series (its repeat changed): the times of day on the series' own
    // start date, as Outlook's series form shows them, read in the series'
    // own zone (its repeat's, else its start's, else your mailbox's), so
    // that a summer occurrence's time of day is the series' winter one too
    // and a subject-only edit leaves the times be.
    let series = cs("/type") == "seriesMaster";
    let (start, end, same_time) = match utc(cs("/start/dateTime")).zip(utc(cs("/end/dateTime"))) {
        Some((s0, e0)) if series => {
            // ("UTC" is also what an unread mailbox zone falls back to: then
            // the system's zone.)
            let mailbox = if tz == "UTC" { "" } else { tz };
            let zone = [
                cs("/recurrence/range/recurrenceTimeZone"),
                cs("/originalStartTimeZone"),
                mailbox,
            ]
            .iter()
            .find_map(|n| super::events_tz::zone_named(n))
            .unwrap_or_else(crate::clock::local_zone);
            let length = end.duration_since(&start);
            match on_series_day(&start, &end, s0, &zone) {
                Some((s, e)) => {
                    let same = s.timestamp() == s0 && e0.duration_since(s0) == length;
                    (s, e, same)
                }
                None => (start, end, same_time),
            }
        }
        _ => (start, end, same_time),
    };
    if !same_time || form.all_day != all_day {
        updates.push(set(
            "Start",
            serde_json::json!({ "Start": ews_time(&start) }),
        ));
        updates.push(set("End", serde_json::json!({ "End": ews_time(&end) })));
        updates.push(set(
            "IsAllDayEvent",
            serde_json::json!({ "IsAllDayEvent": form.all_day }),
        ));
    }
    // This and all following events (EventScope 2, captured 2026-11-23): a
    // new repeat starts on the occurrence's date.
    let following = form.scope == "following";
    let kept = || {
        kept_ews(
            cur.get("recurrence")?,
            form.recurrence.as_ref()?,
            [
                form.recurrence_interval_set,
                form.recurrence_range_set,
                form.recurrence_start_set,
            ],
        )
    };
    // (Kept but not something Outlook's form can send as read: nothing is
    // sent rather than the form's lossy reading of it; TASK-1065.)
    let repeat = if !form.recurrence_changed {
        None
    } else if form.recurrence_kept {
        Some(kept().ok_or_else(|| anyhow::anyhow!(KEPT_REPEAT_REFUSED))?)
    } else {
        form.recurrence.as_ref().and_then(ews_recurrence)
    };
    if let Some(mut r) = repeat {
        if following {
            r["RecurrenceRange"]["StartDate"] =
                crate::clock::format(start.date(), "%Y-%m-%d").into();
        }
        updates.push(set("Recurrence", serde_json::json!({ "Recurrence": r })));
    }
    // (A Teams meeting's "Microsoft Teams Meeting" isn't in the form.)
    let cur_location = Some(cs("/location/displayName"))
        .filter(|l| *l != "Microsoft Teams Meeting")
        .unwrap_or_default();
    if form.location.trim() != cur_location {
        updates.push(set("Location", serde_json::json!({ "Location": { "__type": "EnhancedLocation:#Exchange", "DisplayName": form.location.trim() } })));
    }
    if form.body_changed {
        updates.push(set("Body", serde_json::json!({ "Body": { "__type": "BodyContentType:#Exchange", "BodyType": "HTML", "Value": form.body_html } })));
    }
    let show_as = match form.show_as.to_ascii_lowercase().as_str() {
        "free" => "Free",
        "tentative" => "Tentative",
        "oof" => "OOF",
        "workingelsewhere" => "WorkingElsewhere",
        _ => "Busy",
    };
    if !form.show_as.is_empty() && !cs("/showAs").eq_ignore_ascii_case(show_as) {
        updates.push(set(
            "LegacyFreeBusyStatus",
            serde_json::json!({ "FreeBusyType": show_as }),
        ));
    }
    // Attendees: the whole lists when they changed, and what was added and
    // removed (Teams sends both).
    let mailbox = |name: &str, address: &str| serde_json::json!({ "Mailbox": { "Name": if name.is_empty() { address } else { name }, "EmailAddress": address, "RoutingType": "SMTP" } });
    let had: Vec<(String, String, String)> = cur
        .get("attendees")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter(|a| a["type"].as_str() != Some("resource"))
        .map(|a| {
            (
                a.pointer("/emailAddress/address")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
                a.pointer("/emailAddress/name")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string(),
                if a["type"].as_str() == Some("optional") {
                    "Optional"
                } else {
                    "Required"
                }
                .to_string(),
            )
        })
        .filter(|(m, _, _)| !m.is_empty())
        .collect();
    let want: Vec<(String, String, String)> = form
        .attendees
        .iter()
        .filter(|a| a.address.contains('@'))
        .map(|a| {
            (
                a.address.to_ascii_lowercase(),
                a.name.clone(),
                if a.kind == "Optional" {
                    "Optional"
                } else {
                    "Required"
                }
                .to_string(),
            )
        })
        .collect();
    let key = |l: &[(String, String, String)], kind: &str| {
        let mut v: Vec<String> = l
            .iter()
            .filter(|x| x.2 == kind)
            .map(|x| x.0.clone())
            .collect();
        v.sort();
        v
    };
    let mut body = serde_json::json!({
        "__type": "UpdateCalendarEventRequest:#Exchange",
        "EventId": item_id,
        "EventScope": if following { 2 } else { 0 },
        "ShouldSendUpdateToAttendees": false,
        "TargetAudience": form.target_audience.min(2),
        "ClientSupportsIrm": true,
    });
    // (This and all following events can't change the attendees: "You can
    // only change attendees by editing the series.")
    if !following
        && (key(&had, "Required") != key(&want, "Required")
            || key(&had, "Optional") != key(&want, "Optional"))
    {
        let list = |kind: &str| {
            want.iter()
                .filter(|x| x.2 == kind)
                .map(|x| mailbox(&x.1, &x.0))
                .collect::<Vec<_>>()
        };
        let diff = |a: &[(String, String, String)], b: &[(String, String, String)], kind: &str| {
            a.iter()
                .filter(|x| x.2 == kind && !b.iter().any(|y| y.2 == kind && y.0 == x.0))
                .map(|x| mailbox(&x.1, &x.0))
                .collect::<Vec<_>>()
        };
        updates.push(set(
            "OptionalAttendees",
            serde_json::json!({ "OptionalAttendees": list("Optional") }),
        ));
        updates.push(set(
            "RequiredAttendees",
            serde_json::json!({ "RequiredAttendees": list("Required") }),
        ));
        let b = body.as_object_mut().context("request")?;
        b.insert(
            "AddedRequiredAttendees".into(),
            diff(&want, &had, "Required").into(),
        );
        b.insert(
            "AddedOptionalAttendees".into(),
            diff(&want, &had, "Optional").into(),
        );
        b.insert("AddedResources".into(), serde_json::json!([]));
        b.insert(
            "RemovedRequiredAttendees".into(),
            diff(&had, &want, "Required").into(),
        );
        b.insert(
            "RemovedOptionalAttendees".into(),
            diff(&had, &want, "Optional").into(),
        );
        b.insert("RemovedResources".into(), serde_json::json!([]));
    }
    // A room whose chip Outlook's page removed (the form sends the rooms it
    // keeps): off the meeting's resources, with RemovedResources naming it
    // (TASK-0863 AC #3; Exchange's UpdateCalendarEvent fields, Teams' own
    // request not yet captured).
    if let Some(keep) = form.rooms.as_ref().filter(|_| !following) {
        let rooms: Vec<(String, String)> = cur
            .get("attendees")
            .and_then(|a| a.as_array())
            .into_iter()
            .flatten()
            .filter(|a| a["type"].as_str() == Some("resource"))
            .map(|a| {
                let s = |p: &str| a.pointer(p).and_then(|x| x.as_str()).unwrap_or_default();
                (
                    s("/emailAddress/address").to_string(),
                    s("/emailAddress/name").to_string(),
                )
            })
            .filter(|(m, _)| !m.is_empty())
            .collect();
        let kept = |m: &str| keep.iter().any(|k| k.eq_ignore_ascii_case(m));
        let removed: Vec<_> = rooms
            .iter()
            .filter(|(m, _)| !kept(m))
            .map(|(m, n)| mailbox(n, m))
            .collect();
        if !removed.is_empty() {
            let remaining: Vec<_> = rooms
                .iter()
                .filter(|(m, _)| kept(m))
                .map(|(m, n)| mailbox(n, m))
                .collect();
            updates.push(set(
                "Resources",
                serde_json::json!({ "Resources": remaining }),
            ));
            // The place as Teams' form sends it then (cal31, 2026-12-17): its
            // places as Locations ([] for none), not the plain Location.
            updates.retain(|u| u["Path"]["FieldURI"].as_str() != Some("Location"));
            let places: Vec<serde_json::Value> = form
                .location
                .split(';')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(|n| serde_json::json!({ "__type": "EnhancedLocation:#Exchange", "DisplayName": n }))
                .collect();
            updates.push(set("Locations", serde_json::json!({ "Locations": places })));
            let b = body.as_object_mut().context("request")?;
            for k in [
                "AddedRequiredAttendees",
                "AddedOptionalAttendees",
                "AddedResources",
                "RemovedRequiredAttendees",
                "RemovedOptionalAttendees",
            ] {
                b.entry(k).or_insert_with(|| serde_json::json!([]));
            }
            b.insert("RemovedResources".into(), removed.into());
        }
    }
    updates.extend(super::event_form::form_updates(&form.outlook));
    if updates.is_empty() {
        // Nothing the form shows changed: send the title again, so the
        // attendees still get the update.
        updates.push(set(
            "Subject",
            serde_json::json!({ "Subject": form.subject.trim() }),
        ));
    }
    body["ItemChange"] = serde_json::json!({ "__type": "ItemChange:#Exchange", "Updates": updates, "ItemId": item_id });
    Ok(serde_json::json!({
        "__type": "UpdateCalendarEventJsonRequest:#Exchange",
        "Header": {
            "__type": "JsonRequestHeaders:#Exchange",
            "RequestServerVersion": "V2018_01_08",
            "TimeZoneContext": { "__type": "TimeZoneContext:#Exchange", "TimeZoneDefinition": { "__type": "TimeZoneDefinitionType:#Exchange", "Id": tz } }
        },
        "Body": body,
    }))
}

/// The form's repeat (Teams' `{pattern: {patternType, daily|weekly|monthly|yearly}, range: {startDate, endDate}}`)
/// as Outlook's `RecurrenceType`, as its series form sends it (captured
/// 2026-11-23: `WeeklyRecurrence` with `DaysOfWeek` "Tuesday Thursday",
/// `FirstDayOfWeek` Sunday and `Interval`, then `EndDateRecurrence` with
/// `EndDate` and `StartDate`, or `NoEndRecurrence`).
fn ews_recurrence(r: &serde_json::Value) -> Option<serde_json::Value> {
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let p = r.get("pattern")?;
    let num = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_u64());
    let kind = |t: &str| (format!("{t}:#Exchange"), t.to_string());
    let pattern = match num(p, "patternType")? {
        1 => {
            let (ty, name) = kind("DailyRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "Interval": num(&p["daily"], "interval").unwrap_or(1) })
        }
        2 => {
            let w = &p["weekly"];
            let mut days: Vec<usize> = w
                .get("daysOfTheWeek")?
                .as_array()?
                .iter()
                .filter_map(|d| d.as_u64())
                .map(|d| d as usize)
                .filter(|d| *d < 7)
                .collect();
            days.sort_unstable();
            days.dedup();
            if days.is_empty() {
                return None;
            }
            let (ty, name) = kind("WeeklyRecurrence");
            serde_json::json!({
                "__type": ty, "__typename": name,
                "DaysOfWeek": days.iter().map(|d| DAYS[*d]).collect::<Vec<_>>().join(" "),
                "FirstDayOfWeek": "Sunday",
                "Interval": num(w, "interval").unwrap_or(1),
            })
        }
        3 => {
            let m = &p["monthly"];
            let (ty, name) = kind("AbsoluteMonthlyRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "DayOfMonth": num(m, "dayOfMonth")?, "Interval": num(m, "interval").unwrap_or(1) })
        }
        5 => {
            let y = &p["yearly"];
            let month = num(y, "month").filter(|m| (1..=12).contains(m))? as usize;
            let (ty, name) = kind("AbsoluteYearlyRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "DayOfMonth": num(y, "dayOfMonth")?, "Month": MONTHS[month - 1] })
        }
        _ => return None,
    };
    let date = |k: &str| {
        r.pointer(&format!("/range/{k}"))
            .and_then(|d| d.as_str())
            // `get`: `d[..10]` panicked inside a multi-byte character.
            .and_then(|d| d.get(..10))
            .map(str::to_string)
    };
    let start = date("startDate")?;
    let range = match date("endDate") {
        Some(end) => {
            let (ty, name) = kind("EndDateRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "EndDate": end, "StartDate": start })
        }
        None => {
            let (ty, name) = kind("NoEndRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "StartDate": start })
        }
    };
    Some(
        serde_json::json!({ "__type": "RecurrenceType:#Exchange", "RecurrencePattern": pattern, "RecurrenceRange": range }),
    )
}

/// Outlook's month names (its yearly recurrences' `Month`).
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A series whose own rule stays while its Start date moves (TASK-1015) or
/// its count, dates or end change (TASK-1065), but which can't be sent as it
/// was read: nothing is sent, and the form stays open with this.
pub const KEPT_REPEAT_REFUSED: &str = "OST can't make this change and keep the series' repeat as it is. Choose a different kind of repeat here, or make the change in Outlook. Nothing was sent.";

/// A series' repeat as Graph read it (`{pattern: {type, interval, daysOfWeek,
/// index, month, dayOfMonth, firstDayOfWeek}, range: {type, numberOfOccurrences,
/// …}}`), kept while its count, dates or end change (TASK-1065): Outlook's
/// `RecurrenceType` with the pattern and the range's kind as read (relative
/// monthly and yearly with their index, the first day of the week, a count),
/// the form's count when `kept` has one, and the form's range start, and its
/// end for a range that has one (or the form's range kind when an end was set
/// or removed). None for a pattern it can't send as read.
fn ews_kept_recurrence(
    read: &serde_json::Value,
    form_range: &serde_json::Value,
    kept: Kept,
) -> Option<serde_json::Value> {
    let p = read.get("pattern")?;
    let rg = read.get("range").cloned().unwrap_or_default();
    let s = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let n = |k: &str| p.get(k).and_then(|x| x.as_u64());
    let upper = |t: &str| {
        let mut c = t.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect::<String>())
            .unwrap_or_default()
    };
    let days: Vec<String> = p
        .get("daysOfWeek")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|d| d.as_str())
                .map(|d| upper(&d.to_ascii_lowercase()))
                .collect()
        })
        .unwrap_or_default();
    // (A relative pattern names one day, or Outlook's Day, Weekday or
    // WeekendDay for all seven, Monday to Friday, or Saturday and Sunday.)
    let relative_day = || -> Option<String> {
        let mut d = days.clone();
        d.sort();
        let weekdays = ["Friday", "Monday", "Thursday", "Tuesday", "Wednesday"];
        match d.len() {
            1 => Some(d[0].clone()),
            7 => Some("Day".into()),
            5 if d == weekdays => Some("Weekday".into()),
            2 if d == ["Saturday", "Sunday"] => Some("WeekendDay".into()),
            _ => None,
        }
    };
    let month = || {
        n("month")
            .filter(|m| (1..=12).contains(m))
            .map(|m| MONTHS[m as usize - 1])
    };
    let index = || {
        Some(upper(&s(p, "index").to_ascii_lowercase()))
            .filter(|i| !i.is_empty())
            .unwrap_or_else(|| "First".into())
    };
    let date = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(|d| d.as_str())
            .and_then(|d| d.get(..10))
            .filter(|d| !d.starts_with("0001"))
            .map(str::to_string)
    };
    let interval = kept.interval.or_else(|| n("interval")).unwrap_or(1).max(1);
    let kind = |t: &str| (format!("{t}:#Exchange"), t.to_string());
    let pattern = match s(p, "type").to_ascii_lowercase().as_str() {
        "daily" => {
            let (ty, name) = kind("DailyRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "Interval": interval })
        }
        "weekly" if !days.is_empty() => {
            let (ty, name) = kind("WeeklyRecurrence");
            let first = Some(upper(&s(p, "firstDayOfWeek").to_ascii_lowercase()))
                .filter(|f| !f.is_empty())
                .unwrap_or_else(|| "Sunday".into());
            serde_json::json!({ "__type": ty, "__typename": name, "DaysOfWeek": days.join(" "), "FirstDayOfWeek": first, "Interval": interval })
        }
        // (By date, a new start: the form's day, as it shows it.)
        "absolutemonthly" => {
            let (ty, name) = kind("AbsoluteMonthlyRecurrence");
            let day = if kept.start_set {
                kept.date?.0
            } else {
                n("dayOfMonth")?
            };
            serde_json::json!({ "__type": ty, "__typename": name, "DayOfMonth": day, "Interval": interval })
        }
        // (A new start: the weekday and its place in the month are the new
        // start's, as Teams' panel recomputes them: cal59's "every last
        // Thursday" for December 31.)
        "relativemonthly" if kept.start_set => {
            let (ty, name) = kind("RelativeMonthlyRecurrence");
            let (day, place, _) = relative_place(&date(form_range, "startDate")?)?;
            serde_json::json!({ "__type": ty, "__typename": name, "DaysOfWeek": day, "DayOfWeekIndex": place, "Interval": interval })
        }
        "relativemonthly" => {
            let (ty, name) = kind("RelativeMonthlyRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "DaysOfWeek": relative_day()?, "DayOfWeekIndex": index(), "Interval": interval })
        }
        // (Outlook's yearly repeats have no count: one other than every
        // year can't be sent as read.)
        "absoluteyearly" | "relativeyearly" if interval != 1 => return None,
        "absoluteyearly" => {
            let (ty, name) = kind("AbsoluteYearlyRecurrence");
            let (day, month) = if kept.start_set {
                let (d, m) = kept.date?;
                (d, MONTHS[m? as usize - 1])
            } else {
                (n("dayOfMonth")?, month()?)
            };
            serde_json::json!({ "__type": ty, "__typename": name, "DayOfMonth": day, "Month": month })
        }
        "relativeyearly" if kept.start_set => {
            let (ty, name) = kind("RelativeYearlyRecurrence");
            let (day, place, m) = relative_place(&date(form_range, "startDate")?)?;
            serde_json::json!({ "__type": ty, "__typename": name, "DaysOfWeek": day, "DayOfWeekIndex": place, "Month": MONTHS[m as usize - 1] })
        }
        "relativeyearly" => {
            let (ty, name) = kind("RelativeYearlyRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "DaysOfWeek": relative_day()?, "DayOfWeekIndex": index(), "Month": month()? })
        }
        _ => return None,
    };
    let start = date(form_range, "startDate")?;
    // (Until set or removed: the form's end, or none, over the kind read.)
    let kind_read = if kept.range_set {
        if date(form_range, "endDate").is_some() {
            "enddate".to_string()
        } else {
            "noend".to_string()
        }
    } else {
        s(&rg, "type").to_ascii_lowercase()
    };
    let range = match kind_read.as_str() {
        "numbered" => {
            let (ty, name) = kind("NumberedRecurrence");
            let count = rg
                .get("numberOfOccurrences")
                .and_then(|c| c.as_u64())
                .filter(|c| *c > 0)?;
            serde_json::json!({ "__type": ty, "__typename": name, "NumberOfOccurrences": count, "StartDate": start })
        }
        "enddate" => {
            let (ty, name) = kind("EndDateRecurrence");
            let end = date(form_range, "endDate").or_else(|| date(&rg, "endDate"))?;
            serde_json::json!({ "__type": ty, "__typename": name, "EndDate": end, "StartDate": start })
        }
        _ => {
            let (ty, name) = kind("NoEndRecurrence");
            serde_json::json!({ "__type": ty, "__typename": name, "StartDate": start })
        }
    };
    Some(
        serde_json::json!({ "__type": "RecurrenceType:#Exchange", "RecurrencePattern": pattern, "RecurrenceRange": range }),
    )
}

/// A kept repeat as Outlook's update sends it (TASK-1065): the series'
/// recurrence as Graph read it, the form's (`{pattern, range}`, as the
/// form sends it) and its marks [interval set, range set, start set]. None
/// where the update refuses.
fn kept_ews(
    read: &serde_json::Value,
    form: &serde_json::Value,
    [interval_set, range_set, start_set]: [bool; 3],
) -> Option<serde_json::Value> {
    let p = form.get("pattern");
    let kept = Kept {
        interval: p.and_then(form_pattern_interval).filter(|_| interval_set),
        range_set,
        start_set,
        date: p.and_then(form_pattern_date),
    };
    ews_kept_recurrence(read, form.get("range")?, kept)
}

/// The form's words for a kept repeat (TASK-1065): Teams' sentence
/// (meeting_info's recurrence_text) for the very rule a save sends, from
/// the same inputs as `kept_ews`; the rule as read where the save refuses.
pub fn kept_repeat_text(
    read: &serde_json::Value,
    form: &serde_json::Value,
    marks: [bool; 3],
    start: jiff::Timestamp,
    tz: &jiff::tz::TimeZone,
) -> Option<String> {
    let sent = kept_ews(read, form, marks).and_then(|r| ews_as_graph(&r));
    crate::calling::meeting_info::recurrence_text(sent.as_ref().unwrap_or(read), start, tz)
}

/// Outlook's `RecurrenceType` (as `ews_kept_recurrence` makes it) back in
/// Graph's words (`{pattern, range}`), for meeting_info's sentences.
fn ews_as_graph(r: &serde_json::Value) -> Option<serde_json::Value> {
    let p = r.get("RecurrencePattern")?;
    let g = |k: &str| p.get(k).cloned().unwrap_or_default();
    let days: Vec<String> = match p.get("DaysOfWeek").and_then(|d| d.as_str()) {
        Some("Day") => vec![
            "sunday",
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        Some("Weekday") => vec!["monday", "tuesday", "wednesday", "thursday", "friday"]
            .into_iter()
            .map(String::from)
            .collect(),
        Some("WeekendDay") => vec!["saturday".into(), "sunday".into()],
        Some(d) => d.split_whitespace().map(str::to_ascii_lowercase).collect(),
        None => vec![],
    };
    let month = p
        .get("Month")
        .and_then(|m| m.as_str())
        .and_then(|m| MONTHS.iter().position(|x| *x == m))
        .map(|i| i + 1);
    let ty = match p.get("__typename")?.as_str()? {
        "DailyRecurrence" => "daily",
        "WeeklyRecurrence" => "weekly",
        "AbsoluteMonthlyRecurrence" => "absoluteMonthly",
        "RelativeMonthlyRecurrence" => "relativeMonthly",
        "AbsoluteYearlyRecurrence" => "absoluteYearly",
        "RelativeYearlyRecurrence" => "relativeYearly",
        _ => return None,
    };
    let index = p
        .get("DayOfWeekIndex")
        .and_then(|i| i.as_str())
        .map(str::to_ascii_lowercase);
    let rg = r.get("RecurrenceRange")?;
    let range = match rg.get("__typename")?.as_str()? {
        "EndDateRecurrence" => {
            serde_json::json!({ "type": "endDate", "startDate": rg["StartDate"], "endDate": rg["EndDate"] })
        }
        "NumberedRecurrence" => {
            serde_json::json!({ "type": "numbered", "startDate": rg["StartDate"], "numberOfOccurrences": rg["NumberOfOccurrences"] })
        }
        _ => serde_json::json!({ "type": "noEnd", "startDate": rg["StartDate"] }),
    };
    Some(serde_json::json!({
        "pattern": { "type": ty, "interval": p.get("Interval").cloned().unwrap_or(1.into()), "daysOfWeek": days,
                     "index": index, "dayOfMonth": g("DayOfMonth"), "month": month },
        "range": range,
    }))
}

/// What of the form's repeat goes into a kept one (TASK-1065): its count
/// (Repeat every), and whether Until was set or removed.
#[derive(Debug, Clone, Copy, Default)]
struct Kept {
    interval: Option<u64>,
    range_set: bool,
    /// A new start: a series by date takes `date`, the form's day of the
    /// month and month (MeetingForm's monthly or yearly pattern).
    start_set: bool,
    date: Option<(u64, Option<u64>)>,
}

/// The day of the month, and the month for a yearly one, of the form's
/// pattern (MeetingForm's makeRecurrence: `monthly: {dayOfMonth}`, `yearly:
/// {month, dayOfMonth}`).
fn form_pattern_date(p: &serde_json::Value) -> Option<(u64, Option<u64>)> {
    ["monthly", "yearly"].iter().find_map(|k| {
        let part = p.get(*k)?;
        let day = part
            .get("dayOfMonth")?
            .as_u64()
            .filter(|d| (1..=31).contains(d))?;
        let month = part
            .get("month")
            .and_then(|m| m.as_u64())
            .filter(|m| (1..=12).contains(m));
        Some((day, month))
    })
}

/// The count (Repeat every) of the form's pattern (MeetingForm's
/// makeRecurrence: `{patternType, daily|weekly|monthly|yearly: {interval}}`).
fn form_pattern_interval(p: &serde_json::Value) -> Option<u64> {
    ["daily", "weekly", "monthly", "yearly"]
        .iter()
        .find_map(|k| p.get(*k)?.get("interval")?.as_u64())
        .filter(|n| *n > 0)
}

/// Writes `value` as `key` wherever the middle tier's pattern `p` holds its
/// own: at the top and in each part (`{patternType, relativeMonthly:
/// {interval}}`); whether it held one anywhere.
fn mt_write_held(p: &mut serde_json::Value, key: &str, value: serde_json::Value) -> bool {
    let mut written = false;
    if let Some(o) = p.as_object_mut() {
        if o.contains_key(key) {
            o.insert(key.into(), value.clone());
            written = true;
        }
        for part in o.values_mut() {
            if let Some(inner) = part.as_object_mut()
                && inner.contains_key(key)
            {
                inner.insert(key.into(), value.clone());
                written = true;
            }
        }
    }
    written
}

/// Whether the middle tier's pattern repeats by date, and yearly: its
/// `type` (AbsoluteMonthly, AbsoluteYearly), its `patternType` (3, 5) or
/// the part it holds (absoluteMonthly, absoluteYearly, monthly, yearly).
fn mt_by_date(p: &serde_json::Value) -> Option<bool> {
    let ty = p
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let n = p.get("patternType").and_then(|t| t.as_u64());
    let part = |k: &str| p.get(k).is_some_and(|v| v.is_object());
    let yearly = ty == "absoluteyearly" || n == Some(5) || part("absoluteYearly") || part("yearly");
    let monthly =
        ty == "absolutemonthly" || n == Some(3) || part("absoluteMonthly") || part("monthly");
    (yearly || monthly).then_some(yearly)
}

/// Whether the middle tier's pattern is relative (a weekday's place in the
/// month), and yearly: its `type`, `patternType` (4, 6) or part.
fn mt_relative(p: &serde_json::Value) -> Option<bool> {
    let ty = p
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let n = p.get("patternType").and_then(|t| t.as_u64());
    let part = |k: &str| p.get(k).is_some_and(|v| v.is_object());
    let yearly = ty == "relativeyearly" || n == Some(6) || part("relativeYearly");
    let monthly = ty == "relativemonthly" || n == Some(4) || part("relativeMonthly");
    (yearly || monthly).then_some(yearly)
}

/// A date's weekday and its place in its month as Outlook names them
/// (`"Thursday"`, `"Fourth"`), and its month (1-12): a relative series' rule
/// from a new start (TASK-1065). Days 1-28 are the First to Fourth such day
/// and only 29-31 (a fifth week) the `"Last"`, as Teams sends it: measured
/// 2026-12-24 (Teams desktop, a fourth Thursday series), a new start on Thu
/// Jan 28 2027, the month's fourth and last Thursday, went as Fourth, and
/// Thu Dec 31 2026 as Last.
fn relative_place(day: &str) -> Option<(&'static str, &'static str, i8)> {
    const DAYS: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    const PLACES: [&str; 4] = ["First", "Second", "Third", "Fourth"];
    let d = crate::clock::parse_date(day, "%Y-%m-%d")?;
    let weekday = DAYS[d.weekday().to_monday_zero_offset() as usize];
    let place = PLACES
        .get(((d.day() - 1) / 7) as usize)
        .copied()
        .unwrap_or("Last");
    Some((weekday, place, d.month()))
}

/// The middle tier's pattern as read, kept (TASK-1065): as it was, with the
/// form's count when that was changed (`interval_set`), and for a series by
/// date whose start was changed (`start_set`) the form's day of the month
/// (and month, yearly), each written where the read pattern holds its own
/// ([`mt_write_held`]). A pattern that holds none of what changed is refused
/// rather than sent with the change lost.
fn mt_kept_pattern(
    read: &serde_json::Value,
    form: &serde_json::Value,
    form_range: &serde_json::Value,
    interval_set: bool,
    start_set: bool,
) -> Result<serde_json::Value> {
    let refused = || anyhow::anyhow!(KEPT_REPEAT_REFUSED);
    let mut p = read.clone();
    if interval_set {
        let n = form_pattern_interval(form).ok_or_else(refused)?;
        if !mt_write_held(&mut p, "interval", n.into()) {
            return Err(refused());
        }
    }
    if start_set && let Some(yearly) = mt_by_date(read) {
        let (day, month) = form_pattern_date(form).ok_or_else(refused)?;
        if !mt_write_held(&mut p, "dayOfMonth", day.into()) {
            return Err(refused());
        }
        if yearly && !mt_write_held(&mut p, "month", month.ok_or_else(refused)?.into()) {
            return Err(refused());
        }
    } else if start_set && let Some(yearly) = mt_relative(read) {
        // (Relative, a new start: the new start's weekday and place, where
        // the pattern holds them as Graph names them; any other shape is
        // refused rather than guessed.)
        let start = form_range
            .get("startDate")
            .and_then(|d| d.as_str())
            .and_then(|d| d.get(..10))
            .ok_or_else(refused)?;
        let (day, place, month) = relative_place(start).ok_or_else(refused)?;
        let Some(o) = p
            .as_object_mut()
            .filter(|o| o.contains_key("daysOfWeek") && o.contains_key("index"))
        else {
            return Err(refused());
        };
        // (In the read pattern's own spelling: "thursday" stays lower case
        // where it was read so, as the interval is written where it was read.)
        let spelled =
            |read: Option<&serde_json::Value>, word: &str| match read.and_then(|v| v.as_str()) {
                Some(r) if r.chars().next().is_some_and(char::is_lowercase) => word.to_lowercase(),
                _ => word.to_string(),
            };
        let read_day = o.get("daysOfWeek").and_then(|d| d.get(0)).cloned();
        let read_place = o.get("index").cloned();
        o.insert(
            "daysOfWeek".into(),
            serde_json::json!([spelled(read_day.as_ref(), day)]),
        );
        o.insert("index".into(), spelled(read_place.as_ref(), place).into());
        if yearly {
            if !o.contains_key("month") {
                return Err(refused());
            }
            o.insert("month".into(), month.into());
        }
    }
    Ok(p)
}

/// The middle tier's range as read, kept (TASK-1065): its kind and count as
/// they were, the form's start, and the form's end for a range that ends on
/// a date; `range_set` (an end set or removed): the form's range.
fn mt_kept_range(
    read: &serde_json::Value,
    form_range: &serde_json::Value,
    range_set: bool,
) -> serde_json::Value {
    if range_set && form_range.is_object() {
        return form_range.clone();
    }
    let mut r = read.clone();
    if let Some(s) = form_range.get("startDate").filter(|s| !s.is_null()) {
        r["startDate"] = s.clone();
    }
    let ends = read
        .get("type")
        .and_then(|t| t.as_str())
        .is_some_and(|t| t.eq_ignore_ascii_case("endDate"));
    if ends && let Some(e) = form_range.get("endDate").filter(|e| !e.is_null()) {
        r["endDate"] = e.clone();
    }
    r
}

/// Cancel a meeting you organise, with an optional note, for one event, this
/// and the following events or the series (`scope`). A channel meeting is
/// cancelled in its team's calendar and post (`PUT {mt}/v2.0/groups/smtp:<group>/calendars/events/<iCalUId>/cancel`,
/// measured 2026-11-17).
pub async fn cancel_meeting(
    client: &TeamsClient,
    ev: &serde_json::Value,
    team_id: &str,
    note: &str,
    scope: &str,
) -> Result<()> {
    let s = |k: &str| {
        ev.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    // A personal account's meeting: Teams for personal use's Cancel
    // meeting deletes it through its middle tier (`DELETE
    // {mt}/v2.0/me/calendars/events/{objectId}`, 204; captured 2026-11-28).
    if client.is_personal() {
        return match scope {
            "following" => {
                bail!("Cancelling this and all following events isn't available for this account")
            }
            // All events in the series: the series' own event (an
            // occurrence names it).
            "series" => {
                let mut master = s("series_master_id");
                if master.is_empty() {
                    master = personal_event(client, &s("id"))
                        .await?
                        .get("seriesMasterId")
                        .and_then(|m| m.as_str())
                        .unwrap_or_default()
                        .to_string();
                }
                let target = if master.is_empty() { s("id") } else { master };
                personal_event_delete(client, &target).await
            }
            _ => personal_event_delete(client, &s("id")).await,
        };
    }
    if !s("channel_id").is_empty() {
        let (base, token) = crate::api::tabs::middle_tier(client).await?;
        let mail = group_mail(client, team_id).await?;
        // Teams' team events cancel one occurrence or the series; the
        // series is cancelled by its master (iCalUId and start), read from
        // the calendar the event came from.
        anyhow::ensure!(
            scope != "following",
            "A channel meeting's series is cancelled as a whole or one event at a time"
        );
        let (mut ical, mut start, mut event_type) =
            (s("ical_uid"), s("start_utc"), s("event_type"));
        let master = s("series_master_id");
        if scope == "series" && !master.is_empty() {
            let m: serde_json::Value = client
                .graph_get(&format!(
                    "{}?$select=iCalUId,start",
                    event_path_in(&s("calendar_id"), &master)?
                ))
                .await?
                .json()
                .await
                .context("The series")?;
            ical = m["iCalUId"].as_str().unwrap_or_default().to_string();
            start = m
                .pointer("/start/dateTime")
                .and_then(|t| t.as_str())
                .map(|t| format!("{}Z", t.split('.').next().unwrap_or(t)))
                .unwrap_or_default();
            event_type = "seriesMaster".into();
        }
        let uid = ical.to_lowercase();
        if uid.is_empty() || !uid.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("Not an iCalUId");
        }
        let kind = team_event_kind(&event_type);
        let body = serde_json::json!({
            "conversationId": s("channel_id"),
            "messageId": s("channel_message_id"),
            "rootMessageId": s("channel_message_id"),
            "cancellationMessageFormat": "The meeting \"{0}\" is cancelled",
            "fetchEventContract": {
                "eventType": kind,
                "eventTimeZone": "UTC",
                "startTime": mt_start(&start)?,
            }
        });
        let group = format!("smtp:{mail}");
        let url = crate::auth::token_hosts::service_url(
            &base,
            crate::auth::token_hosts::Audience::Teams,
            &[
                "v2.0",
                "groups",
                &group,
                "calendars",
                "events",
                &uid,
                "cancel",
            ],
            &[],
        )?;
        client
            .http()
            .put(url)
            .headers(mt_headers(client, &token))
            .json(&body)
            .send_guarded()
            .await?
            .error_for_status()
            .context("Cancel the channel meeting")?;
        return Ok(());
    }
    // Every other event you organise is cancelled through Outlook, as
    // Teams' card and event page do.
    cancel_event(ev, scope, note).await
}

/// Someone a meeting is forwarded to (Forward meeting's people).
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ForwardTo {
    pub address: String,
    #[serde(default)]
    pub name: String,
}

/// The forwarded people as the middle tier takes them (Teams'
/// `forwardAttendees`: AttendeeInput, required attendees).
fn forward_attendees(people: &[ForwardTo]) -> Result<Vec<serde_json::Value>> {
    let people: Vec<serde_json::Value> = people
        .iter()
        .filter(|p| p.address.contains('@'))
        .map(|p| {
            serde_json::json!({
                "address": p.address,
                "name": if p.name.is_empty() { &p.address } else { &p.name },
                "type": "Required",
            })
        })
        .collect();
    anyhow::ensure!(!people.is_empty(), "At least one recipient is needed.");
    Ok(people)
}

/// Forward a channel meeting, as Teams' Forward on its page does
/// (`forwardTeamEvent` / `forwardCalendarEvent`, Teams' calendar service):
/// read from its team's calendar (`team_id`), `POST {mt}/v2.0/groups/smtp:<team
/// mail>/calendars/events/<id>/forward?useICalUId=false&isBackedBySubstrateGroup=false`;
/// from your calendar (`team_id` empty), `POST {mt}/v2.0/me/calendars/events/<REST
/// id>/forward?useICalUId=false`; both with `{forwardAttendees,
/// messageBodyPrefix}` (204). The service sends them the invitation and
/// tells the organizer.
pub async fn forward_meeting(
    client: &TeamsClient,
    team_id: &str,
    event_id: &str,
    people: &[ForwardTo],
    note: &str,
) -> Result<()> {
    let attendees = forward_attendees(people)?;
    anyhow::ensure!(
        !event_id.is_empty() && !event_id.contains(['/', '?', '#']),
        "Not an event"
    );
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let url = if team_id.is_empty() {
        let id = rest_id(client, event_id).await?;
        crate::auth::token_hosts::service_url(
            &base,
            crate::auth::token_hosts::Audience::Teams,
            &["v2.0", "me", "calendars", "events", &id, "forward"],
            &[("useICalUId", "false")],
        )?
    } else {
        let group = format!("smtp:{}", group_mail(client, team_id).await?);
        crate::auth::token_hosts::service_url(
            &base,
            crate::auth::token_hosts::Audience::Teams,
            &[
                "v2.0",
                "groups",
                &group,
                "calendars",
                "events",
                event_id,
                "forward",
            ],
            &[
                ("useICalUId", "false"),
                ("isBackedBySubstrateGroup", "false"),
            ],
        )?
    };
    let r = client
        .http()
        .post(url)
        .bearer_auth(&token)
        .json(&serde_json::json!({ "forwardAttendees": attendees, "messageBodyPrefix": note }))
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!(
            "Couldn't forward the meeting ({status}): {}",
            r.text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        );
    }
    Ok(())
}

/// Send an update for a channel meeting you set up, as Teams' form does
/// for a team's event (`updateTeamEvent`): `PUT {mt}/v2.0/groups/smtp:<team
/// mail>/calendars/events/<iCalUId>?isOnlineMeeting=…` with
/// `{updateMessageFormat, updatedCalendarEvent, fetchEventContract}` (204);
/// the service updates the team's calendar, the attendees' copies and the
/// channel's post.
pub async fn update_team_meeting(
    client: &TeamsClient,
    team_event: &TeamEventRef,
    form: &MeetingForm,
    me: &Me,
) -> Result<()> {
    let TeamEventRef {
        team_id,
        ical_uid,
        start_utc,
        event_type,
    } = team_event;
    let uid = ical_uid.to_lowercase();
    anyhow::ensure!(
        !uid.is_empty() && uid.bytes().all(|b| b.is_ascii_hexdigit()),
        "Not an iCalUId"
    );
    let mail = group_mail(client, team_id).await?;
    let me = &organizer(client, me).await;
    let (base, token) = crate::api::tabs::middle_tier(client).await?;
    let group = format!("smtp:{mail}");
    // Teams sends the event as its form loaded it (GET_CHANNEL_EVENT_WITH_ICALUID)
    // with the form's changes on it; the service refuses one that doesn't
    // carry the meeting it already is ("Offline to Online conversion not
    // supported yet").
    // (Milliseconds, as Teams sends it; the team calendar's start carries
    // Graph's seven-digit fractions.)
    let start = mt_start(start_utc)?;
    let get = crate::auth::token_hosts::service_url(
        &base,
        crate::auth::token_hosts::Audience::Teams,
        &[
            "v2.0",
            "groups",
            &group,
            "calendars",
            "events",
            "iCalUId",
            ical_uid,
        ],
        &[
            ("eventStartDateTime", start.as_str()),
            ("shouldDecryptData", "false"),
        ],
    )?;
    let loaded: serde_json::Value = client
        .http()
        .get(get)
        .bearer_auth(&token)
        .send_guarded()
        .await?
        .error_for_status()
        .context("Read the channel meeting")?
        .json()
        .await
        .context("Channel meeting")?;
    let mut ev = loaded
        .get("value")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or(loaded);
    anyhow::ensure!(ev.is_object(), "Not a channel meeting");
    // Edit series from an occurrence: the form's times on the series' own
    // first date, as Outlook's Edit series sends them.
    let on_master;
    let form = if event_type == "seriesMaster" {
        on_master = on_date_of(form, ev["startTime"].as_str().unwrap_or_default());
        &on_master
    } else {
        form
    };
    let changes = mt_event(form, me, Some(&mail))?;
    team_event_changes(&mut ev, &changes, form, &mail)?;
    let kind = team_event_kind(event_type);
    let online = if form.online { "true" } else { "false" };
    let url = crate::auth::token_hosts::service_url(
        &base,
        crate::auth::token_hosts::Audience::Teams,
        &["v2.0", "groups", &group, "calendars", "events", ical_uid],
        &[("isOnlineMeeting", online)],
    )?;
    let body = serde_json::json!({
        "updateMessageFormat": "The meeting has been updated",
        "updatedCalendarEvent": ev,
        "fetchEventContract": {
            "eventType": kind,
            "startTime": start,
            "eventTimeZone": "UTC",
        }
    });
    let r = client
        .http()
        .put(url)
        .bearer_auth(&token)
        .json(&body)
        .send_guarded()
        .await?;
    let status = r.status();
    if !status.is_success() {
        bail!(
            "{status}: {}",
            r.text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        );
    }
    Ok(())
}

/// A channel meeting in its team's calendar, for its update: the team,
/// the meeting's iCalUId, start (UTC ISO) and Graph `type`.
#[derive(Debug, Clone, Default)]
pub struct TeamEventRef {
    pub team_id: String,
    pub ical_uid: String,
    pub start_utc: String,
    pub event_type: String,
}

/// The form's changes on a team event as the middle tier loaded it: the
/// title, times (in the form's zone) and all day; the repeat and the
/// details when they changed; the place; and the people (the loaded ones
/// the form kept, with their answers and kinds as the form has them, then
/// the ones it added; you and the team stay, and the rooms whose chips
/// the form kept). Show as stays as
/// loaded: Teams greys it on a team event's page.
fn team_event_changes(
    ev: &mut serde_json::Value,
    changes: &serde_json::Value,
    form: &MeetingForm,
    team_mail: &str,
) -> Result<()> {
    for k in [
        "endTime",
        "eventTimeZone",
        "isAllDayEvent",
        "startTime",
        "subject",
        "utcOffset",
    ] {
        if let Some(v) = changes.get(k) {
            ev[k] = v.clone();
        }
    }
    if form.body_changed {
        ev["bodyContent"] = changes["bodyContent"].clone();
    }
    // The repeat as loaded unless the form changed it (the form reads a
    // relative or numbered repeat lossily).
    if form.recurrence_changed {
        // (Its own rule as read: the pattern and the range's kind as loaded,
        // with the form's count, dates or end; TASK-1065.)
        let read = (
            ev.get("eventRecurrencePattern")
                .filter(|p| p.is_object())
                .cloned(),
            ev.get("eventRecurrenceRange")
                .filter(|r| r.is_object())
                .cloned(),
        );
        match read {
            (Some(p), Some(r)) if form.recurrence_kept => {
                ev["eventRecurrenceRange"] = mt_kept_range(
                    &r,
                    &changes["eventRecurrenceRange"],
                    form.recurrence_range_set,
                );
                ev["eventRecurrencePattern"] = mt_kept_pattern(
                    &p,
                    &changes["eventRecurrencePattern"],
                    &changes["eventRecurrenceRange"],
                    form.recurrence_interval_set,
                    form.recurrence_start_set,
                )?;
            }
            // (Kept, but the loaded event has no repeat to keep: nothing is
            // sent rather than the form's lossy reading.)
            _ if form.recurrence_kept => bail!(KEPT_REPEAT_REFUSED),
            _ => {
                for k in ["eventRecurrencePattern", "eventRecurrenceRange"] {
                    if let Some(v) = changes.get(k) {
                        ev[k] = v.clone();
                    }
                }
            }
        }
    }
    if let Some(names) = &form.locations {
        team_event_places(ev, names, form.online);
    } else {
        // (The form hides an online meeting's own "Microsoft Teams Meeting";
        // emptied, the place goes back to it.)
        let place = if form.location.is_empty() && form.online {
            "Microsoft Teams Meeting"
        } else {
            form.location.as_str()
        };
        if ev["location"].as_str() != Some(place) {
            ev["location"] = serde_json::json!(place);
            ev["meetingLocations"] = if place.is_empty() {
                serde_json::json!([])
            } else {
                serde_json::json!([{ "locationType": "Default", "displayName": place }])
            };
        }
    }
    // A room whose chip the form removed (Teams' form takes it off the
    // locations, and so off the meeting).
    let kept_room = |a: &serde_json::Value| {
        form.rooms.as_ref().is_none_or(|rooms| {
            a["address"]
                .as_str()
                .is_some_and(|x| rooms.iter().any(|r| r.eq_ignore_ascii_case(x)))
        })
    };
    let wanted: Vec<&FormAttendee> = form
        .attendees
        .iter()
        .filter(|a| a.address.contains('@'))
        .collect();
    let kind = |a: &FormAttendee| {
        if a.kind == "Optional" {
            "Optional"
        } else {
            "Required"
        }
    };
    // You, as Teams' form sends its organizer (the middle tier's copy leaves
    // you out; an update without you takes you off the meeting and Exchange
    // cancels your copy).
    let mut people: Vec<serde_json::Value> = changes["attendees"]
        .as_array()
        .and_then(|a| a.first())
        .filter(|a| a["type"].as_str() == Some("Organizer"))
        .cloned()
        .into_iter()
        .collect();
    let you = people
        .first()
        .and_then(|p| p["address"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    for a in ev["attendees"].as_array().cloned().unwrap_or_default() {
        if !you.is_empty()
            && a["address"]
                .as_str()
                .is_some_and(|x| x.eq_ignore_ascii_case(&you))
        {
            continue;
        }
        let address = a["address"].as_str().unwrap_or_default();
        if a["type"].as_str() == Some("Resource") {
            if kept_room(&a) {
                people.push(a);
            }
            continue;
        }
        let organizer =
            a["type"].as_str() == Some("Organizer") || address.eq_ignore_ascii_case(team_mail);
        if organizer {
            people.push(a);
        } else if let Some(f) = wanted
            .iter()
            .find(|f| f.address.eq_ignore_ascii_case(address))
        {
            let mut a = a.clone();
            a["type"] = serde_json::json!(kind(f));
            people.push(a);
        }
    }
    for f in &wanted {
        if !people.iter().any(|p| {
            p["address"]
                .as_str()
                .is_some_and(|x| x.eq_ignore_ascii_case(&f.address))
        }) {
            people.push(serde_json::json!({
                "address": f.address,
                "name": if f.name.is_empty() { &f.address } else { &f.name },
                "role": "User",
                "type": kind(f),
            }));
        }
    }
    ev["attendees"] = serde_json::Value::Array(people);
    Ok(())
}

/// A team event's places as the form lists them (`names`, Teams' location
/// chips): unchanged when they are the ones loaded (its `location`, split
/// at "; "); else the loaded entries kept by name (a room's keeps its
/// address and kind), the new ones typed in, and `location` their names
/// joined. None left on an online meeting: its "Microsoft Teams Meeting".
fn team_event_places(ev: &mut serde_json::Value, names: &[String], online: bool) {
    let mut names: Vec<&str> = names
        .iter()
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() && online {
        names.push("Microsoft Teams Meeting");
    }
    let loaded: Vec<&str> = ev["location"]
        .as_str()
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    if loaded == names {
        return;
    }
    let mut pool = ev["meetingLocations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let places: Vec<serde_json::Value> = names
        .iter()
        .map(|n| {
            match pool.iter().position(|l| {
                l["displayName"]
                    .as_str()
                    .is_some_and(|d| d.trim().eq_ignore_ascii_case(n))
            }) {
                Some(i) => pool.remove(i),
                None => serde_json::json!({ "locationType": "Default", "displayName": n }),
            }
        })
        .collect();
    ev["location"] = serde_json::json!(names.join("; "));
    ev["meetingLocations"] = serde_json::Value::Array(places);
}

/// An event's start as the middle tier's `fetchEventContract` takes it
/// (UTC with milliseconds, as Teams sends it): from Graph's UTC start (seven
/// fraction digits or none), or an all-day event's floating local midnight
/// (no offset, as `parse_events` keeps it) in your zone.
fn mt_start(start: &str) -> Result<String> {
    let t = event_instant(start).with_context(|| format!("Not a time: {start}"))?;
    Ok(crate::clock::iso_ms(t))
}

/// An event time as `parse_events` and `parse_mt_events` keep it: a UTC
/// instant, or an all-day event's floating local midnight (no offset) read
/// in your zone, as Teams draws the day.
pub fn event_instant(t: &str) -> Option<jiff::Timestamp> {
    t.parse::<jiff::Timestamp>()
        .ok()
        .or_else(|| crate::clock::parse_instant(t))
        .or_else(|| {
            crate::clock::parse_naive(t, "%Y-%m-%dT%H:%M:%S%.f")
                .or_else(|| crate::clock::parse_naive(t, "%Y-%m-%dT%H:%M:%S"))
                .and_then(crate::clock::local_earliest)
                .map(|z| z.timestamp())
        })
}

/// The form with its start moved to `date_of`'s date (an ISO time), at
/// the same wall-clock time in the form's zone (its eventTimeZone, else
/// the system's: across a DST change too), and its end the same length
/// after; unchanged when either doesn't read.
fn on_date_of(form: &MeetingForm, date_of: &str) -> MeetingForm {
    let mut f = form.clone();
    let (Ok(start), Ok(end), Some(day)) = (
        crate::clock::parse_rfc3339(&form.start),
        crate::clock::parse_rfc3339(&form.end),
        crate::clock::parse_instant(date_of),
    ) else {
        return f;
    };
    let Some((s, e)) = on_series_day(&start, &end, day, &form_zone(form)) else {
        return f;
    };
    f.start = crate::clock::rfc3339_in(&s);
    f.end = crate::clock::rfc3339_in(&e);
    f
}

/// A team event's kind as the middle tier names it (Graph's `type`).
fn team_event_kind(event_type: &str) -> &'static str {
    match event_type {
        "occurrence" => "Occurrence",
        "exception" => "Exception",
        "seriesMaster" => "RecurringMaster",
        _ => "Single",
    }
}

/// Which events a cancel takes, as Outlook's `CancelCalendarEvent` names
/// them (`EventScope`, captured on winpc 2026-11-23): 1 this event (of a
/// series, or one that doesn't repeat), 2 this and all following events, 3
/// all events in the series (sent with the series master's id).
fn cancel_scope(scope: &str) -> u8 {
    match scope {
        "following" => 2,
        "series" => 3,
        _ => 1,
    }
}

/// Cancel an event you organise as Teams' card ("Cancel ▾ This event /
/// This and all following events / All events in the series", then "Send")
/// and its event page's "Cancel meeting" do (Outlook's hosted calendar,
/// captured on winpc 2026-11-23): `CancelCalendarEvent` on the event (the
/// series master for all events) with its `EventScope` and the optional
/// message as HTML `Notes`. Exchange removes the events and sends the
/// attendees "Canceled: <subject>" with the message.
pub async fn cancel_event(ev: &serde_json::Value, scope: &str, note: &str) -> Result<()> {
    let s = |k: &str| {
        ev.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let id = if scope == "series" && !s("series_master_id").is_empty() {
        s("series_master_id")
    } else {
        s("id")
    };
    let tz = mailbox_time_zone().await;
    let body = cancel_event_request(&ews_id(event_path_id(&id)?), scope, note, &tz);
    let v = owa_action("CancelCalendarEvent", &body).await?;
    owa_confirmed(&v, "cancel the event")
}

/// The `CancelCalendarEvent` request for [`cancel_event`]. The message goes
/// as Outlook's editor writes it: a `<div>` a line.
fn cancel_event_request(ews: &str, scope: &str, note: &str, tz: &str) -> serde_json::Value {
    let mut body = serde_json::json!({
        "__type": "CancelCalendarEventRequest:#Exchange",
        "EventId": { "__type": "ItemId:#Exchange", "Id": ews },
        "EventScope": cancel_scope(scope),
        "ClientSupportsIrm": true,
    });
    let note = note.trim();
    if !note.is_empty() {
        let html: String = note
            .lines()
            .map(|l| {
                if l.trim().is_empty() {
                    "<div><br></div>".to_string()
                } else {
                    format!("<div>{}</div>", super::chat::html_escape(l))
                }
            })
            .collect();
        body["Notes"] = serde_json::json!({ "__type": "BodyContentType:#Exchange", "BodyType": "HTML", "Value": html });
    }
    serde_json::json!({
        "__type": "CancelCalendarEventJsonRequest:#Exchange",
        "Header": {
            "__type": "JsonRequestHeaders:#Exchange",
            "RequestServerVersion": "V2018_01_08",
            "TimeZoneContext": { "__type": "TimeZoneContext:#Exchange", "TimeZoneDefinition": { "__type": "TimeZoneDefinitionType:#Exchange", "Id": tz } }
        },
        "Body": body,
    })
}

/// The private parsers of calendar replies (the middle tier, Outlook's
/// OWS/EWS JSON and Graph), reachable for the fuzzers in `fuzz/` only
/// (the `fuzzing` feature; never in a normal build).
#[cfg(feature = "fuzzing")]
#[cfg_attr(ost_coverage, coverage(off))]
#[doc(hidden)]
pub mod fuzzing {
    use super::*;

    /// Every calendar reply parser on one JSON value.
    pub fn parse_replies(v: &serde_json::Value) {
        let _ = parse_mt_events(v);
        let _ = parse_schedule_items(v);
        let _ = parse_events(v);
        let _ = parse_meeting_links(v);
        let _ = unified_group_calendars(v);
        let _ = ews_recurrence(v);
    }

    /// The id and link helpers on one string.
    pub fn parse_ids(s: &str) {
        let _ = rest_folder_id(&ews_id(s));
        let _ = same_id(s, s);
        let _ = event_path_id(s);
        let _ = event_path_in(s, s);
        let _ = meeting_thread_of(s);
        let _ = personal_mri(s);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    #[test]
    fn a_meetings_chat_thread_comes_from_its_teams_properties() {
        use serde_json::json;
        let with = |cid: &str| {
            let props = json!({ "cid": cid, "private": true, "type": 0 }).to_string();
            json!({ "singleValueExtendedProperties": [{ "id": "p", "value": props }] })
        };
        assert_eq!(
            super::teams_thread(&with("19:meeting_MmRm@thread.v2")),
            "19:meeting_MmRm@thread.v2"
        );
        assert_eq!(
            super::teams_thread(&with("19:chan@thread.tacv2")),
            "19:chan@thread.tacv2"
        );
        for bad in [
            "",
            "8:orgid:x",
            "19:x@thread.v2/y",
            "19:x@example.com",
            "19:a b@thread.v2",
        ] {
            assert_eq!(super::teams_thread(&with(bad)), "", "{bad}");
        }
        assert_eq!(super::teams_thread(&json!({})), "");
        assert_eq!(
            super::teams_thread(
                &json!({ "singleValueExtendedProperties": [{ "id": "p", "value": "not json" }] })
            ),
            ""
        );
    }

    #[test]
    fn an_events_people_are_its_organizer_and_attendees() {
        use serde_json::json;
        let v = json!({ "subject": "s", "body": { "content": "x@y.example" },
            "organizer": { "emailAddress": { "address": "ost-test6@scnetsolutions.com" } },
            "attendees": [{ "emailAddress": { "address": "ost-test5@scnetsolutions.com" } }] });
        assert_eq!(
            super::event_people_of(&v),
            json!({ "organizer": v["organizer"], "attendees": v["attendees"] })
        );
        assert_eq!(
            super::event_people_of(&json!({})),
            json!({ "organizer": null, "attendees": null })
        );
        // A personal event: its organizer is organizerAddress.
        let personal = json!({ "organizerAddress": "someone@outlook.example", "attendees": [{ "address": "ost-test2@scnetsolutions.com" }] });
        assert_eq!(
            super::event_people_of(&personal)["organizer"],
            json!({ "address": "someone@outlook.example" })
        );
    }

    #[test]
    fn an_ical_lookup_that_finds_no_event_is_an_error() {
        use serde_json::json;
        assert!(super::people_found(&json!({ "value": [] })).is_err());
        assert!(super::people_found(&json!({})).is_err());
        let one = json!({ "value": [{ "organizer": { "emailAddress": { "address": "ost-test6@scnetsolutions.com" } } }] });
        assert_eq!(
            super::people_found(&one).unwrap().as_array().unwrap().len(),
            1
        );
        assert_eq!(
            super::graph_relative("https://graph.microsoft.com/v1.0/groups/g/members?$skiptoken=x")
                .unwrap(),
            "/groups/g/members?$skiptoken=x"
        );
        assert!(super::graph_relative("https://evil.example/v1.0/x").is_err());
    }

    #[test]
    fn a_teams_members_are_their_mail_or_sign_in_name() {
        use serde_json::json;
        let v = json!({ "value": [{ "mail": "ost-test2@scnetsolutions.com" },
            { "mail": null, "userPrincipalName": "guest_x#EXT#@scnet.example" }, { "mail": null }] });
        assert_eq!(
            super::team_members_of(&v),
            json!([{ "address": "ost-test2@scnetsolutions.com" },
            { "address": "guest_x#EXT#@scnet.example" }, { "address": "unknown@invalid" }])
        );
    }

    #[test]
    fn the_week_comes_from_outlooks_user_options() {
        // OST Test 2 with "Show the first day of the week as" Monday, work
        // days Sunday, Monday, Wednesday and Friday, 8 AM to 5 PM and week
        // numbers on (the hosted calendar's startupdata, 2026-12-09).
        let config = serde_json::json!({"UserOptions": {"WeekStartDay": 1, "ShowWeekNumbers": true, "FirstWeekOfYear": 0,
            "WorkingHours": {"WorkHoursStartTimeInMinutes": 480, "WorkHoursEndTimeInMinutes": 1020, "WorkDays": 43,
                "WorkingHoursTimeZoneId": "Pacific Standard Time"}}});
        let w = super::week_options(&config, &serde_json::Value::Null, None);
        assert_eq!(
            w,
            serde_json::json!({"weekStart": 1, "workDays": [0, 1, 3, 5], "workStart": 480, "workEnd": 1020,
            "weekNumbers": true, "firstWeekOfYear": 0, "weather": {"enabled": false, "unit": 0, "locations": []}})
        );
    }

    #[test]
    fn local_times_with_offsets_become_utc() {
        assert_eq!(
            super::offset_to_utc("2026-11-17T15:00:00-08:00").unwrap(),
            "2026-11-17T23:00:00"
        );
        assert_eq!(
            super::offset_to_utc("2026-12-31T20:30:00-05:00").unwrap(),
            "2027-01-01T01:30:00"
        );
        assert_eq!(
            super::offset_to_utc("2026-03-01T01:00:00+05:30").unwrap(),
            "2026-02-28T19:30:00"
        );
        assert_eq!(
            super::offset_to_utc("2024-03-01T00:15:00+01:00").unwrap(),
            "2024-02-29T23:15:00"
        );
        assert_eq!(
            super::offset_to_utc("2026-11-17T15:00:00.000Z").unwrap(),
            "2026-11-17T15:00:00"
        );
        assert!(super::offset_to_utc("soon").is_err());
    }

    #[test]
    fn a_new_event_for_another_calendar_goes_as_graphs() {
        let form: super::MeetingForm = serde_json::from_value(serde_json::json!({"calendarId": "CAL2", "subject": "Plan",
            "start": "2026-12-10T09:00:00-08:00", "end": "2026-12-10T09:30:00-08:00", "online": true, "showAs": "WorkingElsewhere",
            "attendees": [{"address": "ost-test3@scnetsolutions.com", "name": "OST Test 3", "type": "Optional"}],
            "recurrence": {"pattern": {"patternType": 2, "weekly": {"interval": 1, "daysOfTheWeek": [1, 3]}}, "range": {"startDate": "2026-12-10T00:00:00-08:00"}}})).unwrap();
        let b = super::graph_event_from_form(&form, "PacificSt").unwrap();
        assert_eq!(
            b["start"],
            serde_json::json!({"dateTime": "2026-12-10T09:00:00", "timeZone": "Pacific Standard Time"})
        );
        assert_eq!(b["showAs"], "workingElsewhere");
        assert_eq!(b["attendees"][0]["type"], "optional");
        assert_eq!(b["onlineMeetingProvider"], "teamsForBusiness");
        assert_eq!(
            b["recurrence"]["pattern"],
            serde_json::json!({"type": "weekly", "interval": 1, "daysOfWeek": ["monday", "wednesday"]})
        );
        assert_eq!(
            b["recurrence"]["range"],
            serde_json::json!({"type": "noEnd", "startDate": "2026-12-10", "recurrenceTimeZone": "Pacific Standard Time"})
        );
        assert!(
            b.get("categories").is_none()
                && b.get("sensitivity").is_none()
                && b.get("isReminderOn").is_none()
        );
        // A daily repeat to a date, as the form sends it.
        let daily: super::MeetingForm = serde_json::from_value(serde_json::json!({"calendarId": "CAL2", "subject": "Daily",
            "start": "2026-12-10T09:00:00-08:00", "end": "2026-12-10T09:30:00-08:00",
            "recurrence": {"pattern": {"patternType": 1, "daily": {"interval": 2}}, "range": {"startDate": "2026-12-10T00:00:00-08:00", "endDate": "2026-12-31T00:00:00-08:00"}}})).unwrap();
        let d = super::graph_event_from_form(&daily, "PacificSt").unwrap();
        assert_eq!(
            d["recurrence"],
            serde_json::json!({"pattern": {"type": "daily", "interval": 2},
            "range": {"type": "endDate", "startDate": "2026-12-10", "endDate": "2026-12-31", "recurrenceTimeZone": "Pacific Standard Time"}})
        );
        let form: super::MeetingForm = serde_json::from_value(serde_json::json!({"calendarId": "CAL2", "subject": "Plan",
            "start": "2026-12-10T09:00:00-08:00", "end": "2026-12-10T09:30:00-08:00", "reminder": -1, "isPrivate": true, "categories": ["Red category"]})).unwrap();
        let b = super::graph_event_from_form(&form, "PacificSt").unwrap();
        assert_eq!(b["categories"], serde_json::json!(["Red category"]));
        assert_eq!(b["sensitivity"], "private");
        assert_eq!(b["isReminderOn"], false);
        assert!(b.get("reminderMinutesBeforeStart").is_none());
    }

    #[test]
    fn set_out_of_office_is_teams_time_off() {
        let b = super::time_off_body(
            "me@x.com",
            "2026-12-11T00:00:00.000-08:00",
            "2026-12-12T00:00:00.000-08:00",
            "Pacific Standard Time",
            " Away ",
        )
        .unwrap();
        let seg = &b[0]["variables"]["input"]["updateDetails"]["segment"];
        assert_eq!(
            b[0]["operationName"],
            "UpdateFlexibleWorkingHoursLocationForEmployee"
        );
        assert_eq!(seg["id"], "");
        assert_eq!(seg["workLocationType"], "TimeOff");
        assert_eq!(seg["isAllDay"], true);
        assert_eq!(seg["subject"], "Away");
        assert_eq!(
            seg["start"],
            serde_json::json!({"dateTime": "2026-12-11T00:00:00.000-08:00", "timeZone": {"name": "Pacific Standard Time"}})
        );
        assert!(
            super::time_off_body(
                "me@x.com",
                "soon",
                "2026-12-12T00:00:00.000-08:00",
                "Pacific Standard Time",
                ""
            )
            .is_err()
        );
    }

    #[test]
    fn colleagues_in_the_office_are_read() {
        let c = serde_json::json!({"data": {"listCollaborators": {"collaborators": [
            {"mailboxId": "OID:1", "primarySmtpAddress": "ost-test1@x.com"}, {"mailboxId": "OID:3", "primarySmtpAddress": "ost-test3@x.com"}, {"mailboxId": "OID:4"}]}}});
        assert_eq!(
            super::collaborator_addresses(&c),
            ["ost-test1@x.com", "ost-test3@x.com"]
        );
        let s = serde_json::json!([{"data": {"getSchedule": {"schedules": [
            {"scheduleId": "ost-test1@x.com", "flexibleWorkingHours": [{"workLocationType": "Remote"}]},
            {"scheduleId": "ost-test3@x.com", "flexibleWorkingHours": [{"workLocationType": "Office"}]},
            {"scheduleId": "ost-test4@x.com", "flexibleWorkingHours": null}]}}}]);
        assert_eq!(super::in_office(&s), ["ost-test3@x.com"]);
        assert!(super::in_office(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn the_work_plan_and_weather_answers_are_read() {
        // Shapes from Teams on the web (OST Test 2, 2026-12-09).
        let v = serde_json::json!([{"data": {"flexibleWorkingHoursView": {"segments": [{"id": "S1", "workLocationType": "Office",
            "start": {"dateTime": "2026-12-10T08:00:00-08:00", "timeZone": {"name": "Pacific Standard Time"}},
            "end": {"dateTime": "2026-12-10T17:00:00-08:00", "timeZone": {"name": "Pacific Standard Time"}},
            "occurrenceDetails": {"seriesId": "SID", "seriesMasterId": "MID"}, "workLocationDetails": null}]}}}]);
        let s = super::work_plan_segments(&v);
        assert_eq!(s[0]["type"], "Office");
        assert_eq!(s[0]["start"], "2026-12-10T08:00:00-08:00");
        assert_eq!(s[0]["timeZone"], "Pacific Standard Time");
        assert_eq!(
            (s[0]["seriesId"].as_str(), s[0]["seriesMasterId"].as_str()),
            (Some("SID"), Some("MID"))
        );
        let w = serde_json::json!({"WeatherLocations": [{"Id": {"Name": "Seattle"}, "Conditions": {"temp": 50.0, "cap": "Cloudy", "icon": 32.0},
            "MultidayForecast": {"days": [{"tempHi": 56.0, "tempLo": 40.0, "cap": "Rain", "precip": 91.0, "valid": "2026-12-10T00:00:00-08:00", "icon": "23"}]}}]});
        let r = super::weather_summary(&w, "F");
        assert_eq!(r["now"]["cap"], "Cloudy");
        assert_eq!(r["days"][0]["date"], "2026-12-10");
        assert_eq!(
            (r["days"][0]["hi"].as_f64(), r["days"][0]["lo"].as_f64()),
            (Some(56.0), Some(40.0))
        );
        assert_eq!(r["place"], "Seattle");
    }

    #[test]
    fn the_recurring_plan_is_read_and_saved_a_day_at_a_time() {
        // Shapes from Teams on the web (OST Test 3, 2026-12-10).
        let v = serde_json::json!([{"data": {"flexibleWorkingHours": {"segments": [
            {"id": "W1", "workLocationType": "Unspecified",
             "start": {"dateTime": "2026-12-09T08:00:00-08:00", "timeZone": {"name": "Pacific Standard Time"}},
             "end": {"dateTime": "2026-12-09T17:00:00-08:00", "timeZone": {"name": "Pacific Standard Time"}},
             "recurrenceDetailsWH": {"recurrence": {"recurrencePattern": {"weeklyRecurrencePattern": {"interval": 1, "firstDayOfWeek": "Sunday", "daysOfWeek": ["Wednesday"]}}}}},
            {"id": "M1", "workLocationType": "Unspecified",
             "start": {"dateTime": "2026-12-14T08:00:00-08:00", "timeZone": {"name": "Pacific Standard Time"}},
             "end": {"dateTime": "2026-12-14T17:00:00-08:00", "timeZone": {"name": "Pacific Standard Time"}},
             "recurrenceDetailsWH": {"recurrence": {"recurrencePattern": {"weeklyRecurrencePattern": {"interval": 1, "firstDayOfWeek": "Sunday", "daysOfWeek": ["Monday"]}}}}},
            // (No weekday: not a recurring day.)
            {"id": "X", "workLocationType": "Office"}]}}}]);
        let r = super::recurring_segments(&v);
        assert_eq!(r.as_array().map(Vec::len), Some(2));
        assert_eq!(
            (r[0]["id"].as_str(), r[0]["day"].as_str()),
            (Some("W1"), Some("Wednesday"))
        );
        assert_eq!(r[1]["timeZone"], "Pacific Standard Time");
        // Every day unset: the day button asks which days you go in.
        assert!(super::plan_needs_setup(&r));
        let mut set = r.clone();
        set[1]["type"] = "Remote".into();
        assert!(!super::plan_needs_setup(&set));
        assert!(!super::plan_needs_setup(&serde_json::json!([])));
        // The day's segment with its new location, as Set plan sends it.
        let b = super::recurring_update_body("me@x.com", &r[0], "Office").unwrap();
        let seg = &b[0]["variables"]["input"]["updateDetails"]["segment"];
        assert_eq!(b[0]["operationName"], "UpdateFlexibleWorkingHours");
        assert_eq!(b[0]["variables"]["input"]["mailboxId"], "me@x.com");
        assert_eq!(
            (seg["id"].as_str(), seg["workLocationType"].as_str()),
            (Some("W1"), Some("Office"))
        );
        assert_eq!(seg["start"]["dateTime"], "2026-12-09T08:00:00-08:00");
        assert_eq!(
            seg["recurrenceDetailsWH"]["recurrence"]["recurrencePattern"]["weeklyRecurrencePattern"],
            serde_json::json!({"firstDayOfWeek": "Sunday", "daysOfWeek": ["Wednesday"], "interval": 1})
        );
        assert_eq!(
            seg["recurrenceDetailsWH"]["timeZone"]["name"],
            "Pacific Standard Time"
        );
        assert!(seg["workLocationDetails"].is_null());
        assert!(super::recurring_update_body("me@x.com", &r[0], "Moon").is_err());
        assert!(
            super::recurring_update_body("me@x.com", &serde_json::json!({"id": "A"}), "Office")
                .is_err()
        );
    }

    #[test]
    fn todays_office_is_their_presence_confirmed_first() {
        let people = [
            serde_json::json!({"address": "a@x.com", "name": "A", "mri": "8:orgid:a"}),
            serde_json::json!({"address": "b@x.com", "name": "B", "mri": "8:orgid:b"}),
            serde_json::json!({"address": "c@x.com", "name": "C", "mri": "8:orgid:c"}),
            serde_json::json!({"address": "d@x.com", "name": "D", "mri": ""}),
        ];
        let pres = |mri: &str, loc: &str, src: &str| super::super::presence::UserPresence {
            mri: mri.into(),
            work_location: loc.into(),
            work_location_source: src.into(),
            ..Default::default()
        };
        let got = super::in_office_now(
            &people,
            &[
                pres("8:orgid:a", "Office", "ScheduledLocation"),
                pres("8:orgid:B", "Office", "ForcedLocation"),
                pres("8:orgid:c", "Remote", "ForcedLocation"),
            ],
        );
        let names: Vec<_> = got
            .iter()
            .map(|v| (v["name"].as_str(), v["confirmed"].as_bool()))
            .collect();
        assert_eq!(names, [(Some("B"), Some(true)), (Some("A"), Some(false))]);
    }

    #[test]
    fn addresses_go_into_a_graph_path_encoded() {
        assert_eq!(super::path_segment("a.b-c_d@x.com"), "a.b-c_d@x.com");
        assert_eq!(super::path_segment("d.o'brien@x.com"), "d.o%27brien@x.com");
        assert_eq!(super::path_segment("alice+ext@x.com"), "alice%2Bext@x.com");
        assert_eq!(super::path_segment("a/b?c"), "a%2Fb%3Fc");
    }

    #[test]
    fn colleagues_in_the_office_get_their_names_and_ids() {
        let addrs = ["ost-test3@x.com".to_string(), "gone@x.com".to_string()];
        let users = [
            Some(serde_json::json!({"id": "0c1", "displayName": "OST Test 3"})),
            None,
        ];
        let p = super::people_of(&addrs, &users);
        assert_eq!(
            p,
            [
                serde_json::json!({"address": "ost-test3@x.com", "name": "OST Test 3", "mri": "8:orgid:0c1"}),
                serde_json::json!({"address": "gone@x.com", "name": "gone@x.com", "mri": ""}),
            ]
        );
    }

    #[test]
    fn without_outlook_the_week_is_graphs_working_hours_from_sunday() {
        let graph = serde_json::json!({"daysOfWeek": ["tuesday", "Saturday", "wednesday", "thursday", "friday"],
            "startTime": "09:30:00.0000000", "endTime": "18:00:00.0000000"});
        let w = super::week_options(&serde_json::Value::Null, &graph, None);
        assert_eq!(
            w,
            serde_json::json!({"weekStart": 0, "workDays": [2, 3, 4, 5, 6], "workStart": 570, "workEnd": 1080,
            "weekNumbers": false, "firstWeekOfYear": 0, "weather": {"enabled": false, "unit": 0, "locations": []}})
        );
        // Nothing at all: Outlook's defaults.
        let w = super::week_options(&serde_json::Value::Null, &serde_json::Value::Null, None);
        assert_eq!(w["workDays"], serde_json::json!([1, 2, 3, 4, 5]));
        assert_eq!(
            (w["workStart"].as_u64(), w["workEnd"].as_u64()),
            (Some(480), Some(1020))
        );
        // An end before the start runs to midnight.
        let bad = serde_json::json!({"UserOptions": {"WorkingHours": {"WorkHoursStartTimeInMinutes": 600, "WorkHoursEndTimeInMinutes": 300, "WorkDays": 0}}});
        let w = super::week_options(&bad, &serde_json::Value::Null, None);
        assert_eq!(
            (w["workStart"].as_u64(), w["workEnd"].as_u64()),
            (Some(600), Some(1440))
        );
        assert_eq!(w["workDays"], serde_json::json!([1, 2, 3, 4, 5]));
    }

    #[test]
    fn personal_event_settings_map_onto_the_middle_tier() {
        let cur = serde_json::json!({"objectId": "AQMk1", "subject": "S", "isReminderSet": true, "showAs": "Busy", "skypeTeamsDataObject": {"cid": "19:meeting_x@thread.v2"}});
        let patch = serde_json::json!({"isReminderOn": false, "sensitivity": "private", "showAs": "tentative"});
        let b = super::personal_patch_body(&cur, patch.as_object().unwrap());
        let e = &b["updatedCalendarEvent"];
        assert_eq!(e["isReminderSet"], false);
        assert_eq!(e["isPrivate"], true);
        assert_eq!(e["showAs"], "Tentative");
        assert_eq!(e["subject"], "S");
        let ev = super::parse_mt_events(&serde_json::json!({"value": [cur]}));
        assert_eq!(ev[0].chat_id, "19:meeting_x@thread.v2");
        assert_eq!(ev[0].sensitivity, "normal");
        let private = super::parse_mt_events(&serde_json::json!({"value": [{"isPrivate": true}]}));
        assert_eq!(private[0].sensitivity, "private");
    }

    #[test]
    fn personal_series_edits_stay_on_the_series_date() {
        let form = super::MeetingForm {
            start: "2026-12-10T09:30:00-08:00".into(),
            end: "2026-12-10T10:15:00-08:00".into(),
            scope: "series".into(),
            time_zone: "PacificSt".into(),
            ..Default::default()
        };
        let master = serde_json::json!({"startTime": "2026-12-03T17:00:00+00:00"});
        let f = super::on_series_date(&form, &master).unwrap();
        assert_eq!(f.start, "2026-12-03T09:30:00-08:00");
        assert_eq!(f.end, "2026-12-03T10:15:00-08:00");
    }

    #[test]
    fn personal_event_page_from_the_middle_tier() {
        // Teams free's event (OST Personal 1, 2026-11-28), its page fields.
        let v = serde_json::json!({"objectId": "AQMk1", "bodyContent": "<p>Join</p>", "isReminderSet": true,
            "reminderMinutesBeforeStart": 15, "isResponseRequested": true, "teamsVtcConferenceId": "933",
            "attendees": [{"type": "Organizer", "name": "OST Personal 1", "mri": "8:live:.cid.1"},
                          {"type": "Required", "name": "OST Personal 2", "address": "p2@outlook.com", "response": "Accepted"}]});
        let d = super::personal_detail_json("AQMk1", &v);
        assert_eq!(d["body_html"], "<p>Join</p>");
        // An external organizer's crafted body (H-04): nothing that loads.
        let crafted = serde_json::json!({"objectId": "AQMk1", "bodyContent":
            "<html><head><style>p{}</style></head><body><p onmouseover=\"x\">Hi<img src=\"https://e.example/p\" alt=\"logo\"></p></body></html>"});
        assert_eq!(
            super::personal_detail_json("AQMk1", &crafted)["body_html"],
            "<p>Hilogo</p>"
        );
        assert_eq!(d["reminder"], 15);
        assert_eq!(d["attendees"].as_array().unwrap().len(), 1);
        assert_eq!(d["attendees"][0]["response"], "accepted");
        // Saving keeps the event's ids and links, and its details unless
        // they were edited.
        let form = super::MeetingForm {
            subject: "Renamed".into(),
            start: "2026-11-27T22:30:00-08:00".into(),
            end: "2026-11-27T23:00:00-08:00".into(),
            time_zone: "PacificSt".into(),
            ..Default::default()
        };
        let cur = serde_json::json!({"objectId": "AQMk1", "iCalUID": "040", "bodyContent": "<p>Join</p>",
            "schedulingServiceUpdateUrl": "https://api.scheduler.teams.microsoft.com/teamsforlife/933",
            "isReminderSet": false, "isPrivate": true,
            "attendees": [{"type": "Organizer", "name": "OST Personal 1"},
                          {"type": "Required", "name": "OST Personal 2", "address": "p2@outlook.com"}]});
        let me = super::Me {
            name: "OST Personal 1".into(),
            mail: "p1@outlook.com".into(),
            mri: "8:live:.cid.1".into(),
        };
        let b = super::personal_update_body(&form, &me, &cur).unwrap();
        let e = &b["updatedCalendarEvent"];
        assert_eq!(e["subject"], "Renamed");
        assert_eq!(e["objectId"], "AQMk1");
        assert_eq!(e["bodyContent"], "<p>Join</p>");
        assert_eq!(e["attendees"][0]["type"], "Organizer");
        assert!(e.get("clientOptimisticEventId").is_none());
        // Settings the form doesn't edit, and invitees it never loaded, stay.
        assert_eq!(e["isReminderSet"], false);
        assert_eq!(e["isPrivate"], true);
        let people = e["attendees"].as_array().unwrap();
        assert!(people.iter().any(|a| a["address"] == "p2@outlook.com"));
        // A series' type and repeat stay through a title edit.
        let mut series = cur.clone();
        series["eventType"] = "RecurringMaster".into();
        series["eventRecurrencePattern"] = serde_json::json!({"type": "Weekly", "interval": 1});
        series["eventRecurrenceRange"] = serde_json::json!({"type": "NoEnd"});
        let b = super::personal_update_body(&form, &me, &series).unwrap();
        assert_eq!(b["updatedCalendarEvent"]["eventType"], "RecurringMaster");
        assert_eq!(
            b["updatedCalendarEvent"]["eventRecurrencePattern"]["type"],
            "Weekly"
        );
        assert!(super::personal_detail_json("AQMk1", &series)["recurrence"].is_null());
        assert_eq!(super::personal_event_type("Occurrence"), "occurrence");
        // A form that holds the invitees decides: one removed stays removed.
        let mut loaded = form.clone();
        loaded.attendees = vec![super::FormAttendee {
            address: "p2@outlook.com".into(),
            name: "OST Personal 2".into(),
            ..Default::default()
        }];
        let b = super::personal_update_body(&loaded, &me, &cur).unwrap();
        assert_eq!(
            b["updatedCalendarEvent"]["attendees"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn personal_attendees_keep_teams_mris() {
        // The event pads a Teams contact's cid; the save sends it as Teams
        // wrote it at creation (2026-11-29).
        assert_eq!(
            super::personal_mri("8:live:.cid.0ca2738c364862c6"),
            "8:live:.cid.ca2738c364862c6"
        );
        assert_eq!(
            super::personal_mri("8:live:.cid.77ac230600c33285"),
            "8:live:.cid.77ac230600c33285"
        );
        assert_eq!(super::personal_mri("8:orgid:0abc"), "8:orgid:0abc");
        assert_eq!(super::personal_mri("8:live:.cid.000"), "8:live:.cid.0");
        let form = super::MeetingForm {
            subject: "S".into(),
            start: "2026-11-29T11:00:00-08:00".into(),
            end: "2026-11-29T11:30:00-08:00".into(),
            time_zone: "PacificSt".into(),
            ..Default::default()
        };
        let cur = serde_json::json!({"objectId": "AQMk1",
            "attendees": [{"status": {"response": "None"}, "mri": "8:live:.cid.0ca2738c364862c6", "role": "User"}]});
        let me = super::Me {
            name: "P1".into(),
            mail: "p1@outlook.com".into(),
            mri: "8:live:.cid.77ac230600c33285".into(),
        };
        let b = super::personal_update_body(&form, &me, &cur).unwrap();
        let people = b["updatedCalendarEvent"]["attendees"].as_array().unwrap();
        assert!(
            people
                .iter()
                .any(|a| a["mri"] == "8:live:.cid.ca2738c364862c6"),
            "{people:?}"
        );
    }

    #[test]
    fn personal_meeting_links_are_the_meet_now_chats() {
        // The thread of a link made in Teams for personal use's Meet app
        // (its `meeting` property as the web client wrote it, 2026-11-28).
        let meeting = serde_json::json!({"subject": "Meeting with OST Personal 1", "startTime": "2026-11-28T06:01:42.1211948Z",
            "meetingType": "MeetNow", "isCancelled": false, "meetingJoinUrl": "https://teams.live.com/meet/93194873289377?p=GLn4NHpXwgCCraKdCm"});
        let v = serde_json::json!({"threads": [
            {"id": "19:meeting_A@thread.v2", "properties": {"topic": "Planning", "createdat": "1795845702168", "meeting": meeting.to_string()}},
            {"id": "19:meeting_B@thread.v2", "properties": {"meeting": serde_json::json!({"meetingType": "Scheduled", "meetingJoinUrl": "https://teams.live.com/meet/1"}).to_string()}}
        ]});
        let l = super::parse_meeting_links(&v);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].title, "Planning");
        assert_eq!(
            l[0].join_url,
            "https://teams.live.com/meet/93194873289377?p=GLn4NHpXwgCCraKdCm"
        );
        assert_eq!(l[0].thread_id, "19:meeting_A@thread.v2");
        assert!(l[0].created.starts_with("2026-11-28T06:01:42"));
        // The service's answer is a bare array.
        let bare = serde_json::json!([{"id": "19:meeting_A@thread.v2", "properties": {"meeting": meeting.to_string()}}]);
        assert_eq!(super::parse_meeting_links(&bare).len(), 1);
    }

    #[test]
    fn a_created_event_is_read_from_the_middle_tiers_answer_or_graphs() {
        // The middle tier's create answers with the event (its value).
        let mt = serde_json::json!({"objectId": "AAMkMT1", "iCalUID": "040000008200E0", "subject": "OST TEST 768",
            "startTime": "2026-12-14T18:00:00+00:00", "endTime": "2026-12-14T18:30:00+00:00", "isOnlineMeeting": true,
            "skypeTeamsMeetingUrl": "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0",
            "isOrganizer": true, "myResponseType": "Organizer", "showAs": "Busy"});
        // The form's invitees go with it (the answer has none).
        let form: super::MeetingForm = serde_json::from_value(serde_json::json!({
            "subject": "OST TEST 768", "online": true,
            "attendees": [{"address": "ost-test3@example.com", "name": "OST Test 3", "type": "Required"}]}))
        .unwrap();
        let e = super::created_event(&mt, &form).unwrap();
        assert_eq!(
            (e.id.as_str(), e.subject.as_str(), e.start_utc.as_str()),
            ("AAMkMT1", "OST TEST 768", "2026-12-14T18:00:00Z")
        );
        assert_eq!(e.ical_uid, "040000008200E0");
        assert!(e.join_url.is_some() && e.is_organizer);
        assert_eq!(e.attendees.len(), 1);
        assert_eq!(
            (
                e.attendees[0].address.as_str(),
                e.attendees[0].kind.as_str(),
                e.attendees[0].response.as_str()
            ),
            ("ost-test3@example.com", "required", "none")
        );
        // Graph's answer reads the same way.
        let graph = serde_json::json!({"id": "AAMkGraph1", "iCalUId": "040000008200E1", "subject": "OST TEST 768 b",
            "start": {"dateTime": "2026-12-14T18:00:00.0000000", "timeZone": "UTC"},
            "end": {"dateTime": "2026-12-14T18:30:00.0000000", "timeZone": "UTC"}, "isOrganizer": true});
        let e = super::created_event(&graph, &form).unwrap();
        assert_eq!(
            (e.id.as_str(), e.ical_uid.as_str()),
            ("AAMkGraph1", "040000008200E1")
        );
        assert_eq!(e.start_utc, "2026-12-14T18:00:00Z");
        // A work account's answer with its immutable id: the copy takes it.
        let mut work = mt.clone();
        work["immutableId"] = serde_json::json!("AAkALgImm1");
        assert_eq!(super::created_event(&work, &form).unwrap().id, "AAkALgImm1");
        // A channel meeting: the team calendar's event, not shown before a
        // read brings your copy.
        let mut channel: super::MeetingForm = serde_json::from_value(serde_json::json!({
            "subject": "OST TEST 768 c", "online": true,
            "channel": {"teamId": "t1", "teamName": "T", "channelId": "19:c@thread.tacv2", "channelName": "General"}}))
        .unwrap();
        assert!(super::created_event(&mt, &channel).is_none());
        channel.channel = None;
        assert!(super::created_event(&mt, &channel).is_some());
        // A series: the answer is its master, the reads its occurrences.
        channel.recurrence =
            Some(serde_json::json!({"pattern": {"patternType": 1, "interval": 1}}));
        assert!(super::created_event(&mt, &channel).is_none());
        // Made in another of your calendars: its own reads show it.
        let mut other = form.clone();
        other.calendar_id = "AAMkCal2".into();
        assert!(super::created_event(&graph, &other).is_none());
        // Anything else (an empty answer): nothing to show.
        assert!(super::created_event(&serde_json::Value::Null, &form).is_none());
        assert!(super::created_event(&serde_json::json!({"value": []}), &form).is_none());
    }

    #[test]
    fn personal_calendar_events_from_the_middle_tier() {
        // Teams free's calendarView answer (OST Personal 2, 2026-11-28).
        let v = serde_json::json!({"value": [
            {"objectId": "AQMk1", "startTime": "2026-11-27T19:00:00+00:00", "endTime": "2026-11-27T19:30:00+00:00",
             "subject": "OST TEST 287 teams meeting", "location": "Microsoft Teams Meeting", "isOnlineMeeting": true,
             "myResponseType": "Organizer", "organizerName": "OST Personal 2", "showAs": "Busy", "isOrganizer": true,
             "isAppointment": true, "skypeTeamsMeetingUrl": "https://teams.live.com/meet/9335314708143?p=arSpdLQzqts8ae8uZL"},
            {"objectId": "AQMk2", "startTime": "2026-11-27T19:00:00+00:00", "endTime": "2026-11-27T19:30:00+00:00",
             "subject": "OST TEST 287 outlook event", "isOnlineMeeting": false, "myResponseType": "Organizer", "showAs": "Busy"}
        ]});
        let e = super::parse_mt_events(&v);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].start_utc, "2026-11-27T19:00:00Z");
        assert_eq!(
            e[0].join_url.as_deref(),
            Some("https://teams.live.com/meet/9335314708143?p=arSpdLQzqts8ae8uZL")
        );
        assert_eq!(e[0].show_as, "busy");
        assert_eq!(e[0].response, "organizer");
        assert!(e[0].is_online_meeting && e[0].is_organizer);
        assert!(e[1].join_url.is_none());
    }

    /// A personal account's RSVP as Teams for personal use sent it from
    /// OST Personal 2's card and page (2026-11-29, TASK-0397): by the
    /// event's objectId, no query, no attendance.
    #[test]
    fn personal_rsvp_is_teams_frees_request() {
        let id = "AQMkADAwATM3ZmYBLWJmNWEtYmEwMy0wMAItMDAKAEYAAAORant8PmE1T6pXkivweal5BwB-UWJoD2CoQqAHIxvQnqwuAAACAQ0AAAB-UWJoD2CoQqAHIxvQnqwuAAAAAZOprwAAAA==";
        let url = super::personal_respond_url("https://teams.live.com/api/mt", id).unwrap();
        assert_eq!(
            url.as_str(),
            format!("https://teams.live.com/api/mt/v2.0/me/calendars/events/{id}/respond")
        );
        for (answer, sent) in [
            ("Accept", "Accept"),
            ("Tentative", "TentativelyAccept"),
            ("Decline", "Decline"),
        ] {
            assert_eq!(
                super::personal_respond_body(answer, true, "").unwrap(),
                serde_json::json!({"responseType": sent, "sendResponse": true, "comment": ""})
            );
        }
        assert_eq!(
            super::personal_respond_body("Accept", false, "  see you \n").unwrap()["comment"],
            "see you"
        );
        // (Teams free's RSVP menu has no Follow.)
        assert!(super::personal_respond_body("Follow", true, "").is_err());
    }

    /// Remove from calendar names the event by its objectId from the card
    /// and by its iCalUID from the page (Teams for personal use,
    /// 2026-11-29, TASK-0397).
    #[test]
    fn personal_remove_from_calendar_addresses() {
        let base = "https://teams.live.com/api/mt";
        let object_id = "AQMkADAwATM3ZmYBLWJmNWEtYmEwMy0wMAItMDAKAEYAAAORant8PmE1T6pXkivweal5BwB-UWJoD2CoQqAHIxvQnqwuAAACAQ0AAAB-UWJoD2CoQqAHIxvQnqwuAAAAAZOpsgAAAA==";
        let ical = "040000008200e00074c5b7101a82e00800000000573d31237780dd0100000000000000001000000082fccbf5b94dab4ba5cf7d356efb88a4";
        for id in [object_id, ical] {
            assert_eq!(
                super::personal_event_url(base, id).unwrap().as_str(),
                format!("{base}/v2.0/me/calendars/events/{id}")
            );
        }
        // (An id stays one segment.)
        assert!(
            super::personal_event_url(base, "a/../b?c")
                .unwrap()
                .as_str()
                .ends_with("/events/a%2F..%2Fb%3Fc")
        );
    }

    /// Outlook's GetUserUnifiedGroups answer as it came for ost-test1
    /// (2026-11-27, ids shortened; one favourite added): favourites first,
    /// then the rest; one without a mailbox is left out, as Teams' hosted
    /// calendar does. Graph's memberOf has three unified groups; Outlook
    /// returns only OST Test Team, which is all Teams lists.
    #[test]
    fn groups_are_outlooks_unified_groups_as_teams_lists_them() {
        let request = super::user_unified_groups_request();
        assert_eq!(
            request["Body"]["RequestedGroupsSets"],
            serde_json::json!([
                {"FilterType": 1, "SortType": 4, "SortDirection": "Descending"},
                {"FilterType": 2, "SortType": 4, "SortDirection": "Descending"}
            ])
        );
        assert_eq!(
            request["__type"],
            "GetUserUnifiedGroupsJsonRequest:#Exchange"
        );
        let group = |id: &str, name: &str, smtp: &str, mailbox: &str| {
            serde_json::json!({"IsFavorite": false, "ExternalDirectoryObjectId": id, "SmtpAddress": smtp, "MailboxGuid": mailbox,
                               "DisplayName": name, "AccessType": 1, "ExpiryStatus": 3})
        };
        let answer = serde_json::json!({"Body": {"__type": "GetUserUnifiedGroupsResponseMessage:#Exchange", "GroupsSets": [
            {"FilterType": 1, "Groups": [group("f1", "Favourite group", "fav@x.com", "m0")]},
            {"FilterType": 2, "TotalGroups": 3, "Groups": [
                group("1fac3ae3", "OST Test Team", "OSTTestTeam@x.com", "367bd8fc"),
                group("f1", "Favourite group", "fav@x.com", "m0"),
                group("nobox", "No mailbox", "nobox@x.com", "")
            ]}
        ], "ResponseCode": "NoError", "ResponseClass": "Success"}});
        let got = super::unified_group_calendars(&answer);
        let rows: Vec<_> = got
            .iter()
            .map(|c| {
                (
                    c.id.as_str(),
                    c.name.as_str(),
                    c.section_kind.as_str(),
                    c.group_id.as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("group:f1", "Favourite group", "groups", "groups"),
                ("group:1fac3ae3", "OST Test Team", "groups", "groups")
            ]
        );
        assert!(super::unified_group_calendars(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn calendar_groups_and_arrange_by_name_are_teams() {
        // GetCalendarFoldersV2 as Teams on the web read it (OST Test 2,
        // 2026-12-09), trimmed.
        let owa = serde_json::json!({"CalendarGroups": [
            {"ItemId": {"Id": "G/2+", "ChangeKey": "K2"}, "GroupId": "g2", "GroupName": "OST cal group G", "GroupType": 3, "DisplayOrder": "8F"},
            {"ItemId": {"Id": "G1", "ChangeKey": "K1"}, "GroupId": "g1", "GroupName": "My Calendars", "GroupType": 0, "DisplayOrder": "7F"},
            {"ItemId": {"Id": "G3", "ChangeKey": "K3"}, "GroupId": "g3", "GroupName": "Team: OST Test 2", "GroupType": 4, "DisplayOrder": "9F"}]});
        let g = super::calendar_groups_from(&owa);
        assert_eq!(
            g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(),
            ["My Calendars", "OST cal group G", "Team: OST Test 2"]
        );
        assert_eq!(
            (
                g[1].item_id.as_str(),
                g[1].change_key.as_str(),
                g[1].kind.as_str()
            ),
            ("G/2+", "K2", "custom")
        );
        assert_eq!(g[2].kind, "team");
        // Arrange by name, as Teams moved My calendars (captured): Birthdays
        // to the front (next 7F), then OST cal second after Calendar
        // (7F, BF); United States holidays is then in place.
        let e = |i: &str, o: &str, n: &str| (i.to_string(), o.to_string(), n.to_string());
        let list = [
            e("cal", "7F", "Calendar"),
            e("us", "BF", "United States holidays"),
            e("bd", "DF", "Birthdays"),
            e("two", "EF", "OST cal second"),
        ];
        let mut answers = vec!["3F", "9F"].into_iter();
        let moves = super::arrange_moves(&list, |_, _, _| answers.next().map(str::to_string));
        assert_eq!(
            moves,
            [
                ("bd".to_string(), None, Some("7F".to_string())),
                (
                    "two".to_string(),
                    Some("7F".to_string()),
                    Some("BF".to_string())
                ),
            ]
        );
        // In order already: nothing to move.
        let sorted = [e("a", "1F", "Alpha"), e("b", "2F", "beta")];
        assert!(super::arrange_moves(&sorted, |_, _, _| None).is_empty());
        assert_eq!(
            super::reorder_body(Some("7F"), Some("BF")),
            serde_json::json!({"PreviousDisplayOrder": "7F", "NextDisplayOrder": "BF"})
        );
        assert_eq!(
            super::reorder_body(None, Some("x\"y")),
            serde_json::json!({})
        );
    }

    #[test]
    fn calendars_sit_in_outlooks_groups_as_teams_shows_them() {
        let graph = |id: &str, name: &str, owner: &str| super::CalendarInfo {
            id: id.into(),
            name: name.into(),
            section: "My calendars".into(),
            section_kind: "mine".into(),
            is_default: name == "Calendar",
            owner: owner.into(),
            ..Default::default()
        };
        let mine = vec![
            graph("AAMkAD-x_1=", "Calendar", "me@x.com"),
            graph("AAMkAD-x_2=", "Project", "me@x.com"),
            graph("AAMkAD-x_3=", "Holidays web", "me@x.com"),
            // Someone else's calendar you added: Outlook's linked entry.
            graph("AAMkAD-x_4=", "Ann", "ann@x.com"),
        ];
        let owa = serde_json::json!({ "CalendarGroups": [
            { "GroupId": "0006f0b7", "GroupName": "My Calendars", "GroupType": 0, "Calendars": [
                { "__type": "LocalCalendarEntry:#Exchange", "CalendarName": "Calendar", "IsDefaultCalendar": true,
                  "CalendarFolderId": { "Id": "AAMkAD/x+1=" }, "HexColor": 0, "HexColorString": "#000000" },
                { "__type": "LocalCalendarEntry:#Exchange", "CalendarName": "Project",
                  "CalendarFolderId": { "Id": "AAMkAD/x+2=" }, "HexColor": -564468, "HexColorString": "#f7630c" } ] },
            { "GroupId": "497aa60c", "GroupName": "Team: Bob", "GroupType": 4, "Calendars": [
                { "__type": "LinkedCalendarEntry:#Exchange", "CalendarName": "Bob", "OwnerEmailAddress": "Bob@x.com" } ] },
            { "GroupId": "0006f0b8", "GroupName": "Other Calendars", "GroupType": 1, "Calendars": [
                { "__type": "LocalCalendarEntry:#Exchange", "CalendarName": "Holidays web",
                  "CalendarFolderId": { "Id": "AAMkAD/x+3" }, "HexColor": 0 } ] },
            { "GroupId": "0006f0b9", "GroupName": "People's Calendars", "GroupType": 2, "Calendars": [
                { "__type": "LinkedCalendarEntry:#Exchange", "CalendarName": "Ann", "OwnerEmailAddress": "ann@x.com" } ] }
        ]});
        let out = super::calendars_in_groups(&mine, &owa, "me@x.com");
        let got: Vec<(String, String, String)> = out
            .iter()
            .map(|c| (c.id.clone(), c.section_kind.clone(), c.section.clone()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("AAMkAD-x_1=".into(), "mine".into(), "My Calendars".into()),
                ("AAMkAD-x_2=".into(), "mine".into(), "My Calendars".into()),
                (
                    "linked:bob@x.com".into(),
                    "custom".into(),
                    "Team: Bob".into()
                ),
                // (matched by folder id without its padding)
                (
                    "AAMkAD-x_3=".into(),
                    "other".into(),
                    "Other Calendars".into()
                ),
                (
                    "linked:ann@x.com".into(),
                    "people".into(),
                    "People's Calendars".into()
                ),
            ]
        );
        // Outlook's colour, or Graph's for an automatic one.
        assert_eq!(out[1].color, "#f7630c");
        assert_eq!(out[0].color, "");
        assert!(out[0].is_default);
    }

    #[test]
    fn a_persons_calendar_is_their_free_busy() {
        let v = serde_json::json!({ "value": [{ "scheduleId": "ann@x.com", "scheduleItems": [
            { "isPrivate": false, "status": "tentative", "start": { "dateTime": "2026-11-27T19:00:00.0000000", "timeZone": "UTC" },
              "end": { "dateTime": "2026-11-27T20:00:00.0000000", "timeZone": "UTC" } },
            { "isPrivate": true, "status": "busy", "subject": "Planning", "location": "Room 1",
              "start": { "dateTime": "2026-11-28T17:00:00.0000000", "timeZone": "UTC" },
              "end": { "dateTime": "2026-11-28T17:30:00.0000000", "timeZone": "UTC" } } ] }] });
        let e = super::parse_schedule_items(&v);
        assert_eq!(e.len(), 2);
        assert_eq!(
            (
                e[0].show_as.as_str(),
                e[0].subject.as_str(),
                e[0].start_utc.as_str()
            ),
            ("tentative", "", "2026-11-27T19:00:00Z")
        );
        assert!(e[0].free_busy);
        assert_eq!(
            (
                e[1].subject.as_str(),
                e[1].location.as_str(),
                e[1].sensitivity.as_str()
            ),
            ("Planning", "Room 1", "private")
        );
    }
    #[test]
    fn cancel_event_request_as_outlook_sends_it() {
        // This event, with a message (captured on winpc 2026-11-23).
        let r = super::cancel_event_request(
            "AAkBOQ=",
            "occurrence",
            "Sorry & bye\n\nnext week",
            "Pacific Standard Time",
        );
        assert_eq!(r["__type"], "CancelCalendarEventJsonRequest:#Exchange");
        assert_eq!(
            r["Header"]["TimeZoneContext"]["TimeZoneDefinition"]["Id"],
            "Pacific Standard Time"
        );
        assert_eq!(r["Body"]["EventId"]["Id"], "AAkBOQ=");
        assert_eq!(r["Body"]["EventScope"], 1);
        assert_eq!(r["Body"]["ClientSupportsIrm"], true);
        assert_eq!(r["Body"]["Notes"]["BodyType"], "HTML");
        assert_eq!(
            r["Body"]["Notes"]["Value"],
            "<div>Sorry &amp; bye</div><div><br></div><div>next week</div>"
        );
        // This and all following events; all events without a message.
        assert_eq!(
            super::cancel_event_request("x", "following", "", "UTC")["Body"]["EventScope"],
            2
        );
        let all = super::cancel_event_request("x", "series", "  ", "UTC");
        assert_eq!(all["Body"]["EventScope"], 3);
        assert!(all["Body"].get("Notes").is_none());
        // An event that doesn't repeat: this event.
        assert_eq!(
            super::cancel_event_request("x", "", "", "UTC")["Body"]["EventScope"],
            1
        );
    }

    #[test]
    fn a_room_removed_on_outlooks_page_comes_off_the_meeting() {
        // The organizer's meeting with OST Test Room (TASK-0863 AC #3).
        let cur = serde_json::json!({
            "subject": "Plan", "isAllDay": false, "showAs": "busy",
            "start": { "dateTime": "2026-12-18T10:00:00.0000000", "timeZone": "UTC" },
            "end": { "dateTime": "2026-12-18T10:30:00.0000000", "timeZone": "UTC" },
            "location": { "displayName": "OST Test Room" },
            "attendees": [
                { "type": "required", "emailAddress": { "address": "b@x.com", "name": "B" } },
                { "type": "resource", "emailAddress": { "address": "room@x.com", "name": "OST Test Room" } }
            ]
        });
        let mut form = super::MeetingForm {
            subject: "Plan".into(),
            start: "2026-12-18T10:00:00Z".into(),
            end: "2026-12-18T10:30:00Z".into(),
            show_as: "Busy".into(),
            location: "OST Test Room".into(),
            attendees: vec![super::FormAttendee {
                address: "b@x.com".into(),
                name: "B".into(),
                kind: "Required".into(),
                ..Default::default()
            }],
            rooms: Some(vec!["ROOM@x.com".into()]),
            ..Default::default()
        };
        // Kept: no resource change.
        let r = super::update_event_request("ID/1=", &cur, &form, "UTC").unwrap();
        assert!(r["Body"].get("RemovedResources").is_none());
        // Its chip removed: the place emptied and the room named as removed.
        form.rooms = Some(Vec::new());
        form.location = String::new();
        let r = super::update_event_request("ID/1=", &cur, &form, "UTC").unwrap();
        assert_eq!(
            r["Body"]["RemovedResources"],
            serde_json::json!([{ "Mailbox": { "Name": "OST Test Room", "EmailAddress": "room@x.com", "RoutingType": "SMTP" } }])
        );
        assert_eq!(r["Body"]["AddedResources"], serde_json::json!([]));
        let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
        let field = |f: &str| ups.iter().find(|u| u["Path"]["FieldURI"] == f).cloned();
        assert_eq!(
            field("Resources").unwrap()["Item"]["Resources"],
            serde_json::json!([])
        );
        // (Teams' own request, cal31: Locations emptied, no plain Location.)
        assert_eq!(
            field("Locations").unwrap()["Item"]["Locations"],
            serde_json::json!([])
        );
        assert!(field("Location").is_none());
        // The people stay as they were.
        assert!(field("RequiredAttendees").is_none());
        // A page that sends no rooms (None) touches none.
        form.rooms = None;
        let r = super::update_event_request("ID/1=", &cur, &form, "UTC").unwrap();
        assert!(r["Body"].get("RemovedResources").is_none());
    }

    #[test]
    fn update_event_sends_what_changed() {
        let cur = serde_json::json!({
            "subject": "Plan", "isAllDay": false, "showAs": "busy",
            "start": { "dateTime": "2026-11-26T22:00:00.0000000", "timeZone": "UTC" },
            "end": { "dateTime": "2026-11-26T22:30:00.0000000", "timeZone": "UTC" },
            "location": { "displayName": "" },
            "attendees": [{ "type": "required", "emailAddress": { "address": "b@x.com", "name": "B" } }]
        });
        let mut form = super::MeetingForm {
            subject: "Plan 2".into(),
            start: "2026-11-26T14:00:00-08:00".into(),
            end: "2026-11-26T14:30:00-08:00".into(),
            show_as: "Busy".into(),
            attendees: vec![super::FormAttendee {
                address: "b@x.com".into(),
                name: "B".into(),
                kind: "Required".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let r = super::update_event_request("ID/1=", &cur, &form, "Pacific Standard Time").unwrap();
        assert_eq!(
            r["Header"]["TimeZoneContext"]["TimeZoneDefinition"]["Id"],
            "Pacific Standard Time"
        );
        let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
        assert_eq!(ups.len(), 1, "{ups:?}");
        assert_eq!(ups[0]["Path"]["FieldURI"], "Subject");
        assert_eq!(ups[0]["Item"]["Subject"], "Plan 2");
        assert_eq!(r["Body"]["EventId"]["Id"], "ID/1=");
        assert!(r["Body"].get("AddedRequiredAttendees").is_none());
        // A new attendee and a later time.
        form.attendees.push(super::FormAttendee {
            address: "c@x.com".into(),
            name: "C".into(),
            kind: "Required".into(),
            ..Default::default()
        });
        form.start = "2026-11-26T15:00:00-08:00".into();
        form.end = "2026-11-26T15:30:00-08:00".into();
        let r = super::update_event_request("ID/1=", &cur, &form, "Pacific Standard Time").unwrap();
        let fields: Vec<&str> = r["Body"]["ItemChange"]["Updates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["Path"]["FieldURI"].as_str().unwrap())
            .collect();
        assert_eq!(
            fields,
            [
                "Subject",
                "Start",
                "End",
                "IsAllDayEvent",
                "OptionalAttendees",
                "RequiredAttendees"
            ]
        );
        let start = &r["Body"]["ItemChange"]["Updates"][1]["Item"]["Start"];
        assert_eq!(start, "2026-11-26T15:00:00.000-08:00");
        assert_eq!(
            r["Body"]["AddedRequiredAttendees"][0]["Mailbox"]["EmailAddress"],
            "c@x.com"
        );
        assert_eq!(
            r["Body"]["RemovedRequiredAttendees"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            r["Body"]["ItemChange"]["Updates"][5]["Item"]["RequiredAttendees"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn a_new_repeat_goes_to_the_series_as_outlook_sends_it() {
        // Teams' event page, Edit series, Tuesday + Thursday (captured
        // 2026-11-23): only the Recurrence, on the series master.
        let master = serde_json::json!({
            "subject": "Series", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
            "start": { "dateTime": "2026-11-24T23:00:00.0000000", "timeZone": "UTC" },
            "end": { "dateTime": "2026-11-24T23:30:00.0000000", "timeZone": "UTC" },
            "location": { "displayName": "" },
            "attendees": [{ "type": "required", "emailAddress": { "address": "b@x.com", "name": "B" } }]
        });
        // The form was opened on the 12/1 occurrence.
        let mut form = super::MeetingForm {
            subject: "Series".into(),
            start: "2026-12-01T15:00:00-08:00".into(),
            end: "2026-12-01T15:30:00-08:00".into(),
            show_as: "Busy".into(),
            attendees: vec![super::FormAttendee {
                address: "b@x.com".into(),
                name: "B".into(),
                kind: "Required".into(),
                ..Default::default()
            }],
            recurrence: Some(serde_json::json!({
                "pattern": { "patternType": 2, "weekly": { "interval": 1, "daysOfTheWeek": [4, 2] } },
                "range": { "startDate": "2026-11-24T00:00:00-08:00", "endDate": "2026-12-15T00:00:00-08:00" }
            })),
            recurrence_changed: true,
            ..Default::default()
        };
        let r =
            super::update_event_request("M/1=", &master, &form, "Pacific Standard Time").unwrap();
        let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
        assert_eq!(ups.len(), 1, "{ups:?}");
        assert_eq!(ups[0]["Path"]["FieldURI"], "Recurrence");
        let rec = &ups[0]["Item"]["Recurrence"];
        assert_eq!(rec["__type"], "RecurrenceType:#Exchange");
        assert_eq!(
            rec["RecurrencePattern"]["__type"],
            "WeeklyRecurrence:#Exchange"
        );
        assert_eq!(rec["RecurrencePattern"]["DaysOfWeek"], "Tuesday Thursday");
        assert_eq!(rec["RecurrencePattern"]["FirstDayOfWeek"], "Sunday");
        assert_eq!(rec["RecurrencePattern"]["Interval"], 1);
        assert_eq!(
            rec["RecurrenceRange"]["__type"],
            "EndDateRecurrence:#Exchange"
        );
        assert_eq!(rec["RecurrenceRange"]["StartDate"], "2026-11-24");
        assert_eq!(rec["RecurrenceRange"]["EndDate"], "2026-12-15");
        assert_eq!(r["Body"]["EventId"]["Id"], "M/1=");
        assert_eq!(r["Body"]["TargetAudience"], 0);
        // A later time of day moves the series, on its own start date.
        form.start = "2026-12-01T16:00:00-08:00".into();
        form.end = "2026-12-01T17:00:00-08:00".into();
        let r =
            super::update_event_request("M/1=", &master, &form, "Pacific Standard Time").unwrap();
        let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
        assert_eq!(ups[0]["Item"]["Start"], "2026-11-24T16:00:00.000-08:00");
        assert_eq!(ups[1]["Item"]["End"], "2026-11-24T17:00:00.000-08:00");
        // Unchanged repeat: no Recurrence.
        form.recurrence_changed = false;
        let r =
            super::update_event_request("M/1=", &master, &form, "Pacific Standard Time").unwrap();
        assert!(
            r["Body"]["ItemChange"]["Updates"]
                .as_array()
                .unwrap()
                .iter()
                .all(|u| u["Path"]["FieldURI"] != "Recurrence")
        );
        // Other repeats.
        let rec = |p: serde_json::Value, end: Option<&str>| {
            let mut range = serde_json::json!({ "startDate": "2026-11-24T00:00:00-08:00" });
            if let Some(e) = end {
                range["endDate"] = e.into();
            }
            super::ews_recurrence(&serde_json::json!({ "pattern": p, "range": range })).unwrap()
        };
        let d = rec(
            serde_json::json!({ "patternType": 1, "daily": { "interval": 2 } }),
            None,
        );
        assert_eq!(
            d["RecurrencePattern"]["__type"],
            "DailyRecurrence:#Exchange"
        );
        assert_eq!(d["RecurrencePattern"]["Interval"], 2);
        assert_eq!(d["RecurrenceRange"]["__type"], "NoEndRecurrence:#Exchange");
        // A date with a character across its tenth byte (TASK-0456).
        assert!(
            super::ews_recurrence(&serde_json::json!({
                "pattern": { "patternType": 1, "daily": { "interval": 2 } },
                "range": { "startDate": "2026-11-2é" },
            }))
            .is_none()
        );
        let m = rec(
            serde_json::json!({ "patternType": 3, "monthly": { "interval": 1, "dayOfMonth": 24 } }),
            Some("2027-03-01T00:00:00-08:00"),
        );
        assert_eq!(
            m["RecurrencePattern"]["__type"],
            "AbsoluteMonthlyRecurrence:#Exchange"
        );
        assert_eq!(m["RecurrencePattern"]["DayOfMonth"], 24);
        let y = rec(
            serde_json::json!({ "patternType": 5, "yearly": { "interval": 1, "month": 11, "dayOfMonth": 24 } }),
            None,
        );
        assert_eq!(y["RecurrencePattern"]["Month"], "November");
    }

    #[test]
    fn this_and_all_following_goes_to_the_occurrence_as_outlook_sends_it() {
        // Teams' event page, Edit ▸ This and all following events on the
        // 12/7 occurrence, 9:30 PM, Monday + Wednesday (captured
        // 2026-11-23): EventScope 2 on the occurrence, the new repeat from
        // its date.
        let occ = serde_json::json!({
            "subject": "Follow", "isAllDay": false, "showAs": "busy", "type": "occurrence", "seriesMasterId": "M",
            "start": { "dateTime": "2026-12-08T05:00:00.0000000", "timeZone": "UTC" },
            "end": { "dateTime": "2026-12-08T05:30:00.0000000", "timeZone": "UTC" },
            "location": { "displayName": "" },
            "attendees": [{ "type": "required", "emailAddress": { "address": "b@x.com", "name": "B" } }]
        });
        let mut form = super::MeetingForm {
            subject: "Follow B".into(),
            start: "2026-12-07T21:00:00-08:00".into(),
            end: "2026-12-07T21:30:00-08:00".into(),
            show_as: "Busy".into(),
            attendees: vec![super::FormAttendee {
                address: "b@x.com".into(),
                name: "B".into(),
                kind: "Required".into(),
                ..Default::default()
            }],
            scope: "following".into(),
            ..Default::default()
        };
        let r = super::update_event_request("O/1=", &occ, &form, "Pacific Standard Time").unwrap();
        assert_eq!(r["Body"]["EventScope"], 2);
        assert_eq!(r["Body"]["EventId"]["Id"], "O/1=");
        let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
        assert_eq!(ups.len(), 1, "{ups:?}");
        assert_eq!(ups[0]["Item"]["Subject"], "Follow B");
        // A new time and repeat: the occurrence's times, the repeat from its
        // date (the form still holds the series' start).
        form.start = "2026-12-07T21:30:00-08:00".into();
        form.end = "2026-12-07T22:00:00-08:00".into();
        form.recurrence = Some(serde_json::json!({
            "pattern": { "patternType": 2, "weekly": { "interval": 1, "daysOfTheWeek": [1, 3] } },
            "range": { "startDate": "2026-11-23T00:00:00-08:00", "endDate": "2027-05-17T00:00:00-08:00" }
        }));
        form.recurrence_changed = true;
        // Attendees can't change from here.
        form.attendees.push(super::FormAttendee {
            address: "c@x.com".into(),
            name: "C".into(),
            kind: "Required".into(),
            ..Default::default()
        });
        let r = super::update_event_request("O/1=", &occ, &form, "Pacific Standard Time").unwrap();
        let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
        let field = |f: &str| {
            ups.iter()
                .find(|u| u["Path"]["FieldURI"] == f)
                .cloned()
                .unwrap_or_default()
        };
        assert_eq!(
            field("Start")["Item"]["Start"],
            "2026-12-07T21:30:00.000-08:00"
        );
        assert_eq!(field("End")["Item"]["End"], "2026-12-07T22:00:00.000-08:00");
        let rec = &field("Recurrence")["Item"]["Recurrence"];
        assert_eq!(rec["RecurrencePattern"]["DaysOfWeek"], "Monday Wednesday");
        assert_eq!(rec["RecurrenceRange"]["StartDate"], "2026-12-07");
        assert_eq!(rec["RecurrenceRange"]["EndDate"], "2027-05-17");
        assert!(r["Body"].get("AddedRequiredAttendees").is_none());
        assert!(
            ups.iter()
                .all(|u| u["Path"]["FieldURI"] != "RequiredAttendees")
        );
        // The series (Edit series): EventScope 0.
        form.scope = "series".into();
        let r = super::update_event_request("M/1=", &occ, &form, "Pacific Standard Time").unwrap();
        assert_eq!(r["Body"]["EventScope"], 0);
    }

    #[test]
    fn only_added_attendees_get_the_update_when_asked() {
        let cur = serde_json::json!({
            "subject": "Plan", "isAllDay": false, "showAs": "busy",
            "start": { "dateTime": "2026-11-26T23:00:00.0000000", "timeZone": "UTC" },
            "end": { "dateTime": "2026-11-26T23:30:00.0000000", "timeZone": "UTC" },
            "location": { "displayName": "" },
            "attendees": [{ "type": "required", "emailAddress": { "address": "c@x.com", "name": "C" } }]
        });
        let form = super::MeetingForm {
            subject: "Plan".into(),
            start: "2026-11-26T15:00:00-08:00".into(),
            end: "2026-11-26T15:30:00-08:00".into(),
            show_as: "Busy".into(),
            attendees: vec![
                super::FormAttendee {
                    address: "c@x.com".into(),
                    name: "C".into(),
                    kind: "Required".into(),
                    ..Default::default()
                },
                super::FormAttendee {
                    address: "b@x.com".into(),
                    name: "B".into(),
                    kind: "Required".into(),
                    ..Default::default()
                },
            ],
            target_audience: 2,
            ..Default::default()
        };
        let r = super::update_event_request("ID/1=", &cur, &form, "Pacific Standard Time").unwrap();
        assert_eq!(r["Body"]["TargetAudience"], 2);
        assert_eq!(
            r["Body"]["AddedRequiredAttendees"][0]["Mailbox"]["EmailAddress"],
            "b@x.com"
        );
    }

    #[test]
    fn cast_lists_meetings_as_teams() {
        let ev = |subject: &str, start: &str, end: &str, all_day: bool, link: bool| {
            super::CalendarEvent {
                subject: subject.into(),
                start_utc: start.into(),
                end_utc: end.into(),
                is_all_day: all_day,
                join_url: link.then(|| "https://teams.microsoft.com/l/meetup-join/x".to_string()),
                ..Default::default()
            }
        };
        let now = crate::clock::parse_instant("2026-11-20T10:00:00Z").unwrap();
        let list = vec![
            ev(
                "B later",
                "2026-11-20T10:30:00Z",
                "2026-11-20T11:00:00Z",
                false,
                true,
            ),
            ev(
                "A earlier",
                "2026-11-20T09:30:00Z",
                "2026-11-20T10:30:00Z",
                false,
                true,
            ),
            ev(
                "No link",
                "2026-11-20T10:00:00Z",
                "2026-11-20T10:30:00Z",
                false,
                false,
            ),
            ev(
                "Too late",
                "2026-11-20T11:00:00Z",
                "2026-11-20T11:30:00Z",
                false,
                true,
            ),
            ev(
                "Over",
                "2026-11-20T08:00:00Z",
                "2026-11-20T09:00:00Z",
                false,
                true,
            ),
            ev(
                "All day",
                "2026-11-20T00:00:00Z",
                "2026-11-21T00:00:00Z",
                true,
                true,
            ),
        ];
        let got: Vec<&str> = super::cast_meetings(&list, now)
            .iter()
            .map(|e| e.subject.as_str())
            .collect();
        assert_eq!(got, vec!["All day", "A earlier", "B later"]);
    }

    /// An all-day event as `parse_events` keeps it (floating local
    /// midnights, no offset) is listed on its day, and its RSVP start is
    /// that local midnight, not empty.
    #[test]
    fn all_day_events_read_as_local_days() {
        let day = |d: &str| {
            crate::clock::local_earliest(crate::clock::parse_naive(d, "%Y-%m-%dT%H:%M:%S").unwrap())
                .unwrap()
                .timestamp()
        };
        let e = super::CalendarEvent {
            subject: "Offsite".into(),
            start_utc: "2026-11-20T00:00:00".into(),
            end_utc: "2026-11-21T00:00:00".into(),
            is_all_day: true,
            join_url: Some("https://teams.microsoft.com/l/meetup-join/x".into()),
            ..Default::default()
        };
        let list = [e];
        assert_eq!(
            super::cast_meetings(&list, day("2026-11-20T12:00:00")).len(),
            1
        );
        assert!(super::cast_meetings(&list, day("2026-11-21T12:00:00")).is_empty());
        assert_eq!(
            super::event_instant("2026-11-20T00:00:00"),
            Some(day("2026-11-20T00:00:00"))
        );
        assert_eq!(
            super::event_instant("2026-11-20T18:00:00Z"),
            crate::clock::parse_instant("2026-11-20T18:00:00Z")
        );
        assert_eq!(super::event_instant(""), None);
    }

    #[test]
    fn scheduling_bodies_match_teams_form() {
        let me = super::Me {
            name: "OST Test 1".into(),
            mail: "t1@x.com".into(),
            mri: "8:orgid:1".into(),
        };
        let form: super::MeetingForm = serde_json::from_value(serde_json::json!({
            "subject": " Sync ", "start": "2026-11-17T15:00:00-08:00", "end": "2026-11-17T15:30:00-08:00",
            "attendees": [{"address": "t2@x.com", "name": "OST Test 2", "type": "Required"}, {"address": "nope"}],
            "location": "Room 9", "bodyHtml": "<p>b</p>", "online": true, "timeZone": "PacificSt"
        }))
        .unwrap();
        let e = super::mt_event(&form, &me, None).unwrap();
        assert_eq!(e["subject"], "Sync");
        assert_eq!(e["utcOffset"], -480);
        assert_eq!(e["eventType"], "Single");
        assert_eq!(e["isAppointment"], false);
        assert_eq!(e["attendees"].as_array().unwrap().len(), 2);
        assert_eq!(e["attendees"][0]["type"], "Organizer");
        assert_eq!(e["eventTimeZone"], "PacificSt");
        let mut ch = form.clone();
        ch.channel = Some(super::FormChannel {
            channel_id: "19:c@thread.tacv2".into(),
            ..Default::default()
        });
        ch.recurrence = Some(
            serde_json::json!({"pattern": {"patternType": 2, "weekly": {"interval": 1, "daysOfTheWeek": [2]}}, "range": {"startDate": "2026-11-17T00:00:00-08:00"}}),
        );
        ch.categories = vec!["Red category".into()];
        let c = super::mt_event(&ch, &me, Some("Team@x.com")).unwrap();
        assert_eq!(c["eventType"], "RecurringMaster");
        assert_eq!(c["categories"], serde_json::json!(["Red category"]));
        assert_eq!(c["mailboxAddress"], "Team@x.com");
        assert_eq!(
            c["attendees"].as_array().unwrap().last().unwrap()["address"],
            "Team@x.com"
        );
        assert!(
            c["skypeTeamsData"]
                .as_str()
                .unwrap()
                .contains("19:c@thread.tacv2")
        );
        assert_eq!(c["eventRecurrencePattern"]["patternType"], 2);
    }

    #[test]
    fn a_virtual_appointment_is_sent_as_teams_sends_it() {
        // Calendar ▸ New ▸ Virtual appointment, Send (captured 2026-11-19).
        let me = super::Me {
            name: "OST Test 1".into(),
            mail: "t1@x.com".into(),
            mri: "8:orgid:1".into(),
        };
        let form: super::MeetingForm = serde_json::from_value(serde_json::json!({
            "subject": "OST TEST 217 virtual appointment", "start": "2026-11-18T23:30:00-08:00", "end": "2026-11-19T00:00:00-08:00",
            "online": true, "timeZone": "PacificSt", "templateId": super::VIRTUAL_APPOINTMENT_TEMPLATE,
            "guests": [{"displayName": "OST Test 2", "emailAddress": "t2@x.com"}]
        }))
        .unwrap();
        let e = super::mt_event(&form, &me, None).unwrap();
        assert_eq!(
            e["meetingTemplateId"],
            "firstparty_e514e598-fba6-4e1f-b8b3-138dd3bca748"
        );
        assert_eq!(e["isAppointment"], false);
        assert_eq!(e["attendees"].as_array().unwrap().len(), 1);
        assert_eq!(
            e["virtualAppointmentInfo"],
            serde_json::json!({
            "appointmentClients": [{"displayName": "OST Test 2", "emailAddress": "t2@x.com"}], "eTag": "", "isSmsEligible": false,
            "settings": {"allowClientToJoinUsingBrowser": true, "notifications": [], "organizerLocale": "en-us"}})
        );
        let plain: super::MeetingForm = serde_json::from_value(serde_json::json!({"start": "2026-11-18T23:30:00-08:00", "end": "2026-11-19T00:00:00-08:00"})).unwrap();
        let p = super::mt_event(&plain, &me, None).unwrap();
        assert_eq!(p["meetingTemplateId"], "default");
        assert!(p.get("virtualAppointmentInfo").is_none());
        // The form's defaults: a 15-minute reminder, not private, no
        // categories.
        assert_eq!(
            (
                p["isReminderSet"].as_bool(),
                p["reminderMinutesBeforeStart"].as_i64()
            ),
            (Some(true), Some(15))
        );
        assert_eq!(p["isPrivate"], false);
        assert!(p.get("categories").is_none());
        // New event's Reminder ▾, Categories ▾ and Private ▾.
        let set: super::MeetingForm = serde_json::from_value(serde_json::json!({"start": "2026-11-18T23:30:00-08:00", "end": "2026-11-19T00:00:00-08:00",
            "reminder": 60, "isPrivate": true, "categories": ["Red category", "Blue category"]})).unwrap();
        let p = super::mt_event(&set, &me, None).unwrap();
        assert_eq!(p["reminderMinutesBeforeStart"], 60);
        assert_eq!(p["isPrivate"], true);
        assert_eq!(
            p["categories"],
            serde_json::json!(["Red category", "Blue category"])
        );
        let off: super::MeetingForm = serde_json::from_value(serde_json::json!({"start": "2026-11-18T23:30:00-08:00", "end": "2026-11-19T00:00:00-08:00", "reminder": -1})).unwrap();
        assert_eq!(
            super::mt_event(&off, &me, None).unwrap()["isReminderSet"],
            false
        );
    }

    #[test]
    fn all_day_events_keep_their_own_days_and_channel_meetings_their_channel() {
        let v = serde_json::json!({"value": [{
            "id": "e1", "subject": "Off", "isAllDay": true,
            "start": {"dateTime": "2026-11-18T00:00:00.0000000", "timeZone": "UTC"},
            "end": {"dateTime": "2026-11-21T00:00:00.0000000", "timeZone": "UTC"},
            "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/19%3a782662e702f14fa7b33f95096b357dd8%40thread.tacv2/1794905737503?context=%7b%7d"}
        }]});
        let e = &super::parse_events(&v)[0];
        assert_eq!(e.start_utc, "2026-11-18T00:00:00");
        assert_eq!(e.end_utc, "2026-11-21T00:00:00");
        assert_eq!(
            e.channel_id,
            "19:782662e702f14fa7b33f95096b357dd8@thread.tacv2"
        );
        assert_eq!(e.channel_message_id, "1794905737503");
    }

    #[test]
    fn answers_are_built_as_teams_calendar_sends_them() {
        let b = super::respond_body(
            "AAk/x+y=",
            "Tentative",
            3,
            true,
            "a < b",
            "Pacific Standard Time",
        );
        assert_eq!(b["Body"]["EventId"]["Id"], "AAk/x+y=");
        assert_eq!(b["Body"]["Response"], "Tentative");
        assert_eq!(b["Body"]["Attendance"], 3);
        assert_eq!(b["Body"]["SendResponse"], true);
        assert_eq!(b["Body"]["Notes"]["Value"], "<div>a &lt; b</div>");
        assert!(
            super::respond_body("x", "Accept", 0, false, " ", "UTC")["Body"]
                .get("Notes")
                .is_none()
        );
        assert_eq!(super::ews_id("AAkAL-Q_xyz"), "AAkAL/Q+xyz=");
    }

    #[test]
    fn instant_meeting_property_is_teams_update() {
        // A Meet now chat as the scheduling service makes it, and as Teams'
        // Cast left it (startTime = endTime = when it was started).
        let made = serde_json::json!({"subject": "Meeting", "startTime": "0001-01-01T00:00:00", "endTime": "0001-01-01T00:00:00", "meetingType": "MeetNow", "isCancelled": false, "eventType": "Single"});
        let started = super::instant_meeting_property(
            &made,
            "OST Test Room",
            Some("2026-11-24T04:11:50.707Z"),
        );
        assert_eq!(started["subject"], "OST Test Room");
        assert_eq!(started["meetingType"], "MeetNow");
        assert_eq!(started["startTime"], "2026-11-24T04:11:50.707Z");
        assert_eq!(started["endTime"], "2026-11-24T04:11:50.707Z");
        assert_eq!(started["eventType"], "Single");
        // Get a link to share: subject and type only.
        let link = super::instant_meeting_property(&made, "Sync", None);
        assert_eq!(link["subject"], "Sync");
        assert_eq!(link["endTime"], "0001-01-01T00:00:00");
    }

    #[test]
    fn availability_takes_the_strongest_overlapping_status() {
        let u = serde_json::json!({"freeBusyEvents": [
            {"freeBusyStatus": "Tentative", "startTime": "2026-11-17T22:00:00+00:00", "endTime": "2026-11-17T22:30:00+00:00"},
            {"freeBusyStatus": "Busy", "startTime": "2026-11-17T23:00:00+00:00", "endTime": "2026-11-17T23:30:00+00:00"}
        ]});
        let t = |s: &str| crate::clock::parse_rfc3339(s).unwrap();
        assert_eq!(
            super::busiest(&u, &t("2026-11-17T22:00:00Z"), &t("2026-11-17T22:30:00Z")),
            "Tentative"
        );
        assert_eq!(
            super::busiest(&u, &t("2026-11-17T22:00:00Z"), &t("2026-11-17T23:15:00Z")),
            "Busy"
        );
        assert_eq!(
            super::busiest(&u, &t("2026-11-18T00:00:00Z"), &t("2026-11-18T01:00:00Z")),
            "Free"
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod older_tests {

    /// ost-test1's copy of "Design review" in OST Test Team ▸ General as
    /// Graph gave it (2026-11-27): the team as organizer, isOrganizer
    /// false, the SkypeTeamsProperties naming ost-test1 (`uid`). Teams
    /// shows ost-test1 as its organizer with the editable page.
    #[test]
    fn a_channel_meeting_you_set_up_is_yours() {
        let props = r#"{"cid":"19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2","private":false,"type":0,"mid":0,"rid":0,"uid":"4287e791-1b98-4963-8b94-281c50472683"}"#;
        let v = serde_json::json!({"value": [{
            "id": "AAMk1", "subject": "Design review", "isOrganizer": false,
            "start": {"dateTime": "2026-12-01T22:00:00.0000000", "timeZone": "UTC"},
            "end": {"dateTime": "2026-12-01T22:30:00.0000000", "timeZone": "UTC"},
            "organizer": {"emailAddress": {"name": "OST Test Team", "address": "OSTTestTeam@scnetsolutions.com"}},
            "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/19%3aekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1%40thread.tacv2/1795643454739?context=%7b%7d"},
            "attendees": [
                {"emailAddress": {"name": "OST Test Team", "address": "OSTTestTeam@scnetsolutions.com"}, "type": "required", "status": {"response": "none"}},
                {"emailAddress": {"name": "OST Test 1", "address": "ost-test1@scnetsolutions.com"}, "type": "required", "status": {"response": "accepted"}},
                {"emailAddress": {"name": "OST Test 2", "address": "ost-test2@scnetsolutions.com"}, "type": "optional", "status": {"response": "accepted"}}
            ],
            "singleValueExtendedProperties": [{"id": "String {00020329-0000-0000-C000-000000000046} Name SkypeTeamsProperties", "value": props}]
        }]});
        let raw = v["value"].as_array().unwrap().clone();
        let mine = "8:orgid:4287e791-1b98-4963-8b94-281c50472683";
        let mut events = super::parse_events(&v);
        assert!(!events[0].channel_id.is_empty());
        super::set_channel_organizer(
            &mut events,
            &raw,
            mine,
            "OST Test 1",
            "ost-test1@scnetsolutions.com",
        );
        let e = &events[0];
        assert!(e.is_organizer);
        assert_eq!(e.organizer, "OST Test 1");
        assert_eq!(e.organizer_address, "ost-test1@scnetsolutions.com");
        assert_eq!(e.group_address, "OSTTestTeam@scnetsolutions.com");
        assert_eq!(
            e.attendees
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>(),
            ["OST Test 1", "OST Test 2"]
        );
        // Someone else's channel meeting stays theirs.
        let mut events = super::parse_events(&v);
        super::set_channel_organizer(
            &mut events,
            &raw,
            "8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34",
            "OST Test 3",
            "ost-test3@scnetsolutions.com",
        );
        assert!(!events[0].is_organizer);
        assert_eq!(events[0].organizer, "OST Test Team");
    }

    /// The form's changes go on the event as the middle tier loaded it
    /// (Design review, GET_CHANNEL_EVENT_WITH_ICALUID, 2026-11-28): its
    /// meeting stays (location, the team, the answers), the title changes,
    /// the people follow the form.
    #[test]
    fn a_team_update_keeps_the_loaded_meeting() {
        let mut ev = serde_json::json!({
            "subject": "Design review", "location": "Microsoft Teams Meeting", "isOnlineMeeting": true,
            "skypeTeamsMeetingUrl": "https://teams.microsoft.com/l/meetup-join/x", "bodyContent": "<p>old</p>",
            "eventRecurrencePattern": {"patternType": 4, "relativeMonthly": {"interval": 1}},
            "attendees": [
                {"address": "OSTTestTeam@scnetsolutions.com", "type": "Required", "role": "User"},
                {"address": "ost-test2@scnetsolutions.com", "type": "Optional", "role": "User", "status": {"response": "Accepted"}},
                {"address": "ost-test-room@scnetsolutions.com", "type": "Resource", "role": "User"}
            ]
        });
        let form = super::MeetingForm {
            subject: "Design review (moved)".into(),
            start: "2026-12-01T14:00:00-08:00".into(),
            end: "2026-12-01T14:30:00-08:00".into(),
            online: true,
            attendees: vec![
                super::FormAttendee {
                    address: "ost-test2@scnetsolutions.com".into(),
                    name: "OST Test 2".into(),
                    kind: "Required".into(),
                    ..Default::default()
                },
                super::FormAttendee {
                    address: "ost-test3@scnetsolutions.com".into(),
                    name: "OST Test 3".into(),
                    kind: "Optional".into(),
                    ..Default::default()
                },
            ],
            time_zone: "PacificSt".into(),
            recurrence: Some(serde_json::json!({"pattern": {"patternType": 3}, "range": {}})),

            ..Default::default()
        };
        let me = super::Me {
            name: "OST Test 1".into(),
            mail: "ost-test1@scnetsolutions.com".into(),
            mri: "8:orgid:4287e791-1b98-4963-8b94-281c50472683".into(),
        };
        let changes = super::mt_event(&form, &me, Some("OSTTestTeam@scnetsolutions.com")).unwrap();
        super::team_event_changes(&mut ev, &changes, &form, "OSTTestTeam@scnetsolutions.com")
            .unwrap();
        assert_eq!(ev["subject"], "Design review (moved)");
        assert_eq!(ev["location"], "Microsoft Teams Meeting");
        assert_eq!(ev["eventRecurrencePattern"]["patternType"], 4);
        assert_eq!(ev["bodyContent"], "<p>old</p>");
        assert_eq!(ev["isOnlineMeeting"], true);
        let people: Vec<(String, String)> = ev["attendees"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                (
                    a["address"].as_str().unwrap().to_string(),
                    a["type"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(
            people,
            [
                (
                    "ost-test1@scnetsolutions.com".to_string(),
                    "Organizer".to_string()
                ),
                (
                    "OSTTestTeam@scnetsolutions.com".to_string(),
                    "Required".to_string()
                ),
                (
                    "ost-test2@scnetsolutions.com".to_string(),
                    "Required".to_string()
                ),
                (
                    "ost-test-room@scnetsolutions.com".to_string(),
                    "Resource".to_string()
                ),
                (
                    "ost-test3@scnetsolutions.com".to_string(),
                    "Optional".to_string()
                ),
            ]
        );
        assert_eq!(ev["attendees"][2]["status"]["response"], "Accepted");
    }

    #[test]
    fn a_team_start_goes_in_milliseconds() {
        let t = |s: &str| super::mt_start(s).unwrap();
        assert_eq!(
            t("2026-12-01T22:00:00.0000000Z"),
            "2026-12-01T22:00:00.000Z"
        );
        assert_eq!(t("2026-12-01T22:00:00Z"), "2026-12-01T22:00:00.000Z");
        // An all-day event's floating midnight, in your zone.
        let local = crate::clock::local_earliest(
            crate::clock::parse_naive("2026-12-01T00:00:00", "%Y-%m-%dT%H:%M:%S").unwrap(),
        )
        .unwrap()
        .timestamp();
        assert_eq!(t("2026-12-01T00:00:00"), crate::clock::iso_ms(local));
        assert!(super::mt_start("soon").is_err());
    }

    #[test]
    fn a_team_update_clears_a_removed_place() {
        let mut ev = serde_json::json!({"location": "Room 4", "meetingLocations": [{"displayName": "Room 4"}], "attendees": []});
        let form = super::MeetingForm {
            subject: "Design review".into(),
            start: "2026-12-01T14:00:00-08:00".into(),
            end: "2026-12-01T14:30:00-08:00".into(),
            online: true,
            ..Default::default()
        };
        let me = super::Me {
            name: "OST Test 1".into(),
            mail: "ost-test1@scnetsolutions.com".into(),
            mri: "8:orgid:4287e791-1b98-4963-8b94-281c50472683".into(),
        };
        let changes = super::mt_event(&form, &me, Some("OSTTestTeam@scnetsolutions.com")).unwrap();
        super::team_event_changes(&mut ev, &changes, &form, "OSTTestTeam@scnetsolutions.com")
            .unwrap();
        assert_eq!(ev["location"], "Microsoft Teams Meeting");
        assert_eq!(
            ev["meetingLocations"][0]["displayName"],
            "Microsoft Teams Meeting"
        );
    }

    /// A channel meeting's SkypeTeamsProperties put it in a channel; a
    /// meeting chat's don't.
    #[test]
    fn a_channel_meeting_is_told_by_its_thread() {
        let ev = |cid: &str| serde_json::json!({"singleValueExtendedProperties": [{"value": serde_json::json!({"cid": cid, "uid": "8:orgid:o1"}).to_string()}]});
        assert!(super::in_a_channel(&ev(
            "19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2"
        )));
        assert!(!super::in_a_channel(&ev("19:meeting_MjhjODAx@thread.v2")));
        assert!(!super::in_a_channel(&serde_json::json!({})));
    }

    /// The page's location chips: unchanged chips leave the places as
    /// loaded; removing a room's chip takes the room off the meeting.
    #[test]
    fn a_team_update_removes_a_room_chip() {
        let loaded = serde_json::json!({
            "location": "Microsoft Teams Meeting; OST Test Room",
            "meetingLocations": [
                {"locationType": "Default", "displayName": "Microsoft Teams Meeting"},
                {"locationType": "ConferenceRoom", "displayName": "OST Test Room", "locationUri": "ost-test-room@scnetsolutions.com"}
            ],
            "attendees": [
                {"address": "ost-test2@scnetsolutions.com", "type": "Optional", "role": "User"},
                {"address": "ost-test-room@scnetsolutions.com", "name": "OST Test Room", "type": "Resource", "role": "User"}
            ]
        });
        let me = super::Me {
            name: "OST Test 1".into(),
            mail: "ost-test1@scnetsolutions.com".into(),
            mri: "8:orgid:4287e791-1b98-4963-8b94-281c50472683".into(),
        };
        let form = |places: &[&str], rooms: &[&str]| super::MeetingForm {
            subject: "Design review".into(),
            start: "2026-12-01T14:00:00-08:00".into(),
            end: "2026-12-01T14:30:00-08:00".into(),
            online: true,
            attendees: vec![super::FormAttendee {
                address: "ost-test2@scnetsolutions.com".into(),
                name: "OST Test 2".into(),
                kind: "Optional".into(),
                ..Default::default()
            }],
            locations: Some(places.iter().map(|p| p.to_string()).collect()),
            rooms: Some(rooms.iter().map(|r| r.to_string()).collect()),
            ..Default::default()
        };
        let apply = |f: &super::MeetingForm| {
            let mut ev = loaded.clone();
            let changes = super::mt_event(f, &me, Some("OSTTestTeam@scnetsolutions.com")).unwrap();
            super::team_event_changes(&mut ev, &changes, f, "OSTTestTeam@scnetsolutions.com")
                .unwrap();
            ev
        };
        let addresses = |ev: &serde_json::Value| -> Vec<String> {
            ev["attendees"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["address"].as_str().unwrap().to_string())
                .collect()
        };
        // As loaded: the places and the room stay.
        let ev = apply(&form(
            &["Microsoft Teams Meeting", "OST Test Room"],
            &["ost-test-room@scnetsolutions.com"],
        ));
        assert_eq!(ev["meetingLocations"], loaded["meetingLocations"]);
        assert!(addresses(&ev).contains(&"ost-test-room@scnetsolutions.com".to_string()));
        // The room's chip removed: its place and the room are gone.
        let ev = apply(&form(&["Microsoft Teams Meeting"], &[]));
        assert_eq!(ev["location"], "Microsoft Teams Meeting");
        assert_eq!(
            ev["meetingLocations"],
            serde_json::json!([{"locationType": "Default", "displayName": "Microsoft Teams Meeting"}])
        );
        assert_eq!(
            addresses(&ev),
            [
                "ost-test1@scnetsolutions.com",
                "ost-test2@scnetsolutions.com"
            ]
        );
        // A place added after the loaded ones keeps theirs (the room's kind).
        let ev = apply(&form(
            &["Microsoft Teams Meeting", "OST Test Room", "Lobby"],
            &["ost-test-room@scnetsolutions.com"],
        ));
        assert_eq!(
            ev["location"],
            "Microsoft Teams Meeting; OST Test Room; Lobby"
        );
        assert_eq!(ev["meetingLocations"][1]["locationType"], "ConferenceRoom");
        assert_eq!(
            ev["meetingLocations"][2],
            serde_json::json!({"locationType": "Default", "displayName": "Lobby"})
        );
        // Every chip removed: an online meeting's own place.
        let ev = apply(&form(&[], &[]));
        assert_eq!(ev["location"], "Microsoft Teams Meeting");
    }

    /// A place written as one (several names joined by "; ") is read as
    /// its chips: unchanged chips leave it as it is.
    #[test]
    fn joined_places_read_as_chips() {
        let mut ev = serde_json::json!({
            "location": "Microsoft Teams Meeting; OST Test Room; Microsoft Teams Meeting; OST Test Room",
            "meetingLocations": [
                {"locationType": "Default", "displayName": "Microsoft Teams Meeting"},
                {"locationType": "Default", "displayName": "OST Test Room"},
                {"locationType": "Default", "displayName": "Microsoft Teams Meeting; OST Test Room"}
            ]
        });
        let before = ev.clone();
        let names: Vec<String> = [
            "Microsoft Teams Meeting",
            "OST Test Room",
            "Microsoft Teams Meeting",
            "OST Test Room",
        ]
        .iter()
        .map(|n| n.to_string())
        .collect();
        super::team_event_places(&mut ev, &names, true);
        assert_eq!(ev, before);
        super::team_event_places(&mut ev, &names[..3], true);
        assert_eq!(
            ev["location"],
            "Microsoft Teams Meeting; OST Test Room; Microsoft Teams Meeting"
        );
        assert_eq!(ev["meetingLocations"].as_array().unwrap().len(), 3);
        assert_eq!(
            ev["meetingLocations"][2],
            serde_json::json!({"locationType": "Default", "displayName": "Microsoft Teams Meeting"})
        );
    }

    /// Edit series from a later occurrence: the form's times on the
    /// series' first date.
    #[test]
    fn edit_series_keeps_the_series_date() {
        let form = super::MeetingForm {
            start: "2026-12-08T15:00:00-08:00".into(),
            end: "2026-12-08T15:45:00-08:00".into(),
            time_zone: "PacificSt".into(),
            ..Default::default()
        };
        let f = super::on_date_of(&form, "2026-12-01T22:00:00+00:00");
        assert_eq!(f.start, "2026-12-01T15:00:00-08:00");
        assert_eq!(f.end, "2026-12-01T15:45:00-08:00");
        let f = super::on_date_of(&form, "garbled");
        assert_eq!(f.start, form.start);
    }

    /// The zones the DST cases run in: IANA, Teams' key, Windows' name.
    const DST_ZONES: [(&str, &str, &str); 3] = [
        ("America/Los_Angeles", "PacificSt", "Pacific Standard Time"),
        ("Europe/Berlin", "WEuropeSt", "W. Europe Standard Time"),
        (
            "Australia/Sydney",
            "AusEasternSt",
            "AUS Eastern Standard Time",
        ),
    ];

    /// Per zone: a series' first date and a later occurrence's, across
    /// its spring-forward week, its fall-back week, and winter to summer.
    fn dst_weeks(iana: &str) -> [(&'static str, &'static str); 3] {
        match iana {
            "America/Los_Angeles" => [
                ("2026-03-02", "2026-03-09"),
                ("2026-10-26", "2026-11-02"),
                ("2026-01-05", "2026-07-06"),
            ],
            "Europe/Berlin" => [
                ("2026-03-23", "2026-03-30"),
                ("2026-10-19", "2026-10-26"),
                ("2026-01-05", "2026-07-06"),
            ],
            _ => [
                ("2026-09-28", "2026-10-05"),
                ("2026-03-30", "2026-04-06"),
                ("2026-07-06", "2027-01-04"),
            ],
        }
    }

    /// A wall-clock time in `iana` with that day's offset
    /// ("2026-03-02T10:00:00-08:00").
    fn wall(iana: &str, day: &str, hm: &str) -> String {
        let tz = jiff::tz::TimeZone::get(iana).unwrap();
        let dt: jiff::civil::DateTime = format!("{day}T{hm}:00").parse().unwrap();
        let t = tz.to_ambiguous_timestamp(dt).compatible().unwrap();
        crate::clock::rfc3339_in(&t.to_zoned_datetime(tz))
    }

    /// `wall` as Graph gives it with `outlook.timezone="UTC"`.
    fn graph_utc(iana: &str, day: &str, hm: &str) -> String {
        let t = crate::clock::parse_instant(&wall(iana, day, hm)).unwrap();
        crate::clock::format(t, "%Y-%m-%dT%H:%M:%S.0000000")
    }

    /// `wall` as Outlook's update writes it ("…T10:00:00.000-08:00").
    fn ews_wall(iana: &str, day: &str, hm: &str) -> String {
        let w = wall(iana, day, hm);
        format!("{}.000{}", &w[..19], &w[19..])
    }

    /// A series edited from an occurrence across a DST change keeps its
    /// time of day: a subject-only edit sends only the subject, and a new
    /// time lands on the series' first date at that wall-clock time with
    /// that date's offset (Outlook on the web, the work path).
    #[test]
    fn series_edits_keep_their_hour_across_dst_outlook() {
        for (iana, key, windows) in DST_ZONES {
            for (first, later) in dst_weeks(iana) {
                let master = serde_json::json!({
                    "subject": "Weekly", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
                    "start": { "dateTime": graph_utc(iana, first, "10:00"), "timeZone": "UTC" },
                    "end": { "dateTime": graph_utc(iana, first, "10:30"), "timeZone": "UTC" },
                    "location": { "displayName": "" }, "attendees": []
                });
                let mut form = super::MeetingForm {
                    subject: "Weekly 2".into(),
                    start: wall(iana, later, "10:00"),
                    end: wall(iana, later, "10:30"),
                    show_as: "Busy".into(),
                    scope: "series".into(),
                    time_zone: key.into(),
                    ..Default::default()
                };
                let fields = |r: &serde_json::Value| -> Vec<String> {
                    r["Body"]["ItemChange"]["Updates"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|u| u["Path"]["FieldURI"].as_str().unwrap().to_string())
                        .collect()
                };
                let case = format!("{iana} {first} / {later}");
                let r = super::update_event_request("M/1=", &master, &form, windows).unwrap();
                assert_eq!(fields(&r), ["Subject"], "{case}");
                // The mailbox's zone unread: the event's own zone.
                let mut own = master.clone();
                own["originalStartTimeZone"] = windows.into();
                let r = super::update_event_request("M/1=", &own, &form, "UTC").unwrap();
                assert_eq!(fields(&r), ["Subject"], "{case} (its own zone)");
                let mut rec = master.clone();
                rec["recurrence"] =
                    serde_json::json!({ "range": { "recurrenceTimeZone": windows } });
                let r = super::update_event_request("M/1=", &rec, &form, "UTC").unwrap();
                assert_eq!(fields(&r), ["Subject"], "{case} (its repeat's zone)");
                // An hour later: on the first date, at its own offset.
                form.start = wall(iana, later, "11:00");
                form.end = wall(iana, later, "11:30");
                let r = super::update_event_request("M/1=", &master, &form, windows).unwrap();
                let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
                let at = |f: &str| {
                    ups.iter()
                        .find(|u| u["Path"]["FieldURI"] == f)
                        .map(|u| u["Item"][f].clone())
                        .unwrap()
                };
                assert_eq!(at("Start"), ews_wall(iana, first, "11:00"), "{case}");
                assert_eq!(at("End"), ews_wall(iana, first, "11:30"), "{case}");
            }
        }
    }

    /// The same for a personal account's series and a channel meeting's
    /// (the middle tier's paths): the form's time of day on the series'
    /// first date, in the form's zone, with that date's offset.
    #[test]
    fn series_edits_keep_their_hour_across_dst_middle_tier() {
        for (iana, key, _) in DST_ZONES {
            for (first, later) in dst_weeks(iana) {
                let form = super::MeetingForm {
                    start: wall(iana, later, "10:00"),
                    end: wall(iana, later, "10:45"),
                    scope: "series".into(),
                    time_zone: key.into(),
                    ..Default::default()
                };
                let master_start = crate::clock::parse_instant(&wall(iana, first, "10:00"))
                    .map(|t| crate::clock::format(t, "%Y-%m-%dT%H:%M:%S+00:00"))
                    .unwrap();
                let case = format!("{iana} {first} / {later}");
                let master = serde_json::json!({ "startTime": master_start });
                let f = super::on_series_date(&form, &master).unwrap();
                assert_eq!(f.start, wall(iana, first, "10:00"), "{case}");
                assert_eq!(f.end, wall(iana, first, "10:45"), "{case}");
                let f = super::on_date_of(&form, &master_start);
                assert_eq!(f.start, wall(iana, first, "10:00"), "{case}");
                assert_eq!(f.end, wall(iana, first, "10:45"), "{case}");
            }
        }
    }

    /// A series whose first date is the spring-forward day itself, edited
    /// to a time that day skips: the moment it would have been (02:30 is
    /// 03:30 daylight time), as Outlook moves it.
    /// A series whose first start is in the second pass of the hour the
    /// fall-back day repeats (01:30 standard time) keeps it: a subject-only
    /// edit from a later week sends only the subject.
    #[test]
    fn a_series_in_the_repeated_hour_keeps_its_pass() {
        for (offset, utc) in [("-08:00", "09:30"), ("-07:00", "08:30")] {
            let form = super::MeetingForm {
                start: "2026-11-08T01:30:00-08:00".into(),
                end: "2026-11-08T02:00:00-08:00".into(),
                time_zone: "PacificSt".into(),
                ..Default::default()
            };
            let master = serde_json::json!({ "startTime": format!("2026-11-01T{utc}:00+00:00") });
            let f = super::on_series_date(&form, &master).unwrap();
            assert_eq!(f.start, format!("2026-11-01T01:30:00{offset}"));
            let cur = serde_json::json!({
                "subject": "Early", "isAllDay": false, "showAs": "busy", "type": "seriesMaster",
                "start": { "dateTime": format!("2026-11-01T{utc}:00.0000000"), "timeZone": "UTC" },
                "end": { "dateTime": format!("2026-11-01T{}:00.0000000", if utc == "09:30" { "10:00" } else { "09:00" }), "timeZone": "UTC" },
                "location": { "displayName": "" }, "attendees": []
            });
            let mut form = form.clone();
            form.subject = "Early 2".into();
            form.show_as = "Busy".into();
            let r =
                super::update_event_request("M/1=", &cur, &form, "Pacific Standard Time").unwrap();
            let ups = r["Body"]["ItemChange"]["Updates"].as_array().unwrap();
            assert_eq!(ups.len(), 1, "{offset}: {ups:?}");
            assert_eq!(ups[0]["Path"]["FieldURI"], "Subject");
        }
    }

    #[test]
    fn a_series_time_the_first_day_skips() {
        let form = super::MeetingForm {
            start: "2026-03-15T02:30:00-07:00".into(),
            end: "2026-03-15T03:00:00-07:00".into(),
            time_zone: "PacificSt".into(),
            ..Default::default()
        };
        let master = serde_json::json!({ "startTime": "2026-03-08T17:00:00+00:00" });
        let f = super::on_series_date(&form, &master).unwrap();
        assert_eq!(f.start, "2026-03-08T03:30:00-07:00");
        assert_eq!(f.end, "2026-03-08T04:00:00-07:00");
    }

    /// Without your zone's name, on a system in UTC, the event goes in UTC,
    /// and its offset is UTC's too; a meeting with only Teams contacts (by MRI) invited is a
    /// meeting, not an appointment.
    #[test]
    fn middle_tier_event_offset_and_appointment() {
        let me = super::Me {
            name: "Me".into(),
            mail: "me@x.com".into(),
            mri: "8:live:.cid.1".into(),
        };
        let mut form = super::MeetingForm {
            subject: "Plan".into(),
            start: "2026-07-06T10:00:00-07:00".into(),
            end: "2026-07-06T10:30:00-07:00".into(),
            ..Default::default()
        };
        let ev = super::mt_event_in(&form, &me, None, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!(ev["eventTimeZone"], "UTC");
        assert_eq!(ev["startTime"], "2026-07-06T17:00:00+00:00");
        assert_eq!(ev["utcOffset"], 0);
        assert_eq!(ev["isAppointment"], true);
        form.time_zone = "PacificSt".into();
        let ev = super::mt_event(&form, &me, None).unwrap();
        assert_eq!(ev["eventTimeZone"], "PacificSt");
        assert_eq!(ev["startTime"], "2026-07-06T10:00:00-07:00");
        assert_eq!(ev["utcOffset"], -420);
        form.attendees.push(super::FormAttendee {
            name: "Friend".into(),
            mri: "8:live:.cid.2".into(),
            kind: "Required".into(),
            ..Default::default()
        });
        let ev = super::mt_event(&form, &me, None).unwrap();
        assert_eq!(ev["isAppointment"], false);
        assert_eq!(ev["attendees"].as_array().unwrap().len(), 2);
    }

    /// tz4 (2026-12-24): a new meeting is booked at its time in the
    /// system's zone, whatever zone the mailbox is in. The middle tier reads
    /// startTime as a wall-clock time in eventTimeZone and drops the offset,
    /// so the two have to agree: system × mailbox.
    #[test]
    fn a_new_meeting_is_at_the_systems_time_whatever_the_mailboxs_zone() {
        let me = super::Me {
            name: "Me".into(),
            mail: "me@x.com".into(),
            mri: "8:orgid:1".into(),
        };
        let tz = |n: &str| jiff::tz::TimeZone::get(n).unwrap();
        let key = |n: &str| crate::api::events_tz::teams_key(n).unwrap();
        let weekly = serde_json::json!({
            "pattern": { "patternType": 1, "interval": 1, "daysOfWeek": ["Saturday"] },
            "range": { "startDate": "2026-12-26", "endDate": "2027-04-30" }
        });
        let form = |start: &str, end: &str, zone: &str| super::MeetingForm {
            subject: "tz".into(),
            start: start.into(),
            end: end.into(),
            time_zone: zone.into(),
            ..Default::default()
        };
        // (Sent as the middle tier gets it: the moment it reads.)
        let sent = |f: &super::MeetingForm, system: &jiff::tz::TimeZone| {
            let f = super::in_event_zone(f, system).unwrap();
            let ev = super::mt_event_in(&f, &me, None, system).unwrap();
            let zone =
                crate::api::events_tz::zone_named(ev["eventTimeZone"].as_str().unwrap()).unwrap();
            let wall = ev["startTime"]
                .as_str()
                .unwrap()
                .get(..19)
                .unwrap()
                .to_string();
            let at = crate::clock::earliest(
                &zone,
                crate::clock::parse_naive(&wall, "%Y-%m-%dT%H:%M:%S").unwrap(),
            )
            .unwrap()
            .timestamp();
            (ev, at)
        };
        let utc = |t: &str| crate::clock::parse_instant(t).unwrap();
        // The same zone: the form as it was, byte for byte.
        let ny = tz("America/New_York");
        let same = form(
            "2026-12-25T13:30:00-05:00",
            "2026-12-25T14:00:00-05:00",
            key("America/New_York"),
        );
        assert!(matches!(
            super::in_event_zone(&same, &ny).unwrap(),
            std::borrow::Cow::Borrowed(_)
        ));
        assert_eq!(
            super::mt_event_in(&same, &me, None, &ny).unwrap()["startTime"],
            "2026-12-25T13:30:00-05:00"
        );
        // New York on a Pacific mailbox: 1:30 PM New York, not Pacific.
        let a = form(
            "2026-12-25T13:30:00-05:00",
            "2026-12-25T14:00:00-05:00",
            key("America/Los_Angeles"),
        );
        let (ev, at) = sent(&a, &ny);
        assert_eq!(at, utc("2026-12-25T18:30:00Z"), "{ev}");
        assert_eq!(ev["eventTimeZone"], key("America/New_York"));
        assert_eq!(ev["utcOffset"], -300);
        // A weekly one at 11:30 PM Friday New York: its weekdays and dates
        // as the form has them, in the zone they're the days of.
        let mut b1 = form(
            "2026-12-25T23:30:00-05:00",
            "2026-12-26T00:00:00-05:00",
            key("America/Los_Angeles"),
        );
        b1.recurrence = Some(weekly.clone());
        let (ev, at) = sent(&b1, &ny);
        assert_eq!(at, utc("2026-12-26T04:30:00Z"));
        assert_eq!(ev["eventTimeZone"], key("America/New_York"));
        assert_eq!(ev["eventRecurrencePattern"], weekly["pattern"]);
        assert_eq!(ev["eventRecurrenceRange"], weekly["range"]);
        // Tokyo on a Pacific mailbox, just after midnight Saturday Tokyo
        // (Friday in Pacific): Tokyo's Saturday.
        let mut t = form(
            "2026-12-26T00:30:00+09:00",
            "2026-12-26T01:00:00+09:00",
            key("America/Los_Angeles"),
        );
        t.recurrence = Some(weekly.clone());
        let (ev, at) = sent(&t, &tz("Asia/Tokyo"));
        assert_eq!(at, utc("2026-12-25T15:30:00Z"));
        assert_eq!(ev["eventTimeZone"], key("Asia/Tokyo"));
        // Phoenix on a Denver mailbox, a series across March (Denver changes
        // its clocks, Phoenix doesn't): Phoenix's zone.
        let mut p = form(
            "2027-02-05T09:00:00-07:00",
            "2027-02-05T09:30:00-07:00",
            key("America/Denver"),
        );
        p.recurrence = Some(serde_json::json!({
            "pattern": { "patternType": 1, "interval": 1, "daysOfWeek": ["Friday"] },
            "range": { "startDate": "2027-02-05", "endDate": "2027-04-30" }
        }));
        let (ev, at) = sent(&p, &tz("America/Phoenix"));
        assert_eq!(at, utc("2027-02-05T16:00:00Z"));
        assert_eq!(ev["eventTimeZone"], key("America/Phoenix"));
        // Kolkata on a UTC mailbox.
        let k = form(
            "2026-12-25T09:00:00+05:30",
            "2026-12-25T09:30:00+05:30",
            "Utc",
        );
        let (ev, at) = sent(&k, &tz("Asia/Kolkata"));
        assert_eq!(at, utc("2026-12-25T03:30:00Z"));
        assert_eq!(ev["eventTimeZone"], key("Asia/Kolkata"));
        // A monthly "first Saturday": the pattern as the form has it.
        let mut m = form(
            "2027-01-02T01:00:00-05:00",
            "2027-01-02T01:30:00-05:00",
            key("America/Los_Angeles"),
        );
        let monthly = serde_json::json!({
            "pattern": { "patternType": 3, "interval": 1, "daysOfWeek": ["Saturday"], "index": "First" },
            "range": { "startDate": "2027-01-02" }
        });
        m.recurrence = Some(monthly.clone());
        let (ev, at) = sent(&m, &ny);
        assert_eq!(at, utc("2027-01-02T06:00:00Z"));
        assert_eq!(ev["eventRecurrencePattern"], monthly["pattern"]);
        // All day: its days, at midnight in the mailbox's zone, which the
        // middle tier reads them in.
        let mut c = form(
            "2026-12-26T00:00:00-05:00",
            "2026-12-27T00:00:00-05:00",
            key("America/Los_Angeles"),
        );
        c.all_day = true;
        let f = super::in_event_zone(&c, &ny).unwrap();
        assert_eq!(f.time_zone, key("America/Los_Angeles"));
        assert_eq!(f.start, "2026-12-26T00:00:00-08:00");
        assert_eq!(f.end, "2026-12-27T00:00:00-08:00");
    }

    /// A system zone with no Teams key of its own: a key whose zone keeps
    /// its offsets over the event's range (the mailbox's, else the same
    /// country's, else the first); with none, a single meeting at its
    /// moments in the mailbox's zone and a repeating one refused.
    #[test]
    fn a_system_zone_without_a_key_gets_one_that_keeps_its_time() {
        let me = super::Me {
            name: "Me".into(),
            mail: "me@x.com".into(),
            mri: "8:orgid:1".into(),
        };
        let key = |n: &str| crate::api::events_tz::teams_key(n).unwrap();
        let weekly = serde_json::json!({
            "pattern": { "patternType": 1, "interval": 1, "daysOfWeek": ["Friday"] },
            "range": { "startDate": "2026-12-25" }
        });
        let form = |start: &str, end: &str, zone: &str| super::MeetingForm {
            subject: "tz".into(),
            start: start.into(),
            end: end.into(),
            time_zone: zone.into(),
            ..Default::default()
        };
        let at = |y, m, d| {
            jiff::civil::date(y, m, d)
                .at(12, 0, 0, 0)
                .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                .unwrap()
                .timestamp()
        };
        // A fixed UTC-7 (no IANA name, so no country): the first key that
        // keeps it, for one meeting and a weekly one without an end.
        let fixed = jiff::tz::TimeZone::fixed(jiff::tz::offset(-7));
        let mut f = form(
            "2026-12-25T13:30:00-07:00",
            "2026-12-25T14:00:00-07:00",
            key("America/Los_Angeles"),
        );
        let one = super::in_event_zone(&f, &fixed).unwrap();
        assert_eq!(one.time_zone, "YukonSt");
        assert_eq!(one.start, "2026-12-25T13:30:00-07:00");
        f.recurrence = Some(weekly.clone());
        let ev = super::mt_event_in(
            &super::in_event_zone(&f, &fixed).unwrap(),
            &me,
            None,
            &fixed,
        )
        .unwrap();
        assert_eq!(ev["eventTimeZone"], "YukonSt");
        assert_eq!(ev["startTime"], "2026-12-25T13:30:00-07:00");
        // (TASK-1011's chooser alone, the mailbox's key not first: with an
        // Arizona mailbox, still Yukon's.)
        f.time_zone = key("America/Phoenix").into();
        assert_eq!(
            super::in_event_zone(&f, &fixed).unwrap().time_zone,
            "YukonSt"
        );
        // A zone no key keeps (UTC-07:17): one meeting at its moment in the
        // mailbox's zone; a repeating one refused.
        let odd = jiff::tz::TimeZone::fixed(
            jiff::tz::Offset::from_seconds(-(7 * 3600 + 17 * 60)).unwrap(),
        );
        let mut o = form(
            "2026-12-25T13:30:00-07:17",
            "2026-12-25T14:00:00-07:17",
            key("America/Los_Angeles"),
        );
        let one = super::in_event_zone(&o, &odd).unwrap();
        assert_eq!(one.time_zone, key("America/Los_Angeles"));
        assert_eq!(one.start, "2026-12-25T12:47:00-08:00");
        o.recurrence = Some(weekly.clone());
        let refused = super::in_event_zone(&o, &odd).unwrap_err().to_string();
        assert!(refused.contains("Nothing was sent"), "{refused}");
        // British Columbia and Alberta, by tzdata as this system has it:
        // since 2026's changes (tzdata 2026b) the key TASK-1011 chooses, one
        // that keeps UTC-7 / UTC-6 all year (Yukon's; Central America's, an
        // Etc zone); before them, Pacific's and Mountain's own keys.
        for (name, mailbox, start, new_key) in [
            (
                "America/Vancouver",
                "America/Los_Angeles",
                "2026-12-25T13:30:00-07:00",
                "YukonSt",
            ),
            (
                "America/Edmonton",
                "America/Denver",
                "2026-12-25T13:30:00-06:00",
                "CentralAmericaSt",
            ),
        ] {
            let system = jiff::tz::TimeZone::get(name).unwrap();
            let changed = system.to_offset(at(2027, 1, 15)) == system.to_offset(at(2027, 7, 15));
            // (Which way this run took, and the tzdata it had: since 2026b
            // the zone must have changed.)
            let version = std::fs::read_to_string(format!(
                "{}/tzdata.zi",
                std::env::var("TZDIR").unwrap_or_else(|_| "/usr/share/zoneinfo".into())
            ))
            .ok()
            .and_then(|t| {
                t.lines()
                    .next()
                    .and_then(|l| l.strip_prefix("# version "))
                    .map(str::to_string)
            })
            .unwrap_or_default();
            eprintln!("tz-branch: {name} changed={changed} tzdata={version:?}");
            assert!(
                changed || version.is_empty() || version.as_str() < "2026b",
                "{name}: tzdata {version} has 2026's change, the zone doesn't"
            );
            let off = system.to_offset(at(2027, 1, 15));
            let start = if changed {
                start.to_string()
            } else {
                crate::clock::format(
                    &crate::clock::parse_instant(start)
                        .unwrap()
                        .to_zoned_datetime(system.clone()),
                    "%Y-%m-%dT%H:%M:%S%:z",
                )
            };
            let mut w = form(&start, &start, key(mailbox));
            w.recurrence = Some(weekly.clone());
            let sent = super::in_event_zone(&w, &system).unwrap();
            if !changed {
                assert_eq!(sent.time_zone, key(mailbox), "{name}: tzdata before 2026b");
                continue;
            }
            assert_eq!(sent.time_zone, new_key, "{name}");
            let zone = crate::api::events_tz::zone_for_key(new_key).unwrap();
            for (y, m) in [(2027, 1), (2027, 4), (2027, 7)] {
                assert_eq!(zone.to_offset(at(y, m, 15)), off, "{name} {y}-{m}");
            }
            assert_eq!(sent.start, start);
        }
        // A zone whose chosen key has its offsets at the start but not over
        // the whole span: summer time a week after Pacific's (a POSIX rule,
        // no IANA name; keeps_same_time_from falls back to a key with its
        // January and July offsets). No other key is tried: a weekly series
        // through March is refused; a single meeting in the week the two
        // differ goes at its moment in the mailbox's zone; one in December
        // keeps the chosen key.
        let late = jiff::tz::TimeZone::posix("XST8XDT,M3.3.0,M11.1.0").unwrap();
        let mut w = form(
            "2027-01-08T10:00:00-08:00",
            "2027-01-08T10:30:00-08:00",
            key("America/New_York"),
        );
        w.recurrence = Some(weekly.clone());
        let refused = super::in_event_zone(&w, &late).unwrap_err().to_string();
        assert!(refused.contains("Nothing was sent"), "{refused}");
        let march = form(
            "2027-03-16T10:00:00-08:00",
            "2027-03-16T10:30:00-08:00",
            key("America/New_York"),
        );
        let one = super::in_event_zone(&march, &late).unwrap();
        assert_eq!(one.time_zone, key("America/New_York"));
        assert_eq!(one.start, "2027-03-16T14:00:00-04:00");
        let december = form(
            "2026-12-29T10:00:00-08:00",
            "2026-12-29T10:30:00-08:00",
            key("America/New_York"),
        );
        let one = super::in_event_zone(&december, &late).unwrap();
        let chosen = crate::api::events_tz::zone_for_key(&one.time_zone).unwrap();
        assert_eq!(chosen.to_offset(at(2026, 12, 29)), jiff::tz::offset(-8));
        assert_eq!(one.start, "2026-12-29T10:00:00-08:00");
    }

    /// The form's offset is Qt's when it was filled in; the system's zone
    /// can change while OST runs (a laptop that sets it by itself): the
    /// meeting keeps its moment, and a repeat, whose weekdays were the old
    /// zone's, is refused.
    #[test]
    fn a_new_meeting_keeps_its_moment_when_the_systems_zone_changed() {
        let pacific = jiff::tz::TimeZone::get("America/Los_Angeles").unwrap();
        let key = crate::api::events_tz::teams_key("America/Los_Angeles").unwrap();
        let mut f = super::MeetingForm {
            subject: "tz".into(),
            start: "2026-12-25T13:30:00-05:00".into(),
            end: "2026-12-25T14:00:00-05:00".into(),
            time_zone: key.into(),
            ..Default::default()
        };
        let sent = super::in_event_zone(&f, &pacific).unwrap();
        assert_eq!(sent.time_zone, key);
        assert_eq!(sent.start, "2026-12-25T10:30:00-08:00");
        assert_eq!(sent.end, "2026-12-25T11:00:00-08:00");
        f.recurrence = Some(serde_json::json!({
            "pattern": { "patternType": 1, "interval": 1, "daysOfWeek": ["Friday"] },
            "range": { "startDate": "2026-12-25" }
        }));
        let refused = super::in_event_zone(&f, &pacific).unwrap_err().to_string();
        assert!(refused.contains("time zone changed"), "{refused}");
        // A system on UTC: "UTC", as the middle tier's event always named it;
        // the mailbox's own "Utc" as it is.
        let mut u = super::MeetingForm {
            start: "2026-12-25T13:30:00+00:00".into(),
            end: "2026-12-25T14:00:00+00:00".into(),
            time_zone: key.into(),
            ..Default::default()
        };
        let utc = jiff::tz::TimeZone::get("Etc/UTC").unwrap();
        assert_eq!(super::in_event_zone(&u, &utc).unwrap().time_zone, "UTC");
        u.time_zone = "Utc".into();
        assert!(matches!(
            super::in_event_zone(&u, &utc).unwrap(),
            std::borrow::Cow::Borrowed(_)
        ));
        // A form in UTC ("Z", as a harness's toISOString) for a Pacific
        // mailbox on a Pacific system: its moment, in the system's key. (The
        // middle tier read "03:12:52" as Pacific's: an invited person's copy
        // 8 hours late, 2026-12-25.)
        let z = super::MeetingForm {
            start: "2026-12-25T03:12:52.000Z".into(),
            end: "2026-12-25T03:42:52.000Z".into(),
            time_zone: key.into(),
            ..Default::default()
        };
        let sent = super::in_event_zone(&z, &pacific).unwrap();
        assert_eq!(
            (
                sent.time_zone.as_str(),
                sent.start.as_str(),
                sent.end.as_str()
            ),
            (
                key,
                "2026-12-24T19:12:52-08:00",
                "2026-12-24T19:42:52-08:00"
            )
        );
    }

    /// A personal account's all-day events are their own dates (floating
    /// local midnights), not UTC instants a day early in the Americas.
    #[test]
    fn personal_all_day_events_float() {
        let v = serde_json::json!({"value": [
            {"objectId": "A", "isAllDayEvent": true, "startTime": "2026-11-27T00:00:00+00:00", "endTime": "2026-11-28T00:00:00+00:00"},
            {"objectId": "B", "isAllDay": true, "startTime": "2026-11-27T00:00:00-08:00", "endTime": "2026-11-29T00:00:00-08:00"},
            {"objectId": "C", "startTime": "2026-11-27T19:00:00+00:00", "endTime": "2026-11-27T19:30:00+00:00"}
        ]});
        let e = super::parse_mt_events(&v);
        assert!(e[0].is_all_day && e[1].is_all_day && !e[2].is_all_day);
        assert_eq!(e[0].start_utc, "2026-11-27T00:00:00");
        assert_eq!(e[0].end_utc, "2026-11-28T00:00:00");
        assert_eq!(e[1].start_utc, "2026-11-27T00:00:00");
        assert_eq!(e[1].end_utc, "2026-11-29T00:00:00");
        assert_eq!(e[2].start_utc, "2026-11-27T19:00:00Z");
        // A local midnight sent in UTC: the date here.
        let here = crate::clock::local_single(
            jiff::civil::date(2026, 11, 27).to_datetime(jiff::civil::Time::midnight()),
        )
        .unwrap();
        let sent = crate::clock::format(here.timestamp(), "%Y-%m-%dT%H:%M:%S+00:00");
        assert_eq!(super::all_day_date(&sent), "2026-11-27T00:00:00");
    }

    /// Only an answer is kept for the mailbox's zone.
    #[test]
    fn mailbox_zone_needs_an_answer() {
        let z = |v: serde_json::Value| super::mailbox_zone_of(&v);
        assert_eq!(
            z(serde_json::json!({"value": "Pacific Standard Time"})).as_deref(),
            Some("Pacific Standard Time")
        );
        assert_eq!(z(serde_json::json!({"value": ""})), None);
        assert_eq!(z(serde_json::json!({"error": {"code": "x"}})), None);
    }

    /// Any calendar's iCalUId reads (Google's and Zoom's carry `@`, `-`
    /// and `.`), encoded into Graph's filter.
    #[test]
    fn ical_uids_from_any_calendar() {
        let hex = "040000008200E00074C5B7101A82E00800000000";
        assert_eq!(
            super::ical_uid_filter(hex).unwrap(),
            format!("iCalUId%20eq%20%27{hex}%27")
        );
        assert_eq!(
            super::ical_uid_filter("7kq1-2b_c.d@google.com").unwrap(),
            "iCalUId%20eq%20%277kq1-2b_c.d%40google.com%27"
        );
        assert_eq!(
            super::ical_uid_filter("a+b's").unwrap(),
            "iCalUId%20eq%20%27a%2Bb%27%27s%27"
        );
        assert!(super::ical_uid_filter("").is_err());
        assert!(super::ical_uid_filter("a\nb").is_err());
        assert!(!super::ical_uid_ok(".."));
    }

    #[test]
    fn forwarding_needs_someone() {
        assert!(super::forward_attendees(&[]).is_err());
        let p = super::forward_attendees(&[super::ForwardTo {
            address: "ost-test3@scnetsolutions.com".into(),
            name: "OST Test 3".into(),
        }])
        .unwrap();
        assert_eq!(
            p,
            [
                serde_json::json!({"address": "ost-test3@scnetsolutions.com", "name": "OST Test 3", "type": "Required"})
            ]
        );
    }
    #[test]
    fn a_team_calendar_event_is_read_from_its_group() {
        let g = "0f8b0c54-3b5d-4e8f-9a2e-1c2d3e4f5a6b";
        assert_eq!(
            super::event_path_in(&format!("group:{g}"), "AAMkAG=").unwrap(),
            format!("/groups/{g}/events/AAMkAG=")
        );
        assert_eq!(
            super::event_path_in("", "AAMkAG=").unwrap(),
            "/me/events/AAMkAG="
        );
        assert!(super::event_path_in("group:../x", "AAMkAG=").is_err());
        assert!(super::event_path_in(&format!("group:{g}"), "../x").is_err());
    }
    #[test]
    fn event_ids_are_checked_before_use_in_paths() {
        assert!(super::event_path_id("AAMkADg0ODhl_-=").is_ok());
        assert!(super::event_path_id("../me/drive").is_err());
        assert!(super::event_path_id("").is_err());
    }

    #[test]
    fn new_event_bodies_are_teams_meetings_in_utc() {
        let b = super::new_event_body(
            "Sync",
            "2026-11-06T15:00:00Z",
            "2026-11-06T15:30:00Z",
            &["a@example.com".into(), "nonsense".into()],
            true,
        )
        .unwrap();
        assert_eq!(b["start"]["dateTime"], "2026-11-06T15:00:00");
        assert_eq!(b["start"]["timeZone"], "UTC");
        assert_eq!(b["isOnlineMeeting"], true);
        assert_eq!(b["attendees"].as_array().unwrap().len(), 1);
        assert!(super::new_event_body("x", "garbage", "2026-11-06T15:30:00Z", &[], false).is_err());
    }

    use super::*;

    #[test]
    fn parses_graph_events_as_utc() {
        let v = serde_json::json!({"value": [{
            "id": "e1", "subject": "Standup",
            "start": {"dateTime": "2026-11-05T15:00:00.0000000", "timeZone": "UTC"},
            "end": {"dateTime": "2026-11-05T15:30:00.0000000", "timeZone": "UTC"},
            "isAllDay": false, "location": {"displayName": "Room 1"},
            "organizer": {"emailAddress": {"name": "Ada"}},
            "isOnlineMeeting": true, "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/x"},
            "showAs": "busy"
        }]});
        let e = &parse_events(&v)[0];
        assert_eq!(e.start_utc, "2026-11-05T15:00:00Z");
        assert_eq!(e.end_utc, "2026-11-05T15:30:00Z");
        assert_eq!(e.organizer, "Ada");
        assert!(e.join_url.as_deref().unwrap().contains("meetup-join"));
    }

    #[test]
    fn calendar_settings_are_read_as_outlook_keeps_them() {
        // OutlookCloudSettings: a JSON setting's value is a string.
        let v = serde_json::json!([{"name": "calendar_filters", "type": "Json", "value": "[[\"Reservations\",[\"Desk\"]]]"}]);
        assert_eq!(
            cloud_setting_value(&v, "calendar_filters").unwrap(),
            serde_json::json!([["Reservations", ["Desk"]]])
        );
        assert!(cloud_setting_value(&v, "calendar_apptreminders").is_none());
        // Outlook options: CalendarSurfaceOptions is feature 15.
        assert!(is_surface_options(
            &serde_json::json!({"feature": 15, "timeScaleSetting": 30})
        ));
        assert!(!is_surface_options(&serde_json::json!({"feature": 2})));
    }

    #[test]
    fn proposals_come_from_the_attendees_proposed_time() {
        let v = serde_json::json!({"value": [{"id": "x", "attendees": [{"emailAddress": {"name": "OST Test 3", "address": "t3@x"}, "type": "required",
            "status": {"response": "tentativelyAccepted"},
            "proposedNewTime": {"start": {"dateTime": "2026-11-20T18:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2026-11-20T18:30:00.0000000", "timeZone": "UTC"}}},
            {"emailAddress": {"name": "B", "address": "b@x"}, "type": "required", "status": {"response": "accepted"}}], "isDraft": true}]});
        let e = &parse_events(&v)[0];
        assert!(e.is_draft);
        assert_eq!(e.attendees[0].proposed_start, "2026-11-20T18:00:00Z");
        assert_eq!(e.attendees[0].proposed_end, "2026-11-20T18:30:00Z");
        assert!(e.attendees[1].proposed_start.is_empty());
    }

    #[tokio::test]
    async fn calendar_view_reads_past_its_first_250_events() {
        // Q29: Graph pages a calendarView at $top=250; the rest come by
        // @odata.nextLink (on the same Graph address only).
        let rows = |from: usize, n: usize| -> Vec<serde_json::Value> {
            (from..from + n)
                .map(|i| serde_json::json!({"id": format!("E{i}"), "subject": format!("S{i}")}))
                .collect()
        };
        let next = |skip: usize| {
            format!(
                "{}/me/calendarView?startDateTime=a&endDateTime=b&$skip={skip}",
                crate::api::drive::GRAPH_V1
            )
        };
        let first = serde_json::json!({"value": rows(0, 250), "@odata.nextLink": next(250)});
        let asked = std::cell::RefCell::new(Vec::new());
        let v = view_pages(first, |p: String| {
            asked.borrow_mut().push(p.clone());
            let skip: usize = p.rsplit('=').next().unwrap().parse().unwrap();
            let page = if skip == 250 {
                serde_json::json!({"value": rows(250, 250), "@odata.nextLink": next(500)})
            } else {
                serde_json::json!({"value": rows(500, 12)})
            };
            async move { Ok(page) }
        })
        .await;
        let events = parse_events(&v);
        assert_eq!(events.len(), 512);
        assert_eq!(events[511].id, "E511");
        assert_eq!(
            asked.borrow().as_slice(),
            [
                "/me/calendarView?startDateTime=a&endDateTime=b&$skip=250",
                "/me/calendarView?startDateTime=a&endDateTime=b&$skip=500"
            ]
        );
        // A link to anywhere else isn't followed (the token stays on Graph).
        let first =
            serde_json::json!({"value": rows(0, 1), "@odata.nextLink": "https://evil.example/x"});
        let v = view_pages(first, |_| async { anyhow::bail!("followed") }).await;
        assert_eq!(parse_events(&v).len(), 1);
    }

    #[test]
    fn outlook_items_fill_what_graph_lacks() {
        let mut events =
            parse_events(&serde_json::json!({"value": [{"id": "AAkALg_x-y", "subject": "Hold"}]}));
        let mut items = std::collections::HashMap::new();
        items.insert(ews_id("AAkALg_x-y"), serde_json::json!({"IsMeeting": true, "EventPollMetadata": "Type:AttendeeHold|VoteType:Yes|HoldId:1",
            "CalendarEventClassifications": ["DeskBooking"], "RequestedAttendanceMode": "InPersonRequired", "Charm": "Plane"}));
        merge_outlook_items(&mut events, &items);
        let e = &events[0];
        assert_eq!(e.is_meeting, Some(true));
        assert_eq!(
            (e.poll_hold.as_str(), e.poll_vote.as_str()),
            ("AttendeeHold", "Yes")
        );
        assert!(e.is_desk_booking);
        assert_eq!(e.attendance_mode, "InPersonRequired");
        assert_eq!(e.charm, "Plane");
        // An event made in Outlook's form (Teams' New event): its view's
        // CharmId, Charm "None" (GetCalendarView, 2026-11-24).
        items.insert(
            ews_id("AAkALg_x-y"),
            serde_json::json!({"Charm": "None", "CharmId": 57}),
        );
        merge_outlook_items(&mut events, &items);
        assert_eq!(events[0].charm, "57");
        items.insert(
            ews_id("AAkALg_x-y"),
            serde_json::json!({"Charm": "None", "CharmId": 0}),
        );
        merge_outlook_items(&mut events, &items);
        assert_eq!(events[0].charm, "");
    }

    #[test]
    fn a_proposal_goes_in_the_answer_as_local_times() {
        let b = respond_body("AAMk=", "Tentative", 0, true, "", "Pacific Standard Time");
        assert_eq!(b["Body"]["ProposedStartTime"], "");
        assert!(
            ows_path_ok("ows/v1/SaveCalendarView")
                && !ows_path_ok("/ows/x")
                && !ows_path_ok("ows/../owa")
        );
    }
}

/// An Outlook web service path OST may ask for (`ows/…`, relative).
fn ows_path_ok(path: &str) -> bool {
    !(path.starts_with('/')
        || path.contains("..")
        || !(path.starts_with("ows/") || path == WORK_PLAN_GATEWAY))
}

/// Outlook's GraphQL gateway, where the hosted calendar reads and sets your
/// work plan (flexible working hours).
const WORK_PLAN_GATEWAY: &str = "outlookgatewayb2/graphql";

/// The hosted calendar's work-plan view query (read from Teams on the web,
/// 2026-12-09): each working-hours segment in the range with its work
/// location.
const WORK_PLAN_QUERY: &str = "query WorkingHours($request: GetFlexibleWorkingHoursViewRequest!) {\n  flexibleWorkingHoursView(request: $request) {\n    segments {\n      ...workingHoursView\n      __typename\n    }\n    __typename\n  }\n}\n\nfragment workingHoursView on FlexibleWorkingHoursView {\n  id\n  workLocationType\n  start {\n    dateTime\n    timeZone {\n      name\n      __typename\n    }\n    __typename\n  }\n  end {\n    dateTime\n    timeZone {\n      name\n      __typename\n    }\n    __typename\n  }\n  occurrenceDetails {\n    seriesId\n    seriesMasterId\n    __typename\n  }\n  workLocationDetails {\n    id\n    idType\n    displayName\n    annotation\n    locationType\n    locationUri\n    locationSource\n    __typename\n  }\n  subject\n  isAllDay\n  __typename\n}\n";

/// Its mutation: one day's segment set to a work location.
const WORK_LOCATION_MUTATION: &str = "mutation UpdateFlexibleWorkingHoursLocationForEmployee($input: UpdateFlexibleWorkingHoursRequest!) {\n  updateFlexibleWorkingHours(request: $input) {\n    segment {\n      id\n      workLocationType\n      __typename\n    }\n    __typename\n  }\n}\n";

/// Your work plan for a range (the calendar's day headers: "My work plan:
/// Office", Remote, or Add work location): `[{id, start, end, type,
/// seriesId, seriesMasterId, timeZone}]`, `type` Outlook's
/// workLocationType (Unspecified, Office, Remote, TimeOff…).
pub async fn work_plan(mailbox: &str, start: &str, end: &str) -> Result<serde_json::Value> {
    let body = serde_json::json!([{
        "operationName": "WorkingHours",
        "variables": { "request": { "mailboxId": mailbox, "startView": start, "endView": end } },
        "query": WORK_PLAN_QUERY,
    }]);
    let v = ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await?;
    Ok(work_plan_segments(&v))
}

/// Who's planned in the office that day (the work plan card's row, Teams
/// on the web 2026-12-09): Places' suggested collaborators
/// (`GetCollaborators`, Suggested, 40), then their work plans for the day
/// (`GetScheduleWithLocationFWH`, WorkPlansOnly); those with an Office
/// segment that day, by address.
pub async fn office_colleagues(
    mailbox: &str,
    me: &str,
    start: &str,
    end: &str,
    zone: &str,
) -> Result<Vec<String>> {
    let at = |t: &str| serde_json::json!({ "dateTime": t, "timeZone": { "name": zone } });
    let people = collaborators(mailbox, start, zone).await?;
    if people.is_empty() {
        return Ok(Vec::new());
    }
    let body = serde_json::json!([{
        "operationName": "GetScheduleWithLocationFWH",
        "variables": { "input": { "userId": me, "availabilityViewInterval": 30, "startTime": at(start), "endTime": at(end),
            "schedules": people, "viewType": "WorkPlansOnly" } },
        "query": SCHEDULE_FWH_QUERY,
    }]);
    let v = ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await?;
    Ok(in_office(&v))
}

/// Places' suggested collaborators for a day (`GetCollaborators`,
/// Suggested, 40), by address.
async fn collaborators(mailbox: &str, start: &str, zone: &str) -> Result<Vec<String>> {
    let at = |t: &str| serde_json::json!({ "dateTime": t, "timeZone": { "name": zone } });
    // (Places names your mailbox by its object id, as the page does.)
    let cfg = crate::config::Config::load().ok();
    let oid = cfg
        .as_ref()
        .and_then(|c| Some(format!("OID:{}@{}", c.object_id()?, c.tenant_id()?)))
        .unwrap_or_else(|| mailbox.to_string());
    let body = serde_json::json!({
        "operationName": "GetCollaborators",
        "variables": { "input": { "mailboxId": oid, "timeRange": { "start": at(start), "end": at(start) },
            "groupsToInclude": ["Suggested"], "maximumCount": 40 } },
        "query": COLLABORATORS_QUERY,
    });
    let v = ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await?;
    Ok(collaborator_addresses(&v))
}

/// Who's in the office now, for today's card (the hosted calendar's
/// today's peek, read 2026-12-10): your suggested collaborators whose
/// presence work location is Office, as `{address, name, mri, confirmed}`,
/// `confirmed` when it wasn't taken from their plan (checked in or set by
/// hand rather than `ScheduledLocation`), those first. Other days use the
/// plan (`office_colleagues`).
pub async fn office_colleagues_now(
    client: &TeamsClient,
    mailbox: &str,
    start: &str,
    zone: &str,
) -> Result<Vec<serde_json::Value>> {
    let addresses = collaborators(mailbox, start, zone).await?;
    if addresses.is_empty() {
        return Ok(Vec::new());
    }
    let people = colleague_people(client, &addresses).await;
    let mris: Vec<String> = people
        .iter()
        .filter_map(|p| {
            p["mri"]
                .as_str()
                .filter(|m| !m.is_empty())
                .map(str::to_string)
        })
        .collect();
    let presences = super::presence::get_presences(client.http(), &mris).await?;
    let now = in_office_now(&people, &presences);
    tracing::debug!(
        collaborators = addresses.len(),
        with_ids = mris.len(),
        presences = presences.len(),
        locations = ?presences.iter().map(|p| format!("{}/{}", p.work_location, p.work_location_source)).collect::<Vec<_>>(),
        in_office = now.len(),
        "today's office"
    );
    Ok(now)
}

/// The people whose presence says they're in the office, confirmed first.
pub(crate) fn in_office_now(
    people: &[serde_json::Value],
    presences: &[super::presence::UserPresence],
) -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = people
        .iter()
        .filter_map(|p| {
            let mri = p["mri"].as_str()?;
            let pr = presences.iter().find(|x| x.mri.eq_ignore_ascii_case(mri))?;
            if pr.work_location != "Office" {
                return None;
            }
            let mut v = p.clone();
            v["confirmed"] = (pr.work_location_source != "ScheduledLocation").into();
            Some(v)
        })
        .collect();
    out.sort_by_key(|v| !v["confirmed"].as_bool().unwrap_or(false));
    out
}

const COLLABORATORS_QUERY: &str = "query GetCollaborators($input: ListCollaboratorsRequest!) {\n  listCollaborators(request: $input) {\n    collaborators {\n      id: mailboxId\n      mailboxId\n      isFavorite\n      suggestedReasons\n      source\n      primarySmtpAddress\n      sortKey\n      __typename\n    }\n    __typename\n  }\n}\n";

const SCHEDULE_FWH_QUERY: &str = "query GetScheduleWithLocationFWH($input: GetScheduleInput) {\n  getSchedule(request: $input) {\n    schedules {\n      availabilityView\n      error {\n        message\n        responseCode\n        diagnosticData\n        __typename\n      }\n      scheduleId\n      workingHours {\n        daysOfWeek\n        startTime\n        endTime\n        timeZone {\n          name\n          __typename\n        }\n        __typename\n      }\n      flexibleWorkingHours {\n        start {\n          dateTime\n          timeZone {\n            name\n            __typename\n          }\n          __typename\n        }\n        end {\n          dateTime\n          timeZone {\n            name\n            __typename\n          }\n          __typename\n        }\n        workLocationType\n        isConfirmed\n        workLocationDetails {\n          id\n          idType\n          displayName\n          annotation\n          locationType\n          locationUri\n          locationSource\n          __typename\n        }\n        __typename\n      }\n      flexibleWorkingHoursError {\n        message\n        responseCode\n        diagnosticData\n        __typename\n      }\n      __typename\n    }\n    __typename\n  }\n}\n";

/// The collaborators' addresses of a GetCollaborators answer.
pub fn collaborator_addresses(v: &serde_json::Value) -> Vec<String> {
    v.pointer("/data/listCollaborators/collaborators")
        .or_else(|| v.pointer("/0/data/listCollaborators/collaborators"))
        .and_then(|c| c.as_array())
        .into_iter()
        .flatten()
        .filter_map(|c| c["primarySmtpAddress"].as_str())
        .filter(|a| a.contains('@'))
        .map(str::to_string)
        .collect()
}

/// Those with an Office segment in a GetScheduleWithLocationFWH answer.
pub fn in_office(v: &serde_json::Value) -> Vec<String> {
    v.pointer("/0/data/getSchedule/schedules")
        .or_else(|| v.pointer("/data/getSchedule/schedules"))
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .filter(|s| {
            s["flexibleWorkingHours"]
                .as_array()
                .is_some_and(|f| f.iter().any(|seg| seg["workLocationType"] == "Office"))
        })
        .filter_map(|s| s["scheduleId"].as_str().map(str::to_string))
        .collect()
}

/// The segments of a WorkingHours answer.
pub fn work_plan_segments(v: &serde_json::Value) -> serde_json::Value {
    let segs = v
        .pointer("/0/data/flexibleWorkingHoursView/segments")
        .or_else(|| v.pointer("/data/flexibleWorkingHoursView/segments"))
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();
    serde_json::Value::Array(
        segs.iter()
            .map(|s| {
                serde_json::json!({
                    "id": s["id"], "type": s["workLocationType"],
                    "start": s["start"]["dateTime"], "end": s["end"]["dateTime"],
                    "timeZone": s["start"]["timeZone"]["name"],
                    "seriesId": s["occurrenceDetails"]["seriesId"],
                    "seriesMasterId": s["occurrenceDetails"]["seriesMasterId"],
                    "place": s["workLocationDetails"]["displayName"],
                })
            })
            .collect(),
    )
}

/// Set one day's work location (the work plan flyout's Office or Remote),
/// as the hosted calendar does: its segment with the new
/// `workLocationType`.
pub async fn set_work_location(mailbox: &str, seg: &serde_json::Value, kind: &str) -> Result<()> {
    if !["Office", "Remote", "Unspecified"].contains(&kind) {
        bail!("Not a work location: {kind}");
    }
    let tz = seg["timeZone"].as_str().unwrap_or("UTC");
    let body = serde_json::json!([{
        "operationName": "UpdateFlexibleWorkingHoursLocationForEmployee",
        "variables": { "input": { "mailboxId": mailbox, "updateDetails": { "segment": {
            "id": seg["id"],
            "start": { "dateTime": seg["start"], "timeZone": { "name": tz } },
            "end": { "dateTime": seg["end"], "timeZone": { "name": tz } },
            "occurrenceDetails": { "seriesId": seg["seriesId"], "seriesMasterId": seg["seriesMasterId"] },
            "workLocationType": kind, "workLocationDetails": null, "subject": "", "isAllDay": false,
        } } } },
        "query": WORK_LOCATION_MUTATION,
    }]);
    let v = ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await?;
    if let Some(e) = v.pointer("/0/errors/0/message").and_then(|m| m.as_str()) {
        bail!("Work location: {e}");
    }
    Ok(())
}

/// The work plan's Set out of office (Teams on the web, 2026-12-09): its
/// Out of office box saves a TimeOff segment for whole days, as
/// `UpdateFlexibleWorkingHoursLocationForEmployee` with no id, the days'
/// start and end in your zone, the title as its subject and `isAllDay`.
pub async fn set_time_off(
    mailbox: &str,
    start: &str,
    end: &str,
    zone: &str,
    subject: &str,
) -> Result<()> {
    let body = time_off_body(mailbox, start, end, zone, subject)?;
    let v = ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await?;
    if let Some(e) = v.pointer("/0/errors/0/message").and_then(|m| m.as_str()) {
        bail!("Out of office: {e}");
    }
    Ok(())
}

pub(crate) fn time_off_body(
    mailbox: &str,
    start: &str,
    end: &str,
    zone: &str,
    subject: &str,
) -> Result<serde_json::Value> {
    for t in [start, end] {
        crate::clock::parse_rfc3339(t).with_context(|| format!("Not a time: {t}"))?;
    }
    anyhow::ensure!(!zone.is_empty() && zone.len() < 100, "Not a time zone");
    Ok(serde_json::json!([{
        "operationName": "UpdateFlexibleWorkingHoursLocationForEmployee",
        "variables": { "input": { "mailboxId": mailbox, "updateDetails": { "segment": {
            "id": "",
            "start": { "dateTime": start, "timeZone": { "name": zone } },
            "end": { "dateTime": end, "timeZone": { "name": zone } },
            "workLocationType": "TimeOff", "workLocationDetails": null, "subject": subject.trim(), "isAllDay": true,
        } } } },
        "query": WORK_LOCATION_MUTATION,
    }]))
}

/// Your recurring work plan (Calendar settings ▸ Work hours and location,
/// one weekly segment per work day): `[{id, day, type, start, end,
/// timeZone}]`, `day` the weekday's English name, `type` Outlook's
/// workLocationType. Teams on the web reads it with
/// `RecurringFlexibleWorkingHoursQuery` (2026-12-10).
pub async fn recurring_work_plan(mailbox: &str) -> Result<serde_json::Value> {
    let body = serde_json::json!([{
        "operationName": "RecurringFlexibleWorkingHoursQuery",
        "variables": { "input": { "mailboxId": mailbox } },
        "query": RECURRING_PLAN_QUERY,
    }]);
    let v = ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await?;
    if let Some(e) = v.pointer("/0/errors/0/message").and_then(|m| m.as_str()) {
        bail!("Work plan: {e}");
    }
    Ok(recurring_segments(&v))
}

const RECURRING_PLAN_QUERY: &str = "query RecurringFlexibleWorkingHoursQuery($input: ListFlexibleWorkingHoursRequest!) {\n  flexibleWorkingHours(request: $input) {\n    segments {\n      id\n      start {\n        dateTime\n        timeZone {\n          name\n        }\n      }\n      end {\n        dateTime\n        timeZone {\n          name\n        }\n      }\n      workLocationType\n      recurrenceDetailsWH {\n        recurrence {\n          recurrencePattern {\n            weeklyRecurrencePattern {\n              interval\n              firstDayOfWeek\n              daysOfWeek\n            }\n          }\n        }\n      }\n    }\n  }\n}\n";

/// The segments of a RecurringFlexibleWorkingHoursQuery answer.
pub fn recurring_segments(v: &serde_json::Value) -> serde_json::Value {
    let segs = v
        .pointer("/0/data/flexibleWorkingHours/segments")
        .or_else(|| v.pointer("/data/flexibleWorkingHours/segments"))
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();
    serde_json::Value::Array(
        segs.iter()
            .filter_map(|s| {
                let week = &s["recurrenceDetailsWH"]["recurrence"]["recurrencePattern"]["weeklyRecurrencePattern"];
                Some(serde_json::json!({
                    "id": s["id"].as_str()?, "day": week["daysOfWeek"][0].as_str()?,
                    "firstDayOfWeek": week["firstDayOfWeek"].as_str().unwrap_or("Sunday"),
                    "type": s["workLocationType"], "start": s["start"]["dateTime"], "end": s["end"]["dateTime"],
                    "timeZone": s["start"]["timeZone"]["name"],
                }))
            })
            .collect(),
    )
}

/// Whether the work plan's day button opens "Which days do you usually go
/// to the office?" rather than the day's plan: you have work days but none
/// has a location yet (the hosted calendar's own test, 2026-12-10).
pub fn plan_needs_setup(recurring: &serde_json::Value) -> bool {
    recurring
        .as_array()
        .is_some_and(|r| !r.is_empty() && r.iter().all(|s| s["type"] == "Unspecified"))
}

/// Save a recurring plan (the onboarding's Set plan or Confirm): each work
/// day's weekly segment with its new location, one
/// `UpdateFlexibleWorkingHours` each, as Teams on the web does
/// (2026-12-10). `kinds` maps a weekday's name to Office or Remote.
pub async fn set_recurring_plan(
    mailbox: &str,
    recurring: &serde_json::Value,
    kinds: &serde_json::Value,
) -> Result<()> {
    // (Every day is tried; a failure is reported once all have been, so a
    // retry finds the rest saved.)
    let mut failed = Vec::new();
    for seg in recurring.as_array().into_iter().flatten() {
        let Some(day) = seg["day"].as_str() else {
            continue;
        };
        let Some(kind) = kinds[day].as_str() else {
            continue;
        };
        let done = match recurring_update_body(mailbox, seg, kind) {
            Ok(body) => match ows(reqwest::Method::POST, WORK_PLAN_GATEWAY, Some(&body)).await {
                Ok(v) => v
                    .pointer("/0/errors/0/message")
                    .and_then(|m| m.as_str())
                    .map(|e| e.to_string()),
                Err(e) => Some(format!("{e:#}")),
            },
            Err(e) => Some(format!("{e:#}")),
        };
        if let Some(e) = done {
            failed.push(format!("{day}: {e}"));
        }
    }
    if !failed.is_empty() {
        bail!("Work plan: {}", failed.join("; "));
    }
    Ok(())
}

/// One recurring day's `UpdateFlexibleWorkingHours`.
pub(crate) fn recurring_update_body(
    mailbox: &str,
    seg: &serde_json::Value,
    kind: &str,
) -> Result<serde_json::Value> {
    if !["Office", "Remote", "Unspecified"].contains(&kind) {
        bail!("Not a work location: {kind}");
    }
    let (Some(id), Some(day)) = (seg["id"].as_str(), seg["day"].as_str()) else {
        bail!("Not a work plan day");
    };
    let tz = seg["timeZone"].as_str().unwrap_or("UTC");
    Ok(serde_json::json!([{
        "operationName": "UpdateFlexibleWorkingHours",
        "variables": { "input": { "mailboxId": mailbox, "updateDetails": { "segment": {
            "id": id,
            "start": { "dateTime": seg["start"], "timeZone": { "name": tz } },
            "end": { "dateTime": seg["end"], "timeZone": { "name": tz } },
            "workLocationType": kind,
            "recurrenceDetailsWH": {
                "recurrence": { "recurrencePattern": { "weeklyRecurrencePattern": {
                    "firstDayOfWeek": seg["firstDayOfWeek"].as_str().unwrap_or("Sunday"), "daysOfWeek": [day], "interval": 1 } } },
                "timeZone": { "name": tz },
            },
            "workLocationDetails": null,
        } } } },
        "query": RECURRING_PLAN_MUTATION,
    }]))
}

const RECURRING_PLAN_MUTATION: &str = "mutation UpdateFlexibleWorkingHours($input: UpdateFlexibleWorkingHoursRequest!) {\n  updateFlexibleWorkingHours(request: $input) {\n    segment {\n      id\n      __typename\n    }\n    __typename\n  }\n}\n";

/// The people planned in the office, for the work plan card's avatars:
/// `[{address, name, mri}]`, their names and ids from Graph (20 to a
/// `$batch`); someone Graph doesn't know keeps their address as the name.
pub async fn colleague_people(
    client: &TeamsClient,
    addresses: &[String],
) -> Vec<serde_json::Value> {
    let addresses: Vec<String> = addresses.iter().take(40).cloned().collect();
    let paths: Vec<String> = addresses
        .iter()
        .map(|a| format!("/users/{}?$select=id,displayName", path_segment(a)))
        .collect();
    let users = super::drive_speed::graph_gets(client, &paths).await;
    people_of(&addresses, &users)
}

/// A URL path segment: anything but letters, digits and `-._~@` percent-encoded
/// (an address may hold `'` or `+`).
pub(crate) fn path_segment(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~@".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Addresses and their Graph users (in the same order) as `{address, name, mri}`.
pub(crate) fn people_of(
    addresses: &[String],
    users: &[Option<serde_json::Value>],
) -> Vec<serde_json::Value> {
    addresses
        .iter()
        .take(40)
        .enumerate()
        .map(|(i, a)| {
            let u = users.get(i).and_then(|u| u.as_ref());
            let name = u
                .and_then(|u| u["displayName"].as_str())
                .filter(|n| !n.is_empty())
                .unwrap_or(a);
            let mri = u
                .and_then(|u| u["id"].as_str())
                .map(|id| format!("8:orgid:{id}"))
                .unwrap_or_default();
            serde_json::json!({ "address": a, "name": name, "mri": mri })
        })
        .collect()
}

/// The calendar's weather (Calendar settings ▸ Weather: `WeatherEnabled`,
/// `WeatherUnit` 1 Celsius / 2 Fahrenheit, `WeatherLocations`): Outlook's
/// forecast service for the first location, five days (Teams on the web,
/// 2026-12-09: `ows/beta/WeatherService/forecast` `{service: "summary",
/// days: 5, units, ids, locale}`), when `enabled` (Teams' gate). `{now: {temp, cap, icon}, days: [{date,
/// hi, lo, cap, icon, precip}], unit, place}`.
pub async fn weather(weather: &serde_json::Value) -> Result<serde_json::Value> {
    let loc = &weather["locations"][0];
    // (Only where Teams would offer it: no request, no place sent, otherwise.
    // This run's gate is read here too, where every forecast request goes
    // through: `enabled` comes from the view, and a device's copy of the
    // week saved by an earlier run can say enabled where this run's gate is
    // shut, or not read yet.)
    if weather["enabled"].as_bool() != Some(true)
        || loc.is_null()
        || !weather_gate().is_some_and(|g| g.allows())
    {
        return Ok(serde_json::Value::Null);
    }
    let units = if weather["unit"].as_u64() == Some(1) {
        "C"
    } else {
        "F"
    };
    let num = |k: &str| {
        loc[k]
            .as_str()
            .and_then(|x| x.parse::<f64>().ok())
            .or_else(|| loc[k].as_f64())
            .unwrap_or(0.0)
    };
    let body = serde_json::json!({
        "service": "summary", "days": 5, "units": units,
        "ids": [{ "__type": "WeatherLocationId:#Exchange", "Longitude": num("Longitude"), "Latitude": num("Latitude"),
                  "Name": loc["Name"], "EntityId": loc["LocationId"] }],
        "locale": "en-US",
    });
    let v = ows(
        reqwest::Method::POST,
        "ows/beta/WeatherService/forecast",
        Some(&body),
    )
    .await?;
    Ok(weather_summary(&v, units))
}

/// The forecast answer in the calendar's terms.
pub fn weather_summary(v: &serde_json::Value, units: &str) -> serde_json::Value {
    let w = &v["WeatherLocations"][0];
    let c = &w["Conditions"];
    let days: Vec<serde_json::Value> = w["MultidayForecast"]["days"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| serde_json::json!({
            "date": d["valid"].as_str().unwrap_or_default().get(..10).unwrap_or_default(),
            "hi": d["tempHi"], "lo": d["tempLo"], "cap": d["cap"], "icon": d["icon"], "precip": d["precip"],
        }))
        .collect();
    serde_json::json!({
        "now": { "temp": c["temp"], "cap": c["cap"], "icon": c["icon"] },
        "days": days, "unit": units, "place": w["Id"]["Name"],
    })
}

#[cfg(test)]
#[path = "calendar_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "calendar_groups_net_tests.rs"]
mod groups_net_tests;

#[cfg(test)]
#[path = "calendar_invitees_net_tests.rs"]
mod invitees_net_tests;

#[cfg(test)]
#[path = "calendar_team_event_tests.rs"]
mod team_event_tests;

#[cfg(test)]
#[path = "calendar_moved_start_tests.rs"]
mod moved_start_tests;

#[cfg(test)]
#[path = "calendar_kept_rule_tests.rs"]
mod kept_rule_tests;

#[cfg(test)]
#[path = "calendar_other_calendar_tests.rs"]
mod other_calendar_tests;

#[cfg(test)]
#[path = "calendar_cal52_pin_tests.rs"]
mod cal52_pin_tests;
#[cfg(test)]
#[path = "calendar_event_zone_tests.rs"]
mod event_zone_tests;
#[cfg(test)]
#[path = "calendar_range_start_tests.rs"]
mod range_start_tests;
