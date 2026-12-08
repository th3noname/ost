//! Meeting pane (stage, filmstrip, controls, side panel) and the docked
//! mini tile. TODO(meeting agent).

use gpui_kit::*;

use crate::store::Store;
use crate::ui::workspace::Workspace;

pub struct MeetingView {
    store: Entity<Store>,
    _ws: WeakEntity<Workspace>,
}

impl MeetingView {
    pub fn new(_id: String, store: Entity<Store>, ws: WeakEntity<Workspace>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self { store, _ws: ws }
    }
}

impl Render for MeetingView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.store.read(cx).data.meeting.as_ref().map(|m| m.title.clone()).unwrap_or_default();
        div().p_4().child(format!("Meeting: {t}"))
    }
}

/// The docked mini tile shown in the focused pane while a meeting runs
/// but no pane shows it.
pub fn docked(store: &Entity<Store>, _ws: WeakEntity<Workspace>, cx: &App) -> Option<AnyElement> {
    let m = store.read(cx).data.meeting.as_ref()?;
    Some(div().p_2().border_1().child(m.title.clone()).into_any_element())
}
