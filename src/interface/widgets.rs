use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

use super::{
    emojis, AppState, AutocompleteType, CurrentSession, EmojiPane, FocusArea, SidebarCategory,
    Theme, THEMES,
};

const PEER_ICONS: &[&str] = &["✿ ", "♡ ", "☆ ", "✦ ", "❀ ", "♪ "];

// ─── Main Entry ─────────────────────────────────────────────

pub fn draw(f: &mut Frame, state: &AppState) {
    let t = state.theme();
    let size = f.area();
    f.render_widget(Block::default().style(Style::default().bg(t.bg)), size);

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8), // full ASCII art banner
            Constraint::Min(6),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(size);

    draw_banner(f, outer[0], state, t);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(22), Constraint::Min(20)])
        .split(outer[1]);

    draw_sidebar(f, body[0], state, t);

    // Draw the background session (what was active before opening a menu)
    // Or the current session if it's not a menu/overlay
    let session_to_draw = match &state.session {
        CurrentSession::Home => &state.session,
        CurrentSession::PrivateChat(_) => &state.session,
        CurrentSession::GroupChat(_) => &state.session,
        _ => state
            .background_session
            .as_ref()
            .unwrap_or(&CurrentSession::Home),
    };
    match session_to_draw {
        CurrentSession::Home => draw_home(f, body[1], state, t),
        CurrentSession::PrivateChat(_) => draw_chat(f, body[1], state, t),
        CurrentSession::GroupChat(name) => draw_group_chat(f, body[1], state, t, name),
        _ => draw_home(f, body[1], state, t),
    }

    draw_input_row(f, outer[2], state, t);
    draw_footer(f, outer[3], state, t);

    match &state.session {
        CurrentSession::EmojiMenu => draw_emoji_menu(f, state, t),
        CurrentSession::InlineEmoji(cat) => draw_inline_emoji(f, state, t, cat),
        CurrentSession::SettingsMenu => draw_settings_menu(f, state, t),
        CurrentSession::RequestsMenu => draw_requests_menu(f, state, t),
        CurrentSession::Autocomplete(ac_type) => draw_autocomplete(f, state, t, ac_type),
        _ => {}
    }
}

// ─── Banner (full SkyP2P ASCII art) ─────────────────────────

fn draw_banner(f: &mut Frame, area: Rect, state: &AppState, t: &Theme) {
    let art = [
        r"  ███████╗██╗  ██╗██╗   ██╗██████╗ ██████╗ ██████╗ ",
        r"  ██╔════╝██║ ██╔╝╚██╗ ██╔╝██╔══██╗╚════██╗██╔══██╗",
        r"  ███████╗█████═╝  ╚████╔╝ ██████╔╝ █████╔╝██████╔╝",
        r"  ╚════██║██╔═██╗   ╚██╔╝  ██╔═══╝ ██╔═══╝ ██╔═══╝ ",
        r"  ███████║██║  ██╗   ██║   ██║     ███████╗██║     ",
        r"  ╚══════╝╚═╝  ╚═╝   ╚═╝   ╚═╝     ╚══════╝╚═╝     ",
    ];
    let status = [
        format!("[ ID: {} ]", state.my_handle),
        "[ STATUS: ONLINE  ]".into(),
        "[ MODE: SOVEREIGN ]".into(),
        "[ ALPN: SKY/0.1   ]".into(),
    ];
    let w = area.width as usize;
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(Span::styled(
        format!(" {}", "_".repeat(w.saturating_sub(2))),
        Style::default().fg(t.dim),
    )));

    for (i, art_line) in art.iter().enumerate() {
        let mut spans: Vec<Span> = vec![
            Span::styled("| ".to_string(), Style::default().fg(t.dim)),
            Span::styled(
                art_line.to_string(),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
        ];
        if i < status.len() {
            spans.push(Span::styled("   ".to_string(), Style::default()));
            spans.push(Span::styled(
                status[i].clone(),
                Style::default().fg(t.accent2),
            ));
        }
        spans.push(Span::styled(" |".to_string(), Style::default().fg(t.dim)));
        lines.push(Line::from(spans));
    }

    lines.push(Line::from(Span::styled(
        format!("|{}|", "_".repeat(w.saturating_sub(2))),
        Style::default().fg(t.dim),
    )));

    let banner = Paragraph::new(lines).style(Style::default().bg(t.panel));
    f.render_widget(banner, area);
}

