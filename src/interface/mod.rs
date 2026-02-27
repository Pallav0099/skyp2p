pub mod emojis;
pub mod widgets;

use ratatui::style::Color;
use std::collections::HashMap;

// ─── Command List ───────────────────────────────────────────

pub const COMMANDS: &[&str] = &[
    "/add",
    "/admin",
    "/approve",
    "/block",
    "/blocklist",
    "/deny",
    "/emoji",
    "/exit",
    "/group",
    "/handle",
    "/help",
    "/home",
    "/leave",
    "/members",
    "/peers",
    "/quit",
    "/refresh",
    "/remove",
    "/requests",
    "/search",
    "/settings",
    "/unblock",
    "/whoami",
];

// ─── Theme System ───────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub panel: Color,
    pub dim: Color,
    pub text: Color,
    pub bright: Color,
    pub accent: Color,
    pub accent2: Color,
    pub title: Color,
    pub red: Color,
    pub green: Color,
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "Ember",
        bg: Color::Rgb(10, 10, 14),
        panel: Color::Rgb(18, 18, 24),
        dim: Color::Rgb(70, 70, 90),
        text: Color::Rgb(175, 175, 190),
        bright: Color::Rgb(225, 225, 235),
        accent: Color::Rgb(235, 145, 50),
        accent2: Color::Rgb(255, 180, 70),
        title: Color::Rgb(235, 145, 50),
        red: Color::Rgb(210, 65, 65),
        green: Color::Rgb(65, 185, 95),
    },
    Theme {
        name: "Sunlit",
        bg: Color::Rgb(245, 240, 230),
        panel: Color::Rgb(235, 228, 215),
        dim: Color::Rgb(150, 140, 120),
        text: Color::Rgb(50, 45, 40),
        bright: Color::Rgb(20, 18, 15),
        accent: Color::Rgb(220, 120, 30),
        accent2: Color::Rgb(245, 155, 50),
        title: Color::Rgb(200, 100, 20),
        red: Color::Rgb(190, 50, 50),
        green: Color::Rgb(40, 150, 60),
    },
    Theme {
        name: "Frost",
        bg: Color::Rgb(8, 12, 20),
        panel: Color::Rgb(14, 20, 32),
        dim: Color::Rgb(60, 80, 110),
        text: Color::Rgb(170, 190, 210),
        bright: Color::Rgb(220, 235, 250),
        accent: Color::Rgb(70, 160, 220),
        accent2: Color::Rgb(100, 200, 255),
        title: Color::Rgb(70, 160, 220),
        red: Color::Rgb(200, 70, 70),
        green: Color::Rgb(60, 180, 100),
    },
    Theme {
        name: "Sakura",
        bg: Color::Rgb(14, 10, 14),
        panel: Color::Rgb(24, 18, 24),
        dim: Color::Rgb(90, 60, 80),
        text: Color::Rgb(190, 170, 185),
        bright: Color::Rgb(240, 220, 235),
        accent: Color::Rgb(220, 110, 160),
        accent2: Color::Rgb(255, 150, 190),
        title: Color::Rgb(220, 110, 160),
        red: Color::Rgb(200, 60, 60),
        green: Color::Rgb(80, 180, 100),
    },
    Theme {
        name: "Hacker",
        bg: Color::Rgb(5, 10, 5),
        panel: Color::Rgb(10, 18, 10),
        dim: Color::Rgb(40, 80, 40),
        text: Color::Rgb(100, 200, 100),
        bright: Color::Rgb(150, 255, 150),
        accent: Color::Rgb(0, 220, 0),
        accent2: Color::Rgb(50, 255, 50),
        title: Color::Rgb(0, 220, 0),
        red: Color::Rgb(220, 60, 60),
        green: Color::Rgb(0, 220, 0),
    },
    Theme {
        name: "Midnight",
        bg: Color::Rgb(10, 8, 18),
        panel: Color::Rgb(18, 14, 30),
        dim: Color::Rgb(70, 60, 100),
        text: Color::Rgb(175, 170, 200),
        bright: Color::Rgb(225, 220, 250),
        accent: Color::Rgb(160, 100, 240),
        accent2: Color::Rgb(190, 140, 255),
        title: Color::Rgb(160, 100, 240),
        red: Color::Rgb(210, 65, 65),
        green: Color::Rgb(65, 185, 95),
    },
];

// ─── Session State ──────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum CurrentSession {
    Home,
    PrivateChat(String),
    GroupChat(String), // group name
    EmojiMenu,
    InlineEmoji(String),
    SettingsMenu,
    RequestsMenu,
    Autocomplete(AutocompleteType),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutocompleteType {
    Approve,
    Deny,
    Remove,
    Block,
    Unblock,
}

