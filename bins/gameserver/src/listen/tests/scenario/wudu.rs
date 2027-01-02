use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_wudu_zones_and_orbit_384_331() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Ngũ Độc: vùng độc 71/353/354 và đạn xoay 384 bám người đánh (#331)");

    sc.spawn_player(PlayerCfg {
        faction: "五毒教",
        series: 1,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(71, 20), (353, 10), (384, 20)],
        ..PlayerCfg::new("wd", "NguDoc")
    });
    let dummy = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9331, 1000 + 32, 1000, 50_000)
    });

    // 1. Skill 71 (LifeTime=6, DmgInterval=6): single hit on stationary dummy.
    let out_71 = sc.exec("wd", &format!("cast 71 {} 1000", 1000 + 32));
    let mut prev = 50_000;
    let mut hits_71 = 0;
    for _ in 0..30 {
        sc.tick(1);
        let cur = sc.dummy_hp(dummy);
        if cur < prev {
            hits_71 += 1;
        }
        prev = cur;
    }
    report.record(
        "Skill 71 gây sát thương qua vùng đứng yên",
        "hits >= 1",
        format!("hits={hits_71}, hp={prev}"),
        !out_71.contains("fail ") && hits_71 >= 1,
        out_71,
    );

    // 2. Skill 353 lv 10 does NOT trigger 354; lv 11 DOES trigger 354 on vanish.
    {
        let root = sc.world.root.lock().unwrap();
        let s353_10 = sc.world.player_tables.skill_def(353).unwrap().resolved_at_level(&root, 10);
        let s353_11 = sc.world.player_tables.skill_def(353).unwrap().resolved_at_level(&root, 11);
        let ok = s353_10.event_skill_for(crate::player::MissleEventKind::Vanish, 10).is_none()
            && s353_11.event_skill_for(crate::player::MissleEventKind::Vanish, 11) == Some((354, 11));
        report.record(
            "VanishedEvent 353 -> 354 tắt ở cấp 10, bật ở cấp 11",
            "lv10=None, lv11=Some((354,11))",
            format!(
                "lv10={:?}, lv11={:?}",
                s353_10.event_skill_for(crate::player::MissleEventKind::Vanish, 10),
                s353_11.event_skill_for(crate::player::MissleEventKind::Vanish, 11)
            ),
            ok,
            String::new(),
        );
    }

    // 3. Orbit missile 384 (MoveKind=3, RelativePosType=2) tracks caster when caster moves.
    let s384 = sc.world.player_tables.skill_def(384).expect("skill 384");
    assert_eq!(s384.missle_move_kind, 3);
    assert_eq!(s384.missles_form, 7, "384 is AtFirer (MisslesForm=7) -> RelativePosType=2");
    sc.with_role_mut("wd", |r| {
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 601,
            detail: 0,
            particular: 1,
            min_dmg: 85,
            max_dmg: 145,
            ..Default::default()
        });
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_384 = sc.exec("wd", &format!("cast 384 {} 1000", 1000 + 32));
    sc.tick(12); // past release delay so missile is active
    sc.with_role_mut("wd", |r| {
        r.x = 1240;
        r.y = 1180;
    });
    sc.tick(2);
    let tracked = {
        let ms = sc.world.missiles.lock().unwrap();
        ms.iter()
            .filter(|m| m.skill_id == 384)
            .map(|m| (m.center_x, m.center_y))
            .collect::<Vec<_>>()
    };
    let ok_384 = !out_384.contains("fail ")
        && !tracked.is_empty()
        && tracked.iter().all(|&(cx, cy)| (cx - 1240.0).abs() < 1.0 && (cy - 1180.0).abs() < 1.0);
    report.record(
        "Đạn xoay 384 (RelativePosType=2) bám theo vị trí mới của người đánh",
        "center=(1240, 1180)",
        format!("{tracked:?}"),
        ok_384,
        out_384,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_wudu_poison_formula_and_elem_tokens_966() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Ngũ Độc: chuẩn hóa CalcPoisonAttribDamage / AddPoisonState và elem=poison (#966)",
    );

    // 1. Độc Sa Chưởng (63) lv2 + Ngũ Độc Chưởng Pháp (62) lv11: nhịp trúng đầu và nhịp DoT
    //    đồng bộ mức sát thương độc và đều phát `elem=poison`.
    sc.spawn_player(PlayerCfg {
        faction: "五毒教",
        series: 1,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(63, 2), (62, 11)],
        ..PlayerCfg::new("wd63", "DocSa")
    });
    sc.with_role_mut("wd63", |r| {
        r.stats.energy = 0;
    });
    let mob = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9661, 1000 + 32, 1000, 50_000)
    });
    let expected_poison = {
        let mut stats = CharacterStats::new_wood(&sc.world.player_tables);
        sc.with_role_mut("wd63", |r| {
            stats = r.stats.clone();
        });
        let root = sc.world.root.lock().unwrap();
        let tables = &sc.world.player_tables;
        let def63 = tables.skill_def(63).unwrap();
        let learned = stats.skills_with_equip_bonus(tables);
        let mut ev = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
            &root,
            Some(tables),
            &learned,
            Some(def63),
            63,
            10,
            2,
            0,
            Some(-1),
            1,
        );
        stats.snapshot_equip_elem_damage(&mut ev);
        assert_eq!(
            ev.elem_channels[4], ev.poison_dmg,
            "elem_channels[4] must match mixed poison_dmg"
        );
        ev.poison_dmg
    };

    let (push_tx, push_rx) = std::sync::mpsc::channel::<String>();
    {
        let sid = sc
            .world
            .accounts
            .lock()
            .unwrap()
            .get("wd63")
            .and_then(|a| a.active_session)
            .unwrap();
        sc.world.push_txs.lock().unwrap().insert(sid, push_tx);
    }

    let out_63 = sc.exec("wd63", &format!("attack {mob} 63"));
    let mut hits: Vec<String> = Vec::new();
    for l in out_63.lines().filter(|l| l.starts_with(&format!("hit {mob} "))) {
        hits.push(l.to_string());
    }
    let mut fx = crate::listen::NpcFx::default();
    for _ in 0..35 {
        crate::listen::game_tick(&sc.world, &mut fx);
        while let Ok(msg) = push_rx.try_recv() {
            for l in msg.lines() {
                if l.starts_with(&format!("hit {mob} ")) {
                    hits.push(l.to_string());
                }
            }
        }
        let mut batch = Vec::new();
        sc.with_role_mut("wd63", |r| {
            batch = std::mem::take(&mut r.pending_events);
        });
        for ev in batch {
            if ev.starts_with(&format!("hit {mob} ")) {
                hits.push(ev);
            }
        }
        if hits.len() >= 2 {
            break;
        }
    }
    let first_hit = hits.first().cloned().unwrap_or_default();
    let dot_hit = hits.get(1).cloned().unwrap_or_default();
    let parse_dmg = |line: &str| -> i32 {
        line.split_whitespace()
            .nth(2)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    };
    let d_first = parse_dmg(&first_hit);
    let d_dot = parse_dmg(&dot_hit);
    report.record(
        "Độc Sa Chưởng (63 lv2) + Ngũ Độc Chưởng Pháp (62 lv11): nhịp đầu == nhịp DoT và đều kèm elem=poison",
        format!("first==dot=={expected_poison}, both elem=poison"),
        format!("first={d_first} ({first_hit}) | dot={d_dot} ({dot_hit})"),
        !out_63.contains("fail ")
            && d_first == expected_poison
            && d_dot == expected_poison
            && first_hit.contains("elem=poison")
            && dot_hit.contains("elem=poison"),
        out_63,
    );

    // 2. Thứ tự CalcPoisonAttribDamage: poisonenhance_p rút ngắn c1 trước khi trộn 1 lần.
    let mut ev_order = crate::player::EvaluatedSkillDamage {
        poison_base: (10, 60, 10),
        poison_passive_add: 20,
        poison_energy: 5,
        is_outer: false,
        ..Default::default()
    };
    // enhance=50% -> c1 = max(1, 10*50/100) = 5; mix((10,60,5), (25,60,10)):
    // c_new = (5+10)/2 = 7, d_new = ((15*10/5) + (15*25/10))/2 = (30 + 37)/2 = 33
    ev_order.recompute_poison(10, 50); // aux = 20 + 10 + 5 = 35
    let (want_d, want_t, want_c) = crate::player::mix_poison(10, 60, 5, 35, 60, 10);
    let want_ticks = want_t.div_ceil(want_c) as u8;
    report.record(
        "CalcPoisonAttribDamage: poisonenhance_p -> trộn 1 lần (passive + đồ + energy)",
        format!("d={want_d}, c={want_c}, ticks={want_ticks}, ch4={want_d}"),
        format!(
            "d={}, c={}, ticks={}, ch4={}",
            ev_order.poison_dmg, ev_order.poison_interval, ev_order.poison_ticks, ev_order.elem_channels[4]
        ),
        ev_order.poison_dmg == want_d as i32
            && ev_order.poison_interval == want_c
            && ev_order.poison_ticks == want_ticks
            && ev_order.elem_channels[4] == want_d as i32,
        String::new(),
    );

    // 3. Huyết Đao Độc Sát (65): vật lý + độc ngoại công, elem_channels[4] == poison_dmg.
    let (outer_phys, outer_poison, outer_ch4) = {
        let root = sc.world.root.lock().unwrap();
        let tables = &sc.world.player_tables;
        let def65 = tables.skill_def(65).unwrap();
        let ev = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
            &root,
            Some(tables),
            &[],
            Some(def65),
            65,
            100,
            10,
            50,
            Some(1),
            7,
        );
        (ev.phys_dmg, ev.poison_dmg, ev.elem_channels[4])
    };
    report.record(
        "Huyết Đao Độc Sát (65): vật lý > 0 và elem_channels[4] == poison_dmg",
        "phys > 0, ch4 == poison_dmg > 0",
        format!("phys={outer_phys}, poison_dmg={outer_poison}, ch4={outer_ch4}"),
        outer_phys > 0 && outer_poison > 0 && outer_ch4 == outer_poison,
        String::new(),
    );

    // 4. Vô Hình Độc (69): truyền energy vào resolve_aura_spec & phát elem=poison cho PvE.
    sc.spawn_player(PlayerCfg {
        faction: "五毒教",
        series: 1,
        camp: 1,
        fight_state: 1,
        x: 2000,
        y: 2000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(69, 10)],
        ..PlayerCfg::new("wd69", "VoHinh")
    });
    let (dmg_e0, dmg_e100) = {
        let mut s0 = CharacterStats::new_wood(&sc.world.player_tables);
        sc.with_role_mut("wd69", |r| {
            s0 = r.stats.clone();
        });
        let root = sc.world.root.lock().unwrap();
        let tables = &sc.world.player_tables;
        s0.energy = 0;
        let mut s100 = s0.clone();
        s100.energy = 100;
        let d0 = crate::aura::resolve_aura_spec(tables, &root, &s0, 69, 10)
            .map(|s| s.poison_dmg)
            .unwrap_or(0);
        let d100 = crate::aura::resolve_aura_spec(tables, &root, &s100, 69, 10)
            .map(|s| s.poison_dmg)
            .unwrap_or(0);
        (d0, d100)
    };
    report.record(
        "Vô Hình Độc (69): resolve_aura_spec truyền energy",
        "dmg(energy=100) > dmg(energy=0)",
        format!("dmg_e0={dmg_e0}, dmg_e100={dmg_e100}"),
        dmg_e100 > dmg_e0,
        String::new(),
    );

    let mob69 = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9662, 2000 + 32, 2000, 50_000)
    });
    sc.with_role_mut("wd69", |r| {
        r.active_aura = Some((69, 10));
    });
    let mut aura_hit = String::new();
    for _ in 0..12 {
        crate::listen::game_tick(&sc.world, &mut fx);
        let mut batch = Vec::new();
        sc.with_role_mut("wd69", |r| {
            batch = std::mem::take(&mut r.pending_events);
        });
        if let Some(h) = batch.into_iter().find(|e| e.starts_with(&format!("hit {mob69} "))) {
            aura_hit = h;
            break;
        }
    }
    report.record(
        "Vô Hình Độc (69) PvE phát hit kèm elem=poison",
        "contains elem=poison",
        aura_hit.clone(),
        aura_hit.contains("elem=poison"),
        String::new(),
    );

    // 5. Vạn Độc Thực Tâm (73): dồn độc không tăng thời gian theo cấp số nhân.
    let mut st = crate::combat::CombatStatus::default();
    st.apply_curse(
        0,
        &crate::player::EvaluatedCurse {
            skill_id: 73,
            level: 1,
            state_special_id: 7,
            duration_frames: 18 * 45,
            poison_time_reduce_p: -100,
            ..Default::default()
        },
    );
    st.apply_poison_mix(0, "wd", 20, 6, 10, 0);
    let t1 = st.poison_ticks;
    st.apply_poison_mix(1, "wd", 20, 6, 10, 0);
    let t2 = st.poison_ticks;
    st.apply_poison_mix(2, "wd", 20, 6, 10, 0);
    let t3 = st.poison_ticks;
    report.record(
        "Vạn Độc Thực Tâm (73) dồn 3 đòn độc giữ nguyên 12 nhịp (chỉ nhân t2 trước khi trộn)",
        "t1==12, t2==12, t3==12, dmg==60",
        format!("t1={t1}, t2={t2}, t3={t3}, dmg={}", st.poison_dmg),
        t1 == 12 && t2 == 12 && t3 == 12 && st.poison_dmg == 60,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pr6_poison_resist_manashield_dohurt_780() {
    use jx_item::MagicLine;

    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "PR 6 (#780): Độc DoT/69 (HIGH-12), kháng chuẩn NPC->Player (HIGH-13), ManaShield từng kênh & DoHurt (MED-07), ngắt Attack (HIGH-14)",
    );

    sc.spawn_player(PlayerCfg {
        level: 80,
        series: 0,
        camp: 1,
        fight_state: 1,
        life: 1_000,
        mana: 1_000,
        x: 1000,
        y: 1000,
        ..PlayerCfg::new("p_npc_dot", "TrungDocNpc")
    });
    // 1. HIGH-12: NPC poison DoT deals 100% (no 20% PK scale) and does NOT trigger fake PK kill on death.
    sc.with_role_mut("p_npc_dot", |r| {
        r.stats.life = 150;
        r.stats.apply_skill_state(157, 1, 1800);
        r.stats.aura_bonuses.push((
            157,
            crate::player::AuraStateBonus {
                mana_shield_pct: 50,
                ..Default::default()
            },
        ));
        r.status.apply_poison_mix(0, "npc", 200, 1, 1, 0);
    });
    let mut fx = crate::listen::NpcFx::default();
    crate::listen::game_tick(&sc.world, &mut fx);
    let (hp_npc_dot, mp_npc_dot, pkv_npc_dot) = {
        let acc = sc.world.accounts.lock().unwrap();
        let r = acc["p_npc_dot"].role.as_ref().unwrap();
        (r.stats.life, r.stats.mana, r.stats.pk_value)
    };
    // Kim (series 0, level 80) has base rpoison = +20%: 200 * (100 - 20)% = 160.
    // With 50% ManaShield: 80 HP lost (150->70), 80 MP lost (1000->920).
    // If PK scale (20%) were wrongly applied, total would be only 32 (16 HP / 16 MP).
    report.record(
        "HIGH-12: Độc DoT từ NPC không nhân pk.scale (20%) và qua Tọa Vọng Vô Ngã (50%)",
        "hp=70 (mất 80), mp=920 (mất 80), pkv=0",
        format!("hp={hp_npc_dot}, mp={mp_npc_dot}, pkv={pkv_npc_dot}"),
        hp_npc_dot == 70 && mp_npc_dot == 920 && pkv_npc_dot == 0,
        String::new(),
    );

    // 2. HIGH-13 + MED-07: NPC skill hit uses resistances_raw_and_max (caps at 75%, not 95%)
    //    and rolls DoHurt even when 100% ManaShield absorbs all HP damage.
    sc.spawn_player(PlayerCfg {
        level: 80,
        series: 0,
        camp: 1,
        fight_state: 1,
        life: 1_000,
        mana: 1_000,
        x: 1000,
        y: 1000,
        ..PlayerCfg::new("p_shield", "Khiem157")
    });
    sc.with_role_mut("p_shield", |r| {
        // Give +120% fire res (Kim starts at -20 -> +100% raw, must cap at 75%, NOT 95%).
        r.stats.equipped[0] = Some(ItemInstance {
            uid: 78013,
            name: "Mũ kháng hỏa".into(),
            detail: 7,
            durability: 50,
            max_durability: 50,
            magic: vec![
                MagicLine { attr_id: 102, val: 120, param3: 0 }, // rfire
            ],
            ..Default::default()
        });
        r.stats.recalc_equip_bonuses(&sc.world.player_tables);
        r.stats.apply_skill_state(157, 1, 1800);
        r.stats.aura_bonuses.push((
            157,
            crate::player::AuraStateBonus {
                mana_shield_pct: 100,
                ..Default::default()
            },
        ));
    });
    let (hp_after_shield, mp_after_shield, hurt_until) = {
        let mut acc = sc.world.accounts.lock().unwrap();
        let r = acc.get_mut("p_shield").unwrap().role.as_mut().unwrap();
        let eval = crate::player::EvaluatedSkillDamage {
            elem_dmg: 400,
            elem: Some(crate::player::SkillElement::Fire),
            elem_channels: [0, 0, 400, 0, 0],
            do_hurt: 100,
            series: 0,
            ..Default::default()
        };
        let mut ground = Vec::new();
        let next_uid = std::sync::atomic::AtomicU32::new(1);
        let leaders = std::collections::HashMap::new();
        let _ = crate::combat::apply_npc_skill_hit_to_player_with_team(
            50,
            999,
            0,
            10_000,
            None,
            "p_shield",
            r,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &leaders,
            &eval,
            false,
            false,
            1,
            0,
        );
        (r.stats.life, r.stats.mana, r.status.hurt_until)
    };
    // Kim (series 0, level 80) base rfire = -20 + 120 = +100% raw.
    // With eff_max=75 (not hardcoded 95), soft-cap gives ((100-75)*(95-75))/400 + 75 = 76% -> 96 dmg
    // (if hardcoded max_res=95 were used, res would be 95% -> 20 dmg).
    // 100% ManaShield absorbs all 96 -> HP stays 1000, MP becomes 904, and DoHurt still triggers!
    report.record(
        "HIGH-13 + MED-07: NPC->Player kẹp kháng 75% (soft-cap 76%) và vẫn DoHurt khi khiên đỡ sạch",
        "hp=1000, mp=904, hurt_until>50",
        format!("hp={hp_after_shield}, mp={mp_after_shield}, hurt_until={hurt_until}"),
        hp_after_shield == 1000 && mp_after_shield == 904 && hurt_until > 50,
        String::new(),
    );

    // 3. HIGH-14: DoHurt interrupts NPC while in NpcState::Attack.
    let mob = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(78014, 1040, 1000, 50_000)
    });
    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 3,
        faction: "天忍教",
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        mana: 5_000,
        weapon_particular: Some(3),
        skills: vec![(361, 20)], // DoHurt=100
        ..PlayerCfg::new("p_hurt", "NgatDon")
    });
    // 3. HIGH-14: DoHurt interrupts NPC while in NpcState::Attack (50% roll per KNpc::DoHurt).
    let mut interrupted = false;
    for _ in 0..16 {
        {
            let mut npcs = sc.world.npcs.lock().unwrap();
            let n = npcs.iter_mut().find(|n| n.id == mob).unwrap();
            n.state = crate::combat::NpcState::Attack { until: 9999 };
            n.hit_recover = 0;
            n.hurt_frame = 10;
        }
        sc.with_role_mut("p_hurt", |r| {
            r.stats.mana = 5_000;
            r.reset_action_timers();
        });
        let _ = sc.exec("p_hurt", &format!("attack {mob} 361"));
        sc.tick(20);
        let npcs = sc.world.npcs.lock().unwrap();
        let n = npcs.iter().find(|n| n.id == mob).unwrap();
        if !matches!(n.state, crate::combat::NpcState::Attack { .. }) {
            interrupted = true;
            break;
        }
    }
    report.record(
        "HIGH-14: DoHurt trong PvE ngắt được NPC đang ở trạng thái Attack",
        "interrupted=true",
        format!("interrupted={interrupted}"),
        interrupted,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