// ─── Sidebar ────────────────────────────────────────────────

fn draw_sidebar(f: &mut Frame, area: Rect, state: &AppState, t: &Theme) {
    let mut items: Vec<ListItem> = Vec::new();

    // Unified list: Home + Peers + Groups + Requests
    let mut current_index = 0;

    // Home (index 0)
    let is_home_selected = current_index == state.selected_peer;
    let is_home_active = matches!(state.session, CurrentSession::Home);
    items.push(ListItem::new(Line::from(vec![
        Span::styled(
            if is_home_selected { "> " } else { "  " },
            Style::default().fg(if is_home_selected { t.accent2 } else { t.dim }),
        ),
        Span::styled(
            "⌂",
            Style::default().fg(if is_home_active { t.accent } else { t.dim }),
        ),
        Span::styled(" ", Style::default()),
        Span::styled(
            "Home",
            Style::default()
                .fg(if is_home_selected {
                    t.accent2
                } else if is_home_active {
                    t.accent
                } else {
                    t.text
                })
                .add_modifier(if is_home_selected {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
    ])));
    current_index += 1;

    items.push(ListItem::new(Line::from(Span::raw(""))));

    // Peers header
    items.push(ListItem::new(Line::from(Span::styled(
        "  Peers",
        Style::default().fg(t.title).add_modifier(Modifier::BOLD),
    ))));

    // Peers
    for (i, peer) in state.peers.iter().enumerate() {
        let is_selected = current_index == state.selected_peer;
        let is_open = matches!(&state.session, CurrentSession::PrivateChat(a) if a == &peer.alias);
        let icon = PEER_ICONS[i % PEER_ICONS.len()];
        let unread_count = state.unread_counts.get(&peer.alias).copied().unwrap_or(0);
        let unread_str = if unread_count > 0 {
            format!(" [{}]", unread_count)
        } else {
            String::new()
        };

        items.push(ListItem::new(Line::from(vec![
            Span::styled(
                if is_selected { "> " } else { "  " },
                Style::default().fg(if is_selected { t.accent2 } else { t.dim }),
            ),
            Span::styled(
                icon,
                Style::default().fg(if is_selected || is_open {
                    t.accent
                } else {
                    t.dim
                }),
            ),
            Span::styled(
                format!("@{}{}", peer.alias, unread_str),
                Style::default()
                    .fg(if is_selected {
                        t.accent2
                    } else if is_open {
                        t.accent
                    } else {
                        t.text
                    })
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ])));
        current_index += 1;
    }

    if state.peers.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "  (no peers)",
            Style::default().fg(t.dim).add_modifier(Modifier::ITALIC),
        ))));
    }

    items.push(ListItem::new(Line::from(Span::raw(""))));

    // Groups header
    items.push(ListItem::new(Line::from(Span::styled(
        "  Groups",
        Style::default().fg(t.title).add_modifier(Modifier::BOLD),
    ))));

    // Groups
    for group in &state.groups {
        let is_selected = current_index == state.selected_peer;
        items.push(ListItem::new(Line::from(vec![
            Span::styled(
                if is_selected { "> " } else { "  " },
                Style::default().fg(if is_selected { t.accent2 } else { t.dim }),
            ),
            Span::styled("♬ ", Style::default().fg(t.accent)),
            Span::styled(
                format!("#{}", group.name),
                Style::default()
                    .fg(if is_selected { t.accent2 } else { t.text })
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ])));
        current_index += 1;
    }

    if state.groups.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "  (no groups)",
            Style::default().fg(t.dim).add_modifier(Modifier::ITALIC),
        ))));
    }

    items.push(ListItem::new(Line::from(Span::raw(""))));

    // Requests header
    let request_count = state.pending_requests.len();
    let request_str = if request_count > 0 {
        format!(" [{}]", request_count)
    } else {
        String::new()
    };
    items.push(ListItem::new(Line::from(Span::styled(
        format!("  Requests{}", request_str),
        Style::default().fg(t.title).add_modifier(Modifier::BOLD),
    ))));

    // Requests
    for (handle, _) in &state.pending_requests {
        let is_selected = current_index == state.selected_peer;
        items.push(ListItem::new(Line::from(vec![
            Span::styled(
                if is_selected { "> " } else { "  " },
                Style::default().fg(if is_selected { t.accent2 } else { t.dim }),
            ),
            Span::styled("✉ ", Style::default().fg(t.accent)),
            Span::styled(
                format!("@{}", handle),
                Style::default()
                    .fg(if is_selected { t.accent2 } else { t.text })
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ])));
        current_index += 1;
    }

    let sidebar = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.dim))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(sidebar, area);
}

