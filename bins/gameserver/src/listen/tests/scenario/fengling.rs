use super::*;
use crate::listen::commands::tick_system_time_tasks_at;
use std::sync::mpsc;

fn spawn_boatman_npc(sc: &ScenarioWorld, id: u32, name: &str, script: &str) {
    let mut npc = test_npc(336, id, 1646 * 32, 3233 * 32, name);
    npc.kind = 3; // dialog NPC
    npc.script = script.to_string();
    sc.world.npcs.lock().unwrap().push(npc);
}

fn give_bag_item(
    sc: &ScenarioWorld,
    acct: &str,
    genre: u8,
    detail: u16,
    particular: u16,
    count: u16,
) -> u32 {
    let uid = sc.world.next_uid.fetch_add(1, Ordering::Relaxed);
    let mut item = sc
        .world
        .item_catalog
        .make_lua_item(genre, detail, particular, 1, 0, uid)
        .unwrap_or_else(|| ItemInstance {
            uid,
            name: format!("Item({genre},{detail},{particular})"),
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
            price: 0,
            icon: String::new(),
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
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: Vec::new(),
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
    item.count = count;
    sc.with_role_mut(acct, |r| {
        r.stats.bag.push(item);
    });
    uid
}

#[test]
#[cfg_attr(any(no_server_data, no_client_data), ignore = "cần data/server và data/client")]
fn fengling_schedule_and_boarding_scenario() {
    let Some(mut sc) = ScenarioWorld::from_server_data(336) else {
        eprintln!("bỏ qua: không có dữ liệu map Phong Lăng Độ");
        return;
    };
    let mut report = ScenarioReport::new("Phong Lăng Độ: lịch mở thuyền, báo danh và lên thuyền (#552)");

    // Load mission tables (`missions.txt`, `TimerTask.txt`, `systemtimetask.txt`) and register
    // boat worlds 337, 338, 339 so `SubWorldID2Idx` resolves all three boats.
    {
        let mut root = sc.world.root.lock().unwrap();
        let mgr = jx_legacy_loader::load_mission_manager(&mut root);
        *sc.world.missions.lock().unwrap() = mgr;
    }
    for wid in [337, 338, 339] {
        sc.world.loaded_worlds.insert(wid, (1646 * 32, 3233 * 32));
    }

    spawn_boatman_npc(
        &sc,
        7001,
        "Thuyền phu Giáp",
        r"\script\trung_nguyen_bac_khu\phong_lang_do\npc\south_boatman1.lua",
    );
    spawn_boatman_npc(
        &sc,
        7002,
        "Thuyền phu Ất",
        r"\script\trung_nguyen_bac_khu\phong_lang_do\npc\south_boatman2.lua",
    );
    spawn_boatman_npc(
        &sc,
        7003,
        "Thuyền phu Bính",
        r"\script\trung_nguyen_bac_khu\phong_lang_do\npc\south_boatman3.lua",
    );

    for (acct, name, camp) in [
        ("fld_p1", "KhachThuyen1", 1),
        ("fld_p2", "KhachThuyen2", 2),
        ("fld_p3", "KhachThuyen3", 3),
        ("fld_p4", "KhachThuyen4", 1),
    ] {
        sc.spawn_player(PlayerCfg {
            x: 1646 * 32,
            y: 3233 * 32,
            camp,
            fight_state: 1,
            ..PlayerCfg::new(acct, name)
        });
    }

    // Attach push channel to fld_p1 to capture `AddGlobalCountNews` server-wide broadcast.
    let p1_sid = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get("fld_p1")
        .and_then(|a| a.active_session)
        .unwrap();
    let (push_tx, push_rx) = mpsc::channel::<String>();
    sc.world.push_txs.lock().unwrap().insert(p1_sid, push_tx);

    // Seed NPC, dynamic trap, and ground item on boat 337 AND map 336 before 00:00 open.
    // `InitMission()` in `mission.lua` calls `ClearMapNpc/ClearMapTrap/ClearMapObj(337/338/339)`.
    let d337 = sc.spawn_dummy(DummyCfg::new(9001, 1600 * 32, 3200 * 32, 1000));
    let d336 = sc.spawn_dummy(DummyCfg::new(9002, 1600 * 32, 3200 * 32, 1000));
    {
        let mut npcs = sc.world.npcs.lock().unwrap();
        if let Some(n) = npcs.iter_mut().find(|n| n.id == d337) {
            n.world = 337;
        }
        if let Some(n) = npcs.iter_mut().find(|n| n.id == d336) {
            n.world = 336;
        }
        drop(npcs);
        sc.world
            .dynamic_traps
            .lock()
            .unwrap()
            .insert((337, 50, 50), 101);
        sc.world
            .dynamic_traps
            .lock()
            .unwrap()
            .insert((336, 50, 50), 102);
        let mut ground = sc.world.ground_items.lock().unwrap();
        ground.push(GroundItem {
            id: 9901,
            world: 337,
            x: 1600 * 32,
            y: 3200 * 32,
            kind: GroundKind::Money(100),
            owner: None,
            belong_until: 0,
            spawned_tick: 100,
            life_ticks: 1000,
        });
        ground.push(GroundItem {
            id: 9902,
            world: 336,
            x: 1600 * 32,
            y: 3200 * 32,
            kind: GroundKind::Money(100),
            owner: None,
            belong_until: 0,
            spawned_tick: 100,
            life_ticks: 1000,
        });
    }

    // 1. Trigger systemtimetask.txt at local 00:00 -> opens mission 15 on 337/338/339,
    // broadcasts AddGlobalCountNews, and InitMission clears 337 without touching 336.
    tick_system_time_tasks_at(&sc.world, 100, 1, 0, 0);
    let mut broadcasts = Vec::new();
    while let Ok(msg) = push_rx.try_recv() {
        broadcasts.push(msg);
    }
    let has_global_news = broadcasts
        .iter()
        .any(|m| m.contains("Phong Lăng Độ") && m.contains("200"));
    let (opened_all, states, timers_ok) = {
        let mgr = sc.world.missions.lock().unwrap();
        let all = [337, 338, 339]
            .iter()
            .all(|&wid| mgr.get(wid, 15).is_some());
        let st: Vec<i32> = [337, 338, 339]
            .iter()
            .map(|&wid| mgr.get(wid, 15).map(|m| m.get_value(1)).unwrap_or(-1))
            .collect();
        let t_ok = [337, 338, 339].iter().all(|&wid| {
            mgr.get(wid, 15).is_some_and(|m| {
                m.timers.iter().flatten().any(|t| t.timer_id == 28)
                    && m.timers.iter().flatten().any(|t| t.timer_id == 29)
            })
        });
        (all, st, t_ok)
    };
    let (n337, n336, t337, t336, g337, g336) = {
        let npcs = sc.world.npcs.lock().unwrap();
        let traps = sc.world.dynamic_traps.lock().unwrap();
        let ground = sc.world.ground_items.lock().unwrap();
        (
            npcs.iter().filter(|n| n.world == 337).count(),
            npcs.iter().filter(|n| n.world == 336).count(),
            traps.keys().filter(|(w, _, _)| *w == 337).count(),
            traps.keys().filter(|(w, _, _)| *w == 336).count(),
            ground.iter().filter(|g| g.world == 337).count(),
            ground.iter().filter(|g| g.world == 336).count(),
        )
    };
    report.record(
        "systemtimetask (00:00): mở mission 15 trên 337/338/339, MS_STATE=1, timer 28/29 và thông báo toàn server",
        "opened=true, states=[1, 1, 1], timers=true, global_news=true",
        format!("opened={opened_all}, states={states:?}, timers={timers_ok}, global_news={has_global_news}"),
        opened_all && states == vec![1, 1, 1] && timers_ok && has_global_news,
        format!("broadcasts={broadcasts:?}"),
    );
    report.record(
        "InitMission gọi ClearMapNpc/ClearMapTrap/ClearMapObj chỉ dọn map thuyền (337), giữ nguyên map 336",
        "n337=0, t337=0, g337=0; n336>=4, t336=1, g336=1",
        format!("n337={n337}, t337={t337}, g337={g337}; n336={n336}, t336={t336}, g336={g336}"),
        n337 == 0 && t337 == 0 && g337 == 0 && n336 >= 4 && t336 == 1 && g336 == 1,
        String::new(),
    );

    // 2. Duplicate tick in same minute (00:00) does NOT re-trigger; next hour (01:00) re-opens
    // with CloseMission(15); OpenMission(15); SetMissionV(1, 1) and preserves MS_STATE=1.
    let due_again = sc
        .world
        .missions
        .lock()
        .unwrap()
        .take_due_system_time_tasks_at(1, 0, 0);
    tick_system_time_tasks_at(&sc.world, 200, 1, 1, 0);
    let states_reopen: Vec<i32> = {
        let mgr = sc.world.missions.lock().unwrap();
        [337, 338, 339]
            .iter()
            .map(|&wid| mgr.get(wid, 15).map(|m| m.get_value(1)).unwrap_or(-1))
            .collect()
    };
    report.record(
        "Chống kích hoạt trùng trong cùng phút 00:00 và mở lại chuyến 01:00 giữ MS_STATE=1",
        "due_again=[], states_reopen=[1, 1, 1]",
        format!("due_again={due_again:?}, states_reopen={states_reopen:?}"),
        due_again.is_empty() && states_reopen == vec![1, 1, 1],
        String::new(),
    );

    // 3. Boat 1 (`south_boatman1` -> 337): reject missing/wrong item, then board with 1x Lệnh bài (4, 489).
    // Put fld_p1 in a party with fld_p2 first to verify `LeaveTeam()` on boarding.
    {
        let mut teams = sc.world.teams.lock().unwrap();
        teams.make_for_test("fld_p1", &["fld_p2"]);
    }
    let wrong_uid = give_bag_item(&sc, "fld_p1", 6, 1, 196, 1);
    let lp1_uid = give_bag_item(&sc, "fld_p1", 4, 489, 0, 1);

    let _ = sc.exec("fld_p1", "talk 7001");
    let _ = sc.exec("fld_p1", "choose 0"); // Lên thuyền
    let _ = sc.exec("fld_p1", "choose 0"); // Ta có lệnh bài Phong Lăng Độ -> GiveItemUI
    let rej_empty = sc.exec("fld_p1", "dlg_give"); // 0 items

    let _ = sc.exec("fld_p1", "talk 7001");
    let _ = sc.exec("fld_p1", "choose 0");
    let _ = sc.exec("fld_p1", "choose 0");
    let rej_wrong = sc.exec("fld_p1", &format!("dlg_give {wrong_uid}")); // wrong item

    let p1_still_336 = sc.world.accounts.lock().unwrap()["fld_p1"]
        .role
        .as_ref()
        .unwrap()
        .world
        == 336;
    let wrong_kept = sc.world.accounts.lock().unwrap()["fld_p1"]
        .role
        .as_ref()
        .unwrap()
        .stats
        .bag
        .iter()
        .any(|it| it.uid == wrong_uid);
    report.record(
        "Thuyền 1: từ chối khi nộp 0 vật phẩm hoặc sai Lệnh bài, không tiêu hao vật phẩm",
        "empty=true, wrong=true, world=336, kept=true",
        format!(
            "empty={}, wrong={}, world_336={p1_still_336}, kept={wrong_kept}",
            rej_empty.contains("Không có lệnh bài"),
            rej_wrong.contains("Ta chỉ cần một cái Lệnh Bài")
        ),
        rej_empty.contains("Không có lệnh bài")
            && rej_wrong.contains("Ta chỉ cần một cái Lệnh Bài")
            && p1_still_336
            && wrong_kept,
        format!("rej_empty={rej_empty} rej_wrong={rej_wrong}"),
    );

    let _ = sc.exec("fld_p1", "talk 7001");
    let _ = sc.exec("fld_p1", "choose 0");
    let _ = sc.exec("fld_p1", "choose 0");
    let board1_out = sc.exec("fld_p1", &format!("dlg_give {lp1_uid}"));
    let (p1_world, p1_camp, p1_fight, p1_no_tp, p1_rev, p1_logout_rv, p1_create_team, p1_death, p1_forbid_enmity, lp1_consumed) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["fld_p1"].role.as_ref().unwrap();
        (
            r.world,
            r.stats.cur_camp,
            r.stats.fight_state,
            r.stats.disabled_use_town_p,
            r.stats.rev_pos,
            r.stats.logout_rv,
            r.stats.allow_create_team,
            r.stats.death_script.clone(),
            r.stats.forbid_enmity,
            !r.stats.bag.iter().any(|it| it.uid == lp1_uid),
        )
    };
    let p1_left_team = sc.world.teams.lock().unwrap().team_of("fld_p1").is_none();
    let ms337_count = sc
        .world
        .missions
        .lock()
        .unwrap()
        .get(337, 15)
        .map(|m| m.count_members(1))
        .unwrap_or(0);
    let p1_ok = p1_world == 337
        && p1_camp == 1
        && p1_fight == 0
        && p1_no_tp
        && p1_rev == (175, 1)
        && p1_logout_rv
        && !p1_create_team
        && p1_death.to_ascii_lowercase().ends_with("fld_death.lua")
        && !p1_forbid_enmity
        && lp1_consumed
        && p1_left_team
        && ms337_count == 1;
    report.record(
        "Thuyền 1 (south_boatman1): nộp 1 Lệnh bài (4,489) lên map 337 đủ cờ fld_TakeBoat, rời tổ đội, không khóa cừu sát",
        "world=337, camp=1, fight=0, no_tp=true, rev=(175,1), logout_rv=true, create_team=false, forbid_enmity=false, ms_count=1, left_team=true",
        format!(
            "world={p1_world}, camp={p1_camp}, fight={p1_fight}, no_tp={p1_no_tp}, rev={p1_rev:?}, logout_rv={p1_logout_rv}, create_team={p1_create_team}, forbid_enmity={p1_forbid_enmity}, consumed={lp1_consumed}, ms_count={ms337_count}, left_team={p1_left_team}"
        ),
        p1_ok,
        board1_out,
    );

    // 4. Boat 2 (`south_boatman2` -> 338): board with 1x Lệnh bài -> ForbidEnmity(1) blocks pk::open_revenge.
    let lp2_uid = give_bag_item(&sc, "fld_p2", 4, 489, 0, 1);
    let _ = sc.exec("fld_p2", "talk 7002");
    let _ = sc.exec("fld_p2", "choose 0");
    let _ = sc.exec("fld_p2", "choose 0");
    let board2_out = sc.exec("fld_p2", &format!("dlg_give {lp2_uid}"));
    let (p2_world, p2_forbid_enmity) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["fld_p2"].role.as_ref().unwrap();
        (r.world, r.stats.forbid_enmity)
    };
    // Simulate boat sailing (`fight_state = 1`) with an opponent on the same boat (338) so
    // `open_revenge` specifically hits the `forbid_enmity` guard (`"Khu vực này cấm cừu sát!"`).
    let (revenge_err, revenge_allowed_after) = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let p2_xy = {
            let r2 = accounts.get_mut("fld_p2").unwrap().role.as_mut().unwrap();
            r2.stats.fight_state = 1;
            (r2.x, r2.y)
        };
        {
            let r3 = accounts.get_mut("fld_p3").unwrap().role.as_mut().unwrap();
            r3.world = 338;
            r3.x = p2_xy.0;
            r3.y = p2_xy.1;
            r3.stats.fight_state = 1;
        }
        let err = crate::pk::open_revenge(&mut accounts, "fld_p2", "fld_p3", 250);
        accounts.get_mut("fld_p2").unwrap().role.as_mut().unwrap().stats.forbid_enmity = false;
        let ok = crate::pk::open_revenge(&mut accounts, "fld_p2", "fld_p3", 251).is_ok();
        // Restore fld_p3 back to south dock (336) for step 5.
        let r3 = accounts.get_mut("fld_p3").unwrap().role.as_mut().unwrap();
        r3.world = 336;
        r3.x = 1646 * 32;
        r3.y = 3233 * 32;
        r3.revenge = None;
        accounts.get_mut("fld_p2").unwrap().role.as_mut().unwrap().revenge = None;
        (err, ok)
    };
    let revenge_blocked = revenge_err == Err("Khu vực này cấm cừu sát!");
    report.record(
        "Thuyền 2 (south_boatman2): lên map 338 bật ForbidEnmity(1) chặn cừu sát, tắt đi cho phép lại",
        "world=338, forbid_enmity=true, blocked=true, allowed_after=true",
        format!(
            "world={p2_world}, forbid_enmity={p2_forbid_enmity}, blocked={revenge_blocked} ({revenge_err:?}), allowed_after={revenge_allowed_after}"
        ),
        p2_world == 338 && p2_forbid_enmity && revenge_blocked && revenge_allowed_after,
        board2_out,
    );

    // 5. Boat 3 (`south_boatman3` -> 339): Mật đồ thần bí (6, 1, 196): reject <200 / >200, accept exact 200 (120+80).
    let scroll_120 = give_bag_item(&sc, "fld_p3", 6, 1, 196, 120);
    let scroll_80 = give_bag_item(&sc, "fld_p3", 6, 1, 196, 80);
    let scroll_1 = give_bag_item(&sc, "fld_p3", 6, 1, 196, 1);

    let _ = sc.exec("fld_p3", "talk 7003");
    let _ = sc.exec("fld_p3", "choose 0");
    let _ = sc.exec("fld_p3", "choose 1"); // 200 cuốn Mật đồ thần bí
    let rej_short = sc.exec("fld_p3", &format!("dlg_give {scroll_120}"));

    let _ = sc.exec("fld_p3", "talk 7003");
    let _ = sc.exec("fld_p3", "choose 0");
    let _ = sc.exec("fld_p3", "choose 1");
    let rej_over = sc.exec("fld_p3", &format!("dlg_give {scroll_120} {scroll_80} {scroll_1}"));

    let _ = sc.exec("fld_p3", "talk 7003");
    let _ = sc.exec("fld_p3", "choose 0");
    let _ = sc.exec("fld_p3", "choose 1");
    let board3_out = sc.exec("fld_p3", &format!("dlg_give {scroll_120} {scroll_80}"));

    let (p3_world, p3_forbid_enmity, scrolls_consumed, scroll1_kept) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["fld_p3"].role.as_ref().unwrap();
        (
            r.world,
            r.stats.forbid_enmity,
            !r.stats.bag.iter().any(|it| it.uid == scroll_120 || it.uid == scroll_80),
            r.stats.bag.iter().any(|it| it.uid == scroll_1),
        )
    };
    let ms339_count = sc
        .world
        .missions
        .lock()
        .unwrap()
        .get(339, 15)
        .map(|m| m.count_members(1))
        .unwrap_or(0);
    report.record(
        "Thuyền 3 (south_boatman3): từ chối <200/>200 Mật đồ thần bí; nộp đúng 200 (120+80) lên map 339, bật ForbidEnmity(1)",
        "rej_short=true, rej_over=true, world=339, forbid_enmity=true, consumed=true, extra_kept=true, ms_count=1",
        format!(
            "rej_short={}, rej_over={}, world={p3_world}, forbid_enmity={p3_forbid_enmity}, consumed={scrolls_consumed}, extra_kept={scroll1_kept}, ms_count={ms339_count}",
            rej_short.contains("chưa đủ"),
            rej_over.contains("chỉ cần 200")
        ),
        rej_short.contains("chưa đủ")
            && rej_over.contains("chỉ cần 200")
            && p3_world == 339
            && p3_forbid_enmity
            && scrolls_consumed
            && scroll1_kept
            && ms339_count == 1,
        format!("short={rej_short} over={rej_over} board3={board3_out}"),
    );

    // 6. Full boat (100 members on boat 1 / world 337) -> fld_haveroom rejects with "Thuyền đã đầy",
    // and fld_p4 boarding attempt keeps fld_p4 on 336 without consuming Lệnh bài.
    {
        let mut mgr = sc.world.missions.lock().unwrap();
        let m = mgr.get_mut(337, 15).unwrap();
        let need = 100usize.saturating_sub(m.count_members(1));
        for i in 0..need {
            m.add_member(
                crate::mission::ParticipantId::Player(format!("filler_{i}")),
                1,
                250,
            );
        }
    }
    let full_dialog_ok = {
        let mut pv = crate::lua_vm::ScriptPlayerView {
            name: "KhachThuyen4".into(),
            team: Default::default(),
            world: 337,
            x: 0,
            y: 0,
            stats: CharacterStats::new_wood(&sc.world.player_tables),
        };
        let snap = crate::listen::commands::build_lua_world_snapshot(&sc.world, "fld_p4");
        let _g = crate::lua_vm::push_world_snapshot(snap);
        let root = sc.world.root.lock().unwrap();
        let res = crate::lua_vm::run_script_in_subworld(
            &root,
            &sc.world.player_tables,
            &sc.world.loaded_worlds,
            r"\script\missions\fengling_ferry\fld_head.lua",
            "fld_haveroom",
            337,
            &[],
            0,
            &mut pv,
        )
        .expect("fld_haveroom");
        matches!(
            res.dialog.as_ref(),
            Some(crate::lua_vm::LuaDialog::Select { text, .. }) if text.contains("Thuyền đã đầy")
        )
    };
    let lp4_uid = give_bag_item(&sc, "fld_p4", 4, 489, 0, 1);
    let _ = sc.exec("fld_p4", "talk 7001");
    let _ = sc.exec("fld_p4", "choose 0");
    let _ = sc.exec("fld_p4", "choose 0");
    let full_board_out = sc.exec("fld_p4", &format!("dlg_give {lp4_uid}"));
    let (p4_world_full, lp4_kept) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["fld_p4"].role.as_ref().unwrap();
        (r.world, r.stats.bag.iter().any(|it| it.uid == lp4_uid))
    };
    report.record(
        "Thuyền đầy 100 người: fld_haveroom báo \"Thuyền đã đầy\", từ chối lên thuyền và không mất Lệnh bài",
        "full_dialog=true, world=336, lp_kept=true",
        format!("full_dialog={full_dialog_ok}, world={p4_world_full}, lp_kept={lp4_kept}"),
        full_dialog_ok && p4_world_full == 336 && lp4_kept,
        full_board_out,
    );

    // 7. Past 10-minute registration window (`MS_TIMEACC_1MIN >= 10`) -> rejected with "xuất phát".
    {
        let mut mgr = sc.world.missions.lock().unwrap();
        mgr.set_world_value(337, 2, 10);
        if let Some(m) = mgr.get_mut(337, 15) {
            m.set_value(2, 10);
        }
    }
    let late_out = sc.exec("fld_p4", "talk 7001");
    let rejected_late = late_out.contains("xuất phát");
    report.record(
        "Hết 10 phút báo danh (MS_TIMEACC_1MIN=10): Thuyền phu bờ Nam từ chối đúng lời thoại",
        "rejected_late=true",
        format!("rejected_late={rejected_late}"),
        rejected_late,
        late_out,
    );

    report.assert_all_passed();
}
