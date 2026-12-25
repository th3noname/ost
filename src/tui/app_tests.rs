// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The app driven with key events and backend answers: focus, selection,
//! compose, search, paging, pushes and what is sent to the backend.

use super::*;
use crate::api;
use crate::tui::backend::net_tests::{channel_backend, sent};
use crossterm::event::KeyEvent;
use tokio::sync::mpsc::UnboundedReceiver;

// ---------------------------------------------------------------------------
// Fixtures shared with the other TUI tests
// ---------------------------------------------------------------------------

/// A team with `(id, name, unread)` channels.
pub(in crate::tui) fn team(
    id: &str,
    name: &str,
    expanded: bool,
    channels: &[(&str, &str, bool)],
) -> api::TeamInfo {
    api::TeamInfo {
        id: id.into(),
        name: name.into(),
        expanded,
        channels: channels
            .iter()
            .map(|(id, name, unread)| api::ChannelInfo {
                id: (*id).into(),
                name: (*name).into(),
                unread: *unread,
            })
            .collect(),
    }
}

pub(in crate::tui) fn chat(id: &str, name: &str) -> api::ChatInfo {
    api::ChatInfo {
        id: id.into(),
        name: name.into(),
        ..Default::default()
    }
}

pub(in crate::tui) fn message(sender: &str, content: &str) -> api::MessageInfo {
    api::MessageInfo {
        sender: sender.into(),
        timestamp: "2026-11-20T10:00:00".into(),
        content: content.into(),
        ..Default::default()
    }
}

/// Two teams (the second collapsed) and two chats.
pub(in crate::tui) fn sample_teams() -> Vec<api::TeamInfo> {
    vec![
        team(
            "t1",
            "Engineering",
            true,
            &[
                ("19:gen@thread.tacv2", "General", false),
                ("19:dev@thread.tacv2", "Dev", true),
            ],
        ),
        team(
            "t2",
            "Design",
            false,
            &[("19:art@thread.tacv2", "Art", true)],
        ),
    ]
}

pub(in crate::tui) fn sample_chats() -> Vec<api::ChatInfo> {
    vec![
        chat("19:alice@unq.gbl.spaces", "Alice"),
        api::ChatInfo {
            is_group: true,
            unread: true,
            ..chat("19:grp@thread.v2", "Project group")
        },
    ]
}

/// The screen as text, one string per row.
pub(in crate::tui) fn screen(app: &App, width: u16, height: u16) -> Vec<String> {
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))
        .expect("a test terminal");
    term.draw(|f| app.render(f)).expect("drawn");
    rows(term.backend().buffer())
}

pub(in crate::tui) fn rows(buf: &ratatui::buffer::Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(buf.area.x + x, buf.area.y + y)].symbol())
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Local helpers
// ---------------------------------------------------------------------------

struct Harness {
    app: App,
    backend: Backend,
    rx: UnboundedReceiver<BackendCommand>,
}

impl Harness {
    fn new() -> Self {
        let (backend, rx) = channel_backend();
        Self {
            app: App::new(LogBuffer::new()),
            backend,
            rx,
        }
    }

    /// Teams and chats loaded.
    fn loaded() -> Self {
        let mut h = Self::new();
        h.app.load_teams(&h.backend);
        h.app.load_chats(&h.backend);
        h.respond(BackendResponse::Teams(Ok(sample_teams())));
        h.respond(BackendResponse::Chats(Ok(sample_chats())));
        h.sent();
        h
    }

    fn event(&mut self, ev: Event) {
        self.app.handle_event(ev, &self.backend);
    }

    fn key(&mut self, code: KeyCode) {
        self.event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
    }

    fn keys(&mut self, codes: &[KeyCode]) {
        for c in codes {
            self.key(*c);
        }
    }

    fn with(&mut self, code: KeyCode, m: KeyModifiers) {
        self.event(Event::Key(KeyEvent::new(code, m)));
    }

    fn ctrl(&mut self, c: char) {
        self.with(KeyCode::Char(c), KeyModifiers::CONTROL);
    }

