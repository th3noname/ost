//! Activity feed pane. TODO(activity/calendar agent).

use gpui_kit::*;

use crate::store::Store;
use crate::ui::workspace::Workspace;

pub struct ActivityView {
    store: Entity<Store>,
    _ws: WeakEntity<Workspace>,
}

impl ActivityView {
    pub fn new(store: Entity<Store>, ws: WeakEntity<Workspace>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self { store, _ws: ws }
    }
}

impl Render for ActivityView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.store.read(cx).data.activity.len();
        div().p_4().child(format!("Aktivität ({n})"))
    }
}
