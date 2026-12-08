//! Composer Markdown → Teams message HTML.
//!
//! TODO(text agent): full implementation with pulldown-cmark, mapped onto
//! the HTML Teams' own composer produces (see `teams_cli::api::compose_blocks`).

/// Converts the composer's Markdown into the HTML body Teams expects.
pub fn to_teams_html(md: &str) -> String {
    let esc = md.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("<p>{}</p>", esc.replace('\n', "<br>"))
}