    fn type_text(&mut self, s: &str) {
        for c in s.chars() {
            self.key(KeyCode::Char(c));
        }
    }

    fn respond(&mut self, r: BackendResponse) {
        self.app.handle_backend_response(r, &self.backend);
    }

    fn sent(&mut self) -> Vec<String> {
        sent(&mut self.rx)
    }

    fn pane(&self) -> &'static str {
        self.app.active_pane.as_str()
    }

    fn selected(&self) -> Option<String> {
        self.app.sidebar.selected_item_name()
    }

    /// Opens the sidebar row called `name`.
    fn open(&mut self, name: &str) {
        self.app.active_pane = Pane::Sidebar;
        self.app.sidebar.selected = 0;
        self.app.sidebar.clamp_selection();
        for _ in 0..20 {
            if self.selected().as_deref() == Some(name) {
                self.key(KeyCode::Enter);
                return;
            }
            self.key(KeyCode::Down);
        }
        panic!("no row {name}");
    }
}

fn boom(what: &str) -> anyhow::Error {
    anyhow::anyhow!("{what} boom")
}

// ---------------------------------------------------------------------------
// Focus and keys
// ---------------------------------------------------------------------------

#[test]
fn a_new_app_waits_for_its_data() {
    let h = Harness::new();
    assert!(!h.app.should_exit);
    assert!(!h.app.is_online);
    assert_eq!(h.app.user_name, "Loading...");
    assert_eq!(h.app.connection_state, "Connecting...");
    assert_eq!(h.pane(), "sidebar");
    assert!(h.app.focused);
    assert!(h.app.current_chat_id.is_none());
    assert!(h.app.sidebar.loading);
}

#[test]
fn tab_arrows_and_numbers_move_focus_between_panes() {
    let mut h = Harness::new();
    h.key(KeyCode::Tab);
    assert_eq!(h.pane(), "messages");
    h.key(KeyCode::Tab);
    assert_eq!(h.pane(), "compose");
    // Compose keeps Tab and Shift+Tab for focus.
    h.key(KeyCode::Tab);
    assert_eq!(h.pane(), "sidebar");
    h.key(KeyCode::BackTab);
    assert_eq!(h.pane(), "compose");
    h.key(KeyCode::BackTab);
    assert_eq!(h.pane(), "messages");
    h.key(KeyCode::BackTab);
    assert_eq!(h.pane(), "sidebar");
    h.key(KeyCode::Right);
    assert_eq!(h.pane(), "messages");
    h.key(KeyCode::Left);
    assert_eq!(h.pane(), "sidebar");
    h.key(KeyCode::Left);
    assert_eq!(h.pane(), "compose");
    // Esc leaves compose for the messages.
    h.key(KeyCode::Esc);
    assert_eq!(h.pane(), "messages");
    h.key(KeyCode::Char('3'));
    assert_eq!(h.pane(), "compose");
    // In compose, digits are text.
    h.key(KeyCode::Char('1'));
    assert_eq!(h.pane(), "compose");
    assert_eq!(h.app.compose.input, "1");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('1'));
    assert_eq!(h.pane(), "sidebar");
    h.key(KeyCode::Char('2'));
    assert_eq!(h.pane(), "messages");
    // Right moves on to compose, where it moves the cursor instead.
    h.key(KeyCode::Right);
    h.key(KeyCode::Right);
    assert_eq!(h.pane(), "compose");
}

#[test]
fn q_quits_outside_compose_only() {
    let mut h = Harness::new();
    h.key(KeyCode::Char('3'));
    h.key(KeyCode::Char('q'));
    assert!(!h.app.should_exit);
    assert_eq!(h.app.compose.input, "q");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('q'));
    assert!(h.app.should_exit);
}

#[test]
fn only_key_presses_count() {
    let mut h = Harness::new();
    h.event(Event::Key(KeyEvent::new_with_kind(
        KeyCode::Tab,
        KeyModifiers::NONE,
        KeyEventKind::Release,
    )));
    assert_eq!(h.pane(), "sidebar");
    h.event(Event::Resize(80, 24));
    assert_eq!(h.pane(), "sidebar");
}

