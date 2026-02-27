use anyhow::Result;
use bytes::Bytes;
use crossterm::{
    event::{self, Event as CEvent, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures_lite::StreamExt;
use iroh::protocol::Router;
use iroh::Endpoint;
use iroh_gossip::net::{Event, Gossip, GossipEvent, JoinOptions};
use iroh_gossip::proto::TopicId;
use ratatui::{backend::CrosstermBackend, Terminal};
use serde::{Deserialize, Serialize};
use std::io::stdout;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod identity;
mod interface;
mod skyauth;
mod utils;

use crate::identity::{MessageEntry, PeerEntry, SkyDb};
use crate::interface::{
    AppState, AutocompleteType, ChatLine, CurrentSession, EmojiPane, FocusArea, GroupInfo,
    PeerStatus, SidebarCategory, THEMES,
};
use crate::skyauth::{AuthRequest, Skyauth};

fn now_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Debug, Serialize, Deserialize)]
enum WireMessage {
    Typing {
        from: String,
        to_node_id: String,
    },
    DirectMessage {
        from: String,
        to_node_id: String,
        text: String,
        timestamp: u64,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let db = Arc::new(SkyDb::init("skydb.redb")?);
    let secret_key = db.get_or_create_secret_key()?;

    // First-run username setup
    let my_handle = loop {
        match db.get_handle()? {
            Some(h) => break h,
            None => {
                println!("\n=== Welcome to SkyP2P! ===");
                println!("Please choose a username.");
                println!("Format: yourname#xxxx (4 characters after #)");
                println!("Example: john#abcd, alice#XY12, cooluser#9999");
                print!("Username: ");
                std::io::Write::flush(&mut std::io::stdout())?;

                let mut input = String::new();
                std::io::stdin().read_line(&mut input)?;
                let input = input.trim();

                match SkyDb::validate_handle(input) {
                    Ok(_) => {
                        db.set_handle(input)?;
                        println!("Username set to: {}", input.to_lowercase());
                        break input.to_lowercase();
                    }
                    Err(e) => {
                        println!("Error: {}. Please try again.\n", e);
                    }
                }
            }
        }
    };

    let topic_id = TopicId::from_bytes([0u8; 32]);

    let endpoint = Endpoint::builder()
        .secret_key(secret_key)
        .discovery_n0()
        .bind()
        .await?;
    let node_id = endpoint.node_id();
    let gossip = Gossip::from_endpoint(endpoint.clone(), Default::default(), &Default::default());
    let mut auth_handler = Skyauth::new(my_handle.clone(), db.clone());
    auth_handler.set_gossip(Arc::new(gossip.clone()), topic_id);
    let auth_handler = Arc::new(auth_handler);

    let router = Router::builder(endpoint.clone())
        .accept(skyauth::ALPN, auth_handler)
        .accept(iroh_gossip::ALPN, Arc::new(gossip.clone()))
        .spawn()
        .await?;

    // Bootstrap gossip with all approved peer NodeIds
    let approved = db.get_all_peers()?;
    let bootstrap_nodes: Vec<iroh::NodeId> = approved
        .iter()
        .filter(|p| p.approved)
        .filter_map(|p| p.node_id.parse().ok())
        .collect();

    let topic = gossip.join_with_opts(topic_id, JoinOptions::with_bootstrap(bootstrap_nodes));
    let (sender, mut receiver) = topic.split();

    // TUI
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let mut state = AppState::new(my_handle.clone(), node_id.to_string());
    refresh_all(&db, &mut state)?;
    // Load recent emojis
    if let Ok(re) = db.get_recent_emojis() {
        state.recent_emojis = re;
    }
    // Load theme preference
    if let Ok(idx) = db.get_theme_idx() {
        if idx < THEMES.len() {
            state.theme_idx = idx;
        }
    }
    state.set_log("[ P2P STREAM ESTABLISHED ]");
    state.home_sys_msg("SkyP2P initialized. Type /help for commands.");

    let tick_rate = Duration::from_millis(100);
    let mut tick_count: u8 = 0;
    let mut refresh_count: u8 = 0;

    // Keep references for /add and /approve commands
    let endpoint_ref = endpoint.clone();
    let gossip_ref = gossip.clone();

    loop {
        terminal.draw(|f| interface::widgets::draw(f, &state))?;
        if state.should_quit {
            break;
        }

        tokio::select! {
            _ = tokio::task::spawn_blocking({ let t = tick_rate; move || event::poll(t) }) => {
                while event::poll(Duration::from_millis(0))? {
                    if let CEvent::Key(key) = event::read()? {
                        handle_key(&mut state, key, &sender, &db, &my_handle, &endpoint_ref, &gossip_ref, topic_id).await?;
                    }
                }
            }
            Some(ev) = receiver.next() => {
                if let Ok(Event::Gossip(GossipEvent::Received(msg))) = ev {
                    let peer_node_id = msg.delivered_from.to_string();

                    if let Ok(wire) = postcard::from_bytes::<WireMessage>(&msg.content) {
                        match wire {
                            WireMessage::Typing {
                                from,
                                to_node_id,
                            } => {
                                if to_node_id != state.my_node_id {
                                    continue;
                                }
                                let from_alias = resolve_alias_for_node(&db, &peer_node_id, &from);
                                let is_active_dm = state
                                    .active_dm_target
                                    .as_deref()
                                    .map(|t| t.eq_ignore_ascii_case(&from_alias))
                                    .unwrap_or(false);
                                if is_active_dm
                                    && !db.is_blocked(&from_alias).unwrap_or(false)
                                    && !db.is_blocked(&from).unwrap_or(false)
                                {
                                    state.set_peer_typing(&from_alias, 3);
                                }
                            }
                            WireMessage::DirectMessage {
                                from,
                                to_node_id,
                                text,
                                timestamp,
                            } => {
                                if to_node_id != state.my_node_id {
                                    continue;
                                }
                                let from_alias = resolve_alias_for_node(&db, &peer_node_id, &from);
                                if db.is_blocked(&from_alias).unwrap_or(false)
                                    || db.is_blocked(&from).unwrap_or(false)
                                {
                                    continue;
                                }

                                state.peer_typing.remove(&from_alias);
                                state.peer_typing.remove(&from);

                                let is_active_dm = matches!(state.session, CurrentSession::PrivateChat(_))
                                    && state
                                        .active_dm_target
                                        .as_deref()
                                        .map(|t| t.eq_ignore_ascii_case(&from_alias))
                                        .unwrap_or(false);

                                if is_active_dm {
                                    state.add_message(ChatLine {
                                        from: from_alias.clone(),
                                        text: text.clone(),
                                        timestamp,
                                        inbound: true,
                                    });
                                } else {
                                    let _ = db.increment_unread(&from_alias);
                                }

                                let _ = db.save_message(
                                    &peer_node_id,
                                    &MessageEntry {
                                        from: from_alias,
                                        to: my_handle.clone(),
                                        text,
                                        timestamp,
                                        inbound: true,
                                        unread: !is_active_dm,
                                    },
                                );
                            }
                        }
                    } else {
                        // Legacy wire format fallback: "<from>:<body>" and "!TYPING:<from>"
                        let text = String::from_utf8_lossy(&msg.content);
                        if text.starts_with("!TYPING:") {
                            let typing_from = &text[8..];
                            let typing_alias = resolve_alias_for_node(&db, &peer_node_id, typing_from);
                            let is_active_dm = state
                                .active_dm_target
                                .as_deref()
                                .map(|t| t.eq_ignore_ascii_case(&typing_alias))
                                .unwrap_or(false);
                            if is_active_dm && !db.is_blocked(&typing_alias).unwrap_or(false) {
                                state.set_peer_typing(&typing_alias, 3);
                            }
                        } else if let Some(colon) = text.find(':') {
                            let from = &text[..colon];
                            let body = &text[colon + 1..];
                            let from_alias = resolve_alias_for_node(&db, &peer_node_id, from);
                            if db.is_blocked(&from_alias).unwrap_or(false)
                                || db.is_blocked(from).unwrap_or(false)
                            {
                                continue;
                            }

                            state.peer_typing.remove(&from_alias);
                            state.peer_typing.remove(from);

                            let is_active_dm = matches!(state.session, CurrentSession::PrivateChat(_))
                                && state
                                    .active_dm_target
                                    .as_deref()
                                    .map(|t| t.eq_ignore_ascii_case(&from_alias))
                                    .unwrap_or(false);
                            let ts = now_ts();

                            if is_active_dm {
                                state.add_message(ChatLine {
                                    from: from_alias.clone(),
                                    text: body.to_string(),
                                    timestamp: ts,
                                    inbound: true,
                                });
                            } else {
                                let _ = db.increment_unread(&from_alias);
                            }

                            let _ = db.save_message(
                                &peer_node_id,
                                &MessageEntry {
                                    from: from_alias,
                                    to: my_handle.clone(),
                                    text: body.to_string(),
                                    timestamp: ts,
                                    inbound: true,
                                    unread: !is_active_dm,
                                },
                            );
                        }
                    }
                } else if let Ok(Event::Gossip(GossipEvent::NeighborUp(node))) = ev {
                    let _ = refresh_all(&db, &mut state);
                    state.set_log(&format!("[ NEIGHBOR UP {} ]", &node.to_string()[..8]));
                    state.home_sys_msg(&format!("↑ Neighbor connected: {}...", &node.to_string()[..8]));
                } else if let Ok(Event::Gossip(GossipEvent::NeighborDown(node))) = ev {
                    let _ = refresh_all(&db, &mut state);
                    state.set_log(&format!("[ NEIGHBOR DOWN {} ]", &node.to_string()[..8]));
                    state.home_sys_msg(&format!("↓ Neighbor disconnected: {}...", &node.to_string()[..8]));
                }
            }
        }

        tick_count += 1;
        if tick_count >= 5 {
            tick_count = 0;
            state.advance_typing_frame();
            state.advance_home_anim();

            // Check peer's typing has expired
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            state.cleanup_peer_typing(now);

            // Show typing indicator if a remote peer is typing
            if let Some((peer, _)) = state.get_peer_typing() {
                state.typing_who = Some(peer);
            } else {
                state.typing_who = None;
            }
        }

        // Periodic DB refresh every ~2s (20 ticks × 100ms)
        refresh_count += 1;
        if refresh_count >= 20 {
            refresh_count = 0;
            let _ = refresh_all(&db, &mut state);
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    router.shutdown().await?;
    println!("SkyP2P shut down. (´• ω •`)ﾉ");
    Ok(())
}

// ─── Key Handler ────────────────────────────────────────────

async fn handle_key(
    state: &mut AppState,
    key: KeyEvent,
    sender: &iroh_gossip::net::GossipSender,
    db: &Arc<SkyDb>,
    my_handle: &str,
    endpoint: &Endpoint,
    gossip: &Gossip,
    topic_id: TopicId,
) -> Result<()> {
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        state.should_quit = true;
        return Ok(());
    }

    // ── Inline Emoji popup ──
    if let CurrentSession::InlineEmoji(ref cat) = state.session.clone() {
        let entries = interface::emojis::CATEGORIES
            .iter()
            .find(|c| c.name == cat)
            .map(|c| c.entries)
            .unwrap_or(&[]);
        match key.code {
            KeyCode::Up => state.inline_emoji_idx = state.inline_emoji_idx.saturating_sub(1),
            KeyCode::Down => {
                if state.inline_emoji_idx + 1 < entries.len() {
                    state.inline_emoji_idx += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(emoji) = entries.get(state.inline_emoji_idx) {
                    state.replace_inline_trigger(emoji);
                    let _ = db.save_recent_emoji(emoji);
                }
                state.restore_prev_session();
            }
            KeyCode::Esc => {
                state.restore_prev_session();
            }
            _ => {}
        }
        return Ok(());
    }

    // ── Settings Menu ──
    if state.session == CurrentSession::SettingsMenu {
        match key.code {
            KeyCode::Up => {
                if state.theme_idx > 0 {
                    state.theme_idx -= 1;
                }
            }
            KeyCode::Down => {
                if state.theme_idx + 1 < THEMES.len() {
                    state.theme_idx += 1;
                }
            }
            KeyCode::Enter => {
                state.set_log(&format!("[ THEME: {} ]", THEMES[state.theme_idx].name));
                state.home_sys_msg(&format!("Theme set to: {}", THEMES[state.theme_idx].name));
                // Save theme preference
                let _ = db.set_theme_idx(state.theme_idx);
                state.restore_prev_session();
            }
            KeyCode::Esc => {
                state.restore_prev_session();
            }
            _ => {}
        }
        return Ok(());
    }

    // ── Requests Menu ──
    if state.session == CurrentSession::RequestsMenu {
        match key.code {
            KeyCode::Up => {
                state.request_scroll = state.request_scroll.saturating_sub(1);
            }
            KeyCode::Down => {
                if state.request_scroll + 1 < state.request_events.len() {
                    state.request_scroll += 1;
                }
            }
            KeyCode::Esc => {
                state.restore_prev_session();
            }
            _ => {}
        }
        return Ok(());
    }

    // ── Full Emoji Menu ──
    if state.session == CurrentSession::EmojiMenu {
        match key.code {
            KeyCode::Esc => {
                state.restore_prev_session();
            }
            KeyCode::Left => {
                state.emoji_pane = EmojiPane::Categories;
            }
            KeyCode::Right => {
                state.emoji_pane = EmojiPane::Entries;
                state.emoji_entry_idx = 0;
            }
            KeyCode::Up => {
                match state.emoji_pane {
                    EmojiPane::Categories => {
                        if state.emoji_category_idx > 0 {
                            state.emoji_category_idx -= 1;
                        } else {
                            // Wrap to "Recent" (which is at index = CATEGORIES.len())
                            state.emoji_category_idx = interface::emojis::CATEGORIES.len();
                        }
                        state.emoji_entry_idx = 0;
                    }
                    EmojiPane::Entries => {
                        state.emoji_entry_idx = state.emoji_entry_idx.saturating_sub(1);
                    }
                }
            }
            KeyCode::Down => {
                match state.emoji_pane {
                    EmojiPane::Categories => {
                        if state.emoji_category_idx < interface::emojis::CATEGORIES.len() {
                            state.emoji_category_idx += 1;
                        } else {
                            state.emoji_category_idx = 0; // Wrap back to first
                        }
                        state.emoji_entry_idx = 0;
                    }
                    EmojiPane::Entries => {
                        let max = if state.emoji_category_idx >= interface::emojis::CATEGORIES.len()
                        {
                            state.recent_emojis.len()
                        } else {
                            interface::emojis::CATEGORIES
                                .get(state.emoji_category_idx)
                                .map(|c| c.entries.len())
                                .unwrap_or(0)
                        };
                        if state.emoji_entry_idx + 1 < max {
                            state.emoji_entry_idx += 1;
                        }
                    }
                }
            }
            KeyCode::Enter => {
                if state.emoji_pane == EmojiPane::Entries {
                    let emoji_str =
                        if state.emoji_category_idx >= interface::emojis::CATEGORIES.len() {
                            // Recent
                            state.recent_emojis.get(state.emoji_entry_idx).cloned()
                        } else {
                            interface::emojis::CATEGORIES
                                .get(state.emoji_category_idx)
                                .and_then(|c| c.entries.get(state.emoji_entry_idx))
                                .map(|e| e.to_string())
                        };
                    if let Some(emoji) = emoji_str {
                        state.input_buffer.push_str(&emoji);
                        state.cursor_pos = state.input_buffer.len();
                        let _ = db.save_recent_emoji(&emoji);
                    }
                    state.restore_prev_session();
                    // Refresh recent
                    if let Ok(re) = db.get_recent_emojis() {
                        state.recent_emojis = re;
                    }
                } else {
                    state.emoji_pane = EmojiPane::Entries;
                    state.emoji_entry_idx = 0;
                }
            }
            _ => {}
        }
        return Ok(());
    }

    // ── Normal Mode (Home + PrivateChat) ──
    match key.code {
        // Tab cycles through sidebar categories
        KeyCode::Tab => {
            state.sidebar_category = match state.sidebar_category {
                SidebarCategory::Home => SidebarCategory::Peers,
                SidebarCategory::Peers => SidebarCategory::Groups,
                SidebarCategory::Groups => SidebarCategory::Requests,
                SidebarCategory::Requests => SidebarCategory::Home,
            };
            state.selected_peer = 0;
        }
        KeyCode::BackTab => {
            state.sidebar_category = match state.sidebar_category {
                SidebarCategory::Home => SidebarCategory::Requests,
                SidebarCategory::Peers => SidebarCategory::Home,
                SidebarCategory::Groups => SidebarCategory::Peers,
                SidebarCategory::Requests => SidebarCategory::Groups,
            };
            state.selected_peer = 0;
        }

        // Enter - sidebar navigation when no input, send message when in DM with text
        KeyCode::Enter => {
            // First handle autocomplete if open
            if matches!(state.session, CurrentSession::Autocomplete(_)) {
                if let Some(selection) = state.get_autocomplete_selection() {
                    // Commands already have /, so use them directly
                    state.input_buffer = selection.clone();
                    state.cursor_pos = state.input_buffer.len();

                    // Auto-open emoji menu for /emoji
                    if selection == "/emoji" {
                        state.close_autocomplete();
                        state.open_overlay(CurrentSession::EmojiMenu);
                        state.emoji_category_idx = 0;
                        state.emoji_entry_idx = 0;
                        state.emoji_pane = EmojiPane::Categories;
                        return Ok(());
                    }
                }
                state.close_autocomplete();
            } else if !state.input_buffer.is_empty() {
                // Send message in PrivateChat
                if matches!(state.session, CurrentSession::PrivateChat(_))
                    || matches!(state.session, CurrentSession::GroupChat(_))
                {
                    let input = state.take_input();

                    // Check for slash commands
                    if input.starts_with('/') {
                        handle_command(
                            state, &input, db, sender, my_handle, endpoint, gossip, topic_id,
                        )
                        .await?;
                        return Ok(());
                    }

                    // Send message
                    if let CurrentSession::PrivateChat(ref alias) = state.session {
                        if let Some(peer) = db.get_peer_by_alias(alias)? {
                            let ts = now_ts();
                            let msg = WireMessage::DirectMessage {
                                from: my_handle.to_string(),
                                to_node_id: peer.node_id.clone(),
                                text: input.clone(),
                                timestamp: ts,
                            };
                            let payload = postcard::to_stdvec(&msg)?;
                            sender.broadcast(Bytes::from(payload)).await?;

                            let _ = db.save_message(
                                &peer.node_id,
                                &MessageEntry {
                                    from: my_handle.to_string(),
                                    to: alias.clone(),
                                    text: input.clone(),
                                    timestamp: ts,
                                    inbound: false,
                                    unread: false,
                                },
                            );
                            state.add_message(ChatLine {
                                from: my_handle.to_string(),
                                text: input,
                                timestamp: ts,
                                inbound: false,
                            });
                        } else {
                            sys_msg(
                                state,
                                "Peer is missing locally. Run /refresh or re-add them.",
                            );
                        }
                    }
                } else if matches!(state.session, CurrentSession::Home) {
                    // On home, treat as command
                    let input = state.take_input();
                    if input.starts_with('/') {
                        handle_command(
                            state, &input, db, sender, my_handle, endpoint, gossip, topic_id,
                        )
                        .await?;
                    } else {
                        state.home_sys_msg(&format!(
                            "(text not sent — open a chat first) \"{}\"",
                            input
                        ));
                    }
                }
            } else {
                // Sidebar navigation when input is empty - determine what item is selected by index
                let idx = state.selected_peer;
                let peers_start = 1;
                let peers_end = peers_start + state.peers.len();
                let groups_start = peers_end;
                let groups_end = groups_start + state.groups.len();
                let requests_start = groups_end;

                if idx == 0 {
                    // Home
                    if !matches!(state.session, CurrentSession::Home) {
                        go_home(state, db)?;
                    }
                } else if idx >= peers_start && idx < peers_end {
                    // Peer
                    let peer_idx = idx - peers_start;
                    if peer_idx < state.peers.len() {
                        let alias = state.peers[peer_idx].alias.clone();
                        open_private_chat(state, db, &alias)?;
                    }
                } else if idx >= groups_start && idx < groups_end {
                    // Group - open group chat
                    let group_idx = idx - groups_start;
                    if group_idx < state.groups.len() {
                        let group_name = state.groups[group_idx].name.clone();
                        state.session = CurrentSession::GroupChat(group_name.clone());
                        state.active_dm_target = Some(format!("#{}", group_name));
                        state.group_unread_counts.remove(&group_name);
                        state.messages.clear();
                        state.focus = FocusArea::Textbox;
                        // TODO: Load group messages from DB
                    }
                } else if idx >= requests_start {
                    // Request
                    let req_idx = idx - requests_start;
                    if req_idx < state.pending_requests.len() {
                        let (handle, _) = &state.pending_requests[req_idx];
                        state.home_sys_msg(&format!("Request from @{}", handle));
                    }
                }
            }
        }

        // Escape goes home
        KeyCode::Esc => {
            go_home(state, db)?;
        }

        // PageUp/Down for chat scrolling
        KeyCode::PageUp => state.scroll_up(),
        KeyCode::PageDown => state.scroll_down(),

        // Typing in input - works from anywhere for commands
        KeyCode::Char(c) => {
            // Auto-focus textbox when typing in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            state.insert_char(c);

            check_emoji_triggers(state, db);

            // Check for command autocomplete - only when typing a partial command (no space after /)
            if state.input_buffer.starts_with('/')
                && !state.input_buffer.contains(' ')
                && !matches!(
                    state.session,
                    CurrentSession::EmojiMenu
                        | CurrentSession::InlineEmoji(_)
                        | CurrentSession::SettingsMenu
                )
            {
                let filter = state.input_buffer.trim_start_matches('/').to_lowercase();
                if !filter.is_empty() {
                    let matching: Vec<String> = interface::COMMANDS
                        .iter()
                        .filter(|cmd| cmd.trim_start_matches('/').starts_with(&filter))
                        .map(|s| s.to_string())
                        .collect();
                    if !matching.is_empty() {
                        state.start_autocomplete(AutocompleteType::Approve, matching, filter);
                    }
                }
            }

            // Only send typing notification in PrivateChat
            if let CurrentSession::PrivateChat(ref alias) = state.session {
                if state.input_buffer.len() == 1 {
                    if let Ok(Some(peer)) = db.get_peer_by_alias(alias) {
                        let msg = WireMessage::Typing {
                            from: my_handle.to_string(),
                            to_node_id: peer.node_id,
                        };
                        if let Ok(payload) = postcard::to_stdvec(&msg) {
                            let _ = sender.broadcast(Bytes::from(payload)).await;
                        }
                    }
                }
            }
        }

        // Left/Right arrows - ONLY for text cursor navigation (not sidebar, not autocomplete)
        KeyCode::Left => {
            // Auto-focus textbox when in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            if !state.input_buffer.is_empty() {
                state.move_cursor_left();
            }
        }
        KeyCode::Right => {
            // Auto-focus textbox when in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            if !state.input_buffer.is_empty() {
                state.move_cursor_right();
            }
        }
        KeyCode::Home => {
            // Auto-focus textbox when in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            if !state.input_buffer.is_empty() {
                state.move_cursor_to_start();
            }
        }
        KeyCode::End => {
            // Auto-focus textbox when in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            if !state.input_buffer.is_empty() {
                state.move_cursor_to_end();
            }
        }
        KeyCode::Backspace => {
            // Auto-focus textbox when in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            if matches!(state.session, CurrentSession::Autocomplete(_)) {
                state.close_autocomplete();
            }
            state.delete_char();
        }
        KeyCode::Delete => {
            // Auto-focus textbox when in a chat
            if matches!(
                state.session,
                CurrentSession::PrivateChat(_) | CurrentSession::GroupChat(_)
            ) {
                state.focus = FocusArea::Textbox;
            }
            if !state.input_buffer.is_empty() {
                state.delete_forward();
            }
        }

        // Up/Down - sidebar navigation OR autocomplete navigation
        KeyCode::Up => {
            if matches!(state.session, CurrentSession::Autocomplete(_)) {
                state.autocomplete_move_up();
            } else {
                if state.selected_peer > 0 {
                    state.selected_peer -= 1;
                }
            }
        }
        KeyCode::Down => {
            if matches!(state.session, CurrentSession::Autocomplete(_)) {
                state.autocomplete_move_down();
            } else {
                let total =
                    1 + state.peers.len() + state.groups.len() + state.pending_requests.len();
                if state.selected_peer + 1 < total {
                    state.selected_peer += 1;
                }
            }
        }

        _ => {}
    }

    Ok(())
}

