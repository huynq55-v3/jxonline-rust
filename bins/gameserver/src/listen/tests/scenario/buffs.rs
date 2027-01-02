use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_active_buffs_shaolin_gaibang_kunlun_306_320_335_338() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Buff chủ động Lua (#306): Thiếu Lâm 15/16/273 (#320), Cái Bang 124/130/277 (#335), Côn Lôn 171/173/178 (#338)",
    );

    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 1_000,
        mana: 10_000,
        skills: vec![(15, 20), (16, 20), (273, 20), (124, 20), (130, 20), (277, 20), (171, 20), (173, 20), (178, 20)],
        ..PlayerCfg::new("buff", "TestBuff")
    });
    sc.with_role_mut("buff", |r| {
        r.stats.life_max = 10_000;
        r.stats.life = 1_000;
        r.stats.stamina_max = 1_000;
        r.stats.stamina = 200;
    });

    // 1. SkillStyle=0 buffs (15, 277, 171, 173) must NOT fall through to the 10% HP / full stamina fallback!
    for (sid, label) in [
        (15u16, "Thiếu Lâm 15 (Bất Động Minh Vương)"),
        (277, "Cái Bang 277 (Hoạt Bất Lưu Thủ)"),
        (171, "Côn Lôn 171 (Thanh Phong Phù)"),
        (173, "Côn Lôn 173 (Thiên Thanh Địa Trọc)"),
    ] {
        sc.with_role_mut("buff", |r| {
            r.stats.life = 1_000;
            r.stats.stamina = 200;
            r.stats.mana = 10_000;
            r.stats.skill_states.clear();
            r.stats.aura_bonuses.clear();
            r.reset_action_timers();
        });
        let out = sc.exec("buff", &format!("cast {sid}"));
        let (hp, _, _, _, states) = sc.role_snapshot("buff");
        let stamina = sc.world.accounts.lock().unwrap()["buff"].role.as_ref().unwrap().stats.stamina;
        let ok = !out.contains("fail ") && hp == 1_000 && stamina == 200 && states >= 1;
        report.record(
            format!("{label} áp buff Lua, không hồi HP/stamina fallback"),
            "hp=1000, stamina=200, states>=1",
            format!("hp={hp}, stamina={stamina}, states={states}"),
            ok,
            out,
        );
    }

    // 2. Timed damage/crit attributes extracted from Lua for 16, 273, 124, 130, 178.
    let extract = |sid: u16, lv: i32| {
        let sdef = sc.world.player_tables.skill_def(sid).expect("skill");
        let attrs = skill_attribs(&sc.world, sdef, lv);
        crate::aura::extract_timed_bonus_from_attrs(&attrs).0
    };
    let b16 = extract(16, 20);
    let b273 = extract(273, 20);
    let b124 = extract(124, 20);
    let b130 = extract(130, 20);
    let b178 = extract(178, 20);
    report.record(
        "Skill 16 & 273 có addphysicsdamage_p/addcolddamage_v/deadlystrikeenhance_p",
        "16 phys>0 (w=6); 273 phys>0, cold>0, deadly>0",
        format!(
            "16=({}, w={}) 273=({}, cold={}, deadly={})",
            b16.add_physics_dmg_p,
            b16.add_physics_dmg_weapon,
            b273.add_physics_dmg_p,
            b273.add_cold_dmg_v,
            b273.deadly_strike_p
        ),
        b16.add_physics_dmg_p > 0
            && b273.add_physics_dmg_p > 0
            && b273.add_cold_dmg_v > 0
            && b273.deadly_strike_p > 0,
        String::new(),
    );
    report.record(
        "Skill 124 (bổng w=2), 130 (deadly), 178 (đao w=1, deadly)",
        "124 phys>0 w=2; 130 deadly>0; 178 phys>0 w=1 deadly>0",
        format!(
            "124=({}, w={}) 130=(deadly={}) 178=({}, w={}, deadly={})",
            b124.add_physics_dmg_p,
            b124.add_physics_dmg_weapon,
            b130.deadly_strike_p,
            b178.add_physics_dmg_p,
            b178.add_physics_dmg_weapon,
            b178.deadly_strike_p
        ),
        b124.add_physics_dmg_p > 0
            && b124.add_physics_dmg_weapon == 2
            && b130.deadly_strike_p > 0
            && b178.add_physics_dmg_p > 0
            && b178.add_physics_dmg_weapon == 1
            && b178.deadly_strike_p > 0,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_ally_targeting_and_sect_buff_rules_306_320_335_338() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Buff chủ động & thi triển lên đồng đội (@id): #306, #320, #335, #338",
    );

    let caster_id = sc.spawn_player(PlayerCfg {
        faction: "昆仑派",
        series: 4,
        camp: 1,
        pk_mode: 1,
        team_id: 88,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 5_000,
        mana: 10_000,
        weapon_particular: Some(1), // Đao (cần cho 178)
        skills: vec![
            (15, 20),
            (16, 20),
            (93, 20),
            (124, 20),
            (130, 20),
            (171, 20),
            (173, 20),
            (178, 20),
            (269, 20),
            (273, 20),
            (277, 20),
            (80, 20), // skill công nội công (không yêu cầu vũ khí) không phải buff
        ],
        ..PlayerCfg::new("caster", "Caster")
    });
    let _ = caster_id;

    // Đồng minh mục tiêu chính ở 220 px (trong tầm cast 400/440, ngoài DmgRange 3 ô = 96 px từ caster).
    let ally_id = sc.spawn_player(PlayerCfg {
        faction: "丐帮",
        series: 3,
        camp: 1,
        pk_mode: 0,
        team_id: 88,
        fight_state: 1,
        x: 1220,
        y: 1000,
        life: 2_000,
        mana: 5_000,
        weapon_particular: Some(1), // Đao
        ..PlayerCfg::new("ally", "DongDoi")
    });
    // Đồng minh đứng cạnh ally (cách ally 64 px <= 3 ô = 96 px) để phân biệt AoE 171/173 vs đơn mục tiêu 178/124.
    let _ally_near_id = sc.spawn_player(PlayerCfg {
        faction: "峨嵋派",
        series: 2,
        camp: 1,
        pk_mode: 0,
        team_id: 88,
        fight_state: 1,
        x: 1284,
        y: 1000,
        life: 2_000,
        mana: 5_000,
        ..PlayerCfg::new("ally_near", "DongDoiGan")
    });
    // Đồng minh ngoài tầm 3 ô của ally (cách ally 160 px > 96 px) và cũng ngoài tầm 440 px của caster (1500 px).
    let ally_far_id = sc.spawn_player(PlayerCfg {
        faction: "峨嵋派",
        series: 2,
        camp: 1,
        pk_mode: 0,
        team_id: 88,
        fight_state: 1,
        x: 1500,
        y: 1000,
        life: 2_000,
        mana: 5_000,
        ..PlayerCfg::new("ally_far", "DongDoiXa")
    });
    // Kẻ địch đứng trong tầm cast (cách caster 100 px).
    let enemy_id = sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 2,
        pk_mode: 1,
        team_id: 0,
        fight_state: 1,
        x: 1100,
        y: 1000,
        life: 2_000,
        mana: 5_000,
        ..PlayerCfg::new("enemy", "KeDich")
    });
    for acct in ["caster", "ally", "ally_near", "ally_far", "enemy"] {
        sc.with_role_mut(acct, |r| {
            r.stats.life_max = 10_000;
            r.stats.life = 2_000;
        });
    }

    let has_state = |sc: &ScenarioWorld, acct: &str, sid: u16| {
        sc.world.accounts.lock().unwrap()[acct]
            .role
            .as_ref()
            .unwrap()
            .stats
            .skill_states
            .iter()
            .any(|s| s.skill_id == sid && s.remaining_frames > 0)
    };
    let clear_all_states = |sc: &mut ScenarioWorld| {
        for acct in ["caster", "ally", "ally_near", "ally_far", "enemy"] {
            sc.with_role_mut(acct, |r| {
                r.stats.skill_states.clear();
                r.stats.aura_bonuses.clear();
                r.stats.recalc_equip_bonuses(&sc.world.player_tables);
                r.stats.mana = 10_000;
                r.reset_action_timers();
            });
        }
    };

    // 1. `cast 93 @<ally_id>`: hồi máu theo lifereplenish_v cho ally (+ ally_near trong 5 ô quanh ally),
    // từ chối enemy & quá tầm (>400 px) mà không tốn mana/timer.
    {
        clear_all_states(&mut sc);
        let out_en = sc.exec("caster", &format!("cast 93 @{enemy_id}"));
        let mp_after_en = sc.role_snapshot("caster").1;
        let out_far = sc.exec("caster", &format!("cast 93 @{ally_far_id}"));
        let mp_after_far = sc.role_snapshot("caster").1;
        let out_ok = sc.exec("caster", &format!("cast 93 @{ally_id}"));
        let start = sc.world.frames.load(Ordering::Relaxed);
        {
            let mut accounts = sc.world.accounts.lock().unwrap();
            for acct in ["caster", "ally", "ally_near", "ally_far", "enemy"] {
                if let Some(role) = accounts.get_mut(acct).and_then(|a| a.role.as_mut()) {
                    for now in start + 1..=start + 60 {
                        tick_life_replenish(role, now);
                    }
                }
            }
        }
        sc.world.frames.store(start + 60, Ordering::Relaxed);
        let (hp_c, hp_a, hp_an, hp_af, hp_e) = (
            sc.role_snapshot("caster").0,
            sc.role_snapshot("ally").0,
            sc.role_snapshot("ally_near").0,
            sc.role_snapshot("ally_far").0,
            sc.role_snapshot("enemy").0,
        );
        // caster cách ally 220 px > 5 ô (160 px), ally_near cách ally 64 px <= 5 ô -> chỉ ally & ally_near được hồi!
        let ok = out_en.contains("fail invalid_target")
            && mp_after_en == 10_000
            && out_far.contains("fail too_far")
            && mp_after_far == 10_000
            && out_ok.contains("ok cast 93")
            && hp_a == 5_000
            && hp_an == 5_000
            && hp_c == 2_000
            && hp_af == 2_000
            && hp_e == 2_000;
        report.record(
            "93 `cast 93 @<ally>` hồi lifereplenish_v theo tâm mục tiêu (5 ô), từ chối địch/quá tầm không tốn mana",
            "ally=5000, ally_near=5000, caster=2000, far=2000, enemy=2000",
            format!("hp=(c={hp_c}, a={hp_a}, an={hp_an}, af={hp_af}, e={hp_e}), mp_fail=({mp_after_en},{mp_after_far})"),
            ok,
            out_ok,
        );
    }

    // 2. #338 Côn Lôn 171 (Thanh Phong Phù) & 173 (Thiên Thanh Địa Trọc):
    // - 171: fastwalkrun_p = 22% (lv1) / 60% (lv20), không hồi HP.
    // - 173: 4 dòng kháng (rphy/rcold/rfire/rlight) trước, trong và sau buff.
    // - `cast 171/173 @<ally>`: áp cho ally + ally_near trong 3 ô (96 px), không tới caster (220 px) / far / enemy.
    {
        clear_all_states(&mut sc);
        let s171 = sc.world.player_tables.skill_def(171).unwrap();
        let spd1 = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s171, 1)).0.speed_pct;
        let spd20 = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s171, 20)).0.speed_pct;
        let out_en = sc.exec("caster", &format!("cast 171 @{enemy_id}"));
        let out_far = sc.exec("caster", &format!("cast 171 @{ally_far_id}"));
        let out_ok = sc.exec("caster", &format!("cast 171 @{ally_id}"));
        let ok = spd1 == 22
            && spd20 == 60
            && out_en.contains("fail invalid_target")
            && out_far.contains("fail too_far")
            && out_ok.contains("ok cast 171")
            && has_state(&sc, "ally", 171)
            && has_state(&sc, "ally_near", 171)
            && !has_state(&sc, "caster", 171)
            && !has_state(&sc, "ally_far", 171)
            && !has_state(&sc, "enemy", 171);
        report.record(
            "171 Thanh Phong Phù: 22/60% ở lv 1/20, `cast 171 @<ally>` vùng 3 ô quanh mục tiêu, chặn địch/quá tầm",
            "spd=22/60, ally=true, ally_near=true, caster/far/enemy=false",
            format!(
                "spd={spd1}/{spd20}, states=(a={}, an={}, c={}, af={}, e={})",
                has_state(&sc, "ally", 171),
                has_state(&sc, "ally_near", 171),
                has_state(&sc, "caster", 171),
                has_state(&sc, "ally_far", 171),
                has_state(&sc, "enemy", 171),
            ),
            ok,
            out_ok,
        );

        // 173: 4 dòng kháng trước / trong / sau khi hết hạn.
        clear_all_states(&mut sc);
        let res_of = |sc: &ScenarioWorld, acct: &str| {
            let accounts = sc.world.accounts.lock().unwrap();
            let st = &accounts[acct].role.as_ref().unwrap().stats;
            let eb = st.compute_equip_bonuses();
            (eb.rphy, eb.rcold, eb.rfire, eb.rlight)
        };
        let before = res_of(&sc, "ally");
        let out_en173 = sc.exec("caster", &format!("cast 173 @{enemy_id}"));
        let out_far173 = sc.exec("caster", &format!("cast 173 @{ally_far_id}"));
        let out_173 = sc.exec("caster", &format!("cast 173 @{ally_id}"));
        let during = res_of(&sc, "ally");
        // Hết hạn buff 173 trên ally -> 4 dòng kháng trở lại giá trị ban đầu.
        sc.with_role_mut("ally", |r| {
            for s in &mut r.stats.skill_states {
                s.remaining_frames = 1;
            }
            r.stats.tick_skill_states();
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let after = res_of(&sc, "ally");
        let ok_173 = out_en173.contains("fail invalid_target")
            && out_far173.contains("fail too_far")
            && out_173.contains("ok cast 173")
            && has_state(&sc, "ally_near", 173)
            && !has_state(&sc, "caster", 173)
            && during == (before.0 + 28, before.1 + 32, before.2 + 28, before.3 + 32)
            && after == before;
        report.record(
            "173 Thiên Thanh Địa Trọc: 4 kháng (+28/+32/+28/+32) trước/trong/sau buff & vùng 3 ô quanh @ally",
            format!("during=({},{},{},{}), after={before:?}", before.0 + 28, before.1 + 32, before.2 + 28, before.3 + 32),
            format!("before={before:?}, during={during:?}, after={after:?}"),
            ok_173,
            out_173,
        );
    }

    // 3. #338 Côn Lôn 178 (Nhất Khí Tam Thanh): đơn mục tiêu (`CastInitiativeSkill`),
    // chỉ cộng vật lý khi mục tiêu cầm đao (w=1), đổi sang kiếm/tay không thì mất thưởng; từ chối địch/quá tầm.
    {
        clear_all_states(&mut sc);
        let dmg_of = |sc: &ScenarioWorld, acct: &str| {
            let accounts = sc.world.accounts.lock().unwrap();
            let st = &accounts[acct].role.as_ref().unwrap().stats;
            (st.display_damage_min(), st.display_damage_max())
        };
        let blade_before = dmg_of(&sc, "ally");
        let out_en = sc.exec("caster", &format!("cast 178 @{enemy_id}"));
        let out_far = sc.exec("caster", &format!("cast 178 @{ally_far_id}"));
        let out_178 = sc.exec("caster", &format!("cast 178 @{ally_id}"));
        let blade_during = dmg_of(&sc, "ally");
        // Đổi vũ khí của ally sang kiếm (0) -> không khớp w=1 -> damage trở về ngang mức không buff.
        sc.with_role_mut("ally", |r| {
            if let Some(w) = r.stats.equipped[2].as_mut() {
                w.particular = 0;
            }
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let sword_during = dmg_of(&sc, "ally");
        // Khôi phục đao cho ally.
        sc.with_role_mut("ally", |r| {
            if let Some(w) = r.stats.equipped[2].as_mut() {
                w.particular = 1;
            }
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let ok_178 = out_en.contains("fail invalid_target")
            && out_far.contains("fail too_far")
            && out_178.contains("ok cast 178")
            && has_state(&sc, "ally", 178)
            && !has_state(&sc, "ally_near", 178)
            && !has_state(&sc, "caster", 178)
            && blade_during.0 > blade_before.0
            && sword_during == blade_before;
        report.record(
            "178 Nhất Khí Tam Thanh: đơn mục tiêu @ally, chỉ tăng sát thương khi cầm đao (w=1), không lan bystander",
            format!("blade_during>{blade_before:?}, sword_during=={blade_before:?}, ally_near=false"),
            format!(
                "blade={blade_before:?}->{blade_during:?}, sword={sword_during:?}, an={}",
                has_state(&sc, "ally_near", 178)
            ),
            ok_178,
            out_178,
        );
    }

    // 4. #335 Cái Bang 124 (đổi bổng/kiếm/tay không), 277 (9/66% tốc chạy), 130 (chí mạng trước/trong/sau).
    {
        clear_all_states(&mut sc);
        let s277 = sc.world.player_tables.skill_def(277).unwrap();
        let w1 = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s277, 1)).0.speed_pct;
        let w20 = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s277, 20)).0.speed_pct;
        // 124 trên caster với bổng (2), kiếm (0), tay không (None).
        sc.with_role_mut("caster", |r| {
            if let Some(w) = r.stats.equipped[2].as_mut() {
                w.particular = 2; // Bổng
            }
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let staff_before = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.display_damage_min();
        let out_124 = sc.exec("caster", "cast 124");
        let staff_during = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.display_damage_min();
        sc.with_role_mut("caster", |r| {
            if let Some(w) = r.stats.equipped[2].as_mut() {
                w.particular = 0; // Kiếm
            }
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let sword_124 = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.display_damage_min();
        let saved_weapon = sc.world.accounts.lock().unwrap().get_mut("caster").unwrap().role.as_mut().unwrap().stats.equipped[2].take();
        sc.with_role_mut("caster", |r| r.stats.recalc_equip_bonuses(&sc.world.player_tables));
        let unarmed_124_pct = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.compute_equip_bonuses().dmg_pct;
        sc.with_role_mut("caster", |r| {
            r.stats.equipped[2] = saved_weapon;
            if let Some(w) = r.stats.equipped[2].as_mut() {
                w.particular = 1;
            }
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        // 130 chí mạng trước / trong / sau buff.
        let ds_before = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.compute_equip_bonuses().deadly_strike;
        sc.with_role_mut("caster", |r| r.reset_action_timers());
        let out_130 = sc.exec("caster", "cast 130");
        let ds_during = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.compute_equip_bonuses().deadly_strike;
        sc.with_role_mut("caster", |r| {
            for s in &mut r.stats.skill_states {
                s.remaining_frames = 1;
            }
            r.stats.tick_skill_states();
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let ds_after = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.compute_equip_bonuses().deadly_strike;
        let ok_gb = w1 == 9
            && w20 == 66
            && out_124.contains("ok cast 124")
            && staff_during > staff_before
            && sword_124 == staff_before
            && unarmed_124_pct == 0
            && out_130.contains("ok cast 130")
            && ds_during == ds_before + 30
            && ds_after == ds_before;
        report.record(
            "Cái Bang 124 (bổng/kiếm/tay không), 277 (9/66% tốc chạy), 130 (chí mạng trước/trong/sau)",
            format!("277=9/66, staff>{staff_before}, sword=={staff_before}, unarmed_pct=0, 130_ds={ds_before}->{}+30->{ds_before}", ds_before),
            format!("277={w1}/{w20}, staff={staff_before}->{staff_during}, sword={sword_124}, unarmed_pct={unarmed_124_pct}, 130_ds={ds_before}->{ds_during}->{ds_after}"),
            ok_gb,
            out_130,
        );
    }

    // 5. #320 Thiếu Lâm 15 (ar/def/120s-180s), 273 & 16 sát thương trước / trong / sau buff.
    {
        clear_all_states(&mut sc);
        let s15 = sc.world.player_tables.skill_def(15).unwrap();
        let (b15_1, f15_1) = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s15, 1));
        let (b15_20, f15_20) = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s15, 20));
        let dmg_before = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.display_damage_min();
        let out_273 = sc.exec("caster", "cast 273");
        let dmg_during = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.display_damage_min();
        sc.with_role_mut("caster", |r| {
            for s in &mut r.stats.skill_states {
                s.remaining_frames = 1;
            }
            r.stats.tick_skill_states();
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        });
        let dmg_after = sc.world.accounts.lock().unwrap()["caster"].role.as_ref().unwrap().stats.display_damage_min();
        let ok_sl = b15_1.ar_pct == 28
            && b15_1.add_def == 25
            && f15_1 == 18 * 120
            && b15_20.ar_pct == 275
            && b15_20.add_def == 800
            && f15_20 == 18 * 180
            && out_273.contains("ok cast 273")
            && dmg_during > dmg_before
            && dmg_after == dmg_before;
        report.record(
            "Thiếu Lâm 15 (ar 28/275, def 25/800, 120/180s) & 273 sát thương trước/trong/sau buff",
            format!("15=(28/25/2160, 275/800/3240), 273_dmg>{dmg_before}->{dmg_before}"),
            format!(
                "15=({}/{}/{}, {}/{}/{}), 273_dmg={dmg_before}->{dmg_during}->{dmg_after}",
                b15_1.ar_pct, b15_1.add_def, f15_1, b15_20.ar_pct, b15_20.add_def, f15_20
            ),
            ok_sl,
            out_273,
        );
    }

    // 6. #306 Bảo vệ ghi đè cấp thấp, hết mana, cooldown, skill không hỗ trợ/thiếu Lua, 269 hồi quy.
    {
        clear_all_states(&mut sc);
        // 6a. Cast 171 lv 20 -> ghi nhận speed_pct=60; hạ cấp học xuống lv 5 rồi cast lại -> bonus vẫn 60!
        let _ = sc.exec("caster", "cast 171");
        let spd_hi = sc.world.accounts.lock().unwrap()["caster"]
            .role
            .as_ref()
            .unwrap()
            .stats
            .aura_bonuses
            .iter()
            .find(|(id, _)| *id == 171)
            .map(|(_, b)| b.speed_pct)
            .unwrap_or(0);
        sc.with_role_mut("caster", |r| {
            r.stats.learn_magic(171, 5);
            r.reset_action_timers();
        });
        let _ = sc.exec("caster", "cast 171");
        let spd_after_lo = sc.world.accounts.lock().unwrap()["caster"]
            .role
            .as_ref()
            .unwrap()
            .stats
            .aura_bonuses
            .iter()
            .find(|(id, _)| *id == 171)
            .map(|(_, b)| b.speed_pct)
            .unwrap_or(0);
        // 6b. Cooldown / action lock & hết mana.
        let out_cd = sc.exec("caster", "cast 171");
        sc.with_role_mut("caster", |r| {
            r.stats.mana = 0;
            r.reset_action_timers();
        });
        let out_mana = sc.exec("caster", "cast 171");
        // 6c. Skill không phải buff hỗ trợ (`cast 80` không tọa độ) -> fail unsupported_skill, không trừ mana.
        sc.with_role_mut("caster", |r| {
            r.stats.mana = 500;
            r.reset_action_timers();
        });
        let out_unsup = sc.exec("caster", "cast 80");
        let mp_unsup = sc.role_snapshot("caster").1;
        // 6d. Hồi quy 269 (Băng Tâm Trái Ảnh) dùng LifeReplenish.
        sc.with_role_mut("caster", |r| {
            r.stats.life = 2_000;
            r.stats.mana = 5_000;
            r.reset_action_timers();
        });
        let out_269 = sc.exec("caster", "cast 269");
        let start = sc.world.frames.load(Ordering::Relaxed);
        {
            let mut accounts = sc.world.accounts.lock().unwrap();
            if let Some(role) = accounts.get_mut("caster").and_then(|a| a.role.as_mut()) {
                for now in start + 1..=start + 40 {
                    tick_life_replenish(role, now);
                }
            }
        }
        sc.world.frames.store(start + 40, Ordering::Relaxed);
        let hp_269 = sc.role_snapshot("caster").0;
        let ok_306 = spd_hi == 60
            && spd_after_lo == 60
            && out_cd.contains("fail ")
            && out_mana.contains("fail ")
            && out_unsup.contains("fail unsupported_skill")
            && mp_unsup == 500
            && out_269.contains("ok cast 269")
            && hp_269 > 2_000;
        report.record(
            "#306 cấp thấp không ghi đè, chặn cooldown/hết mana/unsupported không mất tài nguyên, hồi quy 269",
            "spd=60->60, cd=fail, mana=fail, unsup=fail(mp=500), 269_hp>2000",
            format!(
                "spd={spd_hi}->{spd_after_lo}, cd={:?}, mana={:?}, unsup={:?}(mp={mp_unsup}), hp269={hp_269}",
                out_cd.trim(),
                out_mana.trim(),
                out_unsup.trim()
            ),
            ok_306,
            out_269,
        );
    }
    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_special_skills_phi_toc_phao_hoa_rose() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Kỹ năng đặc biệt: Phi Tốc hoàn (261), Pháo Hoa (251), Vòng tròn hoa hồng (688)");

    // 1. Phi Tốc hoàn (261, feisu-wan.lua) yields attackspeed_v = 50 for 5400 frames.
    let s261 = sc.world.player_tables.skill_def(261).expect("skill 261");
    let a261 = skill_attribs(&sc.world, s261, 1);
    let (b261, f261) = crate::aura::extract_timed_bonus_from_attrs(&a261);
    report.record(
        "Phi Tốc hoàn (261) trả attackspeed_v=50 trong 5400 frame",
        "attack_speed=50, frames=5400",
        format!("attack_speed={}, frames={f261}", b261.attack_speed),
        b261.attack_speed == 50 && f261 == 5400,
        String::new(),
    );

    // 2. Pháo Hoa (251) and Vòng tròn hoa hồng (688) exist in skills.txt with expected MoveKind.
    let s251 = sc.world.player_tables.skill_def(251).expect("skill 251");
    let s688 = sc.world.player_tables.skill_def(688).expect("skill 688");
    report.record(
        "Pháo Hoa (251) MoveKind=0 và Vòng tròn hoa hồng (688) MoveKind=4",
        "251.mk=0, 688.mk=4",
        format!("251.mk={}, 688.mk={}", s251.missle_move_kind, s688.missle_move_kind),
        s251.missle_move_kind == 0 && s688.missle_move_kind == 4,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_addphysicsdamage_p_linear_get_weapon_enhance_crit02() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "CRIT-02: addphysicsdamage_p (attr 126 & buff 16/124/178/273) cộng tuyến tính GetWeaponEnhance (#780)",
    );

    // 1. Cái Bang 124 (Đả Cẩu Trận, param3=2 bổng) + 359 (Thiên Hạ Vô Cẩu) + weapon attr 126 (+100%):
    //    must add linearly to `base * GetWeaponEnhance() / 100`, NEVER compounding into `damage_min()`.
    sc.spawn_player(PlayerCfg {
        faction: "丐帮",
        series: 3,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(124, 20), (359, 20), (125, 20), (119, 20)],
        ..PlayerCfg::new("gb", "CaiBangCrit02")
    });
    sc.with_role_mut("gb", |r| {
        r.stats.strength = 100; // Str/5 = 20
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 7001,
            detail: 0,
            particular: 2, // staff
            min_dmg: 80,
            max_dmg: 80,
            durability: 100,
            max_durability: 100,
            gold_id: 1,
            gold_set_id: 1,
            gold_set_total: 1,
            magic: vec![jx_item::MagicLine { attr_id: 126, val: 100, param3: 6 }],
            ..Default::default()
        });
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
    });
    let (gb_base_no_buff, gb_phys_126_only) = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["gb"].role.as_ref().unwrap().stats;
        let s359 = sc.world.player_tables.skill_def(359);
        let base = st.damage_min();
        let ev = st.eval_skill_hit(&root, &sc.world.player_tables, s359, 359, base, 20, 0);
        (base, ev.phys_dmg)
    };
    let out_124 = sc.exec("gb", "cast 124");
    let b124_val = {
        let s124 = sc.world.player_tables.skill_def(124).unwrap();
        crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s124, 20))
            .0
            .add_physics_dmg_p
    };
    let (gb_base_with_124, gb_pct_124, gb_phys_with_124) = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["gb"].role.as_ref().unwrap().stats;
        let s359 = sc.world.player_tables.skill_def(359);
        let base = st.damage_min();
        let ev = st.eval_skill_hit(&root, &sc.world.player_tables, s359, 359, base, 20, 0);
        (base, st.compute_equip_bonuses().dmg_pct, ev.phys_dmg)
    };
    let want_gb_delta = (gb_base_no_buff * b124_val) / 100;
    let actual_gb_delta = gb_phys_with_124 - gb_phys_126_only;
    let ok_gb = !out_124.contains("fail ")
        && gb_base_no_buff == 100
        && gb_base_with_124 == 100
        && gb_pct_124 == 100 + b124_val
        && actual_gb_delta == want_gb_delta;
    report.record(
        "Cái Bang 124 + vũ khí attr 126 (+100%) trên 359: cộng tuyến tính sau synergy",
        format!("base=100, dmg_pct={}, delta_phys={want_gb_delta}", 100 + b124_val),
        format!(
            "base={gb_base_no_buff}->{gb_base_with_124}, dmg_pct={gb_pct_124}, phys={gb_phys_126_only}->{gb_phys_with_124} (delta={actual_gb_delta})"
        ),
        ok_gb,
        out_124,
    );

    // 2. Côn Lôn 178 (Nhất Khí Tam Thanh, param3=1 đao) + 372 (Ngạo Tuyết Tiêu Phong):
    //    linear boost on blade, zero on sword.
    sc.spawn_player(PlayerCfg {
        faction: "昆仑派",
        series: 4,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(178, 20), (372, 20), (169, 20), (176, 20)],
        ..PlayerCfg::new("kl", "ConLonCrit02")
    });
    sc.with_role_mut("kl", |r| {
        r.stats.strength = 100; // Str/5 = 20
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 7002,
            detail: 0,
            particular: 1, // blade
            min_dmg: 80,
            max_dmg: 80,
            durability: 100,
            max_durability: 100,
            ..Default::default()
        });
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
    });
    let kl_before = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["kl"].role.as_ref().unwrap().stats;
        let s372 = sc.world.player_tables.skill_def(372);
        st.eval_skill_hit(&root, &sc.world.player_tables, s372, 372, st.damage_min(), 20, 0).phys_dmg
    };
    let out_178 = sc.exec("kl", "cast 178");
    let b178_val = {
        let s178 = sc.world.player_tables.skill_def(178).unwrap();
        crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s178, 20))
            .0
            .add_physics_dmg_p
    };
    let (kl_base, kl_blade_after) = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["kl"].role.as_ref().unwrap().stats;
        let s372 = sc.world.player_tables.skill_def(372);
        let base = st.damage_min();
        let ev = st.eval_skill_hit(&root, &sc.world.player_tables, s372, 372, base, 20, 0);
        (base, ev.phys_dmg)
    };
    sc.with_role_mut("kl", |r| {
        r.stats.equipped[2].as_mut().unwrap().particular = 0; // switch to sword
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
    });
    let kl_sword_after = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["kl"].role.as_ref().unwrap().stats;
        let s372 = sc.world.player_tables.skill_def(372);
        st.eval_skill_hit(&root, &sc.world.player_tables, s372, 372, st.damage_min(), 20, 0).phys_dmg
    };
    let want_kl_delta = (kl_base * b178_val) / 100;
    let ok_kl = !out_178.contains("fail ")
        && kl_base == 100
        && (kl_blade_after - kl_before) == want_kl_delta
        && kl_sword_after == kl_before;
    report.record(
        "Côn Lôn 178 trên 372: cầm đao cộng tuyến tính, đổi kiếm không nhận thưởng",
        format!("base=100, delta_blade={want_kl_delta}, sword=={kl_before}"),
        format!("base={kl_base}, blade={kl_before}->{kl_blade_after}, sword={kl_sword_after}"),
        ok_kl,
        out_178,
    );

    // 3. Thiếu Lâm 273 (Như Lai Thiên Diệp) & 16 (La Hán Trận, param3=6) khi TAY KHÔNG (318 Đạt Ma Độ Giang)
    //    và khi cầm Côn (319 Hoành Tảo Lục Hợp): tay không phải nhận đủ Str/5 * pct / 100 (không còn +0),
    //    còn cầm côn cộng tuyến tính (không nhân chồng 3-4x).
    sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(16, 20), (273, 30), (318, 20), (319, 20), (14, 20), (11, 20)],
        ..PlayerCfg::new("sl", "ThieuLamCrit02")
    });
    sc.with_role_mut("sl", |r| {
        r.stats.strength = 200; // Str/5 = 40
        r.stats.dexterity = 500;
        r.stats.equipped[2] = None; // unarmed
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
    });
    let sl_unarmed_before = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["sl"].role.as_ref().unwrap().stats;
        let s318 = sc.world.player_tables.skill_def(318);
        st.eval_skill_hit(&root, &sc.world.player_tables, s318, 318, st.damage_min(), 20, 0).phys_dmg
    };
    let out_273 = sc.exec("sl", "cast 273");
    let b273_val = {
        let s273 = sc.world.player_tables.skill_def(273).unwrap();
        crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(&sc.world, s273, 30))
            .0
            .add_physics_dmg_p
    };
    let (sl_unarmed_base, sl_unarmed_after_273) = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["sl"].role.as_ref().unwrap().stats;
        let s318 = sc.world.player_tables.skill_def(318);
        let base = st.damage_min();
        let ev = st.eval_skill_hit(&root, &sc.world.player_tables, s318, 318, base, 20, 0);
        (base, ev.phys_dmg)
    };
    let want_sl_unarmed_delta = (sl_unarmed_base * b273_val) / 100;
    let ok_sl_unarmed = !out_273.contains("fail ")
        && sl_unarmed_base == 40
        && want_sl_unarmed_delta > 0
        && (sl_unarmed_after_273 - sl_unarmed_before) == want_sl_unarmed_delta;
    report.record(
        "Thiếu Lâm 273 khi tay không (318 Đạt Ma Độ Giang): nhận đủ Str/5 * addphysicsdamage_p / 100",
        format!("base=40, delta_phys={want_sl_unarmed_delta} (>0)"),
        format!(
            "base={sl_unarmed_base}, phys={sl_unarmed_before}->{sl_unarmed_after_273} (delta={})",
            sl_unarmed_after_273 - sl_unarmed_before
        ),
        ok_sl_unarmed,
        out_273,
    );

    // 4. Thiếu Lâm 273 khi cầm Côn (319 Hoành Tảo Lục Hợp): cộng tuyến tính, không nhân chồng.
    sc.with_role_mut("sl", |r| {
        r.stats.skill_states.clear();
        r.stats.aura_bonuses.clear();
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 7003,
            detail: 0,
            particular: 2, // staff
            min_dmg: 60,
            max_dmg: 60,
            durability: 100,
            max_durability: 100,
            ..Default::default()
        });
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        r.reset_action_timers();
    });
    let sl_staff_before = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["sl"].role.as_ref().unwrap().stats;
        let s319 = sc.world.player_tables.skill_def(319);
        st.eval_skill_hit(&root, &sc.world.player_tables, s319, 319, st.damage_min(), 20, 0).phys_dmg
    };
    let out_273_staff = sc.exec("sl", "cast 273");
    let (sl_staff_base, sl_staff_after) = {
        let root = sc.world.root.lock().unwrap();
        let acc = sc.world.accounts.lock().unwrap();
        let st = &acc["sl"].role.as_ref().unwrap().stats;
        let s319 = sc.world.player_tables.skill_def(319);
        let base = st.damage_min();
        let ev = st.eval_skill_hit(&root, &sc.world.player_tables, s319, 319, base, 20, 0);
        (base, ev.phys_dmg)
    };
    let want_sl_staff_delta = (sl_staff_base * b273_val) / 100;
    let ok_sl_staff = !out_273_staff.contains("fail ")
        && sl_staff_base == 100
        && (sl_staff_after - sl_staff_before) == want_sl_staff_delta;
    report.record(
        "Thiếu Lâm 273 khi cầm côn (319 Hoành Tảo Lục Hợp): cộng tuyến tính, không nhân chồng",
        format!("base=100, delta_phys={want_sl_staff_delta}"),
        format!(
            "base={sl_staff_base}, phys={sl_staff_before}->{sl_staff_after} (delta={})",
            sl_staff_after - sl_staff_before
        ),
        ok_sl_staff,
        out_273_staff,
    );

    // 5. Live PvE dummy check: unarmed Thiếu Lâm 14 (Hàng Long Bất Vũ) deals higher actual damage with 273 active.
    let dummy_a = sc.spawn_dummy(DummyCfg { def: 0, ..DummyCfg::new(9511, 1032, 1000, 50_000) });
    let dummy_b = sc.spawn_dummy(DummyCfg { def: 0, ..DummyCfg::new(9512, 2032, 1000, 50_000) });
    sc.with_role_mut("sl", |r| {
        r.stats.skill_states.clear();
        r.stats.aura_bonuses.clear();
        r.stats.equipped[2] = None;
        r.x = 1000;
        r.y = 1000;
        r.stats.mana = 10_000;
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        r.reset_action_timers();
    });
    let _ = sc.exec("sl", "cast 14 1032 1000");
    sc.tick(35);
    let lost_no_buff = 50_000 - sc.dummy_hp(dummy_a);

    sc.with_role_mut("sl", |r| {
        r.x = 2000;
        r.y = 1000;
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let _ = sc.exec("sl", "cast 273");
    sc.with_role_mut("sl", |r| r.reset_action_timers());
    let _ = sc.exec("sl", "cast 14 2032 1000");
    sc.tick(35);
    let lost_with_273 = 50_000 - sc.dummy_hp(dummy_b);
    report.record(
        "PvE thực chiến: tay không dùng 14 + buff 273 gây sát thương cao hơn rõ rệt",
        "lost_with_273 > lost_no_buff > 0",
        format!("no_buff={lost_no_buff}, with_273={lost_with_273}"),
        lost_no_buff > 0 && lost_with_273 > lost_no_buff,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pr4_reqlevel_attr139_peacecanuse_780() {
    use jx_item::MagicLine;

    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "PR 4 (#780): Cổng ReqLevel (HIGH-01), đồ +skill cụ thể attr 139 (HIGH-04), PeaceCanUse (MED-02)",
    );

    // 1. HIGH-01: character level 50 with learned skill 361 (ReqLevel=90) and passive 151 (ReqLevel=10)
    //    cannot cast 361 until level >= 90, and level 5 with passive 151 gets no passive bonus.
    sc.spawn_player(PlayerCfg {
        level: 50,
        series: 3,
        faction: "天忍教",
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        mana: 5_000,
        skills: vec![(361, 1)],
        weapon_particular: Some(3),
        ..PlayerCfg::new("low_lv", "ThapCap")
    });
    let dummy = sc.spawn_dummy(DummyCfg { def: 0, ..DummyCfg::new(78001, 1040, 1000, 10_000) });
    let out_low = sc.exec("low_lv", &format!("attack {dummy} 361"));
    sc.with_role_mut("low_lv", |r| {
        r.stats.level = 90;
        r.reset_action_timers();
    });
    let out_hi = sc.exec("low_lv", &format!("attack {dummy} 361"));
    report.record(
        "HIGH-01: chặn cast 361 (ReqLevel=90) ở cấp 50 và cho phép ở cấp 90",
        "lv50=fail req_level, lv90=ok attack",
        format!("lv50={}, lv90={}", out_low.trim().replace('\n', " | "), out_hi.trim().replace('\n', " | ")),
        out_low.contains("fail req_level") && !out_hi.contains("fail "),
        out_low,
    );

    let (passive_lv1, passive_lv90) = {
        let root = sc.world.root.lock().unwrap();
        let tables = &sc.world.player_tables;
        let mut st = CharacterStats::new_wood(tables);
        st.level = 1;
        st.skills = vec![PlayerSkill { id: 151, level: 1, exp: 0 }]; // ReqLevel=10
        st.refresh_passives(tables, || &*root);
        let at_1 = st.passive_bonuses.len();
        st.level = 90;
        st.refresh_passives(tables, || &*root);
        let at_90 = st.passive_bonuses.len();
        (at_1, at_90)
    };
    report.record(
        "HIGH-01: bị động 151 (ReqLevel=10) tắt ở cấp 1 và bật ở cấp 90",
        "lv1=0, lv90=1",
        format!("lv1={passive_lv1}, lv90={passive_lv90}"),
        passive_lv1 == 0 && passive_lv90 == 1,
        String::new(),
    );

    // 2. HIGH-04: attr 139 param3 != 0 (including negative param3) grants temporary slot at level 0.
    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 3,
        faction: "天忍教",
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        mana: 5_000,
        skills: vec![], // unlearned!
        weapon_particular: Some(3),
        ..PlayerCfg::new("temp_sk", "TamThoi")
    });
    let tables = sc.world.player_tables.clone();
    let eff_before = {
        let acc = sc.world.accounts.lock().unwrap();
        acc["temp_sk"].role.as_ref().unwrap().stats.effective_skill_level(361, &tables)
    };
    let out_unlearned = sc.exec("temp_sk", &format!("attack {dummy} 361"));
    sc.with_role_mut("temp_sk", |r| {
        if let Some(w) = r.stats.equipped[2].as_mut() {
            w.magic.push(MagicLine { attr_id: 139, val: 2, param3: -361 });
        }
        r.stats.recalc_equip_bonuses(&tables);
        r.reset_action_timers();
    });
    let eff_after = {
        let acc = sc.world.accounts.lock().unwrap();
        acc["temp_sk"].role.as_ref().unwrap().stats.effective_skill_level(361, &tables)
    };
    let out_temp = sc.exec("temp_sk", &format!("attack {dummy} 361"));
    report.record(
        "HIGH-04: đồ attr 139 (param3=-361, val=2) mở khóa kỹ năng chưa học ở cấp hiệu dụng 2",
        "before=-1/fail, after=2/ok",
        format!("before={eff_before} ({}), after={eff_after} ({})", out_unlearned.trim().replace('\n', " | "), out_temp.trim().replace('\n', " | ")),
        eff_before < 1
            && out_unlearned.contains("fail skill_not_learned")
            && eff_after == 2
            && !out_temp.contains("fail "),
        out_temp,
    );

    // 3. MED-02: PeaceCanUse parsed from Skills.txt; safe zone allows PeaceCanUse=1 (150) and blocks PeaceCanUse=0 (361).
    let (p150, p361) = (
        tables.skill_def(150).expect("150").peace_can_use,
        tables.skill_def(361).expect("361").peace_can_use,
    );
    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 3,
        faction: "天忍教",
        camp: 1,
        fight_state: 0, // safe zone
        x: 1000,
        y: 1000,
        mana: 5_000,
        skills: vec![(150, 1), (361, 1)],
        weapon_particular: Some(3),
        ..PlayerCfg::new("peace", "VungAnToan")
    });
    let out_peace_ok = sc.exec("peace", "cast 150");
    let out_peace_fail = sc.exec("peace", &format!("attack {dummy} 361"));
    report.record(
        "MED-02: PeaceCanUse=1 (150) dùng được ở vùng an toàn, PeaceCanUse=0 (361) bị chặn",
        "p150=true/ok, p361=false/fail safe_zone",
        format!("p150={p150}, p361={p361}"),
        p150 && !p361 && !out_peace_ok.contains("fail ") && out_peace_fail.contains("fail safe_zone"),
        out_peace_fail,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
