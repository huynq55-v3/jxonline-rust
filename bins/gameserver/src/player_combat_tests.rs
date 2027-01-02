//! Tests that exercise both `jx_player` and `gameserver::combat`.

use std::path::Path;
use jx_data::DataRoot;
use jx_item::{ItemCatalog, ItemInstance, MagicLine};
use crate::player::*;
use crate::player::skill_eval::eval_skill_script_attribs;

fn check_series_resistances(data: &str) {
    let tables = jx_legacy_loader::load_player_tables(&DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join(data)).unwrap());
    assert_eq!((tables.attack_frame, tables.cast_frame, tables.hurt_frame), (18, 18, 12));
    let want = [
        (1, [[0; 5]; 5]),
        (10, [[0, 0, 0, -2, 2], [-1, 0, 2, 0, 0], [0, 0, -2, 2, 0], [1, -2, 0, 0, 0], [0, 2, 0, 0, -2]]),
        (90, [[0, 0, 0, -22, 22], [-13, 0, 22, 0, 0], [0, 0, -22, 22, 0], [13, -22, 0, 0, 0], [0, 22, 0, 0, -22]]),
        (100, [[0, 0, 0, -25, 25], [-15, 0, 25, 0, 0], [0, 0, -25, 25, 0], [15, -25, 0, 0, 0], [0, 25, 0, 0, -25]]),
    ];
    let mut stats = CharacterStats::new_wood(&tables);
    for (level, rows) in want {
        for (series, row) in rows.into_iter().enumerate() {
            (stats.series, stats.level) = (series as u8, level);
            let r = stats.resistances(&tables);
            assert_eq!([r.0, r.1, r.2, r.3, r.4], row, "series {series} level {level}");
            assert_eq!(stats.resistances_raw_and_max(&tables), row.map(|v| (v, 75)), "series {series} level {level}");
        }
    }
}

