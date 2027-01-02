use super::*;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tangmen_shxt_skills_325() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Đường Môn: tăng tiến sát thương/mana và không lọt skill 120 (#325)");
    let root = sc.world.root.lock().unwrap();

    // 1. No post-SHXT skill 710 in sect_skill_list("tangmen").
    let list = crate::player::sect_skill_list("tangmen");
    report.record(
        "Danh sách Đường Môn không chứa skill 120 (710)",
        "false",
        format!("{}", list.contains(&710)),
        !list.contains(&710),
        String::new(),
    );

    // 2. Monotonic damage & positive mana cost for core attack skills at lv 1/10/20.
    for sid in [45u16, 47, 50, 54, 58, 249, 302, 339, 341, 342] {
        let sdef = sc.world.player_tables.skill_def(sid).expect("tangmen skill");
        let eval_at = |lv: i32| {
            let d = crate::player::SkillDef::evaluate_skill_damage(&root, Some(sdef), sid, 100, lv, 1);
            d.phys_dmg + d.elem_dmg
        };
        let (d1, d10, d20) = (eval_at(1), eval_at(10), eval_at(20));
        let (m1, m10, m20) = (
            sdef.mana_cost_at_level(&root, 1),
            sdef.mana_cost_at_level(&root, 10),
            sdef.mana_cost_at_level(&root, 20),
        );
        let ok = d1 <= d10 && d10 <= d20 && d20 > 0 && m1 > 0 && m1 <= m10 && m10 <= m20;
        report.record(
            format!("Tăng tiến cấp 1/10/20 skill {sid}"),
            "dmg/mana không giảm và > 0",
            format!("dmg={d1}/{d10}/{d20}, mana={m1}/{m10}/{m20}"),
            ok,
            String::new(),
        );
    }

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_pvp_tangmen_341_rollback_hits_player_both_ways() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Đường Môn 341 Tán Hoa Tiêu (MOVE_ROLL_BACK) trúng người chơi cả chiều đi lẫn chiều về",
    );

    sc.spawn_player(PlayerCfg {
        faction: "唐门",
        series: 1,
        camp: 1,
        pk_mode: 2,
        fight_state: 1,
        level: 80,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(341, 20)],
        ..PlayerCfg::new("tm341", "DuongMon341")
    });
    // Cầm phi tiêu (detail=1, particular=0 -> weapon_code=100, EqtLimit=100).
    sc.with_role_mut("tm341", |r| {
        r.stats.equipped[2] = Some(crate::item::ItemInstance {
            uid: 341_001,
            detail: 1,
            particular: 0,
            min_dmg: 60,
            max_dmg: 90,
            ..Default::default()
        });
    });
    sc.spawn_player(PlayerCfg {
        faction: "天忍教",
        series: 3,
        camp: 2,
        pk_mode: 2,
        fight_state: 1,
        level: 80,
        x: 1180,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        ..PlayerCfg::new("victim341", "MucTieu341")
    });
    sc.with_role_mut("victim341", |r| {
        r.stats.life_max = 10_000;
        r.stats.life = 10_000;
    });

    let out = sc.exec("tm341", "cast 341 1180 1000");
    let mut hp_prev = sc.role_snapshot("victim341").0;
    let mut hit_count = 0usize;
    let mut rolled_back_seen = false;
    let mut hit_after_rollback = false;
    for _ in 0..45 {
        sc.tick(1);
        let any_rb = sc
            .world
            .missiles
            .lock()
            .unwrap()
            .iter()
            .any(|m| m.skill_id == 341 && m.rolled_back);
        if any_rb {
            rolled_back_seen = true;
        }
        let hp_now = sc.role_snapshot("victim341").0;
        if hp_now < hp_prev {
            hit_count += 1;
            if rolled_back_seen {
                hit_after_rollback = true;
            }
            hp_prev = hp_now;
        }
    }
    report.record(
        "341 Tán Hoa Tiêu quay đầu và trúng người chơi cả chiều đi lẫn chiều về",
        "rolled_back=true, hit_count>=2, hit_after_rollback=true",
        format!("rolled_back={rolled_back_seen}, hit_count={hit_count}, hit_after_rollback={hit_after_rollback}, hp_end={hp_prev}"),
        !out.contains("fail ") && rolled_back_seen && hit_count >= 2 && hit_after_rollback,
        out,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_high_22_tangmen_351_multi_elem_inner_780() {
    use jx_item::MagicLine;

    let Some(sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "HIGH-22 (#780): Đồ sát thương nội công đa kênh & light_enh cho 351/352 Loạn Hoàn Kích",
    );

    let tables = &sc.world.player_tables;
    let mut st = CharacterStats::new_wood(tables);
    st.equipped[2] = Some(ItemInstance {
        uid: 78022,
        name: "Đồ nội công test HIGH-22".into(),
        detail: 1,
        particular: 0,
        durability: 50,
        max_durability: 50,
        // Place all 5 lines in always-active slots via separate items so hidden-slot ngũ hành doesn't mask them.
        magic: vec![
            MagicLine { attr_id: 168, val: 11, param3: 0 }, // in_phys_dmg
            MagicLine { attr_id: 0, val: 0, param3: 0 },
            MagicLine { attr_id: 169, val: 13, param3: 0 }, // in_cold_dmg
            MagicLine { attr_id: 0, val: 0, param3: 0 },
            MagicLine { attr_id: 170, val: 17, param3: 0 }, // in_fire_dmg
        ],
        ..Default::default()
    });
    st.equipped[3] = Some(ItemInstance {
        uid: 78023,
        name: "Nhẫn nội công test HIGH-22".into(),
        detail: 3,
        particular: 0,
        durability: 50,
        max_durability: 50,
        magic: vec![
            MagicLine { attr_id: 171, val: 19, param3: 0 }, // in_light_dmg
            MagicLine { attr_id: 0, val: 0, param3: 0 },
            MagicLine { attr_id: 163, val: 100, param3: 0 }, // light_enhance_p
        ],
        ..Default::default()
    });
    st.recalc_equip_bonuses(tables);

    let mut ev = crate::player::EvaluatedSkillDamage {
        is_outer: false,
        elem: Some(crate::player::SkillElement::Poison), // multi-elem skill where poison dominates elem
        elem_dmg: 200,
        elem_channels: [50, 40, 30, 60, 20],
        fire_max: 30,
        light_gap: 25,
        ..Default::default()
    };
    st.snapshot_equip_elem_damage(&mut ev);
    let ok = ev.elem_channels[0] == 50 + 11
        && ev.elem_channels[1] == 40 + 13
        && ev.elem_channels[2] == 30 + 17
        && ev.elem_channels[3] == 60 + 25 + 19
        && ev.elem_dmg == 200 + 11 + 13 + 17 + 19 + 25;
    report.record(
        "Kỹ năng nội công đa kênh (elem=Poison) nhận đủ in_phys/in_cold/in_fire/in_light và light_enh",
        "ch=[61, 53, 47, 104, 20], sum=285",
        format!("ch={:?}, sum={}", ev.elem_channels, ev.elem_dmg),
        ok,
        String::new(),
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
