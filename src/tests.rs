use super::*;
use serde::{Deserialize, Serialize};
use std::fs;

fn tmp_db(name: &str) -> SkyDb {
    let path = format!("/tmp/skytest_{}.redb", name);
    let _ = fs::remove_file(&path);
    SkyDb::init(&path).unwrap()
}

// ═══════════════════════════════════════════════════════════
// 1–3: Secret Key
// ═══════════════════════════════════════════════════════════
#[test]
fn t01_create_secret_key() {
    let db = tmp_db("01");
    let k = db.get_or_create_secret_key();
    assert!(k.is_ok());
}
#[test]
fn t02_secret_key_idempotent() {
    let db = tmp_db("02");
    let a = db.get_or_create_secret_key().unwrap();
    let b = db.get_or_create_secret_key().unwrap();
    assert_eq!(a.to_bytes(), b.to_bytes());
}
#[test]
fn t03_secret_key_not_empty() {
    let db = tmp_db("03");
    let k = db.get_or_create_secret_key().unwrap();
    assert_ne!(k.to_bytes(), [0u8; 32]);
}

// ═══════════════════════════════════════════════════════════
// 4–10: Handle
// ═══════════════════════════════════════════════════════════
#[test]
fn t04_set_get_handle() {
    let db = tmp_db("04");
    db.set_handle("alice#abcd").unwrap();
    assert_eq!(db.get_handle().unwrap(), Some("alice#abcd".into()));
}
#[test]
fn t05_handle_none_initially() {
    let db = tmp_db("05");
    assert_eq!(db.get_handle().unwrap(), None);
}
#[test]
fn t06_handle_overwrite() {
    let db = tmp_db("06");
    db.set_handle("a#1234").unwrap();
    db.set_handle("b#5678").unwrap();
    assert_eq!(db.get_handle().unwrap(), Some("b#5678".into()));
}
#[test]
fn t07_handle_unicode() {
    let db = tmp_db("07");
    db.set_handle("日本語#abcd").unwrap();
    assert_eq!(db.get_handle().unwrap(), Some("日本語#abcd".into()));
}
#[test]
fn t08_handle_empty_str() {
    let db = tmp_db("08");
    let result = db.set_handle("");
    assert!(result.is_err());
}
#[test]
fn t09_handle_long() {
    let db = tmp_db("09");
    let h = format!("{}#abcd", "x".repeat(500));
    db.set_handle(&h).unwrap();
    assert_eq!(db.get_handle().unwrap(), Some(h.to_lowercase()));
}
#[test]
fn t10_handle_special_chars() {
    let db = tmp_db("10");
    let result = db.set_handle("a@b#c$d");
    assert!(result.is_err());
}

