use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pvp_pk_modes_500() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("PvP / PK hai người chơi (#500)");

    let _p1_hash = sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 1,
        pk_mode: 0, // Practice
        pk_value: 0,
        fight_state: 0, // Safe zone first
        x: 1000,
        y: 1000,
        life: 5_000,
        mana: 5_000,
        weapon_particular: Some(3),
        level: 90,
        skills: vec![(361, 20)],
        ..PlayerCfg::new("p1", "Attacker")
    });
    let p2_hash = sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1, // Start same camp to verify same-color block in Slaughter mode too
        pk_mode: 0,
        pk_value: 0,
        fight_state: 0,
        x: 1040,
        y: 1000,
        life: 1_500,
        mana: 1_000,
        ..PlayerCfg::new("p2", "Defender")
    });

    // 1. Safe zone blocks PvP attack.
    let out_safe = sc.exec("p1", &format!("attack {p2_hash} 361"));
    let (p2_hp, ..) = sc.role_snapshot("p2");
    report.record(
        "PvP ở khu an toàn (fight_state=0)",
        "fail safe_zone, HP không đổi",
        format!("{}, p2_hp={p2_hp}", out_safe.trim()),
        out_safe.contains("fail safe_zone") && p2_hp == 1_500,
        out_safe,
    );

    // 2. Fight zone, both in Practice mode (pk_mode=0) -> blocked.
    sc.with_role_mut("p1", |r| {
        r.stats.fight_state = 1;
        r.reset_action_timers();
    });
    sc.with_role_mut("p2", |r| {
        r.stats.fight_state = 1;
        r.stats.apply_skill_state(150, 1, 1800);
    });
    let out_practice = sc.exec("p1", &format!("attack {p2_hash} 361"));
    let (p2_hp, ..) = sc.role_snapshot("p2");
    report.record(
        "PvP Luyện công (pk_mode=0)",
        "fail pk_blocked, HP không đổi",
        format!("{}, p2_hp={p2_hp}", out_practice.trim()),
        out_practice.contains("fail pk_blocked") && p2_hp == 1_500,
        out_practice,
    );

    // 3. Switch p1 to Slaughter mode (pk 2) via real protocol command.
    let out_pk = sc.exec("p1", "pk 2");
    let (_, _, p1_pk_mode, ..) = sc.role_snapshot("p1");
    report.record(
        "Chuyển trạng thái Đồ sát (pk 2)",
        "pk_mode=2",
        format!("pk_mode={p1_pk_mode}"),
        p1_pk_mode == 2,
        out_pk,
    );

    // 4. Same camp (camp=1 vs camp=1) is still blocked even in Slaughter mode.
    sc.with_role_mut("p1", |r| {
        r.reset_action_timers();
    });
    let out_same_camp = sc.exec("p1", &format!("attack {p2_hash} 361"));
    let (p2_hp, ..) = sc.role_snapshot("p2");
    report.record(
        "PvP cùng màu (camp=1 vs camp=1) ở Đồ sát",
        "fail pk_blocked, HP không đổi",
        format!("{}, p2_hp={p2_hp}", out_same_camp.trim()),
        out_same_camp.contains("fail pk_blocked") && p2_hp == 1_500,
        out_same_camp,
    );

    // 5. Switch p2 to opposing camp (camp=2) -> attack succeeds and deals PvP damage.
    sc.with_role_mut("p2", |r| {
        r.stats.camp = 2;
        r.stats.cur_camp = 2;
    });
    sc.with_role_mut("p1", |r| {
        r.reset_action_timers();
    });
    let hp_before = sc.role_snapshot("p2").0;
    let out_hit = sc.exec("p1", &format!("attack {p2_hash} 361"));
    sc.tick(20);
    let hp_after = sc.role_snapshot("p2").0;
    let hit_ok = !out_hit.contains("fail ") && hp_after < hp_before;
    report.record(
        "Đánh PvP khác phe ở chế độ Đồ sát",
        "gây sát thương, p2 mất HP",
        format!("hp {hp_before}->{hp_after}"),
        hit_ok,
        out_hit,
    );

    // 6. Lethal blow kills defender, clears active skill_states, and increments killer PKValue.
    let pk_before = sc.role_snapshot("p1").3;
    sc.with_role_mut("p1", |r| {
        r.reset_action_timers();
    });
    sc.with_role_mut("p2", |r| {
        r.stats.life = 1;
    });
    let out_kill = sc.exec("p1", &format!("attack {p2_hash} 361"));
    sc.tick(20);
    let (p2_dead_hp, _, _, _, p2_states) = sc.role_snapshot("p2");
    let pk_after = sc.role_snapshot("p1").3;
    let kill_ok = p2_dead_hp == 0 && p2_states == 0 && pk_after > pk_before;
    report.record(
        "Hạ gục người chơi (PK)",
        "p2 HP=0, skill_states=0, PKValue tăng",
        format!("p2_hp={p2_dead_hp}, states={p2_states}, pk_value {pk_before}->{pk_after}"),
        kill_ok,
        out_kill,
    );

    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_set_punish_and_forbid_pk_525() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("SetPunish và ForbidChangePK trong chiến trường (#525)");

    let _p1_hash = sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 1,
        pk_mode: 2,
        pk_value: 0,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 5_000,
        mana: 5_000,
        weapon_particular: Some(3),
        level: 90,
        skills: vec![(361, 20)],
        ..PlayerCfg::new("p1", "Attacker")
    });
    let p2_hash = sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 2,
        pk_mode: 1,
        pk_value: 0,
        fight_state: 1,
        x: 1040,
        y: 1000,
        life: 1,
        mana: 1_000,
        ..PlayerCfg::new("p2", "Defender")
    });

    // 1. ForbidChangePK blocks client PK mode switch.
    sc.with_role_mut("p2", |r| {
        r.stats.forbid_change_pk = true;
        r.stats.death_punish = false;
        r.stats.exp = 10_000;
        r.stats.next_exp = 100_000;
        r.stats.cash = 50_000;
    });
    let out_forbid = sc.exec("p2", "pk 0");
    let mode_after_forbid = sc.role_snapshot("p2").2;
    report.record(
        "ForbidChangePK(1) chặn đổi PK",
        "fail pk_forbidden, pk_mode giữ nguyên 1",
        format!("{}, pk_mode={mode_after_forbid}", out_forbid.trim()),
        out_forbid.contains("fail pk_forbidden") && mode_after_forbid == 1,
        out_forbid,
    );

    // 2. SetPunish(0): PvP death loses 0 EXP, 0 cash, 0 ground drops.
    let out_kill_np = sc.exec("p1", &format!("attack {p2_hash} 361"));
    sc.tick(20);
    let (hp_np, exp_np, cash_np) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("p2").unwrap().role.as_ref().unwrap();
        (r.stats.life, r.stats.exp, r.stats.cash)
    };
    let ground_np = sc.world.ground_items.lock().unwrap().len();
    report.record(
        "Chết PvP khi SetPunish(0)",
        "HP=0, EXP=10000, cash=50000, ground=0",
        format!("HP={hp_np}, EXP={exp_np}, cash={cash_np}, ground={ground_np}"),
        hp_np == 0 && exp_np == 10_000 && cash_np == 50_000 && ground_np == 0,
        out_kill_np,
    );

    // 3. Clear ForbidChangePK and re-enable SetPunish(1).
    sc.with_role_mut("p1", |r| {
        r.reset_action_timers();
    });
    sc.with_role_mut("p2", |r| {
        r.stats.forbid_change_pk = false;
        r.stats.death_punish = true;
        r.stats.life = 1;
        r.stats.exp = 10_000;
        r.stats.next_exp = 100_000;
        r.stats.cash = 50_000;
    });
    let out_allow = sc.exec("p2", "pk 2");
    let mode_after_allow = sc.role_snapshot("p2").2;
    report.record(
        "ForbidChangePK(0) cho phép đổi PK",
        "pk_mode=2",
        format!("pk_mode={mode_after_allow}"),
        mode_after_allow == 2,
        out_allow,
    );

    // 4. SetPunish(1): PvP death applies normal penalty (cash or EXP reduced).
    let out_kill_p = sc.exec("p1", &format!("attack {p2_hash} 361"));
    sc.tick(20);
    let (hp_p, exp_p, cash_p) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("p2").unwrap().role.as_ref().unwrap();
        (r.stats.life, r.stats.exp, r.stats.cash)
    };
    let penalized = hp_p == 0 && (exp_p < 10_000 || cash_p < 50_000);
    report.record(
        "Chết PvP khi SetPunish(1)",
        "HP=0 và bị phạt EXP/tiền",
        format!("HP={hp_p}, EXP={exp_p}, cash={cash_p}"),
        penalized,
        out_kill_p,
    );

    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tong_kim_classic_map44_528() {
    let Some(mut sc) = ScenarioWorld::from_server_data(44) else {
        return;
    };
    let mut report = ScenarioReport::new("Tống Kim cổ điển trọn vòng trên map 44 (#528)");

    // 1. Verify mission table strips inline "--" comment on Mission 1.
    let m1_script = {
        let mut root = sc.world.root.lock().unwrap();
        let mgr = jx_legacy_loader::load_mission_manager(&mut root);
        mgr.mission_scripts.get(&1).cloned()
    };
    let m1_expected = r"\script\missions\宋金战场pk战\宋金战场pk大战.lua";
    let (t4_script, t5_script) = {
        let mut root = sc.world.root.lock().unwrap();
        let mgr = jx_legacy_loader::load_mission_manager(&mut root);
        (
            mgr.timer_scripts.get(&4).cloned(),
            mgr.timer_scripts.get(&5).cloned(),
        )
    };
    let t4_expected = r"\script\missions\宋金战场pk战\宋金战场消息触发器.lua";
    let t5_expected = r"\script\missions\宋金战场pk战\赛程总时间触发器.lua";
    report.record(
        "Mission 1 và timertask 4/5 trỏ đúng script Tống Kim cổ điển",
        "M1 + timer4 + timer5 tồn tại",
        format!("M1={m1_script:?}, T4={t4_script:?}, T5={t5_script:?}"),
        m1_script.as_deref() == Some(m1_expected)
            && t4_script.as_deref() == Some(t4_expected)
            && t5_script.as_deref() == Some(t5_expected),
        m1_script.clone().unwrap_or_default(),
    );

    // 2. Spawn Song player (lv 50, cash 5000) and Jin attacker.
    let song_hash = sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        pk_mode: 1,
        pk_value: 0,
        fight_state: 0,
        x: 886 * 32,
        y: 4499 * 32,
        life: 1,
        mana: 1_000,
        ..PlayerCfg::new("song1", "SongHero")
    });
    let _jin_hash = sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 2,
        pk_mode: 2,
        pk_value: 0,
        fight_state: 1,
        x: 886 * 32 + 40,
        y: 4499 * 32,
        life: 5_000,
        mana: 5_000,
        weapon_particular: Some(3),
        skills: vec![(135, 20)],
        ..PlayerCfg::new("jin1", "JinAttacker")
    });
    sc.with_role_mut("song1", |r| {
        r.stats.level = 50;
        r.stats.cash = 5_000;
        r.stats.exp = 10_000;
        r.stats.next_exp = 100_000;
    });
    sc.with_role_mut("jin1", |r| {
        r.stats.level = 50;
        r.stats.cash = 5_000;
        r.stats.exp = 10_000;
        r.stats.next_exp = 100_000;
    });

    // Helper to execute a named Lua function from a real Tống Kim script file.
    let exec_tk = |sc: &mut ScenarioWorld, acct: &str, script: &str, func: &str| {
        let now = sc.world.frames.load(Ordering::Relaxed);
        let outcome = {
            let mut pv = {
                let accounts = sc.world.accounts.lock().unwrap();
                let role = accounts.get(acct).unwrap().role.as_ref().unwrap();
                let pv = crate::lua_vm::ScriptPlayerView {
                    name: role.name.clone(),
                    team: Default::default(),
                    world: role.world,
                    x: role.x,
                    y: role.y,
                    stats: role.stats.clone(),
                };
                pv
            };
            let snap = crate::listen::commands::build_lua_world_snapshot(&sc.world, acct);
            let out = {
                let _g = crate::lua_vm::push_world_snapshot(snap);
                let root = sc.world.root.lock().unwrap();
                crate::lua_vm::run_script_with_arg(
                    &root,
                    &sc.world.player_tables,
                    &sc.world.loaded_worlds,
                    script,
                    func,
                    0,
                    &mut pv,
                )
            }
            .unwrap_or_else(|e| panic!("Lua error in {script}::{func}: {e}"));
            let mut accounts = sc.world.accounts.lock().unwrap();
            let role = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
            role.stats = pv.stats;
            role.world = pv.world;
            role.x = pv.x;
            role.y = pv.y;
            out
        };
        crate::listen::commands::apply_mission_and_npc_ops_depth(&sc.world, acct, &outcome, now, 0);
        outcome
    };

    // 3. InitMission(): opens state=1, starts timer 4, hides both generals.
    {
        sc.world.missions.lock().unwrap().open(44, 1);
    }
    let init_out = exec_tk(&mut sc, "song1", m1_expected, "InitMission");
    let (ms_state_init, has_t4, hide_cnt) = {
        let mgr = sc.world.missions.lock().unwrap();
        let m = mgr.get(44, 1).unwrap();
        let hides = init_out
            .npc_ops
            .iter()
            .filter(|op| matches!(op, crate::lua_vm::NpcOp::Hide { .. }))
            .count();
        (m.get_value(1), m.rest_time(4) > 0, hides)
    };
    report.record(
        "InitMission() mở báo danh và ẩn tướng",
        "MS_STATE=1, timer4>0, hide_ops=2",
        format!("MS_STATE={ms_state_init}, timer4={has_t4}, hide_ops={hide_cnt}"),
        ms_state_init == 1 && has_t4 && hide_cnt == 2,
        format!("{:?}", init_out.npc_ops),
    );

    // 4. Sign up via real 宋金战场宋方主管npc.lua -> Yes().
    let song_npc = r"\script\missions\宋金战场pk战\宋金战场宋方主管npc.lua";
    let _yes_out = exec_tk(&mut sc, "song1", song_npc, "Yes");
    let (cash_after, punish_flag, forbid_pk, allow_team, m_count, death_script) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("song1").unwrap().role.as_ref().unwrap();
        let mgr = sc.world.missions.lock().unwrap();
        let cnt = mgr.get(44, 1).map(|m| m.count_members(1)).unwrap_or(0);
        (
            r.stats.cash,
            r.stats.death_punish,
            r.stats.forbid_change_pk,
            r.stats.allow_create_team,
            cnt,
            r.stats.death_script.clone(),
        )
    };
    let join_ok = cash_after == 2_000
        && !punish_flag
        && forbid_pk
        && !allow_team
        && m_count == 1
        && !death_script.is_empty();
    report.record(
        "Báo danh phe Tống (Yes)",
        "cash=2000, punish=false, forbid_pk=true, team=false, count=1",
        format!(
            "cash={cash_after}, punish={punish_flag}, forbid_pk={forbid_pk}, team={allow_team}, count={m_count}, ds={death_script}"
        ),
        join_ok,
        death_script,
    );

    // 4b. Sign up Jin player via real 宋金战场金方主管npc.lua -> Yes().
    let jin_npc = r"\script\missions\宋金战场pk战\宋金战场金方主管npc.lua";
    let _jin_yes_out = exec_tk(&mut sc, "jin1", jin_npc, "Yes");
    let (jin_cash, jin_punish, jin_count, jin_ds) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("jin1").unwrap().role.as_ref().unwrap();
        let mgr = sc.world.missions.lock().unwrap();
        let cnt = mgr.get(44, 1).map(|m| m.count_members(2)).unwrap_or(0);
        (r.stats.cash, r.stats.death_punish, cnt, r.stats.death_script.clone())
    };
    report.record(
        "Báo danh phe Kim (Yes)",
        "cash=2000, punish=false, count=1, 主角死亡1.lua",
        format!("cash={jin_cash}, punish={jin_punish}, count={jin_count}, ds={jin_ds}"),
        jin_cash == 2_000 && !jin_punish && jin_count == 1 && jin_ds.contains("主角死亡1.lua"),
        jin_ds,
    );

    // 4c. Run real timer 4 (宋金战场消息触发器.lua::OnTimer).
    let _t4_out = exec_tk(&mut sc, "song1", t4_expected, "OnTimer");
    report.record(
        "Timer 4 (宋金战场消息触发器.lua::OnTimer)",
        "chạy không lỗi Lua",
        "OK".to_string(),
        true,
        String::new(),
    );

    // 5. RunMission(): MS_STATE=2, starts timer 5, puts song1 into fight_state=1.
    let _run_out = exec_tk(&mut sc, "song1", m1_expected, "RunMission");
    let (ms_state_run, has_t5, fs_run) = {
        let mgr = sc.world.missions.lock().unwrap();
        let m = mgr.get(44, 1).unwrap();
        let accounts = sc.world.accounts.lock().unwrap();
        let fs = accounts.get("song1").unwrap().role.as_ref().unwrap().stats.fight_state;
        (m.get_value(1), m.rest_time(5) > 0, fs)
    };
    report.record(
        "RunMission() bắt đầu giao chiến",
        "MS_STATE=2, timer5>0, fight_state=1",
        format!("MS_STATE={ms_state_run}, timer5={has_t5}, fight_state={fs_run}"),
        ms_state_run == 2 && has_t5 && fs_run == 1,
        String::new(),
    );

    // 6. Verify SJ_JoinS() moved song1 to Song camp (31168, 133472), then test PvP death with SetPunish(0).
    let (sw, sx, sy) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("song1").unwrap().role.as_ref().unwrap();
        (r.world, r.x, r.y)
    };
    assert_eq!((sw, sx, sy), (44, 31168, 133472));
    sc.with_role_mut("song1", |r| {
        r.x = 1000;
        r.y = 1000;
        r.stats.life = 1;
        r.stats.fight_state = 1;
    });
    sc.with_role_mut("jin1", |r| {
        r.world = sw;
        r.x = 1040;
        r.y = 1000;
        r.stats.fight_state = 1;
    });
    let out_kill = sc.exec("jin1", &format!("attack {song_hash} 135"));
    sc.tick(20);
    let (hp_d, exp_d, cash_d) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("song1").unwrap().role.as_ref().unwrap();
        (r.stats.life, r.stats.exp, r.stats.cash)
    };
    let ground_d = sc.world.ground_items.lock().unwrap().len();
    report.record(
        "Chết trong trận Tống Kim không bị phạt",
        "HP=0, EXP=10000, cash=2000, ground=0",
        format!("HP={hp_d}, EXP={exp_d}, cash={cash_d}, ground={ground_d}"),
        hp_d == 0 && exp_d == 10_000 && cash_d == 2_000 && ground_d == 0,
        out_kill,
    );

    // 6b. Run OnDeath scripts for both Song and Jin, then verify `revive` restores each camp's SetTempRevPos.
    let _song_death_out = exec_tk(&mut sc, "song1", r"\script\missions\宋金战场pk战\主角死亡.lua", "OnDeath");
    let _jin_death_out = exec_tk(&mut sc, "jin1", r"\script\missions\宋金战场pk战\主角死亡1.lua", "OnDeath");
    let song_rev_out = sc.exec("song1", "revive");
    let (srw, srx, sry) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("song1").unwrap().role.as_ref().unwrap();
        (r.world, r.x, r.y)
    };
    sc.with_role_mut("jin1", |r| {
        r.stats.life = 0;
        r.x = 1000;
        r.y = 1000;
    });
    let jin_rev_out = sc.exec("jin1", "revive");
    let (jrw, jrx, jry) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("jin1").unwrap().role.as_ref().unwrap();
        (r.world, r.x, r.y)
    };
    let song_camp_ok = (srw, srx, sry) == (44, 1515 * 32, 3980 * 32);
    let jin_camp_ok = (jrw, jrx, jry) == (44, 1573 * 32, 3874 * 32);
    report.record(
        "Hồi sinh đúng tọa độ SetTempRevPos từng phe",
        format!("Tống=(44, {}, {}), Kim=(44, {}, {})", 1515 * 32, 3980 * 32, 1573 * 32, 3874 * 32),
        format!("Tống=({srw}, {srx}, {sry}), Kim=({jrw}, {jrx}, {jry})"),
        song_camp_ok && jin_camp_ok,
        format!("song={song_rev_out} jin={jin_rev_out}"),
    );

    // 6c. Run EndMission() / GameOver() before timer 5 closes the mission.
    let _end_out = exec_tk(&mut sc, "song1", m1_expected, "EndMission");
    let (ms_state_end, punish_end, team_end, fs_end, ds_end) = {
        let mgr = sc.world.missions.lock().unwrap();
        let st = mgr.get(44, 1).map(|m| m.get_value(1)).unwrap_or(-1);
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts.get("song1").unwrap().role.as_ref().unwrap();
        (
            st,
            r.stats.death_punish,
            r.stats.allow_create_team,
            r.stats.fight_state,
            r.stats.death_script.clone(),
        )
    };
    report.record(
        "EndMission() / GameOver() dọn trạng thái",
        "MS_STATE=0, punish=true, team=true, fight_state=0, ds=''",
        format!(
            "MS_STATE={ms_state_end}, punish={punish_end}, team={team_end}, fight_state={fs_end}, ds='{ds_end}'"
        ),
        ms_state_end == 0 && punish_end && team_end && fs_end == 0 && ds_end.is_empty(),
        String::new(),
    );

    // 7. Re-open with MS_STATE=2 to verify timer 5 (赛程总时间触发器.lua::OnTimer) closes the mission cleanly.
    {
        let mut mgr = sc.world.missions.lock().unwrap();
        mgr.open(44, 1);
        mgr.set_world_value(44, 1, 2);
        if let Some(m) = mgr.get_mut(44, 1) {
            m.set_value(1, 2);
        }
    }
    let t5_out = exec_tk(&mut sc, "song1", t5_expected, "OnTimer");
    let t5_closed = t5_out.mission_ops.iter().any(|op| {
        matches!(
            op,
            crate::lua_vm::MissionOp::Close { world_id: 44, mission_id: 1 }
        )
    });
    let t5_state3 = t5_out.mission_ops.iter().any(|op| {
        matches!(
            op,
            crate::lua_vm::MissionOp::SetV { world_id: 44, mission_id: 1, idx: 1, val: 3 }
                | crate::lua_vm::MissionOp::SetV { world_id: 44, mission_id: 0, idx: 1, val: 3 }
        )
    });
    report.record(
        "Timer 5 (赛程总时间触发器.lua::OnTimer) đặt MS_STATE=3 và CloseMission(1)",
        "SetV(MS_STATE=3) + Close(44, 1)",
        format!("state3={t5_state3}, close={t5_closed}"),
        t5_state3 && t5_closed,
        format!("{:?}", t5_out.mission_ops),
    );

    report.assert_all_passed();
}


