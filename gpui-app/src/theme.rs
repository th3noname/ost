//! Design tokens from the canvas (dark, dense, one accent, orange = live)
//! and their application to gpui-component's theme.
//!
//! Rule from the brief: NO animations for view changes. `apply` zeroes the
//! component library's motion durations; only progress indicators
//! (spinners) animate.

use std::borrow::Cow;
use std::time::Duration;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;

/// Colours, named by role. Hex as in the design canvas.
pub mod c {
    use gpui_kit::{Hsla, rgb};
    fn h(v: u32) -> Hsla {
        rgb(v).into()
    }
    /// Main background (panes).
    pub fn bg() -> Hsla { h(0x0E1014) }
    /// Chrome: title bar, rail, sidebar, tab bar, status bar.
    pub fn chrome() -> Hsla { h(0x121419) }
    /// Raised surfaces: inputs, code blocks, cards.
    pub fn surface() -> Hsla { h(0x181B21) }
    /// Composer background.
    pub fn composer() -> Hsla { h(0x14171C) }
    /// Hover / selected-neutral fill.
    pub fn hover() -> Hsla { h(0x1E2129) }
    /// Selected row in a list (with an accent inset bar).
    pub fn selected() -> Hsla { h(0x1C2029) }
    /// Own message highlight.
    pub fn mine() -> Hsla { h(0x141821) }
    pub fn border() -> Hsla { h(0x23262D) }
    pub fn border_soft() -> Hsla { h(0x1C1F25) }
    pub fn border_strong() -> Hsla { h(0x2F333C) }
    pub fn text() -> Hsla { h(0xE4E6EA) }
    pub fn text_muted() -> Hsla { h(0xA3A9B3) }
    pub fn text_faint() -> Hsla { h(0x8A919C) }
    pub fn accent() -> Hsla { h(0x7C9CFF) }
    /// Text on accent / live fills.
    pub fn on_accent() -> Hsla { h(0x0E1014) }
    /// Live calls and meetings ONLY.
    pub fn live() -> Hsla { h(0xF0A14B) }
    pub fn live_bg() -> Hsla { h(0x2A2116) }
    pub fn danger() -> Hsla { h(0xD8504D) }
    pub fn danger_bg() -> Hsla { h(0x3A2020) }
    pub fn ok() -> Hsla { h(0x4CC38A) }
    pub fn link() -> Hsla { h(0x8FA8FF) }
}

pub const FONT: &str = "Inter";
pub const MONO: &str = "JetBrains Mono";
/// Explicit emoji face for reaction chips (automatic fallback picks the
/// COLRv1 colour font, which renders blank).
pub const EMOJI: &str = "Symbola";

/// Fonts tried for glyphs Inter lacks (emoji in reactions and messages).
pub fn with_fallbacks<E: Styled>(mut e: E) -> E {
    e.text_style().font_fallbacks = Some(FontFallbacks::from_fonts(vec![
        // GPUI's rasterizer draws Noto Color Emoji's COLRv1 glyphs blank,
        // and the system "Noto Emoji" is never matched; Symbola (monochrome,
        // full emoji range) is the one that renders.
        "Symbola".into(),
        "DejaVu Sans".into(),
    ]));
    e
}

/// Base text size (px) and the small sizes used for meta text.
pub const TEXT: f32 = 13.;
pub const TEXT_SM: f32 = 12.;
pub const TEXT_XS: f32 = 11.;

/// Fixed chrome sizes from the design.
pub const TITLE_BAR_H: f32 = 40.;
pub const RAIL_W: f32 = 52.;
pub const SIDEBAR_W: f32 = 272.;
pub const TAB_BAR_H: f32 = 34.;
pub const STATUS_BAR_H: f32 = 24.;

/// Avatar colours, picked by a stable hash of the name.
pub fn avatar_color(seed: &str) -> Hsla {
    const P: [u32; 8] = [0x7C9CFF, 0x5FD4C4, 0xF0A14B, 0xC39BFF, 0xE58AB0, 0x9FD36B, 0x6BC7E8, 0xE8C76B];
    let mut x: u32 = 2166136261;
    for b in seed.bytes() {
        x = (x ^ b as u32).wrapping_mul(16777619);
    }
    rgb(P[(x as usize) % P.len()]).into()
}

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        tracing::warn!("fonts: {e:#}");
    }
}

/// Dark mode, our palette and fonts on gpui-component's theme, motion off.
pub fn apply(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let t = Theme::global_mut(cx);
    t.font_family = FONT.into();
    t.font_size = px(TEXT);
    t.mono_font_family = MONO.into();
    t.mono_font_size = px(TEXT_SM);
    t.radius = px(6.);
    t.radius_lg = px(8.);
    t.shadow = false;

    // No view-change animations (brief): every duration zero.
    t.motion.duration_fast = Duration::ZERO;
    t.motion.duration_normal = Duration::ZERO;
    t.motion.duration_slow = Duration::ZERO;

    let k = &mut t.colors;
    k.background = c::bg();
    k.foreground = c::text();
    k.border = c::border();
    k.muted = c::hover();
    k.muted_foreground = c::text_muted();
    k.accent = c::hover();
    k.accent_foreground = c::text();
    k.primary = c::accent();
    k.primary_hover = c::link();
    k.primary_active = c::accent();
    k.primary_foreground = c::on_accent();
    k.secondary = c::surface();
    k.secondary_hover = c::hover();
    k.secondary_active = c::hover();
    k.secondary_foreground = c::text();
    k.input = c::border_strong();
    k.ring = c::accent();
    k.caret = c::text();
    k.selection = rgb(0x2B3A66).into();
    k.popover = c::surface();
    k.popover_foreground = c::text();
    k.list = c::chrome();
    k.list_hover = c::hover();
    k.list_active = c::selected();
    k.list_active_border = c::accent();
    k.sidebar = c::chrome();
    k.sidebar_border = c::border();
    k.sidebar_foreground = c::text();
    k.sidebar_accent = c::selected();
    k.sidebar_accent_foreground = c::text();
    k.title_bar = c::chrome();
    k.title_bar_border = c::border();
    k.status_bar = c::chrome();
    k.status_bar_border = c::border();
    k.tab_bar = c::chrome();
    k.tab = c::chrome();
    k.tab_active = c::bg();
    k.tab_foreground = c::text_faint();
    k.tab_active_foreground = c::text();
    k.link = c::link();
    k.link_hover = rgb(0xB7C6FF).into();
    k.danger = c::danger();
    k.success = c::ok();
    k.warning = c::live();
    k.scrollbar = gpui_kit::transparent_black();
    k.scrollbar_thumb = c::border_strong();
    k.scrollbar_thumb_hover = rgb(0x3A3F49).into();
    k.overlay = rgb(0x000000).into();
    k.window_border = c::border();
}
