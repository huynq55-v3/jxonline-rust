use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pve_tianren_outer_skills_500() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("PvE Thiên Nhẫn ngoại công 135/141/142/361 (#238/#500)");

    sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3, // Fire
        camp: 2,
        fight_state: 0,
        skills: vec![(135, 10), (141, 10), (142, 10), (361, 10)],
        ..PlayerCfg::new("tr", "ChienNhan")
    });
    let dummy_id = sc.spawn_dummy(DummyCfg::new(9001, 1048, 1000, 50_000));

    // 1. Weapon gate: EqtLimit=3 (spear required) for all 4 skills.
    for sid in [135u16, 141, 142, 361] {
        let out_none = sc.exec("tr", &format!("cast {sid}"));
        let ok_none = out_none.contains("fail wrong_weapon");
        report.record(
            format!("Skill {sid} không cầm vũ khí"),
            "fail wrong_weapon",
            if ok_none { "fail wrong_weapon" } else { "unexpected" },
            ok_none,
            out_none,
        );
    }

    // Wrong weapon (blade particular=1).
    sc.with_role_mut("tr", |r| {
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 100,
            detail: 0,
            particular: 1,
            min_dmg: 85,
            max_dmg: 145,
            ..Default::default()
        });
    });
    let out_blade = sc.exec("tr", "cast 141");
    report.record(
        "Skill 141 cầm sai vũ khí (đao)",
        "fail wrong_weapon",
        if out_blade.contains("fail wrong_weapon") {
            "fail wrong_weapon"
        } else {
            "unexpected"
        },
        out_blade.contains("fail wrong_weapon"),
        out_blade,
    );

    // Equip spear (particular=3).
    sc.with_role_mut("tr", |r| {
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 101,
            detail: 0,
            particular: 3,
            min_dmg: 85,
            max_dmg: 145,
            ..Default::default()
        });
        r.stats.mana = 5_000;
    });

    // 2. Safe zone check for ring skill 141.
    let out_safe = sc.exec("tr", "cast 141");
    let safe_ok = out_safe == "fail safe_zone\n" && sc.world.missiles.lock().unwrap().is_empty();
    report.record(
        "Skill 141 ở khu an toàn (fight_state=0)",
        "fail safe_zone, 0 đạn",
        format!("{}, {} đạn", out_safe.trim(), sc.world.missiles.lock().unwrap().len()),
        safe_ok,
        out_safe,
    );

    // 3. Fight zone ring cast (141) spawns 16 missiles with uses_ar = false and hits dummy.
    sc.with_role_mut("tr", |r| {
        r.stats.fight_state = 1;
        r.stats.mana = 5_000;
        r.reset_action_timers();
    });
    let hp_before = sc.dummy_hp(dummy_id);
    let out_ring = sc.exec("tr", "cast 141");
    let (m_count, all_no_ar) = {
        let ms = sc.world.missiles.lock().unwrap();
        (ms.len(), ms.iter().all(|m| !m.uses_ar))
    };
    sc.tick(25);
    let hp_after = sc.dummy_hp(dummy_id);
    let ring_ok = out_ring.contains("ok cast 141") && m_count == 16 && all_no_ar && hp_after < hp_before;
    report.record(
        "Skill 141 tỏa vòng ở khu chiến đấu",
        "16 đạn, uses_ar=false, dummy mất HP",
        format!("{m_count} đạn, no_ar={all_no_ar}, hp {hp_before}->{hp_after}"),
        ring_ok,
        out_ring,
    );

    // 4. Verify IsUseAR metadata on real skills.txt for 135, 141, 142, 361.
    let root = sc.world.root.lock().unwrap();
    for (sid, want_ar) in [(135u16, false), (141, false), (142, true), (361, true)] {
        let base_def = sc.world.player_tables.skills.get(&sid).expect("skill def");
        let def = base_def.resolved_at_level(&root, 10);
        let got_ar = def.is_use_ar;
        report.record(
            format!("IsUseAR của skill {sid}"),
            format!("{want_ar}"),
            format!("{got_ar}"),
            got_ar == want_ar,
            format!("eqt={} form={} num={}", def.eqt_limit, def.missles_form, def.child_skill_num),
        );
    }

    // 5. Level 1 / 10 / 20 damage progression for 135, 141, 142, 361.
    for sid in [135u16, 141, 142, 361] {
        let sdef = sc.world.player_tables.skills.get(&sid);
        let eval_at = |lv: i32| {
            let d = crate::player::SkillDef::evaluate_skill_damage(&root, sdef, sid, 100, lv, 7);
            d.phys_dmg + d.elem_dmg
        };
        let (t1, t10, t20) = (eval_at(1), eval_at(10), eval_at(20));
        let monotonic = t1 <= t10 && t10 <= t20 && t20 > 0;
        report.record(
            format!("Tăng tiến cấp 1/10/20 skill {sid}"),
            "t1 <= t10 <= t20 (>0)",
            format!("lv1={t1}, lv10={t10}, lv20={t20}"),
            monotonic,
            String::new(),
        );
    }
    drop(root);

    sc.clear_combat_queues();
    report.assert_all_passed();
}