#[test]
fn help_opens_with_question_mark_and_any_key_closes_it() {
    let mut h = Harness::new();
    h.key(KeyCode::Char('?'));
    assert!(h.app.show_help);
    // The key that closes it does nothing else.
    h.key(KeyCode::Char('q'));
    assert!(!h.app.show_help);
    assert!(!h.app.should_exit);
    h.key(KeyCode::Char('?'));
    h.key(KeyCode::Tab);
    assert!(!h.app.show_help);
    assert_eq!(h.pane(), "sidebar");
}

#[test]
fn a_key_clears_the_status_message() {
    let mut h = Harness::new();
    h.respond(BackendResponse::UserInfo(Err(boom("me"))));
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("Failed to load user info: me boom")
    );
    assert!(h.app.status_is_error);
    h.key(KeyCode::Down);
    assert!(h.app.status_message.is_none());
}

#[test]
fn ctrl_d_shows_the_debug_log_and_page_keys_stay_there() {
    let mut h = Harness::loaded();
    h.ctrl('d');
    assert!(h.app.debug_log.visible);
    let before = h.selected();
    h.key(KeyCode::PageUp);
    h.key(KeyCode::PageDown);
    assert_eq!(h.selected(), before, "page keys don't move the sidebar");
    h.ctrl('d');
    assert!(!h.app.debug_log.visible);
    // Hidden, page keys are ignored.
    h.key(KeyCode::PageUp);
    assert_eq!(h.selected(), before);
}

