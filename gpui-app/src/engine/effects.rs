//! Video effects on your camera (ost-vfx): background none / blur / a
//! picture of your own. Same keys and files as the Qt client
//! (desktop/src/video_effects.rs): `videoBackground` = "" | "blur" | a
//! picture's uuid (or a Teams catalog id, which this client leaves as it
//! is), `videoBlur` = "portrait" for Portrait blur, and `adjustBrightness`,
//! `softFocus`, `videoDenoising`, `greenScreen`, `greenScreenColor`.
//! Pictures live in `$XDG_DATA_HOME/ost/backgrounds/uploads/<uuid>.jpeg`
//! with a `<uuid>_thumb.jpeg`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ost_vfx::{Background, Blur, GreenScreen, Picture, Settings};

use super::prefs::{self, Prefs};

/// What the settings choose as the background.
#[derive(Clone, Debug, PartialEq)]
pub enum Bg {
    None,
    /// Portrait (lighter) blur if true, else Standard.
    Blur { portrait: bool },
    /// One of your own pictures, by uuid.
    Picture(String),
    /// A Teams catalog background (the Qt client downloads these).
    Catalog(String),
}

pub fn background(m: &Prefs) -> Bg {
    let get = |k: &str| m.get(k).and_then(|v| v.as_str()).unwrap_or_default();
    match get("videoBackground") {
        "" | "none" => Bg::None,
        "blur" => Bg::Blur { portrait: get("videoBlur") == "portrait" },
        id if uuid::Uuid::parse_str(id).is_ok() => Bg::Picture(id.to_string()),
        id => Bg::Catalog(id.to_string()),
    }
}

/// The settings keys that make `b` the choice.
pub fn changes(b: &Bg) -> Vec<(&'static str, Option<String>)> {
    match b {
        Bg::None => vec![("videoBackground", Some("none".into()))],
        Bg::Blur { portrait } => vec![
            ("videoBackground", Some("blur".into())),
            ("videoBlur", Some(if *portrait { "portrait" } else { "standard" }.into())),
        ],
        Bg::Picture(id) | Bg::Catalog(id) => vec![("videoBackground", Some(id.clone()))],
    }
}

/// Each apply's number: a picture still loading is dropped when a newer
/// choice was made.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

/// Hands the engine the effects `m` chooses (as the Qt client does). A
/// picture loads on its own thread; the current background stays until it
/// is ready. A catalog background leaves the current one as it is.
pub fn apply(m: &Prefs) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let mut s = Settings {
        brightness: prefs::flag(m, "adjustBrightness"),
        soft_focus: prefs::flag(m, "softFocus"),
        denoise: m.get("videoDenoising").and_then(|v| v.as_str()) != Some("false"),
        green_screen: prefs::flag(m, "greenScreen")
            .then(|| GreenScreen { color: m.get("greenScreenColor").and_then(|v| v.as_str()).and_then(parse_hex) }),
        background: ost_vfx::current().background,
    };
    match background(m) {
        Bg::None => s.background = Background::None,
        Bg::Blur { portrait } => s.background = Background::Blur(if portrait { Blur::Portrait } else { Blur::Standard }),
        Bg::Picture(id) => {
            ost_vfx::set(s);
            let path = uploads_dir().join(format!("{id}.jpeg"));
            std::thread::spawn(move || match load_picture(&path) {
                Ok(p) if GENERATION.load(Ordering::SeqCst) == generation => {
                    let mut s = ost_vfx::current();
                    s.background = Background::Picture(std::sync::Arc::new(p));
                    ost_vfx::set(s);
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("background {}: {e}", path.display()),
            });
            return;
        }
        Bg::Catalog(id) => tracing::info!("background {id} (Teams catalog) is not applied by this client"),
    }
    ost_vfx::set(s);
}

