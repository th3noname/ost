// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! OneDrive and SharePoint document libraries through Microsoft Graph,
//! for the OneDrive app: recent files, folders, files shared with you,
//! the libraries of sites you follow, and upload, download, new folder
//! and delete. Ids that go into Graph paths are checked first.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::client::TeamsClient;
use super::files::{MAX_FILE_BYTES, save_unique_stream, seg, upload_file_in_session_with};

/// One file or folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
// Any field may be missing (a picked file can carry only its address).
#[serde(default)]
pub struct DriveItem {
    pub id: String,
    pub drive_id: String,
    pub name: String,
    pub is_folder: bool,
    /// Items in a folder.
    pub child_count: u64,
    pub size: u64,
    /// ISO time of the last change.
    pub modified: String,
    pub modified_by: String,
    /// "Private", "Shared" (as Teams labels its Sharing column).
    pub sharing: String,
    pub web_url: String,
    /// File extension, lowercase ("docx"); empty for folders.
    pub kind: String,
    /// SharePoint's address for it (site, list, item), for the share dialog.
    pub sp_site: String,
    pub sp_list: String,
    pub sp_item: String,
    /// The folder it is in (search results' Location).
    #[serde(default)]
    pub parent_name: String,
    /// That folder's id (Graph's parentReference), for a place line's link.
    #[serde(default)]
    pub parent_id: String,
    /// A shortcut (Add shortcut's): what it points to. The item's own
    /// `drive_id` / `id` are the shortcut's, so Delete or Rename act on the
    /// shortcut, never on the folder it opens.
    #[serde(default)]
    pub remote_drive_id: String,
    #[serde(default)]
    pub remote_id: String,
    /// OneDrive's special folder it is ("shortcuts" for Add shortcut's
    /// Shortcuts folder), else empty.
    #[serde(default)]
    pub special: String,
}

/// A document library (a SharePoint site's drive, or your OneDrive).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Library {
    pub drive_id: String,
    pub name: String,
    pub site: String,
    pub web_url: String,
}

pub(crate) const SELECT: &str = "$select=id,name,size,folder,file,lastModifiedDateTime,lastModifiedBy,shared,webUrl,parentReference,remoteItem,sharepointIds,specialFolder";

/// Graph ids for drives and items: letters, digits and `!-_.` only, and
/// never `.` or `..` (a path step: the id names a cache folder and a Graph
/// path segment, review H17).
fn check_id(id: &str) -> Result<&str> {
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.len() > 200
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!-_.".contains(&b))
    {
        bail!("Not a drive id");
    }
    Ok(id)
}

fn item_path(drive_id: &str, item_id: &str) -> Result<String> {
    Ok(if drive_id.is_empty() {
        format!("/me/drive/items/{}", check_id(item_id)?)
    } else {
        format!(
            "/drives/{}/items/{}",
            check_id(drive_id)?,
            check_id(item_id)?
        )
    })
}

