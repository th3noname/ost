//! OST GPUI: a keyboard-first Teams client over the OST engine.
//!
//! Flags:
//!   --demo              fixtures instead of the live engine (no network)
//!   --open <target>     open a pane item at start; repeatable. Targets:
//!                       chat:<id> | channel:<team>/<channel>[#<root>] |
//!                       activity | calendar | settings | meeting:<id>
//!   --split             open the next --open in a new split pane
//!   --palette           show the command palette at start
//!   --quit-after <s>    quit after s seconds (screenshots, tests)
//!   --size <W>x<H>      window size (default 1440x900)
//!   --csd               draw our own window decorations even where the
//!                       window manager offers its own

mod demo;
mod engine;
mod html;
mod markdown;
mod model;
mod store;
mod theme;
mod ui;

use std::time::Duration;

use gpui_kit::component::TitleBar;
use gpui_kit::*;

use model::PaneItem;
use store::Store;
use ui::workspace::Workspace;

struct Args {
    demo: bool,
    opens: Vec<(PaneItem, bool)>,
    palette: bool,
    quit_after: Option<u64>,
    size: (f32, f32),
    csd: bool,
}

fn parse_target(s: &str) -> Option<PaneItem> {
    let (kind, rest) = s.split_once(':').unwrap_or((s, ""));
    Some(match kind {
        "chat" => PaneItem::Chat(rest.into()),
        "channel" => {
            let (team, ch) = rest.split_once('/')?;
            let (channel, thread) = match ch.split_once('#') {
                Some((c, r)) => (c.to_string(), Some(r.to_string())),
                None => (ch.to_string(), None),
            };
            PaneItem::Channel { team: team.into(), channel, thread }
        }
        "activity" => PaneItem::Activity,
        "calendar" => PaneItem::Calendar,
        "settings" => PaneItem::Settings,
        "meeting" => PaneItem::Meeting(rest.into()),
        _ => return None,
    })
}

fn args() -> Args {
    let mut a = Args { demo: false, opens: vec![], palette: false, quit_after: None, size: (1440., 900.), csd: false };
    let mut it = std::env::args().skip(1);
    let mut split = false;
    while let Some(x) = it.next() {
        match x.as_str() {
            "--demo" => a.demo = true,
            "--split" => split = true,
            "--palette" => a.palette = true,
            "--open" => {
                if let Some(t) = it.next().as_deref().and_then(parse_target) {
                    a.opens.push((t, split));
                    split = false;
                }
            }
            "--csd" => a.csd = true,
            "--quit-after" => a.quit_after = it.next().and_then(|s| s.parse().ok()),
            "--size" => {
                if let Some((w, h)) = it.next().as_deref().and_then(|s| s.split_once('x').map(|(w, h)| (w.to_string(), h.to_string()))) {
                    a.size = (w.parse().unwrap_or(1440.), h.parse().unwrap_or(900.));
                }
            }
            other => eprintln!("unknown argument {other}"),
        }
    }
    a
}

fn main() {
    init_logging();
    let args = args();
    let channels = if args.demo { demo::start() } else { engine::start_live() };

    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        theme::load_fonts(cx);
        theme::apply(cx);
        ui::workspace::bind_keys(cx);

        let store = cx.new(|cx| Store::new(channels, cx));
        let opts = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("OST".into()), ..TitleBar::title_bar_options() }),
            app_owns_titlebar_drag: true,
            window_decorations: args.csd.then_some(WindowDecorations::Client),
            app_id: Some("ost-gpui".into()),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(args.size.0), px(args.size.1)), cx))),
            ..Default::default()
        };
        let opens = args.opens.clone();
        let palette = args.palette;
        let task = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = Workspace::new(store, window, cx);
                if opens.is_empty() {
                    ws.open(PaneItem::Activity, false, window, cx);
                }
                for (item, split) in opens {
                    ws.open(item, split, window, cx);
                }
                if palette {
                    ws.show_palette(window, cx);
                }
                ws
            })
        });
        let quit_after = args.quit_after;
        cx.spawn(async move |cx| {
            task.await?;
            if let Some(s) = quit_after {
                cx.background_executor().timer(Duration::from_secs(s)).await;
                cx.update(|cx| cx.quit());
            }
            anyhow::Ok(())
        })
        .detach();
    });
}

impl Clone for Args {
    fn clone(&self) -> Self {
        Self { demo: self.demo, opens: self.opens.clone(), palette: self.palette, quit_after: self.quit_after, size: self.size, csd: self.csd }
    }
}

/// Terminal log (OST_LOG, warnings by default) plus a log file with the
/// call and push details, for diagnosing calls after the fact:
/// `$XDG_STATE_HOME/ost-gpui/ost-gpui.log` (owner-only, rotates at 8 MB,
/// fresh each start). Both take credentials out; the file also masks names,
/// addresses and message text (teams_cli::redact).
fn init_logging() {
    use teams_cli::redact::{Level, Masked, Redacting};
    use tracing_subscriber::EnvFilter;
    use tracing_subscriber::prelude::*;
    let stderr_filter = EnvFilter::try_from_env("OST_LOG").unwrap_or_else(|_| {
        // gpui-component's init probes for its own default mono font
        // (DejaVu Sans Mono) before our theme names JetBrains Mono, and
        // logs when it isn't installed: noise for this app.
        "warn,ost_gpui=info,teams_cli::calling=info,teams_cli::trouter=info,gpui::text_system=error,gpui_component::theme::mono_font=error"
            .into()
    });
    let stderr = tracing_subscriber::fmt::layer()
        .with_writer(Redacting(Level::Secrets, std::io::stderr))
        .with_filter(stderr_filter);
    let dir = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state")))
        .map(|d| d.join("ost-gpui"));
    let file = dir.and_then(|d| {
        teams_cli::private_fs::create_private_dir(&d).ok()?;
        teams_cli::log_file::RotatingLog::open(d.join("ost-gpui.log"), d.join("ost-gpui.previous.log"), 8 << 20, false).ok()
    });
    let to_file = file.map(|f| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(Masked(std::sync::Mutex::new(f)))
            .with_filter(EnvFilter::new(
                "info,ost_gpui=debug,teams_cli::calling=debug,teams_cli::trouter=debug,gpui::text_system=error,gpui_component::theme::mono_font=error",
            ))
    });
    tracing_subscriber::registry().with(stderr).with(to_file).init();
}
