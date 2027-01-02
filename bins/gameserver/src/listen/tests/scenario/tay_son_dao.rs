//! Scenario headless kiểm chứng Tây Sơn đảo (342) (#380):
//! lối vào SHXT 2005 (`Uworld1064`, `GiveItemUI` 100 Mật đồ thần bí), vào/ra không dùng lệnh GM,
//! chặn Thổ Địa Phù trên đảo, trap chuyển trạng thái chiến đấu, quái cấp 95 hồi sinh đúng chỗ,
//! và hồi sinh người chơi về Tây Sơn thôn (`rev_pos = (175, 1)`).

use super::*;
use crate::combat::{build_npcs, tick_npcs, NpcState, NpcTemplateTable};
use crate::lua_vm::{push_give_items, run_script, run_script_with_arg, LuaDialog, ScriptPlayerView};
use crate::region::load_map;
use crate::world::load_worlds;

const BUXING: &str = r"\script\江南区\西山村\npc\npc_buxingrenshi.lua";
const XIAOER: &str = r"\script\江南区\西山村\npc\npc_xishanxiaoer.lua";
const BOATMAN: &str = r"\script\江南区\金山岛\npc\boatman.lua";
const TRAP_R: &str = r"\script\江南区\金山岛\trap\changestate1.lua";
const TRAP_L: &str = r"\script\江南区\金山岛\trap\changestate2.lua";

fn make_map_scroll(catalog: &ItemCatalog, uid: u32, count: u16) -> ItemInstance {
    let mut it = catalog
        .make_lua_item(6, 1, 196, 1, 0, uid)
        .expect("magicscript 6,1,196 (Mật đồ thần bí)");
    it.count = count;
    it
}

fn make_wrong_item(catalog: &ItemCatalog, uid: u32) -> ItemInstance {
    catalog
        .make_lua_item(6, 1, 197, 1, 0, uid)
        .expect("magicscript 6,1,197")
}

fn player_view(world: &World, acct: &str) -> ScriptPlayerView {
    let accounts = world.accounts.lock().unwrap();
    let r = accounts[acct].role.as_ref().unwrap();
    ScriptPlayerView {
        name: r.name.clone(),
        team: Default::default(),
        world: r.world,
        x: r.x,
        y: r.y,
        stats: r.stats.clone(),
    }
}