#[test]
fn focus_changes_mark_the_open_chat_read_on_return() {
    let mut h = Harness::loaded();
    h.event(Event::FocusLost);
    assert!(!h.app.focused);
    h.open("Engineering > #Dev");
    assert_eq!(
        h.sent(),
        ["LoadMessages 19:dev@thread.tacv2 50"],
        "not marked read while away"
    );
    h.event(Event::FocusGained);
    assert!(h.app.focused);
    assert_eq!(h.sent(), ["MarkRead 19:dev@thread.tacv2"]);
    // Nothing open: nothing to mark.
    let mut h = Harness::new();
    h.event(Event::FocusGained);
    assert!(h.sent().is_empty());
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

#[test]
fn the_sidebar_moves_past_headers_and_opens_rows() {
    let mut h = Harness::loaded();
    assert_eq!(h.selected().as_deref(), Some("Engineering"));
    h.key(KeyCode::Down);
    assert_eq!(h.selected().as_deref(), Some("Engineering > #General"));
    h.key(KeyCode::Char('j'));
    assert_eq!(h.selected().as_deref(), Some("Engineering > #Dev"));
    h.keys(&[KeyCode::Down, KeyCode::Down]);
    assert_eq!(h.selected().as_deref(), Some("Alice"), "past the header");
    h.key(KeyCode::Down);
    assert_eq!(h.selected().as_deref(), Some("Project group"));
    h.key(KeyCode::Down);
    assert_eq!(h.selected().as_deref(), Some("Project group"), "the end");
    h.key(KeyCode::Up);
    assert_eq!(h.selected().as_deref(), Some("Alice"));
    h.key(KeyCode::Char('k'));
    assert_eq!(h.selected().as_deref(), Some("Design"));
    h.keys(&[KeyCode::Up, KeyCode::Up, KeyCode::Up, KeyCode::Up]);
    assert_eq!(h.selected().as_deref(), Some("Engineering"), "the top");

    // Enter on a team folds it.
    h.key(KeyCode::Enter);
    assert!(!h.app.sidebar.teams[0].expanded);
    h.key(KeyCode::Down);
    assert_eq!(h.selected().as_deref(), Some("Design"));
    h.key(KeyCode::Enter);
    assert!(h.app.sidebar.teams[1].expanded);
    h.key(KeyCode::Down);
    assert_eq!(h.selected().as_deref(), Some("Design > #Art"));
    assert!(h.sent().is_empty(), "folding asks for nothing");
}

#[test]
fn opening_a_channel_loads_it_and_marks_it_read() {
    let mut h = Harness::loaded();
    h.app.messages.messages = vec![];
    h.app.messages.limit = 150;
    h.open("Engineering > #Dev");
    assert_eq!(
        h.app.current_chat_id.as_deref(),
        Some("19:dev@thread.tacv2")
    );
    assert_eq!(h.app.channel_name, "Engineering > #Dev");
    assert_eq!(h.app.messages.channel_header, "Engineering > #Dev");
    assert!(h.app.messages.loading);
    assert_eq!(h.app.messages.limit, api_page(), "paging starts again");
    assert_eq!(
        h.sent(),
        [
            "LoadMessages 19:dev@thread.tacv2 50",
            "MarkRead 19:dev@thread.tacv2"
        ]
    );
    assert!(!h.app.sidebar.teams[0].channels[1].unread);

    h.open("Project group");
    assert_eq!(h.app.current_chat_id.as_deref(), Some("19:grp@thread.v2"));
    assert_eq!(h.app.channel_name, "Project group");
    assert!(!h.app.sidebar.chats[1].unread);
    assert_eq!(
        h.sent(),
        [
            "LoadMessages 19:grp@thread.v2 50",
            "MarkRead 19:grp@thread.v2"
        ]
    );
}

fn api_page() -> usize {
    super::super::messages::PAGE
}

#[test]
fn enter_on_an_empty_sidebar_does_nothing() {
    let mut h = Harness::new();
    h.app.sidebar.selected = 5;
    h.key(KeyCode::Enter);
    assert!(h.sent().is_empty());
    // The Chats header is not something to open.
    h.app.sidebar.selected = 1;
    h.key(KeyCode::Enter);
    assert!(h.sent().is_empty());
    assert!(h.app.current_chat_id.is_none());
}

// ---------------------------------------------------------------------------
// Messages pane
// ---------------------------------------------------------------------------

#[test]
fn the_messages_pane_moves_and_asks_for_older_messages_at_the_top() {
    let mut h = Harness::loaded();
    h.open("Alice");
    h.sent();
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok((0..50)
            .map(|i| message("Alice", &format!("m{i}")))
            .collect()),
    });
    assert_eq!(h.app.messages.selected, 49);
    h.key(KeyCode::Char('2'));
    h.key(KeyCode::Down);
    assert_eq!(h.app.messages.selected, 49, "already the newest");
    h.key(KeyCode::Up);
    h.key(KeyCode::Char('k'));
    assert_eq!(h.app.messages.selected, 47);
    h.key(KeyCode::Char('j'));
    assert_eq!(h.app.messages.selected, 48);
    h.app.messages.selected = 0;
    h.key(KeyCode::Up);
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("Loading older messages…")
    );
    assert!(!h.app.status_is_error);
    assert_eq!(h.sent(), ["LoadMessages 19:alice@unq.gbl.spaces 100"]);
    // Asked already: Up again just stays.
    h.key(KeyCode::Up);
    assert!(h.sent().is_empty());
    assert_eq!(h.app.messages.selected, 0);
}

#[test]
fn enter_in_the_messages_pane_folds_a_thread() {
    let mut h = Harness::loaded();
    h.open("Alice");
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![message("Alice", "root")]),
    });
    let reply = h.app.messages.messages[0].clone();
    h.app.messages.messages[0].replies = vec![reply];
    h.key(KeyCode::Char('2'));
    assert!(h.app.messages.expanded_threads[0]);
    h.key(KeyCode::Enter);
    assert!(!h.app.messages.expanded_threads[0]);
    h.key(KeyCode::Enter);
    assert!(h.app.messages.expanded_threads[0]);
}

// ---------------------------------------------------------------------------
// Compose
// ---------------------------------------------------------------------------

