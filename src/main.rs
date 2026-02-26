use anyhow::Result;
use bytes::Bytes;
use crossterm::{
    event::{self, Event as CEvent, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures_lite::StreamExt;
use iroh::Endpoint;
use iroh::protocol::Router;
use iroh_gossip::net::{Event, Gossip, GossipEvent, JoinOptions};
use iroh_gossip::proto::TopicId;
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::stdout;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod identity;
mod interface;
mod skyauth;
mod utils;

use crate::identity::{MessageEntry, PeerEntry, SkyDb};
use crate::interface::{AppState, ChatLine, CurrentSession, EmojiPane, GroupInfo, PeerStatus, THEMES};
use crate::skyauth::{Skyauth, AuthRequest};

fn now_ts() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

#[tokio::main]
async fn main() -> Result<()> {
    let db = Arc::new(SkyDb::init("skydb.redb")?);
    let secret_key = db.get_or_create_secret_key()?;
    let my_handle = match db.get_handle()? {
        Some(h) => h,
        None => {
            let hostname = whoami::fallible::hostname().unwrap_or_else(|_| "anon".into());
            let handle = format!("{}#sky", hostname);
            db.set_handle(&handle)?;
            handle
        }
    };

    let endpoint = Endpoint::builder().secret_key(secret_key).discovery_n0().bind().await?;
    let node_id = endpoint.node_id();
    let gossip = Gossip::from_endpoint(endpoint.clone(), Default::default(), &Default::default());
    let auth_handler = Arc::new(Skyauth { my_handle: my_handle.clone(), db: db.clone() });

    let router = Router::builder(endpoint.clone())
        .accept(skyauth::ALPN, auth_handler)
        .accept(iroh_gossip::ALPN, Arc::new(gossip.clone()))
        .spawn().await?;

    let topic_id = TopicId::from_bytes([0u8; 32]);

    // Bootstrap gossip with all approved peer NodeIds
    let approved = db.get_all_peers()?;
    let bootstrap_nodes: Vec<iroh::NodeId> = approved.iter()
        .filter(|p| p.approved)
        .filter_map(|p| p.node_id.parse().ok())
        .collect();

    let topic = gossip.join_with_opts(
        topic_id,
        JoinOptions::with_bootstrap(bootstrap_nodes),
    );
    let (sender, mut receiver) = topic.split();

    // TUI
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let mut state = AppState::new(my_handle.clone(), node_id.to_string());
    refresh_all(&db, &mut state)?;
    // Load recent emojis
    if let Ok(re) = db.get_recent_emojis() { state.recent_emojis = re; }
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
        if state.should_quit { break; }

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
                    let text = String::from_utf8_lossy(&msg.content);
                    if let Some(colon) = text.find(':') {
                        let from = &text[..colon];
                        let body = &text[colon+1..];
                        if db.is_blocked(from).unwrap_or(false) { continue; }
                        state.add_message(ChatLine {
                            from: from.to_string(), text: body.to_string(), timestamp: now_ts(), inbound: true,
                        });
                        let _ = db.save_message(&msg.delivered_from.to_string(), &MessageEntry {
                            from: from.to_string(), to: my_handle.clone(), text: body.to_string(), timestamp: now_ts(), inbound: true,
                        });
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
            if !state.input_buffer.is_empty() && matches!(state.session, CurrentSession::PrivateChat(_)) {
                state.typing_who = Some(state.my_handle.clone());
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
    state: &mut AppState, key: KeyEvent,
    sender: &iroh_gossip::net::GossipSender,
    db: &Arc<SkyDb>, my_handle: &str,
    endpoint: &Endpoint,
    gossip: &Gossip, topic_id: TopicId,
) -> Result<()> {
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        state.should_quit = true;
        return Ok(());
    }

    // ── Inline Emoji popup ──
    if let CurrentSession::InlineEmoji(ref cat) = state.session.clone() {
        let entries = interface::emojis::CATEGORIES.iter()
            .find(|c| c.name == cat).map(|c| c.entries).unwrap_or(&[]);
        match key.code {
            KeyCode::Up => state.inline_emoji_idx = state.inline_emoji_idx.saturating_sub(1),
            KeyCode::Down => { if state.inline_emoji_idx + 1 < entries.len() { state.inline_emoji_idx += 1; } }
            KeyCode::Enter => {
                if let Some(emoji) = entries.get(state.inline_emoji_idx) {
                    state.replace_inline_trigger(emoji);
                    let _ = db.save_recent_emoji(emoji);
                }
                state.session = state.prev_session.take().unwrap_or(CurrentSession::Home);
            }
            KeyCode::Esc => { state.session = state.prev_session.take().unwrap_or(CurrentSession::Home); }
            _ => {}
        }
        return Ok(());
    }

    // ── Settings Menu ──
    if state.session == CurrentSession::SettingsMenu {
        match key.code {
            KeyCode::Up => { if state.theme_idx > 0 { state.theme_idx -= 1; } }
            KeyCode::Down => { if state.theme_idx + 1 < THEMES.len() { state.theme_idx += 1; } }
            KeyCode::Enter => {
                state.set_log(&format!("[ THEME: {} ]", THEMES[state.theme_idx].name));
                state.home_sys_msg(&format!("Theme set to: {}", THEMES[state.theme_idx].name));
                state.session = state.prev_session.take().unwrap_or(CurrentSession::Home);
            }
            KeyCode::Esc => { state.session = state.prev_session.take().unwrap_or(CurrentSession::Home); }
            _ => {}
        }
        return Ok(());
    }

    // ── Requests Menu ──
    if state.session == CurrentSession::RequestsMenu {
        match key.code {
            KeyCode::Up => { state.request_scroll = state.request_scroll.saturating_sub(1); }
            KeyCode::Down => {
                if state.request_scroll + 1 < state.request_events.len() {
                    state.request_scroll += 1;
                }
            }
            KeyCode::Esc => { state.session = state.prev_session.take().unwrap_or(CurrentSession::Home); }
            _ => {}
        }
        return Ok(());
    }

    // ── Full Emoji Menu ──
    if state.session == CurrentSession::EmojiMenu {
        let total_cats = interface::emojis::category_count() + 1; // +1 for "Recent"
        match key.code {
            KeyCode::Esc => { state.session = state.prev_session.take().unwrap_or(CurrentSession::Home); }
            KeyCode::Left => { state.emoji_pane = EmojiPane::Categories; }
            KeyCode::Right => { state.emoji_pane = EmojiPane::Entries; state.emoji_entry_idx = 0; }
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
                        let max = if state.emoji_category_idx >= interface::emojis::CATEGORIES.len() {
                            state.recent_emojis.len()
                        } else {
                            interface::emojis::CATEGORIES.get(state.emoji_category_idx).map(|c| c.entries.len()).unwrap_or(0)
                        };
                        if state.emoji_entry_idx + 1 < max {
                            state.emoji_entry_idx += 1;
                        }
                    }
                }
            }
            KeyCode::Enter => {
                if state.emoji_pane == EmojiPane::Entries {
                    let emoji_str = if state.emoji_category_idx >= interface::emojis::CATEGORIES.len() {
                        // Recent
                        state.recent_emojis.get(state.emoji_entry_idx).cloned()
                    } else {
                        interface::emojis::CATEGORIES.get(state.emoji_category_idx)
                            .and_then(|c| c.entries.get(state.emoji_entry_idx))
                            .map(|e| e.to_string())
                    };
                    if let Some(emoji) = emoji_str {
                        state.input_buffer.push_str(&emoji);
                        state.cursor_pos = state.input_buffer.len();
                        let _ = db.save_recent_emoji(&emoji);
                    }
                    state.session = state.prev_session.take().unwrap_or(CurrentSession::Home);
                    // Refresh recent
                    if let Ok(re) = db.get_recent_emojis() { state.recent_emojis = re; }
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
        KeyCode::Up => state.select_prev_peer(),
        KeyCode::Down => state.select_next_peer(),
        KeyCode::PageUp => state.scroll_up(),
        KeyCode::PageDown => state.scroll_down(),
        KeyCode::Esc => { go_home(state, db)?; }
        KeyCode::Tab => state.select_next_peer(),
        KeyCode::BackTab => state.sidebar_on_groups = !state.sidebar_on_groups,
        KeyCode::Backspace => state.delete_char(),

        KeyCode::Enter => {
            if state.input_buffer.is_empty() {
                if matches!(state.session, CurrentSession::Home) {
                    open_selected_peer_chat(state, db)?;
                }
                return Ok(());
            }

            let input = state.take_input();

            // Slash commands work from anywhere
            if input.starts_with('/') {
                handle_command(state, &input, db, sender, my_handle, endpoint, gossip, topic_id).await?;
                return Ok(());
            }

            // On Home, non-slash text has no send target; show in home log
            if matches!(state.session, CurrentSession::Home) {
                state.home_sys_msg(&format!("(text not sent — open a chat first) \"{}\"", input));
                return Ok(());
            }

            // Send message in PrivateChat
            let payload = format!("{}:{}", my_handle, input);
            sender.broadcast(Bytes::from(payload.into_bytes())).await?;

            let (to, peer_nid) = match &state.session {
                CurrentSession::PrivateChat(alias) => {
                    let nid = db.get_peer_by_alias(alias)?.map(|p| p.node_id).unwrap_or("unknown".into());
                    (alias.clone(), nid)
                }
                _ => ("home".into(), "home".into()),
            };
            let _ = db.save_message(&peer_nid, &MessageEntry {
                from: my_handle.to_string(), to, text: input.clone(), timestamp: now_ts(), inbound: false,
            });
            state.add_message(ChatLine {
                from: my_handle.to_string(), text: input, timestamp: now_ts(), inbound: false,
            });
        }

        KeyCode::Char(c) => {
            state.insert_char(c);
            check_emoji_triggers(state);
        }
        _ => {}
    }
    Ok(())
}

// ─── Mid-text trigger detection ─────────────────────────────

fn check_emoji_triggers(state: &mut AppState) {
    let buf = &state.input_buffer;
    if let Some(slash_pos) = buf.rfind('/') {
        let after = &buf[slash_pos + 1..];
        if after.is_empty() || after.contains(' ') { return; }
        if slash_pos > 0 && !buf[..slash_pos].ends_with(' ') { return; }

        if after == "emoji" {
            state.input_buffer = buf[..slash_pos].to_string();
            state.cursor_pos = state.input_buffer.len();
            state.prev_session = Some(state.session.clone());
            state.session = CurrentSession::EmojiMenu;
            state.emoji_category_idx = 0;
            state.emoji_entry_idx = 0;
            state.emoji_pane = EmojiPane::Categories;
            return;
        }
        if after == "settings" {
            state.input_buffer = buf[..slash_pos].to_string();
            state.cursor_pos = state.input_buffer.len();
            state.prev_session = Some(state.session.clone());
            state.session = CurrentSession::SettingsMenu;
            return;
        }
        if interface::emojis::CATEGORIES.iter().any(|c| c.name == after) {
            let cat = after.to_string();
            state.inline_emoji_idx = 0;
            state.prev_session = Some(state.session.clone());
            state.session = CurrentSession::InlineEmoji(cat);
        }
    }
}

fn go_home(state: &mut AppState, db: &Arc<SkyDb>) -> Result<()> {
    state.session = state.prev_session.take().unwrap_or(CurrentSession::Home);
    state.scroll_offset = 0;
    state.messages.clear();
    refresh_all(db, state)?;
    Ok(())
}

fn open_selected_peer_chat(state: &mut AppState, db: &Arc<SkyDb>) -> Result<()> {
    state.enter_chat_with_selected_peer();
    if let CurrentSession::PrivateChat(ref alias) = state.session {
        state.messages.clear();
        if let Ok(Some(peer)) = db.get_peer_by_alias(alias) {
            if let Ok(msgs) = db.get_messages_for_peer(&peer.node_id, 50) {
                for m in msgs {
                    state.add_message(ChatLine {
                        from: m.from, text: m.text, timestamp: m.timestamp, inbound: m.inbound,
                    });
                }
            }
        }
    }
    Ok(())
}

// ─── Slash Commands ─────────────────────────────────────────

async fn handle_command(
    state: &mut AppState, input: &str,
    db: &Arc<SkyDb>, sender: &iroh_gossip::net::GossipSender,
    my_handle: &str, endpoint: &Endpoint,
    gossip: &Gossip, topic_id: TopicId,
) -> Result<()> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    let on_home = matches!(state.session, CurrentSession::Home);

    // Helper: output to either home_log or chat messages
    macro_rules! output {
        ($msg:expr) => {
            if on_home { state.home_sys_msg($msg); }
            else { sys_msg(state, $msg); }
        }
    }

    match parts.first().copied() {
        Some("/emoji") => {
            state.prev_session = Some(state.session.clone());
            state.session = CurrentSession::EmojiMenu;
            state.emoji_category_idx = 0;
            state.emoji_entry_idx = 0;
            state.emoji_pane = EmojiPane::Categories;
        }
        Some("/settings") => {
            state.prev_session = Some(state.session.clone());
            state.session = CurrentSession::SettingsMenu;
        }
        Some("/home") | Some("/exit") => { go_home(state, db)?; }

        Some("/add") => {
            if let Some(node_id_str) = parts.get(1) {
                output!(&format!("Sending knock to {}...", &node_id_str[..8.min(node_id_str.len())]));
                state.set_log(&format!("[ KNOCK → {} ]", &node_id_str[..8.min(node_id_str.len())]));

                // Parse node ID and connect
                match node_id_str.parse::<iroh::NodeId>() {
                    Ok(target_node_id) => {
                        let conn_result = endpoint.connect(target_node_id, skyauth::ALPN).await;
                        match conn_result {
                            Ok(conn) => {
                                let (mut send, mut recv) = conn.open_bi().await?;
                                let knock = AuthRequest::Knock { sender_handle: my_handle.to_string() };
                                let knock_bytes = postcard::to_stdvec(&knock)?;
                                send.write_all(&knock_bytes).await?;
                                send.finish()?;

                                // Read response (with timeout-ish read)
                                match recv.read_to_end(65536).await {
                                    Ok(resp_bytes) => {
                                        if let Ok(AuthRequest::Response { approved }) = postcard::from_bytes(&resp_bytes) {
                                            if approved {
                                                db.save_peer(PeerEntry {
                                                    alias: node_id_str[..8].to_string(),
                                                    node_id: node_id_str.to_string(),
                                                    approved: true,
                                                    last_seen: now_ts(),
                                                })?;
                                                let _ = db.remove_sent_request(&node_id_str[..8]);
                                                let _ = db.save_request_event("approved", &node_id_str[..8], node_id_str);
                                                refresh_all(db, state)?;
                                                output!(&format!("✓ Connected! Peer auto-approved (o´▽`o)"));
                                            } else {
                                                output!("✗ Knock denied by remote peer.");
                                            }
                                        } else {
                                            // No structured response — knock is pending
                                            let short = node_id_str[..8.min(node_id_str.len())].to_string();
                                            let _ = db.save_sent_request(&short, node_id_str);
                                            let _ = db.save_request_event("sent", &short, node_id_str);
                                            output!("Knock sent — waiting for remote approval...");
                                        }
                                    }
                                    Err(_) => {
                                        let short = node_id_str[..8.min(node_id_str.len())].to_string();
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
            output!("/whoami            — your identity info");
            output!("/refresh           — reload everything");
            output!("/block /unblock /blocklist");
            output!("/group create|add|accept|decline|invites");
            output!("/group remove|delete|list");
            output!("/emoji /settings /home /exit /quit");
        }
        Some("/peers") | Some("/refresh") => {
            refresh_all(db, state)?;
            if let Ok(re) = db.get_recent_emojis() { state.recent_emojis = re; }
            if let Ok(evts) = db.get_request_events() { state.request_events = evts; }
            output!(&format!("Refreshed: {} peers, {} groups.", state.peers.len(), state.groups.len()));
        }
        Some("/whoami") => {
            let nid = state.my_node_id.clone();
            let handle = state.my_handle.clone();
            let short_nid = if nid.len() > 32 {
                format!("{}...{}", &nid[..16], &nid[nid.len()-8..])
            } else { nid.clone() };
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
            state.prev_session = Some(state.session.clone());
            state.session = CurrentSession::RequestsMenu;
        }
        Some("/approve") => {
            if let Some(handle) = parts.get(1) {
                let reqs = db.get_all_requests()?;
                if let Some((_, nid)) = reqs.iter().find(|(h, _)| h == handle) {
                    let nid_clone = nid.clone();
                    db.save_peer(PeerEntry { alias: handle.to_string(), node_id: nid_clone.clone(), approved: true, last_seen: now_ts() })?;
                    db.remove_request(handle)?;
                    let _ = db.remove_sent_request(handle);
                    let _ = db.save_request_event("approved", handle, &nid_clone);
                    refresh_all(db, state)?;

                    // Re-join gossip with the new peer so messaging works
                    if let Ok(peer_nid) = nid_clone.parse::<iroh::NodeId>() {
                        let _ = gossip.join_with_opts(
                            topic_id,
                            JoinOptions::with_bootstrap(vec![peer_nid]),
                        );
                    }

                    output!(&format!("@{} approved — gossip connected (o´▽`o)", handle));
                } else { output!(&format!("No request from @{}", handle)); }
            }
        }
        Some("/deny") => {
            if let Some(h) = parts.get(1) { db.remove_request(h)?; refresh_all(db, state)?; output!(&format!("@{} denied", h)); }
        }
        Some("/remove") => {
            if let Some(alias) = parts.get(1) {
                let clean = parts.get(2).map(|s| *s == "-clean").unwrap_or(false);
                if clean { let c = db.remove_peer_clean(alias)?; output!(&format!("@{} wiped ({} msgs)", alias, c)); }
                else { db.remove_peer(alias)?; output!(&format!("@{} removed", alias)); }
                refresh_all(db, state)?;
            }
        }
        Some("/block") => {
            if let Some(alias) = parts.get(1) {
                if let Ok(Some(peer)) = db.get_peer_by_alias(alias) {
                    db.block_peer(alias, &peer.node_id)?;
                    output!(&format!("@{} blocked (￣ヘ￣)", alias));
                    state.set_log(&format!("[ BLOCKED: @{} ]", alias));
                } else { output!(&format!("Unknown peer @{}", alias)); }
            }
        }
        Some("/unblock") => {
            if let Some(alias) = parts.get(1) { db.unblock_peer(alias)?; output!(&format!("@{} unblocked", alias)); }
        }
        Some("/blocklist") => {
            let list = db.get_blocklist()?;
            if list.is_empty() { output!("Blocklist empty."); }
            else { for (alias, _) in &list { output!(&format!("🚫 @{}", alias)); } }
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
                            output!(&format!("Group #{} doesn't exist. /group create {} first", n, n));
                        } else if db.get_peer_by_alias(a)?.is_none() {
                            output!(&format!("Unknown peer @{}. Add them first with /add", a));
                        } else {
                            db.save_group_invite(n, a, my_handle)?;
                            output!(&format!("✉ Invite sent: @{} → #{} (awaiting acceptance)", a, n));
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
                    if g.is_empty() { output!("No groups."); }
                    else { for (n, m) in &g { output!(&format!("#{} [{}]: {}", n, m.len(), m.join(", "))); } }
                }
                _ => output!("/group create|add|accept|decline|invites|remove|delete|list"),
            }
        }
        Some("/quit") => { state.should_quit = true; }
        Some(cmd) => {
            let name = &cmd[1..];
            if let Some(emoji) = interface::emojis::get_random_from_category(name) {
                let _ = db.save_recent_emoji(emoji);
                if let Ok(re) = db.get_recent_emojis() { state.recent_emojis = re; }
                if on_home {
                    state.home_sys_msg(&format!("Emoji: {}", emoji));
                } else {
                    let payload = format!("{}:{}", my_handle, emoji);
                    sender.broadcast(Bytes::from(payload.into_bytes())).await?;
                    let _ = db.save_message("emoji", &MessageEntry { from: my_handle.to_string(), to: "chat".into(), text: emoji.to_string(), timestamp: now_ts(), inbound: false });
                    state.add_message(ChatLine { from: my_handle.to_string(), text: emoji.to_string(), timestamp: now_ts(), inbound: false });
                }
            } else { output!(&format!("Unknown: {} (/help)", cmd)); }
        }
        _ => {}
    }
    Ok(())
}

fn sys_msg(state: &mut AppState, text: &str) {
    state.add_message(ChatLine { from: "sys".into(), text: text.to_string(), timestamp: now_ts(), inbound: true });
}

fn refresh_all(db: &Arc<SkyDb>, state: &mut AppState) -> Result<()> {
    let peers = db.get_recent_peers()?;
    state.peers = peers.into_iter().map(|(p, ts)| PeerStatus {
        alias: p.alias, node_id: p.node_id, online: p.approved, last_interaction: ts,
    }).collect();
    let groups = db.get_all_groups()?;
    state.groups = groups.into_iter().map(|(n, m)| GroupInfo { name: n, members: m }).collect();
    let reqs = db.get_all_requests()?;
    state.pending_requests = reqs.into_iter().map(|(h, nid)| {
        let s = if nid.len() > 8 { nid[..8].to_string() } else { nid }; (h, s)
    }).collect();
    if let Ok((p, m, g)) = db.get_stats() {
        state.stat_peers = p; state.stat_messages = m; state.stat_groups = g;
    }
    Ok(())
}