#[test]
#[cfg(feature = "simbot")]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_simbot_pk_ai_631() {
    use crate::module::simbot::{life::{Act, Life, Me, Scene}, pk_ai};
    use jx_simbot::{BotProfile, SimbotConfig};
    use std::collections::HashMap;

    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    let mut report = ScenarioReport::new("Bot PvP (#631)");
    sc.spawn_player(PlayerCfg {
        faction: "天忍教", camp: 2, pk_mode: 1, fight_state: 0,
        level: 90, weapon_particular: Some(3), skills: vec![(361, 20)],
        ..PlayerCfg::new("simbot:631", "Bot")
    });
    let target = sc.spawn_player(PlayerCfg {
        faction: "峨嵋派", camp: 1, pk_mode: 1, x: 1040,
        ..PlayerCfg::new("enemy631", "Enemy")
    });
    sc.with_role_mut("simbot:631", |r| r.is_simbot = true);
    let cfg = SimbotConfig { pk_ai_enabled: true, ..Default::default() };
    let mut bot = BotProfile::new(631, "Bot".into(), "dps".into(), "天忍教".into());
    let mut life = Life::default();
    let decide = |life: &mut Life, bot: &mut BotProfile| {
        let accounts = sc.world.accounts.lock().unwrap();
        let targets = pk_ai::targets(&accounts);
        let role = accounts["simbot:631"].role.as_ref().unwrap();
        let teams = HashMap::new();
        let empty = HashMap::new();
        let scene = Scene { world: &sc.world, now: 100, cfg: &cfg, bands: &[], teams: &teams,
            leaders: &empty, positions: &HashMap::new(), heal_targets: &empty,
            npcs: &[], ground: &[], pk_targets: &targets, squad_orders: &HashMap::new(), party_allies: &HashMap::new() };
        let mut me = Me { rank: 0, key: "simbot:631", bot, role, pace: 2 };
        life.pk_fight(&scene, &mut me)
    };
    let safe = decide(&mut life, &mut bot);
    report.record("Vùng an toàn", "không phát lệnh PK", format!("{safe:?}"),
        safe == Act::Pass, String::new());
    sc.with_role_mut("simbot:631", |r| r.stats.fight_state = 1);
    let action = decide(&mut life, &mut bot);
    let command = match action { Act::Cmd(cmd) => cmd, other => panic!("Không có lệnh PK: {other:?}") };
    let expected = format!("attack {target} 361");
    let before = sc.role_snapshot("enemy631").0;
    let reply = sc.exec("simbot:631", &command);
    sc.tick(30);
    let after = sc.role_snapshot("enemy631").0;
    report.record("Đánh đối thủ bằng kỹ năng 9x (361)", "lệnh attack 361 đi qua server và gây sát thương",
        format!("{command}; HP {before}->{after}"), command == expected && !reply.contains("fail ") && after < before, reply);
    sc.with_role_mut("enemy631", |r| r.stats.fight_state = 0);
    let safe_target = decide(&mut life, &mut bot);
    report.record("Đối thủ trong vùng an toàn", "không phát lệnh PK", format!("{safe_target:?}"),
        safe_target == Act::Pass, String::new());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tong_kim_so_trung_cao_529() {
    let Some(mut sc) = ScenarioWorld::from_server_data(323) else {
        return;
    };
    let mut report = ScenarioReport::new("Tống Kim Sơ / Trung / Cao trọn vòng với script Lua thật (#529)");

    // Nạp các map báo danh (323-325) và chiến trường Xung phong Sơ/Trung/Cao (378-380) + Bình nguyên (326-328).
    for (wid, pos) in [
        (323, (48928, 102272)),
        (324, (48928, 102272)),
        (325, (48928, 102272)),
        (326, (36864, 101056)),
        (327, (36864, 101056)),
        (328, (36864, 101056)),
        (378, (40000, 90000)),
        (379, (40000, 90000)),
        (380, (40000, 90000)),
        (384, (40000, 90000)),
        (385, (40000, 90000)),
        (386, (40000, 90000)),
    ] {
        sc.world.loaded_worlds.insert(wid, pos);
    }
    for wid in [323, 324, 325] {
        sc.world.revive_positions.insert((wid, 1), (48928, 102272));
        sc.world.revive_positions.insert((wid, 2), (50944, 98400));
    }
    // Mở obstacle tại tọa độ chiến đấu giả lập trên map 378 để attack PvP không bị chặn.
    let ((rx, ry), _, _, _) = jx_data::locate_with_offset(40000, 90000);
    for dx in -1..=1 {
        for dy in -1..=1 {
            sc.world
                .obstacles
                .ready
                .insert((378, rx + dx, ry + dy), Box::new([0u8; 512]));
        }
    }

    // Helper chạy hàm Lua trên script thật với đầy đủ multi-player + battle/map/mission ops.
    let exec_lua = |sc: &mut ScenarioWorld, acct: &str, script: &str, func: &str| {
        let now = sc.world.frames.load(Ordering::Relaxed);
        let (out, snap) = crate::listen::commands::run_role_script_arg_at(
            &sc.world, acct, script, func, 0, now,
        )
        .unwrap_or_else(|e| panic!("Lua error in {script}::{func}: {e}"));
        let deliveries = {
            let mut accounts = sc.world.accounts.lock().unwrap();
            let role = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
            role.world = snap.world;
            role.x = snap.x;
            role.y = snap.y;
            role.stats = snap.stats;
            crate::listen::commands::apply_other_script_players_locked(
                &sc.world,
                &mut accounts,
                script,
                snap.others,
            )
        };
        crate::listen::commands::deliver_other_script_players(&sc.world, deliveries);
        out
    };

    // 1. Kiểm tra map_info_files cho dải chiến trường 326..386 và GetTripMode() == 0.
    let mapinfo_378 = sc.world.map_info_files.get(&378).cloned().unwrap_or_default();
    let mapinfo_386 = sc.world.map_info_files.get(&386).cloned().unwrap_or_default();
    report.record(
        "MapList.ini nạp MapInfo cho chiến trường 326-386",
        "378 -> narrow/mapinfo.txt, 386 -> bridge/mapinfo.txt",
        format!("378={mapinfo_378}, 386={mapinfo_386}"),
        mapinfo_378.ends_with(r"narrow\mapinfo.txt") && mapinfo_386.ends_with(r"bridge\mapinfo.txt"),
        format!("{mapinfo_378} | {mapinfo_386}"),
    );

    // 2. Tạo nhân vật kiểm tra 3 cấp: dưới cấp (Lv 39), Sơ (Lv 60 x2), Trung (Lv 95 x2), Cao (Lv 125 x2).
    sc.spawn_player(PlayerCfg {
        level: 39,
        fight_state: 0,
        camp: 1,
        x: 48928,
        y: 102272,
        ..PlayerCfg::new("low39", "Lowbie39")
    });
    let _song_so_hash = sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 1,
        pk_mode: 0,
        fight_state: 0,
        level: 60,
        x: 48928,
        y: 102272,
        life: 5_000,
        mana: 5_000,
        weapon_particular: Some(3),
        skills: vec![(148, 20)],
        ..PlayerCfg::new("song_so", "SongSo")
    });
    let jin_so_hash = sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 2,
        pk_mode: 0,
        fight_state: 0,
        level: 60,
        x: 50944,
        y: 98400,
        life: 1,
        mana: 1_000,
        ..PlayerCfg::new("jin_so", "JinSo")
    });
    sc.with_role_mut("song_so", |r| {
        r.stats.cash = 100_000;
        r.stats.exp = 10_000;
        r.stats.next_exp = 100_000;
        r.stats.apply_skill_state(314, 1, 600);
    });
    sc.with_role_mut("jin_so", |r| {
        r.stats.cash = 100_000;
        r.stats.exp = 10_000;
        r.stats.next_exp = 100_000;
    });

    for (acct, name, world_id, lv, camp) in [
        ("song_trung", "SongTrung", 324, 95, 1),
        ("jin_trung", "JinTrung", 324, 95, 2),
        ("song_cao", "SongCao", 325, 125, 1),
        ("jin_cao", "JinCao", 325, 125, 2),
    ] {
        sc.spawn_player(PlayerCfg {
            camp,
            level: lv,
            fight_state: 0,
            x: 48928,
            y: 102272,
            ..PlayerCfg::new(acct, name)
        });
        sc.with_role_mut(acct, |r| {
            r.world = world_id;
            r.stats.cash = 100_000;
        });
    }

    // 3. Mở cả 3 cấp chiến trường bằng `battlemain.lua::main(battleid, mapid, ruleid, level, seriesid)`.
    let battlemain = r"\script\battles\battlemain.lua";
    let _ = exec_lua(&mut sc, "song_so", battlemain, "main(1, 378, 20, 1, 1001)");
    let _ = exec_lua(&mut sc, "song_trung", battlemain, "main(1, 379, 20, 2, 1001)");
    let _ = exec_lua(&mut sc, "song_cao", battlemain, "main(1, 380, 20, 3, 1001)");

    let (glb_state, states_ok, traps_378, npcs_378) = {
        let bm = sc.world.battles.lock().unwrap();
        let mgr = sc.world.missions.lock().unwrap();
        let st_ok = [378, 379, 380].iter().all(|&w| {
            mgr.get(w, 20).is_some_and(|m| m.get_value(1) == 1 && m.rest_time(39) > 0 && m.rest_time(40) > 0)
                && bm.world(w).is_some_and(|bw| bw.get_game_data(4) == w)
        });
        let traps = sc.world.dynamic_traps.lock().unwrap().keys().filter(|(w, _, _)| *w == 378).count();
        let npcs = sc.world.npcs.lock().unwrap().iter().filter(|n| n.world == 378).count();
        (bm.get_glb(30), st_ok, traps, npcs)
    };
    report.record(
        "battlemain.lua mở 3 cấp Sơ(378)/Trung(379)/Cao(380) + InitMission",
        "GLB_BATTLESTATE=1, MS_STATE=1 + timers 39/40 + traps>0 + NPCs>0",
        format!("glb30={glb_state}, 3_tiers_ok={states_ok}, traps378={traps_378}, npcs378={npcs_378}"),
        glb_state == 1 && states_ok && traps_378 > 0 && npcs_378 >= 6,
        String::new(),
    );

    // 4. Kiểm tra chốt cấp độ báo danh (Lv39 bị từ chối ở 323; Lv60 bị từ chối ở 324).
    let join_song = r"\script\battles\battlejoin1.lua";
    let join_jin = r"\script\battles\battlejoin2.lua";
    let out_low39 = exec_lua(&mut sc, "low39", join_song, "main");
    let low39_rejected = matches!(
        out_low39.dialog,
        Some(crate::lua_vm::LuaDialog::Select { ref text, .. }) if text.contains("40")
    );
    sc.with_role_mut("song_so", |r| r.world = 324);
    let out_wrong_tier = exec_lua(&mut sc, "song_so", join_song, "main");
    let wrong_tier_rejected = matches!(
        out_wrong_tier.dialog,
        Some(crate::lua_vm::LuaDialog::Select { ref text, .. }) if text.contains("Trung cấp") && text.contains("Sơ cấp")
    );
    sc.with_role_mut("song_so", |r| r.world = 323);
    report.record(
        "Chốt cấp độ báo danh 323 (40-79) / 324 (80-119) / 325 (120+)",
        "Lv39 bị chặn ở 323; Lv60 bị chặn ở 324",
        format!("low39_rejected={low39_rejected}, wrong_tier_rejected={wrong_tier_rejected}"),
        low39_rejected && wrong_tier_rejected,
        format!("{:?} | {:?}", out_low39.dialog, out_wrong_tier.dialog),
    );

    // 5. Báo danh & vào trận ở cả 3 cấp (Sơ 323->378, Trung 324->379, Cao 325->380).
    let enter_camp = |sc: &mut ScenarioWorld, acct: &str, script: &str, join_fn: &str| {
        let _ = exec_lua(sc, acct, script, "main");
        let _ = exec_lua(sc, acct, script, join_fn);
        let _ = exec_lua(sc, acct, script, "bt_enterbattle");
    };
    enter_camp(&mut sc, "song_so", join_song, "bt_joinsong");
    enter_camp(&mut sc, "jin_so", join_jin, "bt_joinjin");
    enter_camp(&mut sc, "song_trung", join_song, "bt_joinsong");
    enter_camp(&mut sc, "jin_trung", join_jin, "bt_joinjin");
    enter_camp(&mut sc, "song_cao", join_song, "bt_joinsong");
    enter_camp(&mut sc, "jin_cao", join_jin, "bt_joinjin");

    let (so_worlds, trung_worlds, cao_worlds, so_flags_ok, buff314_cleared) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let w = |a: &str| accounts[a].role.as_ref().unwrap().world;
        let ss = &accounts["song_so"].role.as_ref().unwrap().stats;
        let flags_ok = !ss.death_punish
            && ss.forbid_change_pk
            && ss.pk_mode == 1
            && !ss.allow_create_team
            && ss.cur_camp == 1
            && ss.death_script.ends_with(r"butcher\playerdeath.lua");
        let cleared_314 = ss.skill_states.iter().all(|s| s.skill_id != 314);
        ((w("song_so"), w("jin_so")), (w("song_trung"), w("jin_trung")), (w("song_cao"), w("jin_cao")), flags_ok, cleared_314)
    };
    report.record(
        "Báo danh & vào đúng bản đồ chiến trường 3 cấp (378/379/380)",
        "Sơ=(378,378), Trung=(379,379), Cao=(380,380), SetPunish(0), SetPKFlag(1), xóa buff 314",
        format!("Sơ={so_worlds:?}, Trung={trung_worlds:?}, Cao={cao_worlds:?}, flags={so_flags_ok}, no314={buff314_cleared}"),
        so_worlds == (378, 378) && trung_worlds == (379, 379) && cao_worlds == (380, 380) && so_flags_ok && buff314_cleared,
        String::new(),
    );

    // 6. Khai chiến (`RunMission`) trên map 378, bước qua trap hậu doanh `hometrap1.lua`, hạ gục PvP & kiểm tra ghi điểm tự động!
    let now = sc.world.frames.load(Ordering::Relaxed);
    let butcher_mission = r"\script\battles\butcher\mission.lua";
    crate::listen::commands::run_mission_script_hook(&sc.world, 378, butcher_mission, "RunMission", now, 0);
    // Cho song_so hết thời gian chờ 8s ở hậu doanh rồi bước qua hometrap1.lua.
    sc.with_role_mut("song_so", |r| {
        r.stats.tasks.insert(746, 0); // PL_LASTDEATHTIME = 0
    });
    let _ = exec_lua(&mut sc, "song_so", r"\script\battles\butcher\hometrap1.lua", "main");
    let fs_after_trap = sc.world.accounts.lock().unwrap()["song_so"].role.as_ref().unwrap().stats.fight_state;

    // Đặt hai phe cạnh nhau trên vùng chiến đấu map 378 và đánh PvP thật.
    sc.with_role_mut("song_so", |r| {
        r.x = 40000;
        r.y = 90000;
        r.stats.fight_state = 1;
        r.reset_action_timers();
    });
    sc.with_role_mut("jin_so", |r| {
        r.x = 40040;
        r.y = 90000;
        r.stats.fight_state = 1;
        r.stats.life = 1;
    });
    let out_atk = sc.exec("song_so", &format!("attack {jin_so_hash} 148"));
    sc.tick(20);

    let (jin_hp, jin_exp, jin_cash, ground_cnt, song_kills, song_pts, jin_bekilled, top1) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let ss = &accounts["song_so"].role.as_ref().unwrap().stats;
        let js = &accounts["jin_so"].role.as_ref().unwrap().stats;
        let g = sc.world.ground_items.lock().unwrap().len();
        let bm = sc.world.battles.lock().unwrap();
        let top1 = bm.world(378).and_then(|bw| bw.top_ten_info(1, 1)).map(|(n, v)| (n.to_string(), v));
        (
            js.life,
            js.exp,
            js.cash,
            g,
            ss.tasks.get(&702).copied().unwrap_or(0), // PL_KILLPLAYER
            ss.tasks.get(&751).copied().unwrap_or(0), // PL_TOTALPOINT
            js.tasks.get(&704).copied().unwrap_or(0), // PL_BEKILLED
            top1,
        )
    };
    let kill_scored = fs_after_trap == 1
        && jin_hp == 0
        && jin_exp == 10_000
        && jin_cash == 100_000
        && ground_cnt == 0
        && song_kills == 1
        && song_pts > 0
        && jin_bekilled == 1
        && top1.as_ref().is_some_and(|(n, v)| n == "SongSo" && *v == song_pts);
    report.record(
        "Giao chiến PvP Sơ cấp: chết không phạt + playerdeath.lua ghi điểm & Top10",
        "fs_trap=1, jin HP=0/EXP=10000/cash=100000/ground=0, kills=1, pts>0, Top1=SongSo",
        format!("fs={fs_after_trap}, jin=({jin_hp},{jin_exp},{jin_cash},g={ground_cnt}), kills={song_kills}, pts={song_pts}, bekilled={jin_bekilled}, top1={top1:?}"),
        kill_scored,
        out_atk,
    );

    // 7. Kết thúc cả 3 trận qua `butcher/totaltimer.lua::OnTimer` -> `CloseMission` -> `EndMission` -> `GameOver`.
    let totaltimer = r"\script\battles\butcher\totaltimer.lua";
    let now2 = sc.world.frames.load(Ordering::Relaxed);
    for wid in [378, 379, 380] {
        crate::listen::commands::run_mission_script_hook(&sc.world, wid, totaltimer, "OnTimer", now2, 0);
    }

    let (returned_ok, cleanup_ok, winner_bonus_ok, no_post_shxt_items, glb_reset) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let w = |a: &str| accounts[a].role.as_ref().unwrap().world;
        let ret = (w("song_so"), w("jin_so")) == (323, 323)
            && (w("song_trung"), w("jin_trung")) == (324, 324)
            && (w("song_cao"), w("jin_cao")) == (325, 325);
        let ss = &accounts["song_so"].role.as_ref().unwrap().stats;
        let clean = ss.death_punish
            && !ss.forbid_change_pk
            && ss.pk_mode == 0
            && ss.allow_create_team
            && ss.fight_state == 0
            && ss.death_script.is_empty();
        let pts_end = ss.tasks.get(&751).copied().unwrap_or(0);
        let bonus_ok = pts_end >= song_pts + 1200 && ss.repute() >= 3;
        // Không có vật phẩm hậu-SHXT: mặt nạ 0,11,446/447, lễ bao 6,1,2006, huân công bài 6,1,1773, tiền đồng 4,417.
        let forbidden = |it: &crate::item::ItemInstance| {
            matches!(
                (it.genre, it.detail, it.particular),
                (0, 11, 446) | (0, 11, 447) | (6, 1, 2006) | (6, 1, 1773) | (4, 417, _)
            )
        };
        let clean_items = accounts
            .values()
            .filter_map(|a| a.role.as_ref())
            .all(|r| !r.stats.bag.iter().any(forbidden));
        let glb0 = sc.world.battles.lock().unwrap().get_glb(30) == 0;
        (ret, clean, bonus_ok, clean_items, glb0)
    };
    report.record(
        "Kết thúc 3 cấp (totaltimer -> GameOver): trả về 323/324/325, thưởng SHXT, không lọt đồ hậu-SHXT",
        "trả về (323/324/325), dọn cờ PK/punish, +1200 điểm & danh vọng, sạch đồ hậu-SHXT, GLB30=0",
        format!("returned={returned_ok}, cleanup={cleanup_ok}, bonus={winner_bonus_ok}, shxt_clean={no_post_shxt_items}, glb0={glb_reset}"),
        returned_ok && cleanup_ok && winner_bonus_ok && no_post_shxt_items && glb_reset,
        String::new(),
    );

    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pk_enemy_relation_and_revenge_end_806() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    for (acct, name) in [
        ("acct_a", "HaoHuuA"),
        ("acct_b", "HaoHuuB"),
        ("acct_c", "NguoiLaC"),
        ("acct_d", "NguoiLaD"),
        ("acct_e", "TongKimE"),
        ("acct_f", "TongKimF"),
    ] {
        sc.spawn_player(PlayerCfg {
            camp: 1,
            pk_mode: 1,
            fight_state: 1,
            x: 51200,
            y: 102400,
            ..PlayerCfg::new(acct, name)
        });
    }

    let mut report = ScenarioReport::new("Quan hệ hảo hữu/cừu nhân khi PK & kết thúc cừu sát (#806)");

    // 1. Hảo hữu cừu sát và giết nhau -> giữ nguyên hảo hữu, KHÔNG thêm vào cừu nhân, báo kết thúc cừu sát.
    let _ = sc.exec("acct_a", "friend_invite HaoHuuB");
    let _ = sc.exec("acct_b", "friend_accept HaoHuuA");
    let pid_b = crate::team::fnv1a("acct_b");
    let open_ab = sc.exec("acct_a", &format!("pk_revenge {pid_b}"));
    sc.tick(180);
    let (friend_kept, not_enemy, end_msg_a, end_msg_b) = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        accounts.get_mut("acct_a").unwrap().role.as_mut().unwrap().pending_msgs.clear();
        accounts.get_mut("acct_b").unwrap().role.as_mut().unwrap().pending_msgs.clear();
        accounts.get_mut("acct_b").unwrap().role.as_mut().unwrap().stats.life = 0;
        let now = sc.world.frames.load(Ordering::Relaxed);
        crate::pk::settle_death(&sc.world, &mut accounts, "acct_b", "acct_a", now);
        let ra = accounts["acct_a"].role.as_ref().unwrap();
        let rb = accounts["acct_b"].role.as_ref().unwrap();
        (
            crate::social::is_friend(&rb.stats.social, "HaoHuuA")
                && crate::social::is_friend(&ra.stats.social, "HaoHuuB"),
            !crate::social::is_enemy(&rb.stats.social, "HaoHuuA"),
            ra.pending_msgs.iter().any(|m| m == "Nhiệm vụ cừu sát của bạn kết thúc!"),
            rb.pending_msgs.iter().any(|m| m == "Nhiệm vụ cừu sát của bạn kết thúc!"),
        )
    };
    let step1_ok = open_ab.contains("HaoHuuB cùng với bạn cừu sát!")
        && friend_kept
        && not_enemy
        && end_msg_a
        && end_msg_b;
    report.record(
        "Hảo hữu cừu sát và giết nhau: giữ hảo hữu, không vào cừu nhân, báo kết thúc chuẩn SHXT",
        "friend_kept=true, not_enemy=true, cả 2 nhận \"Nhiệm vụ cừu sát của bạn kết thúc!\"",
        format!("open_ok={}, friend_kept={friend_kept}, not_enemy={not_enemy}, end_msg=({end_msg_a},{end_msg_b})", open_ab.contains("cùng với bạn cừu sát!")),
        step1_ok,
        open_ab,
    );

    // 2. Thân nhân (brothers) & Phu thê (mate_name) bị giết PK -> không thêm vào cừu nhân.
    let (brother_safe, mate_safe) = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let now = sc.world.frames.load(Ordering::Relaxed);
        accounts.get_mut("acct_b").unwrap().role.as_mut().unwrap().stats.life = 500;
        accounts.get_mut("acct_b").unwrap().role.as_mut().unwrap().stats.social.brothers.push("NguoiLaC".into());
        crate::pk::settle_death(&sc.world, &mut accounts, "acct_b", "acct_c", now);
        let b_ok = !crate::social::is_enemy(&accounts["acct_b"].role.as_ref().unwrap().stats.social, "NguoiLaC");

        accounts.get_mut("acct_b").unwrap().role.as_mut().unwrap().stats.life = 500;
        accounts.get_mut("acct_b").unwrap().role.as_mut().unwrap().stats.set_mate_name("NguoiLaD");
        crate::pk::settle_death(&sc.world, &mut accounts, "acct_b", "acct_d", now);
        let m_ok = !crate::social::is_enemy(&accounts["acct_b"].role.as_ref().unwrap().stats.social, "NguoiLaD");
        (b_ok, m_ok)
    };
    report.record(
        "Thân nhân & Phu thê giết nhau trong PK không bị đưa vào Cừu nhân",
        "brother_safe=true, mate_safe=true",
        format!("brother_safe={brother_safe}, mate_safe={mate_safe}"),
        brother_safe && mate_safe,
        String::new(),
    );

    // 3. Người lạ C chủ động cừu sát D, nhưng D giết ngược C -> D pk_value=0 nhưng vẫn vào Cừu nhân của C.
    let pid_d = crate::team::fnv1a("acct_d");
    let _ = sc.exec("acct_c", &format!("pk_revenge {pid_d}"));
    sc.tick(180);
    let (d_pk, d_is_enemy_of_c, c_not_enemy_of_d, revenge_closed) = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let now = sc.world.frames.load(Ordering::Relaxed);
        accounts.get_mut("acct_c").unwrap().role.as_mut().unwrap().stats.life = 0;
        crate::pk::settle_death(&sc.world, &mut accounts, "acct_c", "acct_d", now);
        let rc = accounts["acct_c"].role.as_ref().unwrap();
        let rd = accounts["acct_d"].role.as_ref().unwrap();
        (
            rd.stats.pk_value,
            crate::social::is_enemy(&rc.stats.social, "NguoiLaD"),
            !crate::social::is_enemy(&rd.stats.social, "NguoiLaC"),
            rc.revenge.is_none() && rd.revenge.is_none(),
        )
    };
    let step3_ok = d_pk == 0 && d_is_enemy_of_c && c_not_enemy_of_d && revenge_closed;
    report.record(
        "Người lạ C chủ động cừu sát bị D giết ngược -> D pk=0, D vào cừu nhân của C (1 chiều)",
        "d_pk=0, d_in_c_enemies=true, c_not_in_d_enemies=true, revenge_closed=true",
        format!("d_pk={d_pk}, d_in_c_enemies={d_is_enemy_of_c}, c_not_in_d_enemies={c_not_enemy_of_d}, closed={revenge_closed}"),
        step3_ok,
        String::new(),
    );

    // 4. Kết bạn lại với Cừu nhân -> tự xóa khỏi Cừu nhân và gửi `enemy_removed`.
    let _ = sc.exec("acct_d", "friend_invite NguoiLaC");
    let acc_cd = sc.exec("acct_c", "friend_accept NguoiLaD");
    let (c_enemy_cleared, cd_friends) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let rc = accounts["acct_c"].role.as_ref().unwrap();
        let rd = accounts["acct_d"].role.as_ref().unwrap();
        (
            !crate::social::is_enemy(&rc.stats.social, "NguoiLaD"),
            crate::social::is_friend(&rc.stats.social, "NguoiLaD")
                && crate::social::is_friend(&rd.stats.social, "NguoiLaC"),
        )
    };
    let step4_ok = acc_cd.contains("enemy_removed NguoiLaD") && c_enemy_cleared && cd_friends;
    report.record(
        "Kết bạn lại với Cừu nhân -> xóa khỏi Cừu nhân và phát enemy_removed",
        "acc_cd chứa enemy_removed NguoiLaD, c_enemy_cleared=true, cd_friends=true",
        format!("has_ev={}, cleared={c_enemy_cleared}, friends={cd_friends}", acc_cd.contains("enemy_removed NguoiLaD")),
        step4_ok,
        acc_cd,
    );

    // 5. Map không phạt chết (Tống Kim/Lôi Đài: death_punish=false) hoặc fight_state=0 -> KHÔNG ghi cừu nhân.
    let (no_punish_no_enemy, safe_no_enemy) = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let now = sc.world.frames.load(Ordering::Relaxed);
        accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.death_punish = false;
        crate::pk::settle_death(&sc.world, &mut accounts, "acct_f", "acct_e", now);
        let ok1 = !crate::social::is_enemy(&accounts["acct_f"].role.as_ref().unwrap().stats.social, "TongKimE");

        accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.death_punish = true;
        accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.fight_state = 0;
        crate::pk::settle_death(&sc.world, &mut accounts, "acct_f", "acct_e", now);
        let ok2 = !crate::social::is_enemy(&accounts["acct_f"].role.as_ref().unwrap().stats.social, "TongKimE");
        (ok1, ok2)
    };
    report.record(
        "Chết ở map không phạt chết (death_punish=false) hoặc phi chiến đấu không ghi Cừu nhân",
        "no_punish_no_enemy=true, safe_no_enemy=true",
        format!("no_punish_no_enemy={no_punish_no_enemy}, safe_no_enemy={safe_no_enemy}"),
        no_punish_no_enemy && safe_no_enemy,
        String::new(),
    );

    // 6. Dùng Thổ Địa Phù (`UseTownPortal`) hoặc chuyển map khác -> đóng cừu sát & báo kết thúc.
    {
        let mut accounts = sc.world.accounts.lock().unwrap();
        accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.fight_state = 1;
        accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.life = 500;
        accounts.get_mut("acct_e").unwrap().role.as_mut().unwrap().stats.life = 500;
    }
    let pid_f = crate::team::fnv1a("acct_f");
    let _ = sc.exec("acct_e", &format!("pk_revenge {pid_f}"));
    sc.tick(180);
    // Simulate `UseTownPortal` (`set_fight_state(0)`).
    let portal_closed = {
        {
            let mut accounts = sc.world.accounts.lock().unwrap();
            accounts.get_mut("acct_e").unwrap().role.as_mut().unwrap().pending_msgs.clear();
            accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().pending_msgs.clear();
            accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.set_fight_state(0);
        }
        sc.tick(1);
        let accounts = sc.world.accounts.lock().unwrap();
        let re = accounts["acct_e"].role.as_ref().unwrap();
        let rf = accounts["acct_f"].role.as_ref().unwrap();
        re.revenge.is_none()
            && rf.revenge.is_none()
            && re.pending_msgs.iter().any(|m| m == "Nhiệm vụ cừu sát của bạn kết thúc!")
            && rf.pending_msgs.iter().any(|m| m == "Nhiệm vụ cừu sát của bạn kết thúc!")
    };
    // Re-open revenge then change subworld without changing fight_state.
    {
        let mut accounts = sc.world.accounts.lock().unwrap();
        accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().stats.set_fight_state(1);
    }
    let _ = sc.exec("acct_e", &format!("pk_revenge {pid_f}"));
    sc.tick(180);
    let warp_closed = {
        {
            let mut accounts = sc.world.accounts.lock().unwrap();
            accounts.get_mut("acct_e").unwrap().role.as_mut().unwrap().pending_msgs.clear();
            accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().pending_msgs.clear();
            accounts.get_mut("acct_f").unwrap().role.as_mut().unwrap().world = 1;
        }
        sc.tick(1);
        let accounts = sc.world.accounts.lock().unwrap();
        let re = accounts["acct_e"].role.as_ref().unwrap();
        let rf = accounts["acct_f"].role.as_ref().unwrap();
        re.revenge.is_none()
            && rf.revenge.is_none()
            && re.pending_msgs.iter().any(|m| m == "Nhiệm vụ cừu sát của bạn kết thúc!")
            && rf.pending_msgs.iter().any(|m| m == "Nhiệm vụ cừu sát của bạn kết thúc!")
    };
    report.record(
        "Đóng cừu sát khi về thành (Thổ Địa Phù / SetFightState) hoặc chuyển map khác",
        "portal_closed=true, warp_closed=true",
        format!("portal_closed={portal_closed}, warp_closed={warp_closed}"),
        portal_closed && warp_closed,
        String::new(),
    );

    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_emei_282_fatally_strike_res_pk_and_shxt_skills_table_105() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Nga Mi 282 fatallystrikeres_p trong PK, đủ thuộc tính 282/332 (#105) và sạch skill 120 cả 10 phái (#131/#782)",
    );

    sc.spawn_player(PlayerCfg {
        faction: "峨嵋派",
        series: 2,
        camp: 1,
        pk_mode: 0,
        team_id: 55,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 5_000,
        skills: vec![(282, 20), (332, 20)],
        ..PlayerCfg::new("em282", "NgaMi282")
    });
    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        pk_mode: 0,
        team_id: 55,
        fight_state: 1,
        x: 1064,
        y: 1000,
        life: 10_000,
        mana: 5_000,
        ..PlayerCfg::new("ally282", "DongDoi282")
    });
    sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 2,
        pk_mode: 2,
        team_id: 0,
        fight_state: 1,
        x: 1120,
        y: 1000,
        life: 10_000,
        mana: 5_000,
        ..PlayerCfg::new("atk282", "SatThu282")
    });

    let run_fatal_blow = |sc: &mut ScenarioWorld| -> i32 {
        sc.with_role_mut("ally282", |r| {
            r.stats.life_max = 10_000;
            r.stats.life = 10_000;
            r.stats.mana_max = 5_000;
            r.stats.mana = 5_000;
        });
        let mut eval = crate::player::EvaluatedSkillDamage::default();
        eval.fatally_strike_pct = 100; // 100% kích hoạt chí mạng (fatally strike)
        eval.do_hurt = 0;
        let blow = crate::pk::Blow {
            eval: &eval,
            attack_rating: 10_000,
            is_melee: true,
            uses_ar: false,
            now: 100,
            seed: 42,
        };
        let mut accounts = sc.world.accounts.lock().unwrap();
        let mut attacker = accounts.get_mut("atk282").unwrap().role.take().unwrap();
        let target = accounts.get_mut("ally282").unwrap().role.as_mut().unwrap();
        let _ = crate::pk::strike(
            &sc.world.player_tables,
            &mut attacker,
            "atk282",
            target,
            "ally282",
            &blow,
        );
        let lost = 10_000 - target.stats.life;
        accounts.get_mut("atk282").unwrap().role = Some(attacker);
        lost
    };

    // 1. Chưa bật vòng sáng 282 -> fatally_strike gây 25% HP hiện tại (2500).
    let dmg_no_282 = run_fatal_blow(&mut sc);

    // 2. Bật vòng sáng 282 (Thanh Âm Phạn Xướng lv 20) -> tick aura đến nhịp % 10 == 0.
    let out_282 = sc.exec("em282", "aura 282");
    sc.tick(15);
    let (eb282_hit, eb282_fres, eb282_frz, eb282_poi, eb282_stn) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let eb = accounts["ally282"].role.as_ref().unwrap().stats.compute_equip_bonuses();
        (eb.hit_recover, eb.fatally_strike_res, eb.freeze_reduce, eb.poison_reduce, eb.stun_reduce)
    };
    let dmg_with_282 = run_fatal_blow(&mut sc);
    // Với fatallystrikeres_p = 20%: (100 - 20) * (10000 / 4) / 100 = 2000 (giảm đúng 20% so với 2500).
    let ok_282_pk = !out_282.contains("fail ")
        && dmg_no_282 == 2_500
        && eb282_fres == 20
        && dmg_with_282 == 2_000
        && eb282_hit > 0
        && eb282_frz > 0
        && eb282_poi > 0
        && eb282_stn > 0;
    report.record(
        "Vòng sáng 282 (cấp 20) đủ 5 thuộc tính và giảm sát thương chí mạng trong PK (2500 -> 2000)",
        "dmg=2500->2000, fres=20, hit/frz/poi/stn > 0",
        format!(
            "dmg={dmg_no_282}->{dmg_with_282}, fres={eb282_fres}, hit={eb282_hit}, frz={eb282_frz}, poi={eb282_poi}, stn={eb282_stn}"
        ),
        ok_282_pk,
        out_282,
    );

    // 3. Chuyển sang vòng sáng 332 (Phổ Độ Chúng Sinh lv 20): kiểm tra allres_p + hồi HP/MP cho đồng minh.
    sc.with_role_mut("ally282", |r| {
        r.stats.life_max = 10_000;
        r.stats.life = 2_000;
        r.stats.mana_max = 5_000;
        r.stats.mana = 1_000;
    });
    let out_332 = sc.exec("em282", "aura 332");
    {
        let root = sc.world.root.lock().unwrap();
        let mut accounts = sc.world.accounts.lock().unwrap();
        let mut npcs = sc.world.npcs.lock().unwrap();
        let mut pk_kills = Vec::new();
        let team_leaders = HashMap::new();
        let base = sc.world.frames.load(Ordering::Relaxed);
        for step in 1..=20u64 {
            crate::aura::tick_auras(
                base + step,
                &root,
                &sc.world.player_tables,
                &sc.world.safe_zones,
                &mut accounts,
                &mut npcs,
                &mut pk_kills,
                &team_leaders,
            );
        }
    }
    let (hp_332, mp_332, allres_332) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let st = &accounts["ally282"].role.as_ref().unwrap().stats;
        let eb = st.compute_equip_bonuses();
        (st.life, st.mana, (eb.rphy, eb.rcold, eb.rfire, eb.rlight, eb.rpois))
    };
    let ok_332 = !out_332.contains("fail ")
        && hp_332 > 2_000
        && mp_332 > 1_000
        && allres_332.0 > 0
        && allres_332.1 > 0
        && allres_332.2 > 0
        && allres_332.3 > 0
        && allres_332.4 > 0;
    report.record(
        "Vòng sáng 332 (cấp 20) hồi HP, hồi MP và tăng kháng tất cả cho đồng minh",
        "hp>2000, mp>1000, 5 kháng > 0",
        format!("hp={hp_332}, mp={mp_332}, res={allres_332:?}"),
        ok_332,
        out_332,
    );

    // 4. Kiểm tra data/server/script/global/skills_table.lua: sạch 100% skill 120/150 hậu SHXT trong tbAllSkill cả 10 phái.
    let post_shxt_found: Vec<&str> = {
        let root = sc.world.root.lock().unwrap();
        let txt = root.read_text(r"\script\global\skills_table.lua").unwrap_or_default();
        let tb_pos = txt.find("tbAllSkill").unwrap_or(txt.len());
        let tb_tail = &txt[tb_pos..];
        let banned = [
            "708", "709", "710", "711", "712", "713", "714", "715", "716", "717",
            "1055", "1058", "1061", "1063", "1066", "1069", "1073", "1075", "1078", "1080", "1114",
        ];
        banned
            .into_iter()
            .filter(|id| {
                tb_tail
                    .split(|c: char| !c.is_ascii_digit())
                    .any(|tok| tok == *id)
            })
            .collect()
    };
    report.record(
        "tbAllSkill trong skills_table.lua sạch 100% skill hậu SHXT (708..717, 150+) cả 10 phái",
        "found=[]",
        format!("found={post_shxt_found:?}"),
        post_shxt_found.is_empty(),
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pr5_pk_relation_knockback_scale_revenge_780() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "PR 5 (#780): Luật PK (HIGH-11), đẩy lùi chặn tường (HIGH-15), scale(0) (HIGH-25), cừu sát 200 frame (LOW-01)",
    );

    sc.spawn_player(PlayerCfg {
        camp: 1,
        pk_mode: 0, // Luyện công
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 5_000,
        ..PlayerCfg::new("p_ex", "LuyenCong")
    });
    sc.spawn_player(PlayerCfg {
        camp: 2,
        pk_mode: 2, // Đồ sát
        fight_state: 1,
        x: 1032,
        y: 1000,
        life: 5_000,
        ..PlayerCfg::new("p_bt", "DoSat")
    });
    sc.spawn_player(PlayerCfg {
        camp: 4, // CAMP_FREE
        pk_mode: 0,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 5_000,
        ..PlayerCfg::new("p_free1", "TuDo1")
    });
    sc.spawn_player(PlayerCfg {
        camp: 4, // CAMP_FREE
        pk_mode: 2,
        fight_state: 1,
        x: 1032,
        y: 1000,
        life: 5_000,
        ..PlayerCfg::new("p_free2", "TuDo2")
    });

    // 1. HIGH-11: self-defense against Butcher & CAMP_FREE vs CAMP_FREE & safe_zone before revenge.
    let (r_defend, r_free, r_safe_rev) = {
        let mut acc = sc.world.accounts.lock().unwrap();
        let ex = acc["p_ex"].role.as_ref().unwrap();
        let bt = acc["p_bt"].role.as_ref().unwrap();
        let r_defend = crate::pk::relation(ex, bt, "p_bt");
        let f1 = acc["p_free1"].role.as_ref().unwrap();
        let f2 = acc["p_free2"].role.as_ref().unwrap();
        let r_free = crate::pk::relation(f1, f2, "p_free2");
        acc.get_mut("p_ex").unwrap().role.as_mut().unwrap().revenge = Some(crate::pk::Revenge {
            aim: "p_bt".into(),
            launcher: true,
            start_tick: 0,
            active: true,
        });
        acc.get_mut("p_ex").unwrap().role.as_mut().unwrap().stats.fight_state = 0;
        let ex2 = acc["p_ex"].role.as_ref().unwrap();
        let bt2 = acc["p_bt"].role.as_ref().unwrap();
        let r_safe_rev = crate::pk::relation(ex2, bt2, "p_bt");
        acc.get_mut("p_ex").unwrap().role.as_mut().unwrap().revenge = None;
        acc.get_mut("p_ex").unwrap().role.as_mut().unwrap().stats.fight_state = 1;
        (r_defend, r_free, r_safe_rev)
    };
    report.record(
        "HIGH-11: Luyện công tự vệ trước Đồ sát, CAMP_FREE vs CAMP_FREE = Enemy, safe_zone chặn trước cừu sát",
        "defend=Enemy, free=Enemy, safe_rev=None",
        format!("defend={r_defend:?}, free={r_free:?}, safe_rev={r_safe_rev:?}"),
        r_defend == crate::pk::Relation::Enemy
            && r_free == crate::pk::Relation::Enemy
            && r_safe_rev == crate::pk::Relation::None,
        String::new(),
    );

    // 2. HIGH-25: PkConfig::scale(0) == 0, Khí Tâm Phù (181) deals 0 dmg in PvP, no god-mode leech.
    let scale_zero = sc.world.player_tables.pk.scale(0);
    let (dmg_181, leech_god_gain) = {
        let mut acc = sc.world.accounts.lock().unwrap();
        let [Some(a), Some(t)] = acc.get_disjoint_mut(["p_bt", "p_ex"]) else { panic!() };
        let (a, t) = (a.role.as_mut().unwrap(), t.role.as_mut().unwrap());
        let eval_181 = crate::player::EvaluatedSkillDamage {
            stun_pct: 100,
            stun_frames: 18,
            ..Default::default()
        };
        let blow_181 = crate::pk::Blow {
            eval: &eval_181,
            attack_rating: 10_000,
            is_melee: false,
            uses_ar: false,
            now: 10,
            seed: 1,
        };
        let dmg_181 = crate::pk::strike(&sc.world.player_tables, a, "p_bt", t, "p_ex", &blow_181).unwrap();

        a.stats.life = 1000;
        t.dev_flags.god = true;
        let eval_phys = crate::player::EvaluatedSkillDamage {
            phys_dmg: 1000,
            steal_life: 50,
            is_outer: true,
            ..Default::default()
        };
        let blow_phys = crate::pk::Blow {
            eval: &eval_phys,
            attack_rating: 10_000,
            is_melee: true,
            uses_ar: false,
            now: 11,
            seed: 2,
        };
        let _ = crate::pk::strike(&sc.world.player_tables, a, "p_bt", t, "p_ex", &blow_phys);
        let gain = a.stats.life - 1000;
        t.dev_flags.god = false;
        (dmg_181, gain)
    };
    report.record(
        "HIGH-25: scale(0)=0, Khí Tâm Phù (181) gây 0 dmg PvP, không hút máu mục tiêu god mode",
        "scale(0)=0, dmg_181=0, leech_god=0",
        format!("scale(0)={scale_zero}, dmg_181={dmg_181}, leech_god={leech_god_gain}"),
        scale_zero == 0 && dmg_181 == 0 && leech_god_gain == 0,
        String::new(),
    );

    // 3. HIGH-15: knockback_p in PvP stops at OBSTACLE_NORMAL wall.
    let (region, block_cell, _, _) = jx_data::locate_with_offset(1032 + 32, 1000);
    let mut obs: jx_data::Obstacles = Box::new([0u8; 512]);
    obs[block_cell] = 1;
    let mut wall_map = std::collections::HashMap::new();
    wall_map.insert((53, region.0, region.1), obs);
    let (kb_x_before, kb_x_after) = {
        let mut acc = sc.world.accounts.lock().unwrap();
        let [Some(a), Some(t)] = acc.get_disjoint_mut(["p_ex", "p_bt"]) else { panic!() };
        let (a, t) = (a.role.as_mut().unwrap(), t.role.as_mut().unwrap());
        a.x = 1000;
        a.y = 1000;
        t.x = 1032;
        t.y = 1000;
        let before = t.x;
        let eval_kb = crate::player::EvaluatedSkillDamage {
            phys_dmg: 100,
            knockback_pct: 100,
            is_outer: true,
            ..Default::default()
        };
        let blow_kb = crate::pk::Blow {
            eval: &eval_kb,
            attack_rating: 10_000,
            is_melee: true,
            uses_ar: false,
            now: 12,
            seed: 3,
        };
        let _ = crate::pk::strike_detailed_with_obstacles(
            &sc.world.player_tables,
            a,
            "p_ex",
            t,
            "p_bt",
            &blow_kb,
            Some(&wall_map),
        );
        (before, t.x)
    };
    report.record(
        "HIGH-15: Đẩy lùi PvP kiểm tra vật cản, không đẩy xuyên tường",
        "1032 <= x_after < 1064 (không xuyên tới 1096)",
        format!("x={kb_x_before}->{kb_x_after}"),
        kb_x_after >= kb_x_before && kb_x_after < 1064,
        String::new(),
    );

    // 4. LOW-01: REVENGE_COUNTDOWN == 200 frames.
    report.record(
        "LOW-01: REVENGE_COUNTDOWN = 200 frame theo KPlayerPK::EnmityPKOpen",
        "200",
        format!("{}", crate::pk::REVENGE_COUNTDOWN),
        crate::pk::REVENGE_COUNTDOWN == 200,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

