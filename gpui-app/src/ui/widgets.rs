//! Small shared building blocks used by several views. Keep them
//! stateless functions returning elements.

use gpui_kit::*;

use crate::model::Availability;
use crate::theme::{self, c};

/// Initials of a name: "Lea Wagner" → "LW", "Backend › releases" → "BE".
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|ch: char| ch.is_whitespace() || ch == '›' || ch == '-')
        .filter(|w| w.chars().next().is_some_and(|c| c.is_alphanumeric()))
        .collect();
    let mut s: String = match words.as_slice() {
        [] => String::from("?"),
        [one] => one.chars().take(2).collect(),
        [a, .., b] if !name.contains('›') => a.chars().take(1).chain(b.chars().take(1)).collect(),
        [a, ..] => a.chars().take(2).collect(),
    };
    s = s.to_uppercase();
    s
}

/// A round (person) or rounded-square (channel/team) avatar with initials.
pub fn avatar(name: &str, size: f32, square: bool) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded(if square { px(6.) } else { px(size / 2.) })
        .bg(theme::avatar_color(name))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px((size * 0.4).max(9.)))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c::on_accent())
        .child(initials(name))
}

pub fn presence_color(a: Availability) -> Hsla {
    match a {
        Availability::Available => c::ok(),
        Availability::Busy | Availability::DoNotDisturb => c::danger(),
        Availability::BeRightBack | Availability::Away => rgb(0xE8C76B).into(),
        Availability::Offline => c::text_faint(),
    }
}

pub fn presence_label(a: Availability) -> &'static str {
    match a {
        Availability::Available => "Verfügbar",
        Availability::Busy => "Beschäftigt",
        Availability::DoNotDisturb => "Nicht stören",
        Availability::BeRightBack => "Gleich zurück",
        Availability::Away => "Abwesend",
        Availability::Offline => "Offline",
    }
}

pub fn dot(color: Hsla, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(color)
}

/// A keyboard shortcut hint: "Ctrl K".
pub fn kbd(keys: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(c::border_strong())
        .font_family(theme::MONO)
        .text_size(px(theme::TEXT_XS))
        .text_color(c::text_muted())
        .child(keys.into())
}

/// A small count badge on the accent colour.
pub fn badge(count: usize) -> Div {
    div()
        .flex_none()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.))
        .rounded(px(8.))
        .bg(c::accent())
        .text_color(c::on_accent())
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(count.to_string())
}

/// The orange LIVE tag (live calls/meetings only).
pub fn live_tag() -> Div {
    div()
        .flex_none()
        .px(px(5.))
        .rounded(px(3.))
        .bg(c::live())
        .text_color(c::on_accent())
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .child("LIVE")
}

/// Uppercase section label ("ANGEHEFTET").
pub fn section_label(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(14.))
        .pt(px(10.))
        .pb(px(4.))
        .text_size(px(theme::TEXT_XS))
        .text_color(c::text_faint())
        .child(text.into().to_uppercase())
}

/// A bordered ghost button look (wrap in an `id()`ed element for clicks).
pub fn ghost_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .px(px(10.))
        .py(px(3.))
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(0x2A2E36))
        .cursor_pointer()
        .hover(|s| s.bg(c::hover()))
        .child(label.into())
}

/// A filled pill toggle ("Ungelesen" / "Alle" filters).
pub fn pill(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let d = div()
        .id(id.into())
        .px(px(8.))
        .py(px(2.))
        .rounded(px(4.))
        .text_size(px(theme::TEXT_XS))
        .cursor_pointer()
        .child(label.into());
    if on {
        d.bg(c::hover()).text_color(c::text())
    } else {
        d.text_color(c::text_muted()).hover(|s| s.bg(c::hover()))
    }
}

/// Formats a millisecond timestamp for list rows: "12:10" today,
/// "gestern", the weekday within a week, else "8.12.".
pub fn short_time(ms: i64) -> String {
    use jiff::{Timestamp, tz::TimeZone};
    let Ok(ts) = Timestamp::from_millisecond(ms) else { return String::new() };
    let tz = TimeZone::system();
    let t = ts.to_zoned_datetime(tz.clone());
    let now = Timestamp::now().to_zoned_datetime(tz);
    let d = (now.date() - t.date()).get_days();
    match d {
        0 => format!("{:02}:{:02}", t.hour(), t.minute()),
        1 => "gestern".into(),
        2..=6 => ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"][t.weekday().to_monday_zero_offset() as usize].into(),
        _ => format!("{}.{}.", t.day(), t.month()),
    }
}

/// "12:06" for a message header.
pub fn clock(ms: i64) -> String {
    use jiff::{Timestamp, tz::TimeZone};
    Timestamp::from_millisecond(ms)
        .map(|ts| {
            let t = ts.to_zoned_datetime(TimeZone::system());
            format!("{:02}:{:02}", t.hour(), t.minute())
        })
        .unwrap_or_default()
}