#[test]
fn compose_edits_text_and_sends_it_to_the_open_chat() {
    let mut h = Harness::loaded();
    h.open("Alice");
    h.sent();
    h.key(KeyCode::Char('3'));
    h.type_text("helo");
    h.with(KeyCode::Char('W'), KeyModifiers::SHIFT);
    // Other modifiers are not text.
    h.with(KeyCode::Char('x'), KeyModifiers::ALT);
    assert_eq!(h.app.compose.input, "heloW");
    h.key(KeyCode::Backspace);
    h.keys(&[KeyCode::Left, KeyCode::Left]);
    h.key(KeyCode::Char('l'));
    assert_eq!(h.app.compose.input, "hello");
    h.key(KeyCode::Home);
    h.key(KeyCode::Delete);
    h.key(KeyCode::Char('H'));
    h.key(KeyCode::End);
    h.key(KeyCode::Right);
    h.type_text(" you");
    h.with(KeyCode::Enter, KeyModifiers::CONTROL);
    h.type_text("there");
    assert_eq!(h.app.compose.input, "Hello you\nthere");
    h.key(KeyCode::Enter);
    assert_eq!(
        h.sent(),
        ["SendMessage 19:alice@unq.gbl.spaces Hello you\nthere"]
    );
    assert!(h.app.compose.input.is_empty());
    assert_eq!(h.app.compose.cursor_pos, 0);
    // Blank: nothing to send.
    h.type_text("   ");
    h.key(KeyCode::Enter);
    assert!(h.sent().is_empty());
    // Ctrl+U clears the box.
    h.type_text("draft");
    h.ctrl('u');
    assert!(h.app.compose.input.is_empty());
    assert!(h.app.status_message.is_none());
    assert_eq!(h.pane(), "compose");
}

#[test]
fn sending_with_no_chat_open_says_so() {
    let mut h = Harness::new();
    h.key(KeyCode::Char('3'));
    h.type_text("hi");
    h.key(KeyCode::Enter);
    assert!(h.sent().is_empty());
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("No chat selected. Select a channel or chat first.")
    );
    assert!(h.app.status_is_error);
    assert!(h.app.compose.input.is_empty());
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

#[test]
fn search_finds_a_channel_and_selects_it() {
    let mut h = Harness::loaded();
    h.ctrl('k');
    assert!(h.app.search.active);
    h.type_text("dev");
    assert_eq!(h.app.search.results.len(), 1);
    assert_eq!(h.app.search.results[0].label, "# Engineering > #Dev");
    h.key(KeyCode::Enter);
    assert!(!h.app.search.active);
    assert_eq!(h.pane(), "sidebar");
    assert_eq!(h.selected().as_deref(), Some("Engineering > #Dev"));
}

#[test]
fn search_opens_a_folded_team_for_its_channel() {
    let mut h = Harness::loaded();
    h.key(KeyCode::Char('2'));
    h.ctrl('k');
    h.type_text("Art");
    h.key(KeyCode::Enter);
    assert!(h.app.sidebar.teams[1].expanded);
    assert_eq!(h.pane(), "sidebar");
    assert_eq!(h.selected().as_deref(), Some("Design > #Art"));
}

#[test]
fn search_finds_chats_and_messages() {
    let mut h = Harness::loaded();
    h.ctrl('k');
    h.type_text("alice");
    h.key(KeyCode::Enter);
    assert_eq!(h.selected().as_deref(), Some("Alice"));

    h.open("Alice");
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![
            message("Alice", "the first"),
            message("Bob", "lunch at noon?"),
            message("Alice", "ok"),
        ]),
    });
    h.ctrl('k');
    h.type_text("lunch");
    assert_eq!(h.app.search.results.len(), 1);
    h.key(KeyCode::Enter);
    assert_eq!(h.pane(), "messages");
    assert_eq!(h.app.messages.selected, 1);
}