/// Your own pictures' folder (the Qt client's too); in `--demo` a temporary one.
pub fn uploads_dir() -> PathBuf {
    if prefs::is_demo() {
        return std::env::temp_dir().join("ost-gpui-demo").join("uploads");
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("ost/backgrounds/uploads")
}

pub fn thumb_path(id: &str) -> PathBuf {
    uploads_dir().join(format!("{id}_thumb.jpeg"))
}

/// The widest a background is kept for the camera (pixels).
const MAX_W: u32 = 1920;

/// A picture file as a background (I420 for the camera path).
pub fn load_picture(path: &Path) -> Result<Picture, String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let img = if img.width() > MAX_W {
        img.resize(MAX_W, u32::MAX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(Picture::from_rgba(rgba.width(), rgba.height(), rgba.as_raw()))
}

/// Adds the picture at `src` to your backgrounds as Teams does (at least
/// 360 px each side, at most four times as wide as high; kept as JPEG with
/// a 280 px wide thumbnail, see-through parts white). Its uuid, or a
/// German message.
pub fn import_picture(src: &Path, dir: &Path) -> Result<String, String> {
    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !["png", "jpeg", "jpg", "bmp"].contains(&ext.as_str()) {
        return Err("Das ist kein Bild (PNG, JPEG oder BMP).".into());
    }
    let img = image::open(src).map_err(|_| "Das Bild lässt sich nicht lesen.".to_string())?;
    let (w, h) = (img.width(), img.height());
    if w < 360 || h < 360 || w as f64 / h as f64 > 4.0 {
        return Err("Das Bild ist zu klein (mindestens 360 px je Seite) oder zu breit.".into());
    }
    let mut rgba = img.to_rgba8();
    for p in rgba.pixels_mut() {
        let a = p[3] as u32;
        for c in &mut p.0[..3] {
            *c = ((*c as u32 * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    let thumb = image::imageops::resize(&rgb, 280, (280 * h / w).max(1), image::imageops::FilterType::Triangle);
    let jpeg = |img: &image::RgbImage| -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(img).map_err(|e| e.to_string())?;
        Ok(out)
    };
    let (full, small) = (jpeg(&rgb)?, jpeg(&thumb)?);
    teams_cli::private_fs::create_private_dir(dir).map_err(|e| format!("Ordner nicht anlegbar: {e}"))?;
    let id = uuid::Uuid::new_v4().to_string();
    teams_cli::private_fs::write_private(&dir.join(format!("{id}.jpeg")), &full).map_err(|e| e.to_string())?;
    if let Err(e) = teams_cli::private_fs::write_private(&dir.join(format!("{id}_thumb.jpeg")), &small) {
        let _ = std::fs::remove_file(dir.join(format!("{id}.jpeg")));
        return Err(e.to_string());
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::{Bg, background, changes, import_picture, load_picture};
    use crate::engine::prefs::Prefs;

    fn map(pairs: &[(&str, &str)]) -> Prefs {
        pairs.iter().map(|(k, v)| (k.to_string(), serde_json::Value::String(v.to_string()))).collect()
    }

    #[test]
    fn the_background_reads_as_the_qt_client_writes_it() {
        assert_eq!(background(&map(&[])), Bg::None);
        assert_eq!(background(&map(&[("videoBackground", "none")])), Bg::None);
        assert_eq!(background(&map(&[("videoBackground", "blur")])), Bg::Blur { portrait: false });
        assert_eq!(background(&map(&[("videoBackground", "blur"), ("videoBlur", "portrait")])), Bg::Blur { portrait: true });
        let id = "0b9f3c3e-6f55-4a35-8d64-6b5e0d4c9a11";
        assert_eq!(background(&map(&[("videoBackground", id)])), Bg::Picture(id.into()));
        assert_eq!(background(&map(&[("videoBackground", "Microsoft_x")])), Bg::Catalog("Microsoft_x".into()));
        // What we write reads back.
        for b in [Bg::None, Bg::Blur { portrait: true }, Bg::Blur { portrait: false }, Bg::Picture(id.into())] {
            let m: Prefs = changes(&b).into_iter().filter_map(|(k, v)| Some((k.to_string(), serde_json::Value::String(v?)))).collect();
            assert_eq!(background(&m), b);
        }
    }

    #[test]
    fn a_picture_is_added_as_a_jpeg_with_a_thumbnail_and_loads() {
        let d = std::env::temp_dir().join(format!("ost-gpui-effects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("a.png");
        image::RgbaImage::from_pixel(640, 400, image::Rgba([200, 30, 30, 255])).save(&src).unwrap();
        let ups = d.join("uploads");
        let id = import_picture(&src, &ups).unwrap();
        assert!(uuid::Uuid::parse_str(&id).is_ok());
        let thumb = image::open(ups.join(format!("{id}_thumb.jpeg"))).unwrap();
        assert_eq!(thumb.width(), 280);
        let p = load_picture(&ups.join(format!("{id}.jpeg"))).unwrap();
        assert_eq!((p.width, p.height), (640, 400));
        // Too small, not an image.
        let small = d.join("s.png");
        image::RgbaImage::new(100, 100).save(&small).unwrap();
        assert!(import_picture(&small, &ups).is_err());
        assert!(import_picture(&d.join("x.txt"), &ups).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