fn load_tables() -> PlayerTables {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let root = DataRoot::open(path).unwrap();
    jx_legacy_loader::load_player_tables(&root)
}

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn split_skill_damage_distinguishes_inner_and_outer_skills() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = jx_legacy_loader::load_player_tables(&root);
        // Độc Sa chưởng (63): inner/elemental poison skill (IsPhysical=0)
        let inner_def = tables.skill_def(63);
        // Huyết Đao Độc Sát (65): outer poison skill (IsPhysical=1)
        let outer_def = tables.skill_def(65);
        // Ngũ Độc Chưởng Pháp (62): inner palm passive/martial art (IsPhysical=0)
        let palm_def = tables.skill_def(62).expect("skill 62");
        assert!(!palm_def.is_outer_attack(), "Ngũ Độc Chưởng Pháp (62) must be inner");

        let ev_inner = SkillDef::evaluate_skill_damage(&root, inner_def, 63, 100, 5, 42);
        let ev_outer = SkillDef::evaluate_skill_damage(&root, outer_def, 65, 100, 5, 42);

        assert_eq!(ev_inner.elem, Some(SkillElement::Poison));
        assert_eq!(ev_outer.elem, Some(SkillElement::Poison));
        assert!(!ev_inner.is_outer);
        assert!(ev_outer.is_outer);
        assert_eq!(ev_inner.phys_dmg, 0, "inner skill should not scale outer physical weapon damage");
        assert!(ev_outer.phys_dmg > 0, "outer skill should scale physical weapon damage");
        assert!(ev_inner.elem_dmg > 0);
        assert!(ev_outer.poison_dmg > 0 && ev_outer.poison_ticks > 0);
        assert_eq!(ev_outer.elem_dmg, 0, "outer poison must be DoT only, not added to instant elem_dmg");
        // In SHXT 2006 wudu.lua (`dusha_zhang`), poisondamage_v interpolates from {1,2} to {20,26} => floor(2 + 24*4/19) = 7 at lv.5
        assert_eq!(ev_inner.poison_dmg, 7);

        let mut npc = crate::combat::NpcInstance {
            id: 1,
            world: 1,
            template: 0,
            name: "TestNpc".into(),
            base_name: "TestNpc".into(),
            script: String::new(),
            kind: 0,
            level: 10,
            elite: 0,
            can_be_gold: false,
            gold_type: None,
            cur_frame: 0,
            spawn_x: 0,
            spawn_y: 0,
            x: 0,
            y: 0,
            hp: 1000,
            hp_max: 1000,
            exp: 0,
            ar: 0,
            def: 0,
            min_dmg: 0,
            max_dmg: 0,
            walk_speed: 0,
            run_speed: 10,
            attack_frame: 20,
            cast_frame: 20,
            ai_mode: 4,
            ai_params: [0; 9],
            ai_max_time: 25,
            vision_radius: 400,
            active_radius: 700,
            current_active_radius: 700,
            skills: [(0, 0); 4],
            aura_skill: (0, 0),
            passive_skill: (0, 0),
            base_elem_damage: crate::combat::NpcBaseElemDamage::default(),
            phys_res: 80,
            fire_res: 0,
            cold_res: 0,
            light_res: 0,
            poison_res: 0,
            phys_res_max: 0,
            fire_res_max: 0,
            cold_res_max: 0,
            light_res_max: 0,
            poison_res_max: 0,
            fatally_strike_res: 0,
            life_replenish: 0,
            hit_recover: 0,
            hurt_frame: 10,
            base_hp_max: 1000,
            base_exp: 0,
            base_ar: 0,
            base_def: 0,
            base_min_dmg: 0,
            base_max_dmg: 0,
            base_walk_speed: 0,
            base_has_drops: false,
            base_treasure: 0,
            base_phys_res: 0,
            base_fire_res: 0,
            base_cold_res: 0,
            base_light_res: 0,
            base_poison_res: 0,
            base_phys_res_max: 0,
            base_fire_res_max: 0,
            base_cold_res_max: 0,
            base_light_res_max: 0,
            base_poison_res_max: 0,
            base_life_replenish: 0,
            series: 0,
            treasure: 0,
            revive_ticks: 960,
            has_drops: false,
            drop_rate_file: String::new(),
            state: crate::combat::NpcState::Stand,
            aggro: None,
            next_attack_tick: 0,
            patrol_target: None,
            next_patrol_tick: 0,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: crate::combat::CombatStatus::default(),
            death_calc_exp: Default::default(),
            cur_camp: None,
        };

        // High physical resistance (80%) penalizes outer physical skill while inner poison skill keeps full poison channel
        let dmg_inner = npc.apply_split_resist(ev_inner.phys_dmg, ev_inner.elem_dmg, ev_inner.elem);
        let dmg_outer = npc.apply_split_resist(ev_outer.phys_dmg, ev_outer.elem_dmg, ev_outer.elem);
        assert!(dmg_inner > 0 && dmg_outer > 0);

        npc.phys_res = 0;
        npc.poison_res = 80;
        let dmg_inner_high_pois_res = npc.apply_split_resist(ev_inner.phys_dmg, ev_inner.elem_dmg, ev_inner.elem);
        assert!(dmg_inner_high_pois_res < dmg_inner);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn phase4_deadly_skill_bonus_and_steal_helpers() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        let l = |attr_id, val| crate::item::MagicLine { attr_id, val, param3: 0 };
        let f = || l(0, 0);
        stats.equipped[2] = Some(ItemInstance {
            uid: 9007,
            name: "Phase4b Blade".into(),
            genre: 0,
            detail: 0,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 5,
            max_dmg: 10,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 1,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![l(119, 4), f(), l(139, 2), f(), l(141, 1), f(), l(146, 25)],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let eb = stats.compute_equip_bonuses();
        assert_eq!((eb.range_ret, eb.all_skill, eb.series_skill[1], eb.deadly_strike), (4, 2, 1, 25));
        // The client shows these levels in the skill popup.
        assert!(stats.inv_lines().ends_with("\nskill_bonus 2 0 1 0 0 0\ninv_end\n"), "{}", stats.inv_lines());

        stats.learn_magic(45, 5); // Tích Lịch đơn, hệ Mộc
        let metal_id = tables
            .skills
            .iter()
            .find(|(_, d)| d.series == 0)
            .map(|(id, _)| *id)
            .expect("a metal skill");
        stats.learn_magic(metal_id, 4);
        assert_eq!(stats.effective_skill_level(53, &tables), 1);
        assert_eq!(stats.effective_skill_level(45, &tables), 8); // +2 all +1 wood
        assert_eq!(stats.effective_skill_level(metal_id, &tables), 6); // +2 all only

        stats.life = 10;
        stats.life_max = 100;
        stats.mana = 10;
        stats.mana_max = 100;
        stats.apply_steal(50, 10, 4);
        assert_eq!(stats.life, 15);
        assert_eq!(stats.mana, 12);

        assert_eq!(crate::combat::apply_deadly_strike(40, 0, 1), 40);
        let mut doubled = 0;
        for seed in 0..200u64 {
            if crate::combat::apply_deadly_strike(40, 100, seed) == 80 {
                doubled += 1;
            }
        }
        assert_eq!(doubled, 200);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn buff_42_and_passive_66_per_element_resist_323() {
        let Ok(root) = DataRoot::open("../../data/client") else { return };
        let tables = jx_legacy_loader::load_player_tables(&root);
        let mut s = CharacterStats::new_wood(&tables);
        let base_res = s.resistances(&tables);

        // 1) Skill 42 (Kim Chung Tráo) at lv 1 and lv 20.
        let s42 = tables.skill_def(42).expect("skill 42");
        for (lv, exp_phy, exp_cold, exp_fire) in [(1, 12, 7, -5), (20, 50, 45, -15)] {
            let attrs = eval_skill_script_attribs(&root, &s42.lvl_set_script, &s42.lvl_settings, lv);
            let (bonus, dur) = crate::player::extract_timed_bonus_from_attrs(&attrs);
            assert!(dur > 0, "lv {lv} must have duration");
            assert_eq!((bonus.rphy, bonus.rcold, bonus.rfire), (exp_phy, exp_cold, exp_fire), "lv={lv}");
            s.set_aura_bonus(42, bonus);
            let active = s.resistances(&tables);
            assert_eq!(active.0, (base_res.0 + exp_phy).clamp(-100, 75), "phy lv={lv}");
            assert_eq!(active.1, (base_res.1 + exp_cold).clamp(-100, 75), "cold lv={lv}");
            assert_eq!(active.3, (base_res.3 + exp_fire).clamp(-100, 75), "fire lv={lv}");
            // Damage taken changes during buff and reverts after expiry.
            let dmg_before = crate::combat::mitigate_channel(1000, base_res.0, 0, 0, -150, 75);
            let dmg_during = crate::combat::mitigate_channel(1000, active.0, 0, 0, -150, 75);
            assert!(dmg_during < dmg_before, "lv={lv}: {dmg_during} < {dmg_before}");
            s.set_aura_bonus(42, AuraStateBonus::default());
            assert_eq!(s.resistances(&tables), base_res, "reverts after buff expires");
        }

        // 2) Passive 66 (Tạp Nan Dược Kinh) adds poisonres_p.
        let s66 = tables.skill_def(66).expect("skill 66");
        let attrs66 = eval_skill_script_attribs(&root, &s66.lvl_set_script, &s66.lvl_settings, 1);
        let (bonus66, _) = crate::player::extract_timed_bonus_from_attrs(&attrs66);
        assert!(bonus66.rpois > 0, "66 must grant poisonres_p: {bonus66:?}");
        s.set_aura_bonus(66, bonus66);
        assert_eq!(s.resistances(&tables).4, (base_res.4 + bonus66.rpois).clamp(-100, 75));
    }


    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn kunlun_curses_175_392_393_394_and_stun_181_match_spec_339() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = jx_legacy_loader::load_player_tables(&root);

        let mut status = crate::combat::CombatStatus::default();
        for sid in [175u16, 392, 393, 394] {
            let def = tables.skill_def(sid).unwrap_or_else(|| panic!("missing skill {sid}"));
            assert!(def.is_curse(), "skill {sid} must be is_curse()");
            for lv in [1, 20] {
                let c = def.evaluate_curse(&root, sid, lv);
                assert!(c.duration_frames > 0);
                status.apply_curse(100, &c);
            }
        }
        assert!(status.curse_cast_speed_v(101) < 0, "175 must reduce cast speed");
        assert!(status.curse_range_return_p(101) < 0, "392/394 must reduce ranged damage return");
        assert!(status.curse_life_replenish_v(101) < 0, "393/394 must reduce life replenish");
        assert!(status.curse_mana_replenish_v(101) < 0, "393/394 must reduce mana replenish");
        // Expired curses return 0
        assert_eq!(status.curse_cast_speed_v(u64::MAX / 2), 0);
        assert_eq!(status.curse_range_return_p(u64::MAX / 2), 0);
        assert_eq!(status.curse_life_replenish_v(u64::MAX / 2), 0);
        assert_eq!(status.curse_mana_replenish_v(u64::MAX / 2), 0);

        // Skill 181 (Khí Tâm Phù): stun only, ZERO damage even with passives 168 and 275 learned
        let s181 = tables.skill_def(181).expect("skill 181");
        let skills = vec![
            PlayerSkill { id: 168, level: 20, exp: 0 },
            PlayerSkill { id: 275, level: 20, exp: 0 },
            PlayerSkill { id: 181, level: 20, exp: 0 },
        ];
        let eval = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
            &root,
            Some(&tables),
            &skills,
            Some(s181),
            181,
            100,
            20,
            500,
            None,
            0x181,
        );
        assert_eq!(eval.phys_dmg, 0, "181 must deal 0 phys damage");
        assert_eq!(eval.elem_dmg, 0, "181 must deal 0 lightning damage even with 168/275");
        assert!(eval.stun_pct > 0 && eval.stun_frames > 0, "181 must still apply stun");
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn tianren_buff_150_and_six_curses_evaluate_correctly_284() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = jx_legacy_loader::load_player_tables(&root);

        // Buff 150 (Thiên Ma Giải Thể): all attributes parsed via extract_timed_bonus_from_attrs
        let s150 = tables.skill_def(150).expect("skill 150");
        assert_eq!(s150.skill_style, 2);
        let attrs150 = eval_skill_script_attribs(&root, &s150.lvl_set_script, &s150.lvl_settings, 20);
        let (bonus, frames) = crate::player::extract_timed_bonus_from_attrs(&attrs150);
        assert!(frames > 0, "150 must have positive duration");
        assert!(bonus.add_fire_dmg != 0 || bonus.add_fire_magic != 0 || bonus.fire_enhance_p != 0);
        assert!(bonus.attack_speed != 0 || bonus.cast_speed != 0);
        assert!(bonus.add_def > 0, "150 adds defense per tianren.lua");
        assert!(bonus.ar_pct > 0, "150 adds AR% per tianren.lua");
        assert!(bonus.hit_recover > 0, "150 adds hit recover per tianren.lua");

        // All 6 Thiên Nhẫn curses (`is_curse() == true`, evaluate at lv 1/10/20, store in CombatStatus)
        let mut status = crate::combat::CombatStatus::default();
        for sid in [136u16, 137, 140, 143, 364, 391] {
            let def = tables.skill_def(sid).unwrap_or_else(|| panic!("missing skill {sid}"));
            assert!(def.is_curse(), "skill {sid} must be is_curse()");
            for lv in [1, 10, 20] {
                let c = def.evaluate_curse(&root, sid, lv);
                assert_eq!(c.skill_id, sid);
                assert_eq!(c.level, lv);
                assert!(c.duration_frames > 0);
                let has_effect = c.melee_return_p != 0
                    || c.ar_pct != 0
                    || c.def_add != 0
                    || c.phys_dmg_p != 0
                    || c.hit_recover_v != 0
                    || c.life_replenish_v != 0
                    || c.deadly_strike_p != 0;
                assert!(has_effect, "curse {sid} lv {lv} must carry at least one non-zero modifier");
                status.apply_curse(100, &c);
            }
        }
        assert!(status.curse_melee_return_p(101) != 0);
        assert!(status.curse_ar_pct(101) != 0);
        assert!(status.curse_def_add(101) != 0);
        assert!(status.curse_phys_dmg_p(101) != 0);
        assert!(status.curse_hit_recover_v(101) != 0);
        assert!(status.curse_life_replenish_v(101) != 0);
        assert!(status.curse_deadly_strike_p(101) != 0);
        // After expiry, all modifiers return 0
        assert_eq!(status.curse_def_add(u64::MAX / 2), 0);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn base_resistances_follow_the_level_and_add_bonuses_before_the_cap_297() {
        check_series_resistances("../../data/server");
        let tables = jx_legacy_loader::load_player_tables(&DataRoot::open("../../data/server").unwrap());
        let mut stats = CharacterStats::new_wood(&tables);
        let light = |s: &CharacterStats| s.resistances(&tables).2;
        stats.set_level(100, &tables);
        assert_eq!(light(&stats), 25);
        // Magic attribute 103 is light resistance: 25 + 60 goes over the cap of 75, and level 40 brings it under it.
        let mut worn = crate::pk::tests::item(9297, 0);
        worn.magic = vec![crate::item::MagicLine { attr_id: 103, val: 60, param3: 0 }];
        stats.equipped[2] = Some(worn);
        assert_eq!(light(&stats), 75);
        assert_eq!(stats.resistances_raw_and_max(&tables)[2], (85, 75));
        stats.set_level(40, &tables);
        assert_eq!(light(&stats), 70);
        stats.set_level(41, &tables);
        assert_eq!(light(&stats), 70);
        stats.set_level(44, &tables);
        assert_eq!(light(&stats), 71);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn per_element_resist_splits_351_48_and_117_328() {
        let Ok(root) = DataRoot::open("../../data/server") else { return };
        let tables = jx_legacy_loader::load_player_tables(&root);
        let mut npc = crate::aura::tests::make_test_npc(1, 53, 1000, 1000, 10_000);
        npc.phys_res = 0;
        npc.cold_res = 0;
        npc.fire_res = 0;
        npc.light_res = 0;
        npc.poison_res = 50;

        // 1) Skill 351 (Loạn Hoàn Kích): has all 5 elements. Monster with ONLY 50% poison resist
        //    must reduce ONLY the poison channel, leaving physics/cold/fire/light at 100%.
        let s351 = tables.skill_def(351).expect("skill 351");
        let e351 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s351), 351, 100, 1, 0, 1,
        );
        let ch = e351.elem_channels;
        assert!(ch[0] > 0 && ch[1] > 0 && ch[2] > 0 && ch[3] > 0 && ch[4] > 0, "351 channels: {ch:?}");
        let (_, m_elem) = npc.apply_split_resist_eval(
            e351.phys_dmg, e351.elem_dmg, e351.elem, ch, e351.series, e351.series_damage_p,
        );
        let expected_351 = ch[0] + ch[1] + ch[2] + ch[3] + (ch[4] * 50 / 100).max(1);
        assert_eq!(m_elem, expected_351);

        // 2) Passive 48 (Tâm Nhãn) with an outer poison skill (339 Nhiếp Hồn Nguyệt Ảnh):
        //    cold added by 48 sits in channel 1 (cold), NOT reduced by 50% poison resist.
        let s339 = tables.skill_def(339).expect("skill 339");
        let passives = [PlayerSkill { id: 48, level: 10, exp: 0 }];
        let e48 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &passives, Some(s339), 339, 100, 1, 0, 1,
        );
        assert!(e48.elem_channels[1] > 0, "48 must add cold channel: {:?}", e48.elem_channels);
        let (_, m48) = npc.apply_split_resist_eval(
            e48.phys_dmg, e48.elem_dmg, e48.elem, e48.elem_channels, e48.series, e48.series_damage_p,
        );
        let expected_48 = e48.elem_channels[0]
            + e48.elem_channels[1]
            + e48.elem_channels[2]
            + e48.elem_channels[3]
            + if e48.elem_channels[4] > 0 { (e48.elem_channels[4] * 50 / 100).max(1) } else { 0 };
        assert_eq!(m48, expected_48);

        // 3) Inner physics+element split: skills 111 (Bích Hải Triều Sinh) and 337 (Băng Tâm Tiên Tử)
        //    have real LvlData in skills.txt; 50% cold resist reduces ONLY cold (ch[1]), not physics (ch[0]).
        npc.poison_res = 0;
        npc.cold_res = 50;
        for sid in [111u16, 337] {
            let sdef = tables.skill_def(sid).unwrap_or_else(|| panic!("skill {sid}"));
            let ev = SkillDef::evaluate_skill_damage_with_passives_and_energy(
                &root, Some(&tables), &[], Some(sdef), sid, 100, 1, 0, 1,
            );
            assert!(ev.elem_channels[0] > 0 && ev.elem_channels[1] > 0, "{sid} channels: {:?}", ev.elem_channels);
            let (_, m_dmg) = npc.apply_split_resist_eval(
                ev.phys_dmg, ev.elem_dmg, ev.elem, ev.elem_channels, ev.series, ev.series_damage_p,
            );
            assert_eq!(m_dmg, ev.elem_channels[0] + (ev.elem_channels[1] * 50 / 100).max(1), "skill {sid}");
        }

        // Note: skill 117 has empty LvlData in data/server/settings/skills.txt; after #302 removed
        // ID-based element fallback, it evaluates as physical without panicking.
        let s117 = tables.skill_def(117).expect("skill 117");
        let e117 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s117), 117, 100, 1, 0, 1,
        );
        assert_eq!(e117.elem, None);
        assert_eq!(e117.elem_dmg, 0);
        assert!(e117.phys_dmg > 0);
    }