// ─── Emoji Menu Focus ───────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EmojiPane {
    Categories,
    Entries,
}

// ─── Focus State ───────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FocusArea {
    Sidebar,
    Textbox,
}

// ─── Sidebar Category ──────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SidebarCategory {
    Home,
    Peers,
    Groups,
    Requests,
}

// ─── Application State ─────────────────────────────────────

pub struct AppState {
    pub session: CurrentSession,
    pub background_session: Option<CurrentSession>,
    pub input_buffer: String,
    pub cursor_pos: usize,
    pub messages: Vec<ChatLine>,
    pub peers: Vec<PeerStatus>,
    pub groups: Vec<GroupInfo>,
    pub pending_requests: Vec<(String, String)>,
    pub scroll_offset: u16,
    pub selected_peer: usize,
    pub selected_group: usize,
    // Focus management
    pub focus: FocusArea,
    pub sidebar_category: SidebarCategory,
    pub sidebar_scroll: u16,
    // Unread messages per peer
    pub unread_counts: std::collections::HashMap<String, usize>,
    // Unread messages per group
    pub group_unread_counts: std::collections::HashMap<String, usize>,
    // Active DM for typing indicator
    pub active_dm_target: Option<String>,
    // Emoji
    pub emoji_category_idx: usize,
    pub emoji_entry_idx: usize,
    pub emoji_pane: EmojiPane, // which pane has focus
    // Inline emoji popup
    pub inline_emoji_idx: usize,
    // Typing indicator
    pub typing_frame: usize,
    pub typing_who: Option<String>,
    // Theme
    pub theme_idx: usize,
    // Identity
    pub my_handle: String,
    pub my_node_id: String,
    pub should_quit: bool,
    pub log_message: String,
    pub sidebar_on_groups: bool,
    // Home screen stats
    pub stat_peers: usize,
    pub stat_messages: usize,
    pub stat_groups: usize,
    pub home_anim_frame: usize,
    // Home screen log (system messages visible on Home)
    pub home_log: Vec<String>,
    // Recent emojis
    pub recent_emojis: Vec<String>,
    // Request events (for submenu)
    pub request_events: Vec<crate::identity::RequestEvent>,
    pub request_scroll: usize,
    // Previous session (for overlay return)
    pub prev_session: Option<CurrentSession>,
    // Autocomplete
    pub autocomplete_items: Vec<String>,
    pub autocomplete_idx: usize,
    pub autocomplete_filter: String,
    // Peer typing tracking (peer alias -> expiry timestamp)
    pub peer_typing: HashMap<String, u64>,
}

#[derive(Debug, Clone)]
pub struct ChatLine {
    pub from: String,
    pub text: String,
    pub timestamp: u64,
    pub inbound: bool,
}

#[derive(Debug, Clone)]
pub struct PeerStatus {
    pub alias: String,
    pub node_id: String,
    pub online: bool,
    pub last_interaction: u64,
}

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub name: String,
    pub members: Vec<String>,
}

impl AppState {
    pub fn new(handle: String, node_id: String) -> Self {
        Self {
            session: CurrentSession::Home,
            background_session: None,
            input_buffer: String::new(),
            cursor_pos: 0,
            messages: Vec::new(),
            peers: Vec::new(),
            groups: Vec::new(),
            pending_requests: Vec::new(),
            scroll_offset: 0,
            selected_peer: 0,
            selected_group: 0,
            focus: FocusArea::Sidebar,
            sidebar_category: SidebarCategory::Home,
            sidebar_scroll: 0,
            unread_counts: std::collections::HashMap::new(),
            group_unread_counts: std::collections::HashMap::new(),
            active_dm_target: None,
            emoji_category_idx: 0,
            emoji_entry_idx: 0,
            emoji_pane: EmojiPane::Categories,
            inline_emoji_idx: 0,
            typing_frame: 0,
            typing_who: None,
            theme_idx: 0,
            my_handle: handle,
            my_node_id: node_id,
            should_quit: false,
            log_message: "[ INITIALIZING... ]".to_string(),
            sidebar_on_groups: false,
            stat_peers: 0,
            stat_messages: 0,
            stat_groups: 0,
            home_anim_frame: 0,
            home_log: Vec::new(),
            recent_emojis: Vec::new(),
            request_events: Vec::new(),
            request_scroll: 0,
            prev_session: None,
            autocomplete_items: Vec::new(),
            autocomplete_idx: 0,
            autocomplete_filter: String::new(),
            peer_typing: HashMap::new(),
        }
    }