#[test]
fn search_keys_edit_the_query_and_move_through_results() {
    let mut h = Harness::loaded();
    h.ctrl('k');
    // q is text here, not quit.
    h.type_text("eqn");
    assert!(!h.app.should_exit);
    assert!(h.app.search.results.is_empty());
    h.key(KeyCode::Left);
    h.key(KeyCode::Backspace);
    assert_eq!(h.app.search.query, "en");
    h.key(KeyCode::Home);
    h.key(KeyCode::Delete);
    assert_eq!(h.app.search.query, "n");
    h.key(KeyCode::End);
    h.key(KeyCode::Right);
    h.with(KeyCode::Char('N'), KeyModifiers::SHIFT);
    h.with(KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(h.app.search.query, "nN");
    h.key(KeyCode::Backspace);
    // "n": every channel (through its team's name), no chat.
    let labels: Vec<_> = h
        .app
        .search
        .results
        .iter()
        .map(|r| r.label.clone())
        .collect();
    assert_eq!(
        labels,
        [
            "# Engineering > #General",
            "# Engineering > #Dev",
            "# Design > #Art",
        ]
    );
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    assert_eq!(h.app.search.selected, 2);
    h.key(KeyCode::Up);
    assert_eq!(h.app.search.selected, 1);
    // F-keys do nothing.
    h.key(KeyCode::F(5));
    assert!(h.app.search.active);
    h.key(KeyCode::Esc);
    assert!(!h.app.search.active);
    assert!(h.app.search.query.is_empty());
}

#[test]
fn enter_with_no_result_just_closes_search() {
    let mut h = Harness::loaded();
    h.ctrl('k');
    h.type_text("zzz");
    h.key(KeyCode::Enter);
    assert!(!h.app.search.active);
    assert_eq!(h.selected().as_deref(), Some("Engineering"));
}

#[test]
fn new_data_closes_a_stale_search() {
    let mut h = Harness::loaded();
    h.ctrl('k');
    h.type_text("a");
    h.respond(BackendResponse::Teams(Ok(sample_teams())));
    assert!(!h.app.search.active);
    h.ctrl('k');
    h.respond(BackendResponse::Chats(Ok(sample_chats())));
    assert!(!h.app.search.active);
}

// ---------------------------------------------------------------------------
// Backend answers
// ---------------------------------------------------------------------------

#[test]
fn lists_fill_the_sidebar_and_list_errors_show() {
    let mut h = Harness::new();
    h.respond(BackendResponse::Teams(Err(boom("teams"))));
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("Failed to load teams: teams boom")
    );
    assert!(!h.app.sidebar.loading);
    h.respond(BackendResponse::Chats(Err(boom("chats"))));
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("Failed to load chats: chats boom")
    );
    // Teams' chat list: system streams, channels and hidden chats left out,
    // the notes chat first.
    h.respond(BackendResponse::Chats(Ok(vec![
        chat("19:alice@unq.gbl.spaces", "Alice"),
        chat("48:calllogs", "Calls"),
        chat("19:chan@thread.tacv2", "A channel"),
        api::ChatInfo {
            hidden: true,
            ..chat("19:hid@thread.v2", "Hidden")
        },
        chat("48:notes", "Notes"),
    ])));
    let names: Vec<_> = h.app.sidebar.chats.iter().map(|c| c.name.clone()).collect();
    assert_eq!(names, [api::notes_name("Loading..."), "Alice".to_string()]);
    assert_eq!(h.selected(), Some(api::notes_name("Loading...")));
}

#[test]
fn user_info_names_you_and_your_notes_chat() {
    let mut h = Harness::new();
    h.respond(BackendResponse::Chats(Ok(vec![chat("48:notes", "x")])));
    h.respond(BackendResponse::UserInfo(Ok(api::UserInfo {
        display_name: "Pat Doe".into(),
        mail: None,
        id: "oid".into(),
    })));
    assert_eq!(h.app.user_name, "Pat Doe");
    assert_eq!(h.app.sidebar.chats[0].name, api::notes_name("Pat Doe"));
}

#[test]
fn presence_sets_the_connection_state() {
    let mut h = Harness::new();
    let presence = |a: &str| {
        BackendResponse::Presence(Ok(api::PresenceInfo {
            availability: a.into(),
            activity: a.into(),
        }))
    };
    h.respond(presence("Available"));
    assert!(h.app.is_online);
    assert_eq!(h.app.connection_state, "Connected");
    h.respond(presence("Offline"));
    assert!(!h.app.is_online);
    assert_eq!(h.app.connection_state, "Status: Offline");
    // (Named as every view names it: api::presence::label.)
    h.respond(presence("PresenceUnknown"));
    assert!(!h.app.is_online);
    assert_eq!(h.app.connection_state, "Status: Offline");
    // A presence failure is not shown: the connection works.
    h.respond(BackendResponse::Presence(Err(boom("presence"))));
    assert!(h.app.is_online);
    assert_eq!(h.app.connection_state, "Connected");
    assert!(h.app.status_message.is_none());
}