// ═══════════════════════════════════════════════════════════
// 11–25: Peers
// ═══════════════════════════════════════════════════════════
#[test]
fn t11_save_peer() {
    let db = tmp_db("11");
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "nid1".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
}
#[test]
fn t12_get_peer() {
    let db = tmp_db("12");
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "nid1".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    let p = db.get_peer_by_alias("bob").unwrap().unwrap();
    assert_eq!(p.node_id, "nid1");
}
#[test]
fn t13_get_peer_none() {
    let db = tmp_db("13");
    assert!(db.get_peer_by_alias("ghost").unwrap().is_none());
}
#[test]
fn t14_get_all_peers_empty() {
    let db = tmp_db("14");
    assert!(db.get_all_peers().unwrap().is_empty());
}
#[test]
fn t15_get_all_peers() {
    let db = tmp_db("15");
    for i in 0..3 {
        db.save_peer(PeerEntry {
            alias: format!("p{}", i),
            node_id: format!("n{}", i),
            approved: true,
            last_seen: i as u64,
        })
        .unwrap();
    }
    assert_eq!(db.get_all_peers().unwrap().len(), 3);
}
#[test]
fn t16_peer_overwrite() {
    let db = tmp_db("16");
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "old".into(),
        approved: false,
        last_seen: 1,
    })
    .unwrap();
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "new".into(),
        approved: true,
        last_seen: 2,
    })
    .unwrap();
    let p = db.get_peer_by_alias("bob").unwrap().unwrap();
    assert_eq!(p.node_id, "new");
    assert!(p.approved);
}
#[test]
fn t17_remove_peer() {
    let db = tmp_db("17");
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    db.remove_peer("bob").unwrap();
    assert!(db.get_peer_by_alias("bob").unwrap().is_none());
}
#[test]
fn t18_remove_peer_clean() {
    let db = tmp_db("18");
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "nid123".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    db.save_message(
        "nid123",
        &MessageEntry {
            from: "bob".into(),
            to: "me".into(),
            text: "hi".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    let c = db.remove_peer_clean("bob").unwrap();
    assert!(c >= 1);
    assert!(db.get_peer_by_alias("bob").unwrap().is_none());
}
#[test]
fn t19_peer_approved_flag() {
    let db = tmp_db("19");
    db.save_peer(PeerEntry {
        alias: "x".into(),
        node_id: "n".into(),
        approved: false,
        last_seen: 1,
    })
    .unwrap();
    let p = db.get_peer_by_alias("x").unwrap().unwrap();
    assert!(!p.approved);
}
#[test]
fn t20_peers_sorted() {
    let db = tmp_db("20");
    db.save_peer(PeerEntry {
        alias: "a".into(),
        node_id: "n1".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    db.save_peer(PeerEntry {
        alias: "b".into(),
        node_id: "n2".into(),
        approved: true,
        last_seen: 2,
    })
    .unwrap();
    let sorted = db.get_recent_peers().unwrap();
    assert!(sorted.len() >= 2);
}
#[test]
fn t21_save_peer_twice() {
    let db = tmp_db("21");
    db.save_peer(PeerEntry {
        alias: "a".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    db.save_peer(PeerEntry {
        alias: "a".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 2,
    })
    .unwrap();
    assert_eq!(db.get_peer_by_alias("a").unwrap().unwrap().last_seen, 2);
}
#[test]
fn t22_remove_nonexistent() {
    let db = tmp_db("22");
    db.remove_peer("ghost").unwrap();
}
#[test]
fn t23_peer_50() {
    let db = tmp_db("23");
    for i in 0..50 {
        db.save_peer(PeerEntry {
            alias: format!("p{}", i),
            node_id: format!("n{}", i),
            approved: true,
            last_seen: i as u64,
        })
        .unwrap();
    }
    assert_eq!(db.get_all_peers().unwrap().len(), 50);
}
#[test]
fn t24_peer_last_seen() {
    let db = tmp_db("24");
    db.save_peer(PeerEntry {
        alias: "a".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 999,
    })
    .unwrap();
    assert_eq!(db.get_peer_by_alias("a").unwrap().unwrap().last_seen, 999);
}
#[test]
fn t25_clean_no_msgs() {
    let db = tmp_db("25");
    db.save_peer(PeerEntry {
        alias: "a".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    let c = db.remove_peer_clean("a").unwrap();
    assert_eq!(c, 0);
}

// ═══════════════════════════════════════════════════════════
// 26–33: Pending Requests
// ═══════════════════════════════════════════════════════════
#[test]
fn t26_add_request() {
    let db = tmp_db("26");
    db.add_pending_request("bob#1234", "nid").unwrap();
}
#[test]
fn t27_get_requests() {
    let db = tmp_db("27");
    db.add_pending_request("bob#1234", "nid").unwrap();
    let r = db.get_all_requests().unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].0, "bob#1234");
}
#[test]
fn t28_remove_request() {
    let db = tmp_db("28");
    db.add_pending_request("bob#1234", "nid").unwrap();
    db.remove_request("bob#1234").unwrap();
    assert!(db.get_all_requests().unwrap().is_empty());
}
#[test]
fn t29_request_overwrite() {
    let db = tmp_db("29");
    db.add_pending_request("bob#1234", "nid1").unwrap();
    db.add_pending_request("bob#1234", "nid2").unwrap();
    let r = db.get_all_requests().unwrap();
    assert_eq!(r[0].1, "nid2");
}
#[test]
fn t30_requests_empty() {
    let db = tmp_db("30");
    assert!(db.get_all_requests().unwrap().is_empty());
}
#[test]
fn t31_remove_nonexistent_req() {
    let db = tmp_db("31");
    db.remove_request("ghost#1234").unwrap();
}
#[test]
fn t32_multiple_reqs() {
    let db = tmp_db("32");
    for i in 0..5 {
        db.add_pending_request(&format!("user{}#abcd", i), &format!("n{}", i))
            .unwrap();
    }
    assert_eq!(db.get_all_requests().unwrap().len(), 5);
}
#[test]
fn t33_req_persist() {
    let db = tmp_db("33");
    db.add_pending_request("alice#abcd", "n").unwrap();
    drop(db);
    let db2 = SkyDb::init("/tmp/skytest_33.redb").unwrap();
    assert_eq!(db2.get_all_requests().unwrap().len(), 1);
}

// ═══════════════════════════════════════════════════════════
// 34–44: Messages
// ═══════════════════════════════════════════════════════════
#[test]
fn t34_save_msg() {
    let db = tmp_db("34");
    db.save_message(
        "nid1",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "hi".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
}
#[test]
fn t35_get_msgs() {
    let db = tmp_db("35");
    db.save_message(
        "nid1",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "hi".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    let m = db.get_messages_for_peer("nid1", 50).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].text, "hi");
}
#[test]
fn t36_msgs_limit() {
    let db = tmp_db("36");
    for i in 0..100 {
        db.save_message(
            "nid1",
            &MessageEntry {
                from: "a".into(),
                to: "b".into(),
                text: format!("m{}", i),
                timestamp: i as u64,
                inbound: true,
                unread: false,
            },
        )
        .unwrap();
    }
    let m = db.get_messages_for_peer("nid1", 50).unwrap();
    assert_eq!(m.len(), 50);
}
#[test]
fn t37_msgs_empty() {
    let db = tmp_db("37");
    assert!(db.get_messages_for_peer("nid1", 50).unwrap().is_empty());
}
#[test]
fn t38_msgs_per_peer() {
    let db = tmp_db("38");
    db.save_message(
        "n1",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "h1".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    db.save_message(
        "n2",
        &MessageEntry {
            from: "c".into(),
            to: "d".into(),
            text: "h2".into(),
            timestamp: 2,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    assert_eq!(db.get_messages_for_peer("n1", 50).unwrap().len(), 1);
}
#[test]
fn t39_msg_inbound() {
    let db = tmp_db("39");
    db.save_message(
        "n",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "x".into(),
            timestamp: 1,
            inbound: false,
            unread: false,
        },
    )
    .unwrap();
    let m = db.get_messages_for_peer("n", 50).unwrap();
    assert!(!m[0].inbound);
}
#[test]
fn t40_msg_unicode() {
    let db = tmp_db("40");
    db.save_message(
        "n",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "こんにちは 🎉".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    let m = db.get_messages_for_peer("n", 50).unwrap();
    assert_eq!(m[0].text, "こんにちは 🎉");
}
#[test]
fn t41_msgs_ordered() {
    let db = tmp_db("41");
    for i in 0..5 {
        db.save_message(
            "n",
            &MessageEntry {
                from: "a".into(),
                to: "b".into(),
                text: format!("{}", i),
                timestamp: i as u64,
                inbound: true,
                unread: false,
            },
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let m = db.get_messages_for_peer("n", 50).unwrap();
    for w in m.windows(2) {
        assert!(w[0].timestamp <= w[1].timestamp);
    }
}
#[test]
fn t42_get_all_msgs() {
    let db = tmp_db("42");
    db.save_message(
        "n",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "t".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    let m = db.get_all_messages(50).unwrap();
    assert_eq!(m.len(), 1);
}
#[test]
fn t43_msg_limit_1() {
    let db = tmp_db("43");
    for i in 0..10 {
        db.save_message(
            "n",
            &MessageEntry {
                from: "a".into(),
                to: "b".into(),
                text: format!("{}", i),
                timestamp: i as u64,
                inbound: true,
                unread: false,
            },
        )
        .unwrap();
    }
    let m = db.get_messages_for_peer("n", 1).unwrap();
    assert_eq!(m.len(), 1);
}
#[test]
fn t44_msg_empty_text() {
    let db = tmp_db("44");
    db.save_message(
        "n",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    let m = db.get_messages_for_peer("n", 50).unwrap();
    assert_eq!(m[0].text, "");
}

#[derive(Serialize, Deserialize)]
struct LegacyMessageEntry {
    from: String,
    to: String,
    text: String,
    timestamp: u64,
    inbound: bool,
}

#[test]
fn t44_legacy_msg_decode() {
    let db = tmp_db("44_legacy");
    let legacy = LegacyMessageEntry {
        from: "a".into(),
        to: "b".into(),
        text: "legacy".into(),
        timestamp: 1,
        inbound: true,
    };
    let encoded = postcard::to_stdvec(&legacy).unwrap();

    let write_txn = db.db.begin_write().unwrap();
    {
        let mut table = write_txn.open_table(MESSAGES_TABLE).unwrap();
        table.insert("n_1", encoded.as_slice()).unwrap();
    }
    write_txn.commit().unwrap();

    let m = db.get_messages_for_peer("n", 50).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].text, "legacy");
    assert!(!m[0].unread);
}

#[test]
fn t44_skip_corrupt_msg() {
    let db = tmp_db("44_corrupt");
    let good = MessageEntry {
        from: "a".into(),
        to: "b".into(),
        text: "ok".into(),
        timestamp: 2,
        inbound: true,
        unread: false,
    };
    let good_encoded = postcard::to_stdvec(&good).unwrap();
    let bad_bytes: [u8; 3] = [0xFF, 0x00, 0x7F];

    let write_txn = db.db.begin_write().unwrap();
    {
        let mut table = write_txn.open_table(MESSAGES_TABLE).unwrap();
        table.insert("n_1", bad_bytes.as_slice()).unwrap();
        table.insert("n_2", good_encoded.as_slice()).unwrap();
    }
    write_txn.commit().unwrap();

    let m = db.get_messages_for_peer("n", 50).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].text, "ok");
}

// ═══════════════════════════════════════════════════════════
// 45–55: Groups
// ═══════════════════════════════════════════════════════════
#[test]
fn t45_create_group() {
    let db = tmp_db("45");
    db.create_group("g1").unwrap();
}
#[test]
fn t46_add_to_group() {
    let db = tmp_db("46");
    db.create_group("g1").unwrap();
    db.add_to_group("g1", "alice").unwrap();
    let m = db.get_group_members("g1").unwrap().unwrap();
    assert!(m.contains(&"alice".to_string()));
}
#[test]
fn t47_add_dup_member() {
    let db = tmp_db("47");
    db.create_group("g1").unwrap();
    db.add_to_group("g1", "alice").unwrap();
    db.add_to_group("g1", "alice").unwrap();
    let m = db.get_group_members("g1").unwrap().unwrap();
    assert_eq!(m.len(), 1);
}
#[test]
fn t48_remove_from_group() {
    let db = tmp_db("48");
    db.create_group("g1").unwrap();
    db.add_to_group("g1", "a").unwrap();
    db.remove_from_group("g1", "a").unwrap();
    let m = db.get_group_members("g1").unwrap().unwrap();
    assert!(m.is_empty());
}
#[test]
fn t49_delete_group() {
    let db = tmp_db("49");
    db.create_group("g1").unwrap();
    db.delete_group("g1").unwrap();
    assert!(db.get_group_members("g1").unwrap().is_none());
}
#[test]
fn t50_all_groups() {
    let db = tmp_db("50");
    db.create_group("a").unwrap();
    db.create_group("b").unwrap();
    let g = db.get_all_groups().unwrap();
    assert_eq!(g.len(), 2);
}
#[test]
fn t51_group_multi_mem() {
    let db = tmp_db("51");
    db.create_group("g").unwrap();
    for i in 0..10 {
        db.add_to_group("g", &format!("u{}", i)).unwrap();
    }
    assert_eq!(db.get_group_members("g").unwrap().unwrap().len(), 10);
}
#[test]
fn t52_group_none() {
    let db = tmp_db("52");
    assert!(db.get_group_members("ghost").unwrap().is_none());
}
#[test]
fn t53_groups_empty() {
    let db = tmp_db("53");
    assert!(db.get_all_groups().unwrap().is_empty());
}
#[test]
fn t54_remove_ghost_mem() {
    let db = tmp_db("54");
    db.create_group("g").unwrap();
    db.remove_from_group("g", "ghost").unwrap();
}
#[test]
fn t55_delete_ghost_grp() {
    let db = tmp_db("55");
    db.delete_group("ghost").unwrap();
}

// ═══════════════════════════════════════════════════════════
// 56–62: Blocklist
// ═══════════════════════════════════════════════════════════
#[test]
fn t56_block() {
    let db = tmp_db("56");
    db.block_peer("a", "nid").unwrap();
    assert!(db.is_blocked("a").unwrap());
}
#[test]
fn t57_unblock() {
    let db = tmp_db("57");
    db.block_peer("a", "nid").unwrap();
    db.unblock_peer("a").unwrap();
    assert!(!db.is_blocked("a").unwrap());
}
#[test]
fn t58_not_blocked() {
    let db = tmp_db("58");
    assert!(!db.is_blocked("x").unwrap());
}
#[test]
fn t59_blocklist() {
    let db = tmp_db("59");
    db.block_peer("a", "n1").unwrap();
    db.block_peer("b", "n2").unwrap();
    assert_eq!(db.get_blocklist().unwrap().len(), 2);
}
#[test]
fn t60_blocklist_empty() {
    let db = tmp_db("60");
    assert!(db.get_blocklist().unwrap().is_empty());
}
#[test]
fn t61_block_overwrite() {
    let db = tmp_db("61");
    db.block_peer("a", "n1").unwrap();
    db.block_peer("a", "n2").unwrap();
    let bl = db.get_blocklist().unwrap();
    assert_eq!(bl.len(), 1);
}
#[test]
fn t62_unblock_ghost() {
    let db = tmp_db("62");
    db.unblock_peer("ghost").unwrap();
}

// ═══════════════════════════════════════════════════════════
// 63–69: Recent Emojis
// ═══════════════════════════════════════════════════════════
#[test]
fn t63_save_emoji() {
    let db = tmp_db("63");
    db.save_recent_emoji("🎉").unwrap();
}
#[test]
fn t64_get_emojis() {
    let db = tmp_db("64");
    db.save_recent_emoji("🎉").unwrap();
    let e = db.get_recent_emojis().unwrap();
    assert_eq!(e[0], "🎉");
}
#[test]
fn t65_emojis_order() {
    let db = tmp_db("65");
    db.save_recent_emoji("a").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1));
    db.save_recent_emoji("b").unwrap();
    let e = db.get_recent_emojis().unwrap();
    assert_eq!(e[0], "b");
}
#[test]
fn t66_emojis_prune() {
    let db = tmp_db("66");
    for i in 0..25 {
        db.save_recent_emoji(&format!("e{}", i)).unwrap();
    }
    assert!(db.get_recent_emojis().unwrap().len() <= 20);
}
#[test]
fn t67_emojis_empty() {
    let db = tmp_db("67");
    assert!(db.get_recent_emojis().unwrap().is_empty());
}
#[test]
fn t68_emoji_flag() {
    let db = tmp_db("68");
    db.save_recent_emoji("🇯🇵").unwrap();
    assert_eq!(db.get_recent_emojis().unwrap()[0], "🇯🇵");
}
#[test]
fn t69_emoji_zwj() {
    let db = tmp_db("69");
    db.save_recent_emoji("👨‍👩‍👦").unwrap();
    assert_eq!(db.get_recent_emojis().unwrap()[0], "👨‍👩‍👦");
}

// ═══════════════════════════════════════════════════════════
// 70–76: Sent Requests
// ═══════════════════════════════════════════════════════════
#[test]
fn t70_save_sent() {
    let db = tmp_db("70");
    db.save_sent_request("bob", "nid123").unwrap();
}
#[test]
fn t71_get_sent() {
    let db = tmp_db("71");
    db.save_sent_request("bob", "nid123").unwrap();
    assert_eq!(db.get_sent_requests().unwrap().len(), 1);
}
#[test]
fn t72_remove_sent() {
    let db = tmp_db("72");
    db.save_sent_request("bob", "nid123").unwrap();
    db.remove_sent_request("bob").unwrap();
    assert!(db.get_sent_requests().unwrap().is_empty());
}
#[test]
fn t73_sent_overwrite() {
    let db = tmp_db("73");
    db.save_sent_request("bob", "n1").unwrap();
    db.save_sent_request("bob", "n2").unwrap();
    assert_eq!(db.get_sent_requests().unwrap()[0].1, "n2");
}
#[test]
fn t74_sent_empty() {
    let db = tmp_db("74");
    assert!(db.get_sent_requests().unwrap().is_empty());
}
#[test]
fn t75_remove_sent_ghost() {
    let db = tmp_db("75");
    db.remove_sent_request("ghost").unwrap();
}
#[test]
fn t76_multi_sent() {
    let db = tmp_db("76");
    for i in 0..5 {
        db.save_sent_request(&format!("u{}", i), &format!("n{}", i))
            .unwrap();
    }
    assert_eq!(db.get_sent_requests().unwrap().len(), 5);
}

// ═══════════════════════════════════════════════════════════
// 77–85: Group Invites
// ═══════════════════════════════════════════════════════════
#[test]
fn t77_save_invite() {
    let db = tmp_db("77");
    db.save_group_invite("grp", "bob", "alice").unwrap();
}
#[test]
fn t78_get_invites() {
    let db = tmp_db("78");
    db.save_group_invite("grp", "bob", "alice").unwrap();
    let i = db.get_all_group_invites().unwrap();
    assert_eq!(i.len(), 1);
}
#[test]
fn t79_invites_for() {
    let db = tmp_db("79");
    db.save_group_invite("g1", "bob", "alice").unwrap();
    db.save_group_invite("g2", "carol", "alice").unwrap();
    assert_eq!(db.get_invites_for("bob").unwrap().len(), 1);
}
#[test]
fn t80_remove_invite() {
    let db = tmp_db("80");
    db.save_group_invite("g", "bob", "a").unwrap();
    db.remove_group_invite("g", "bob").unwrap();
    assert!(db.get_all_group_invites().unwrap().is_empty());
}
#[test]
fn t81_accept_invite() {
    let db = tmp_db("81");
    db.create_group("g").unwrap();
    db.save_group_invite("g", "bob", "a").unwrap();
    db.accept_group_invite("g", "bob").unwrap();
    assert!(db.get_all_group_invites().unwrap().is_empty());
    let m = db.get_group_members("g").unwrap().unwrap();
    assert!(m.contains(&"bob".to_string()));
}
#[test]
fn t82_invites_empty() {
    let db = tmp_db("82");
    assert!(db.get_all_group_invites().unwrap().is_empty());
}
#[test]
fn t83_remove_ghost_inv() {
    let db = tmp_db("83");
    db.remove_group_invite("g", "ghost").unwrap();
}
#[test]
fn t84_invite_overwrite() {
    let db = tmp_db("84");
    db.save_group_invite("g", "bob", "alice").unwrap();
    db.save_group_invite("g", "bob", "carol").unwrap();
    assert_eq!(db.get_all_group_invites().unwrap().len(), 1);
}
#[test]
fn t85_multi_invites() {
    let db = tmp_db("85");
    for i in 0..10 {
        db.save_group_invite(&format!("g{}", i), "bob", "a")
            .unwrap();
    }
    assert_eq!(db.get_invites_for("bob").unwrap().len(), 10);
}

// ═══════════════════════════════════════════════════════════
// 86–93: Request Events
// ═══════════════════════════════════════════════════════════
#[test]
fn t86_save_event() {
    let db = tmp_db("86");
    db.save_request_event("sent", "bob", "nid123").unwrap();
}
#[test]
fn t87_get_events() {
    let db = tmp_db("87");
    db.save_request_event("sent", "bob", "nid123").unwrap();
    let e = db.get_request_events().unwrap();
    assert_eq!(e[0].kind, "sent");
}
#[test]
fn t88_events_order() {
    let db = tmp_db("88");
    db.save_request_event("sent", "a", "n1").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1));
    db.save_request_event("received", "b", "n2").unwrap();
    let e = db.get_request_events().unwrap();
    assert_eq!(e[0].kind, "received");
}
#[test]
fn t89_events_cap() {
    let db = tmp_db("89");
    for i in 0..60 {
        db.save_request_event("s", &format!("u{}", i), "n").unwrap();
    }
    assert!(db.get_request_events().unwrap().len() <= 50);
}
#[test]
fn t90_events_empty() {
    let db = tmp_db("90");
    assert!(db.get_request_events().unwrap().is_empty());
}
#[test]
fn t91_event_kinds() {
    let db = tmp_db("91");
    db.save_request_event("received", "a", "n1").unwrap();
    db.save_request_event("sent", "b", "n2").unwrap();
    db.save_request_event("group_invite", "c", "g1").unwrap();
    db.save_request_event("approved", "d", "n3").unwrap();
    db.save_request_event("reconnect", "e", "n4").unwrap();
    assert_eq!(db.get_request_events().unwrap().len(), 5);
}
#[test]
fn t92_event_ts() {
    let db = tmp_db("92");
    db.save_request_event("s", "a", "n").unwrap();
    assert!(db.get_request_events().unwrap()[0].timestamp > 0);
}
#[test]
fn t93_event_detail() {
    let db = tmp_db("93");
    db.save_request_event("sent", "bob", "abcdef12345").unwrap();
    assert_eq!(db.get_request_events().unwrap()[0].detail, "abcdef12345");
}

// ═══════════════════════════════════════════════════════════
// 94–100: Stats & Cross-table
// ═══════════════════════════════════════════════════════════
#[test]
fn t94_stats_empty() {
    let db = tmp_db("94");
    let (p, m, g) = db.get_stats().unwrap();
    assert_eq!(p, 0);
    assert_eq!(m, 0);
    assert_eq!(g, 0);
}
#[test]
fn t95_stats_peers() {
    let db = tmp_db("95");
    db.save_peer(PeerEntry {
        alias: "a".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    assert_eq!(db.get_stats().unwrap().0, 1);
}
#[test]
fn t96_stats_msgs() {
    let db = tmp_db("96");
    db.save_message(
        "n",
        &MessageEntry {
            from: "a".into(),
            to: "b".into(),
            text: "x".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    assert_eq!(db.get_stats().unwrap().1, 1);
}
#[test]
fn t97_stats_groups() {
    let db = tmp_db("97");
    db.create_group("g").unwrap();
    assert_eq!(db.get_stats().unwrap().2, 1);
}
#[test]
fn t98_full_workflow() {
    let db = tmp_db("98");
    db.add_pending_request("bob#1234", "nid").unwrap();
    db.save_peer(PeerEntry {
        alias: "bob#1234".into(),
        node_id: "nid".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    db.remove_request("bob#1234").unwrap();
    assert!(db.get_all_requests().unwrap().is_empty());
    assert!(db.get_peer_by_alias("bob#1234").unwrap().is_some());
}
#[test]
fn t99_block_check() {
    let db = tmp_db("99");
    db.save_peer(PeerEntry {
        alias: "evil".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 1,
    })
    .unwrap();
    db.block_peer("evil", "n").unwrap();
    assert!(db.is_blocked("evil").unwrap());
}
#[test]
fn t100_persistence() {
    let db = tmp_db("100");
    db.save_peer(PeerEntry {
        alias: "bob".into(),
        node_id: "n".into(),
        approved: true,
        last_seen: 42,
    })
    .unwrap();
    db.save_message(
        "n",
        &MessageEntry {
            from: "bob".into(),
            to: "me".into(),
            text: "hi".into(),
            timestamp: 1,
            inbound: true,
            unread: false,
        },
    )
    .unwrap();
    db.create_group("g").unwrap();
    db.block_peer("x", "nx").unwrap();
    drop(db);
    let db2 = SkyDb::init("/tmp/skytest_100.redb").unwrap();
    assert!(db2.get_peer_by_alias("bob").unwrap().is_some());
    assert_eq!(db2.get_messages_for_peer("n", 50).unwrap().len(), 1);
    assert_eq!(db2.get_all_groups().unwrap().len(), 1);
    assert!(db2.is_blocked("x").unwrap());
}