    pub fn theme(&self) -> &Theme {
        &THEMES[self.theme_idx]
    }

    pub fn insert_char(&mut self, c: char) {
        self.input_buffer.insert(self.cursor_pos, c);
        self.cursor_pos += c.len_utf8();
    }

    pub fn delete_char(&mut self) {
        if self.cursor_pos > 0 {
            let prev = self.input_buffer[..self.cursor_pos]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.input_buffer.remove(prev);
            self.cursor_pos = prev;
        }
    }

    pub fn delete_forward(&mut self) {
        if self.cursor_pos < self.input_buffer.len() {
            let next = self.input_buffer[self.cursor_pos..]
                .char_indices()
                .next()
                .map(|(i, _)| i + self.cursor_pos)
                .unwrap_or(self.input_buffer.len());
            self.input_buffer.remove(next);
        }
    }

    pub fn move_cursor_left(&mut self) {
        if self.cursor_pos > 0 {
            let prev = self.input_buffer[..self.cursor_pos]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.cursor_pos = prev;
        }
    }

    pub fn move_cursor_right(&mut self) {
        if self.cursor_pos < self.input_buffer.len() {
            let next = self.input_buffer[self.cursor_pos..]
                .char_indices()
                .next()
                .map(|(i, _)| i + self.cursor_pos)
                .unwrap_or(self.input_buffer.len());
            self.cursor_pos = next;
        }
    }

    pub fn move_cursor_to_start(&mut self) {
        self.cursor_pos = 0;
    }

    pub fn move_cursor_to_end(&mut self) {
        self.cursor_pos = self.input_buffer.len();
    }

    pub fn move_cursor_word_left(&mut self) {
        if self.cursor_pos == 0 {
            return;
        }
        let bytes = self.input_buffer.as_bytes();
        let mut pos = self.cursor_pos;

        // Skip whitespace going left
        while pos > 0 && bytes[pos - 1].is_ascii_whitespace() {
            pos -= 1;
        }
        // Skip non-whitespace (the word)
        while pos > 0 && !bytes[pos - 1].is_ascii_whitespace() {
            pos -= 1;
        }
        self.cursor_pos = pos;
    }

    pub fn move_cursor_word_right(&mut self) {
        if self.cursor_pos >= self.input_buffer.len() {
            return;
        }
        let bytes = self.input_buffer.as_bytes();
        let mut pos = self.cursor_pos;
        let len = bytes.len();

        // Skip non-whitespace (the word)
        while pos < len && !bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        // Skip whitespace
        while pos < len && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        self.cursor_pos = pos;
    }

    pub fn move_cursor_up(&mut self) {
        // Move to start of current "word" or previous word
        self.move_cursor_word_left();
    }

    pub fn move_cursor_down(&mut self) {
        // Move to end of current "word" or next word
        self.move_cursor_word_right();
    }

    pub fn set_peer_typing(&mut self, peer_alias: &str, duration_secs: u64) {
        let expiry = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            + duration_secs;
        self.peer_typing.insert(peer_alias.to_string(), expiry);
    }

    pub fn cleanup_peer_typing(&mut self, now: u64) {
        self.peer_typing.retain(|_, &mut expiry| expiry > now);
    }

    pub fn get_peer_typing(&self) -> Option<(String, u64)> {
        self.peer_typing
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .min_by_key(|&(_, v)| v)
    }

    pub fn take_input(&mut self) -> String {
        let s = self.input_buffer.clone();
        self.input_buffer.clear();
        self.cursor_pos = 0;
        s
    }

    pub fn add_message(&mut self, line: ChatLine) {
        self.messages.push(line);
        self.scroll_offset = 0;
    }

    pub fn scroll_up(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_add(3);
    }
    pub fn scroll_down(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_sub(3);
    }

    pub fn select_next_peer(&mut self) {
        // Total items: 1 (Home) + peers
        let total = 1 + self.peers.len();
        if total > 0 {
            self.selected_peer = (self.selected_peer + 1) % total;
        }
    }

    pub fn select_prev_peer(&mut self) {
        // Total items: 1 (Home) + peers
        let total = 1 + self.peers.len();
        if total > 0 {
            self.selected_peer = if self.selected_peer == 0 {
                total - 1
            } else {
                self.selected_peer - 1
            };
        }
    }

