//! Conversation pane: 1:1/group chat, channel (posts) and channel thread.
//! TODO(conversation agent).

use gpui_kit::*;

use crate::model::PaneItem;
use crate::store::Store;
use crate::ui::workspace::Workspace;

pub struct ChatView {
    item: PaneItem,
    store: Entity<Store>,
    _ws: WeakEntity<Workspace>,
}

impl ChatView {
    pub fn new(item: PaneItem, store: Entity<Store>, ws: WeakEntity<Workspace>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        let conv = match &item {
            PaneItem::Chat(id) => Some(id.clone()),
            PaneItem::Channel { channel, .. } => Some(channel.clone()),
            _ => None,
        };
        if let Some(conv) = conv {
            store.update(cx, |s, cx| s.ensure_messages(&conv, cx));
        }
        Self { item, store, _ws: ws }
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.store.read(cx).data;
        let conv = match &self.item {
            PaneItem::Chat(id) => id.clone(),
            PaneItem::Channel { channel, .. } => channel.clone(),
            _ => String::new(),
        };
        let msgs = d.timelines.get(&conv).map(|t| t.messages.clone()).unwrap_or_default();
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children(msgs.into_iter().map(|m| div().child(format!("{}: {}", m.sender, m.text))))
    }
}