// ─── Mid-text trigger detection ─────────────────────────────

fn check_emoji_triggers(state: &mut AppState, db: &Arc<SkyDb>) {
    let buf = state.input_buffer.clone();
    if let Some(slash_pos) = buf.rfind('/') {
        let after = &buf[slash_pos + 1..];
        if after.is_empty() || after.contains(' ') {
            return;
        }
        if slash_pos > 0 && !buf[..slash_pos].ends_with(' ') {
            return;
        }

        if after == "emoji" {
            state.input_buffer = buf[..slash_pos].to_string();
            state.cursor_pos = state.input_buffer.len();
            state.open_overlay(CurrentSession::EmojiMenu);
            state.emoji_category_idx = 0;
            state.emoji_entry_idx = 0;
            state.emoji_pane = EmojiPane::Categories;
            return;
        }
        if after == "settings" {
            state.input_buffer = buf[..slash_pos].to_string();
            state.cursor_pos = state.input_buffer.len();
            state.open_overlay(CurrentSession::SettingsMenu);
            return;
        }
        if interface::emojis::CATEGORIES
            .iter()
            .any(|c| c.name == after)
        {
            let cat = after.to_string();
            state.inline_emoji_idx = 0;
            state.open_overlay(CurrentSession::InlineEmoji(cat));
            return;
        }

        // Autocomplete triggers
        if after == "approve"
            || after == "deny"
            || after == "remove"
            || after == "block"
            || after == "unblock"
        {
            // Close the autocomplete if it's already open for this command
            if let CurrentSession::Autocomplete(_) = state.session {
                return;
            }

            // Get items based on command type
            let items: Vec<String> = match after {
                "approve" | "deny" => {
                    // Show pending requests
                    if let Ok(reqs) = db.get_all_requests() {
                        reqs.iter().map(|(h, _)| h.clone()).collect()
                    } else {
                        vec![]
                    }
                }
                "remove" | "block" | "unblock" => {
                    // Show approved peers
                    if let Ok(peers) = db.get_all_peers() {
                        peers
                            .iter()
                            .filter(|p| p.approved)
                            .map(|p| p.alias.clone())
                            .collect()
                    } else {
                        vec![]
                    }
                }
                _ => vec![],
            };

            if !items.is_empty() {
                let ac_type = match after {
                    "approve" => AutocompleteType::Approve,
                    "deny" => AutocompleteType::Deny,
                    "remove" => AutocompleteType::Remove,
                    "block" => AutocompleteType::Block,
                    "unblock" => AutocompleteType::Unblock,
                    _ => AutocompleteType::Approve,
                };
                state.start_autocomplete(ac_type, items, String::new());
            }
        }
    }
}

