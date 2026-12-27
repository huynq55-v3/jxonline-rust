//! Non-sellable Bot Card (`The Simbot`) and bot-bound travel talismans.
//!
//! Neither `Tho Dia Phu` (genre 5) nor `Than Hanh Phu` (6, 1, 1266) are granted
//! to new real characters by default in SHXT; simbots receive one of each as
//! non-sellable, non-droppable, non-tradable items so they can teleport quickly
//! when players call them on global/near chat (e.g. "lai day solo", "lap doi").

use std::sync::atomic::Ordering;

use jx_role::ItemData;

use crate::item::{ItemInstance, ITEM_GENRE_MAGIC, ITEM_GENRE_TOWNPORTAL};
use crate::listen::World;

pub const THAN_HANH_PHU_DETAIL: u16 = 1;
pub const THAN_HANH_PHU_PARTICULAR: u16 = 1266;

pub const BOT_CARD_DETAIL: u16 = 1;
pub const BOT_CARD_PARTICULAR: u16 = 9999;

/// True for `Tho Dia Phu`, `Than Hanh Phu`, or `The Simbot`.
/// These items cannot be sold, dropped, or traded out by bots.
pub fn is_bot_bound_data(item: &ItemData) -> bool {
    item.genre == ITEM_GENRE_TOWNPORTAL
        || (item.genre == ITEM_GENRE_MAGIC
            && item.detail == THAN_HANH_PHU_DETAIL
            && item.particular == THAN_HANH_PHU_PARTICULAR)
        || (item.genre == ITEM_GENRE_MAGIC
            && item.detail == BOT_CARD_DETAIL
            && item.particular == BOT_CARD_PARTICULAR)
}

/// True for `Tho Dia Phu`, `Than Hanh Phu`, or `The Simbot` (`ItemInstance`).
pub fn is_bot_bound_instance(item: &ItemInstance) -> bool {
    item.genre == ITEM_GENRE_TOWNPORTAL
        || (item.genre == ITEM_GENRE_MAGIC
            && item.detail == THAN_HANH_PHU_DETAIL
            && item.particular == THAN_HANH_PHU_PARTICULAR)
        || (item.genre == ITEM_GENRE_MAGIC
            && item.detail == BOT_CARD_DETAIL
            && item.particular == BOT_CARD_PARTICULAR)
}

/// True when `item` is the non-sellable `The Simbot` card.
pub fn is_bot_card(item: &ItemInstance) -> bool {
    item.genre == ITEM_GENRE_MAGIC
        && item.detail == BOT_CARD_DETAIL
        && item.particular == BOT_CARD_PARTICULAR
}

fn bound_stub(
    uid: u32,
    name: &str,
    genre: u8,
    detail: u16,
    particular: u16,
    icon: &str,
) -> ItemInstance {
    ItemInstance {
        uid,
        name: name.to_string(),
        genre,
        count: 1,
        detail,
        particular,
        series: 0,
        level: 1,
        req_level: 1,
        req_sex: None,
        req_str: 0,
        req_dex: 0,
        req_vit: 0,
        req_eng: 0,
        req_series: None,
        req_faction: None,
        quality: 0,
        price: 0, // non-sellable
        icon: icon.to_string(),
        obj_idx: 41,
        min_dmg: 0,
        max_dmg: 0,
        defense: 0,
        attack_rating_pct: 0,
        durability: -1,
        max_durability: 0,
        width: 1,
        height: 1,
        grid_x: u8::MAX,
        grid_y: u8::MAX,
        grid_tab: 0,
        gold_id: 0,
        gold_set_id: 0,
        gold_set_total: 0,
        ma_levels: [0; 6],
        magic_level_sum: 0,
        magic_times: Vec::new(),
        base_price: 0,
        magic: Vec::new(),
    }
}

/// Build the pair of bound travel talismans (`Tho Dia Phu`, `Than Hanh Phu`) for a bot.
pub fn make_bot_talismans(world: &World) -> Vec<ItemInstance> {
    let uid1 = world.next_uid.fetch_add(1, Ordering::Relaxed);
    let uid2 = world.next_uid.fetch_add(1, Ordering::Relaxed);
    let mut tdp = world
        .item_catalog
        .make_lua_item(ITEM_GENRE_TOWNPORTAL, 0, 0, 1, 0, uid1)
        .unwrap_or_else(|| {
            bound_stub(
                uid1,
                "Thổ Địa Phù",
                ITEM_GENRE_TOWNPORTAL,
                0,
                0,
                r"\spr\item\medecine\obj_item_portal.spr",
            )
        });
    tdp.price = 0;

    let mut thp = world
        .item_catalog
        .make_lua_item(
            ITEM_GENRE_MAGIC,
            THAN_HANH_PHU_DETAIL,
            THAN_HANH_PHU_PARTICULAR,
            1,
            0,
            uid2,
        )
        .unwrap_or_else(|| {
            bound_stub(
                uid2,
                "Thần Hành Phù",
                ITEM_GENRE_MAGIC,
                THAN_HANH_PHU_DETAIL,
                THAN_HANH_PHU_PARTICULAR,
                r"\spr\item\questkey\obj_item_cardg.spr",
            )
        });
    thp.price = 0;
    vec![tdp, thp]
}

