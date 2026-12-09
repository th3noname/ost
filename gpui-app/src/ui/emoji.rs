//! Emoji as pictures, the way Teams draws them: PNGs from Teams' CDN.
//!
//! The system's colour emoji fonts (COLRv1) can't be drawn by GPUI, so
//! reactions and inline emoji are images. The engine owns the catalogue
//! (`teams_cli::api::emoticons`): it is fetched once and kept on disk,
//! as is every picture. This module runs those downloads on a small
//! tokio runtime of its own, and shows the Unicode text until a picture
//! has landed (and for good in `--demo`, which has no network).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::*;
use teams_cli::api::emoticons::{self, Catalog};

use crate::theme;

/// Teams' six classic reactions: (key, Unicode).
pub const QUICK: [(&str, &str); 6] =
    [("like", "👍"), ("heart", "❤️"), ("laugh", "😆"), ("surprised", "😮"), ("sad", "😢"), ("angry", "😠")];

enum Pic {
    Loading,
    Ready(PathBuf),
    Failed,
}

#[derive(Default)]
struct State {
    catalog: Option<Arc<Catalog>>,
    catalog_loading: bool,
    /// Unicode (without variation selectors) → catalogue id.
    by_unicode: HashMap<String, String>,
    pics: HashMap<String, Pic>,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn lock() -> std::sync::MutexGuard<'static, State> {
    state().lock().unwrap_or_else(|e| e.into_inner())
}

/// No network in `--demo`.
fn offline() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::args().any(|a| a == "--demo"))
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("ost-emoji")
            .enable_all()
            .build()
            .expect("emoji runtime")
    })
}

fn cache_base() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("ost")
}

fn bare(s: &str) -> String {
    s.chars().filter(|c| *c != '\u{fe0f}').collect()
}

/// Whether two emoji texts are the same emoji (`❤` = `❤️`).
pub fn same(a: &str, b: &str) -> bool {
    bare(a) == bare(b)
}

/// The Teams key of an emoji text (`👍` → `like`), from the classic six
/// or the catalogue once it is loaded.
pub fn key_of(unicode: &str) -> Option<String> {
    let u = bare(unicode);
    if let Some((k, _)) = QUICK.iter().find(|(_, e)| bare(e) == u) {
        return Some((*k).to_string());
    }
    lock().by_unicode.get(&u).cloned()
}

/// Starts the catalogue download if needed and repaints when it landed.
fn load_catalog(cx: &mut App) {
    {
        let mut s = lock();
        if s.catalog.is_some() || s.catalog_loading {
            return;
        }
        s.catalog_loading = true;
    }
    let (tx, rx) = futures::channel::oneshot::channel();
    runtime().spawn(async move {
        let ok = match emoticons::load_catalog(&cache_base(), "en-us").await {
            Ok(c) => {
                let mut by_unicode = HashMap::new();
                for cat in &c.categories {
                    for e in &cat.emoticons {
                        if !e.unicode.is_empty() {
                            by_unicode.entry(bare(&e.unicode)).or_insert_with(|| e.id.clone());
                        }
                    }
                }
                let mut s = lock();
                s.catalog = Some(Arc::new(c));
                s.by_unicode = by_unicode;
                true
            }
            Err(e) => {
                tracing::debug!("emoji catalogue unavailable: {e}");
                // Try again on a later paint, but not in a hot loop.
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                lock().catalog_loading = false;
                false
            }
        };
        let _ = tx.send(ok);
    });
    cx.spawn(async move |cx| {
        if rx.await.unwrap_or(false) {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}

fn load_picture(url: String, cx: &mut App) {
    lock().pics.insert(url.clone(), Pic::Loading);
    let (tx, rx) = futures::channel::oneshot::channel();
    runtime().spawn(async move {
        let r = emoticons::image_file(&url, &cache_base()).await;
        let ok = r.is_ok();
        lock().pics.insert(
            url,
            match r {
                Ok(p) => Pic::Ready(p),
                Err(e) => {
                    tracing::debug!("emoji picture failed: {e}");
                    Pic::Failed
                }
            },
        );
        let _ = tx.send(ok);
    });
    cx.spawn(async move |cx| {
        if rx.await.unwrap_or(false) {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}

/// The Unicode text as a fallback, sized like the picture.
fn text(unicode: &str, size: f32) -> AnyElement {
    div().flex_none().font_family(theme::EMOJI).text_size(px(size * 0.85)).child(unicode.to_string()).into_any_element()
}

/// An emoji as a `size`×`size` picture: `key_or_unicode` is a Teams key
/// (`like`, `heart-tone2`, `1f4c4_pagefacingup`) or the emoji itself.
/// Until the picture is on disk (and in `--demo`) it is the Unicode text.
pub fn image(key_or_unicode: &str, size: f32, cx: &mut App) -> AnyElement {
    image_with(key_or_unicode, None, size, cx)
}

/// [`image`] with the text to show while there is no picture.
pub fn image_with(key_or_unicode: &str, alt: Option<&str>, size: f32, cx: &mut App) -> AnyElement {
    let is_key = key_or_unicode.is_ascii() && !key_or_unicode.is_empty();
    let fallback = |catalog: Option<&Catalog>| -> String {
        if let Some(a) = alt.filter(|a| !a.is_empty()) {
            return a.to_string();
        }
        if is_key {
            if let Some((_, u)) = QUICK.iter().find(|(k, _)| *k == key_or_unicode) {
                return (*u).to_string();
            }
            if let Some(c) = catalog {
                let u = c.unicode(key_or_unicode);
                if !u.is_empty() {
                    return u;
                }
            }
        }
        key_or_unicode.to_string()
    };
    if offline() {
        return text(&fallback(None), size);
    }
    load_catalog(cx);
    let catalog = lock().catalog.clone();
    let Some(catalog) = catalog else {
        return text(&fallback(None), size);
    };
    let key = if is_key {
        Some(key_or_unicode.to_string())
    } else {
        key_of(key_or_unicode)
    };
    let Some(url) = key.and_then(|k| catalog.image_url(&k, if size > 24. { 100 } else { 50 }, false)) else {
        return text(&fallback(Some(&catalog)), size);
    };
    let status = match lock().pics.get(&url) {
        Some(Pic::Ready(p)) => Some(Some(p.clone())),
        Some(Pic::Loading) | Some(Pic::Failed) => Some(None),
        None => None,
    };
    match status {
        Some(Some(path)) => img(path).flex_none().size(px(size)).into_any_element(),
        Some(None) => text(&fallback(Some(&catalog)), size),
        None => {
            load_picture(url, cx);
            text(&fallback(Some(&catalog)), size)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{key_of, same};

    #[test]
    fn variation_selectors_do_not_matter() {
        assert!(same("❤", "❤️"));
        assert!(!same("👍", "👎"));
    }

    #[test]
    fn classic_six_have_keys() {
        assert_eq!(key_of("👍").as_deref(), Some("like"));
        assert_eq!(key_of("❤️").as_deref(), Some("heart"));
    }
}
