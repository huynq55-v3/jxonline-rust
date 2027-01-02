use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_kunlun_curses_replenish_and_181_339() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Côn Lôn: bùa chú 175/392/393/394 và 181 (#339)");

    sc.spawn_player(PlayerCfg {
        faction: "昆仑派",
        series: 4,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 500,
        mana: 100,
        ..PlayerCfg::new("kl_target", "MucTieu")
    });

    // Apply negative life_replenish_v and mana_replenish_v curse (like 393/394).
    let now = sc.world.frames.load(Ordering::Relaxed);
    sc.with_role_mut("kl_target", |r| {
        r.stats.life_max = 1_000;
        r.stats.life = 500;
        r.stats.mana_max = 1_000;
        r.stats.mana = 100;
        r.status.apply_curse(
            now,
            &crate::player::EvaluatedCurse {
                skill_id: 393,
                duration_frames: 200,
                life_replenish_v: -200,
                mana_replenish_v: -60,
                ..Default::default()
            },
        );
    });

    // Run 30 real server frames (`game_tick` fires 10-frame regen checks): HP clamps at >= 1, MP clamps at 0.
    let mut fx = crate::listen::NpcFx::default();
    for _ in 0..30 {
        crate::listen::game_tick(&sc.world, &mut fx);
    }
    let (hp_after, mp_after) = (sc.role_snapshot("kl_target").0, sc.role_snapshot("kl_target").1);
    report.record(
        "Bùa trừ hồi máu/mana (393/394) áp mỗi 10 frame và dừng ở biên (HP>=1, MP>=0)",
        "hp < 500 && hp >= 1, mp == 0",
        format!("hp={hp_after}, mp={mp_after}"),
        hp_after >= 1 && hp_after < 500 && mp_after == 0,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_skill_audit_fixes_cast_speed_range_ret_fallback_and_orbit_780() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Audit kỹ năng (#780): bùa 175 cast_speed, bùa 392 phản đòn tầm xa, bỏ fallback 10% HP/712, mnew MoveKind=3 (384)",
    );

    // 1. Côn Lôn 175 (Khi Hàn Ngạo Tuyết): giảm cast_speed làm tăng action_frames nội công
    // (`KNpc::DoMagic` 0x08096e80 / `KNpcAttribModify::CastSpeedV` 0x080ae680).
    sc.spawn_player(PlayerCfg {
        faction: "峨嵋派",
        series: 2,
        camp: 1,
        pk_mode: 2,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 5_000,
        mana: 5_000,
        skills: vec![(80, 20), (85, 20)], // 80 nội công (IsPhysical=0), 85 ngoại công (IsPhysical=1)
        ..PlayerCfg::new("em_caster", "NgaMi")
    });
    sc.spawn_dummy(DummyCfg {
        id: 7801,
        x: 1120,
        y: 1000,
        hp: 100_000,
        ..DummyCfg::new(7801, 1120, 1000, 100_000)
    });

    let now0 = sc.world.frames.load(Ordering::Relaxed);
    let (base_magic_frames, base_phys_frames) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["em_caster"].role.as_ref().unwrap();
        (
            r.action_frames(&sc.world.player_tables, 80, now0),
            r.action_frames(&sc.world.player_tables, 85, now0),
        )
    };
    // Áp bùa 175 cấp 20 (castspeed_v âm) lên NgaMi.
    let curse_175 = {
        let root = sc.world.root.lock().unwrap();
        sc.world.player_tables.skill_def(175).unwrap().evaluate_curse(&root, 175, 20)
    };
    sc.with_role_mut("em_caster", |r| {
        r.status.apply_curse(now0, &curse_175);
    });
    let (cursed_magic_frames, cursed_phys_frames) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["em_caster"].role.as_ref().unwrap();
        (
            r.action_frames(&sc.world.player_tables, 80, now0),
            r.action_frames(&sc.world.player_tables, 85, now0),
        )
    };
    let first_cast = sc.exec("em_caster", "attack 7801 80");
    // Chạy đúng `base_magic_frames` tick: chưa đủ nhịp khi dính bùa 175 -> phải `fail too_fast`.
    sc.tick(base_magic_frames as u64);
    let early_cast = sc.exec("em_caster", "attack 7801 80");
    // Chạy thêm phần chênh lệch: đủ nhịp -> thi triển thành công.
    sc.tick((cursed_magic_frames - base_magic_frames) as u64);
    let ready_cast = sc.exec("em_caster", "attack 7801 80");

    let step1_ok = curse_175.cast_speed_v < 0
        && cursed_magic_frames > base_magic_frames
        && cursed_phys_frames == base_phys_frames
        && first_cast.contains("ok attack 7801")
        && early_cast.contains("fail too_fast")
        && ready_cast.contains("ok attack 7801");
    report.record(
        "Côn Lôn 175 (castspeed_v) kéo dài nhịp ra chiêu nội công, không ảnh hưởng ngoại công",
        "cursed_magic > base_magic, cursed_phys == base_phys, cast sớm bị fail too_fast",
        format!(
            "curse_cs={}, magic={base_magic_frames}->{cursed_magic_frames}, phys={base_phys_frames}->{cursed_phys_frames}, early={}",
            curse_175.cast_speed_v,
            early_cast.trim()
        ),
        step1_ok,
        format!("{early_cast}{ready_cast}"),
    );

    // 2. Côn Lôn 392 (Thúc Phược Chú): giảm phản đòn tầm xa trong PvP
    // (`KNpcAttribModify::RangeDamageReturnP` 0x080adfb0 / `KNpc::CalcDamage` 0x0809e790).
    sc.spawn_player(PlayerCfg {
        faction: "翠烟门",
        series: 2,
        camp: 2,
        pk_mode: 2,
        fight_state: 1,
        x: 1120,
        y: 1000,
        life: 10_000,
        mana: 5_000,
        skills: vec![(100, 20)], // Hộ Thể Hàn Băng: rangedamagereturn_p
        ..PlayerCfg::new("cy_reflect", "ThuyYen")
    });
    sc.spawn_player(PlayerCfg {
        faction: "唐门",
        series: 1,
        camp: 3,
        pk_mode: 2,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 5_000,
        skills: vec![(45, 20)],
        ..PlayerCfg::new("tm_ranged", "DuongMon")
    });
    sc.exec("cy_reflect", "cast 100");
    let now_pvp = sc.world.frames.load(Ordering::Relaxed);
    let eval_ranged = crate::player::EvaluatedSkillDamage {
        phys_dmg: 2_000,
        ..Default::default()
    };
    let blow = crate::pk::Blow {
        eval: &eval_ranged,
        attack_rating: 1_000,
        is_melee: false,
        uses_ar: false,
        now: now_pvp,
        seed: 0x1234,
    };
    let ret_before = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let mut attacker = accounts.get_mut("tm_ranged").unwrap().role.take().unwrap();
        let mut target = accounts.get_mut("cy_reflect").unwrap().role.take().unwrap();
        let hp0 = attacker.stats.life;
        let _ = crate::pk::strike(
            &sc.world.player_tables,
            &mut attacker,
            "tm_ranged",
            &mut target,
            "cy_reflect",
            &blow,
        );
        let lost = hp0 - attacker.stats.life;
        attacker.stats.life = hp0;
        target.stats.life = target.stats.life_max;
        accounts.get_mut("tm_ranged").unwrap().role = Some(attacker);
        accounts.get_mut("cy_reflect").unwrap().role = Some(target);
        lost
    };
    let curse_392 = {
        let root = sc.world.root.lock().unwrap();
        sc.world.player_tables.skill_def(392).unwrap().evaluate_curse(&root, 392, 20)
    };
    sc.with_role_mut("cy_reflect", |r| {
        r.status.apply_curse(now_pvp, &curse_392);
    });
    let ret_after = {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let mut attacker = accounts.get_mut("tm_ranged").unwrap().role.take().unwrap();
        let mut target = accounts.get_mut("cy_reflect").unwrap().role.take().unwrap();
        let hp0 = attacker.stats.life;
        let _ = crate::pk::strike(
            &sc.world.player_tables,
            &mut attacker,
            "tm_ranged",
            &mut target,
            "cy_reflect",
            &blow,
        );
        let lost = hp0 - attacker.stats.life;
        accounts.get_mut("tm_ranged").unwrap().role = Some(attacker);
        accounts.get_mut("cy_reflect").unwrap().role = Some(target);
        lost
    };
    let step2_ok = curse_392.range_return_p < 0 && ret_before > 0 && ret_after < ret_before;
    report.record(
        "Côn Lôn 392 (rangedamagereturn_p) làm giảm sát thương phản đòn tầm xa trong PvP",
        "ret_before > 0 && ret_after < ret_before",
        format!(
            "curse_ret={}, ret_before={ret_before}, ret_after={ret_after}",
            curse_392.range_return_p
        ),
        step2_ok,
        String::new(),
    );

    // 3. Bỏ fallback hồi 10% máu / đầy thể lực (#306) và bỏ hardcode 712:
    // Buff cấp thấp không ghi đè được buff cấp cao -> không được hồi máu hay hồi thể lực giả.
    sc.spawn_player(PlayerCfg {
        faction: "天王帮",
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 500,
        mana: 5_000,
        skills: vec![(33, 5)],
        ..PlayerCfg::new("tw_buff", "ThienVuong")
    });
    sc.with_role_mut("tw_buff", |r| {
        r.stats.life_max = 2_000;
        r.stats.life = 500;
        r.stats.stamina_max = 200;
        r.stats.stamina = 40;
        // Đã có trạng thái 33 cấp 20 -> cast 33 cấp 5 bị từ chối ghi đè (`apply_skill_state == false`).
        r.stats.apply_skill_state(33, 20, 1_000);
    });
    let buff_resp = sc.exec("tw_buff", "cast 33");
    let (hp_no_fb, sp_no_fb) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let r = accounts["tw_buff"].role.as_ref().unwrap();
        (r.stats.life, r.stats.stamina)
    };
    let step3_ok = hp_no_fb <= 500 && sp_no_fb == 40;
    report.record(
        "Không hồi 10% máu / đầy thể lực giả khi buff không ghi đè được (#306)",
        "hp <= 500 (trừ phí kỹ năng, không hồi +10%), stamina == 40",
        format!("hp={hp_no_fb}, stamina={sp_no_fb}"),
        step3_ok,
        buff_resp,
    );

    // 4. Ngũ Độc 384 (MoveKind=3): gói `mnew` gửi kèm bán kính quỹ đạo dương (>0) để client quay bám người đánh.
    sc.spawn_player(PlayerCfg {
        faction: "五毒教",
        series: 1,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 5_000,
        mana: 5_000,
        weapon_particular: Some(1), // Đao bắt buộc cho Bách Độc Xuyên Tâm (384)
        skills: vec![(384, 20)],
        ..PlayerCfg::new("wd_orbit", "NguDoc")
    });
    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1080,
        y: 1000,
        life: 5_000,
        mana: 5_000,
        ..PlayerCfg::new("wd_obs", "QuanSat")
    });
    let (obs_tx, obs_rx) = std::sync::mpsc::channel::<String>();
    {
        let obs_sid = sc.world.accounts.lock().unwrap()["wd_obs"].active_session.unwrap();
        sc.world.push_txs.lock().unwrap().insert(obs_sid, obs_tx);
    }
    sc.exec("wd_orbit", "cast 384 1060 1000");
    sc.tick(20);
    let mnew_384 = obs_rx
        .try_iter()
        .flat_map(|chunk| chunk.lines().map(str::to_string).collect::<Vec<_>>())
        .find(|e| e.starts_with("mnew ") && e.split_whitespace().nth(3) == Some("384"));
    let (mk_384, arg_384) = mnew_384
        .as_deref()
        .map(|line| {
            let p: Vec<&str> = line.split_whitespace().collect();
            (
                p.get(9).and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1),
                p.get(12).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0),
            )
        })
        .unwrap_or((-1, 0));
    let step4_ok = mk_384 == 3 && arg_384 >= 50;
    report.record(
        "Ngũ Độc 384 gửi gói mnew với move_kind=3 và arg=speed+50 (bán kính quay bám người đánh)",
        "move_kind == 3 && arg >= 50",
        format!("move_kind={mk_384}, arg={arg_384}, line={mnew_384:?}"),
        step4_ok,
        mnew_384.unwrap_or_default(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pr7_curses_speed_duration_780() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "PR 7 (#780): fastwalkrun_p tuyến tính (HIGH-21), bùa Côn Lôn PvP AoE (HIGH-24), CastSpeedV NPC (MED-09), SetStateSkillEffect không reset thời gian (MED-10), thời lượng 150 Lv30 (MED-11)",
    );

    // 1. HIGH-21: fastwalkrun_p curse adds linearly with equip/buff speed_pct (KNpcAttribModify::FastWalkRunP).
    sc.spawn_player(PlayerCfg {
        level: 80,
        series: 4,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        ..PlayerCfg::new("p_spd", "TocChay")
    });
    let (base_rs, buffed_rs, cursed_rs) = {
        let mut acc = sc.world.accounts.lock().unwrap();
        let r = acc.get_mut("p_spd").unwrap().role.as_mut().unwrap();
        let base_rs = r.stats.run_speed;
        r.stats.apply_skill_state(171, 1, 1800);
        r.stats.set_aura_bonus(
            171,
            crate::player::AuraStateBonus {
                speed_pct: 60,
                ..Default::default()
            },
        );
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        let buffed_rs = r.stats.run_speed;
        let line = r.stats.stat_line_with_curse(&sc.world.player_tables, -50);
        let cursed_rs = line
            .split_whitespace()
            .find_map(|tok| tok.strip_prefix("rs="))
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(-1);
        (base_rs, buffed_rs, cursed_rs)
    };
    let want_cursed_rs = (base_rs * (100 + 60 - 50) / 100).max(1);
    let wrong_mult_rs = (buffed_rs * 50 / 100).max(1);
    report.record(
        "HIGH-21: fastwalkrun_p -50% cộng tuyến tính với buff +60% (không nhân chồng)",
        format!("rs={want_cursed_rs} (khác kiểu nhân sai {wrong_mult_rs})"),
        format!("base_rs={base_rs}, buffed_rs={buffed_rs}, cursed_rs={cursed_rs}"),
        cursed_rs == want_cursed_rs && cursed_rs != wrong_mult_rs,
        String::new(),
    );

    // 2. HIGH-24: Verify all 6 Kunlun curses are recognized as curses with AoE radius 3
    //    and casting 174 in PvP curses both primary target and nearby enemy within 3 cells.
    let mut bad_kunlun = Vec::new();
    for sid in [90u16, 174, 175, 392, 393, 394] {
        let ok = sc
            .world
            .player_tables
            .skill_def(sid)
            .is_some_and(|d| d.is_curse() && d.aoe_cells() == 3);
        if !ok {
            bad_kunlun.push(sid);
        }
    }
    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 4,
        faction: "昆仑派",
        camp: 1,
        fight_state: 1,
        pk_mode: 1,
        mana: 5_000,
        x: 1200,
        y: 1000,
        skills: vec![(174, 20)],
        ..PlayerCfg::new("kl_caster", "ConLonBua")
    });
    sc.spawn_player(PlayerCfg {
        level: 80,
        series: 0,
        camp: 2,
        fight_state: 1,
        pk_mode: 1,
        x: 1240,
        y: 1000,
        ..PlayerCfg::new("kl_tgt1", "MucTieu1")
    });
    sc.spawn_player(PlayerCfg {
        level: 80,
        series: 0,
        camp: 2,
        fight_state: 1,
        pk_mode: 1,
        x: 1280,
        y: 1000,
        ..PlayerCfg::new("kl_tgt2", "MucTieu2")
    });
    let t1_hash = crate::team::fnv1a("kl_tgt1");
    let resp_174 = crate::listen::commands::attack_player_target(&sc.world, "kl_caster", t1_hash, 174, 500);
    let (c1, c2) = {
        let acc = sc.world.accounts.lock().unwrap();
        let has = |k: &str| {
            acc[k]
                .role
                .as_ref()
                .unwrap()
                .status
                .curses
                .iter()
                .any(|c| c.skill_id == 174)
        };
        (has("kl_tgt1"), has("kl_tgt2"))
    };
    report.record(
        "HIGH-24: 6 bùa Côn Lôn (90/174/175/392/393/394) đều có is_curse & aoe_cells=3, PvP trúng cả 2 mục tiêu",
        "bad=[], c1=true, c2=true",
        format!("bad={bad_kunlun:?}, c1={c1}, c2={c2}"),
        bad_kunlun.is_empty() && c1 && c2,
        resp_174,
    );

    // 3. MED-09: CastSpeedV curse (175) slows NPC cast cadence in PvE via real tick_npcs.
    let mob = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(78009, 1600, 1000, 50_000)
    });
    sc.spawn_player(PlayerCfg {
        level: 80,
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1750,
        y: 1000,
        ..PlayerCfg::new("p_bait", "MoiNhu")
    });
    let (unc_next, cur_next) = {
        let mut acc = sc.world.accounts.lock().unwrap();
        let mut npcs = sc.world.npcs.lock().unwrap();
        let n_idx = npcs.iter().position(|n| n.id == mob).unwrap();
        npcs[n_idx].cast_frame = 20;
        npcs[n_idx].attack_frame = 18;
        npcs[n_idx].ai_mode = 1; // Aggressive -> FollowAttack with ranged skill
        npcs[n_idx].ai_params = [0, 0, 100, 0, 0, 0, 0, 0, 0];
        npcs[n_idx].ai_max_time = 25;
        npcs[n_idx].vision_radius = 400;
        npcs[n_idx].active_radius = 700;
        npcs[n_idx].current_active_radius = 700;
        npcs[n_idx].hp = 50_000;
        npcs[n_idx].hp_max = 50_000;
        npcs[n_idx].skills = [(102, 1), (102, 1), (102, 1), (102, 1)];
        npcs[n_idx].aggro = Some("p_bait".to_string());
        npcs[n_idx].next_attack_tick = 100;
        npcs[n_idx].next_ai_tick = 0;

        let gold = crate::combat::NpcGoldTemplateTable::default();
        let safe = std::collections::HashMap::new();
        let leaders = std::collections::HashMap::new();
        let mut ground = Vec::new();
        let next_uid = std::sync::atomic::AtomicU32::new(1);
        crate::combat::tick_npcs(
            100,
            &mut acc,
            &mut npcs,
            &gold,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &sc.world.obstacles,
            &safe,
            &leaders,
        );
        let unc = npcs[n_idx].next_attack_tick - 100;

        // Now apply 175 Khi Hàn Ngạo Tuyết (-50 castspeed_v) and trigger ranged cast again at t=200.
        npcs[n_idx].apply_curse(
            200,
            &crate::player::EvaluatedCurse {
                skill_id: 175,
                level: 20,
                state_special_id: 12,
                duration_frames: 300,
                cast_speed_v: -50,
                ..Default::default()
            },
        );
        npcs[n_idx].state = crate::combat::NpcState::Stand;
        npcs[n_idx].next_attack_tick = 200;
        npcs[n_idx].next_ai_tick = 0;
        crate::combat::tick_npcs(
            200,
            &mut acc,
            &mut npcs,
            &gold,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &sc.world.obstacles,
            &safe,
            &leaders,
        );
        let cur = npcs[n_idx].next_attack_tick - 200;
        (unc, cur)
    };
    report.record(
        "MED-09: Bùa castspeed_v -50% (175) kéo dài cast_frame của NPC gấp đôi (20 -> 40)",
        "unc=20, cur=40",
        format!("unc={unc_next}, cur={cur_next}"),
        unc_next == 20 && cur_next == 40,
        String::new(),
    );

    // 4. MED-10: Overwriting curse or replenish state with higher level KEEPS original expiration.
    let mut st = crate::combat::CombatStatus::default();
    let lv5 = crate::player::EvaluatedCurse {
        skill_id: 72,
        level: 5,
        state_special_id: 11,
        duration_frames: 100,
        def_add: -20,
        ..Default::default()
    };
    let lv15 = crate::player::EvaluatedCurse {
        skill_id: 72,
        level: 15,
        state_special_id: 11,
        duration_frames: 500,
        def_add: -80,
        ..Default::default()
    };
    st.apply_curse(100, &lv5); // until_tick = 200
    st.apply_curse(120, &lv15); // higher level: def=-80, until_tick MUST stay 200!
    let (def_after_up, until_after_up) = (
        st.curse_def_add(120),
        st.curses.iter().find(|c| c.skill_id == 72).map(|c| c.until_tick).unwrap_or(0),
    );
    st.apply_curse(150, &lv15); // same level: refreshes until_tick -> 150 + 500 = 650
    let until_after_same = st.curses.iter().find(|c| c.skill_id == 72).map(|c| c.until_tick).unwrap_or(0);
    report.record(
        "MED-10: apply_curse cấp cao hơn giữ nguyên thời hạn cũ; cùng cấp mới làm mới thời hạn",
        "def=-80, until_up=200, until_same=650",
        format!("def={def_after_up}, until_up={until_after_up}, until_same={until_after_same}"),
        def_after_up == -80 && until_after_up == 200 && until_after_same == 650,
        String::new(),
    );

    // 5. MED-11: Thiên Ma Giải Thể (150) Lv.30 uses m_sStateAttribs[0].nValue[1] = 3240 (180s), not 3808.
    let s150 = sc.world.player_tables.skill_def(150).expect("skill 150");
    let ordered150 = {
        let root = sc.world.root.lock().unwrap();
        crate::lua_vm::eval_skill_script_attribs_ordered(&root, &s150.lvl_set_script, &s150.lvl_settings, 30)
    };
    let (_, dur_150_lv30) = crate::player::extract_timed_bonus_from_ordered_attrs(&ordered150);
    report.record(
        "MED-11: Thời lượng Thiên Ma Giải Thể (150) Lv.30 = 3240 frame (180s), không phải 3808",
        "frames=3240",
        format!("frames={dur_150_lv30}"),
        dur_150_lv30 == 3240,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