// ─── Home Screen (stats + requests + log) ───────────────────

fn draw_home(f: &mut Frame, area: Rect, state: &AppState, t: &Theme) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Min(4)])
        .split(area);

    let kaomoji = state.home_kaomoji();
    let nid = &state.my_node_id;
    let short_nid = if nid.len() > 32 {
        format!("{}...{}", &nid[..16], &nid[nid.len() - 8..])
    } else {
        nid.clone()
    };

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(format!("   {} ", kaomoji), Style::default().fg(t.accent2)),
        Span::styled(
            format!("Welcome back, @{}", state.my_handle),
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![Span::styled(
        "   ┌── Stats ───────────────────┐".to_string(),
        Style::default().fg(t.dim),
    )]));
    lines.push(Line::from(vec![Span::styled(
        format!(
            "   │  Peers: {:>4}  Msgs: {:>5}  │",
            state.stat_peers, state.stat_messages
        ),
        Style::default().fg(t.text),
    )]));
    lines.push(Line::from(vec![Span::styled(
        format!(
            "   │  Groups: {:>3}  Theme: {:<5} │",
            state.stat_groups, THEMES[state.theme_idx].name
        ),
        Style::default().fg(t.text),
    )]));
    lines.push(Line::from(vec![Span::styled(
        "   └───────────────────────────┘".to_string(),
        Style::default().fg(t.dim),
    )]));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("   Node: ".to_string(), Style::default().fg(t.dim)),
        Span::styled(short_nid, Style::default().fg(t.accent2)),
    ]));

    if !state.pending_requests.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "   ꒰ Incoming Requests ꒱".to_string(),
            Style::default().fg(t.accent2).add_modifier(Modifier::BOLD),
        )));
        for (handle, nid_short) in &state.pending_requests {
            lines.push(Line::from(vec![
                Span::styled("   ✉ ".to_string(), Style::default().fg(t.accent2)),
                Span::styled(
                    format!("@{}", handle),
                    Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("  ({}...)", nid_short), Style::default().fg(t.dim)),
            ]));
        }
        lines.push(Line::from(Span::styled(
            "   /approve <alias> or /deny <alias>".to_string(),
            Style::default().fg(t.dim),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "   ↑↓ nav  Enter=chat  /add <nodeid>  /help".to_string(),
        Style::default().fg(t.dim),
    )));

    let home = Paragraph::new(lines)
        .block(
            Block::default()
                .title(Span::styled(
                    " ꒰ Home ꒱ ".to_string(),
                    Style::default().fg(t.title).add_modifier(Modifier::BOLD),
                ))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.dim))
                .style(Style::default().bg(t.bg)),
        )
        .wrap(Wrap { trim: false });
    f.render_widget(home, chunks[0]);

    // System log
    let log_lines: Vec<Line> = state
        .home_log
        .iter()
        .map(|msg| {
            Line::from(Span::styled(
                format!(" {}", msg),
                Style::default().fg(t.text),
            ))
        })
        .collect();

    let log_widget = Paragraph::new(if log_lines.is_empty() {
        vec![Line::from(Span::styled(
            " Type /help for commands".to_string(),
            Style::default().fg(t.dim).add_modifier(Modifier::ITALIC),
        ))]
    } else {
        log_lines
    })
    .block(
        Block::default()
            .title(Span::styled(
                " ꒰ Log ꒱ ".to_string(),
                Style::default().fg(t.title).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.dim))
            .style(Style::default().bg(t.bg)),
    )
    .wrap(Wrap { trim: false });
    f.render_widget(log_widget, chunks[1]);
}