/// Build a non-sellable `Thẻ Simbot` item (dedicated replacement for putting bot commands on Admin Card).
pub fn make_bot_card(world: &World) -> ItemInstance {
    let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
    bound_stub(
        uid,
        "Thẻ Simbot",
        ITEM_GENRE_MAGIC,
        BOT_CARD_DETAIL,
        BOT_CARD_PARTICULAR,
        r"\spr\item\questkey\obj_item_cardg.spr",
    )
}

/// Issue one non-sellable `Thẻ Simbot` plus the 2 default travel talismans
/// (`Thổ Địa Phù` and `Thần Hành Phù`) into `role.stats.bag` when simbot is enabled.
/// Returns `true` if any item was added.
pub fn issue_if_enabled(role: &mut crate::listen::Role, world: &World) -> bool {
    if role.is_simbot {
        return false;
    }
    let enabled = world
        .simbot
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|h| h.config.enabled))
        .unwrap_or(false);
    if !enabled {
        return false;
    }
    let mut changed = false;
    let has_card = role
        .stats
        .bag
        .iter()
        .chain(&role.stats.store_box)
        .any(is_bot_card);
    if !has_card {
        let card = make_bot_card(world);
        role.stats.bag.push(card);
        changed = true;
    }
    let has_tdp = role
        .stats
        .bag
        .iter()
        .chain(&role.stats.store_box)
        .any(|i| i.genre == ITEM_GENRE_TOWNPORTAL);
    let has_thp = role
        .stats
        .bag
        .iter()
        .chain(&role.stats.store_box)
        .any(|i| {
            i.genre == ITEM_GENRE_MAGIC
                && i.detail == THAN_HANH_PHU_DETAIL
                && i.particular == THAN_HANH_PHU_PARTICULAR
        });
    if !has_tdp || !has_thp {
        for item in make_bot_talismans(world) {
            let is_tdp = item.genre == ITEM_GENRE_TOWNPORTAL;
            if (is_tdp && !has_tdp) || (!is_tdp && !has_thp) {
                role.stats.bag.push(item);
                changed = true;
            }
        }
    }
    if changed {
        role.inv_dirty = true;
    }
    changed
}

/// Build the `ActiveDialog::Select` menu for `Thẻ Simbot` using the exact
/// `dlg_text` / `dlg_opt <idx> <label>` / `dlg_end` wire format expected by the client.
pub fn open_dialog_reply(role: &mut crate::listen::Role) -> String {
    let options = vec![
        ("Trạng thái Simbot".to_string(), "0".to_string()),
        ("Gọi 10 bot lại đây".to_string(), "1".to_string()),
        ("Tản bot về Ba Lăng Huyện".to_string(), "2".to_string()),
        ("Bot chat ngẫu nhiên (Thế giới)".to_string(), "3".to_string()),
        ("Xem vị trí bot".to_string(), "4".to_string()),
        ("Xem sổ cái kinh tế".to_string(), "5".to_string()),
        ("Bật Simbot".to_string(), "6".to_string()),
        ("Tắt Simbot".to_string(), "7".to_string()),
        ("Mời 1 bot lập tổ đội (PT)".to_string(), "8".to_string()),
        ("Thoát".to_string(), "close".to_string()),
    ];
    let mut out = String::from("dlg_text Thẻ Simbot - Điều khiển bot giả lập\n");
    for (idx, (label, _)) in options.iter().enumerate() {
        out.push_str(&format!("dlg_opt {idx} {label}\n"));
    }
    out.push_str("dlg_end\n");
    role.dialog = Some(crate::listen::ActiveDialog::Select {
        script: "simbot_card".to_string(),
        options,
    });
    out
}

/// Execute a Bot Card menu option by index (reusing `simbot::handle_gm_command`).
pub fn handle_bot_card_action(world: &World, caller_acct: &str, option: usize) -> String {
    match option {
        0 => crate::simbot::handle_gm_command(world, "status"),
        1 => crate::simbot::handle_gm_command(world, "gather 10"),
        2 => crate::simbot::handle_gm_command(world, "scatter"),
        3 => crate::simbot::handle_gm_command(world, "say"),
        4 => crate::simbot::handle_gm_command(world, "where"),
        5 => crate::simbot::handle_gm_command(world, "ledger"),
        6 => crate::simbot::handle_gm_command(world, "on"),
        7 => crate::simbot::handle_gm_command(world, "off"),
        8 => invite_nearest_bot_to_party(world, caller_acct),
        9 => "Đã đóng Thẻ Simbot.".to_string(),
        _ => "ok bot_card menu: 0=status 1=gather 2=scatter 3=say 4=where 5=ledger 6=on 7=off 8=pt 9=close"
            .to_string(),
    }
}