fn go_home(state: &mut AppState, db: &Arc<SkyDb>) -> Result<()> {
    // Always go to Home from normal mode (not from menus)
    state.session = CurrentSession::Home;
    state.background_session = None;
    state.scroll_offset = 0;
    state.messages.clear();
    state.prev_session = None;
    state.active_dm_target = None;
    state.focus = FocusArea::Sidebar;
    state.sidebar_category = SidebarCategory::Home;
    refresh_all(db, state)?;
    Ok(())
}

fn resolve_alias_for_node(db: &Arc<SkyDb>, peer_node_id: &str, fallback_alias: &str) -> String {
    db.get_peer_by_node_id(peer_node_id)
        .ok()
        .flatten()
        .map(|p| p.alias)
        .unwrap_or_else(|| fallback_alias.to_lowercase())
}

fn open_private_chat(state: &mut AppState, db: &Arc<SkyDb>, alias: &str) -> Result<()> {
    state.session = CurrentSession::PrivateChat(alias.to_string());
    state.active_dm_target = Some(alias.to_string());
    state.unread_counts.remove(alias);
    state.messages.clear();
    state.scroll_offset = 0;
    state.focus = FocusArea::Textbox;

    if let Some(peer) = db.get_peer_by_alias(alias)? {
        let _ = db.mark_messages_read(&peer.node_id);
        let mut msgs = db.get_messages_for_peer(&peer.node_id, 100)?;
        msgs.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        state.messages = msgs
            .into_iter()
            .map(|m| ChatLine {
                from: m.from,
                text: m.text,
                timestamp: m.timestamp,
                inbound: m.inbound,
            })
            .collect();
    }

    Ok(())
}

