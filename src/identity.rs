use anyhow::{anyhow, Result};
use iroh_base::key::SecretKey;
use redb::{Database, ReadableTable, ReadableTableMetadata, TableDefinition};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

// --- Table Definitions ---
const IDENTITY_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("identity");
const PEERS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("peers");
const REQUESTS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("pending_requests");
const MESSAGES_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("messages_v2");
const LAST_INTERACTION_TABLE: TableDefinition<&str, &[u8]> =
    TableDefinition::new("last_interaction");
const GROUPS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("groups");
const BLOCKLIST_TABLE: TableDefinition<&str, &str> = TableDefinition::new("blocklist");
const RECENT_EMOJIS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("recent_emojis");
const SENT_REQUESTS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("sent_requests");
const GROUP_INVITES_TABLE: TableDefinition<&str, &str> = TableDefinition::new("group_invites");
const REQUEST_EVENTS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("request_events");
const UNREAD_COUNTS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("unread_counts");
const SETTINGS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("settings");

// --- Data Types ---

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PeerEntry {
    pub alias: String,
    pub node_id: String,
    pub approved: bool,
    pub last_seen: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MessageEntry {
    pub from: String,
    pub to: String,
    pub text: String,
    pub timestamp: u64,
    #[serde(default)]
    pub inbound: bool,
    #[serde(default)]
    pub unread: bool,
}

#[derive(Deserialize)]
struct MessageEntryV1 {
    from: String,
    to: String,
    text: String,
    timestamp: u64,
    #[serde(default)]
    inbound: bool,
}

#[derive(Debug)]
pub struct SkyDb {
    db: Database,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RequestEvent {
    pub kind: String,   // "received", "sent", "group_invite"
    pub alias: String,  // who / to whom
    pub detail: String, // node_id or group_name
    pub timestamp: u64, // epoch secs
}

fn now_nanos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

fn decode_message_entry(raw: &[u8]) -> Option<MessageEntry> {
    if let Ok(current) = postcard::from_bytes::<MessageEntry>(raw) {
        return Some(current);
    }
    if let Ok(v1) = postcard::from_bytes::<MessageEntryV1>(raw) {
        return Some(MessageEntry {
            from: v1.from,
            to: v1.to,
            text: v1.text,
            timestamp: v1.timestamp,
            inbound: v1.inbound,
            unread: false,
        });
    }
    None
}

impl SkyDb {
    pub fn init(path: &str) -> Result<Self> {
        let db = Database::builder().create(path)?;

        let write_txn = db.begin_write()?;
        {
            let _ = write_txn.open_table(IDENTITY_TABLE)?;
            let _ = write_txn.open_table(PEERS_TABLE)?;
            let _ = write_txn.open_table(REQUESTS_TABLE)?;
            let _ = write_txn.open_table(MESSAGES_TABLE)?;
            let _ = write_txn.open_table(LAST_INTERACTION_TABLE)?;
            let _ = write_txn.open_table(GROUPS_TABLE)?;
            let _ = write_txn.open_table(BLOCKLIST_TABLE)?;
            let _ = write_txn.open_table(RECENT_EMOJIS_TABLE)?;
            let _ = write_txn.open_table(SENT_REQUESTS_TABLE)?;
            let _ = write_txn.open_table(GROUP_INVITES_TABLE)?;
            let _ = write_txn.open_table(REQUEST_EVENTS_TABLE)?;
        }
        write_txn.commit()?;

        Ok(Self { db })
    }

    // ─── Identity ───────────────────────────────────────────

    pub fn get_or_create_secret_key(&self) -> Result<SecretKey> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(IDENTITY_TABLE)?;

        if let Some(key_bytes) = table.get("master_key")? {
            let bytes: [u8; 32] = key_bytes
                .value()
                .try_into()
                .map_err(|_| anyhow!("Invalid key length"))?;
            Ok(SecretKey::from_bytes(&bytes))
        } else {
            drop(table);
            drop(read_txn);
            let key = SecretKey::generate();
            let write_txn = self.db.begin_write()?;
            {
                let mut table = write_txn.open_table(IDENTITY_TABLE)?;
                let key_bytes = key.to_bytes();
                table.insert("master_key", key_bytes.as_slice())?;
            }
            write_txn.commit()?;
            Ok(key)
        }
    }

    pub fn get_handle(&self) -> Result<Option<String>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(IDENTITY_TABLE)?;
        if let Some(val) = table.get("handle")? {
            Ok(Some(String::from_utf8_lossy(val.value()).to_string()))
        } else {
            Ok(None)
        }
    }

    pub fn set_handle(&self, handle: &str) -> Result<()> {
        let normalized = Self::normalize_handle(handle)?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(IDENTITY_TABLE)?;
            table.insert("handle", normalized.as_bytes())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn validate_handle(handle: &str) -> Result<String> {
        let handle = handle.trim();

        if !handle.contains('#') {
            return Err(anyhow::anyhow!(
                "Username must contain '#' (e.g., name#abcd)"
            ));
        }

        let parts: Vec<&str> = handle.split('#').collect();
        if parts.len() != 2 {
            return Err(anyhow::anyhow!(
                "Username must have exactly one '#' (e.g., name#abcd)"
            ));
        }

        let name = parts[0];
        let suffix = parts[1];

        if name.is_empty() {
            return Err(anyhow::anyhow!("Username before '#' cannot be empty"));
        }

        if suffix.len() != 4 {
            return Err(anyhow::anyhow!(
                "Username after '#' must be exactly 4 characters (e.g., name#abcd)"
            ));
        }

        // Validate characters (alphanumeric and limited special chars for the name)
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        {
            return Err(anyhow::anyhow!(
                "Username can only contain letters, numbers, underscore, and hyphen"
            ));
        }

        if !suffix.chars().all(|c| c.is_alphanumeric()) {
            return Err(anyhow::anyhow!(
                "Suffix after '#' must be exactly 4 alphanumeric characters"
            ));
        }

        Ok(handle.to_string())
    }

    pub fn normalize_handle(handle: &str) -> Result<String> {
        let validated = Self::validate_handle(handle)?;
        // Convert to lowercase for case-insensitive comparison
        Ok(validated.to_lowercase())
    }

    pub fn handles_equal(h1: &str, h2: &str) -> bool {
        h1.to_lowercase() == h2.to_lowercase()
    }

    // ─── Pending Requests ───────────────────────────────────

    pub fn add_pending_request(&self, handle: &str, node_id: &str) -> Result<()> {
        let normalized = Self::normalize_handle(handle)?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(REQUESTS_TABLE)?;
            table.insert(normalized.as_str(), node_id)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_all_requests(&self) -> Result<Vec<(String, String)>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(REQUESTS_TABLE)?;
        let mut reqs = Vec::new();
        for item in table.iter()? {
            let (handle, node_id) = item?;
            reqs.push((handle.value().to_string(), node_id.value().to_string()));
        }
        Ok(reqs)
    }

    pub fn remove_request(&self, handle: &str) -> Result<()> {
        let normalized = Self::normalize_handle(handle).unwrap_or_else(|_| handle.to_string());
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(REQUESTS_TABLE)?;
            table.remove(normalized.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    // ─── Peer Book ──────────────────────────────────────────

    pub fn save_peer(&self, entry: PeerEntry) -> Result<()> {
        let normalized_alias =
            Self::normalize_handle(&entry.alias).unwrap_or_else(|_| entry.alias.clone());
        let normalized_entry = PeerEntry {
            alias: normalized_alias,
            node_id: entry.node_id,
            approved: entry.approved,
            last_seen: entry.last_seen,
        };
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(PEERS_TABLE)?;
            let encoded = postcard::to_stdvec(&normalized_entry)?;
            table.insert(normalized_entry.alias.as_str(), encoded.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_peer_by_alias(&self, alias: &str) -> Result<Option<PeerEntry>> {
        let normalized = Self::normalize_handle(alias).unwrap_or_else(|_| alias.to_lowercase());
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(PEERS_TABLE)?;

        // Try exact match first
        if let Some(data) = table.get(normalized.as_str())? {
            let entry: PeerEntry = postcard::from_bytes(data.value())?;
            return Ok(Some(entry));
        }

        // Try case-insensitive search
        for item in table.iter()? {
            let (key, val) = item?;
            if key.value().to_lowercase() == normalized.to_lowercase() {
                let entry: PeerEntry = postcard::from_bytes(val.value())?;
                return Ok(Some(entry));
            }
        }

        Ok(None)
    }

    pub fn get_all_peers(&self) -> Result<Vec<PeerEntry>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(PEERS_TABLE)?;
        let mut peers = Vec::new();
        for item in table.iter()? {
            let (_key, val) = item?;
            let entry: PeerEntry = postcard::from_bytes(val.value())?;
            peers.push(entry);
        }
        Ok(peers)
    }

    pub fn get_peer_by_node_id(&self, node_id: &str) -> Result<Option<PeerEntry>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(PEERS_TABLE)?;
        for item in table.iter()? {
            let (_key, val) = item?;
            let entry: PeerEntry = postcard::from_bytes(val.value())?;
            if entry.node_id == node_id {
                return Ok(Some(entry));
            }
        }
        Ok(None)
    }

    /// Get peers sorted by most recent interaction first
    pub fn get_recent_peers(&self) -> Result<Vec<(PeerEntry, u64)>> {
        let peers = self.get_all_peers()?;
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(LAST_INTERACTION_TABLE)?;

        let mut with_time: Vec<(PeerEntry, u64)> = peers
            .into_iter()
            .map(|p| {
                let ts = table
                    .get(p.alias.as_str())
                    .ok()
                    .flatten()
                    .map(|v| {
                        let bytes: [u8; 8] = v.value().try_into().unwrap_or([0u8; 8]);
                        u64::from_be_bytes(bytes)
                    })
                    .unwrap_or(0);
                (p, ts)
            })
            .collect();

        with_time.sort_by(|a, b| b.1.cmp(&a.1)); // Most recent first
        Ok(with_time)
    }

    /// Remove peer metadata only
    pub fn remove_peer(&self, alias: &str) -> Result<()> {
        let normalized = Self::normalize_handle(alias).unwrap_or_else(|_| alias.to_lowercase());
        let write_txn = self.db.begin_write()?;
        {
            let mut peers = write_txn.open_table(PEERS_TABLE)?;
            peers.remove(normalized.as_str())?;
            let mut last = write_txn.open_table(LAST_INTERACTION_TABLE)?;
            last.remove(normalized.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    /// Remove peer metadata AND all associated messages (prefix range-delete)
    pub fn remove_peer_clean(&self, alias: &str) -> Result<usize> {
        // First find the node_id for this alias (using case-insensitive search)
        let node_id = match self.get_peer_by_alias(alias)? {
            Some(peer) => peer.node_id,
            None => return Ok(0),
        };

        // Get the normalized alias
        let normalized = Self::normalize_handle(alias).unwrap_or_else(|_| alias.to_lowercase());

        let prefix = format!("{}_", node_id);
        let prefix_end = format!("{}`", node_id); // '`' is the char after '_' in ASCII

        let write_txn = self.db.begin_write()?;
        let mut deleted = 0usize;
        {
            let mut msgs = write_txn.open_table(MESSAGES_TABLE)?;
            // Range-scan and collect keys to delete
            let keys_to_delete: Vec<String> = {
                let range = msgs.range::<&str>(prefix.as_str()..prefix_end.as_str())?;
                range
                    .filter_map(|item| item.ok().map(|(k, _)| k.value().to_string()))
                    .collect()
            };
            for key in &keys_to_delete {
                msgs.remove(key.as_str())?;
                deleted += 1;
            }

            let mut peers = write_txn.open_table(PEERS_TABLE)?;
            peers.remove(normalized.as_str())?;

            let mut last = write_txn.open_table(LAST_INTERACTION_TABLE)?;
            last.remove(normalized.as_str())?;
        }
        write_txn.commit()?;
        Ok(deleted)
    }

    // ─── Snowflake Messages ─────────────────────────────────

    /// Save message with composite key: [PeerNodeID]_[NanoTimestamp]
    pub fn save_message(&self, peer_node_id: &str, msg: &MessageEntry) -> Result<()> {
        let ts = now_nanos();
        let key = format!("{}_{}", peer_node_id, ts);

        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(MESSAGES_TABLE)?;
            let encoded = postcard::to_stdvec(msg)?;
            table.insert(key.as_str(), encoded.as_slice())?;

            // Update recency index using the peer alias (from or to)
            let mut last = write_txn.open_table(LAST_INTERACTION_TABLE)?;
            let peer_alias = if msg.inbound { &msg.from } else { &msg.to };
            let ts_bytes = ts.to_be_bytes();
            last.insert(peer_alias.as_str(), ts_bytes.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    /// Retrieve messages for a specific peer (prefix range scan)
    pub fn get_messages_for_peer(
        &self,
        peer_node_id: &str,
        limit: usize,
    ) -> Result<Vec<MessageEntry>> {
        let prefix = format!("{}_", peer_node_id);
        let prefix_end = format!("{}`", peer_node_id);

        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(MESSAGES_TABLE)?;

        let mut messages = Vec::new();
        let range = table.range::<&str>(prefix.as_str()..prefix_end.as_str())?;
        for item in range {
            let (_key, val) = item?;
            if let Some(entry) = decode_message_entry(val.value()) {
                messages.push(entry);
            }
        }

        // Return last N messages
        let skip = if messages.len() > limit {
            messages.len() - limit
        } else {
            0
        };
        Ok(messages.into_iter().skip(skip).collect())
    }

    /// Retrieve all messages across all peers (for lobby view)
    pub fn get_all_messages(&self, limit: usize) -> Result<Vec<MessageEntry>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(MESSAGES_TABLE)?;
        let mut messages = Vec::new();
        for item in table.iter()? {
            let (_key, val) = item?;
            if let Some(entry) = decode_message_entry(val.value()) {
                messages.push(entry);
            }
        }
        let skip = if messages.len() > limit {
            messages.len() - limit
        } else {
            0
        };
        Ok(messages.into_iter().skip(skip).collect())
    }

    // ─── Groups ──────────────────────────────────────────────

    pub fn create_group(&self, name: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(GROUPS_TABLE)?;
            let members: Vec<String> = Vec::new();
            let encoded = postcard::to_stdvec(&members)?;
            table.insert(name, encoded.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn add_to_group(&self, group: &str, alias: &str) -> Result<()> {
        let mut members = self.get_group_members(group)?.unwrap_or_default();
        if !members.contains(&alias.to_string()) {
            members.push(alias.to_string());
        }
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(GROUPS_TABLE)?;
            let encoded = postcard::to_stdvec(&members)?;
            table.insert(group, encoded.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn remove_from_group(&self, group: &str, alias: &str) -> Result<()> {
        let mut members = self.get_group_members(group)?.unwrap_or_default();
        members.retain(|m| m != alias);
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(GROUPS_TABLE)?;
            let encoded = postcard::to_stdvec(&members)?;
            table.insert(group, encoded.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_group_members(&self, group: &str) -> Result<Option<Vec<String>>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(GROUPS_TABLE)?;
        if let Some(data) = table.get(group)? {
            let members: Vec<String> = postcard::from_bytes(data.value())?;
            Ok(Some(members))
        } else {
            Ok(None)
        }
    }

    pub fn get_all_groups(&self) -> Result<Vec<(String, Vec<String>)>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(GROUPS_TABLE)?;
        let mut groups = Vec::new();
        for item in table.iter()? {
            let (name, data) = item?;
            let members: Vec<String> = postcard::from_bytes(data.value())?;
            groups.push((name.value().to_string(), members));
        }
        Ok(groups)
    }

    pub fn delete_group(&self, name: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(GROUPS_TABLE)?;
            table.remove(name)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    // ─── Blocklist ──────────────────────────────────────────────

    pub fn block_peer(&self, alias: &str, node_id: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(BLOCKLIST_TABLE)?;
            table.insert(alias, node_id)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn unblock_peer(&self, alias: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(BLOCKLIST_TABLE)?;
            table.remove(alias)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn is_blocked(&self, alias: &str) -> Result<bool> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(BLOCKLIST_TABLE)?;
        Ok(table.get(alias)?.is_some())
    }

    pub fn get_blocklist(&self) -> Result<Vec<(String, String)>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(BLOCKLIST_TABLE)?;
        let mut list = Vec::new();
        for item in table.iter()? {
            let (alias, nid) = item?;
            list.push((alias.value().to_string(), nid.value().to_string()));
        }
        Ok(list)
    }

    // ─── Stats ──────────────────────────────────────────────────

    pub fn get_stats(&self) -> Result<(usize, usize, usize)> {
        let read_txn = self.db.begin_read()?;
        let peers = read_txn.open_table(PEERS_TABLE)?;
        let msgs = read_txn.open_table(MESSAGES_TABLE)?;
        let groups = read_txn.open_table(GROUPS_TABLE)?;
        Ok((
            peers.len()? as usize,
            msgs.len()? as usize,
            groups.len()? as usize,
        ))
    }

    // ─── Recent Emojis ──────────────────────────────────────────

    pub fn save_recent_emoji(&self, emoji: &str) -> Result<()> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_nanos()
            .to_string();
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(RECENT_EMOJIS_TABLE)?;
            table.insert(ts.as_str(), emoji)?;

            // Prune: keep only last 20
            let keys: Vec<String> = table
                .iter()?
                .map(|r| r.map(|(k, _)| k.value().to_string()))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if keys.len() > 20 {
                for k in &keys[..keys.len() - 20] {
                    table.remove(k.as_str())?;
                }
            }
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_recent_emojis(&self) -> Result<Vec<String>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(RECENT_EMOJIS_TABLE)?;
        let mut emojis = Vec::new();
        for item in table.iter()? {
            let (_k, v) = item?;
            emojis.push(v.value().to_string());
        }
        // Return most recent first
        emojis.reverse();
        Ok(emojis)
    }

    // ─── Sent Requests (outgoing knocks) ────────────────────────

    pub fn save_sent_request(&self, alias_or_nid: &str, node_id: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(SENT_REQUESTS_TABLE)?;
            table.insert(alias_or_nid, node_id)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_sent_requests(&self) -> Result<Vec<(String, String)>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(SENT_REQUESTS_TABLE)?;
        let mut reqs = Vec::new();
        for item in table.iter()? {
            let (k, v) = item?;
            reqs.push((k.value().to_string(), v.value().to_string()));
        }
        Ok(reqs)
    }

    pub fn remove_sent_request(&self, alias_or_nid: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(SENT_REQUESTS_TABLE)?;
            table.remove(alias_or_nid)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    // ─── Group Invites ──────────────────────────────────────────

    /// Save a group invite. Key = "group:alias", value = inviter alias.
    pub fn save_group_invite(&self, group: &str, alias: &str, inviter: &str) -> Result<()> {
        let key = format!("{}:{}", group, alias);
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(GROUP_INVITES_TABLE)?;
            table.insert(key.as_str(), inviter)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    /// Get all group invites
    pub fn get_all_group_invites(&self) -> Result<Vec<(String, String, String)>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(GROUP_INVITES_TABLE)?;
        let mut invites = Vec::new();
        for item in table.iter()? {
            let (key, inviter) = item?;
            let k = key.value();
            if let Some(colon) = k.find(':') {
                let group = &k[..colon];
                let alias = &k[colon + 1..];
                invites.push((
                    group.to_string(),
                    alias.to_string(),
                    inviter.value().to_string(),
                ));
            }
        }
        Ok(invites)
    }

    /// Get invites where alias matches (invites for a specific user)
    pub fn get_invites_for(&self, my_alias: &str) -> Result<Vec<(String, String)>> {
        let all = self.get_all_group_invites()?;
        Ok(all
            .into_iter()
            .filter(|(_, alias, _)| alias == my_alias)
            .map(|(g, _, inv)| (g, inv))
            .collect())
    }

    pub fn remove_group_invite(&self, group: &str, alias: &str) -> Result<()> {
        let key = format!("{}:{}", group, alias);
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(GROUP_INVITES_TABLE)?;
            table.remove(key.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    /// Accept a group invite: remove invite + add alias to group members
    pub fn accept_group_invite(&self, group: &str, alias: &str) -> Result<()> {
        self.remove_group_invite(group, alias)?;
        self.add_to_group(group, alias)?;
        Ok(())
    }

    // ─── Request Events Log ─────────────────────────────────────

    pub fn save_request_event(&self, kind: &str, alias: &str, detail: &str) -> Result<()> {
        let ts = now_nanos();
        let event = RequestEvent {
            kind: kind.to_string(),
            alias: alias.to_string(),
            detail: detail.to_string(),
            timestamp: ts / 1_000_000_000, // epoch seconds
        };
        let key = ts.to_string();
        let encoded = postcard::to_stdvec(&event)?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(REQUEST_EVENTS_TABLE)?;
            table.insert(key.as_str(), encoded.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_request_events(&self) -> Result<Vec<RequestEvent>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(REQUEST_EVENTS_TABLE)?;
        let mut events: Vec<RequestEvent> = Vec::new();
        for item in table.iter()? {
            let (_k, v) = item?;
            let event: RequestEvent = postcard::from_bytes(v.value())?;
            events.push(event);
        }
        // Most recent first
        events.reverse();
        // Cap at 50
        events.truncate(50);
        Ok(events)
    }

    // ─── Unread Message Tracking ────────────────────────────────

    pub fn increment_unread(&self, peer_alias: &str) -> Result<()> {
        let current = self.get_unread_count(peer_alias).unwrap_or(0);
        let new_count = current + 1;
        let count_str = new_count.to_string();
        let alias_str: &str = &peer_alias;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(UNREAD_COUNTS_TABLE)?;
            table.insert(alias_str, count_str.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn get_unread_count(&self, peer_alias: &str) -> Result<usize> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(UNREAD_COUNTS_TABLE)?;
        if let Some(val) = table.get(peer_alias)? {
            Ok(val.value().parse().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    pub fn get_all_unread_counts(&self) -> Result<std::collections::HashMap<String, usize>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(UNREAD_COUNTS_TABLE)?;
        let mut counts = std::collections::HashMap::new();
        for item in table.iter()? {
            let (key, val) = item?;
            let alias = key.value().to_string();
            let count: usize = val.value().parse().unwrap_or(0);
            if count > 0 {
                counts.insert(alias, count);
            }
        }
        Ok(counts)
    }

    pub fn clear_unread(&self, peer_alias: &str) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(UNREAD_COUNTS_TABLE)?;
            table.remove(peer_alias)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn mark_messages_read(&self, peer_node_id: &str) -> Result<()> {
        // Get peer alias from node_id
        let peer_alias = {
            let peers = self.get_all_peers()?;
            peers
                .iter()
                .find(|p| p.node_id == peer_node_id)
                .map(|p| p.alias.clone())
        };

        if let Some(alias) = peer_alias {
            self.clear_unread(&alias)?;
        }
        Ok(())
    }

    // ─── Settings ─────────────────────────────────────────────

    pub fn get_theme_idx(&self) -> Result<usize> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(SETTINGS_TABLE)?;
        if let Some(val) = table.get("theme_idx")? {
            Ok(val.value().parse().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    pub fn set_theme_idx(&self, idx: usize) -> Result<()> {
        let idx_str = idx.to_string();
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(SETTINGS_TABLE)?;
            table.insert("theme_idx", idx_str.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