    pub fn enter_chat_with_selected_peer(&mut self) {
        if let Some(peer) = self.peers.get(self.selected_peer) {
            self.session = CurrentSession::PrivateChat(peer.alias.clone());
            self.scroll_offset = 0;
        }
    }

    pub fn enter_chat_with_peer_by_index(&mut self, index: usize) {
        if let Some(peer) = self.peers.get(index) {
            self.session = CurrentSession::PrivateChat(peer.alias.clone());
            self.scroll_offset = 0;
        }
    }

    pub fn advance_typing_frame(&mut self) {
        self.typing_frame = (self.typing_frame + 1) % 4;
    }
    pub fn advance_home_anim(&mut self) {
        self.home_anim_frame = (self.home_anim_frame + 1) % 6;
    }

    pub fn typing_dots(&self) -> &'static str {
        match self.typing_frame {
            0 => ".  ",
            1 => ".. ",
            2 => "...",
            _ => "   ",
        }
    }

    pub fn home_kaomoji(&self) -> &'static str {
        match self.home_anim_frame {
            0 => "(´• ω •`)ﾉ",
            1 => "(｡•̀ᴗ-)✧",
            2 => "ヽ(>∀<☆)ノ",
            3 => "(っ˘ω˘ς )",
            4 => "(◕‿◕✿)",
            _ => "( ˘▽˘)っ♨",
        }
    }

    pub fn set_log(&mut self, msg: &str) {
        self.log_message = msg.to_string();
    }

    pub fn home_sys_msg(&mut self, msg: &str) {
        self.home_log.push(msg.to_string());
        // Keep last 20 messages
        if self.home_log.len() > 20 {
            self.home_log.remove(0);
        }
    }

    pub fn replace_inline_trigger(&mut self, emoji: &str) {
        if let Some(slash_pos) = self.input_buffer.rfind('/') {
            self.input_buffer.truncate(slash_pos);
            self.input_buffer.push_str(emoji);
            self.cursor_pos = self.input_buffer.len();
        }
    }

    pub fn overlay_origin_session(&self) -> CurrentSession {
        match &self.session {
            CurrentSession::Autocomplete(_) => self
                .background_session
                .clone()
                .or_else(|| self.prev_session.clone())
                .unwrap_or(CurrentSession::Home),
            _ => self.session.clone(),
        }
    }

    pub fn open_overlay(&mut self, overlay: CurrentSession) {
        let origin = self.overlay_origin_session();
        self.prev_session = Some(origin.clone());
        if !matches!(origin, CurrentSession::Home) {
            self.background_session = Some(origin);
        } else {
            self.background_session = None;
        }
        self.session = overlay;
    }

    fn clear_autocomplete_state(&mut self) {
        self.autocomplete_items.clear();
        self.autocomplete_idx = 0;
        self.autocomplete_filter.clear();
    }

    pub fn restore_prev_session(&mut self) {
        self.session = self.prev_session.take().unwrap_or(CurrentSession::Home);
        self.background_session = None;
        self.clear_autocomplete_state();
    }

    pub fn start_autocomplete(
        &mut self,
        autocomplete_type: AutocompleteType,
        items: Vec<String>,
        filter: String,
    ) {
        let filtered: Vec<String> = if filter.is_empty() {
            items
        } else {
            let filter_lower = filter.to_lowercase();
            items
                .into_iter()
                .filter(|s| s.to_lowercase().contains(&filter_lower))
                .collect()
        };
        self.autocomplete_items = filtered;
        self.autocomplete_idx = 0;
        self.autocomplete_filter = filter;
        let origin = self.overlay_origin_session();
        self.prev_session = Some(origin.clone());
        if !matches!(origin, CurrentSession::Home) {
            self.background_session = Some(origin);
        } else {
            self.background_session = None;
        }
        self.session = CurrentSession::Autocomplete(autocomplete_type);
    }

    pub fn close_autocomplete(&mut self) {
        self.session = self.prev_session.take().unwrap_or(CurrentSession::Home);
        self.background_session = None;
        self.clear_autocomplete_state();
    }

    pub fn autocomplete_move_up(&mut self) {
        if !self.autocomplete_items.is_empty() {
            self.autocomplete_idx = self.autocomplete_idx.saturating_sub(1);
        }
    }

    pub fn autocomplete_move_down(&mut self) {
        if self.autocomplete_idx + 1 < self.autocomplete_items.len() {
            self.autocomplete_idx += 1;
        }
    }

    pub fn get_autocomplete_selection(&self) -> Option<String> {
        self.autocomplete_items.get(self.autocomplete_idx).cloned()
    }
}
