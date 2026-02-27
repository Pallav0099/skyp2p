# SkyP2P

A sovereign, decentralized peer-to-peer messaging application built with Rust. SkyP2P enables direct encrypted communication between peers using Iroh networking and gossip protocols.

## Features

### Identity & Username System
- **Username Format**: `name#xxxx` (exactly 4 characters after `#`)
  - Example: `john#abcd`, `alice#XY12`, `cooluser#9999`
  - Case insensitive: `Bend#OVER`, `bend#over`, `BEND#Over` are all the same
- **First-run Setup**: Prompts for username on first launch
- **Change Username**: `/handle <newusername>` command
- **Node ID**: Unique identifier derived from cryptographic keypair

### Navigation & Interface
- **Sidebar Navigation**:
  - Home (selectable with Up arrow, Enter to open)
  - Peers list (select with arrows, Enter to open chat)
  - Groups section
- **Keyboard Controls**:
  - `↑/↓` - Navigate sidebar or move cursor in text
  - `←/→` - Move cursor in text input (in chat)
  - `Enter` - Open selected item / Send message
  - `Tab` - Next peer
  - `Esc` - Go home
  - `Ctrl+C` - Quit application
- **Text Editing**:
  - `Home/End` - Jump to start/end of line
  - `Delete` - Delete character forward
  - `Backspace` - Delete character backward

### Peer-to-Peer Communication

#### Adding Friends
- `/add <node_id>` - Send a knock/request to another user
- Remote user receives notification and can approve/deny

#### Managing Requests
- `/requests` - View all request events
- `/approve <alias>` - Approve incoming request
- `/deny <alias>` - Deny incoming request
- **Autocomplete**: Type `/approve` then use Up/Down to select from pending requests

#### Messaging
- Direct messages with peers
- Messages are broadcast via gossip protocol
- Real-time typing indicator shows when remote peer is typing

### Groups
- `/group create <name>` - Create a new group
- `/group add <group> <alias>` - Invite peer to group
- `/group accept <group>` - Accept group invitation
- `/group decline <group>` - Decline invitation
- `/group invites` - List pending invitations
- `/group remove <group> <alias>` - Remove member from group
- `/group delete <group>` - Delete group
- `/group list` - List all groups

### Emoji & Reactions
- `/emoji` - Open emoji picker menu
- `/smile`, `/heart`, etc. - Quick emoji shortcuts
- Recently used emojis are saved and shown in "★ Recent"
- Use Up/Down to navigate emoji categories, Enter to select

### Settings & Customization
- `/settings` - Open theme selector
- Multiple themes available (Dracula, Nord, Monokai, etc.)
- Theme preference is persisted

### Blocking
- `/block <alias>` - Block a peer
- `/unblock <alias>` - Unblock a peer
- `/blocklist` - View blocked peers
- Blocked peers cannot send you messages

### Other Commands
- `/whoami` - Display your identity info (handle, node ID, stats)
- `/refresh` - Reload peers, groups, and requests
- `/home` or `/exit` - Return to home screen
- `/help` - Show command list

## Architecture

### Technology Stack
- **Iroh**: Networking and peer discovery
- **Gossip Protocol**: Distributed message propagation
- **Redb**: Embedded key-value database
- **Ratatui**: Terminal UI framework
- **Postcard**: Serialization

### Key Components

#### `src/main.rs`
- Application entry point
- Event loop handling keyboard input
- Command processing
- Gossip message handling

#### `src/identity.rs`
- `SkyDb` - Database for persistent storage
- Peer management (add, remove, block)
- Message storage
- Group management
- Request event tracking

#### `src/skyauth.rs`
- Authentication protocol handler
- Knock/Approve/Deny message handling
- Gossip integration for approved peers

#### `src/interface/`
- `mod.rs` - AppState, session management, UI state
- `widgets.rs` - Rendering functions for all UI components
- `emojis.rs` - Emoji categories and picker

## Usage

### First Run
```
$ cargo run --release
```

On first launch:
1. You'll be prompted to choose a username
2. Enter in format: `yourname#xxxx` (4 chars after #)
3. Your Node ID will be displayed in the banner

### Adding a Friend
1. Get the other user's Node ID (`/whoami` command)
2. Run `/add <their_node_id>` on your machine
3. Other user sees incoming request
4. Other user runs `/approve <your_alias>`
5. Once approved, you can chat!

### Sending Messages
1. Use Up/Down arrows to select a peer in sidebar
2. Press Enter to open chat
3. Type message and press Enter to send

## Testing

```bash
cargo test
```

All 100 tests pass covering:
- Identity/handle management
- Peer operations
- Message storage
- Group operations
- Blocking functionality
- Request handling

## Development

### Build
```bash
cargo build --release
```

### Code Structure
```
src/
├── main.rs          # Entry point, event loop, commands
├── identity.rs      # Database and data management
├── skyauth.rs      # Authentication protocol
├── utils.rs        # Utility functions
├── tests.rs        # Integration tests
└── interface/
    ├── mod.rs      # AppState, themes, sessions
    ├── widgets.rs  # UI rendering
    └── emojis.rs   # Emoji data
```

## License

MIT
