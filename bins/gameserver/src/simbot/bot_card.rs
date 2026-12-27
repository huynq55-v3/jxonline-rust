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
/// Only GM accounts get them: the card controls every bot on the server.
/// `enabled` is [`crate::simbot::is_enabled`]: read it before you lock `accounts`.
/// Returns `true` if any item was added.
pub fn issue_if_enabled(role: &mut crate::listen::Role, world: &World, acct: &str, enabled: bool) -> bool {
    if !enabled || role.is_simbot || !crate::simbot::is_gm_account(world, acct) {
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

/// Execute a Bot Card menu option by index (reusing `simbot::handle_gm_command`). GM only.
pub fn handle_bot_card_action(world: &World, caller_acct: &str, option: usize) -> String {
    if !crate::simbot::is_gm_account(world, caller_acct) {
        return "fail bot_card_denied".to_string();
    }
    let gm = |cmd: &str| crate::simbot::handle_gm_command_from(world, Some(caller_acct), cmd);
    match option {
        0 => gm("status"),
        1 => gm("gather 10"),
        2 => gm("scatter"),
        3 => gm("say"),
        4 => gm("where"),
        5 => gm("ledger"),
        6 => gm("on"),
        7 => gm("off"),
        8 => invite_nearest_bot_to_party(world, caller_acct),
        9 => "Đã đóng Thẻ Simbot.".to_string(),
        _ => "ok bot_card menu: 0=status 1=gather 2=scatter 3=say 4=where 5=ledger 6=on 7=off 8=pt 9=close"
            .to_string(),
    }
}

/// Invite the nearest bot without a party, with the same commands as two players.
/// `team_invite` makes the party when `caller_acct` has none.
pub fn invite_nearest_bot_to_party(world: &World, caller_acct: &str) -> String {
    let nearest = {
        let accounts = world.accounts.lock().expect("accounts");
        let Some(me) = accounts.get(caller_acct).and_then(|a| a.role.as_ref()) else {
            return "fail enter first".to_string();
        };
        accounts
            .iter()
            .filter_map(|(k, a)| Some((k, a.role.as_ref()?)))
            .filter(|(_, r)| {
                r.is_simbot
                    && r.team_id == 0
                    && crate::team::around((me.world, me.x, me.y), (r.world, r.x, r.y))
            })
            .min_by_key(|(k, r)| {
                let (dx, dy) = ((r.x - me.x) as i64, (r.y - me.y) as i64);
                (dx * dx + dy * dy, k.as_str())
            })
            .map(|(k, r)| (k.clone(), r.name.clone()))
    };
    let Some((bot_key, bot_name)) = nearest else {
        return "fail no_bot_near".to_string();
    };
    let team = |acct: &str, verb: &str, args: String| {
        crate::team::command(world, acct, verb, &mut args.split_whitespace())
    };
    let invited = team(caller_acct, "team_invite", crate::team::fnv1a(&bot_key).to_string());
    if let Some(code) = invited.lines().find(|l| l.starts_with("fail ")) {
        return code.to_string();
    }
    // The reply holds queued lines of the caller. The card shows one line only, so queue them again.
    if let Some(me) = world
        .accounts
        .lock()
        .expect("accounts")
        .get_mut(caller_acct)
        .and_then(|a| a.role.as_mut())
    {
        let lines = invited.lines().filter(|l| *l != "ok team_invite").map(str::to_string);
        me.pending_events.splice(0..0, lines);
    }
    let answer = team(&bot_key, "team_reply", format!("{} 1", crate::team::fnv1a(caller_acct)));
    match answer.lines().find(|l| l.starts_with("fail ")) {
        Some(code) => code.to_string(),
        None => format!("ok simbot pt bot={bot_name}"),
    }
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

/// React to a GM's global/near chat message by summoning bots with `Thần Hành Phù`.
/// Chat of other players never moves bots.
pub fn respond_to_player_chat(world: &World, acct: &str, msg: &str) -> Option<String> {
    if !crate::simbot::is_gm_account(world, acct) {
        return None;
    }
    let n = parse_chat_call_count(msg)?;
    Some(crate::simbot::handle_gm_command_from(world, Some(acct), &format!("gather {n}")))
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

    /// A world with 3 online bots, one GM (`gm`) and one normal player (`player1`).
    fn world_with_gm_and_player(tag: &str) -> (World, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jx-gs-botcard-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("config.json");
        std::fs::write(
            &cfg,
            format!(
                r#"{{"enabled": false, "data_dir": "{}", "online_min": 1, "online_max": 20, "target_online": 3}}"#,
                dir.display()
            ),
        )
        .unwrap();
        let world = new_simbot_test_world(SimbotHost::from_config_path(cfg));
        for (n, acct) in ["gm", "player1"].into_iter().enumerate() {
            let mut role = crate::simbot::birth::build_role(
                &world,
                &jx_simbot::BotProfile::new(900 + n as u32, acct.into(), "d".into(), "wudang".into()),
                None,
            );
            role.is_simbot = false;
            role.stats.bag.clear();
            world.accounts.lock().unwrap().insert(
                acct.into(),
                crate::listen::Account {
                    password: "x".into(),
                    role: Some(role),
                    active_session: Some(1),
                },
            );
        }
        let on = crate::simbot::handle_gm_command(&world, "on");
        assert!(on.contains("enabled=true online=3"), "{on}");
        (world, dir)
    }

    fn run(world: &World, acct: &str, cmd: &str) -> String {
        crate::listen::commands::command(cmd, &mut Some(acct.to_string()), 1, world)
    }

    fn give_card(world: &World, acct: &str) -> u32 {
        let card = make_bot_card(world);
        let uid = card.uid;
        let mut accounts = world.accounts.lock().unwrap();
        accounts.get_mut(acct).unwrap().role.as_mut().unwrap().stats.bag.push(card);
        uid
    }

    fn bot_positions(world: &World) -> Vec<(String, i32, i32, i32)> {
        let mut v: Vec<_> = world
            .accounts
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(k, a)| a.role.as_ref().filter(|r| r.is_simbot).map(|r| (k.clone(), r.world, r.x, r.y)))
            .collect();
        v.sort();
        v
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn bot_card_is_issued_to_gm_only() {
        let (world, dir) = world_with_gm_and_player("issue");
        for (acct, expected) in [("gm", true), ("player1", false)] {
            let mut role = world.accounts.lock().unwrap().get_mut(acct).unwrap().role.take().unwrap();
            assert_eq!(issue_if_enabled(&mut role, &world, acct, true), expected, "{acct}");
            assert_eq!(role.stats.bag.iter().any(is_bot_card), expected, "{acct}");
            assert_eq!(role.stats.bag.is_empty(), !expected, "{acct}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn bot_card_menu_works_for_gm_only() {
        let (world, dir) = world_with_gm_and_player("menu");

        // A card that a normal player already owns does not open.
        let uid = give_card(&world, "player1");
        let out = run(&world, "player1", &format!("useitem {uid}"));
        assert_eq!(out, "fail bot_card_denied\n");

        // A menu that is already open cannot turn off the bots either.
        {
            let mut accounts = world.accounts.lock().unwrap();
            open_dialog_reply(accounts.get_mut("player1").unwrap().role.as_mut().unwrap());
        }
        let out = run(&world, "player1", "choose 7");
        assert!(out.contains("fail bot_card_denied"), "{out}");
        assert_eq!(bot_positions(&world).len(), 3);

        let uid = give_card(&world, "gm");
        let out = run(&world, "gm", &format!("useitem {uid}"));
        assert!(out.starts_with("dlg_text "), "{out}");
        let out = run(&world, "gm", "choose 7");
        assert!(out.contains("enabled=false online=0"), "{out}");
        assert!(bot_positions(&world).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn chat_call_moves_bots_for_gm_only() {
        let (world, dir) = world_with_gm_and_player("chat");
        for a in world.accounts.lock().unwrap().values_mut() {
            let r = a.role.as_mut().unwrap();
            if !r.is_simbot {
                (r.x, r.y) = (9000, 9000);
            }
        }
        let before = bot_positions(&world);
        let out = run(&world, "player1", "say near lại đây");
        assert!(out.ends_with("ok say\n"), "{out}");
        assert_eq!(bot_positions(&world), before);

        let out = run(&world, "gm", "say near lại đây");
        assert!(out.ends_with("ok say\n"), "{out}");
        assert_ne!(bot_positions(&world), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn normal_player_can_still_invite_a_bot() {
        let (world, dir) = world_with_gm_and_player("party");
        let (bot, w, x, y) = bot_positions(&world)[0].clone();
        {
            let mut accounts = world.accounts.lock().unwrap();
            let me = accounts.get_mut("player1").unwrap().role.as_mut().unwrap();
            (me.world, me.x, me.y) = (w, x, y);
        }
        let out = run(&world, "player1", &format!("team_invite {}", crate::team::fnv1a(&bot)));
        assert!(!out.contains("fail"), "{out}");
        crate::simbot::tick(&world, 6);
        let teams = world.teams.lock().unwrap();
        let people = teams.team_of("player1").expect("team").people();
        assert!(people.iter().any(|p| **p == *bot), "{people:?}");
        drop(teams);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn place(world: &World, acct: &str, pos: (i32, i32, i32)) {
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
        (r.world, r.x, r.y) = pos;
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn bot_card_invites_the_nearest_bot() {
        let (world, dir) = world_with_gm_and_player("invite");
        place(&world, "gm", (53, 5000, 5000));
        place(&world, "simbot:1", (53, 5300, 5000));
        place(&world, "simbot:2", (53, 5050, 5000));
        place(&world, "simbot:3", (78, 5000, 5000));

        let out = handle_bot_card_action(&world, "gm", 8);
        assert!(out.starts_with("ok simbot pt "), "{out}");
        let people = world.teams.lock().unwrap().team_of("gm").expect("team").people();
        assert_eq!(people, ["gm", "simbot:2"]);
        // The client of the GM still gets the party lines.
        let events = world.accounts.lock().unwrap()["gm"].role.as_ref().unwrap().pending_events.clone();
        assert!(events.iter().any(|l| l.starts_with("team_begin ")), "{events:?}");

        // A bot on another map is never invited.
        place(&world, "gm", (99, 5000, 5000));
        assert_eq!(handle_bot_card_action(&world, "gm", 8), "fail no_bot_near");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn gather_brings_bots_to_the_gm_who_called() {
        let (world, dir) = world_with_gm_and_player("gather");
        // Many other players: the old code took the first one of a hash map.
        for n in 0..20 {
            let mut role = world.accounts.lock().unwrap().get_mut("player1").unwrap().role.take().unwrap();
            role.world = 78;
            let clone = crate::simbot::birth::build_role(
                &world,
                &jx_simbot::BotProfile::new(950 + n, format!("p{n}"), "d".into(), "wudang".into()),
                None,
            );
            let mut accounts = world.accounts.lock().unwrap();
            accounts.get_mut("player1").unwrap().role = Some(role);
            accounts.insert(
                format!("other{n}"),
                crate::listen::Account {
                    password: "x".into(),
                    role: Some(crate::listen::Role { is_simbot: false, world: 78, ..clone }),
                    active_session: Some(1),
                },
            );
        }
        for (n, call) in ["card", "chat"].into_iter().enumerate() {
            let here = (60 + n as i32, 7000, 7000);
            place(&world, "gm", here);
            if call == "card" {
                handle_bot_card_action(&world, "gm", 1);
            } else {
                run(&world, "gm", "say near lại đây");
            }
            for (bot, w, x, y) in bot_positions(&world) {
                assert_eq!(w, here.0, "{call} {bot}");
                assert!((x - here.1).abs() <= 300 && (y - here.2).abs() <= 300, "{call} {bot} {x},{y}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