#[test]
fn a_client_error_means_not_signed_in() {
    let mut h = Harness::new();
    h.respond(BackendResponse::ClientError("no token".into()));
    assert_eq!(h.app.connection_state, "Not authenticated");
    assert!(!h.app.is_online);
    assert!(!h.app.sidebar.loading);
    assert_eq!(h.app.status_message.as_deref(), Some("Auth: no token"));
    assert!(h.app.status_is_error);
}

#[test]
fn messages_apply_only_to_the_open_chat() {
    let mut h = Harness::loaded();
    h.open("Alice");
    h.sent();
    h.respond(BackendResponse::Messages {
        chat_id: "19:other@thread.v2".into(),
        result: Ok(vec![message("X", "elsewhere")]),
    });
    assert!(h.app.messages.messages.is_empty());
    assert!(h.app.messages.loading);
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Err(boom("read")),
    });
    assert!(!h.app.messages.loading);
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("Failed to load messages: read boom")
    );
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![message("Alice", "hi"), message("Me", "hello")]),
    });
    assert_eq!(h.app.messages.messages.len(), 2);
    assert_eq!(h.app.messages.channel_header, "Alice");
    assert!(h.sent().is_empty());
}

#[test]
fn a_sent_message_reloads_the_chat() {
    let mut h = Harness::new();
    h.respond(BackendResponse::MessageSent(Ok(())));
    assert_eq!(h.app.status_message.as_deref(), Some("Message sent"));
    assert!(h.sent().is_empty(), "no chat open: nothing to reload");
    let mut h = Harness::loaded();
    h.open("Alice");
    h.sent();
    h.respond(BackendResponse::MessageSent(Ok(())));
    assert!(!h.app.status_is_error);
    assert_eq!(h.sent(), ["LoadMessages 19:alice@unq.gbl.spaces 50"]);
    h.respond(BackendResponse::MessageSent(Err(boom("send"))));
    assert_eq!(
        h.app.status_message.as_deref(),
        Some("Failed to send message: send boom")
    );
    assert!(h.app.status_is_error);
}

#[test]
fn list_loads_under_way_fold_further_requests_into_one() {
    let mut h = Harness::new();
    h.app.load_chats(&h.backend);
    h.app.load_chats(&h.backend);
    h.app.load_chats(&h.backend);
    h.app.load_teams(&h.backend);
    h.app.load_teams(&h.backend);
    assert_eq!(h.sent(), ["LoadChats 50", "LoadTeams"]);
    h.respond(BackendResponse::Chats(Ok(vec![])));
    assert_eq!(h.sent(), ["LoadChats 50"], "asked for meanwhile");
    h.respond(BackendResponse::Chats(Ok(vec![])));
    assert!(h.sent().is_empty());
    h.respond(BackendResponse::Teams(Err(boom("t"))));
    assert_eq!(h.sent(), ["LoadTeams"]);
    h.respond(BackendResponse::Teams(Ok(vec![])));
    assert!(h.sent().is_empty());
    h.respond(BackendResponse::Chats(Err(boom("c"))));
    assert!(h.sent().is_empty());
}

#[test]
fn a_push_connection_reloads_everything() {
    let mut h = Harness::loaded();
    h.respond(BackendResponse::PushConnected);
    assert_eq!(h.sent(), ["LoadChats 50", "LoadTeams"], "nothing open yet");
    h.respond(BackendResponse::Chats(Ok(sample_chats())));
    h.respond(BackendResponse::Teams(Ok(sample_teams())));
    h.open("Alice");
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![message("Alice", "hi")]),
    });
    h.sent();
    h.respond(BackendResponse::PushLagged);
    assert_eq!(
        h.sent(),
        [
            "LoadChats 50",
            "LoadTeams",
            "LoadMessages 19:alice@unq.gbl.spaces 50"
        ]
    );
    assert!(h.app.messages.live_reload);
    assert!(h.app.messages.loading);
}