fn apply_view(world: &World, acct: &str, pv: ScriptPlayerView) {
    let mut accounts = world.accounts.lock().unwrap();
    let r = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
    r.world = pv.world;
    r.x = pv.x;
    r.y = pv.y;
    r.stats = pv.stats;
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_son_dao_342_entry_combat_respawn_and_exit_scenario() {
    let Some(mut sc) = ScenarioWorld::from_server_data(175) else {
        return;
    };
    let mut report = ScenarioReport::new("Tây Sơn đảo (342): lối vào SHXT 2005, quái cấp 95, hồi sinh và lối ra (#380)");

    // Nạp map 342 thật và điểm hồi sinh thật từ data/server.
    let (rev_map, default_rev, loaded_342, live_npcs) = {
        let root = sc.world.root.lock().unwrap();
        let (revs, def_rev) = load_revive_positions(&root);
        let worlds = load_worlds(&root);
        let slot_342 = worlds.iter().find(|w| w.id == 342).expect("map 342");
        let map_342 = load_map(&root, slot_342).expect("load_map 342");
        let templates = jx_legacy_loader::load_npc_templates(&root);
        let npcs = build_npcs(&root, std::slice::from_ref(&map_342), &templates);
        (revs, def_rev, map_342, npcs)
    };
    let world_coords: HashMap<i32, (i32, i32)> =
        [(80, (1369 * 32, 3369 * 32)), (175, (53440, 101440)), (342, (1177 * 32, 2410 * 32))]
            .into_iter()
            .collect();

    let mut cfg = PlayerCfg::new("p380", "KhachTaySon");
    cfg.level = 99;
    cfg.fight_state = 0;
    sc.spawn_player(cfg);
    sc.with_role_mut("p380", |r| {
        r.stats.rev_pos = (175, 1);
        r.stats.cash = 499;
    });

    // Cấp dữ liệu revive map, NPC map 342 thật và danh sách map đã nạp vào ScenarioWorld.
    let mut w = sc.world;
    w.revive_positions = rev_map;
    w.default_revive = default_rev;
    *w.npcs.lock().unwrap() = live_npcs;
    w.real_regions.insert(342, loaded_342.real_regions.clone());
    w.loaded_worlds.insert(342, (1177 * 32, 2410 * 32));
    w.loaded_worlds.insert(175, (53440, 101440));
    w.loaded_worlds.insert(80, (1369 * 32, 3369 * 32));
    sc.world = w;

    // 1. Chặn cấp < 100 tại Bất Tỉnh Nhân Sĩ.
    {
        let mut pv = player_view(&sc.world, "p380");
        let root = sc.world.root.lock().unwrap();
        let out = run_script(&root, &sc.world.player_tables, &world_coords, BUXING, "main", &mut pv).unwrap();
        let blocked = matches!(out.dialog, Some(LuaDialog::Select { ref options, .. }) if !options.iter().any(|(_, cb)| cb == "task002"))
            && pv.stats.tasks.get(&1064).copied().unwrap_or(0) == 0;
        drop(root);
        apply_view(&sc.world, "p380", pv);
        report.record(
            "1. Chặn cấp 99 tại Bất Tỉnh Nhân Sĩ",
            "Không hiện task002, task 1064 == 0",
            if blocked { "Bị chặn đúng" } else { "Lọt" },
            blocked,
            "",
        );
    }

    // 2. Cấp 100 nhận Uworld1064 -> nộp sai / 99 / 101 bị từ chối, nộp đúng 60+39+1 = 100 được duyệt.
    sc.with_role_mut("p380", |r| {
        r.stats.level = 100;
        // Đẩy thẳng từng chồng riêng vào túi (không dùng `add_to_bag` để tránh tự gộp chồng).
        for (idx, mut it) in [
            make_wrong_item(&sc.world.item_catalog, 9001),
            make_map_scroll(&sc.world.item_catalog, 9002, 60),
            make_map_scroll(&sc.world.item_catalog, 9003, 39),
            make_map_scroll(&sc.world.item_catalog, 9004, 1),
            make_map_scroll(&sc.world.item_catalog, 9005, 1),
        ]
        .into_iter()
        .enumerate()
        {
            it.grid_tab = 0;
            it.grid_x = idx as u8;
            it.grid_y = 0;
            r.stats.bag.push(it);
        }
    });
    {
        let mut pv = player_view(&sc.world, "p380");
        let root = sc.world.root.lock().unwrap();
        run_script(&root, &sc.world.player_tables, &world_coords, BUXING, "task003", &mut pv).unwrap();
        assert_eq!(pv.stats.tasks.get(&1064).copied(), Some(1));

        // Sai vật phẩm.
        let _g = push_give_items(vec![9001]);
        run_script_with_arg(&root, &sc.world.player_tables, &world_coords, BUXING, "juanzhou", 1, &mut pv).unwrap();
        drop(_g);
        let rej_wrong = pv.stats.tasks.get(&1064).copied() == Some(1);

        // Thiếu (60 + 39 = 99).
        let _g = push_give_items(vec![9002, 9003]);
        run_script_with_arg(&root, &sc.world.player_tables, &world_coords, BUXING, "juanzhou", 2, &mut pv).unwrap();
        drop(_g);
        let rej_99 = pv.stats.tasks.get(&1064).copied() == Some(1);

        // Dư (60 + 39 + 1 + 1 = 101).
        let _g = push_give_items(vec![9002, 9003, 9004, 9005]);
        run_script_with_arg(&root, &sc.world.player_tables, &world_coords, BUXING, "juanzhou", 4, &mut pv).unwrap();
        drop(_g);
        let rej_101 = pv.stats.tasks.get(&1064).copied() == Some(1);

        // Đúng 100 qua 3 chồng (60 + 39 + 1).
        let _g = push_give_items(vec![9002, 9003, 9004]);
        run_script_with_arg(&root, &sc.world.player_tables, &world_coords, BUXING, "juanzhou", 3, &mut pv).unwrap();
        drop(_g);
        let ok_100 = pv.stats.tasks.get(&1064).copied() == Some(2)
            && !pv.stats.bag.iter().any(|it| matches!(it.uid, 9002 | 9003 | 9004))
            && pv.stats.bag.iter().any(|it| it.uid == 9005);
        drop(root);
        apply_view(&sc.world, "p380", pv);
        let passed = rej_wrong && rej_99 && rej_101 && ok_100;
        report.record(
            "2. Kiểm GiveItemUI 100 Mật đồ (6,1,196)",
            "Từ chối sai/99/101, nhận đúng 60+39+1 -> task 1064=2",
            format!("wrong={rej_wrong}, 99={rej_99}, 101={rej_101}, 100={ok_100}"),
            passed,
            "",
        );
    }

    // 3. Tây Sơn Tiểu Nhị đưa vào map 342 (không lệnh GM), bật DisabledUseTownP(1) và SetRevPos(175, 1).
    {
        let mut pv = player_view(&sc.world, "p380");
        let root = sc.world.root.lock().unwrap();
        run_script(&root, &sc.world.player_tables, &world_coords, XIAOER, "task006", &mut pv).unwrap();
        assert_eq!(pv.stats.tasks.get(&1064).copied(), Some(3));
        run_script(&root, &sc.world.player_tables, &world_coords, XIAOER, "task007", &mut pv).unwrap();
        drop(root);
        let entered = (pv.world, pv.x, pv.y) == (342, 1177 * 32, 2410 * 32)
            && pv.stats.fight_state == 1
            && pv.stats.disabled_use_town_p
            && pv.stats.rev_pos == (175, 1)
            && pv.stats.tasks.get(&1064).copied() == Some(0);
        apply_view(&sc.world, "p380", pv);
        report.record(
            "3. Vào Tây Sơn đảo (342) qua Tiểu Nhị",
            "world=342, fight=1, DisabledUseTownP=true, rev=(175,1)",
            if entered { "Đúng 100%" } else { "Sai trạng thái" },
            entered,
            "",
        );
    }

    // 4. Quái cấp 95 tồn tại, chết thì hồi sinh đúng tọa độ gốc.
    let (mob_id, spawn_x, spawn_y, mob_count, all_95) = {
        let mut npcs = sc.world.npcs.lock().unwrap();
        let mobs: Vec<_> = npcs.iter().filter(|n| n.world == 342 && n.kind == 0).collect();
        let count = mobs.len();
        let all_95 = !mobs.is_empty() && mobs.iter().all(|m| m.level == 95);
        let first_idx = npcs.iter().position(|n| n.world == 342 && n.kind == 0).expect("mob 342");
        let id = npcs[first_idx].id;
        let sx = npcs[first_idx].spawn_x;
        let sy = npcs[first_idx].spawn_y;
        npcs[first_idx].x = sx + 64;
        npcs[first_idx].y = sy + 64;
        npcs[first_idx].hp = 0;
        npcs[first_idx].state = NpcState::Dead { death_tick: 100, revive_at: 120 };
        (id, sx, sy, count, all_95)
    };
    {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let mut npcs = sc.world.npcs.lock().unwrap();
        let mut ground = sc.world.ground_items.lock().unwrap();
        let empty_obs: HashMap<jx_combat::lookup::CellKey, jx_data::Obstacles> = HashMap::new();
        let empty_safe: HashMap<i32, jx_combat::lookup::SafeCells> = HashMap::new();
        let empty_leaders: HashMap<String, String> = HashMap::new();
        let _ = tick_npcs(
            121,
            &mut accounts,
            &mut npcs,
            &sc.world.gold_templates,
            &sc.world.player_tables,
            &mut ground,
            &sc.world.next_uid,
            &empty_obs,
            &empty_safe,
            &empty_leaders,
        );
    }
    let respawn_ok = {
        let npcs = sc.world.npcs.lock().unwrap();
        let m = npcs.iter().find(|n| n.id == mob_id).unwrap();
        !matches!(m.state, NpcState::Dead { .. })
            && m.hp == m.hp_max
            && m.x == spawn_x
            && m.y == spawn_y
            && m.level == 95
    };
    report.record(
        "4. Quái map 342 cấp 95 & hồi sinh đúng chỗ",
        "mobs > 0, mọi quái cấp 95, hồi sinh tại (spawn_x, spawn_y)",
        format!("count={mob_count}, all_95={all_95}, respawn={respawn_ok}"),
        all_95 && respawn_ok,
        "",
    );

    // 5. Trap chuyển trạng thái chiến đấu trên đảo và điểm hồi sinh (175, 1).
    {
        let mut pv = player_view(&sc.world, "p380");
        let root = sc.world.root.lock().unwrap();
        pv.stats.fight_state = 1;
        run_script(&root, &sc.world.player_tables, &world_coords, TRAP_R, "main", &mut pv).unwrap();
        let r_off = pv.stats.fight_state == 0;
        run_script(&root, &sc.world.player_tables, &world_coords, TRAP_L, "main", &mut pv).unwrap();
        let l_on = pv.stats.fight_state == 1;
        drop(root);
        let rev_ok = sc.world.revive_positions.get(&(175, 1)).copied() == Some((53440, 101440));
        apply_view(&sc.world, "p380", pv);
        report.record(
            "5. Trap chiến đấu & RevivePos [175,1]",
            "changestate1/2 đổi fight_state 1<->0, rev=(53440,101440)",
            format!("r_off={r_off}, l_on={l_on}, rev_ok={rev_ok}"),
            r_off && l_on && rev_ok,
            "",
        );
    }

    // 6. Rời map 342 qua Thuyền Phu về Dương Châu (500 lượng, mở lại DisabledUseTownP(0)).
    {
        let mut pv = player_view(&sc.world, "p380");
        let root = sc.world.root.lock().unwrap();
        run_script(&root, &sc.world.player_tables, &world_coords, BOATMAN, "toyangzhou", &mut pv).unwrap();
        let blocked_499 = pv.world == 342 && pv.stats.cash == 499;
        pv.stats.cash = 500;
        run_script(&root, &sc.world.player_tables, &world_coords, BOATMAN, "toyangzhou", &mut pv).unwrap();
        drop(root);
        let left_ok = (pv.world, pv.x, pv.y) == (80, 1369 * 32, 3369 * 32)
            && pv.stats.cash == 0
            && !pv.stats.disabled_use_town_p;
        apply_view(&sc.world, "p380", pv);
        report.record(
            "6. Rời đảo qua Thuyền Phu (boatman.lua)",
            "499 lượng bị chặn; 500 lượng về (80,1369,3369), mở TownP",
            format!("blocked_499={blocked_499}, left_ok={left_ok}"),
            blocked_499 && left_ok,
            "",
        );
    }

    println!("\n{}", report.to_markdown());
    report.assert_all_passed();
}
