use colored::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Formats a long NodeId for the UI: "123456...abcdef"
pub fn finger(node_id: &str) -> String {
    if node_id.len() > 12 {
        format!("{}...{}", &node_id[..6], &node_id[node_id.len() - 6..])
            .bright_black()
            .to_string()
    } else {
        node_id.to_string()
    }
}

/// Simple Hardware ID generation (Machine Name + OS)
pub fn get_hwid() -> String {
    let hostname = whoami::fallible::hostname().unwrap_or_else(|_| "unknown".into());
    let platform = whoami::platform().to_string();
    let mut s = String::new();
    s.push_str(&hostname);
    s.push_str(&platform);
    blake3::hash(s.as_bytes()).to_string()
}

/// Clears the current line in the terminal
pub fn clear_line() {
    print!("\r\x1b[2K");
}