#[test]
fn a_push_during_a_load_reloads_once_it_is_done() {
    let mut h = Harness::loaded();
    h.open("Alice");
    h.sent();
    // Still loading: the push waits.
    h.respond(BackendResponse::Push {
        changed: vec!["19:alice@unq.gbl.spaces".into()],
        new_from_others: vec![],
    });
    assert_eq!(h.sent(), ["LoadChats 50"]);
    assert!(h.app.messages.reload_pending);
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![message("Alice", "hi")]),
    });
    assert_eq!(h.sent(), ["LoadMessages 19:alice@unq.gbl.spaces 50"]);
    assert!(!h.app.messages.reload_pending);
    assert!(h.app.messages.live_reload);
}

#[test]
fn pushes_reload_what_they_changed_and_mark_others_unread() {
    let mut h = Harness::loaded();
    h.open("Alice");
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![message("Alice", "hi")]),
    });
    h.respond(BackendResponse::Chats(Ok(sample_chats())));
    h.sent();
    h.app.sidebar.set_unread("19:grp@thread.v2", false);

    // A new message in the open chat while you're here: shown and read.
    h.respond(BackendResponse::Push {
        changed: vec!["19:alice@unq.gbl.spaces".into()],
        new_from_others: vec!["19:alice@unq.gbl.spaces".into()],
    });
    assert_eq!(
        h.sent(),
        [
            "LoadMessages 19:alice@unq.gbl.spaces 50",
            "MarkRead 19:alice@unq.gbl.spaces",
            "LoadChats 50"
        ]
    );
    assert!(!h.app.sidebar.chats[0].unread);
    h.respond(BackendResponse::Messages {
        chat_id: "19:alice@unq.gbl.spaces".into(),
        result: Ok(vec![message("Alice", "hi")]),
    });
    h.respond(BackendResponse::Chats(Ok(sample_chats())));
    h.app.sidebar.set_unread("19:grp@thread.v2", false);
    h.sent();

    // A channel reply (";messageid=" suffix) and a group chat message.
    h.respond(BackendResponse::Push {
        changed: vec![
            "19:dev@thread.tacv2;messageid=123".into(),
            "19:grp@thread.v2".into(),
            "48:calllogs".into(),
        ],
        new_from_others: vec![
            "19:dev@thread.tacv2;messageid=123".into(),
            "19:grp@thread.v2".into(),
        ],
    });
    assert_eq!(h.sent(), ["LoadChats 50", "LoadTeams"]);
    assert!(h.app.sidebar.chats[1].unread);
    assert!(h.app.sidebar.teams[0].channels[1].unread);
    h.respond(BackendResponse::Chats(Ok(sample_chats())));
    h.respond(BackendResponse::Teams(Ok(sample_teams())));
    h.sent();

    // Away from the window, the open chat turns unread too.
    h.event(Event::FocusLost);
    h.respond(BackendResponse::Push {
        changed: vec!["48:notes".into()],
        new_from_others: vec!["19:alice@unq.gbl.spaces".into()],
    });
    assert_eq!(h.sent(), ["LoadChats 50"]);
    assert!(h.app.sidebar.chats[0].unread);

    // Only system streams changed: nothing to reload.
    h.respond(BackendResponse::Chats(Ok(sample_chats())));
    h.sent();
    h.respond(BackendResponse::Push {
        changed: vec!["48:calllogs".into()],
        new_from_others: vec![],
    });
    assert!(h.sent().is_empty());
}

// TASK-1031: a chat-service hold that left group chats unnamed has ended:
// the list is read again, folded into a read already under way.
#[test]
fn names_a_hold_left_read_the_list_again() {
    let mut h = Harness::new();
    h.respond(BackendResponse::ChatNamesLeft);
    assert_eq!(h.sent(), ["LoadChats 50"]);
    h.respond(BackendResponse::ChatNamesLeft);
    assert!(h.sent().is_empty(), "folded into the read under way");
    h.respond(BackendResponse::Chats(Ok(vec![])));
    assert_eq!(h.sent(), ["LoadChats 50"]);
}