#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pve_tianren_238_full() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Kiểm chứng toàn diện Thiên Nhẫn Chiến Nhẫn 135/141/142/361 (#238)");

    sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3, // Fire
        camp: 2,
        fight_state: 1,
        level: 80,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        weapon_particular: Some(3), // Spear (EqtLimit=3)
        skills: vec![(135, 20), (141, 20), (142, 20), (361, 20)],
        ..PlayerCfg::new("tr238", "ChienNhanFull")
    });

    // 1. Direct in-world hit verification for ALL 4 skills against dummy NPCs at valid range.
    let cases: &[(u16, i32, &str)] = &[
        (135, 1080, "Tàn Dương Như Huyết (Rad=270)"),
        (141, 1048, "Liệt Hỏa Tình Thiên (vòng 16 viên)"),
        (142, 1036, "Thâu Thiên Hoán Nhật (Rad=60)"),
        (361, 1036, "Vân Long Kích (Rad=60)"),
    ];
    for (idx, &(sid, dx, label)) in cases.iter().enumerate() {
        sc.clear_combat_queues();
        sc.world.npcs.lock().unwrap().clear();
        let did = sc.spawn_dummy(DummyCfg {
            def: 0,
            ..DummyCfg::new(9100 + idx as u32, dx, 1000, 50_000)
        });
        sc.with_role_mut("tr238", |r| {
            r.stats.mana = 10_000;
            r.stats.fight_state = 1;
            r.reset_action_timers();
        });
        let hp_before = sc.dummy_hp(did);
        let cmd = if sid == 141 {
            format!("cast {sid}")
        } else {
            format!("attack {did} {sid}")
        };
        let mut out = String::new();
        let mut ring_count = 0usize;
        let mut attempts = 0usize;
        let mut hp_after = hp_before;
        while attempts < 10 && hp_after == hp_before {
            attempts += 1;
            sc.clear_combat_queues();
            sc.with_role_mut("tr238", |r| {
                r.stats.mana = 10_000;
                r.stats.fight_state = 1;
                r.reset_action_timers();
            });
            out = sc.exec("tr238", &cmd);
            if sid == 141 {
                ring_count = sc.world.missiles.lock().unwrap().len();
            }
            sc.tick(30);
            hp_after = sc.dummy_hp(did);
        }
        let ok = if sid == 141 {
            !out.contains("fail ") && ring_count == 16 && hp_after < hp_before
        } else {
            !out.contains("fail ") && hp_after < hp_before
        };
        report.record(
            format!("Đánh trúng dummy: {sid} {label}"),
            if sid == 141 {
                "16 đạn, dummy mất HP"
            } else {
                "trúng mục tiêu, dummy mất HP"
            },
            if sid == 141 {
                format!("{ring_count} đạn, hp {hp_before}->{hp_after} ({attempts} lần)")
            } else {
                format!("hp {hp_before}->{hp_after} ({attempts} lần)")
            },
            ok,
            out,
        );
    }

    // 2. Real IsUseAR hit/miss roll check against a high-defense dummy (def=10_000).
    sc.world.npcs.lock().unwrap().clear();
    let ar_dummy = sc.spawn_dummy(DummyCfg {
        id: 9200,
        name: "HighDefDummy",
        x: 1036,
        y: 1000,
        hp: 200_000,
        def: 10_000,
        phys_res: 0,
        fire_res: 0,
    });
    for (sid, expect_can_miss) in [(135u16, false), (141, false), (142, true), (361, true)] {
        let trials = 40usize;
        let mut hits = 0usize;
        for _ in 0..trials {
            sc.clear_combat_queues();
            sc.world.npcs.lock().unwrap().iter_mut().for_each(|n| {
                if n.id == ar_dummy {
                    n.hp = 200_000;
                }
            });
            sc.with_role_mut("tr238", |r| {
                r.stats.mana = 10_000;
                r.reset_action_timers();
            });
            let cmd = if sid == 141 {
                format!("cast {sid}")
            } else {
                format!("attack {ar_dummy} {sid}")
            };
            let _ = sc.exec("tr238", &cmd);
            sc.tick(30);
            if sc.dummy_hp(ar_dummy) < 200_000 {
                hits += 1;
            }
        }
        let ok = if expect_can_miss {
            hits < trials
        } else {
            hits == trials
        };
        report.record(
            format!("Tỉ lệ trúng thực tế (def=10000): skill {sid}"),
            if expect_can_miss {
                "có trượt (hits < 40/40)"
            } else {
                "không trượt AR (40/40)"
            },
            format!("{hits}/{trials} đòn trúng"),
            ok,
            String::new(),
        );
    }

    // 3. Evaluate crit / life-steal / mana-steal & damage scaling at levels 1 / 10 / 20.
    let root = sc.world.root.lock().unwrap();
    for sid in [135u16, 141, 142, 361] {
        let sdef = sc.world.player_tables.skills.get(&sid);
        let d1 = crate::player::SkillDef::evaluate_skill_damage(&root, sdef, sid, 100, 1, 7);
        let d10 = crate::player::SkillDef::evaluate_skill_damage(&root, sdef, sid, 100, 10, 7);
        let d20 = crate::player::SkillDef::evaluate_skill_damage(&root, sdef, sid, 100, 20, 7);
        let t1 = d1.phys_dmg + d1.elem_dmg;
        let t10 = d10.phys_dmg + d10.elem_dmg;
        let t20 = d20.phys_dmg + d20.elem_dmg;
        let ok = t1 <= t10 && t10 <= t20 && t20 > 0;
        report.record(
            format!("Cấp 1/10/20 + thuộc tính phụ skill {sid}"),
            "t1<=t10<=t20 (>0)",
            format!(
                "dmg {t1}/{t10}/{t20}, deadly={}%, fatal={}%, steal_hp={}%/{}%, steal_mp={}%/{}%",
                d20.deadly_pct,
                d20.fatally_strike_pct,
                d1.steal_life,
                d20.steal_life,
                d1.steal_mana,
                d20.steal_mana
            ),
            ok,
            String::new(),
        );
    }
    drop(root);

    sc.clear_combat_queues();
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tianren_curse_391_drains_npc_and_player_655() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Thiên Nhẫn: bùa 391 trừ sinh lực quái và người chơi (#655)");

    let mob = sc.spawn_dummy(DummyCfg::new(9655, 1000, 1000, 1_000));
    sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 2,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 1_000,
        mana: 1_000,
        ..PlayerCfg::new("victim391", "BiBua391")
    });
    sc.with_role_mut("victim391", |r| {
        r.stats.life_max = 1_000;
        r.stats.life = 1_000;
    });

    // Apply curse 391 (-15 life_replenish_v, duration 25 frames from frame 0 -> active at frames 10 and 20, expired by 30).
    let now = sc.world.frames.load(Ordering::Relaxed);
    {
        let mut npcs = sc.world.npcs.lock().unwrap();
        let n = npcs.iter_mut().find(|n| n.id == mob).unwrap();
        n.life_replenish = 0;
        n.status.apply_curse(
            now,
            &crate::player::EvaluatedCurse {
                skill_id: 391,
                duration_frames: 25,
                life_replenish_v: -15,
                ..Default::default()
            },
        );
    }
    sc.with_role_mut("victim391", |r| {
        r.status.apply_curse(
            now,
            &crate::player::EvaluatedCurse {
                skill_id: 391,
                duration_frames: 25,
                life_replenish_v: -15,
                ..Default::default()
            },
        );
    });

    let mut fx = crate::listen::NpcFx::default();
    let mut mob_snaps = Vec::new();
    let mut ply_snaps = Vec::new();
    for f in 1..=35 {
        crate::listen::game_tick(&sc.world, &mut fx);
        if matches!(f, 9 | 10 | 20 | 30) {
            mob_snaps.push((f, sc.dummy_hp(mob)));
            ply_snaps.push((f, sc.role_snapshot("victim391").0));
        }
    }
    let mob_ok = mob_snaps == vec![(9, 1000), (10, 985), (20, 970), (30, 970)];
    let ply_ok = ply_snaps == vec![(9, 1000), (10, 985), (20, 970), (30, 970)];
    report.record(
        "Quái trúng bùa 391 mất đúng -15 mỗi 10 frame và dừng khi hết hạn",
        "[(9,1000),(10,985),(20,970),(30,970)]",
        format!("{mob_snaps:?}"),
        mob_ok,
        String::new(),
    );
    report.record(
        "Người chơi trúng bùa 391 mất đúng -15 mỗi 10 frame (không trừ 2 lần)",
        "[(9,1000),(10,985),(20,970),(30,970)]",
        format!("{ply_snaps:?}"),
        ply_ok,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_five_channel_outer_fire_cold_spear_and_eq_poison_965() {
    use jx_item::MagicLine;

    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("5 kênh sát thương PvE (Vật lý + Băng + Hỏa + Độc) (#965)");

    sc.spawn_player(PlayerCfg {
        level: 60,
        series: 3, // Hỏa (Thiên Nhẫn)
        faction: "天忍教",
        camp: 2,
        fight_state: 1,
        skills: vec![(135, 10)], // Tàn Dương Như Huyết (ngoại công hỏa, thương)
        x: 1000,
        y: 1000,
        ..PlayerCfg::new("tr965", "ThienNhan965")
    });
    // Trang bị thương có băng sát ngoại công (+30 ở dòng hiện 0) và độc sát ngoại công (+40 ở dòng hiện 2).
    let tables = sc.world.player_tables.clone();
    sc.with_role_mut("tr965", |r| {
        let mut spear = ItemInstance {
            uid: 965_001,
            detail: 0,
            particular: 3, // Thương (EqtLimit = 3)
            quality: 2,
            min_dmg: 60,
            max_dmg: 60,
            durability: 80,
            max_durability: 80,
            ..Default::default()
        };
        spear.magic = vec![
            MagicLine { attr_id: 123, val: 30, param3: 0 }, // hiện 1: addcolddamage_v
            MagicLine { attr_id: 0, val: 0, param3: 0 },    // ẩn 1 (placeholder)
            MagicLine { attr_id: 125, val: 40, param3: 0 }, // hiện 2: addpoisondamage_v
        ];
        r.stats.strength = 100;
        r.stats.dexterity = 200;
        r.stats.mana = 5_000;
        r.stats.equipped[2] = Some(spear);
        r.stats.recalc_equip_bonuses(&tables);
    });

    let (push_tx, push_rx) = std::sync::mpsc::channel::<String>();
    {
        let sid = sc
            .world
            .accounts
            .lock()
            .unwrap()
            .get("tr965")
            .and_then(|a| a.active_session)
            .unwrap();
        sc.world.push_txs.lock().unwrap().insert(sid, push_tx);
    }

    let mob = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9650, 1080, 1000, 10_000)
    });
    {
        let mut npcs = sc.world.npcs.lock().unwrap();
        let n = npcs.iter_mut().find(|n| n.id == mob).unwrap();
        n.series = 0; // Kim (bị Hỏa khắc)
        n.phys_res = 0;
        n.cold_res = 0;
        n.fire_res = 0;
        n.light_res = 0;
        n.poison_res = 50;
    }

    let drain_hits = |sc: &ScenarioWorld| -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(msg) = push_rx.try_recv() {
            for l in msg.lines() {
                if l.starts_with(&format!("hit {mob} ")) {
                    out.push(l.to_string());
                }
            }
        }
        let mut accounts = sc.world.accounts.lock().unwrap();
        let evs = std::mem::take(
            &mut accounts.get_mut("tr965").unwrap().role.as_mut().unwrap().pending_events,
        );
        for l in evs {
            if l.starts_with(&format!("hit {mob} ")) {
                out.push(l);
            }
        }
        out
    };

    let mut fx = crate::listen::NpcFx::default();
    let mut hit_lines: Vec<String> = Vec::new();
    let cast_out = sc.exec("tr965", &format!("attack {mob} 135"));
    for l in cast_out.lines().filter(|l| l.starts_with(&format!("hit {mob} "))) {
        hit_lines.push(l.to_string());
    }
    for _ in 0..35 {
        crate::listen::game_tick(&sc.world, &mut fx);
        hit_lines.extend(drain_hits(&sc));
        if !hit_lines.is_empty() {
            break;
        }
    }
    let first_hit = hit_lines.first().cloned().unwrap_or_default();
    let has_all_channels = first_hit.contains("elem=fire")
        && first_hit.contains("phys=")
        && first_hit.contains("cold=")
        && first_hit.contains("fire=")
        && first_hit.contains("poison=");
    report.record(
        "Tàn Dương Như Huyết (135) + thương băng/độc phát đủ 4 kênh phys/cold/fire/poison",
        "hit chứa elem=fire phys= cold= fire= poison=",
        first_hit.clone(),
        has_all_channels,
        cast_out,
    );

    let (slow_until, stored_poison_dmg) = {
        let npcs = sc.world.npcs.lock().unwrap();
        let n = npcs.iter().find(|n| n.id == mob).unwrap();
        (n.status.slow_until, n.status.poison_dmg)
    };
    report.record(
        "Thương băng làm chậm quái và độc trang bị lưu giá trị gốc nhân tương khắc (40 * 105% = 42, không trừ kháng 2 lần)",
        "slow_until > 0, stored_poison_dmg == 42",
        format!("slow_until={slow_until}, stored_poison_dmg={stored_poison_dmg}"),
        slow_until > 0 && stored_poison_dmg == 42,
        String::new(),
    );

    // Chạy thêm 12 frame để nhận 1 nhịp DoT độc (kháng độc 50% -> 42 * 50% = 21, không phải 10).
    let mut dot_hit = String::new();
    for _ in 0..12 {
        crate::listen::game_tick(&sc.world, &mut fx);
        if let Some(l) = drain_hits(&sc).into_iter().next() {
            dot_hit = l;
            break;
        }
    }
    let dot_dmg: i32 = dot_hit
        .split_whitespace()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    report.record(
        "Nhịp nhảy độc DoT từ vũ khí chỉ trừ kháng độc 1 lần (42 * 50% = 21) và kèm elem=poison",
        "dot_dmg == 21, elem=poison",
        format!("dot_dmg={dot_dmg} ({dot_hit})"),
        dot_dmg == 21 && dot_hit.contains("elem=poison"),
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_zero_dmgrange_visual_missile_192_deals_no_damage() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Đạn hiệu ứng DmgRange=0 (192/M82) không gây sát thương ma (0x0808c950)");

    sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3, // Hỏa
        camp: 2,
        fight_state: 1,
        level: 80,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        weapon_particular: Some(3),
        skills: vec![(148, 20), (192, 1)],
        ..PlayerCfg::new("tr192", "MaNhan192")
    });
    // Đặt quái ngay sát đường bay của đạn vòng 192 (M82, DmgRange=0, CollidRange=0).
    let ring_dummy = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9192, 1020, 1000, 50_000)
    });

    // Cast trực tiếp 192 (M82, DmgRange=0, CollidRange=0) vào dummy đứng ngay tại (1020, 1000).
    let s192 = {
        let root = sc.world.root.lock().unwrap();
        sc.world
            .player_tables
            .skill_def(192)
            .expect("skill 192")
            .resolved_at_level(&root, 1)
    };
    let dmg_cells_192 = s192.missle_dmg_range;
    let out_192 = sc.exec("tr192", "cast 192 1020 1000");
    let spawned_192 = sc.world.missiles.lock().unwrap().len();
    sc.tick(35);
    let hp_after_192 = sc.dummy_hp(ring_dummy);
    report.record(
        "Đạn 192 (M82, DmgRange=0) bay qua quái trong PvE",
        "spawned=8, dmg_cells=0, HP giữ nguyên 50000",
        format!("spawned={spawned_192}, dmg_cells={dmg_cells_192}, hp=50000->{hp_after_192}"),
        !out_192.contains("fail ") && spawned_192 == 8 && dmg_cells_192 == 0 && hp_after_192 == 50_000,
        out_192,
    );

    // Cast 148 (Ma Diệm Thất Sát) vẫn phải gây sát thương từ M58 (DmgRange=4) và kích hoạt vòng 192.
    sc.clear_combat_queues();
    sc.with_role_mut("tr192", |r| {
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_148 = sc.exec("tr192", "cast 148 1020 1000");
    let (m58_count, m192_count) = {
        let ms = sc.world.missiles.lock().unwrap();
        (
            ms.iter().filter(|m| m.skill_id == 148).count(),
            ms.iter().filter(|m| m.skill_id == 192).count(),
        )
    };
    sc.tick(35);
    let hp_after_148 = sc.dummy_hp(ring_dummy);
    report.record(
        "Cast 148 Ma Diệm Thất Sát kích hoạt vòng 192 và gây dmg từ M58",
        "m148=1, m192=8, HP < 50000",
        format!("m148={m58_count}, m192={m192_count}, hp=50000->{hp_after_148}"),
        !out_148.contains("fail ") && m58_count == 1 && m192_count == 8 && hp_after_148 < 50_000,
        out_148,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_crit_03_curse_addphysicsdamage_p_linear_780() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "CRIT-03 (#780): Bùa addphysicsdamage_p âm (143/391) đi qua GetWeaponEnhance tuyến tính",
    );

    let (c143, c391) = {
        let root = sc.world.root.lock().unwrap();
        let s143 = sc.world.player_tables.skill_def(143).expect("skill 143");
        let s391 = sc.world.player_tables.skill_def(391).expect("skill 391");
        let c143 = s143.evaluate_curse(&*root, 143, 20);
        let c391 = s391.evaluate_curse(&*root, 391, 20);
        (c143, c391)
    };
    report.record(
        "Dữ liệu Lua: bùa 143 Lv.20 và 391 Lv.20 có phys_dmg_p = -215",
        "c143=-215, c391=-215",
        format!("c143={}, c391={}", c143.phys_dmg_p, c391.phys_dmg_p),
        c143.phys_dmg_p == -215 && c391.phys_dmg_p == -215,
        String::new(),
    );

    let spear_weapon = ItemInstance {
        uid: 78003,
        name: "Thương test CRIT-03".into(),
        genre: 0,
        detail: 0,
        particular: 3, // thương
        series: 3,
        level: 10,
        min_dmg: 100,
        max_dmg: 100,
        durability: 100,
        max_durability: 100,
        ..Default::default()
    };

    let tables = sc.world.player_tables.clone();
    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 3,
        faction: "天忍教",
        camp: 2,
        pk_mode: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 50_000,
        mana: 50_000,
        skills: vec![(361, 20)],
        ..PlayerCfg::new("tr_crit03", "VanLongCrit03")
    });
    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 3,
        faction: "天忍教",
        camp: 1,
        pk_mode: 1,
        fight_state: 1,
        x: 1000,
        y: 1050,
        life: 50_000,
        mana: 50_000,
        ..PlayerCfg::new("victim_crit03", "DichCrit03")
    });
    sc.with_role_mut("tr_crit03", |r| {
        r.stats.strength = 250; // base = 50 + 100 = 150
        r.stats.dexterity = 5000;
        r.stats.equipped[2] = Some(spear_weapon);
        r.stats.recalc_equip_bonuses(&tables);
    });
    sc.with_role_mut("victim_crit03", |r| {
        r.stats.dexterity = 0;
    });
    let dummy = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(78003, 1050, 1000, 50_000)
    });

    // Compare evaluated 361 Lv.20 before vs after curse 143 Lv.20 (-215%).
    let now = sc.world.frames.load(std::sync::atomic::Ordering::Relaxed);
    let (base_eval, cursed_phys, expected_cursed) = {
        let root = sc.world.root.lock().unwrap();
        let s361 = sc.world.player_tables.skill_def(361).expect("skill 361");
        let mut role_snap = None;
        sc.with_role_mut("tr_crit03", |r| {
            r.status.apply_curse(now, &c143);
            role_snap = Some((r.stats.clone(), r.status.clone()));
        });
        let (st, status) = role_snap.unwrap();
        let ev = st.eval_skill_hit(&*root, &sc.world.player_tables, Some(s361), 361, st.damage_min(), 20, 42);
        let p = status.curse_phys_dmg_p(now);
        let expected = (ev.phys_dmg - (ev.phys_base_in * 215) / 100).max(1);
        let actual = crate::listen::apply_curse_phys_dmg(ev.phys_dmg, ev.phys_base_in, ev.weapon_enh_pct, &status, now);
        assert_eq!(p, -215);
        (ev, actual, expected)
    };
    let loss = base_eval.phys_dmg - cursed_phys;
    let linear_ok = base_eval.phys_base_in > 0
        && cursed_phys == expected_cursed
        && cursed_phys > base_eval.phys_dmg / 3
        && loss == (base_eval.phys_base_in * 215) / 100;
    report.record(
        "Công thức 361 Lv.20 khi dính 143 Lv.20 (-215%) chỉ giảm đúng base*215/100",
        format!("phys={expected_cursed} (giảm {})", (base_eval.phys_base_in * 215) / 100),
        format!("base_in={}, uncursed={}, cursed={cursed_phys} (giảm {loss})", base_eval.phys_base_in, base_eval.phys_dmg),
        linear_ok,
        String::new(),
    );

    // End-to-end PvE hit with 361 Lv.20 while cursed by 143 Lv.20 (-215%).
    // Retry on RNG miss (max hit chance cap is 95% in JX).
    let hp_pve_before = sc.dummy_hp(dummy);
    let pve_cmd = format!("attack {dummy} 361");
    let mut pve_out = String::new();
    let mut pve_lost = 0;
    for _ in 0..8 {
        sc.with_role_mut("tr_crit03", |r| {
            r.stats.mana = 50_000;
            r.reset_action_timers();
        });
        pve_out = sc.exec("tr_crit03", &pve_cmd);
        sc.tick(20);
        pve_lost = hp_pve_before - sc.dummy_hp(dummy);
        if pve_lost > 0 {
            break;
        }
    }
    report.record(
        "PvE: 361 Lv.20 đang dính 143 Lv.20 (-215%) vẫn gây sát thương lớn (không về 0/1)",
        format!(">= {}", (cursed_phys / 2).max(100)),
        format!("mất {pve_lost} HP"),
        pve_lost >= (cursed_phys / 2).max(100),
        pve_out,
    );

    // End-to-end PvP hit with 361 Lv.20 while cursed by 391 Lv.20 (-215%).
    sc.clear_combat_queues();
    let now_pvp = sc.world.frames.load(std::sync::atomic::Ordering::Relaxed);
    let vhash = crate::team::fnv1a("victim_crit03");
    let hp_pvp_before = sc.role_snapshot("victim_crit03").0;
    let pvp_cmd = format!("attack {vhash} 361");
    let mut pvp_out = String::new();
    let mut pvp_lost = 0;
    for _ in 0..8 {
        sc.with_role_mut("tr_crit03", |r| {
            r.status.curses.clear();
            r.status.apply_curse(now_pvp, &c391);
            r.stats.mana = 50_000;
            r.reset_action_timers();
        });
        pvp_out = sc.exec("tr_crit03", &pvp_cmd);
        sc.tick(20);
        pvp_lost = hp_pvp_before - sc.role_snapshot("victim_crit03").0;
        if pvp_lost > 0 {
            break;
        }
    }
    let pk_expected_min = sc.world.player_tables.pk.scale(cursed_phys / 2).max(20);
    report.record(
        "PvP: 361 Lv.20 đang dính 391 Lv.20 (-215%) vẫn gây sát thương PK lớn (không về 0/1)",
        format!(">= {pk_expected_min}"),
        format!("mất {pvp_lost} HP"),
        pvp_lost >= pk_expected_min,
        pvp_out,
    );

    // Basic attack (no skill enhance) under -215% clamps to 1 per KNpc::CalcDamage (0x0809e790).
    let mut basic_st = crate::combat::CombatStatus::default();
    basic_st.apply_curse(100, &c143);
    let basic_cursed = crate::listen::apply_curse_phys_dmg(150, 150, 0, &basic_st, 100);
    report.record(
        "Đánh thường (base=150, enh=0) dính -215% kẹp về 1 theo KNpc::CalcDamage",
        "1",
        format!("{basic_cursed}"),
        basic_cursed == 1,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_crit_04_fireenhance_p_widens_max_only_780() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "CRIT-04 (#780): fireenhance_p (150 Thiên Ma Giải Thể) chỉ mở rộng cận trên max trước khi roll",
    );

    sc.spawn_player(PlayerCfg {
        level: 90,
        series: 3,
        faction: "天忍教",
        camp: 2,
        fight_state: 1,
        x: 1000,
        y: 1000,
        skills: vec![(145, 20), (150, 30)],
        ..PlayerCfg::new("tr_crit04", "ThienMaCrit04")
    });

    let (base_ev, min_raw, max_raw, enh_max, samples, mean, fire_enh_p, add_fire_magic) = {
        let root = sc.world.root.lock().unwrap();
        let s145 = sc.world.player_tables.skill_def(145).expect("skill 145");
        let s150 = sc.world.player_tables.skill_def(150).expect("skill 150");
        let attrs150 = jx_player::skill_eval::eval_skill_script_attribs(
            &*root,
            &s150.lvl_set_script,
            &s150.lvl_settings,
            30,
        );
        let (b150, _) = crate::player::extract_timed_bonus_from_attrs(&attrs150);
        let mut snap = None;
        sc.with_role_mut("tr_crit04", |r| {
            r.stats.energy = 0;
            snap = Some(r.stats.clone());
        });
        let mut st = snap.unwrap();
        let base_ev = st.eval_skill_hit(&*root, &sc.world.player_tables, Some(s145), 145, 100, 20, 42);
        let min_raw = base_ev.fire_min;
        let max_raw = base_ev.fire_max;
        let enh_max = max_raw + (max_raw * b150.fire_enhance_p) / 100;

        st.set_aura_bonus(150, b150.clone());
        let mut vals = Vec::with_capacity(200);
        for seed in 0..200u64 {
            let ev = st.eval_skill_hit(&*root, &sc.world.player_tables, Some(s145), 145, 100, 20, seed);
            // Subtract flat `addfiremagic_v` added by buff 150 (Energy is 0).
            vals.push(ev.elem_dmg - b150.add_fire_magic);
        }
        let sum: i64 = vals.iter().map(|&v| i64::from(v)).sum();
        let mean = sum as f64 / vals.len() as f64;
        (base_ev, min_raw, max_raw, enh_max, vals, mean, b150.fire_enhance_p, b150.add_fire_magic)
    };

    let lo = *samples.iter().min().unwrap();
    let hi = *samples.iter().max().unwrap();
    report.record(
        "Thiên Ma Giải Thể (150) Lv.30 có fireenhance_p = 100%",
        "100",
        format!("{fire_enh_p} (add_fire_magic={add_fire_magic})"),
        fire_enh_p == 100 && min_raw > 0 && max_raw >= min_raw,
        String::new(),
    );
    report.record(
        "Dải roll 145 Lv.20 + 150 Lv.30 nằm gọn trong [min, max + max*enh/100]",
        format!("min >= {min_raw}, max <= {enh_max}"),
        format!("base_range=[{min_raw}, {max_raw}], rolled=[{lo}, {hi}]"),
        lo >= min_raw && hi <= enh_max && lo < max_raw + (max_raw * fire_enh_p) / 100 / 2,
        String::new(),
    );
    let expected_mid = (f64::from(min_raw) + f64::from(enh_max)) / 2.0;
    let buggy_mid = (f64::from(min_raw) + f64::from(max_raw)) / 2.0
        + f64::from((max_raw * fire_enh_p) / 100);
    let mean_ok = (mean - expected_mid).abs() < (buggy_mid - expected_mid) * 0.4;
    report.record(
        "Trung bình 200 lần roll xấp xỉ tâm mới (không bị cộng cứng +100% max như cũ)",
        format!("~{expected_mid:.1} (bug cũ ~{buggy_mid:.1})"),
        format!("mean={mean:.1} (base_elem={})", base_ev.elem_dmg),
        mean_ok,
        String::new(),
    );

    // End-to-end: ensure `elem_channels[2]` matches `elem_dmg` across samples.
    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
