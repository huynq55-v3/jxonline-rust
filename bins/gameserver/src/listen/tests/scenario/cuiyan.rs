use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pve_pvp_cuiyan_skills_131() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("PvE & PvP Thúy Yên đến 9x (#131)");

    let cy_hash = sc.spawn_player(PlayerCfg {
        faction: "翠烟门",
        series: 2, // Water
        camp: 1,
        pk_mode: 2, // Slaughter
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        weapon_particular: Some(1), // Đao (blade) for 99/105/108/336
        skills: vec![
            (99, 20),
            (100, 20),
            (102, 20),
            (105, 20),
            (108, 20),
            (109, 20),
            (111, 20),
            (113, 20),
            (269, 20),
            (336, 20),
            (337, 20),
        ],
        ..PlayerCfg::new("cy", "ThuyYen")
    });
    let foe_hash = sc.spawn_player(PlayerCfg {
        faction: "少林派",
        series: 0,
        camp: 2,
        pk_mode: 0,
        fight_state: 1,
        x: 1000,
        y: 1140,
        life: 50_000,
        mana: 1_000,
        ..PlayerCfg::new("foe", "DoiThu")
    });
    let dummy_id = sc.spawn_dummy(DummyCfg::new(9101, 1120, 1000, 200_000));
    let _ = cy_hash;

    // 1. ReqLevel 80 for 336, 337, 338.
    for sid in [336u16, 337, 338] {
        let req = sc.world.player_tables.skill_def(sid).map(|d| d.req_level).unwrap_or(-1);
        report.record(
            format!("ReqLevel skill {sid}"),
            "80",
            format!("{req}"),
            req == 80,
            String::new(),
        );
    }

    // 2. Lv 1 / 10 / 20 damage progression for all offensive skills in the #131 table.
    {
        let root = sc.world.root.lock().unwrap();
        for sid in [99u16, 102, 105, 108, 111, 113, 336, 337] {
            let sdef = sc.world.player_tables.skill_def(sid);
            let eval_at = |lv: i32| {
                let d = crate::player::SkillDef::evaluate_skill_damage(&root, sdef, sid, 100, lv, 7);
                d.phys_dmg + d.elem_dmg
            };
            let (t1, t10, t20) = (eval_at(1), eval_at(10), eval_at(20));
            let ok = t1 <= t10 && t10 <= t20 && t20 > 0;
            report.record(
                format!("Tăng tiến cấp 1/10/20 skill {sid}"),
                "t1 <= t10 <= t20 (>0)",
                format!("lv1={t1}, lv10={t10}, lv20={t20}"),
                ok,
                String::new(),
            );
        }

        // 3. Inner physics+cold split for 111 and 337 under 50% cold resist.
        let mut npc = test_npc(53, 9199, 1000, 1000, "ResDummy");
        npc.phys_res = 0;
        npc.cold_res = 50;
        for sid in [111u16, 337] {
            let sdef = sc.world.player_tables.skill_def(sid).expect("skill def");
            let ev = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_energy(
                &root,
                Some(&sc.world.player_tables),
                &[],
                Some(sdef),
                sid,
                100,
                1,
                0,
                1,
            );
            let (_, m_dmg) = npc.apply_split_resist_eval(
                ev.phys_dmg,
                ev.elem_dmg,
                ev.elem,
                ev.elem_channels,
                ev.series,
                ev.series_damage_p,
            );
            let want = ev.elem_channels[0] + (ev.elem_channels[1] * 50 / 100).max(1);
            report.record(
                format!("Tách kháng vật lý/băng skill {sid} (cold_res=50%)"),
                format!("dmg={want} (phys={} + 50% cold={})", ev.elem_channels[0], ev.elem_channels[1]),
                format!("dmg={m_dmg}"),
                m_dmg == want && ev.elem_channels[0] > 0 && ev.elem_channels[1] > 0,
                String::new(),
            );
        }
    }

    // Helper: capture server push lines for `cy`.
    let rx = {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let sid = sc.world.accounts.lock().unwrap()["cy"].active_session.unwrap();
        sc.world.push_txs.lock().unwrap().insert(sid, tx);
        rx
    };
    let drain = |rx: &std::sync::mpsc::Receiver<String>| -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(l) = rx.try_recv() {
            out.push(l);
        }
        out
    };

    // 4. Cast every offensive skill at the dummy and verify HP drops.
    for sid in [99u16, 102, 105, 108, 111, 113, 336, 337] {
        sc.clear_combat_queues();
        let _ = drain(&rx);
        sc.with_role_mut("cy", |r| {
            r.stats.mana = 10_000;
            r.reset_action_timers();
        });
        let hp_before = sc.dummy_hp(dummy_id);
        let out = sc.exec("cy", &format!("cast {sid} 1120 1000"));
        // Skill 105 uses SKILL_MGS_RANDONORDER (gen_data=10) over 16 cells + 30-tick fall.
        let ticks = if sid == 105 { 210 } else { 60 };
        sc.tick(ticks);
        let events = drain(&rx);
        let hp_after = sc.dummy_hp(dummy_id);
        let mnew_count = events
            .iter()
            .filter(|l| l.starts_with("mnew ") && l.contains(&format!(" {sid} ")))
            .count();
        let extra_ok = match sid {
            105 => {
                let mut xs = Vec::new();
                let mut ys = Vec::new();
                for l in events.iter().filter(|l| l.starts_with("mnew ") && l.contains(" 105 ")) {
                    let p: Vec<&str> = l.split_whitespace().collect();
                    if p.len() > 6 {
                        xs.push(p[5].parse::<i32>().unwrap_or(0));
                        ys.push(p[6].parse::<i32>().unwrap_or(0));
                    }
                }
                xs.sort_unstable();
                xs.dedup();
                ys.sort_unstable();
                ys.dedup();
                mnew_count == 16
                    && xs.len() == 4
                    && ys.len() == 4
                    && xs.windows(2).chain(ys.windows(2)).all(|w| w[1] - w[0] == 32)
            }
            111 => events.iter().any(|l| l.starts_with("mnew ") && l.contains(" 112 ")),
            336 => {
                mnew_count == 5
                    && events.iter().any(|l| l.starts_with("mnew ") && l.contains(" 382 "))
            }
            337 => events.iter().any(|l| l.starts_with("mnew ") && l.contains(" 338 ")),
            _ => mnew_count >= 1,
        };
        let passed = !out.contains("fail ") && hp_after < hp_before && extra_ok;
        let expected = match sid {
            105 => "16 mnew lưới 4x4 (32px), dummy mất HP",
            111 => "gọi chiêu con 112, dummy mất HP",
            336 => "5 mnew + gọi chiêu con 382, dummy mất HP",
            337 => "gọi chiêu con 338, dummy mất HP",
            _ => ">=1 mnew, dummy mất HP",
        };
        report.record(
            format!("PvE cast skill {sid} Lv.20"),
            expected,
            format!("mnew={mnew_count}, hp {hp_before}->{hp_after}, extra_ok={extra_ok}"),
            passed,
            out,
        );
    }

    // 5. Buff / heal skills: 269 (heal via tick_life_replenish), 100 (reflect state), 109 (speed state).
    sc.clear_combat_queues();
    sc.with_role_mut("cy", |r| {
        r.stats.life = 2_000;
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_269 = sc.exec("cy", "cast 269 1000 1000");
    {
        let start = sc.world.frames.load(Ordering::Relaxed);
        let mut accounts = sc.world.accounts.lock().unwrap();
        let role = accounts.get_mut("cy").and_then(|a| a.role.as_mut()).unwrap();
        for now in start + 1..=start + 60 {
            tick_life_replenish(role, now);
        }
        sc.world.frames.store(start + 60, Ordering::Relaxed);
    }
    let hp_269 = sc.role_snapshot("cy").0;
    report.record(
        "Buff/hồi máu skill 269 (Băng Tâm Trái Ảnh)",
        "HP tăng (>2000)",
        format!("hp 2000->{hp_269}"),
        !out_269.contains("fail ") && hp_269 > 2_000,
        out_269,
    );

    for sid in [100u16, 109] {
        sc.with_role_mut("cy", |r| {
            r.stats.skill_states.clear();
            r.stats.mana = 10_000;
            r.reset_action_timers();
        });
        let out = sc.exec("cy", &format!("cast {sid}"));
        let states = sc.role_snapshot("cy").4;
        report.record(
            format!("Buff skill {sid}"),
            "tạo skill_state (>=1)",
            format!("states={states}"),
            !out.contains("fail ") && states >= 1,
            out,
        );
    }

    // 6. PvP via missile system: 336 and 337 hit enemy player and emit mnew + mend.
    for sid in [336u16, 337] {
        sc.clear_combat_queues();
        let _ = drain(&rx);
        sc.with_role_mut("cy", |r| {
            r.stats.mana = 10_000;
            r.reset_action_timers();
        });
        let hp_before = sc.role_snapshot("foe").0;
        let out = sc.exec("cy", &format!("attack {foe_hash} {sid}"));
        sc.tick(60);
        let events = drain(&rx);
        let hp_after = sc.role_snapshot("foe").0;
        let has_mnew = events.iter().any(|l| l.starts_with("mnew ") && l.contains(&format!(" {sid} ")));
        let has_mend = events.iter().any(|l| l.starts_with("mend "));
        report.record(
            format!("PvP skill {sid} qua hệ thống đạn"),
            "có mnew + mend, đối thủ mất HP",
            format!("mnew={has_mnew}, mend={has_mend}, foe_hp {hp_before}->{hp_after}"),
            !out.contains("fail ") && has_mnew && has_mend && hp_after < hp_before,
            out,
        );
    }

    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_cuiyan_child_events_336_337_131() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Thúy Yên: sự kiện kỹ năng con 336->382 và 337->338 (#131)");
    let root = sc.world.root.lock().unwrap();

    // 336 -> 382 (CollideEvent) off at lv 10, on at lv 11 and 20
    let s336_10 = sc.world.player_tables.skill_def(336).unwrap().resolved_at_level(&root, 10);
    let s336_11 = sc.world.player_tables.skill_def(336).unwrap().resolved_at_level(&root, 11);
    let s336_20 = sc.world.player_tables.skill_def(336).unwrap().resolved_at_level(&root, 20);
    let ok_336 = s336_10.event_skill_for(crate::player::MissleEventKind::Collide, 10).is_none()
        && s336_11.event_skill_for(crate::player::MissleEventKind::Collide, 11) == Some((382, 11))
        && s336_20.event_skill_for(crate::player::MissleEventKind::Collide, 20) == Some((382, 20));
    report.record(
        "CollideEvent 336 -> 382 tắt ở cấp 10, bật ở cấp 11/20",
        "lv10=None, lv11=(382,11), lv20=(382,20)",
        format!(
            "lv10={:?}, lv11={:?}, lv20={:?}",
            s336_10.event_skill_for(crate::player::MissleEventKind::Collide, 10),
            s336_11.event_skill_for(crate::player::MissleEventKind::Collide, 11),
            s336_20.event_skill_for(crate::player::MissleEventKind::Collide, 20)
        ),
        ok_336,
        String::new(),
    );

    // 337 -> 338 (FlyEvent) off at lv 10, on at lv 11 and 20
    let s337_10 = sc.world.player_tables.skill_def(337).unwrap().resolved_at_level(&root, 10);
    let s337_11 = sc.world.player_tables.skill_def(337).unwrap().resolved_at_level(&root, 11);
    let s337_20 = sc.world.player_tables.skill_def(337).unwrap().resolved_at_level(&root, 20);
    let ok_337 = s337_10.event_skill_for(crate::player::MissleEventKind::Fly, 10).is_none()
        && s337_11.event_skill_for(crate::player::MissleEventKind::Fly, 11) == Some((338, 11))
        && s337_20.event_skill_for(crate::player::MissleEventKind::Fly, 20) == Some((338, 20));
    report.record(
        "FlyEvent 337 -> 338 tắt ở cấp 10, bật ở cấp 11/20",
        "lv10=None, lv11=(338,11), lv20=(338,20)",
        format!(
            "lv10={:?}, lv11={:?}, lv20={:?}",
            s337_10.event_skill_for(crate::player::MissleEventKind::Fly, 10),
            s337_11.event_skill_for(crate::player::MissleEventKind::Fly, 11),
            s337_20.event_skill_for(crate::player::MissleEventKind::Fly, 20)
        ),
        ok_337,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_cuiyan_table_passives_buffs_and_intervals_131() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Thúy Yên: đối chiếu bảng 1/10/20, bị động 95/97/114, Tuyết Ảnh 109 và DmgInterval 102/382 (#131)",
    );

    // 1. Exact Lv 1 / 10 / 20 values and Mana cost from SHXT 2006 `cuiyan.lua` / `skills.txt`.
    {
        let root = sc.world.root.lock().unwrap();
        let tables = &sc.world.player_tables;
        let eval_map = |sid: u16, lv: i32| {
            let d = tables.skill_def(sid).expect("skill def");
            jx_player::skill_eval::eval_skill_script_attribs(&root, &d.lvl_set_script, &d.lvl_settings, lv)
        };
        let cases: &[(u16, &str, usize, i32, i32, i32)] = &[
            (99, "physicsenhance_p", 0, 5, 42, 85),
            (99, "colddamage_v", 2, 5, 73, 150),
            (99, "skill_cost_v", 0, 10, 10, 10),
            (102, "physicsdamage_v", 2, 25, 190, 375),
            (102, "skill_cost_v", 0, 20, 20, 20),
            (95, "addphysicsdamage_p", 0, 45, 125, 215),
            // In SHXT 2006 `cuiyan.lua`, `Conic` is referenced at line 33 before its declaration at line 284,
            // so both Lua 4.0 (original server) and Lua 5.4 resolve it to `nil` and fall back to `Line`:
            // `floor(6 + (35 - 6) * (10 - 1) / (20 - 1)) = 19` (Lv 1/20 match 6/35).
            (95, "deadlystrikeenhance_p", 0, 6, 19, 35),
            (97, "addcoldmagic_v", 0, 20, 112, 215),
            (269, "lifereplenish_v", 0, 130, 400, 700),
            (269, "lifereplenish_v", 1, 8, 8, 8),
            (269, "skill_cost_v", 0, 21, 30, 40),
            (105, "physicsenhance_p", 0, 10, 71, 140),
            (105, "colddamage_v", 2, 10, 123, 250),
            (105, "skill_cost_v", 0, 20, 24, 30),
            (113, "colddamage_v", 2, 40, 293, 575),
            (113, "skill_cost_v", 0, 50, 50, 50),
            (100, "meleedamagereturn_p", 0, 5, 12, 20),
            (100, "rangedamagereturn_p", 0, 5, 12, 20),
            (100, "meleedamagereturn_p", 1, 2160, 2160, 2160),
            (100, "skill_cost_v", 0, 40, 49, 60),
            (109, "attackspeed_v", 0, 12, 37, 65),
            (109, "castspeed_v", 0, 12, 37, 65),
            (109, "fastwalkrun_p", 0, 17, 35, 55),
            (109, "skill_cost_v", 0, 40, 87, 140),
            (108, "physicsenhance_p", 0, 30, 144, 271),
            (108, "colddamage_v", 2, 20, 212, 426),
            (108, "skill_cost_v", 0, 30, 34, 40),
            (111, "physicsdamage_v", 2, 20, 105, 200),
            (111, "colddamage_v", 2, 43, 597, 1214),
            (111, "skill_cost_v", 0, 65, 65, 65),
            (114, "addcoldmagic_v", 0, 60, 139, 227),
            (114, "addcolddamage_v", 0, 30, 106, 190),
            (114, "addphysicsmagic_v", 0, 30, 106, 190),
            (114, "coldenhance_p", 0, 8, 30, 55),
            (336, "physicsenhance_p", 0, 15, 69, 146),
            (336, "colddamage_v", 2, 50, 146, 276),
            (336, "skill_misslenum_v", 0, 1, 2, 5),
            (336, "skill_cost_v", 0, 40, 49, 60),
            (337, "physicsdamage_v", 2, 5, 66, 358),
            (337, "colddamage_v", 2, 15, 159, 581),
            (337, "skill_cost_v", 0, 45, 59, 75),
        ];
        for &(sid, key, comp, w1, w10, w20) in cases {
            let pick = |lv: i32| {
                let m = eval_map(sid, lv);
                let t = m.get(key).copied().unwrap_or((0, 0, 0));
                [t.0, t.1, t.2][comp]
            };
            let (g1, g10, g20) = (pick(1), pick(10), pick(20));
            report.record(
                format!("Bảng SHXT {sid} {key}[{comp}] (1/10/20)"),
                format!("{w1}/{w10}/{w20}"),
                format!("{g1}/{g10}/{g20}"),
                (g1, g10, g20) == (w1, w10, w20),
                String::new(),
            );
        }

        // 109 Tuyết Ảnh must NOT include 6.0's `allres_p`.
        let m109 = eval_map(109, 20);
        let has_allres = m109.contains_key("allres_p");
        report.record(
            "109 Tuyết Ảnh giữ SHXT (không có allres_p)",
            "allres_p=false",
            format!("allres_p={has_allres}"),
            !has_allres,
            String::new(),
        );

        // 2. Passives 95, 97, 114 applied in real damage calculation.
        let eval_with = |sid: u16, passives: &[(u16, i32)], weapon: Option<i32>| {
            let d = tables.skill_def(sid).expect("skill def");
            let learned: Vec<PlayerSkill> = passives
                .iter()
                .map(|&(id, level)| PlayerSkill { id, level, exp: 0 })
                .collect();
            crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
                &root,
                Some(tables),
                &learned,
                Some(d),
                sid,
                100,
                10,
                0,
                weapon,
                42,
            )
        };

        // 95 Lv.20: blade (+215% phys), unarmed (`Some(-1)`) skips addphysicsdamage_p, deadly +35% in both.
        let base_99_blade = eval_with(99, &[], Some(1));
        let with_95_blade = eval_with(99, &[(95, 20)], Some(1));
        let base_99_none = eval_with(99, &[], Some(-1));
        let with_95_none = eval_with(99, &[(95, 20)], Some(-1));
        let ok_95 = with_95_blade.phys_dmg > base_99_blade.phys_dmg
            && with_95_none.phys_dmg == base_99_none.phys_dmg
            && with_95_blade.deadly_pct - base_99_blade.deadly_pct == 35
            && with_95_none.deadly_pct - base_99_none.deadly_pct == 35;
        report.record(
            "Bị động 95 Lv.20: tăng phys khi cầm đao, deadly +35% mọi vũ khí",
            "blade phys↑, unarmed phys=, deadly +35%",
            format!(
                "blade phys {}->{}, unarmed phys {}->{}, deadly +{} / +{}",
                base_99_blade.phys_dmg,
                with_95_blade.phys_dmg,
                base_99_none.phys_dmg,
                with_95_none.phys_dmg,
                with_95_blade.deadly_pct - base_99_blade.deadly_pct,
                with_95_none.deadly_pct - base_99_none.deadly_pct,
            ),
            ok_95,
            String::new(),
        );

        // 97 Lv.20: inner cold +215 on inner 113, NOT on outer 99.
        let base_113 = eval_with(113, &[], None);
        let with_97_113 = eval_with(113, &[(97, 20)], None);
        let with_97_99 = eval_with(99, &[(97, 20)], Some(1));
        let ok_97 = with_97_113.elem_channels[1] - base_113.elem_channels[1] == 215
            && with_97_99.elem_channels[1] == base_99_blade.elem_channels[1];
        report.record(
            "Bị động 97 Lv.20: cộng băng nội +215 cho 113, không cộng 99",
            "113 cold +215, 99 cold +0",
            format!(
                "113 cold +{}, 99 cold +{}",
                with_97_113.elem_channels[1] - base_113.elem_channels[1],
                with_97_99.elem_channels[1] - base_99_blade.elem_channels[1],
            ),
            ok_97,
            String::new(),
        );

        // 114 Lv.20: inner cold +227 on 113, addphysicsmagic_v +190 ONLY on 111/337 (NOT 113),
        // outer cold +190 on 99, coldenhance_p +55 extends slow_frames.
        let base_111 = eval_with(111, &[], None);
        let base_337 = eval_with(337, &[], None);
        let with_114_113 = eval_with(113, &[(114, 20)], None);
        let with_114_111 = eval_with(111, &[(114, 20)], None);
        let with_114_337 = eval_with(337, &[(114, 20)], None);
        let with_114_99 = eval_with(99, &[(114, 20)], Some(1));
        let ok_114 = with_114_113.elem_channels[1] - base_113.elem_channels[1] == 227
            && with_114_113.elem_channels[0] - base_113.elem_channels[0] == 0
            && with_114_111.elem_channels[0] - base_111.elem_channels[0] == 190
            && with_114_337.elem_channels[0] - base_337.elem_channels[0] == 190
            && with_114_99.elem_channels[1] - base_99_blade.elem_channels[1] == 190
            && with_114_113.slow_frames - base_113.slow_frames == 55;
        report.record(
            "Bị động 114 Lv.20: băng nội/ngoại, chặn addphysicsmagic_v trên 113, slow +55",
            "113 cold+227 phys+0 slow+55; 111/337 phys+190; 99 cold+190",
            format!(
                "113 cold+{} phys+{} slow+{}; 111 phys+{}; 337 phys+{}; 99 cold+{}",
                with_114_113.elem_channels[1] - base_113.elem_channels[1],
                with_114_113.elem_channels[0] - base_113.elem_channels[0],
                with_114_113.slow_frames - base_113.slow_frames,
                with_114_111.elem_channels[0] - base_111.elem_channels[0],
                with_114_337.elem_channels[0] - base_337.elem_channels[0],
                with_114_99.elem_channels[1] - base_99_blade.elem_channels[1],
            ),
            ok_114,
            String::new(),
        );

        // 3. DmgInterval / LifeTime table check for 102 and 382.
        let s102 = tables.skill_def(102).unwrap();
        let s382 = tables.skill_def(382).unwrap();
        let ok_tbl = (s102.missle_life_time, s102.missle_dmg_interval) == (16, 4)
            && (s382.missle_life_time, s382.missle_dmg_interval) == (22, 13);
        report.record(
            "Bảng missles.txt cho 102 & 382 (LifeTime, DmgInterval)",
            "102=(16,4), 382=(22,13)",
            format!(
                "102=({},{}), 382=({},{})",
                s102.missle_life_time,
                s102.missle_dmg_interval,
                s382.missle_life_time,
                s382.missle_dmg_interval
            ),
            ok_tbl,
            String::new(),
        );
    }

    // 4. Buff 109 Tuyết Ảnh at Lv 1 / 10 / 20: mana, attack/cast speed, run_speed, no all_res.
    sc.spawn_player(PlayerCfg {
        faction: "翠烟门",
        series: 2,
        camp: 1,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        weapon_particular: Some(1),
        skills: vec![(109, 1), (102, 20), (336, 20)],
        ..PlayerCfg::new("cy131", "ThuyYen131")
    });
    let (base_rs, base_as, base_cs) = {
        let accounts = sc.world.accounts.lock().unwrap();
        let stats = &accounts["cy131"].role.as_ref().unwrap().stats;
        let eb = stats.compute_equip_bonuses();
        (stats.run_speed, eb.attack_speed, eb.cast_speed)
    };
    for (lv, cost, speed_v, run_p) in [(1, 40, 12, 17), (10, 87, 37, 35), (20, 140, 65, 55)] {
        sc.with_role_mut("cy131", |r| {
            r.stats.skills.retain(|s| s.id != 109);
            r.stats.learn_magic(109, lv);
            r.stats.skill_states.clear();
            r.stats.aura_bonuses.clear();
            r.stats.mana = 10_000;
            r.stats.recalc_equip_bonuses(&sc.world.player_tables);
            r.reset_action_timers();
        });
        let out = sc.exec("cy131", "cast 109");
        let (mana_spent, atk_delta, cast_delta, run_spd, all_res) = {
            let accounts = sc.world.accounts.lock().unwrap();
            let stats = &accounts["cy131"].role.as_ref().unwrap().stats;
            let eb = stats.compute_equip_bonuses();
            let all_res: i32 = stats.aura_bonuses.iter().map(|(_, b)| b.all_res_p).sum();
            (
                10_000 - stats.mana,
                eb.attack_speed - base_as,
                eb.cast_speed - base_cs,
                stats.run_speed,
                all_res,
            )
        };
        let ok = !out.contains("fail ")
            && mana_spent == cost
            && atk_delta == speed_v
            && cast_delta == speed_v
            && run_spd > base_rs
            && all_res == 0;
        report.record(
            format!("Buff 109 Tuyết Ảnh Lv.{lv}"),
            format!("mp-{cost}, +as={speed_v}, +cs={speed_v}, rs>{base_rs} (+{run_p}%), allres=0"),
            format!("mp-{mana_spent}, +as={atk_delta}, +cs={cast_delta}, rs={run_spd}, allres={all_res}"),
            ok,
            out,
        );
    }

    // 5. Runtime DmgInterval verification for 102 (interval=4) and 336->382 (interval=13).
    let dummy_id = sc.spawn_dummy(DummyCfg::new(13101, 1064, 1000, 200_000));
    sc.clear_combat_queues();
    sc.with_role_mut("cy131", |r| {
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_102 = sc.exec("cy131", "cast 102 1064 1000");
    let mut prev_hp = sc.dummy_hp(dummy_id);
    let mut hit_ticks_102 = Vec::new();
    for t in 1..=30u64 {
        sc.tick(1);
        let cur = sc.dummy_hp(dummy_id);
        if cur < prev_hp {
            hit_ticks_102.push(t);
            prev_hp = cur;
        }
    }
    let gaps_102_ok = !hit_ticks_102.is_empty()
        && hit_ticks_102.windows(2).all(|w| w[1] - w[0] >= 4);
    report.record(
        "Nhịp DmgInterval của 102 Phong Quyển Tàn Tuyết (>=4 khung)",
        "có trúng và khoảng cách giữa các nhịp >= 4",
        format!("hit_ticks={hit_ticks_102:?}"),
        !out_102.contains("fail ") && gaps_102_ok,
        out_102,
    );

    let rx = {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let sid = sc.world.accounts.lock().unwrap()["cy131"].active_session.unwrap();
        sc.world.push_txs.lock().unwrap().insert(sid, tx);
        rx
    };
    sc.clear_combat_queues();
    while rx.try_recv().is_ok() {}
    sc.with_role_mut("cy131", |r| {
        r.stats.mana = 10_000;
        r.reset_action_timers();
    });
    let out_336 = sc.exec("cy131", "cast 336 1064 1000");
    let mut spawned_382 = false;
    let mut hit_ticks_after_382 = Vec::new();
    let mut prev_hp = sc.dummy_hp(dummy_id);
    for t in 1..=60u64 {
        sc.tick(1);
        while let Ok(l) = rx.try_recv() {
            if l.starts_with("mnew ") && l.contains(" 382 ") {
                spawned_382 = true;
            }
        }
        let cur = sc.dummy_hp(dummy_id);
        if cur < prev_hp {
            hit_ticks_after_382.push(t);
            prev_hp = cur;
        }
    }
    report.record(
        "336 Lv.20 gọi 382 (DmgInterval=13) gây sát thương",
        "spawned_382=true và dummy mất HP",
        format!("spawned_382={spawned_382}, hit_ticks={hit_ticks_after_382:?}"),
        !out_336.contains("fail ") && spawned_382 && !hit_ticks_after_382.is_empty(),
        out_336,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_high_22_cuiyan_102_no_addcoldmagic_780() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "HIGH-22 (#780): addcoldmagic_v chỉ cộng khi kỹ năng có colddamage_v > 0 (102 Thúy Yên)",
    );

    let root = sc.world.root.lock().unwrap();
    let tables = &sc.world.player_tables;
    let passives_97 = [
        PlayerSkill { id: 97, level: 20, exp: 0 }, // Thúy Yên Song Đao (chỉ có addcoldmagic_v)
    ];
    let passives = [
        PlayerSkill { id: 97, level: 20, exp: 0 },  // Thúy Yên Song Đao
        PlayerSkill { id: 114, level: 20, exp: 0 }, // Băng Cốt Tuyết Tâm (có thêm addphysicsmagic_v)
    ];
    let s102 = tables.skill_def(102).expect("skill 102");
    let s108 = tables.skill_def(108).expect("skill 108");

    let ev102_base = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
        &*root, Some(tables), &[], Some(s102), 102, 100, 10, 0, Some(1), 42,
    );
    let ev102_97 = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
        &*root, Some(tables), &passives_97, Some(s102), 102, 100, 10, 0, Some(1), 42,
    );
    let ev102_pass = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
        &*root, Some(tables), &passives, Some(s102), 102, 100, 10, 0, Some(1), 42,
    );
    report.record(
        "102 Phong Quyển Tàn Tuyết không cộng addcoldmagic_v từ bị động 97/114",
        format!("97: cold=0 elem={}, 97+114: cold=0", ev102_base.elem_dmg),
        format!(
            "97: cold={} elem={}, 97+114: cold={} phys={} elem={}",
            ev102_97.elem_channels[1],
            ev102_97.elem_dmg,
            ev102_pass.elem_channels[1],
            ev102_pass.elem_channels[0],
            ev102_pass.elem_dmg
        ),
        ev102_97.elem_channels[1] == 0
            && ev102_97.elem_dmg == ev102_base.elem_dmg
            && ev102_pass.elem_channels[1] == 0,
        String::new(),
    );

    let ev108_base = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
        &*root, Some(tables), &[], Some(s108), 108, 100, 10, 0, Some(1), 42,
    );
    let ev108_pass = crate::player::SkillDef::evaluate_skill_damage_with_passives_and_weapon(
        &*root, Some(tables), &passives, Some(s108), 108, 100, 10, 0, Some(1), 42,
    );
    let cold_gain = ev108_pass.elem_channels[1] - ev108_base.elem_channels[1];
    report.record(
        "108 Mục Dã Lưu Tinh (có colddamage_v > 0) vẫn nhận addcoldmagic_v từ 97/114",
        "> 0",
        format!("cold_gain=+{cold_gain}"),
        cold_gain > 0,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
