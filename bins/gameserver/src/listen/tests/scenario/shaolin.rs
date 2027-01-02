use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_shaolin_at_firer_11_14_20_319() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Thiếu Lâm: vùng quanh người đánh 11, 14, 20, 319 (#319)");

    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(11, 20), (14, 20), (20, 20), (319, 20)],
        ..PlayerCfg::new("sl", "ThieuLam")
    });
    // Equip a melee blade/staff (particular=2 = staff, matches Thiếu Lâm skills needing weapon).
    sc.with_role_mut("sl", |r| {
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 501,
            detail: 0,
            particular: 2,
            min_dmg: 85,
            max_dmg: 145,
            ..Default::default()
        });
    });

    // 8 dummies inside radius 4 around caster (1000, 1000), plus 1 far dummy at (1000 + 12*32, 1000).
    let near_ids: Vec<u32> = (0..8)
        .map(|i| {
            let dx = ((i % 4) - 1) * 32;
            let dy = ((i / 4) as i32) * 32;
            sc.spawn_dummy(DummyCfg {
                def: 0,
                ..DummyCfg::new(9300 + i as u32, 1000 + dx, 1000 + dy, 50_000)
            })
        })
        .collect();
    let far_id = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9399, 1000 + 12 * 32, 1000, 50_000)
    });

    // 1. Skill 14 (unarmed, no AR): centers at caster, hits ALL 8 near targets (no 6-target cap), leaves far untouched,
    //    AND hits TWICE (at frames 5 and 16).
    sc.with_role_mut("sl", |r| {
        r.stats.equipped[2] = None;
    });
    let out_14 = sc.exec("sl", &format!("cast 14 {} 1000", 1000 + 12 * 32));
    // Track exact frames where all 8 dummies drop HP (expecting 2 distinct hit ticks).
    let mut prev_hp = vec![50_000; near_ids.len()];
    let mut hit_ticks = Vec::new();
    for t in 1..=45 {
        sc.tick(1);
        let cur: Vec<i32> = near_ids.iter().map(|&id| sc.dummy_hp(id)).collect();
        if cur.iter().zip(prev_hp.iter()).all(|(&c, &p)| c < p) {
            hit_ticks.push((t, cur[0]));
        }
        prev_hp = cur;
    }
    let far_after_14 = sc.dummy_hp(far_id);
    let all_equal = prev_hp.iter().all(|&hp| hp == prev_hp[0]);
    let ok_14 = !out_14.contains("fail ")
        && hit_ticks.len() == 2
        && all_equal
        && far_after_14 == 50_000;
    report.record(
        "Skill 14 tâm ở người đánh, trúng đủ 8 mục tiêu 100%, đánh 2 lần",
        "2 nhịp trúng, 8/8 bằng nhau, dummy xa giữ nguyên 50000",
        format!("hits={hit_ticks:?} hp_final={} all_equal={all_equal} far={far_after_14}", prev_hp[0]),
        ok_14,
        out_14,
    );

    // 2. Skill 20 (no AR): centers at caster, hits ALL 8 near targets, triggers visual child skill 22 (lv 1, 32 ring missiles).
    for &id in near_ids.iter().chain(std::iter::once(&far_id)) {
        let mut npcs = sc.world.npcs.lock().unwrap();
        if let Some(n) = npcs.iter_mut().find(|n| n.id == id) {
            n.hp = 50_000;
        }
    }
    sc.with_role_mut("sl", |r| {
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_20 = sc.exec("sl", &format!("cast 20 {} 1000", 1000 + 12 * 32));
    sc.tick(20);
    let after_20: Vec<i32> = near_ids.iter().map(|&id| sc.dummy_hp(id)).collect();
    let ok_20 = !out_20.contains("fail ")
        && after_20.iter().all(|&hp| hp < 50_000)
        && sc.dummy_hp(far_id) == 50_000;
    report.record(
        "Skill 20 tâm ở người đánh, trúng đủ 8 mục tiêu",
        "8/8 mất HP; dummy xa giữ nguyên 50000",
        format!(
            "min_max=({}/{}) far={}",
            after_20.iter().min().unwrap(),
            after_20.iter().max().unwrap(),
            sc.dummy_hp(far_id)
        ),
        ok_20,
        out_20,
    );

    // 3. Metadata check for 11, 14, 20, 319 and child 22 (32 missiles, level 1).
    let root = sc.world.root.lock().unwrap();
    let s20 = sc.world.player_tables.skill_def(20).unwrap().resolved_at_level(&root, 20);
    let s22 = sc.world.player_tables.skill_def(22).unwrap();
    let child_ok = s20.start_event_skill_for(20) == Some((22, 1)) && s22.child_skill_num == 32;
    drop(root);
    report.record(
        "Skill 20 gọi skill con 22 cấp 1 (32 đạn)",
        "Some((22, 1)), child_skill_num=32",
        format!("{:?}, child_skill_num={}", s20.start_event_skill_for(20), s22.child_skill_num),
        child_ok,
        String::new(),
    );

    // 4. Skill 11 (staff, IsUseAR, radius 4): centers at caster, hits ALL 8 near targets, leaves far untouched.
    for &id in near_ids.iter().chain(std::iter::once(&far_id)) {
        let mut npcs = sc.world.npcs.lock().unwrap();
        if let Some(n) = npcs.iter_mut().find(|n| n.id == id) {
            n.hp = 50_000;
        }
    }
    sc.with_role_mut("sl", |r| {
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 502,
            detail: 0,
            particular: 2,
            min_dmg: 85,
            max_dmg: 145,
            ..Default::default()
        });
        r.stats.dexterity = 500;
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_11 = sc.exec("sl", &format!("cast 11 {} 1000", 1000 + 12 * 32));
    let mut hit_11_ticks = Vec::new();
    let mut prev_11 = vec![50_000; near_ids.len()];
    for t in 1..=25 {
        sc.tick(1);
        let cur: Vec<i32> = near_ids.iter().map(|&id| sc.dummy_hp(id)).collect();
        if cur.iter().zip(prev_11.iter()).any(|(&c, &p)| c < p) {
            hit_11_ticks.push(t);
        }
        prev_11 = cur;
    }
    let far_11 = sc.dummy_hp(far_id);
    let hits_11 = prev_11.iter().filter(|&&hp| hp < 50_000).count();
    let ok_11 = !out_11.contains("fail ") && hits_11 >= 6 && far_11 == 50_000;
    report.record(
        "Skill 11 (IsUseAR) tâm ở người đánh, trúng nhiều mục tiêu quanh mình",
        "hits >= 6/8; dummy xa giữ nguyên 50000",
        format!("ticks={hit_11_ticks:?} hits={hits_11}/8 min_max=({}/{}) far={far_11}", prev_11.iter().min().unwrap(), prev_11.iter().max().unwrap()),
        ok_11,
        out_11,
    );

    // 5. Skill 319 (staff, IsUseAR, TargetOnly=1, radius 6): centers at caster, hits near targets, leaves far untouched.
    for &id in near_ids.iter().chain(std::iter::once(&far_id)) {
        let mut npcs = sc.world.npcs.lock().unwrap();
        if let Some(n) = npcs.iter_mut().find(|n| n.id == id) {
            n.hp = 50_000;
        }
    }
    sc.with_role_mut("sl", |r| {
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_319 = sc.exec("sl", &format!("attack {} 319", near_ids[0]));
    let mut hit_319_ticks = Vec::new();
    let mut prev_319 = vec![50_000; near_ids.len()];
    for t in 1..=25 {
        sc.tick(1);
        let cur: Vec<i32> = near_ids.iter().map(|&id| sc.dummy_hp(id)).collect();
        if cur.iter().zip(prev_319.iter()).any(|(&c, &p)| c < p) {
            hit_319_ticks.push(t);
        }
        prev_319 = cur;
    }
    let far_319 = sc.dummy_hp(far_id);
    let hits_319 = prev_319.iter().filter(|&&hp| hp < 50_000).count();
    let ok_319 = !out_319.contains("fail ") && hits_319 >= 6 && far_319 == 50_000;
    report.record(
        "Skill 319 (IsUseAR, TargetOnly) tâm ở người đánh, trúng nhiều mục tiêu quanh mình",
        "hits >= 6/8; dummy xa giữ nguyên 50000",
        format!("ticks={hit_319_ticks:?} hits={hits_319}/8 min_max=({}/{}) far={far_319}", prev_319.iter().min().unwrap(), prev_319.iter().max().unwrap()),
        ok_319,
        out_319,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_shaolin_buffs_15_16_273_320() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Thiếu Lâm: buff 15, 273 và vòng sáng 16 (#320)");

    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 1_000,
        mana: 10_000,
        skills: vec![(15, 20), (16, 20), (273, 20)],
        ..PlayerCfg::new("sl", "ThieuLamBuff")
    });
    sc.spawn_player(PlayerCfg {
        camp: 1,
        fight_state: 1,
        x: 1064,
        y: 1000,
        life: 1_000,
        mana: 5_000,
        ..PlayerCfg::new("ally_near", "AllyNear")
    });
    sc.spawn_player(PlayerCfg {
        camp: 1,
        fight_state: 1,
        x: 3000,
        y: 1000,
        life: 1_000,
        mana: 5_000,
        ..PlayerCfg::new("ally_far", "AllyFar")
    });
    sc.with_role_mut("sl", |r| { r.team_id = 55; r.stats.life_max = 10_000; r.stats.life = 1_000; });
    sc.with_role_mut("ally_near", |r| { r.team_id = 55; r.stats.life_max = 10_000; r.stats.life = 1_000; });
    sc.with_role_mut("ally_far", |r| { r.team_id = 55; r.stats.life_max = 10_000; r.stats.life = 1_000; });

    // 1. Skill 15 (Bất Động Minh Vương, SkillStyle=0): buffs AR + def, NO HP heal, hits near ally only.
    let (ar_before, def_before) = {
        let acc = sc.world.accounts.lock().unwrap();
        let r = acc.get("sl").unwrap().role.as_ref().unwrap();
        (r.stats.attack_rating(), r.stats.defense())
    };
    let out_15 = sc.exec("sl", "cast 15");
    let (hp_after_15, ar_after_15, def_after_15, near_has_15, far_has_15) = {
        let acc = sc.world.accounts.lock().unwrap();
        let r = acc.get("sl").unwrap().role.as_ref().unwrap();
        let near = acc.get("ally_near").unwrap().role.as_ref().unwrap();
        let far = acc.get("ally_far").unwrap().role.as_ref().unwrap();
        (
            r.stats.life,
            r.stats.attack_rating(),
            r.stats.defense(),
            near.stats.skill_states.iter().any(|s| s.skill_id == 15),
            far.stats.skill_states.iter().any(|s| s.skill_id == 15),
        )
    };
    let ok_15 = !out_15.contains("fail ")
        && hp_after_15 == 1_000
        && (ar_after_15 > ar_before || def_after_15 > def_before)
        && near_has_15
        && !far_has_15;
    report.record(
        "Skill 15 buff AR/def, không hồi máu, áp đúng đồng minh trong vùng",
        "hp=1000, AR/def tăng, near=true, far=false",
        format!("hp={hp_after_15} ar={ar_before}->{ar_after_15} def={def_before}->{def_after_15} near={near_has_15} far={far_has_15}"),
        ok_15,
        out_15,
    );

    // 2. Skill 273 (Như Lai Thiên Diệp): timed bonus has addphysicsdamage_p, addcolddamage_v, deadlystrikeenhance_p.
    let (b273, f273) = {
        let s273 = sc.world.player_tables.skill_def(273).unwrap();
        let attrs = skill_attribs(&sc.world, s273, 20);
        crate::aura::extract_timed_bonus_from_attrs(&attrs)
    };
    let ok_273 = f273 > 0 && b273.add_physics_dmg_p > 0 && b273.add_cold_dmg_v > 0 && b273.deadly_strike_p > 0;
    report.record(
        "Skill 273 (Như Lai Thiên Diệp) đủ 3 dòng vật lý/băng/chí mạng",
        "frames>0, add_physics_dmg_p>0, add_cold_dmg_v>0, deadly_strike_p>0",
        format!("frames={f273} phys=({}, {}) cold={} deadly={}", b273.add_physics_dmg_p, b273.add_physics_dmg_weapon, b273.add_cold_dmg_v, b273.deadly_strike_p),
        ok_273,
        String::new(),
    );

    // 3. Skill 16 (La Hán Trận): aura has addphysicsdamage_p with param3=6 (all weapons & unarmed).
    let b16 = {
        let s16 = sc.world.player_tables.skill_def(16).unwrap();
        let attrs = skill_attribs(&sc.world, s16, 20);
        crate::aura::extract_timed_bonus_from_attrs(&attrs).0
    };
    let ok_16 = b16.add_physics_dmg_p > 0 && b16.add_physics_dmg_weapon == 6;
    report.record(
        "Skill 16 (La Hán Trận) có addphysicsdamage_p param3=6",
        "add_physics_dmg_p>0, param3=6",
        format!("phys=({}, {})", b16.add_physics_dmg_p, b16.add_physics_dmg_weapon),
        ok_16,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_shaolin_318_skill_exp_crit01() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Thiếu Lâm: 318 Đạt Ma Độ Giang tăng SkillExp qua chiêu con 317 (CRIT-01, #780)");

    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        pk_mode: 2,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(318, 1)],
        ..PlayerCfg::new("sl_exp", "ThieuLamExp")
    });
    sc.spawn_player(PlayerCfg {
        camp: 2,
        pk_mode: 2,
        fight_state: 1,
        x: 1048,
        y: 1000,
        life: 50_000,
        mana: 1_000,
        ..PlayerCfg::new("pvp_tgt", "PvpTarget")
    });
    sc.with_role_mut("sl_exp", |r| {
        r.stats.dexterity = 500;
        r.stats.strength = 200;
    });
    sc.with_role_mut("pvp_tgt", |r| {
        r.stats.life_max = 50_000;
        r.stats.life = 50_000;
        r.stats.dexterity = 10;
    });
    let dummy_id = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9401, 1048, 1000, 100_000)
    });

    // 1. Metadata check: child 317 resolves addskillexp1 -> (318, 1).
    let award_317 = {
        let root = sc.world.root.lock().unwrap();
        sc.world
            .player_tables
            .skill_def(317)
            .unwrap()
            .skill_exp_award_at_level(&root, 1)
    };
    report.record(
        "Chiêu con 317 ánh xạ addskillexp1 về kỹ năng cha 318",
        "(318, 1)",
        format!("{award_317:?}"),
        award_317 == (318, 1),
        String::new(),
    );

    // 2. PvE hits with 318 (unarmed -> child 317) award SkillExp to 318.
    let exp_of = |sc: &ScenarioWorld| -> i64 {
        let acc = sc.world.accounts.lock().unwrap();
        acc["sl_exp"]
            .role
            .as_ref()
            .unwrap()
            .stats
            .skills
            .iter()
            .find(|s| s.id == 318)
            .map(|s| s.exp)
            .unwrap_or(-1)
    };
    let mut last_out = String::new();
    for _ in 0..20 {
        sc.with_role_mut("sl_exp", |r| {
            r.stats.mana = 10_000;
            r.reset_action_timers();
        });
        last_out = sc.exec("sl_exp", &format!("attack {dummy_id} 318"));
        sc.tick(20);
    }
    let exp_pve = exp_of(&sc);
    let hp_dummy = sc.dummy_hp(dummy_id);
    report.record(
        "PvE 318 (Đạt Ma Độ Giang) cộng SkillExp vào 318",
        "dummy mất HP, exp_318 > 0",
        format!("dummy_hp={hp_dummy}, exp_318={exp_pve}"),
        hp_dummy < 100_000 && exp_pve > 0,
        last_out,
    );

    // 3. PvP hits with 318 (unarmed -> child 317) also award SkillExp to 318.
    let tgt_hash = crate::team::fnv1a("pvp_tgt");
    let exp_before_pvp = exp_of(&sc);
    let mut last_pvp_out = String::new();
    for _ in 0..20 {
        sc.with_role_mut("sl_exp", |r| {
            r.stats.mana = 10_000;
            r.reset_action_timers();
        });
        last_pvp_out = sc.exec("sl_exp", &format!("attack {tgt_hash} 318"));
        sc.tick(20);
    }
    let exp_after_pvp = exp_of(&sc);
    let pvp_hp = sc.role_snapshot("pvp_tgt").0;
    report.record(
        "PvP 318 (Đạt Ma Độ Giang) cộng SkillExp vào 318",
        "pvp_tgt mất HP, exp tăng thêm",
        format!("pvp_hp={pvp_hp}, exp_318={exp_before_pvp}->{exp_after_pvp}"),
        pvp_hp < 50_000 && exp_after_pvp > exp_before_pvp,
        last_pvp_out,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
