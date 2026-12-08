//! Teams message HTML (the engine's sanitised subset) → GPUI elements.
//!
//! TODO(text agent): real renderer (paragraphs, inline styles, code,
//! lists, quotes, links, tables).

use gpui_kit::*;

/// Renders a message body. Stateless; links open in the browser.
pub fn render(html: &str, _cx: &App) -> AnyElement {
    let mut text = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    div().child(text).into_any_element()
}