pub(crate) fn parse_item(v: &serde_json::Value) -> Option<DriveItem> {
    // Shared and recent lists point at the real item through remoteItem.
    let r = v.get("remoteItem").unwrap_or(v);
    let s = |x: &serde_json::Value, p: &str| {
        x.pointer(p)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let name = s(v, "/name");
    let id = s(r, "/id");
    if id.is_empty() || name.is_empty() {
        return None;
    }
    let folder = r.get("folder").or_else(|| v.get("folder"));
    let kind = if folder.is_some() {
        String::new()
    } else {
        Path::new(&name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    let scope = s(r, "/shared/scope");
    Some(DriveItem {
        drive_id: [
            s(r, "/parentReference/driveId"),
            s(v, "/parentReference/driveId"),
        ]
        .into_iter()
        .find(|d| !d.is_empty())
        .unwrap_or_default(),
        id,
        is_folder: folder.is_some(),
        child_count: folder
            .and_then(|f| f.get("childCount"))
            .and_then(|c| c.as_u64())
            .unwrap_or(0),
        size: v
            .get("size")
            .or_else(|| r.get("size"))
            .and_then(|n| n.as_u64())
            .unwrap_or(0),
        modified: [s(v, "/lastModifiedDateTime"), s(r, "/lastModifiedDateTime")]
            .into_iter()
            .find(|d| !d.is_empty())
            .unwrap_or_default(),
        modified_by: [
            s(v, "/lastModifiedBy/user/displayName"),
            s(r, "/lastModifiedBy/user/displayName"),
        ]
        .into_iter()
        .find(|d| !d.is_empty())
        .unwrap_or_default(),
        sharing: if scope.is_empty() || scope == "users" && r.get("shared").is_none() {
            "Private".into()
        } else {
            "Shared".into()
        },
        web_url: [s(v, "/webUrl"), s(r, "/webUrl")]
            .into_iter()
            .find(|u| u.starts_with("https://"))
            .unwrap_or_default(),
        sp_site: [
            s(v, "/sharepointIds/siteUrl"),
            s(r, "/sharepointIds/siteUrl"),
        ]
        .into_iter()
        .find(|u| !u.is_empty())
        .unwrap_or_default(),
        sp_list: [s(v, "/sharepointIds/listId"), s(r, "/sharepointIds/listId")]
            .into_iter()
            .find(|u| !u.is_empty())
            .unwrap_or_default(),
        sp_item: [
            s(v, "/sharepointIds/listItemUniqueId"),
            s(r, "/sharepointIds/listItemUniqueId"),
        ]
        .into_iter()
        .find(|u| !u.is_empty())
        .unwrap_or_default(),
        parent_name: [s(v, "/parentReference/name"), s(r, "/parentReference/name")]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or_default(),
        parent_id: [s(v, "/parentReference/id"), s(r, "/parentReference/id")]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or_default(),
        special: s(v, "/specialFolder/name"),
        remote_drive_id: String::new(),
        remote_id: String::new(),
        name,
        kind,
    })
}

/// A list's rows (every page's `value`) as items.
fn parse_items(rows: &[serde_json::Value]) -> Vec<DriveItem> {
    rows.iter().filter_map(parse_item).collect()
}

/// Graph's v1.0 and beta addresses (a `@odata.nextLink` is followed only
/// back to the same one, so the token goes nowhere else).
pub(crate) const GRAPH_V1: &str = "https://graph.microsoft.com/v1.0";
const GRAPH_BETA: &str = "https://graph.microsoft.com/beta";
/// The most pages a list reads (of 200 rows: 10,000 rows).
const MAX_PAGES: usize = 50;

/// A Graph collection's rows: those of `first` (its first page, already
/// read), then of each `@odata.nextLink` on `base` after it (up to
/// `max_pages` pages in all), read with `fetch` (given the link's path
/// under `base`). A later page that fails ends the list there (logged).
pub async fn all_pages<F, Fut>(
    first: serde_json::Value,
    base: &str,
    max_pages: usize,
    mut fetch: F,
) -> Vec<serde_json::Value>
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = Result<serde_json::Value>>,
{
    let mut rows = Vec::new();
    let mut page = first;
    let mut pages = 1usize;
    loop {
        if let Some(serde_json::Value::Array(a)) =
            page.get_mut("value").map(serde_json::Value::take)
        {
            rows.extend(a);
        }
        let Some(next) = page
            .get("@odata.nextLink")
            .and_then(|l| l.as_str())
            .and_then(|l| l.strip_prefix(base))
            .filter(|p| p.starts_with('/'))
            .map(str::to_string)
        else {
            break;
        };
        if pages >= max_pages {
            tracing::info!("Graph list: stopped after {pages} pages");
            break;
        }
        page = match fetch(next).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("Graph list: page {} failed: {e:#}", pages + 1);
                break;
            }
        };
        pages += 1;
    }
    rows
}

/// A Graph v1.0 page.
async fn graph_page(client: &TeamsClient, path: String) -> Result<serde_json::Value> {
    client
        .graph_get(&path)
        .await?
        .json()
        .await
        .context("Drive reply")
}

/// The items of a Graph v1.0 list, every page of it.
async fn get_items(client: &TeamsClient, path: &str) -> Result<Vec<DriveItem>> {
    let first = graph_page(client, path.to_string()).await?;
    let rows = all_pages(first, GRAPH_V1, MAX_PAGES, |p| graph_page(client, p)).await;
    Ok(parse_items(&rows))
}

/// Files you opened lately (OneDrive Home), as Teams lists them: from
/// your OneDrive's recent files service (Graph's `/me/drive/recent` is
/// retired), with Graph's items for the rows' actions.
pub async fn recent(client: &TeamsClient) -> Result<Vec<(super::recent_files::Recent, DriveItem)>> {
    use super::recent_files;
    let (reply, personal) = recent_files::fetch_home_reply(client).await?;
    let files = recent_files::listed(&reply, &personal);
    let items = recent_files::graph_items(client, &files).await;
    Ok(files
        .into_iter()
        .zip(items)
        .map(|(r, g)| {
            let it = recent_files::drive_item(&r, g);
            (r, it)
        })
        .collect())
}

/// Files and folders others shared with you (Shared ▸ With you), as Teams
/// lists them: from your OneDrive's recent files service and shared
/// folders (Graph's `/me/drive/sharedWithMe` is retired), with Graph's
/// items for the rows' actions.
pub async fn shared_with_me(
    client: &TeamsClient,
) -> Result<Vec<(super::shared_files::SharedFile, DriveItem)>> {
    super::shared_files::with_you_rows(client).await
}

/// A folder's contents: your OneDrive's root when `item_id` is empty,
/// else that folder (in `drive_id`, or your OneDrive when empty).
pub async fn children(
    client: &TeamsClient,
    drive_id: &str,
    item_id: &str,
) -> Result<Vec<DriveItem>> {
    let base = match (drive_id.is_empty(), item_id.is_empty()) {
        (true, true) => "/me/drive/root".to_string(),
        (false, true) => format!("/drives/{}/root", check_id(drive_id)?),
        _ => item_path(drive_id, item_id)?,
    };
    let mut items = get_items(client, &format!("{base}/children?$top=200&{SELECT}")).await?;
    // Folders first, then by name, as Teams lists them.
    items.sort_by(|a, b| {
        b.is_folder
            .cmp(&a.is_folder)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(items)
}

/// Document libraries: each of your teams' SharePoint library (its
/// group drive, which holds the channels' files).
pub async fn libraries(client: &TeamsClient) -> Result<Vec<Library>> {
    // Kept five minutes by account: Libraries, the pickers' More places and
    // Quick access all list them (TASK-0470).
    type KeptLibraries = Option<(String, std::time::Instant, Vec<Library>)>;
    static KEPT: std::sync::Mutex<KeptLibraries> = std::sync::Mutex::new(None);
    const FOR: std::time::Duration = std::time::Duration::from_secs(300);
    let account = client.user_principal_name().unwrap_or_default();
    if let Some((who, at, libs)) = KEPT.lock().unwrap().as_ref()
        && *who == account
        && at.elapsed() < FOR
    {
        return Ok(libs.clone());
    }
    let libs = fetch_libraries(client).await?;
    *KEPT.lock().unwrap() = Some((account, std::time::Instant::now(), libs.clone()));
    Ok(libs)
}

async fn fetch_libraries(client: &TeamsClient) -> Result<Vec<Library>> {
    // Team (group) ids are GUIDs.
    let teams: Vec<_> = super::list_teams_data(client)
        .await?
        .into_iter()
        .filter(|t| !t.id.is_empty() && t.id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        .take(50)
        .collect();
    // Each team's drive, 20 to a Graph $batch (TASK-0470: they were one
    // GET each, one after another).
    let paths: Vec<String> = teams
        .iter()
        .map(|t| format!("/groups/{}/drive?$select=id,name,webUrl", t.id))
        .collect();
    let drives = super::drive_speed::graph_gets(client, &paths).await;
    Ok(libraries_from(&teams, &drives))
}

/// The libraries for these teams from their drives (None where Graph had
/// none), in the teams' order.
fn libraries_from(teams: &[super::TeamInfo], drives: &[Option<serde_json::Value>]) -> Vec<Library> {
    teams
        .iter()
        .zip(drives)
        .filter_map(|(team, d)| {
            let d = d.as_ref()?;
            Some(Library {
                drive_id: d["id"].as_str()?.to_string(),
                name: d["name"].as_str()?.to_string(),
                site: team.name.clone(),
                web_url: d["webUrl"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// Favorites: the files and folders you favorited, as Teams' OneDrive app
/// lists them (OneDrive's `getFavoritedItems`): your OneDrive's
/// `sp.FavoriteItemCollection.GetFavoriteItems?top=500`, in its order,
/// with Graph's items for the rows' actions (Teams doesn't read Graph's
/// `/me/drive/following`).
pub async fn favorites(client: &TeamsClient) -> Result<Vec<DriveItem>> {
    use super::recent_files;
    let personal = super::quick_access::personal_site(client).await?;
    let reply = super::sharing::get_with(
        &format!("{personal}/_api/sp.FavoriteItemCollection.GetFavoriteItems?top=500"),
        &[("accept", "application/json")],
    )
    .await
    .context("Favorites")?;
    let files: Vec<recent_files::Recent> = favorite_entries(&reply)
        .iter()
        .map(|e| recent_files::parse(e, &personal))
        .collect();
    let mut items = recent_files::graph_items(client, &files).await;
    // (One the batch couldn't place: by its address, so its row's actions
    // and opening get Graph's ids; a few at once.)
    let missing: Vec<usize> = (0..files.len())
        .filter(|&i| items[i].is_none() && !files[i].web_url.is_empty())
        .collect();
    let found = super::drive_speed::ordered(missing.clone(), super::drive_speed::IN_FLIGHT, |i| {
        let url = files[i].web_url.clone();
        async move { item_by_url(client, &url).await.ok() }
    })
    .await;
    for (i, g) in missing.into_iter().zip(found) {
        items[i] = g;
    }
    let list: Vec<DriveItem> = files
        .iter()
        .zip(items)
        .map(|(r, g)| recent_files::drive_item(r, g))
        .collect();
    // (The marks every folder shows, fresh from here.)
    *FAVORITE_IDS.lock().unwrap() = Some((
        client.user_principal_name().unwrap_or_default(),
        std::time::Instant::now(),
        favorite_ids_of(&list),
    ));
    Ok(list)
}

/// Which items are favorites (Graph's ids and SharePoint's unique ids,
/// lower-cased), as every OneDrive folder marks them: kept a minute,
/// and dropped when OST changes a favorite (TASK-0470: each folder opened
/// fetched the whole favorites list again).
pub async fn favorite_ids(client: &TeamsClient) -> Result<Vec<String>> {
    let account = client.user_principal_name().unwrap_or_default();
    {
        let kept = FAVORITE_IDS.lock().unwrap();
        if let Some((who, at, ids)) = kept.as_ref()
            && *who == account
            && at.elapsed() < FAVORITE_IDS_FOR
        {
            return Ok(ids.clone());
        }
    }
    let ids = favorite_ids_of(&favorites(client).await?);
    *FAVORITE_IDS.lock().unwrap() = Some((account, std::time::Instant::now(), ids.clone()));
    Ok(ids)
}

type KeptIds = Option<(String, std::time::Instant, Vec<String>)>;
static FAVORITE_IDS: std::sync::Mutex<KeptIds> = std::sync::Mutex::new(None);
const FAVORITE_IDS_FOR: std::time::Duration = std::time::Duration::from_secs(60);

fn forget_favorite_ids() {
    *FAVORITE_IDS.lock().unwrap() = None;
}

/// The ids that mark these favorites (by Graph id and by SharePoint id:
/// a favorite Graph couldn't find keeps its SharePoint one).
pub fn favorite_ids_of(favorites: &[DriveItem]) -> Vec<String> {
    favorites
        .iter()
        .flat_map(|f| [f.id.clone(), f.sp_item.to_ascii_lowercase()])
        .filter(|id| !id.is_empty())
        .collect()
}

/// The favorites body for a favorite's entry found by its SharePoint
/// unique id.
fn listed_favorite_body(reply: &serde_json::Value, unique_id: &str) -> Option<serde_json::Value> {
    favorite_entries(reply).into_iter().find_map(|e| {
        let sp = &e["file"]["SharePointItem"];
        let s = |k: &str| sp[k].as_str().unwrap_or_default().to_string();
        s("UniqueId").eq_ignore_ascii_case(unique_id).then(|| {
            favorite_body(&serde_json::json!({
                "webUrl": s("FileUrl"),
                "sharepointIds": { "siteId": s("SiteId"), "webId": s("WebId"), "listId": s("ListId"),
                                   "listItemUniqueId": s("UniqueId"), "siteUrl": s("SitePath") },
            }))
        })
    })
}

/// A favorite listed without Graph's ids (its row carries SharePoint's
/// unique id as its id): the favorites body from its own entry, and your
/// OneDrive's host.
async fn listed_favorite(client: &TeamsClient, unique_id: &str) -> Option<serde_json::Value> {
    let personal = super::quick_access::personal_site(client).await.ok()?;
    let reply = super::sharing::get_with(
        &format!("{personal}/_api/sp.FavoriteItemCollection.GetFavoriteItems?top=500"),
        &[("accept", "application/json")],
    )
    .await
    .ok()?;
    listed_favorite_body(&reply, unique_id)
}

/// Where your favorites live: your own OneDrive's host (the collection
/// `favorites` reads), whoever's item it is.
async fn my_favorites_host(client: &TeamsClient) -> Result<String> {
    let personal = super::quick_access::personal_site(client).await?;
    favorites_host(&personal).ok_or_else(|| anyhow::anyhow!("Your OneDrive's address is unknown"))
}

/// The entries of a GetFavoriteItems reply (its JSON text, under `value`
/// or OData-verbose's `d.GetFavoriteItems`, holds an array or `{files}`).
pub fn favorite_entries(reply: &serde_json::Value) -> Vec<serde_json::Value> {
    let inner = match reply["d"]["GetFavoriteItems"].as_str() {
        Some(text) => serde_json::json!({ "value": text }),
        None => reply.clone(),
    };
    super::recent_files::top_entries(&inner)
}

/// Add a file or folder to (or take it off) your favorites, as Teams'
/// OneDrive app does (OneDrive's `favoriteItems` / `unfavoriteItems`):
/// `favorites/followedListItems/oneDrive.add` (or `.remove`) on your
/// OneDrive's host with the item's SharePoint ids, or its site and address
/// when Graph doesn't give all four.
pub async fn set_favorite(
    client: &TeamsClient,
    drive_id: &str,
    item_id: &str,
    on: bool,
) -> Result<()> {
    // (Always your own OneDrive's host, as OneDrive posts to its page's
    // web: the item's site and ids go in the body, even for an item of
    // another tenant.)
    let body = match item_path(drive_id, item_id) {
        Ok(path) => match client
            .graph_get(&format!("{path}?$select=id,webUrl,sharepointIds"))
            .await
        {
            Ok(r) => favorite_body(&r.json::<serde_json::Value>().await?),
            Err(e) if drive_id.is_empty() => listed_favorite(client, item_id).await.ok_or(e)?,
            Err(e) => return Err(e),
        },
        Err(e) if drive_id.is_empty() => listed_favorite(client, item_id).await.ok_or(e)?,
        Err(e) => return Err(e),
    };
    let host = my_favorites_host(client).await?;
    let action = if on { "add" } else { "remove" };
    let json = [
        ("accept", "application/json"),
        ("content-type", "application/json"),
    ];
    let posted = super::sharing::post_with(
        &format!("{host}/_api/v2.1/favorites/followedListItems/oneDrive.{action}"),
        &body,
        &json,
    )
    .await;
    forget_favorite_ids();
    posted?;
    Ok(())
}

/// OneDrive's favorites body for an item (Graph's driveItem with its
/// `sharepointIds`): its four SharePoint ids when they are all real GUIDs,
/// else its site and address.
pub fn favorite_body(item: &serde_json::Value) -> serde_json::Value {
    let ids = &item["sharepointIds"];
    let g = |k: &str| ids[k].as_str().unwrap_or_default().to_string();
    let guid = |s: &str| {
        s.len() == 36
            && s != "00000000-0000-0000-0000-000000000000"
            && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    };
    let (site, web, list, unique) = (g("siteId"), g("webId"), g("listId"), g("listItemUniqueId"));
    if [&site, &web, &list, &unique].iter().all(|s| guid(s)) {
        serde_json::json!({ "value": [{ "siteId": site, "webId": web, "listId": list, "listItemUniqueId": unique }] })
    } else {
        serde_json::json!({ "value": [{
            "siteUrl": format!("{}/", g("siteUrl").trim_end_matches('/')),
            "url": item["webUrl"].as_str().unwrap_or_default(),
        }] })
    }
}

/// Where OneDrive keeps your favorites for a file on `site_url`: your
/// OneDrive's host ("{tenant}-my.sharepoint.com").
pub fn favorites_host(site_url: &str) -> Option<String> {
    let host = site_url.strip_prefix("https://")?.split('/').next()?;
    let (tenant, rest) = host.split_once('.')?;
    let tenant = tenant.strip_suffix("-my").unwrap_or(tenant);
    Some(format!("https://{tenant}-my.{rest}"))
}

/// Teams' Favorite / Unfavorite on a message's file card: OneDrive's
/// `favorites/followedListItems/oneDrive.add` (or `.remove`) with the
/// file's site and address.
pub async fn set_favorite_by_url(
    client: &TeamsClient,
    site_url: &str,
    url: &str,
    on: bool,
) -> Result<()> {
    if favorites_host(site_url).is_none() {
        anyhow::bail!("Not a SharePoint address: {site_url}");
    }
    let host = my_favorites_host(client).await?;
    let action = if on { "add" } else { "remove" };
    let body = serde_json::json!({ "value": [{ "siteUrl": format!("{}/", site_url.trim_end_matches('/')), "url": url }] });
    let json = [
        ("accept", "application/json"),
        ("content-type", "application/json"),
    ];
    let posted = super::sharing::post_with(
        &format!("{host}/_api/v2.1/favorites/followedListItems/oneDrive.{action}"),
        &body,
        &json,
    )
    .await;
    forget_favorite_ids();
    posted?;
    Ok(())
}

/// The Graph sharing id of a file's address (`u!` + its unpadded
/// base64url), for `/shares/{id}`.
pub fn share_id(url: &str) -> String {
    use base64::Engine;
    format!(
        "u!{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(url)
    )
}

/// The drive item at a SharePoint or OneDrive address (a search result's).
pub async fn item_by_url(client: &TeamsClient, url: &str) -> Result<DriveItem> {
    let v: serde_json::Value = client
        .graph_get(&format!("/shares/{}/driveItem?{SELECT}", share_id(url)))
        .await?
        .json()
        .await?;
    parse_item(&v).ok_or_else(|| anyhow::anyhow!("Not a file: {url}"))
}

/// A file as OneDrive's Copilot pane takes it (its host's
/// updateDataSources, captured from Teams' OneDrive on winpc 2026-11-26):
/// SharePoint's ids, the name, and its size, creation time and extension.
pub fn copilot_source_of(v: &serde_json::Value) -> serde_json::Value {
    let s = |p: &str| {
        v.pointer(p)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let name = s("/name");
    let created = crate::clock::parse_instant(&s("/createdDateTime"))
        .map(crate::clock::iso_ms)
        .unwrap_or_default();
    let extension = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    serde_json::json!({
        "type": "File",
        "value": {
            "uniqueId": s("/sharepointIds/listItemUniqueId"),
            "listId": s("/sharepointIds/listId"),
            "webId": s("/sharepointIds/webId"),
            "siteId": s("/sharepointIds/siteId"),
            "fileName": name,
        },
        "metadata": { "fileSize": v["size"].as_i64().unwrap_or(0), "fileCreated": created, "extension": extension }
    })
}

/// The file's Copilot data source, from Graph.
pub async fn copilot_source(
    client: &TeamsClient,
    drive_id: &str,
    item_id: &str,
) -> Result<serde_json::Value> {
    let (d, i) = (check_id(drive_id)?, check_id(item_id)?);
    let v: serde_json::Value = client
        .graph_get(&format!(
            "/drives/{d}/items/{i}?$select=id,name,size,createdDateTime,sharepointIds"
        ))
        .await?
        .json()
        .await?;
    if v["sharepointIds"]["listItemUniqueId"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        bail!("Copilot can't read this file");
    }
    Ok(copilot_source_of(&v))
}

/// Your OneDrive's site (`https://{tenant}-my.sharepoint.com/personal/{you}`).
pub async fn personal_web_url(client: &TeamsClient) -> Result<String> {
    let v: serde_json::Value = client
        .graph_get("/me/drive?$select=webUrl")
        .await?
        .json()
        .await?;
    let url = v["webUrl"].as_str().unwrap_or_default();
    Ok(url
        .rsplit_once('/')
        .map(|(site, _)| site.to_string())
        .unwrap_or_default())
}

/// Photos and videos in the files you can reach (Graph search).
pub async fn media(client: &TeamsClient) -> Result<Vec<DriveItem>> {
    let q = serde_json::json!({ "requests": [{
        "entityTypes": ["driveItem"],
        "query": { "queryString": "filetype:jpg OR filetype:jpeg OR filetype:png OR filetype:gif OR filetype:heic OR filetype:mp4 OR filetype:mov OR filetype:webm" },
        "size": 100
    }]});
    let v: serde_json::Value = client.graph_post("/search/query", &q).await?.json().await?;
    Ok(v.pointer("/value/0/hitsContainers/0/hits")
        .and_then(|h| h.as_array())
        .into_iter()
        .flatten()
        .filter_map(|h| h.get("resource"))
        .filter_map(parse_item)
        .collect())
}

/// The cloud file picker's Media (OneDrive Photos' AllPhotosView, as
/// Teams' picker asks, measured 2026-11-20): your OneDrive's pictures and
/// videos newest first by when they were taken (`{my site}/_api/v2.1/
/// drives/me/items/root/items?$filter=photo ne null and
/// photo/takenDateTime ge 1900-01-01…&orderby=photo/takenDateTime desc`,
/// 100), each with its size in pixels, when it was taken and a video's
/// length: (item, raw extras {w, h, taken, duration}).
pub async fn photos(client: &TeamsClient) -> Result<Vec<(DriveItem, serde_json::Value)>> {
    let drive: serde_json::Value = client
        .graph_get("/me/drive?$select=webUrl")
        .await?
        .json()
        .await?;
    let web = drive["webUrl"].as_str().unwrap_or_default();
    let site = web
        .rsplit_once('/')
        .map(|(s, _)| s)
        .unwrap_or(web)
        .to_string();
    let origin = crate::auth::token_hosts::sharepoint_origin(&site).context("Your OneDrive")?;
    let token = crate::auth::oauth::access_token_for(&format!("{origin}/.default")).await?;
    let url = format!(
        "{site}/_api/v2.1/drives/me/items/root/items?%24filter=photo+ne+null+and+photo%2FtakenDateTime+ge+1900-01-01T00%3A00%3A00.000Z&orderby=photo%2FtakenDateTime+desc&select=createdBy%2CcreatedDateTime%2CcTag%2Cdescription%2CdriveId%2Cfile%2CfileSystemInfo%2Cid%2Cimage%2ClastModifiedDateTime%2Clocation%2Cname%2CparentReference%2Cphoto%2Cshared%2CsharepointIds%2Csize%2Cvideo%2CwebUrl&top=100"
    );
    let v: serde_json::Value = crate::auth::token_hosts::http_client()
        .get(url)
        .bearer_auth(token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(photos_from(&v))
}

pub fn photos_from(v: &serde_json::Value) -> Vec<(DriveItem, serde_json::Value)> {
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|raw| {
            let mut item = parse_item(raw)?;
            if item.drive_id.is_empty() {
                item.drive_id = raw["driveId"].as_str().unwrap_or_default().to_string();
            }
            let dims = raw.get("image").or_else(|| raw.get("video")).cloned().unwrap_or_default();
            let extras = serde_json::json!({
                "w": dims["width"].as_f64().unwrap_or(0.0), "h": dims["height"].as_f64().unwrap_or(0.0),
                "taken": raw["photo"]["takenDateTime"].as_str().unwrap_or_default(),
                "duration": raw["video"]["duration"].as_f64().unwrap_or(0.0),
                "video": raw.get("video").is_some(),
            });
            Some((item, extras))
        })
        .collect()
}

/// Browse files by People: who shared files with you, in Teams' order,
/// each with their People row's files and their page, as rows (Date
/// shared, Shared by, Activity) carrying Graph's ids for their actions.
pub async fn by_people(client: &TeamsClient) -> Result<Vec<PersonRows>> {
    let now = crate::clock::local_now();
    let rows = |v: Vec<(super::shared_files::SharedFile, DriveItem)>| {
        v.iter()
            .map(|(f, it)| super::shared_files::row(f, it, &now))
            .collect::<Vec<_>>()
    };
    Ok(super::shared_files::people_rows(client)
        .await?
        .into_iter()
        .map(|(p, files, items)| PersonRows {
            name: p.name,
            id: p.id,
            files: rows(files),
            items: rows(items),
        })
        .collect())
}

/// A person in Browse files by People.
#[derive(Debug, Clone, Serialize)]
pub struct PersonRows {
    pub name: String,
    pub id: String,
    /// Their People row's files.
    pub files: Vec<serde_json::Value>,
    /// Their page's files.
    pub items: Vec<serde_json::Value>,
}

/// Meeting files: the recordings Teams keeps in your OneDrive's
/// Recordings folder (empty when there are none).
pub async fn meetings(client: &TeamsClient) -> Result<Vec<DriveItem>> {
    match client
        .graph_get_opt(&format!(
            "/me/drive/root:/Recordings:/children?$top=200&{SELECT}"
        ))
        .await?
    {
        Some(r) => {
            let first = r.json().await.context("Drive reply")?;
            let rows = all_pages(first, GRAPH_V1, MAX_PAGES, |p| graph_page(client, p)).await;
            Ok(parse_items(&rows))
        }
        None => Ok(Vec::new()),
    }
}

/// A deleted item in your OneDrive's recycle bin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deleted {
    pub id: String,
    pub name: String,
    pub deleted: String,
    pub deleted_by: String,
    /// Where it was.
    pub from: String,
    pub size: u64,
}

async fn my_site(client: &TeamsClient) -> Result<String> {
    let d: serde_json::Value = client
        .graph_get("/me/drive?$select=sharePointIds")
        .await?
        .json()
        .await?;
    let site = d
        .pointer("/sharePointIds/siteId")
        .and_then(|s| s.as_str())
        .unwrap_or_default()
        .to_string();
    if site.is_empty() || !site.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        bail!("Your OneDrive's site is unknown");
    }
    Ok(site)
}

/// Your OneDrive's recycle bin (Graph beta).
pub async fn recycle_bin(client: &TeamsClient) -> Result<Vec<Deleted>> {
    let site = my_site(client).await?;
    let beta_page = |path: String| async move {
        anyhow::Ok(
            client
                .graph_beta(&path, None)
                .await?
                .json::<serde_json::Value>()
                .await?,
        )
    };
    let first = beta_page(format!("/sites/{site}/recycleBin/items?$top=200")).await?;
    let rows = all_pages(first, GRAPH_BETA, MAX_PAGES, beta_page).await;
    let s = |x: &serde_json::Value, p: &str| {
        x.pointer(p)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    Ok(rows
        .iter()
        .filter(|i| !s(i, "/id").is_empty())
        .map(|i| Deleted {
            id: s(i, "/id"),
            name: s(i, "/name"),
            deleted: s(i, "/deletedDateTime"),
            deleted_by: s(i, "/deletedBy/user/displayName"),
            from: s(i, "/deletedFromLocation"),
            size: i.get("size").and_then(|n| n.as_u64()).unwrap_or(0),
        })
        .collect())
}

/// Restore recycle-bin items to where they were (Graph beta).
pub async fn restore(client: &TeamsClient, ids: &[String]) -> Result<()> {
    let site = my_site(client).await?;
    for id in ids {
        if !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            bail!("Not a recycle bin item");
        }
    }
    client
        .graph_beta(
            &format!("/sites/{site}/recycleBin/items/restore"),
            Some(&serde_json::json!({ "ids": ids })),
        )
        .await?;
    Ok(())
}

/// Delete recycle-bin items for good (Graph beta).
pub async fn purge(client: &TeamsClient, ids: &[String]) -> Result<()> {
    let site = my_site(client).await?;
    for id in ids {
        if !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            bail!("Not a recycle bin item");
        }
    }
    client
        .graph_beta(
            &format!("/sites/{site}/recycleBin/items/delete"),
            Some(&serde_json::json!({ "ids": ids })),
        )
        .await?;
    Ok(())
}

/// A channel's files folder (its folder in the team's SharePoint library),
/// as Teams' channel Shared tab shows it.
pub async fn channel_folder(
    client: &TeamsClient,
    team_id: &str,
    channel_id: &str,
) -> Result<DriveItem> {
    if uuid::Uuid::parse_str(team_id).is_err() {
        bail!("Not a team");
    }
    let ok = channel_id.starts_with("19:")
        && channel_id.len() < 200
        && channel_id[3..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.@=".contains(&b));
    if !ok {
        bail!("Not a channel");
    }
    // A channel's folder stays where it is: kept for the session after the
    // first look (TASK-0470: two Graph calls, the first often slow, each
    // time the Files tab opened).
    static KEPT: std::sync::Mutex<Vec<((String, String), DriveItem)>> =
        std::sync::Mutex::new(Vec::new());
    let place = (team_id.to_ascii_lowercase(), channel_id.to_string());
    if let Some((_, f)) = KEPT.lock().unwrap().iter().find(|(p, _)| *p == place) {
        return Ok(f.clone());
    }
    let folder = fetch_channel_folder(client, team_id, channel_id).await?;
    let mut kept = KEPT.lock().unwrap();
    kept.retain(|(p, _)| *p != place);
    if kept.len() >= 64 {
        kept.remove(0);
    }
    kept.push((place, folder.clone()));
    Ok(folder)
}

async fn fetch_channel_folder(
    client: &TeamsClient,
    team_id: &str,
    channel_id: &str,
) -> Result<DriveItem> {
    let channel = channel_id.replace(':', "%3A").replace('@', "%40");
    let path = format!("/teams/{team_id}/channels/{channel}/filesFolder");
    // The first look at a channel's folder can make SharePoint create it,
    // which may time out (504) once; it's there on the next try.
    let resp = match client.graph_get(&path).await {
        Ok(r) => r,
        Err(e) if format!("{e:#}").contains("HTTP 504") => {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            client.graph_get(&path).await?
        }
        Err(e) => return Err(e),
    };
    let v: serde_json::Value = resp.json().await?;
    let mut folder = parse_item(&v).context("The channel has no files folder")?;
    // filesFolder takes no $select: its SharePoint address (for Share)
    // comes from the item itself.
    if folder.sp_item.is_empty()
        && !folder.drive_id.is_empty()
        && let Ok(r) = client
            .graph_get(&format!(
                "/drives/{}/items/{}?$select=sharepointIds",
                folder.drive_id, folder.id
            ))
            .await
    {
        let ids: serde_json::Value = r.json().await.unwrap_or_default();
        let g = |k: &str| {
            ids["sharepointIds"][k]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        folder.sp_site = g("siteUrl");
        folder.sp_list = g("listId");
        folder.sp_item = g("listItemUniqueId");
    }
    Ok(folder)
}

/// Download a file into `dir` (a free name is chosen if it exists).
pub async fn download(client: &TeamsClient, item: &DriveItem, dir: &Path) -> Result<PathBuf> {
    if item.is_folder {
        bail!("{} is a folder", item.name);
    }
    let mut resp = client
        .graph_get(&format!("{}/content", item_path(&item.drive_id, &item.id)?))
        .await?;
    // (Streamed to the file: never held whole in memory.)
    save_unique_stream(&mut resp, dir, &item.name).await
}

/// Upload a local file into a folder (`folder_id` empty: your OneDrive's
/// root). An existing name gets a numbered copy, as OneDrive does.
pub async fn upload(
    client: &TeamsClient,
    drive_id: &str,
    folder_id: &str,
    path: &Path,
) -> Result<DriveItem> {
    upload_with(client, drive_id, folder_id, path, &|_| {}).await
}

/// [`upload`], telling `sent` the bytes up so far (Create or upload's
/// progress bar, TASK-0638).
pub async fn upload_with(
    client: &TeamsClient,
    drive_id: &str,
    folder_id: &str,
    path: &Path,
    sent: &(dyn Fn(u64) + Send + Sync),
) -> Result<DriveItem> {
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
    let parent = if folder_id.is_empty() && drive_id.is_empty() {
        "/me/drive/root".to_string()
    } else if folder_id.is_empty() {
        format!("/drives/{}/root", check_id(drive_id)?)
    } else {
        item_path(drive_id, folder_id)?
    };
    let target = format!("{parent}:/{}:", seg(&name));
    let v: serde_json::Value = if meta.len() <= 4 * 1024 * 1024 {
        let v = client
            .graph_put_bytes(
                &format!("{target}/content?@microsoft.graph.conflictBehavior=rename"),
                tokio::fs::read(path).await?,
                "application/octet-stream",
            )
            .await?
            .json()
            .await
            .context("Upload reply")?;
        sent(meta.len());
        v
    } else {
        // A large file goes up a chunk at a time, read from disk as it
        // goes (TASK-0470).
        upload_file_in_session_with(client, &target, path, "rename", sent).await?
    };
    parse_item(&v).context("Upload reply had no item")
}

/// Make a folder (a numbered name if it exists).
pub async fn new_folder(
    client: &TeamsClient,
    drive_id: &str,
    parent_id: &str,
    name: &str,
) -> Result<DriveItem> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        bail!("That folder name isn't allowed");
    }
    let parent = if parent_id.is_empty() && drive_id.is_empty() {
        "/me/drive/root".to_string()
    } else if parent_id.is_empty() {
        format!("/drives/{}/root", check_id(drive_id)?)
    } else {
        item_path(drive_id, parent_id)?
    };
    let body = serde_json::json!({ "name": name, "folder": {}, "@microsoft.graph.conflictBehavior": "rename" });
    let v: serde_json::Value = client
        .graph_post(&format!("{parent}/children"), &body)
        .await?
        .json()
        .await?;
    parse_item(&v).context("New folder reply had no item")
}

/// Move an item to the recycle bin.
pub async fn delete(client: &TeamsClient, drive_id: &str, item_id: &str) -> Result<()> {
    client.graph_delete(&item_path(drive_id, item_id)?).await?;
    Ok(())
}

/// Characters OneDrive refuses in a name.
pub fn bad_name(name: &str) -> bool {
    let n = name.trim();
    n.is_empty() || n.ends_with('.') || n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}

/// Rename an item (Teams' Rename: the name with its extension).
pub async fn rename(client: &TeamsClient, drive_id: &str, item_id: &str, name: &str) -> Result<()> {
    if bad_name(name) {
        bail!("That name isn't allowed");
    }
    client
        .graph_patch(
            &item_path(drive_id, item_id)?,
            &serde_json::json!({ "name": name.trim() }),
        )
        .await?;
    Ok(())
}

/// One item, by id.
pub async fn item(client: &TeamsClient, drive_id: &str, item_id: &str) -> Result<DriveItem> {
    let v: serde_json::Value = client
        .graph_get(&format!("{}?{SELECT}", item_path(drive_id, item_id)?))
        .await?
        .json()
        .await?;
    parse_item(&v).context("The item didn't come back")
}

/// A drive's top folder (your OneDrive's when `drive_id` is empty), for the
/// Move to / Copy to picker.
pub async fn root(client: &TeamsClient, drive_id: &str) -> Result<DriveItem> {
    let path = if drive_id.is_empty() {
        "/me/drive/root".to_string()
    } else {
        format!("/drives/{}/root", check_id(drive_id)?)
    };
    let v: serde_json::Value = client
        .graph_get(&format!("{path}?{SELECT}"))
        .await?
        .json()
        .await?;
    let mut item = parse_item(&v).context("The drive's folder didn't come back")?;
    // The root's own name is "root"; the picker shows the drive's.
    item.name = String::new();
    Ok(item)
}

/// A folder as Graph has it (with `root`, `parentReference` and
/// `sharepointIds`), for Create or upload's new files: `item_id` empty is
/// the drive's top (both empty: your OneDrive's).
pub async fn folder_json(
    client: &TeamsClient,
    drive_id: &str,
    item_id: &str,
) -> Result<serde_json::Value> {
    let path = if item_id.is_empty() && drive_id.is_empty() {
        "/me/drive/root".to_string()
    } else if item_id.is_empty() {
        format!("/drives/{}/root", check_id(drive_id)?)
    } else {
        item_path(drive_id, item_id)?
    };
    Ok(client
        .graph_get(&format!(
            "{path}?$select=id,name,root,parentReference,sharepointIds,webUrl"
        ))
        .await?
        .json()
        .await?)
}

/// An item in a folder, by its name (`folder_id` empty: the drive's top).
pub async fn child(
    client: &TeamsClient,
    drive_id: &str,
    folder_id: &str,
    name: &str,
) -> Result<DriveItem> {
    let parent = if folder_id.is_empty() && drive_id.is_empty() {
        "/me/drive/root".to_string()
    } else if folder_id.is_empty() {
        format!("/drives/{}/root", check_id(drive_id)?)
    } else {
        item_path(drive_id, folder_id)?
    };
    let v: serde_json::Value = client
        .graph_get(&format!("{parent}:/{}:?{SELECT}", seg(name)))
        .await?
        .json()
        .await?;
    parse_item(&v).context("The item didn't come back")
}

/// The item's 320 x 180 picture (the Details pane's), saved in OST's cache;
/// None when it has none.
pub async fn thumbnail(client: &TeamsClient, item: &DriveItem) -> Result<Option<PathBuf>> {
    thumbnail_sized(client, item, "c320x180").await
}

/// The item's picture at one of Graph's sizes ("medium", "c320x180"),
/// cached; None when it has none.
pub async fn thumbnail_sized(
    client: &TeamsClient,
    item: &DriveItem,
    size: &str,
) -> Result<Option<PathBuf>> {
    if !size.bytes().all(|b| b.is_ascii_alphanumeric()) {
        bail!("Not a thumbnail size");
    }
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .context("No cache folder")?
        .join("ost/thumbs");
    std::fs::create_dir_all(&dir)?;
    // The cached copy first.
    let (path, keep) = thumb_file(&dir, item, size)?;
    if super::disk_cache::fresh(&path, keep) {
        super::disk_cache::touch(&path);
        return Ok(Some(path));
    }
    let Some(resp) = client
        .graph_get_opt(&format!(
            "{}/thumbnails/0/{size}/content",
            item_path(&item.drive_id, &item.id)?
        ))
        .await?
    else {
        return Ok(None);
    };
    let bytes = resp.bytes().await.context("Thumbnail")?;
    if bytes.is_empty() {
        return Ok(None);
    }
    std::fs::write(&path, &bytes)?;
    Ok(Some(path))
}

/// How long a cached thumbnail is used: while its file is unchanged when
/// the item's last change is known (it's in the name), else an hour.
const THUMB_KEEP_VERSIONED: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);
const THUMB_KEEP: std::time::Duration = std::time::Duration::from_secs(3600);

/// Where an item's thumbnail of `size` is cached in `dir`, and how long
/// that copy is used.
fn thumb_file(dir: &Path, item: &DriveItem, size: &str) -> Result<(PathBuf, std::time::Duration)> {
    let id = check_id(&item.id)?;
    Ok(if item.modified.is_empty() {
        (dir.join(format!("{id}-{size}.jpg")), THUMB_KEEP)
    } else {
        (
            dir.join(format!(
                "{id}-{size}-{}.jpg",
                super::disk_cache::tag(&item.modified)
            )),
            THUMB_KEEP_VERSIONED,
        )
    })
}

/// What Preview shows for a file: its text, a picture, or PDF pages (Office
/// files converted by Graph, as OST can't embed Office for the web).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    /// "text", "image", "pdf" or "none".
    pub kind: String,
    pub text: String,
    pub path: String,
}

const TEXT_KINDS: &[&str] = &[
    "txt", "md", "json", "xml", "log", "csv", "css", "js", "ts", "html", "htm", "yaml", "yml",
    "ini", "cfg", "py", "rs", "sh", "c", "h", "cpp", "java", "cs", "sql", "toml",
];
const IMAGE_KINDS: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp"];
const OFFICE_KINDS: &[&str] = &[
    "doc", "docx", "docm", "dot", "dotx", "rtf", "odt", "ppt", "pptx", "pptm", "pps", "ppsx",
    "odp", "xls", "xlsx", "xlsm", "xlsb", "ods",
];
/// Text previews stop here.
const TEXT_LIMIT: usize = 1 << 20;

pub fn preview_kind(kind: &str) -> &'static str {
    let k = kind.to_ascii_lowercase();
    if TEXT_KINDS.contains(&k.as_str()) {
        "text"
    } else if IMAGE_KINDS.contains(&k.as_str()) {
        "image"
    } else if k == "pdf" || OFFICE_KINDS.contains(&k.as_str()) {
        "pdf"
    } else {
        "none"
    }
}

/// Fetch what Preview shows for `item`.
pub async fn preview(client: &TeamsClient, item: &DriveItem) -> Result<Preview> {
    let kind = preview_kind(&item.kind);
    if kind == "none" || item.is_folder {
        return Ok(Preview {
            kind: "none".into(),
            text: String::new(),
            path: String::new(),
        });
    }
    let convert = kind == "pdf" && !item.kind.eq_ignore_ascii_case("pdf");
    let url = format!(
        "{}/content{}",
        item_path(&item.drive_id, &item.id)?,
        if convert { "?format=pdf" } else { "" }
    );
    let mut resp = client.graph_get(&url).await?;
    if kind == "text" {
        // Only the start is read (and shown), however large the file.
        let cut = super::disk_cache::read_prefix(&mut resp, TEXT_LIMIT)
            .await
            .context("Preview")?;
        return Ok(Preview {
            kind: "text".into(),
            text: String::from_utf8_lossy(&cut).into_owned(),
            path: String::new(),
        });
    }
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .context("No cache folder")?
        .join("ost/preview");
    crate::private_fs::create_private_dir(&dir)?;
    let ext = if kind == "pdf" {
        "pdf".to_string()
    } else {
        item.kind.to_ascii_lowercase()
    };
    let path = dir.join(format!("{}.{ext}", check_id(&item.id)?));
    super::disk_cache::stream_to_private(&mut resp, &path)
        .await
        .context("Preview")?;
    Ok(Preview {
        kind: kind.into(),
        text: String::new(),
        path: format!("file://{}", path.display()),
    })
}

/// A folder the Move / Copy picker's search found, as Teams lists it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FolderHit {
    #[serde(flatten)]
    pub item: DriveItem,
    /// "Created by: {name}" under the name.
    pub created_by: String,
    /// Modified as OneDrive's search words it ("Sun at 3:41 PM").
    pub modified_text: String,
    /// Location's parts: "My files", "{name}'s OneDrive" or the site, then
    /// the folders under the library (the item itself left out).
    pub location: Vec<String>,
    /// In your own OneDrive (Location then has no site picture).
    pub same_site: bool,
    /// The folder it is in, which its Location opens.
    pub parent_id: String,
    /// Location's picture: the site ("site": its logo) or the person
    /// whose OneDrive it is ("person"); none in your own OneDrive.
    pub location_web: String,
    pub location_kind: String,
    /// For a person's OneDrive, whose picture Location shows: the hit's
    /// author account (OneDrive reads `AuthorOWSUSER`, "account|name|…").
    pub location_author: String,
}

/// The picker's date filter: All dates, Today, Last 7 days, Last 30 days,
/// Last 3 months, In the last year (OneDrive counts 0, 7, 30, 90 and 365
/// days back).
pub fn date_filter_days(key: &str) -> Option<i64> {
    match key {
        "today" => Some(0),
        "last7Days" => Some(7),
        "last30Days" => Some(30),
        "last3Months" => Some(90),
        "lastYear" => Some(365),
        _ => None,
    }
}

/// The picker's search as Teams' file picker asks SharePoint search:
/// folders only (no OneNote notebooks or Site Assets), My files limited to
/// your OneDrive's library (`docs`), and the date filter as " AND
/// (LastModifiedTime>=…)" from midnight UTC that many days back.
fn folder_query(
    q: &str,
    docs: Option<&str>,
    people: &[String],
    since_ms: Option<i64>,
) -> (String, String) {
    let mut query = q.to_string();
    if let Some(d) = docs {
        query += &format!(" (path:\"{d}\" OR ParentLink:\"{d}*\" OR DocumentLink:\"{d}*\")");
    }
    // The Person filter (OneDrive's): each name as editor or author.
    if !people.is_empty() {
        let names: Vec<String> = people
            .iter()
            .map(|n| format!("ModifiedBy:\"{n}\" OR author:\"{n}\""))
            .collect();
        query += &format!(" AND ({})", names.join(" OR "));
    }
    if let Some(ms) = since_ms {
        let day = ms - ms.rem_euclid(86_400_000);
        if let Some(t) = crate::clock::from_ms(day) {
            query += &format!(" AND (LastModifiedTime>={} )", crate::clock::iso_ms(t));
        }
    }
    let template = "({searchterms}) ContentTypeId:0x0120* NOT HtmlFileType:\"OneNote.Notebook\" NOT ParentLink:SiteAssets".to_string();
    (query, template)
}

/// Location as OneDrive's search draws it: the item's path under its web
/// (`web`), first "My files" for your own OneDrive (`personal`), "{site}'s
/// OneDrive" for someone else's ("Shared" when unnamed), else the site's
/// title (else the web address's last two parts); then its folders, with
/// the library itself left out when it is Documents or Shared Documents.
fn location(
    item_url: &str,
    web: &str,
    site_title: &str,
    template: i64,
    personal: &str,
) -> (Vec<String>, bool) {
    let (item, web) = (
        super::copy_jobs::folder_url(item_url),
        super::copy_jobs::folder_url(web),
    );
    if web.is_empty() {
        return (Vec::new(), false);
    }
    // Under its web, else (a Loop workspace's items) just the site.
    let rel = item
        .get(web.len() + 1..)
        .filter(|_| item.to_lowercase().starts_with(&(web.to_lowercase() + "/")))
        .unwrap_or_default();
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let same = !personal.is_empty()
        && web
            .trim_end_matches('/')
            .eq_ignore_ascii_case(personal.trim_end_matches('/'));
    let first = if same {
        "My files".to_string()
    } else if template == 21 {
        if site_title.is_empty() {
            "Shared".to_string()
        } else {
            format!("{site_title}'s OneDrive")
        }
    } else if !site_title.is_empty() {
        site_title.to_string()
    } else {
        let w: Vec<&str> = web.split('/').collect();
        if w.len() >= 2 {
            format!("{}-{}", w[w.len() - 2], w[w.len() - 1])
        } else {
            String::new()
        }
    };
    let mut out = vec![first];
    let folders = &parts[..parts.len().saturating_sub(1)];
    let lib = |p: &str| p == "Documents" || p == "Shared Documents";
    if !(folders.is_empty() || folders.len() == 1 && lib(folders[0])) {
        let from = usize::from(lib(folders[0]));
        out.extend(folders[from..].iter().map(|p| p.to_string()));
    }
    (out, same)
}

fn hit(h: &serde_json::Value, personal: &str, now: &jiff::ZonedDateTime) -> Option<FolderHit> {
    let r = &h["resource"];
    let f = &r["listItem"]["fields"];
    let mut item = parse_item(r)?;
    item.is_folder = true;
    item.kind.clear();
    if item.drive_id.is_empty() {
        item.drive_id = r["parentReference"]["driveId"]
            .as_str()
            .unwrap_or_default()
            .to_string();
    }
    let st = |k: &str| f[k].as_str().unwrap_or_default().to_string();
    let web = [st("spWebUrl"), st("spSiteURL")]
        .into_iter()
        .find(|w| !w.is_empty())
        .unwrap_or_default();
    let template = f["siteTemplateId"]
        .as_i64()
        .or_else(|| f["siteTemplateId"].as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0);
    let (location, same_site) = location(&item.web_url, &web, &st("siteTitle"), template, personal);
    let modified_text = crate::clock::parse_instant(&item.modified)
        .map(|t| super::list_rows::activity_time(&crate::clock::local(t), now))
        .unwrap_or_default();
    Some(FolderHit {
        created_by: r["createdBy"]["user"]["displayName"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        modified_text,
        location,
        same_site,
        parent_id: r["parentReference"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        location_kind: if same_site || web.is_empty() {
            String::new()
        } else if template == 21 {
            "person".into()
        } else {
            "site".into()
        },
        location_web: web,
        location_author: st("authorOWSUSER")
            .split('|')
            .next()
            .unwrap_or_default()
            .trim()
            .to_string(),
        item,
    })
}

/// Search for the Move/Copy picker, as Teams': folders only, in your
/// OneDrive ("My files") or everything you can reach ("All files"), 25 by
/// relevance; `days` is the date filter (see `date_filter_days`).
pub async fn search_folders(
    client: &TeamsClient,
    query: &str,
    all: bool,
    days: Option<i64>,
    people: &[String],
) -> Result<Vec<FolderHit>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let personal = super::quick_access::personal_site(client)
        .await
        .unwrap_or_default();
    if !all && personal.is_empty() {
        bail!("Your OneDrive's address is unknown");
    }
    let docs = format!("{personal}/Documents");
    let now = crate::clock::local_now();
    let since = days.map(|d| crate::clock::millis(now.timestamp()) - 86_400_000 * d);
    let (query_string, template) = folder_query(q, (!all).then_some(docs.as_str()), people, since);
    let body = serde_json::json!({ "requests": [{
        "entityTypes": ["driveItem"],
        "query": { "queryString": query_string, "queryTemplate": template },
        "from": 0, "size": 25,
        "fields": ["id", "name", "size", "webUrl", "parentReference", "lastModifiedDateTime", "lastModifiedBy", "createdBy", "folder", "file", "sharepointIds",
            "IsContainer", "SiteTitle", "SPWebUrl", "SPSiteURL", "SiteTemplateId", "ParentLink", "AuthorOWSUSER"]
    }] });
    let v: serde_json::Value = client
        .graph_post("/search/query", &body)
        .await?
        .json()
        .await
        .context("Search reply")?;
    Ok(v["value"][0]["hitsContainers"][0]["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| hit(h, &personal, &now))
        .collect())
}

/// People for the picker search's Person filter: your organization's people
/// (and guests) matching what you type, or your most relevant ones before
/// you type (OneDrive asks its people picker for 30 at most).
pub async fn people_search(client: &TeamsClient, query: &str) -> Result<Vec<serde_json::Value>> {
    let q = query.trim().replace('"', "");
    let path = if q.is_empty() {
        "/me/people?$top=10&$select=id,displayName,scoredEmailAddresses,userPrincipalName,personType".to_string()
    } else {
        format!(
            "/me/people?$search=%22{}%22&$top=30&$select=id,displayName,scoredEmailAddresses,userPrincipalName,personType",
            url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>()
        )
    };
    let v: serde_json::Value = client
        .graph_get(&path)
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(v["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["personType"]["class"] == "Person" && matches!(p["personType"]["subclass"].as_str(), Some("OrganizationUser") | Some("Guest")))
        .map(|p| {
            serde_json::json!({ "name": p["displayName"], "id": p["id"],
                "email": p["scoredEmailAddresses"][0]["address"].as_str().or_else(|| p["userPrincipalName"].as_str()).unwrap_or_default() })
        })
        .collect())
}

/// Location's picture for a search hit (OneDrive's): a site's logo from
/// your OneDrive's `siteiconmanager/getsitelogo` (saved in OST's cache), or
/// the directory id of the person whose OneDrive it is (their drive's owner).
pub async fn location_picture(
    client: &TeamsClient,
    web: &str,
    person: bool,
    author: &str,
) -> Result<serde_json::Value> {
    let web = web.trim_end_matches('/');
    let host = web.split('/').take(3).collect::<Vec<_>>().join("/");
    // OneDrive's picker shows the hit's author (AuthorOWSUSER's account) for
    // a person's OneDrive; the drive's owner when that's missing (a drive
    // you can't open whole has no owner to read).
    if person && !author.is_empty() && !author.contains('/') {
        let v: serde_json::Value = client
            .graph_get(&format!(
                "/users/{}?$select=id,displayName",
                url::form_urlencoded::byte_serialize(author.as_bytes()).collect::<String>()
            ))
            .await?
            .error_for_status()?
            .json()
            .await?;
        return Ok(serde_json::json!({ "oid": v["id"], "name": v["displayName"] }));
    }
    if person {
        let hostname = host.trim_start_matches("https://");
        let path = web.strip_prefix(&host).unwrap_or_default();
        let v: serde_json::Value = client
            .graph_get(&format!("/sites/{hostname}:{path}:/drive?$select=owner"))
            .await?
            .error_for_status()?
            .json()
            .await?;
        return Ok(
            serde_json::json!({ "oid": v["owner"]["user"]["id"], "name": v["owner"]["user"]["displayName"] }),
        );
    }
    // The cached logo first (a site's logo seldom changes: a day).
    let path = site_logo_file(web)?;
    if super::disk_cache::fresh(&path, SITE_LOGO_KEEP) {
        super::disk_cache::touch(&path);
        return Ok(serde_json::json!({ "path": format!("file://{}", path.display()) }));
    }
    let personal = super::quick_access::personal_site(client).await?;
    let q: String = url::form_urlencoded::byte_serialize(format!("'{web}'").as_bytes()).collect();
    let url = format!(
        "{}/_api/siteiconmanager/getsitelogo?siteUrl={q}",
        personal.trim_end_matches('/')
    );
    let phost = crate::auth::token_hosts::ensure_sharepoint(&url)?;
    let token = crate::auth::oauth::access_token_for(&format!("{phost}/.default")).await?;
    let resp = crate::auth::token_hosts::http_client()
        .get(&url)
        .bearer_auth(token)
        .send()
        .await?
        .error_for_status()?;
    let bytes = resp.bytes().await?;
    if bytes.is_empty() {
        bail!("No logo");
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &bytes)?;
    Ok(serde_json::json!({ "path": format!("file://{}", path.display()) }))
}

/// How long a cached site logo is used before it's fetched again.
const SITE_LOGO_KEEP: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// Where a site's logo is cached (`sitelogos` in OST's cache).
fn site_logo_file(web: &str) -> Result<PathBuf> {
    Ok(super::disk_cache::base()
        .context("No cache folder")?
        .join("sitelogos")
        .join(site_logo_name(web)))
}

/// A site logo's file name: the address made safe, and a hash of the
/// address itself (sites whose addresses differ only in punctuation, such
/// as `team-a` and `team_a`, get files of their own).
fn site_logo_name(web: &str) -> String {
    let name: String = web
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(120)
        .collect();
    format!("{name}-{}.img", super::disk_cache::tag(web))
}

/// Open in app: a copy of the file in this profile's own folder, for the
/// desktop's own app to open. A copy OST wrote and nobody changed since is
/// replaced the next time; one changed since (saved from its app) is
/// never overwritten: the new copy gets a name of its own beside it.
pub async fn local_copy(client: &TeamsClient, item: &DriveItem) -> Result<PathBuf> {
    local_copy_if(client, item, |_| true).await
}

/// [`local_copy`], only when `kind_ok` accepts the name the copy is saved
/// under (the item's own, as the service names it): checked before
/// anything is downloaded, so a caller that hands the copy to the
/// desktop's app for its type decides on the file it really gets, never
/// on a name a message showed for it.
pub async fn local_copy_if(
    client: &TeamsClient,
    item: &DriveItem,
    kind_ok: impl Fn(&str) -> bool,
) -> Result<PathBuf> {
    if item.is_folder {
        bail!("{} is a folder", item.name);
    }
    let name = Path::new(&item.name)
        .file_name()
        .and_then(|n| n.to_str())
        .context("Bad file name")?;
    if !kind_ok(name) {
        bail!("{name} isn't a kind of file OST opens in an app");
    }
    // (This profile's own folder, owner-only, never through a link; it
    // goes at sign-out: TASK-0996.)
    let id = check_id(&item.id)?;
    let open = crate::private_fs::account_dir("open").context("No cache folder")?;
    let dir = crate::private_fs::private_dirs_below(&open, &[id])?;
    let mut resp = client
        .graph_get(&format!("{}/content", item_path(&item.drive_id, &item.id)?))
        .await?;
    save_copy(&mut resp, &dir, name).await
}

/// Download a copy of `name` into `dir` and name it only once it's all
/// there ([`copy_target`]): a copy saved from its app while a large file
/// was downloading is never replaced. Recorded as OST wrote it.
async fn save_copy<S: super::disk_cache::ChunkSource>(
    src: &mut S,
    dir: &Path,
    name: &str,
) -> Result<PathBuf> {
    let part = super::disk_cache::stream_to_private_part(src, dir)
        .await
        .context("Download")?;
    let path = copy_target(dir, name);
    if let Err(e) = std::fs::rename(&part, &path) {
        let _ = std::fs::remove_file(&part);
        return Err(e).context("Download");
    }
    if let Some(n) = path.file_name().and_then(|n| n.to_str()) {
        record_copy(dir, n);
    }
    Ok(path)
}

/// The file in a copy's folder that says what OST wrote there: each
/// copy's name, size and modification time as written.
const COPIES_RECORD: &str = ".ost-copies.json";

/// What OST wrote in `dir` (name: [size, modified ns]).
fn copies_record(dir: &Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read(dir.join(COPIES_RECORD))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// A file's size and modification time (ns), as a copy's record keeps
/// them; None for a link, a folder or a file that's gone.
fn copy_stamp(path: &Path) -> Option<(u64, u128)> {
    let m = std::fs::symlink_metadata(path).ok()?;
    if !m.file_type().is_file() {
        return None;
    }
    let ns = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((m.len(), ns))
}

/// Remember `dir/name` as OST wrote it (a copy handed to an app: a
/// document opened in it, a calendar attachment).
pub fn record_copy(dir: &Path, name: &str) {
    let Some((len, ns)) = copy_stamp(&dir.join(name)) else {
        return;
    };
    let mut record = copies_record(dir);
    record.insert(name.to_string(), serde_json::json!([len, ns.to_string()]));
    let bytes = serde_json::to_vec(&record).unwrap_or_default();
    if let Err(e) = crate::private_fs::write_private(&dir.join(COPIES_RECORD), &bytes) {
        tracing::warn!("open in app: the copy isn't recorded: {e}");
    }
}

/// `dir/name` is a copy as OST wrote it, changed by nobody since. A copy
/// with no record (or an unreadable one) counts as changed: it's kept.
pub fn copy_is_unchanged(dir: &Path, name: &str) -> bool {
    let Some((len, ns)) = copy_stamp(&dir.join(name)) else {
        return false;
    };
    copies_record(dir).get(name).is_some_and(|v| {
        v[0].as_u64() == Some(len) && v[1].as_str() == Some(ns.to_string().as_str())
    })
}

/// Whether `name` in a copy's folder is OST's own record, not a copy.
pub fn is_copies_record(name: &str) -> bool {
    name == COPIES_RECORD
}

/// Where a new copy of `name` goes in `dir`: its own name when nothing is
/// there or OST's unchanged copy is (replaced), else the first free
/// `name (2).ext`, `name (3).ext`... (an edited copy is never written
/// over).
fn copy_target(dir: &Path, name: &str) -> PathBuf {
    let free = |n: &str| {
        let p = dir.join(n);
        std::fs::symlink_metadata(&p).is_err() || copy_is_unchanged(dir, n)
    };
    if free(name) {
        return dir.join(name);
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|i| format!("{stem} ({i}){ext}"))
        .find(|n| free(n))
        .map(|n| dir.join(n))
        .unwrap_or_else(|| dir.join(name))
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    /// Open in app: a copy changed since OST wrote it (saved from its app)
    /// is never written over; OST's unchanged one is replaced (TASK-0995).
    #[test]
    fn an_edited_copy_is_never_written_over() {
        let dir =
            std::env::temp_dir().join(format!("ost-copies-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        // Nothing there: its own name.
        assert_eq!(copy_target(&dir, "Report.docx"), dir.join("Report.docx"));
        std::fs::write(dir.join("Report.docx"), b"as fetched").unwrap();
        record_copy(&dir, "Report.docx");
        assert!(copy_is_unchanged(&dir, "Report.docx"));
        // Unchanged: replaced next time.
        assert_eq!(copy_target(&dir, "Report.docx"), dir.join("Report.docx"));
        // Saved from its app: kept, the new copy beside it.
        std::fs::write(dir.join("Report.docx"), b"my edits, longer").unwrap();
        assert!(!copy_is_unchanged(&dir, "Report.docx"));
        assert_eq!(
            copy_target(&dir, "Report.docx"),
            dir.join("Report (2).docx")
        );
        std::fs::write(dir.join("Report (2).docx"), b"x").unwrap();
        // (No record for it: counts as changed too.)
        assert!(!copy_is_unchanged(&dir, "Report (2).docx"));
        assert_eq!(
            copy_target(&dir, "Report.docx"),
            dir.join("Report (3).docx")
        );
        // Same size, saved later: changed.
        std::fs::write(dir.join("a.txt"), b"one").unwrap();
        record_copy(&dir, "a.txt");
        let f = std::fs::File::options()
            .write(true)
            .open(dir.join("a.txt"))
            .unwrap();
        f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        drop(f);
        assert!(!copy_is_unchanged(&dir, "a.txt"));
        // A link in a copy's place is never a copy of OST's.
        std::os::unix::fs::symlink(dir.join("a.txt"), dir.join("l.txt")).unwrap();
        assert!(!copy_is_unchanged(&dir, "l.txt"));
        assert_eq!(copy_target(&dir, "l.txt"), dir.join("l (2).txt"));
        assert_eq!(copy_target(&dir, "noext"), dir.join("noext"));
        assert!(is_copies_record(".ost-copies.json"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A download whose first chunk comes once the copy already there has
    /// been saved from its app (a large file still coming in).
    struct SavedMeanwhile(Option<PathBuf>);

    impl super::super::disk_cache::ChunkSource for SavedMeanwhile {
        async fn next_chunk(&mut self) -> Result<Option<bytes::Bytes>> {
            Ok(self.0.take().map(|copy| {
                std::fs::write(copy, b"saved during the download").unwrap();
                bytes::Bytes::from_static(b"as fetched again")
            }))
        }
    }

    /// Open in app again while the first copy is open: a save made while
    /// the new copy downloads is never replaced by it (TASK-0998).
    #[tokio::test]
    async fn a_copy_saved_during_the_download_is_kept() {
        let dir =
            std::env::temp_dir().join(format!("ost-copies-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = save_copy(&mut SavedMeanwhile(None), &dir, "Plan.docx").await;
        assert_eq!(first.unwrap(), dir.join("Plan.docx"));
        assert!(copy_is_unchanged(&dir, "Plan.docx"));
        let copy = dir.join("Plan.docx");
        let again = save_copy(&mut SavedMeanwhile(Some(copy.clone())), &dir, "Plan.docx")
            .await
            .unwrap();
        assert_eq!(again, dir.join("Plan (2).docx"));
        assert_eq!(std::fs::read(&copy).unwrap(), b"saved during the download");
        assert_eq!(std::fs::read(&again).unwrap(), b"as fetched again");
        assert!(copy_is_unchanged(&dir, "Plan (2).docx"));
        // No part file left behind.
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
            .collect();
        assert!(left.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn libraries_come_from_one_batch_in_the_teams_order() {
        let team = |id: &str, name: &str| super::super::TeamInfo {
            id: id.into(),
            name: name.into(),
            channels: Vec::new(),
            expanded: false,
        };
        let teams = [team("a", "Alpha"), team("b", "Beta"), team("c", "Gamma")];
        // Graph's $batch answered Beta's drive with an error (None).
        let drives = [
            Some(serde_json::json!({ "id": "d-a", "name": "Documents", "webUrl": "https://x/a" })),
            None,
            Some(serde_json::json!({ "id": "d-c", "name": "Documents" })),
        ];
        let libs = libraries_from(&teams, &drives);
        assert_eq!(
            libs.iter()
                .map(|l| (l.drive_id.as_str(), l.site.as_str()))
                .collect::<Vec<_>>(),
            [("d-a", "Alpha"), ("d-c", "Gamma")]
        );
        assert_eq!(libs[0].web_url, "https://x/a");
        assert_eq!(libs[1].web_url, "");
    }

    #[test]
    fn copilot_source_is_onedrives() {
        // Teams' OneDrive told its Copilot pane (winpc, 2026-11-26):
        // {"type":"File","value":{"uniqueId":"d9840407-…","listId":"c300f6d2-…",
        // "webId":"a3305c60-…","siteId":"86beb970-…","fileName":"0.2.0 release
        // checklist.loop"},"metadata":{"fileSize":1354,"fileCreated":
        // "2026-11-23T15:10:12.000Z","extension":"loop"}}
        let v = serde_json::json!({
            "name": "0.2.0 release checklist.loop", "size": 1354, "createdDateTime": "2026-11-23T15:10:12Z",
            "sharepointIds": { "listItemUniqueId": "d9840407", "listId": "c300f6d2", "webId": "a3305c60", "siteId": "86beb970" }
        });
        assert_eq!(
            copilot_source_of(&v).to_string(),
            r#"{"metadata":{"extension":"loop","fileCreated":"2026-11-23T15:10:12.000Z","fileSize":1354},"type":"File","value":{"fileName":"0.2.0 release checklist.loop","listId":"c300f6d2","siteId":"86beb970","uniqueId":"d9840407","webId":"a3305c60"}}"#
        );
    }

    #[test]
    fn favorites_send_onedrive_ids_else_the_address() {
        let ids = serde_json::json!({ "webUrl": "https://x-my.sharepoint.com/personal/a/Documents/Plans",
            "sharepointIds": { "siteId": "0a1b2c3d-0000-4000-8000-000000000001", "webId": "0a1b2c3d-0000-4000-8000-000000000002",
                               "listId": "0a1b2c3d-0000-4000-8000-000000000003", "listItemUniqueId": "0a1b2c3d-0000-4000-8000-000000000004",
                               "siteUrl": "https://x-my.sharepoint.com/personal/a" } });
        assert_eq!(
            favorite_body(&ids)["value"][0],
            serde_json::json!({ "siteId": "0a1b2c3d-0000-4000-8000-000000000001", "webId": "0a1b2c3d-0000-4000-8000-000000000002",
                                "listId": "0a1b2c3d-0000-4000-8000-000000000003", "listItemUniqueId": "0a1b2c3d-0000-4000-8000-000000000004" })
        );
        let mut partial = ids.clone();
        partial["sharepointIds"]["webId"] =
            serde_json::json!("00000000-0000-0000-0000-000000000000");
        assert_eq!(
            favorite_body(&partial)["value"][0],
            serde_json::json!({ "siteUrl": "https://x-my.sharepoint.com/personal/a/", "url": "https://x-my.sharepoint.com/personal/a/Documents/Plans" })
        );
    }

    #[test]
    fn an_unplaced_favorite_takes_its_listed_ids() {
        let entry = serde_json::json!([{ "file": { "SharePointItem": {
            "SiteId": "0a1b2c3d-0000-4000-8000-000000000001", "WebId": "0a1b2c3d-0000-4000-8000-000000000002",
            "ListId": "0a1b2c3d-0000-4000-8000-000000000003", "UniqueId": "0A1B2C3D-0000-4000-8000-000000000004",
            "SitePath": "https://x-my.sharepoint.com/personal/a", "FileUrl": "https://x-my.sharepoint.com/personal/a/Documents/Plans" } } }]);
        let reply = serde_json::json!({ "value": entry.to_string() });
        assert_eq!(
            listed_favorite_body(&reply, "0a1b2c3d-0000-4000-8000-000000000004").unwrap()["value"]
                [0]["listItemUniqueId"],
            "0A1B2C3D-0000-4000-8000-000000000004"
        );
        assert!(listed_favorite_body(&reply, "ffffffff-0000-4000-8000-000000000004").is_none());
    }

    #[test]
    fn favorites_read_both_reply_shapes() {
        let entry = serde_json::json!([{ "file": { "FileName": "Plans", "Visualization": { "Type": "Folder" } } }]);
        let verbose = serde_json::json!({ "d": { "GetFavoriteItems": entry.to_string() } });
        let plain = serde_json::json!({ "value": entry.to_string() });
        assert_eq!(
            favorite_entries(&verbose),
            entry.as_array().unwrap().clone()
        );
        assert_eq!(favorite_entries(&plain), entry.as_array().unwrap().clone());
        assert!(
            favorite_entries(&serde_json::json!({ "d": { "GetFavoriteItems": "[]" } })).is_empty()
        );
    }

    #[test]
    fn favorites_go_to_your_onedrive() {
        assert_eq!(
            favorites_host("https://x-my.sharepoint.com/personal/a_x_com").as_deref(),
            Some("https://x-my.sharepoint.com")
        );
        assert_eq!(
            favorites_host("https://x.sharepoint.com/sites/OSTTestTeam").as_deref(),
            Some("https://x-my.sharepoint.com")
        );
        assert_eq!(favorites_host("not a url"), None);
    }

    #[test]
    fn picker_search_asks_for_folders_as_teams_does() {
        let (q, t) = folder_query(
            "Recordings",
            Some("https://x-my.sharepoint.com/personal/a_b_com/Documents"),
            &[],
            None,
        );
        assert_eq!(
            q,
            "Recordings (path:\"https://x-my.sharepoint.com/personal/a_b_com/Documents\" OR ParentLink:\"https://x-my.sharepoint.com/personal/a_b_com/Documents*\" OR DocumentLink:\"https://x-my.sharepoint.com/personal/a_b_com/Documents*\")"
        );
        assert_eq!(
            t,
            "({searchterms}) ContentTypeId:0x0120* NOT HtmlFileType:\"OneNote.Notebook\" NOT ParentLink:SiteAssets"
        );
        // Last 7 days from 2026-11-13 16:20 UTC: from midnight on the 6th.
        let now =
            crate::clock::millis(crate::clock::parse_instant("2026-11-13T16:20:00Z").unwrap());
        let (q, _) = folder_query("ost", None, &[], Some(now - 7 * 86_400_000));
        assert_eq!(q, "ost AND (LastModifiedTime>=2026-11-06T00:00:00.000Z )");
        // The Person filter, as OneDrive's search builds it.
        let (q, _) = folder_query("ost", None, &["OST Test 2".to_string()], None);
        assert_eq!(
            q,
            "ost AND (ModifiedBy:\"OST Test 2\" OR author:\"OST Test 2\")"
        );
        assert_eq!(date_filter_days("last3Months"), Some(90));
        assert_eq!(date_filter_days("all"), None);
    }

    #[test]
    fn search_locations_read_as_onedrive_draws_them() {
        let me = "https://x-my.sharepoint.com/personal/a_b_com";
        let l = |u: &str, w: &str, t: &str, tpl: i64| location(u, w, t, tpl, me);
        assert_eq!(
            l(&format!("{me}/Documents/Recordings"), me, "OST Test 1", 21),
            (vec!["My files".to_string()], true)
        );
        assert_eq!(
            l(
                &format!("{me}/Documents/Recordings/Old%20ones"),
                me,
                "OST Test 1",
                21
            ),
            (vec!["My files".to_string(), "Recordings".to_string()], true)
        );
        let team = "https://x.sharepoint.com/sites/OSTTestTeam";
        assert_eq!(
            l(
                &format!("{team}/Shared%20Documents/OST%20threads%20test"),
                team,
                "OST Test Team",
                64
            ),
            (vec!["OST Test Team".to_string()], false)
        );
        assert_eq!(
            l(
                &format!("{team}/Shared%20Documents/General/Notes"),
                team,
                "OST Test Team",
                64
            )
            .0,
            ["OST Test Team", "General"]
        );
        assert_eq!(
            l(
                &format!("{team}/SiteAssets/Notebook"),
                team,
                "OST Test Team",
                64
            )
            .0,
            ["OST Test Team", "SiteAssets"]
        );
        let other = "https://x-my.sharepoint.com/personal/c_b_com";
        assert_eq!(
            l(
                &format!("{other}/Documents/Plans"),
                other,
                "Randy Northrup",
                21
            )
            .0,
            ["Randy Northrup's OneDrive"]
        );
        assert_eq!(
            l(&format!("{other}/Documents/Plans"), other, "", 21).0,
            ["Shared"]
        );
        assert_eq!(
            l(&format!("{team}/Shared%20Documents/X"), team, "", 64).0,
            ["sites-OSTTestTeam"]
        );
        assert_eq!(
            l(
                "https://loop.cloud.microsoft/c/eyJz",
                "https://x.sharepoint.com/contentstorage/x8F",
                "My workspace",
                70
            )
            .0,
            ["My workspace"]
        );
        assert!(l(&format!("{team}/X"), "", "T", 64).0.is_empty());
    }

    #[test]
    fn search_hits_are_folders_with_their_location() {
        let me = "https://x-my.sharepoint.com/personal/a_b_com";
        let h = serde_json::json!({ "resource": {
            "id": "01ABC", "name": "Recordings", "size": 0, "file": { "mimeType": "application/octet-stream" },
            "lastModifiedDateTime": "2026-11-08T23:41:42Z", "lastModifiedBy": { "user": { "displayName": "SharePoint App" } },
            "createdBy": { "user": { "displayName": "SharePoint App" } },
            "webUrl": format!("{me}/Documents/Recordings"),
            "parentReference": { "driveId": "b!d", "id": "01ROOT" },
            "listItem": { "fields": { "isContainer": true, "siteTitle": "OST Test 1", "spWebUrl": me, "siteTemplateId": 21 } }
        }});
        let now = crate::clock::local(crate::clock::parse_instant("2026-11-13T16:20:00Z").unwrap());
        let f = hit(&h, me, &now).unwrap();
        assert!(f.item.is_folder);
        assert_eq!(f.item.kind, "");
        assert_eq!(
            (
                f.item.drive_id.as_str(),
                f.parent_id.as_str(),
                f.created_by.as_str()
            ),
            ("b!d", "01ROOT", "SharePoint App")
        );
        assert_eq!(f.location, ["My files"]);
        assert!(f.same_site);
        assert!(
            f.modified_text.ends_with("PM") || f.modified_text.ends_with("AM"),
            "{}",
            f.modified_text
        );
    }

    #[test]
    fn share_ids_are_graph_encoded() {
        assert_eq!(
            share_id(
                "https://onedrive.live.com/redir?resid=1231244193912!12&authKey=1201919!12921!1"
            ),
            "u!aHR0cHM6Ly9vbmVkcml2ZS5saXZlLmNvbS9yZWRpcj9yZXNpZD0xMjMxMjQ0MTkzOTEyITEyJmF1dGhLZXk9MTIwMTkxOSExMjkyMSEx"
        );
    }

    #[test]
    fn items_parse_from_children_shared_and_recent_shapes() {
        let v = serde_json::json!({ "value": [
            { "id": "01F", "name": "Microsoft Teams Chat Files", "folder": { "childCount": 3 },
              "lastModifiedDateTime": "2026-11-05T17:00:00Z", "lastModifiedBy": { "user": { "displayName": "OST Test 1" } },
              "parentReference": { "driveId": "b!abc" }, "webUrl": "https://x/f" },
            { "id": "local", "name": "Plan.docx", "size": 10,
              "remoteItem": { "id": "01R", "parentReference": { "driveId": "b!other" }, "shared": { "scope": "users" },
                              "webUrl": "https://x/p" } },
            { "name": "no id" },
            { "id": "01S", "name": "Shortcuts", "folder": { "childCount": 0 }, "specialFolder": { "name": "shortcuts" } }
        ]});
        let items = parse_items(v["value"].as_array().unwrap());
        // Teams lists OneDrive's Shortcuts folder too (its own icon).
        assert_eq!(items.len(), 3);
        assert_eq!(
            (items[2].name.as_str(), items[2].special.as_str()),
            ("Shortcuts", "shortcuts")
        );
        assert!(items[0].is_folder && items[0].child_count == 3 && items[0].sharing == "Private");
        assert_eq!(items[0].modified_by, "OST Test 1");
        assert_eq!(
            (
                items[1].id.as_str(),
                items[1].drive_id.as_str(),
                items[1].kind.as_str()
            ),
            ("01R", "b!other", "docx")
        );
        assert_eq!(items[1].sharing, "Shared");
    }

    #[test]
    fn previews_by_kind() {
        assert_eq!(preview_kind("TXT"), "text");
        assert_eq!(preview_kind("docx"), "pdf");
        assert_eq!(preview_kind("pdf"), "pdf");
        assert_eq!(preview_kind("png"), "image");
        assert_eq!(preview_kind("zip"), "none");
    }

    #[test]
    fn ids_are_checked_before_going_into_paths() {
        assert!(item_path("b!a-b_c", "01ABC").is_ok());
        assert!(item_path("", "../../me").is_err());
        assert!(item_path("b!x/../y", "1").is_err());
        // A path step alone (review H17): `..` would leave the open-files
        // cache folder and climb Graph's path.
        for step in [".", ".."] {
            assert!(check_id(step).is_err(), "{step}");
            assert!(item_path("", step).is_err(), "{step}");
            assert!(item_path(step, "1").is_err(), "{step}");
        }
        assert!(check_id("a.b").is_ok());
        assert!(check_id("...").is_ok());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod paging_tests {
    use super::*;
    use serde_json::{Value, json};
    use std::collections::HashMap;

    fn rows(from: usize, n: usize) -> Vec<Value> {
        (from..from + n)
            .map(|i| json!({"id": format!("I{i}"), "name": format!("f{i}.txt")}))
            .collect()
    }

    /// Pages served by path, and the paths asked for.
    struct Pages {
        by_path: HashMap<String, Value>,
        asked: std::cell::RefCell<Vec<String>>,
    }

    impl Pages {
        fn new(pages: &[(&str, Value)]) -> Self {
            Self {
                by_path: pages
                    .iter()
                    .map(|(p, v)| (p.to_string(), v.clone()))
                    .collect(),
                asked: Default::default(),
            }
        }
        async fn get(&self, path: String) -> Result<Value> {
            self.asked.borrow_mut().push(path.clone());
            self.by_path
                .get(&path)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("HTTP 503 for {path}"))
        }
    }

    #[tokio::test]
    async fn a_list_follows_its_next_links_to_the_end() {
        let pages = Pages::new(&[
            (
                "/drives/b!d/items/X/children?$skiptoken=2",
                json!({"value": rows(200, 200), "@odata.nextLink": format!("{GRAPH_V1}/drives/b!d/items/X/children?$skiptoken=3")}),
            ),
            (
                "/drives/b!d/items/X/children?$skiptoken=3",
                json!({"value": rows(400, 17)}),
            ),
        ]);
        let first = json!({"value": rows(0, 200), "@odata.nextLink": format!("{GRAPH_V1}/drives/b!d/items/X/children?$skiptoken=2")});
        let all = all_pages(first, GRAPH_V1, MAX_PAGES, |p| pages.get(p)).await;
        assert_eq!(all.len(), 417);
        assert_eq!(all[0]["id"], "I0");
        assert_eq!(all[416]["id"], "I416");
        assert_eq!(pages.asked.borrow().len(), 2);
        let items: Vec<DriveItem> = all.iter().filter_map(parse_item).collect();
        assert_eq!(items.len(), 417);
    }

    #[tokio::test]
    async fn a_list_stops_at_its_page_limit() {
        // Every page points at another: only `max_pages` are read.
        let next = |n: usize| format!("{GRAPH_BETA}/sites/S/recycleBin/items?$skiptoken={n}");
        let mut served = Vec::new();
        for n in 2..10 {
            served.push((
                format!("/sites/S/recycleBin/items?$skiptoken={n}"),
                json!({"value": rows(n * 10, 10), "@odata.nextLink": next(n + 1)}),
            ));
        }
        let served: Vec<(&str, Value)> = served
            .iter()
            .map(|(p, v)| (p.as_str(), v.clone()))
            .collect();
        let pages = Pages::new(&served);
        let first = json!({"value": rows(0, 10), "@odata.nextLink": next(2)});
        let all = all_pages(first, GRAPH_BETA, 3, |p| pages.get(p)).await;
        assert_eq!(all.len(), 30);
        assert_eq!(pages.asked.borrow().len(), 2);
    }

    #[tokio::test]
    async fn a_next_link_elsewhere_is_not_followed() {
        // The token goes only to Graph itself (and v1.0 links stay v1.0).
        for link in [
            "https://evil.example/v1.0/me/drive/root/children?$skiptoken=2",
            "https://graph.microsoft.com/beta/me/drive/root/children?$skiptoken=2",
            "https://graph.microsoft.com/v1.0@evil.example/x",
        ] {
            let pages = Pages::new(&[]);
            let first = json!({"value": rows(0, 3), "@odata.nextLink": link});
            let all = all_pages(first, GRAPH_V1, MAX_PAGES, |p| pages.get(p)).await;
            assert_eq!(all.len(), 3, "{link}");
            assert!(pages.asked.borrow().is_empty(), "{link} followed");
        }
    }

    #[tokio::test]
    async fn a_failed_later_page_keeps_the_rows_so_far() {
        let pages = Pages::new(&[]);
        let first = json!({"value": rows(0, 200), "@odata.nextLink": format!("{GRAPH_V1}/me/drive/root/children?$skiptoken=2")});
        let all = all_pages(first, GRAPH_V1, MAX_PAGES, |p| pages.get(p)).await;
        assert_eq!(all.len(), 200);
        assert_eq!(pages.asked.borrow().len(), 1);
    }

    #[test]
    fn site_logos_are_cached_per_site() {
        let a = site_logo_name("https://x.sharepoint.com/sites/team-a");
        let b = site_logo_name("https://x.sharepoint.com/sites/team_a");
        assert_ne!(a, b);
        assert!(a.starts_with("https___x_sharepoint_com_sites_team_a-"));
        assert_eq!(a, site_logo_name("https://x.sharepoint.com/sites/team-a"));
        // A long address still makes a short enough file name.
        assert!(site_logo_name(&"https://x/".repeat(100)).len() < 140);
    }

    #[test]
    fn a_thumbnail_is_cached_by_the_files_version() {
        let dir = Path::new("/c/thumbs");
        let mut item = DriveItem {
            id: "01ABC".into(),
            modified: "2026-12-01T10:00:00Z".into(),
            ..Default::default()
        };
        let (a, keep) = thumb_file(dir, &item, "c320x180").unwrap();
        assert_eq!(keep, THUMB_KEEP_VERSIONED);
        assert!(a.starts_with(dir));
        item.modified = "2026-12-02T10:00:00Z".into();
        let (b, _) = thumb_file(dir, &item, "c320x180").unwrap();
        assert_ne!(a, b, "a changed file's thumbnail is fetched again");
        // Version unknown: the copy is used for an hour.
        item.modified.clear();
        let (c, keep) = thumb_file(dir, &item, "c320x180").unwrap();
        assert_eq!((c, keep), (dir.join("01ABC-c320x180.jpg"), THUMB_KEEP));
        // Ids are checked before they name a file.
        item.id = "../x".into();
        assert!(thumb_file(dir, &item, "c320x180").is_err());
    }
}

#[cfg(test)]
#[path = "drive_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "drive_folder_net_tests.rs"]
mod folder_net_tests;