// ─── Chat Window ────────────────────────────────────────────

fn draw_chat(f: &mut Frame, area: Rect, state: &AppState, t: &Theme) {
    let alias = match &state.session {
        CurrentSession::PrivateChat(a) => a.clone(),
        _ => "???".into(),
    };
    let title = format!(" ꒰ @{} ꒱ ", alias);

    let inner_h = area.height.saturating_sub(2) as usize;
    let chat_h = if state.typing_who.is_some() {
        inner_h.saturating_sub(1)
    } else {
        inner_h
    };
    let total = state.messages.len();
    let scroll = state.scroll_offset as usize;
    let start = total.saturating_sub(chat_h + scroll);
    let end = total.saturating_sub(scroll);

    let mut lines: Vec<Line> = state.messages[start..end]
        .iter()
        .map(|msg| {
            let is_me = msg.from == state.my_handle;
            let ts = format_ts(msg.timestamp);
            Line::from(vec![
                Span::styled(format!("[{}] ", ts), Style::default().fg(t.dim)),
                Span::styled(
                    format!("<{}>", msg.from),
                    Style::default()
                        .fg(if is_me { t.accent } else { t.accent2 })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {}", msg.text), Style::default().fg(t.text)),
            ])
        })
        .collect();

    if let Some(ref who) = state.typing_who {
        lines.push(Line::from(Span::styled(
            format!("{} is typing [ {} ]", who, state.typing_dots()),
            Style::default().fg(t.dim).add_modifier(Modifier::ITALIC),
        )));
    }

    let chat = Paragraph::new(lines)
        .block(
            Block::default()
                .title(Span::styled(
                    title,
                    Style::default().fg(t.title).add_modifier(Modifier::BOLD),
                ))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.dim))
                .style(Style::default().bg(t.bg)),
        )
        .wrap(Wrap { trim: false });
    f.render_widget(chat, area);
}

// ─── Input Row ──────────────────────────────────────────────