// ─── Slash Commands ─────────────────────────────────────────

async fn handle_command(
    state: &mut AppState,
    input: &str,
    db: &Arc<SkyDb>,
    sender: &iroh_gossip::net::GossipSender,
    my_handle: &str,
    endpoint: &Endpoint,
    gossip: &Gossip,
    topic_id: TopicId,
) -> Result<()> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    let on_home = matches!(state.session, CurrentSession::Home);

    // Helper: output to either home_log or chat messages
    macro_rules! output {
        ($msg:expr) => {
            if on_home {
                state.home_sys_msg($msg);
            } else {
                sys_msg(state, $msg);
            }
        };
    }

    match parts.first().copied() {
        Some("/emoji") => {
            state.open_overlay(CurrentSession::EmojiMenu);
            state.emoji_category_idx = 0;
            state.emoji_entry_idx = 0;
            state.emoji_pane = EmojiPane::Categories;
        }
        Some("/settings") => {
            state.open_overlay(CurrentSession::SettingsMenu);
        }
        Some("/home") | Some("/exit") => {
            go_home(state, db)?;
        }

        Some("/add") => {
            if let Some(node_id_str) = parts.get(1) {
                output!(&format!(
                    "Sending knock to {}...",
                    &node_id_str[..8.min(node_id_str.len())]
                ));
                state.set_log(&format!(
                    "[ KNOCK → {} ]",
                    &node_id_str[..8.min(node_id_str.len())]
                ));

                // Parse node ID and connect
                match node_id_str.parse::<iroh::NodeId>() {
                    Ok(target_node_id) => {
                        let conn_result = endpoint.connect(target_node_id, skyauth::ALPN).await;
                        match conn_result {
                            Ok(conn) => {
                                let (mut send, mut recv) = conn.open_bi().await?;
                                let knock = AuthRequest::Knock {
                                    sender_handle: my_handle.to_string(),
                                };
                                let knock_bytes = postcard::to_stdvec(&knock)?;
                                send.write_all(&knock_bytes).await?;
                                send.finish()?;

                                // Read response (with timeout-ish read)
                                match recv.read_to_end(65536).await {
                                    Ok(resp_bytes) => {
                                        if let Ok(AuthRequest::Response { approved }) =
                                            postcard::from_bytes(&resp_bytes)
                                        {
                                            if approved {
                                                db.save_peer(PeerEntry {
                                                    alias: node_id_str[..8].to_string(),
                                                    node_id: node_id_str.to_string(),
                                                    approved: true,
                                                    last_seen: now_ts(),
                                                })?;
                                                let _ = db.remove_sent_request(&node_id_str[..8]);
                                                let _ = db.save_request_event(
                                                    "approved",
                                                    &node_id_str[..8],
                                                    node_id_str,
                                                );
                                                refresh_all(db, state)?;
                                                output!(&format!(
                                                    "✓ Connected! Peer auto-approved (o´▽`o)"
                                                ));
                                            } else {
                                                output!("✗ Knock denied by remote peer.");
                                            }
                                        } else {
                                            // No structured response — knock is pending
                                            let short =
                                                node_id_str[..8.min(node_id_str.len())].to_string();
                                            let _ = db.save_sent_request(&short, node_id_str);
                                            let _ =
                                                db.save_request_event("sent", &short, node_id_str);
                                            output!("Knock sent — waiting for remote approval...");
                                        }
                                    }
                                    Err(_) => {
                                        let short =
                                            node_id_str[..8.min(node_id_str.len())].to_string();
                                        let _ = db.save_sent_request(&short, node_id_str);
                                        let _ = db.save_request_event("sent", &short, node_id_str);
                                        output!("Knock sent — remote hasn't responded yet.");
                                    }
                                }
                            }
                            Err(e) => {
                                output!(&format!("Connection failed: {}", e));
                            }
                        }
                    }
                    Err(_) => {
                        output!("Invalid node ID format. Copy the full ID from the other user.");
                    }
                }
            } else {
                output!("Usage: /add <node_id>");
            }
        }

        Some("/help") => {
            output!("─── Commands ───");
            output!("/add <nodeid>      — send friend request");
            output!("/requests          — open requests panel");
            output!("/approve <alias>   — approve request");
            output!("/deny <alias>      — deny request");
            output!("/handle <name>     — change your username");
            output!("/whoami            — your identity info");
            output!("/refresh           — reload everything");
            output!("/block /unblock /blocklist");
            output!("/group create|add|accept|decline|invites");
            output!("/group remove|delete|list");
            output!("/emoji /settings /home /exit /quit");
        }
        Some("/handle") => {
            if let Some(new_handle) = parts.get(1) {
                match SkyDb::validate_handle(new_handle) {
                    Ok(_) => {
                        db.set_handle(new_handle)?;
                        state.my_handle = new_handle.to_lowercase();
                        output!(&format!(
                            "Username changed to: @{}",
                            new_handle.to_lowercase()
                        ));
                    }
                    Err(e) => {
                        output!(&format!(
                            "Invalid username: {}. Format: name#xxxx (4 chars)",
                            e
                        ));
                    }
                }
            } else {
                output!("Usage: /handle <username> (e.g., /handle john#abcd)");
            }
        }
        Some("/peers") | Some("/refresh") => {
            refresh_all(db, state)?;
            if let Ok(re) = db.get_recent_emojis() {
                state.recent_emojis = re;
            }
            if let Ok(evts) = db.get_request_events() {
                state.request_events = evts;
            }
            output!(&format!(
                "Refreshed: {} peers, {} groups.",
                state.peers.len(),
                state.groups.len()
            ));
        }
        Some("/whoami") => {
            let nid = state.my_node_id.clone();
            let handle = state.my_handle.clone();
            let short_nid = if nid.len() > 32 {
                format!("{}...{}", &nid[..16], &nid[nid.len() - 8..])
            } else {
                nid.clone()
            };
            let sp = state.stat_peers;
            let sm = state.stat_messages;
            let sg = state.stat_groups;
            let tn = THEMES[state.theme_idx].name;
            output!(&format!("Handle:  @{}", handle));
            output!(&format!("Node ID: {}", short_nid));
            output!(&format!("Full ID: {}", nid));
            output!(&format!("Peers: {}  Msgs: {}  Groups: {}", sp, sm, sg));
            output!(&format!("Theme: {}", tn));
        }
        Some("/requests") => {
            // Load events and open submenu
            if let Ok(evts) = db.get_request_events() {
                state.request_events = evts;
            }
            state.request_scroll = 0;
            state.open_overlay(CurrentSession::RequestsMenu);
        }
        Some("/approve") => {
            if let Some(handle) = parts.get(1) {
                let reqs = db.get_all_requests()?;
                let handle_lower = handle.to_lowercase();
                if let Some((matched_alias, nid)) =
                    reqs.iter().find(|(h, _)| h.to_lowercase() == handle_lower)
                {
                    let nid_clone = nid.clone();
                    let approved_alias = matched_alias.to_lowercase();
                    db.save_peer(PeerEntry {
                        alias: approved_alias.clone(),
                        node_id: nid_clone.clone(),
                        approved: true,
                        last_seen: now_ts(),
                    })?;
                    db.remove_request(&approved_alias)?;
                    let _ = db.remove_sent_request(&approved_alias);
                    let _ = db.save_request_event("approved", &approved_alias, &nid_clone);
                    refresh_all(db, state)?;

                    // Re-join gossip with the new peer so messaging works
                    if let Ok(peer_nid) = nid_clone.parse::<iroh::NodeId>() {
                        let _ = gossip
                            .join_with_opts(topic_id, JoinOptions::with_bootstrap(vec![peer_nid]));

                        // Callback handshake so requester auto-adds us immediately.
                        let mut callback_ok = false;
                        if let Ok(conn) = endpoint.connect(peer_nid, skyauth::ALPN).await {
                            if let Ok((mut send, mut recv)) = conn.open_bi().await {
                                let approve = AuthRequest::Approve {
                                    sender_handle: my_handle.to_string(),
                                };
                                if let Ok(approve_bytes) = postcard::to_stdvec(&approve) {
                                    if send.write_all(&approve_bytes).await.is_ok()
                                        && send.finish().is_ok()
                                    {
                                        if let Ok(resp_bytes) = recv.read_to_end(65536).await {
                                            if let Ok(AuthRequest::Response { approved }) =
                                                postcard::from_bytes(&resp_bytes)
                                            {
                                                callback_ok = approved;
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if callback_ok {
                            output!(&format!(
                                "@{} approved — both peers are now synced (o´▽`o)",
                                approved_alias
                            ));
                        } else {
                            output!(&format!(
                                "@{} approved locally. Remote sync will complete on next reconnect.",
                                approved_alias
                            ));
                        }
                    } else {
                        output!(&format!(
                            "@{} approved, but node id is invalid: {}",
                            approved_alias, nid_clone
                        ));
                    }
                } else {
                    output!(&format!("No request from @{}", handle));
                }
            }
        }
        Some("/deny") => {
            if let Some(h) = parts.get(1) {
                db.remove_request(h)?;
                refresh_all(db, state)?;
                output!(&format!("@{} denied", h));
            }
        }
        Some("/remove") => {
            if let Some(alias) = parts.get(1) {
                let clean = parts.get(2).map(|s| *s == "-clean").unwrap_or(false);
                if clean {
                    let c = db.remove_peer_clean(alias)?;
                    output!(&format!("@{} wiped ({} msgs)", alias, c));
                } else {
                    db.remove_peer(alias)?;
                    output!(&format!("@{} removed", alias));
                }
                refresh_all(db, state)?;
            }
        }
        Some("/block") => {
            if let Some(alias) = parts.get(1) {
                if let Ok(Some(peer)) = db.get_peer_by_alias(alias) {
                    db.block_peer(alias, &peer.node_id)?;
                    output!(&format!("@{} blocked (￣ヘ￣)", alias));
                    state.set_log(&format!("[ BLOCKED: @{} ]", alias));
                } else {
                    output!(&format!("Unknown peer @{}", alias));
                }
            }
        }
        Some("/unblock") => {
            if let Some(alias) = parts.get(1) {
                db.unblock_peer(alias)?;
                output!(&format!("@{} unblocked", alias));
            }
        }
        Some("/blocklist") => {
            let list = db.get_blocklist()?;
            if list.is_empty() {
                output!("Blocklist empty.");
            } else {
                for (alias, _) in &list {
                    output!(&format!("🚫 @{}", alias));
                }
            }
        }
        Some("/group") => {
            match parts.get(1).copied() {
                Some("create") => {
                    if let Some(n) = parts.get(2) {
                        db.create_group(n)?;
                        // Creator is auto-added as member
                        db.add_to_group(n, my_handle)?;
                        refresh_all(db, state)?;
                        output!(&format!("#{} created (you are a member)", n));
                    }
                }
                Some("add") => {
                    if let (Some(n), Some(a)) = (parts.get(2), parts.get(3)) {
                        // N-way sync: create invite, don't add directly
                        let members = db.get_group_members(n)?;
                        if members.is_none() {
                            output!(&format!(
                                "Group #{} doesn't exist. /group create {} first",
                                n, n
                            ));
                        } else if db.get_peer_by_alias(a)?.is_none() {
                            output!(&format!("Unknown peer @{}. Add them first with /add", a));
                        } else {
                            db.save_group_invite(n, a, my_handle)?;
                            output!(&format!(
                                "✉ Invite sent: @{} → #{} (awaiting acceptance)",
                                a, n
                            ));
                        }
                    } else {
                        output!("/group add <group> <alias>");
                    }
                }
                Some("accept") => {
                    if let Some(n) = parts.get(2) {
                        let invites = db.get_invites_for(my_handle)?;
                        if invites.iter().any(|(g, _)| g == *n) {
                            db.accept_group_invite(n, my_handle)?;
                            refresh_all(db, state)?;
                            output!(&format!("✓ Joined #{} (o´▽`o)", n));
                        } else {
                            output!(&format!("No invite for #{}", n));
                        }
                    }
                }
                Some("decline") => {
                    if let Some(n) = parts.get(2) {
                        db.remove_group_invite(n, my_handle)?;
                        output!(&format!("Declined invite to #{}", n));
                    }
                }
                Some("invites") => {
                    let invites = db.get_invites_for(my_handle)?;
                    if invites.is_empty() {
                        output!("No pending group invites.");
                    } else {
                        for (group, inviter) in &invites {
                            output!(&format!("  ♬ #{} invited by @{}", group, inviter));
                        }
                    }
                }
                Some("remove") => {
                    if let (Some(n), Some(a)) = (parts.get(2), parts.get(3)) {
                        db.remove_from_group(n, a)?;
                        refresh_all(db, state)?;
                        output!(&format!("@{} removed from #{}", a, n));
                    }
                }
                Some("delete") => {
                    if let Some(n) = parts.get(2) {
                        db.delete_group(n)?;
                        refresh_all(db, state)?;
                        output!(&format!("#{} deleted", n));
                    }
                }
                Some("list") => {
                    let g = db.get_all_groups()?;
                    if g.is_empty() {
                        output!("No groups.");
                    } else {
                        for (n, m) in &g {
                            output!(&format!("#{} [{}]: {}", n, m.len(), m.join(", ")));
                        }
                    }
                }
                _ => output!("/group create|add|accept|decline|invites|remove|delete|list"),
            }
        }

        // Search messages in current DM or group
        Some("/search") => {
            let query = parts.get(1).map(|s| *s).unwrap_or("");
            if query.is_empty() {
                output!("Usage: /search <query>");
            } else {
                // Search in current session
                match &state.session {
                    CurrentSession::PrivateChat(alias) => {
                        if let Ok(Some(peer)) = db.get_peer_by_alias(alias) {
                            if let Ok(msgs) = db.get_messages_for_peer(&peer.node_id, 500) {
                                let found: Vec<_> = msgs
                                    .iter()
                                    .filter(|m| {
                                        m.text.to_lowercase().contains(&query.to_lowercase())
                                    })
                                    .collect();
                                if found.is_empty() {
                                    output!(&format!("No messages containing '{}'", query));
                                } else {
                                    output!(&format!("Found {} messages:", found.len()));
                                    for m in found.iter().take(10) {
                                        let marker = if m.inbound { "<" } else { ">" };
                                        output!(&format!("{} {}: {}", marker, m.from, m.text));
                                    }
                                    if found.len() > 10 {
                                        output!(&format!("... and {} more", found.len() - 10));
                                    }
                                }
                            }
                        }
                    }
                    CurrentSession::GroupChat(group_name) => {
                        // TODO: implement group message search
                        output!(&format!("Searching in group #{} (coming soon)", group_name));
                    }
                    _ => {
                        // Search all messages
                        if let Ok(msgs) = db.get_all_messages(500) {
                            let found: Vec<_> = msgs
                                .iter()
                                .filter(|m| m.text.to_lowercase().contains(&query.to_lowercase()))
                                .collect();
                            if found.is_empty() {
                                output!(&format!("No messages containing '{}'", query));
                            } else {
                                output!(&format!("Found {} messages:", found.len()));
                                for m in found.iter().take(10) {
                                    let marker = if m.inbound { "<" } else { ">" };
                                    output!(&format!("{} {}: {}", marker, m.from, m.text));
                                }
                            }
                        }
                    }
                }
            }
        }

        Some("/quit") => {
            state.should_quit = true;
        }

        // Group-specific commands (only work inside a group chat)
        Some("/members") | Some("/member") => {
            if let CurrentSession::GroupChat(ref group_name) = state.session {
                if let Some(group) = state.groups.iter().find(|g| g.name == *group_name) {
                    output!(&format!(
                        "Members of #{}: {}",
                        group_name,
                        group.members.join(", ")
                    ));
                } else {
                    output!(&format!("Group #{} not found", group_name));
                }
            } else {
                output!("This command only works inside a group chat. Use /group create first.");
            }
        }
        Some("/add-member") | Some("/invite") => {
            if let CurrentSession::GroupChat(ref group_name) = state.session {
                if let Some(alias) = parts.get(1) {
                    if db.get_peer_by_alias(alias)?.is_none() {
                        output!(&format!(
                            "Unknown peer @{}. Add them first with /add",
                            alias
                        ));
                    } else {
                        db.save_group_invite(group_name, alias, my_handle)?;
                        output!(&format!(
                            "✉ Invite sent: @{} → #{} (awaiting acceptance)",
                            alias, group_name
                        ));
                    }
                } else {
                    output!("/add-member <alias>");
                }
            } else {
                output!("This command only works inside a group chat.");
            }
        }
        Some("/remove-member") | Some("/kick") => {
            if let CurrentSession::GroupChat(ref group_name) = state.session {
                if let Some(alias) = parts.get(1) {
                    let gn = group_name.clone();
                    db.remove_from_group(&gn, alias)?;
                    refresh_all(db, state)?;
                    output!(&format!("@{} removed from #{}", alias, gn));
                } else {
                    output!("/remove-member <alias>");
                }
            } else {
                output!("This command only works inside a group chat.");
            }
        }
        Some("/admin") => {
            if let CurrentSession::GroupChat(ref group_name) = state.session {
                if let Some(alias) = parts.get(1) {
                    // For now, just acknowledge - in future could track admins
                    output!(&format!(
                        "@{} is now an admin of #{} (feature coming soon)",
                        alias, group_name
                    ));
                } else {
                    output!("/admin <alias>");
                }
            } else {
                output!("This command only works inside a group chat.");
            }
        }
        Some("/leave") => {
            if let CurrentSession::GroupChat(ref group_name) = state.session {
                let gn = group_name.clone();
                db.remove_from_group(&gn, my_handle)?;
                refresh_all(db, state)?;
                go_home(state, db)?;
                output!(&format!("Left #{}", gn));
            } else {
                output!("This command only works inside a group chat.");
            }
        }
        Some(cmd) => {
            let name = &cmd[1..];
            if let Some(emoji) = interface::emojis::get_random_from_category(name) {
                let _ = db.save_recent_emoji(emoji);
                if let Ok(re) = db.get_recent_emojis() {
                    state.recent_emojis = re;
                }
                if on_home {
                    state.home_sys_msg(&format!("Emoji: {}", emoji));
                } else if let CurrentSession::PrivateChat(ref alias) = state.session {
                    if let Some(peer) = db.get_peer_by_alias(alias)? {
                        let ts = now_ts();
                        let msg = WireMessage::DirectMessage {
                            from: my_handle.to_string(),
                            to_node_id: peer.node_id.clone(),
                            text: emoji.to_string(),
                            timestamp: ts,
                        };
                        sender
                            .broadcast(Bytes::from(postcard::to_stdvec(&msg)?))
                            .await?;
                        let _ = db.save_message(
                            &peer.node_id,
                            &MessageEntry {
                                from: my_handle.to_string(),
                                to: alias.clone(),
                                text: emoji.to_string(),
                                timestamp: ts,
                                inbound: false,
                                unread: false,
                            },
                        );
                        state.add_message(ChatLine {
                            from: my_handle.to_string(),
                            text: emoji.to_string(),
                            timestamp: ts,
                            inbound: false,
                        });
                    } else {
                        output!("Unable to send emoji: peer not found locally.");
                    }
                } else {
                    let payload = format!("{}:{}", my_handle, emoji);
                    sender.broadcast(Bytes::from(payload.into_bytes())).await?;
                    state.add_message(ChatLine {
                        from: my_handle.to_string(),
                        text: emoji.to_string(),
                        timestamp: now_ts(),
                        inbound: false,
                    });
                }
            } else {
                output!(&format!("Unknown: {} (/help)", cmd));
            }
        }
        _ => {}
    }
    Ok(())
}

fn sys_msg(state: &mut AppState, text: &str) {
    state.add_message(ChatLine {
        from: "sys".into(),
        text: text.to_string(),
        timestamp: now_ts(),
        inbound: true,
    });
}

fn refresh_all(db: &Arc<SkyDb>, state: &mut AppState) -> Result<()> {
    let peers = db.get_recent_peers()?;
    state.peers = peers
        .into_iter()
        .map(|(p, ts)| PeerStatus {
            alias: p.alias,
            node_id: p.node_id,
            online: p.approved,
            last_interaction: ts,
        })
        .collect();
    let groups = db.get_all_groups()?;
    state.groups = groups
        .into_iter()
        .map(|(n, m)| GroupInfo {
            name: n,
            members: m,
        })
        .collect();
    let reqs = db.get_all_requests()?;
    state.pending_requests = reqs
        .into_iter()
        .map(|(h, nid)| {
            let s = if nid.len() > 8 {
                nid[..8].to_string()
            } else {
                nid
            };
            (h, s)
        })
        .collect();
    if let Ok((p, m, g)) = db.get_stats() {
        state.stat_peers = p;
        state.stat_messages = m;
        state.stat_groups = g;
    }
    // Load unread counts
    if let Ok(unread) = db.get_all_unread_counts() {
        state.unread_counts = unread;
    }
    Ok(())
}