/// Invite the first online bot into `caller_acct`'s party (creating one if needed).
pub fn invite_nearest_bot_to_party(world: &World, caller_acct: &str) -> String {
    let bot_key = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts
            .iter()
            .find_map(|(k, a)| a.role.as_ref().is_some_and(|r| r.is_simbot).then(|| k.clone()))
    };
    let Some(bot_key) = bot_key else {
        return "fail no_bots_online".to_string();
    };
    let has_team = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts
            .get(caller_acct)
            .and_then(|a| a.role.as_ref())
            .is_some_and(|r| r.team_id != 0)
    };
    if !has_team {
        let mut empty = "".split_whitespace();
        let _ = crate::team::command(world, caller_acct, "create", &mut empty);
    }
    let bot_hash = crate::team::fnv1a(&bot_key).to_string();
    let mut inv_args = bot_hash.split_whitespace();
    let inv_res = crate::team::command(world, caller_acct, "invite", &mut inv_args);
    let caller_hash = crate::team::fnv1a(caller_acct).to_string();
    let mut acc_args = caller_hash.split_whitespace();
    let acc_res = crate::team::command(world, &bot_key, "accept", &mut acc_args);
    format!("ok simbot pt bot={bot_key} invite=[{}] accept=[{}]", inv_res.trim(), acc_res.trim())
}

/// Detect call-to-action phrases in global/near chat (e.g. "lại đây solo", "lập đội", "pt")
/// and return how many bots should warp via `Thần Hành Phù` to the caller.
pub fn parse_chat_call_count(msg: &str) -> Option<usize> {
    let lower = msg.to_lowercase();
    if lower.contains("solo") || lower.contains("đánh nhau") || lower.contains("danh nhau") {
        Some(3)
    } else if lower.contains("lập đội")
        || lower.contains("lap doi")
        || lower.contains("lại đây")
        || lower.contains("lai day")
        || lower.contains(" pt")
        || lower == "pt"
    {
        Some(5)
    } else {
        None
    }
}

/// React to a real player's global/near chat message by summoning bots with `Thần Hành Phù`.
pub fn respond_to_player_chat(world: &World, msg: &str) -> Option<String> {
    let n = parse_chat_call_count(msg)?;
    Some(crate::simbot::handle_gm_command(world, &format!("gather {n}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listen::new_simbot_test_world;
    use crate::simbot::SimbotHost;
    use std::path::PathBuf;

    #[test]
    fn bot_bound_checks_block_talismans_and_bot_card() {
        let tdp = bound_stub(1, "Thổ Địa Phù", ITEM_GENRE_TOWNPORTAL, 0, 0, "");
        let thp = bound_stub(
            2,
            "Thần Hành Phù",
            ITEM_GENRE_MAGIC,
            THAN_HANH_PHU_DETAIL,
            THAN_HANH_PHU_PARTICULAR,
            "",
        );
        let card = bound_stub(
            3,
            "Thẻ Simbot",
            ITEM_GENRE_MAGIC,
            BOT_CARD_DETAIL,
            BOT_CARD_PARTICULAR,
            "",
        );
        let normal = bound_stub(4, "Nhan Thuong", 0, 0, 1, "");

        assert!(is_bot_bound_instance(&tdp));
        assert!(is_bot_bound_instance(&thp));
        assert!(is_bot_bound_instance(&card));
        assert!(is_bot_card(&card));
        assert!(!is_bot_bound_instance(&normal));
        assert_eq!(card.price, 0);
    }

    #[test]
    fn parse_chat_call_matches_solo_and_party_phrases() {
        assert_eq!(parse_chat_call_count("lại đây solo đi anh em"), Some(3));
        assert_eq!(parse_chat_call_count("ai lap doi train khong"), Some(5));
        assert_eq!(parse_chat_call_count("pt"), Some(5));
        assert_eq!(parse_chat_call_count("chao buoi sang"), None);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn bots_spawn_with_non_sellable_talismans_and_card_builds() {
        let host = SimbotHost::from_config_path(PathBuf::from("/tmp/jx-nonexistent-botcard.json"));
        let world = new_simbot_test_world(host);
        let talismans = make_bot_talismans(&world);
        assert_eq!(talismans.len(), 2);
        assert!(talismans.iter().all(|i| is_bot_bound_instance(i) && i.price == 0));
        let card = make_bot_card(&world);
        assert!(is_bot_card(&card) && card.price == 0);
    }
}
