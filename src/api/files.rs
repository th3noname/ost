// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Files in chats, as Teams does them: the sender uploads to their own
//! OneDrive ("Microsoft Teams Chat Files"), shares the file with the chat's
//! members, and posts the message with a `properties.files` record. The
//! record format here mirrors what the Teams desktop client sends. (A
//! channel's files go to the channel's folder: `channel_upload`.)

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

use super::client::TeamsClient;

/// Teams' folder for files shared in chats.
const CHAT_FILES_FOLDER: &str = "Microsoft Teams Chat Files";
/// Graph's limit for a single-request upload; larger files use a session.
const SIMPLE_UPLOAD_MAX: usize = 4 * 1024 * 1024;
/// Upload session chunk: a multiple of 320 KiB, as Graph requires.
const CHUNK: usize = 16 * 320 * 1024;
/// The largest file OST will send.
pub const MAX_FILE_BYTES: u64 = 250 * 1024 * 1024;

/// A file attached to a message.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileAttachment {
    pub name: String,
    /// Extension, e.g. "txt", "docx".
    pub file_type: String,
    /// The file in its owner's OneDrive/SharePoint.
    pub object_url: String,
    /// A sharing link, when the sender made one.
    pub share_url: String,
    /// A deeplink's target: the channel tab it links ("tab::…"; Teams'
    /// tab conversation post links its tab this way).
    #[serde(default)]
    pub item_id: String,
    /// Where it lives, as Teams' card says under the name ("personal >
    /// ost-test1_…", "{team} > {channel}"); empty when the record has no
    /// breadcrumbs.
    #[serde(default)]
    pub location: String,
    /// Its SharePoint site ("https://…/personal/…"), for Favorite.
    #[serde(default)]
    pub site_url: String,
    /// A picture's preview in the media store (Teams free records its
    /// `imgo` view in `filePreview`), and its size; empty otherwise.
    #[serde(default)]
    pub preview_url: String,
    #[serde(default)]
    pub preview_width: u32,
    #[serde(default)]
    pub preview_height: u32,
    /// The preview, cached on this device (a file URL), once loaded.
    #[serde(default)]
    pub preview_local: String,
    /// Graph's id for the sharing link (`u!…`), when the record has one.
    #[serde(default)]
    pub share_id: String,
}

/// Teams' location line under a file's name (FileChicletBreadcrumbs):
/// "{team} > {channel}"; a SharePoint list names its team alone unless it
/// is in your OneDrive ("personal"); nothing without both names.
pub fn location(crumbs: &serde_json::Value, kind: &str) -> String {
    let get = |k: &str| crumbs.get(k).and_then(|v| v.as_str()).unwrap_or_default();
    let (team, channel) = (get("sourceTeamName"), get("sourceChannelName"));
    if team.is_empty() || channel.is_empty() {
        return String::new();
    }
    if matches!(kind, "splist" | "splistplaylist") && team != "personal" {
        return team.to_string();
    }
    format!("{team} > {channel}")
}

/// The attachments in a message's `properties.files` (JSON text or array).
pub fn parse_files(files: &serde_json::Value) -> Vec<FileAttachment> {
    let list = match files {
        serde_json::Value::String(s) => {
            serde_json::from_str::<serde_json::Value>(s).unwrap_or_default()
        }
        other => other.clone(),
    };
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let s = |k: &str| {
                f.get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let name = Some(s("fileName"))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| s("title"));
            if name.is_empty() {
                return None;
            }
            let object_url = Some(s("objectUrl"))
                .filter(|u| !u.is_empty())
                .or_else(|| {
                    f.pointer("/fileInfo/fileUrl")
                        .and_then(|u| u.as_str())
                        .map(str::to_string)
                })
                .map(|u| web_address(&u))
                .unwrap_or_default();
            let share_url = f
                .pointer("/fileInfo/shareUrl")
                .and_then(|u| u.as_str())
                .unwrap_or_default()
                .to_string();
            let file_type = Some(s("fileType"))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| ext_of(&name));
            let item_id = if file_type == "deeplink" {
                s("itemid")
            } else {
                String::new()
            };
            let crumbs = f.get("chicletBreadcrumbs").cloned().unwrap_or_default();
            let location = location(&crumbs, &file_type);
            let site_url = [
                f.pointer("/fileInfo/siteUrl"),
                f.get("baseUrl"),
                f.pointer("/sharepointIds/siteUrl"),
            ]
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .find(|u| u.starts_with("https://"))
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_string();
            let preview_url = f
                .pointer("/filePreview/previewUrl")
                .and_then(|u| u.as_str())
                .filter(|u| super::messages::is_ams_url(u))
                .unwrap_or_default()
                .to_string();
            let dim = |k: &str| {
                f.pointer(&format!("/filePreview/{k}"))
                    .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
                    .unwrap_or(0) as u32
            };
            let share_id = f
                .pointer("/fileInfo/shareId")
                .and_then(|u| u.as_str())
                .unwrap_or_default()
                .to_string();
            Some(FileAttachment {
                name,
                file_type,
                object_url,
                share_url,
                item_id,
                location,
                site_url,
                preview_width: if preview_url.is_empty() {
                    0
                } else {
                    dim("previewWidth")
                },
                preview_height: if preview_url.is_empty() {
                    0
                } else {
                    dim("previewHeight")
                },
                preview_url,
                preview_local: String::new(),
                share_id,
            })
        })
        .collect()
}

fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// A file's address as a browser and Graph's `/shares` take it. Teams'
/// record for a file it uploaded to a channel names the file by its decoded
/// SharePoint path ("…/Shared Documents/notes#1.txt"); such an address
/// (one with a space or a `#`) has its path percent-encoded, so `#` stays
/// part of the name instead of starting a fragment. An encoded address
/// (OneDrive's webUrl) is kept as it is.
pub fn web_address(url: &str) -> String {
    let Some(rest) = url.strip_prefix("https://") else {
        return url.to_string();
    };
    if !url.contains([' ', '#']) {
        return url.to_string();
    }
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut out = format!("https://{host}/");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Percent-encode one path segment for a Graph `root:/…:` path.
pub(crate) fn seg(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

/// Upload a file to your Teams chat files, share it with the chat's other
/// members, and return the `properties.files` entry for the message. In a
/// channel the file goes to the channel's folder instead
/// ([`super::channel_upload`]), as Teams does.
pub async fn upload_for_chat(
    client: &TeamsClient,
    chat_id: &str,
    path: &Path,
) -> Result<serde_json::Value> {
    // A personal account's chats share through an anyone link, as Teams
    // free does.
    if client.is_personal() {
        return super::personal_files::upload(client, chat_id, path).await;
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("File has no name")?
        .to_string();
    let meta =
        std::fs::metadata(path).with_context(|| format!("Cannot read {}", path.display()))?;
    if !meta.is_file() {
        bail!("Not a file: {}", path.display());
    }
    if meta.len() > MAX_FILE_BYTES {
        bail!("{name} is larger than {} MB", MAX_FILE_BYTES / 1024 / 1024);
    }
    let read = || async {
        tokio::fs::read(path)
            .await
            .with_context(|| format!("Cannot read {}", path.display()))
    };
    // A channel keeps its files in its own folder in the team's library,
    // which its members already reach (Teams shares it with no one).
    if let Some(channel) = super::channel_upload::channel_of(chat_id) {
        let bytes = read().await?;
        return super::channel_upload::upload_for_channel(client, channel, &name, &bytes).await;
    }
    let item_path = format!("/me/drive/root:/{}/{}:", seg(CHAT_FILES_FOLDER), seg(&name));
    let item: serde_json::Value = if meta.len() <= SIMPLE_UPLOAD_MAX as u64 {
        let v = client
            .graph_put_bytes(
                &format!("{item_path}/content?@microsoft.graph.conflictBehavior=rename"),
                read().await?,
                "application/octet-stream",
            )
            .await?
            .json()
            .await
            .context("Upload reply")?;
        report_progress(meta.len(), meta.len());
        v
    } else {
        // Read from disk a chunk at a time (TASK-0470).
        upload_file_in_session(client, &item_path, path).await?
    };
    let item_id = item["id"]
        .as_str()
        .context("Upload reply has no id")?
        .to_string();

    // Share with the chat's other members, as Teams does (write access, no
    // invitation e-mail).
    let emails = member_emails(client, chat_id).await.unwrap_or_default();
    let mut share_url = String::new();
    if !emails.is_empty() {
        let recipients: Vec<_> = emails
            .iter()
            .map(|e| serde_json::json!({ "email": e }))
            .collect();
        let invite: serde_json::Value = client
            .graph_post(
                &format!("/me/drive/items/{item_id}/invite"),
                &serde_json::json!({
                    "recipients": recipients,
                    "roles": ["write"],
                    "requireSignIn": true,
                    "sendInvitation": false
                }),
            )
            .await?
            .json()
            .await
            .unwrap_or_default();
        share_url = invite
            .pointer("/value/0/link/webUrl")
            .and_then(|u| u.as_str())
            .unwrap_or_default()
            .to_string();
    }

    // The ids and URLs Teams puts in the record.
    let full: serde_json::Value = client
        .graph_get(&format!(
            "/me/drive/items/{item_id}?$select=id,name,webUrl,sharepointIds"
        ))
        .await?
        .json()
        .await
        .context("File details")?;
    let web_url = full["webUrl"].as_str().unwrap_or_default().to_string();
    let ids = full.get("sharepointIds").cloned().unwrap_or_default();
    let site_url = ids["siteUrl"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_string();
    let unique = ids["listItemUniqueId"]
        .as_str()
        .map(|u| u.to_ascii_lowercase())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let final_name = full["name"].as_str().unwrap_or(&name).to_string();
    let file_type = ext_of(&final_name);
    Ok(serde_json::json!({
        "itemid": unique,
        "fileName": final_name,
        "fileType": file_type,
        "fileInfo": {
            "itemId": item_id,
            "fileUrl": web_url,
            "siteUrl": format!("{site_url}/"),
            "serverRelativeUrl": "",
            "shareUrl": if share_url.is_empty() { web_url.clone() } else { share_url },
            "shareId": ""
        },
        "fileChicletState": { "serviceName": "p2p", "state": "active" },
        "@type": "http://schema.skype.com/File",
        "version": 2,
        "id": unique,
        "baseUrl": format!("{site_url}/"),
        "objectUrl": web_url,
        "openUrl": null,
        "type": file_type,
        "title": final_name,
        "state": "active",
        "providerData": "",
        "botFileProperties": {},
        "permissionScope": "users",
        "filePreview": { "previewUrl": "", "previewHeight": 0, "previewWidth": 0 },
        "sharepointIds": ids
    }))
}

/// The `properties.files` entry Teams' "Share this file" posts for a file
/// already in OneDrive or SharePoint: its item, addresses and the link the
/// chat may open (`share_id` empty for the item's own address).
pub fn shared_record(
    name: &str,
    unique: &str,
    object_url: &str,
    site_url: &str,
    share_url: &str,
    share_id: &str,
) -> serde_json::Value {
    let unique = unique
        .trim_matches(|c| c == '{' || c == '}')
        .to_ascii_lowercase();
    let file_type = ext_of(name);
    serde_json::json!({
        "itemid": unique,
        "fileName": name,
        "fileType": file_type,
        "fileInfo": {
            "itemId": null,
            "fileUrl": object_url,
            "siteUrl": site_url,
            "serverRelativeUrl": "",
            "shareUrl": share_url,
            "shareId": share_id
        },
        "fileChicletState": { "serviceName": "p2p", "state": null },
        "@type": "http://schema.skype.com/File",
        "version": 2,
        "id": unique,
        "baseUrl": site_url,
        "objectUrl": object_url,
        "openUrl": null,
        "type": file_type,
        "title": name,
        "state": null,
        "altText": null,
        "chicletBreadcrumbs": null,
        "providerData": "",
        "botFileProperties": {},
        "isUploadError": false,
        "progressComplete": null,
        "permissionScope": "users",
        "filePreview": { "previewUrl": "", "previewHeight": 0, "previewWidth": 0 },
        "sharepointIds": null,
        "publication": null,
        "site": null
    })
}

/// Upload a larger file from disk in chunks through a Graph upload session
/// (a taken name gets a numbered copy). The file is read a chunk at a
/// time (TASK-0470: a 100 MB upload held the whole file in memory).
pub(crate) async fn upload_file_in_session(
    client: &TeamsClient,
    item_path: &str,
    path: &Path,
) -> Result<serde_json::Value> {
    upload_file_in_session_as(client, item_path, path, "rename").await
}

/// [`upload_file_in_session`] with Graph's conflict behaviour for a name
/// that is taken ("rename", "fail" or "replace").
pub(crate) async fn upload_file_in_session_as(
    client: &TeamsClient,
    item_path: &str,
    path: &Path,
    conflict: &str,
) -> Result<serde_json::Value> {
    upload_file_in_session_with(client, item_path, path, conflict, &|_| {}).await
}

/// [`upload_file_in_session_as`], telling `sent` the bytes up so far after
/// each chunk (the Files apps' upload progress, TASK-0638).
pub(crate) async fn upload_file_in_session_with(
    client: &TeamsClient,
    item_path: &str,
    path: &Path,
    conflict: &str,
    sent: &(dyn Fn(u64) + Send + Sync),
) -> Result<serde_json::Value> {
    use tokio::io::AsyncReadExt;
    let mut file = tokio::fs::File::open(path)
        .await
        .with_context(|| format!("Cannot read {}", path.display()))?;
    let total = usize::try_from(file.metadata().await?.len()).context("File too large")?;
    if total == 0 {
        bail!("The file is empty");
    }
    let session: serde_json::Value = client
        .graph_post(
            &format!("{item_path}/createUploadSession"),
            &serde_json::json!({ "item": { "@microsoft.graph.conflictBehavior": conflict } }),
        )
        .await?
        .json()
        .await
        .context("Upload session reply")?;
    let url = session["uploadUrl"]
        .as_str()
        .context("No upload URL")?
        .to_string();
    // The upload URL is pre-authorised; it must not get a bearer token.
    // One client for all the chunks (the transfer client: no read
    // timeout for a slow chunk).
    let http = crate::auth::token_hosts::transfer_client();
    let mut start = 0;
    loop {
        let end = (start + CHUNK).min(total);
        let mut body = vec![0; end - start];
        file.read_exact(&mut body)
            .await
            .context("Reading the file")?;
        let resp = http
            .put(&url)
            .header("Content-Length", (end - start).to_string())
            .header(
                "Content-Range",
                format!("bytes {}-{}/{}", start, end - 1, total),
            )
            .body(body)
            .send()
            .await
            .context("Upload chunk failed")?;
        let status = resp.status();
        if !status.is_success() {
            bail!("Upload failed: HTTP {}", status.as_u16());
        }
        sent(end as u64);
        report_progress(end as u64, total as u64);
        if end == total {
            return resp.json().await.context("Upload reply");
        }
        start = end;
    }
}

tokio::task_local! {
    /// Called with (bytes sent, size) as an upload in this task goes on (a
    /// compose box's file card shows it: TASK-0618).
    pub static UPLOAD_PROGRESS: std::sync::Arc<dyn Fn(u64, u64) + Send + Sync>;
}

/// Tell this task's progress watcher, if it has one.
/// Whether an upload of `size` bytes, `done` of them sent, can still be
/// stopped without leaving a file behind: only while its last request (the
/// one that makes the file) can't have started, so a whole-file upload
/// never, and a chunked one while more than one chunk is left.
pub fn upload_can_stop(size: u64, done: u64) -> bool {
    size > SIMPLE_UPLOAD_MAX as u64 && size.saturating_sub(done) > CHUNK as u64
}

pub(crate) fn report_progress(done: u64, total: u64) {
    let _ = UPLOAD_PROGRESS.try_with(|f| f(done, total));
}

/// Take back a file uploaded for a message that wasn't sent (its card
/// removed): it goes to the recycle bin, as Teams' Remove attachment
/// sends it (`GetFileById(…)/recycle`, Teams web 2026-12-09). The record
/// is what [`upload_for_chat`] gave.
pub async fn recycle_uploaded(client: &TeamsClient, record: &serde_json::Value) -> Result<()> {
    let url = record["objectUrl"]
        .as_str()
        .or_else(|| record.pointer("/fileInfo/fileUrl").and_then(|u| u.as_str()))
        .filter(|u| !u.is_empty())
        .context("The upload has no address")?;
    let item: serde_json::Value = client
        .graph_get(&format!(
            "/shares/{}/driveItem?$select=id,parentReference",
            // (A channel upload's address is kept decoded: spaces, "#".)
            super::drive::share_id(&web_address(url))
        ))
        .await?
        .json()
        .await
        .context("Uploaded file")?;
    let id = item["id"].as_str().context("Uploaded file has no id")?;
    let drive = item
        .pointer("/parentReference/driveId")
        .and_then(|d| d.as_str())
        .context("Uploaded file has no drive")?;
    client
        .graph_delete(&format!("/drives/{drive}/items/{id}"))
        .await?;
    Ok(())
}

/// The e-mail addresses of a chat's other members (for sharing a file):
/// their users, 20 to a Graph `$batch` (TASK-0470; they were one GET
/// each, one after another, on every share into a group chat).
pub(crate) async fn member_emails(client: &TeamsClient, chat_id: &str) -> Result<Vec<String>> {
    let oids = member_oids(client, chat_id).await?;
    let paths: Vec<String> = oids
        .iter()
        .take(50)
        .map(|oid| format!("/users/{oid}?$select=mail,userPrincipalName"))
        .collect();
    Ok(emails_of(
        &super::drive_speed::graph_gets(client, &paths).await,
    ))
}

/// The addresses in these users (mail, else the sign-in name), in order.
fn emails_of(users: &[Option<serde_json::Value>]) -> Vec<String> {
    users
        .iter()
        .flatten()
        .filter_map(|u| {
            u["mail"]
                .as_str()
                .or_else(|| u["userPrincipalName"].as_str())
        })
        .map(str::to_string)
        .collect()
}

/// The MRIs of a chat's other members: people only, of any kind of
/// account (`8:orgid:`, `8:live:`, …), without the signed-in user.
pub async fn member_mris(client: &TeamsClient, chat_id: &str) -> Result<Vec<String>> {
    let me = client.identity().cloned();
    let mris: Vec<String> = if let Some(inner) = chat_id
        .strip_prefix("19:")
        .and_then(|c| c.strip_suffix("@unq.gbl.spaces"))
    {
        inner
            .split('_')
            .filter(|id| !id.is_empty())
            .map(crate::identity::user_mri)
            .collect()
    } else {
        let v = super::thread_read::thread_view(client, chat_id).await?;
        v.get("members")
            .and_then(|m| m.as_array())
            .into_iter()
            .flatten()
            .filter_map(|m| m.get("id").and_then(|i| i.as_str()))
            .map(str::to_string)
            .collect()
    };
    Ok(other_people(me.as_ref(), mris))
}

/// The people among `mris`, without the signed-in user.
fn other_people(me: Option<&crate::identity::AccountIdentity>, mris: Vec<String>) -> Vec<String> {
    mris.into_iter()
        .filter(|m| crate::identity::is_person_mri(m))
        .filter(|m| !me.is_some_and(|me| me.is_me(m)))
        .collect()
}

/// The MRIs of a group chat's other members for its call. Teams names the
/// chat's members from its own copy of the chat (module 300373: a group
/// call's `participants` are the chat's `memberIds`), so a call placed
/// while the chat service throttles reads (HTTP 429, right after sign-in)
/// still rings them. OST does the same with the members it read last; a
/// chat it hasn't read yet is read now, asking again when throttled.
pub async fn call_member_mris(client: &TeamsClient, chat_id: &str) -> Result<Vec<String>> {
    let known = super::chat::known_member_ids(chat_id);
    tracing::info!(known = known.is_some(), "group call members: the chat's");
    let mris = match known {
        Some(m) => m,
        None => {
            super::client::retry_throttled(|| super::chat::thread_member_ids(client, chat_id))
                .await?
        }
    };
    Ok(other_people(client.identity(), mris))
}

/// The object ids of a chat's other work-account members (for Graph
/// lookups; checked to be object ids).
pub async fn member_oids(client: &TeamsClient, chat_id: &str) -> Result<Vec<String>> {
    Ok(member_mris(client, chat_id)
        .await?
        .iter()
        .filter_map(|m| crate::identity::work_object_id(m))
        .filter(|o| o.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
        .map(str::to_string)
        .collect())
}

/// Post a message with files (and optional text), as Teams does.
pub async fn send_with_files(
    client: &TeamsClient,
    chat_id: &str,
    text: &str,
    files: Vec<serde_json::Value>,
) -> Result<()> {
    let content = if text.trim().is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", super::chat::html_escape(text))
    };
    send_html_with_files(client, chat_id, &content, files).await
}

/// As [`send_with_files`], with a delivery option ("high", "urgent").
pub async fn send_with_files_marked(
    client: &TeamsClient,
    chat_id: &str,
    text: &str,
    files: Vec<serde_json::Value>,
    importance: &str,
) -> Result<()> {
    let content = if text.trim().is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", super::chat::html_escape(text))
    };
    send_html_with_files_as(client, chat_id, &content, files, importance, "").await
}

/// Post a message (Teams' HTML, already made) with files.
pub async fn send_html_with_files(
    client: &TeamsClient,
    chat_id: &str,
    content: &str,
    files: Vec<serde_json::Value>,
) -> Result<()> {
    send_html_with_files_as(client, chat_id, content, files, "", "[]").await
}

/// As [`send_html_with_files`], with the message's delivery option
/// ("high", "urgent" or "") and its mentions (Teams' JSON list), as a
/// chat's own compose box sends formatted text with files.
pub async fn send_html_with_files_as(
    client: &TeamsClient,
    chat_id: &str,
    content: &str,
    files: Vec<serde_json::Value>,
    importance: &str,
    mentions: &str,
) -> Result<()> {
    // (Teams' answer to a send in a meeting chat: its time taken now, its
    // writes once the message has gone, never in its way; TASK-0894.)
    let wake = super::meeting_wake::SendWake::before(chat_id);
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages",
        client.chat_service_url(),
        super::path_segment(chat_id)
    );
    // Pictures' media store previews go in amsreferences (Teams free).
    let refs: Vec<String> = files
        .iter()
        .filter_map(|f| {
            f.pointer("/filePreview/previewUrl")
                .and_then(|u| u.as_str())
        })
        .filter_map(super::personal_files::ams_object_id)
        .collect();
    let mut body = serde_json::json!({
        "content": content,
        "messagetype": "RichText/Html",
        "contenttype": "text",
        "clientmessageid": format!("{}", rand_id()),
        "properties": {
            "importance": importance,
            "subject": "",
            "title": "",
            "cards": "[]",
            "links": "[]",
            "mentions": if mentions.is_empty() { "[]" } else { mentions },
            "files": serde_json::Value::Array(files).to_string(),
            "formatVariant": "TEAMS"
        }
    });
    if let Some(name) = client.display_name() {
        body["imdisplayname"] = serde_json::Value::String(name);
    }
    if !refs.is_empty() {
        body["amsreferences"] = serde_json::json!(refs);
    }
    let sent = client.chat_post(&url, &body).await;
    if let Some(w) = wake {
        w.start(client);
    }
    sent?;
    Ok(())
}

fn rand_id() -> u64 {
    let n = uuid::Uuid::new_v4().as_u128();
    (n as u64) & 0x7fff_ffff_ffff_ffff
}

/// Download an attachment into `dir`, keeping its name (adding " (1)" etc.
/// when that name is taken). Returns the saved path.
pub async fn download(client: &TeamsClient, file: &FileAttachment, dir: &Path) -> Result<PathBuf> {
    // A personal account's file: redeem its link, as Teams free does.
    if client.is_personal() && !file.share_url.is_empty() {
        let mut resp = super::personal_files::download_shared(client, &file.share_url).await?;
        return save_unique_stream(&mut resp, dir, &file.name).await;
    }
    let source = if file.object_url.is_empty() {
        &file.share_url
    } else {
        &file.object_url
    };
    if !source.starts_with("https://") {
        bail!("No download link for {}", file.name);
    }
    use base64::Engine;
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(source.as_bytes());
    let mut resp = client
        .graph_get(&format!("/shares/u!{token}/driveItem/content"))
        .await?;
    save_unique_stream(&mut resp, dir, &file.name).await
}

/// A file's preview picture as Teams' search file cards fetch it (the
/// RichFilePreview's thumbnail, size "c960x540"): `Ok(None)` when the file
/// has none (OneNote sections, pages, folders).
pub async fn thumbnail(client: &TeamsClient, url: &str) -> Result<Option<Vec<u8>>> {
    if !url.starts_with("https://") {
        return Ok(None);
    }
    let resp = client.graph_get_opt(&thumbnail_path(url)).await?;
    let Some(resp) = resp else { return Ok(None) };
    let bytes = resp.bytes().await.context("Thumbnail")?;
    Ok((!bytes.is_empty()).then(|| bytes.to_vec()))
}

/// Graph's address for a file's c960x540 thumbnail, from its link.
pub fn thumbnail_path(url: &str) -> String {
    use base64::Engine;
    // (Teams makes the share token from the encoded address,
    // "Shared%20Documents".)
    let url = web_address(url);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(url.as_bytes());
    format!("/shares/u!{token}/driveItem/thumbnails/0/c960x540/content")
}

/// Save `bytes` as `name` in `dir`, never outside it, adding " (n)" when
/// the name is taken.
pub fn save_unique(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    use std::io::Write;
    let (mut file, target) = create_unique(dir, name)?;
    if let Err(e) = file.write_all(bytes) {
        drop(file);
        let _ = std::fs::remove_file(&target);
        return Err(e.into());
    }
    // A download: Settings and more ▸ Downloads lists it.
    super::downloads::record(&target);
    Ok(target)
}

/// [`save_unique`] for a download: the body is streamed to the file a
/// chunk at a time, never held whole in memory.
pub async fn save_unique_stream(
    src: &mut impl super::disk_cache::ChunkSource,
    dir: &Path,
    name: &str,
) -> Result<PathBuf> {
    let (file, target) = create_unique(dir, name)?;
    super::disk_cache::stream_into(src, file, &target).await?;
    super::downloads::record(&target);
    Ok(target)
}

/// A new file for `name` in `dir`, never outside it, with " (n)" added when
/// the name is taken (made at once, so two downloads of one name don't
/// both take it).
fn create_unique(dir: &Path, name: &str) -> Result<(std::fs::File, PathBuf)> {
    std::fs::create_dir_all(dir)?;
    // Never let a remote name escape the folder.
    let safe = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && *n != "." && *n != "..")
        .unwrap_or("download")
        .to_string();
    let mut target = dir.join(&safe);
    let stem = Path::new(&safe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download")
        .to_string();
    let ext = Path::new(&safe)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let mut n = 1;
    loop {
        match std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(f) => return Ok((f, target)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => {
                target = dir.join(format!("{stem} ({n}){ext}"));
                n += 1;
            }
            Err(e) => return Err(e).with_context(|| format!("Cannot save {}", target.display())),
        }
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn uploads_stop_only_before_their_last_request() {
        let mb = 1024 * 1024;
        // Whole-file uploads: the one request makes the file.
        assert!(!upload_can_stop(3 * mb, 0));
        assert!(!upload_can_stop(SIMPLE_UPLOAD_MAX as u64, 0));
        // Chunked: while more than one chunk is left.
        let big = 40 * mb;
        assert!(upload_can_stop(big, 0));
        assert!(upload_can_stop(big, big - CHUNK as u64 - 1));
        assert!(!upload_can_stop(big, big - CHUNK as u64));
        assert!(!upload_can_stop(big, big));
    }

    #[test]
    fn member_emails_read_the_batch_in_order() {
        let users = [
            Some(
                serde_json::json!({ "mail": "a@x.com", "userPrincipalName": "a@x.onmicrosoft.com" }),
            ),
            None,
            Some(serde_json::json!({ "mail": null, "userPrincipalName": "c@x.onmicrosoft.com" })),
            Some(serde_json::json!({})),
        ];
        assert_eq!(emails_of(&users), ["a@x.com", "c@x.onmicrosoft.com"]);
    }

    #[test]
    fn group_calls_name_the_chat_as_last_read() {
        let me = "4287e791-1b98-4963-8b94-281c50472683";
        let thread = "19:ost-test-350-call@thread.v2";
        assert!(crate::api::chat::known_member_ids(thread).is_none());
        // What opening the chat read: us, OST Test 2, a bot.
        crate::api::chat::remember_members(
            thread,
            vec![
                format!("8:orgid:{me}"),
                "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5".into(),
                "28:bot".into(),
            ],
        );
        let known = crate::api::chat::known_member_ids(thread).expect("the chat's copy");
        let identity = crate::identity::AccountIdentity::work(me, None, None, None);
        // The call names the other people, without asking the chat service.
        assert_eq!(
            other_people(Some(&identity), known),
            vec!["8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5".to_string()]
        );
        // The chat list gives the chat's roster version; while it stays,
        // the copy stays.
        crate::api::chat::note_roster_versions([(thread, "1795700000000".to_string())]);
        crate::api::chat::note_roster_versions([(thread, "1795700000000".to_string())]);
        assert!(crate::api::chat::known_member_ids(thread).is_some());
        // Someone joined or left: the call reads the members again.
        crate::api::chat::note_roster_versions([(thread, "1795700099999".to_string())]);
        assert!(crate::api::chat::known_member_ids(thread).is_none());
    }

    #[test]
    fn reads_teams_file_records() {
        let files = serde_json::json!([{
            "fileName": "ost-attachment-test.txt", "fileType": "txt",
            "objectUrl": "https://x.sharepoint.com/personal/a/Documents/Microsoft%20Teams%20Chat%20Files/ost-attachment-test.txt",
            "fileInfo": { "shareUrl": "https://x.sharepoint.com/:t:/p/a/abc" }
        }]).to_string();
        let got = parse_files(&serde_json::Value::String(files));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "ost-attachment-test.txt");
        assert_eq!(got[0].file_type, "txt");
        assert!(got[0].share_url.ends_with("/abc"));
        assert!(parse_files(&serde_json::json!("not json")).is_empty());
        // A tab conversation's post links its tab (captured from Teams).
        let tab = parse_files(&serde_json::json!(
            r#"[{"itemid":"tab::de38","fileName":"Notes","fileType":"deeplink","fileInfo":{"serverRelativeUrl":""},"type":"deeplink","title":"Notes"}]"#
        ));
        assert_eq!(
            (
                tab[0].name.as_str(),
                tab[0].file_type.as_str(),
                tab[0].item_id.as_str()
            ),
            ("Notes", "deeplink", "tab::de38")
        );
        assert!(parse_files(&serde_json::json!([{ "fileType": "txt" }])).is_empty());
    }

    #[test]
    fn cards_say_where_files_live_as_teams_does() {
        // OST TEST 118's record (Teams, 2026-11-13) and Teams' own rule.
        let got = parse_files(&serde_json::json!([{
            "fileName": "ost-share-test.txt", "fileType": "txt",
            "objectUrl": "https://x-my.sharepoint.com/personal/ost-test1_x_com/Documents/ost-share-test.txt",
            "fileInfo": { "siteUrl": "https://x-my.sharepoint.com/personal/ost-test1_x_com/" },
            "chicletBreadcrumbs": { "sourceChannelName": "ost-test1_x_com", "sourceTeamName": "personal" }
        }]));
        assert_eq!(got[0].location, "personal > ost-test1_x_com");
        assert_eq!(
            got[0].site_url,
            "https://x-my.sharepoint.com/personal/ost-test1_x_com"
        );
        let crumbs =
            |t: &str, c: &str| serde_json::json!({ "sourceTeamName": t, "sourceChannelName": c });
        assert_eq!(
            location(&crumbs("OST Test Team", "OST layout test"), "docx"),
            "OST Test Team > OST layout test"
        );
        assert_eq!(
            location(&crumbs("OST Test Team", "Lists"), "splist"),
            "OST Test Team"
        );
        assert_eq!(location(&crumbs("personal", "a"), "splist"), "personal > a");
        assert_eq!(location(&crumbs("OST Test Team", ""), "txt"), "");
        assert_eq!(location(&serde_json::Value::Null, "txt"), "");
    }

    #[test]
    fn upload_paths_are_encoded() {
        assert_eq!(
            seg("Microsoft Teams Chat Files"),
            "Microsoft%20Teams%20Chat%20Files"
        );
        assert_eq!(seg("a/b#c?.txt"), "a%2Fb%23c%3F.txt");
    }
}

#[cfg(test)]
#[path = "files_net_tests.rs"]
mod net_tests;