fn draw_input_row(f: &mut Frame, area: Rect, state: &AppState, t: &Theme) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(22), Constraint::Min(10)])
        .split(area);

    let buttons = Paragraph::new(Line::from(vec![
        Span::styled(" [ ".to_string(), Style::default().fg(t.dim)),
        Span::styled(
            "/emoji".to_string(),
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ] [ ".to_string(), Style::default().fg(t.dim)),
        Span::styled(
            "SEND".to_string(),
            Style::default().fg(t.green).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ]".to_string(), Style::default().fg(t.dim)),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.dim))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(buttons, cols[0]);

    let input_prefix = "> ";
    let prefix_len = input_prefix.len();
    let cursor_pos = state.cursor_pos.saturating_add(prefix_len);

    // Use accent color for border when focused
    let input_border_color = if state.focus == FocusArea::Textbox {
        t.accent
    } else {
        t.dim
    };

    let input = Paragraph::new(Line::from(vec![
        Span::styled(
            input_prefix,
            Style::default().fg(t.accent2).add_modifier(Modifier::BOLD),
        ),
        Span::styled(state.input_buffer.clone(), Style::default().fg(t.bright)),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(input_border_color))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(input, cols[1]);
    // Position cursor at the current cursor position
    f.set_cursor(cols[1].x + cursor_pos as u16, cols[1].y + 1);
}

// ─── Group Chat ───────────────────────────────────────────────

fn draw_group_chat(f: &mut Frame, area: Rect, state: &AppState, t: &Theme, group_name: &str) {
    let member_count = state
        .groups
        .iter()
        .find(|g| g.name == group_name)
        .map(|g| g.members.len())
        .unwrap_or(0);
    let title = format!(" ♬ #{} [{} members] ", group_name, member_count);

    let inner_h = area.height.saturating_sub(2) as usize;
    let total = state.messages.len();
    let scroll = state.scroll_offset as usize;
    let start = total.saturating_sub(inner_h + scroll);
    let end = total.saturating_sub(scroll);

    let lines: Vec<Line> = state.messages[start..end]
        .iter()
        .map(|msg| {
            let is_me = msg.from == state.my_handle;
            let ts = format_ts(msg.timestamp);
            Line::from(vec![
                Span::styled(format!("[{}] ", ts), Style::default().fg(t.dim)),
                Span::styled(
                    format!("<{}>", msg.from),
                    Style::default()
                        .fg(if is_me { t.accent } else { t.accent2 })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {}", msg.text), Style::default().fg(t.text)),
            ])
        })
        .collect();

    let chat = Paragraph::new(lines)
        .block(
            Block::default()
                .title(Span::styled(
                    title,
                    Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                ))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.dim))
                .style(Style::default().bg(t.panel)),
        )
        .scroll((state.scroll_offset, 0));
    f.render_widget(chat, area);
}

fn draw_footer(f: &mut Frame, area: Rect, state: &AppState, t: &Theme) {
    let footer = Paragraph::new(Line::from(Span::styled(
        state.log_message.clone(),
        Style::default().fg(t.dim),
    )))
    .style(Style::default().bg(t.bg));
    f.render_widget(footer, area);
}

// ─── Emoji Menu (with Recent section) ───────────────────────

fn draw_emoji_menu(f: &mut Frame, state: &AppState, t: &Theme) {
    let area = f.area();
    let w = 62u16.min(area.width.saturating_sub(4));
    let h = 24u16.min(area.height.saturating_sub(4));
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    let modal = Rect::new(x, y, w, h);
    f.render_widget(Clear, modal);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(24), Constraint::Min(10)])
        .split(modal);

    let on_cats = state.emoji_pane == EmojiPane::Categories;
    let inner_h = cols[0].height.saturating_sub(2) as usize;
    let cat_scroll = state
        .emoji_category_idx
        .saturating_sub(inner_h.saturating_sub(1));

    // Category list: "★ Recent" at top, then all categories
    let mut cat_items: Vec<ListItem> = Vec::new();

    // Recent header (index 0 in virtual list maps to "Recent")
    let recent_sel = on_cats && state.emoji_category_idx == emojis::CATEGORIES.len(); // sentinel
    cat_items.push(ListItem::new(Line::from(vec![
        Span::styled(
            if recent_sel { "▸ " } else { "  " },
            Style::default().fg(t.accent2),
        ),
        Span::styled(
            "★ Recent",
            if recent_sel {
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(t.accent2)
            },
        ),
    ])));

    for (i, cat) in emojis::CATEGORIES.iter().enumerate() {
        let is_sel = on_cats && i == state.emoji_category_idx;
        let is_active = i == state.emoji_category_idx;
        let marker = if is_sel { "▸ " } else { "  " };
        let style = if is_sel {
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
        } else if is_active {
            Style::default().fg(t.accent2)
        } else {
            Style::default().fg(t.text)
        };
        cat_items.push(ListItem::new(Line::from(vec![
            Span::styled(marker.to_string(), Style::default().fg(t.accent2)),
            Span::styled(cat.label.to_string(), style),
        ])));
    }

    let cat_list = List::new(cat_items).block(
        Block::default()
            .title(Span::styled(
                " ꒰ Categories ꒱ ".to_string(),
                Style::default()
                    .fg(if on_cats { t.accent } else { t.dim })
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if on_cats { t.accent } else { t.dim }))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(cat_list, cols[0]);

    // Right: entries (or recent emojis)
    let entry_inner_h = cols[1].height.saturating_sub(2) as usize;
    let entry_scroll = state
        .emoji_entry_idx
        .saturating_sub(entry_inner_h.saturating_sub(1));

    let entries: Vec<ListItem> = if state.emoji_category_idx >= emojis::CATEGORIES.len() {
        // Recent emojis
        state
            .recent_emojis
            .iter()
            .enumerate()
            .skip(entry_scroll)
            .map(|(i, emoji)| {
                let is_sel = !on_cats && i == state.emoji_entry_idx;
                ListItem::new(Line::from(vec![
                    Span::styled(
                        if is_sel { "▸ " } else { "  " },
                        Style::default().fg(t.accent),
                    ),
                    Span::styled(
                        emoji.clone(),
                        if is_sel {
                            Style::default().fg(t.accent2).add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(t.text)
                        },
                    ),
                ]))
            })
            .collect()
    } else if let Some(cat) = emojis::CATEGORIES.get(state.emoji_category_idx) {
        cat.entries
            .iter()
            .enumerate()
            .skip(entry_scroll)
            .map(|(i, entry)| {
                let is_sel = !on_cats && i == state.emoji_entry_idx;
                ListItem::new(Line::from(vec![
                    Span::styled(
                        if is_sel { "▸ " } else { "  " },
                        Style::default().fg(t.accent),
                    ),
                    Span::styled(
                        entry.to_string(),
                        if is_sel {
                            Style::default().fg(t.accent2).add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(t.text)
                        },
                    ),
                ]))
            })
            .collect()
    } else {
        vec![]
    };

    let entry_title = if state.emoji_category_idx >= emojis::CATEGORIES.len() {
        " ★ Recent "
    } else {
        " ←→ pane  ↑↓ pick  Enter send  ESC "
    };

    let entry_list = List::new(entries).block(
        Block::default()
            .title(Span::styled(
                entry_title.to_string(),
                Style::default().fg(t.dim),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if !on_cats { t.accent } else { t.dim }))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(entry_list, cols[1]);
}

// ─── Inline Emoji Popup ─────────────────────────────────────

fn draw_inline_emoji(f: &mut Frame, state: &AppState, t: &Theme, category: &str) {
    let entries = emojis::CATEGORIES
        .iter()
        .find(|c| c.name == category)
        .map(|c| c.entries)
        .unwrap_or(&[]);
    if entries.is_empty() {
        return;
    }

    let area = f.area();
    let list_h = (entries.len() as u16 + 2).min(12);
    let list_w = 36u16.min(area.width.saturating_sub(26));
    let x = 23u16.min(area.width.saturating_sub(list_w));
    let y = area.height.saturating_sub(4 + list_h);
    let popup = Rect::new(x, y, list_w, list_h);
    f.render_widget(Clear, popup);

    let items: Vec<ListItem> = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let is_sel = i == state.inline_emoji_idx;
            ListItem::new(Line::from(vec![
                Span::styled(
                    if is_sel { "▸ " } else { "  " },
                    Style::default().fg(t.accent),
                ),
                Span::styled(
                    entry.to_string(),
                    if is_sel {
                        Style::default().fg(t.accent2).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(t.text)
                    },
                ),
            ]))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(Span::styled(
                format!(" ꒰ {} ꒱ ↑↓ Enter ESC ", category),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.accent))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(list, popup);
}

// ─── Settings Menu ──────────────────────────────────────────

fn draw_settings_menu(f: &mut Frame, state: &AppState, t: &Theme) {
    let area = f.area();
    let w = 40u16.min(area.width.saturating_sub(4));
    let h = (THEMES.len() as u16 + 4).min(area.height.saturating_sub(4));
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    let modal = Rect::new(x, y, w, h);
    f.render_widget(Clear, modal);

    let items: Vec<ListItem> = THEMES
        .iter()
        .enumerate()
        .map(|(i, theme)| {
            let is_active = i == state.theme_idx;
            let marker = if is_active { "● " } else { "○ " };
            let style = if is_active {
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(t.text)
            };
            ListItem::new(Line::from(vec![
                Span::styled(marker.to_string(), Style::default().fg(theme.accent)),
                Span::styled(theme.name.to_string(), style),
                Span::styled(" ██".to_string(), Style::default().fg(theme.accent)),
                Span::styled("██".to_string(), Style::default().fg(theme.accent2)),
            ]))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(Span::styled(
                " ꒰ /settings ꒱ ".to_string(),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.accent))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(list, modal);
}

// ─── Requests Submenu ───────────────────────────────────────

fn draw_requests_menu(f: &mut Frame, state: &AppState, t: &Theme) {
    let area = f.area();
    let w = 60u16.min(area.width.saturating_sub(4));
    let h = 20u16.min(area.height.saturating_sub(4));
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    let modal = Rect::new(x, y, w, h);
    f.render_widget(Clear, modal);

    let inner_h = h.saturating_sub(2) as usize;

    if state.request_events.is_empty() {
        let empty = Paragraph::new(Line::from(Span::styled(
            " No requests yet. Use /add <nodeid> to knock.".to_string(),
            Style::default().fg(t.dim).add_modifier(Modifier::ITALIC),
        )))
        .block(
            Block::default()
                .title(Span::styled(
                    " ꒰ /requests ꒱ ESC to close ".to_string(),
                    Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                ))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.accent))
                .style(Style::default().bg(t.panel)),
        );
        f.render_widget(empty, modal);
        return;
    }

    let scroll = state.request_scroll;
    let items: Vec<ListItem> = state
        .request_events
        .iter()
        .enumerate()
        .skip(scroll)
        .take(inner_h)
        .map(|(i, ev)| {
            let is_sel = i == state.request_scroll;
            let icon = match ev.kind.as_str() {
                "received" => "✉ ",
                "sent" => "→ ",
                "group_invite" => "♬ ",
                _ => "? ",
            };
            let label = match ev.kind.as_str() {
                "received" => format!(
                    "@{} knocked ({}...)",
                    ev.alias,
                    &ev.detail[..8.min(ev.detail.len())]
                ),
                "sent" => format!(
                    "→ @{} ({}...)",
                    ev.alias,
                    &ev.detail[..8.min(ev.detail.len())]
                ),
                "group_invite" => format!("#{} invite from @{}", ev.detail, ev.alias),
                _ => format!("{}: {}", ev.kind, ev.alias),
            };
            let ts = format_ts(ev.timestamp);

            ListItem::new(Line::from(vec![
                Span::styled(
                    if is_sel { "▸ " } else { "  " },
                    Style::default().fg(t.accent),
                ),
                Span::styled(icon.to_string(), Style::default().fg(t.accent2)),
                Span::styled(
                    label,
                    if is_sel {
                        Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(t.text)
                    },
                ),
                Span::styled(format!("  [{}]", ts), Style::default().fg(t.dim)),
            ]))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(Span::styled(
                " ꒰ /requests ꒱ ↑↓ nav  ESC close ".to_string(),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.accent))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(list, modal);
}

fn format_ts(epoch: u64) -> String {
    let secs_in_day = epoch % 86400;
    let offset = 5 * 3600 + 30 * 60;
    let local = (secs_in_day + offset) % 86400;
    format!("{:02}:{:02}", local / 3600, (local % 3600) / 60)
}

// ─── Autocomplete Menu ───────────────────────────────────────

fn draw_autocomplete(f: &mut Frame, state: &AppState, t: &Theme, ac_type: &AutocompleteType) {
    let area = f.area();
    let w = 40u16.min(area.width.saturating_sub(4));
    let h = (state.autocomplete_items.len() as u16 + 2).min(12).max(4);
    let x = 23u16.min(area.width.saturating_sub(w));
    let y = area.height.saturating_sub(4 + h);
    let modal = Rect::new(x, y, w, h);
    f.render_widget(Clear, modal);

    let title = match ac_type {
        AutocompleteType::Approve => " /approve ",
        AutocompleteType::Deny => " /deny ",
        AutocompleteType::Remove => " /remove ",
        AutocompleteType::Block => " /block ",
        AutocompleteType::Unblock => " /unblock ",
    };

    let items: Vec<ListItem> = state
        .autocomplete_items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let is_sel = i == state.autocomplete_idx;
            ListItem::new(Line::from(vec![
                Span::styled(
                    if is_sel { "▸ " } else { "  " },
                    Style::default().fg(t.accent),
                ),
                Span::styled(
                    format!("@{}", item),
                    if is_sel {
                        Style::default().fg(t.accent2).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(t.text)
                    },
                ),
            ]))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(Span::styled(
                format!(" ꒰{}꒱ ↑↓ Enter Tab ESC ", title),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(t.accent))
            .style(Style::default().bg(t.panel)),
    );
    f.render_widget(list, modal);
}
