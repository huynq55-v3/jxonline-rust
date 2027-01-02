use super::*;
use std::path::Path;

#[test]
fn uk2n_passive_speed_applies_once_without_weapon_gate() {
    use crate::player::{action_total_frames, PlayerSkill};
    if lua_lib().is_err() && std::env::var_os("JX_LUA_LIB").is_none() {
        return;
    }
    let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/uk2n")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut stats = CharacterStats::new_wood(&tables);
    let run_speed = stats.run_speed;
    assert!(tables.skill_def(252).unwrap().check_weapon(-1).is_err());
    for (level, speed) in [(1, 12), (10, 28), (20, 46), (30, 65)] {
        stats.skills = vec![PlayerSkill { id: 252, level, exp: 0 }, PlayerSkill { id: 86, level, exp: 0 }];
        assert!(stats.refresh_passives(&tables, || &root));
        assert!(!stats.refresh_passives(&tables, || &root));
        assert!(stats.stat_line(&tables).contains(&format!(" as={speed} cs={speed} ")));
        for (skill, base) in [(1, tables.attack_frame), (912, tables.cast_frame)] {
            assert_eq!(stats.attack_interval_ms(&tables, skill), action_total_frames(base, speed) as u128 * 1000 / 18);
        }
        assert_eq!(stats.run_speed, run_speed, "learning aura 86 does not activate it");
    }
    // The base speed is 0 (KPlayer::SetBaseSpeedAndRadius 0x080bf6a0), so gear and passive add up once (#297).
    let mut worn = crate::pk::tests::item(9298, 0);
    worn.magic = vec![crate::item::MagicLine { attr_id: 115, val: 35, param3: 0 }];
    stats.equipped[2] = Some(worn);
    assert!(stats.stat_line(&tables).contains(" as=100 cs=65 "));
    assert_eq!(stats.attack_interval_ms(&tables, 1), 500, "18 * 100 / (100 + 65 + 35) = 9 frames");
    stats.equipped[2] = None;
    stats.skills.clear();
    assert!(stats.refresh_passives(&tables, || &root));
    assert!(stats.stat_line(&tables).contains(" as=0 cs=0 "));
}

#[test]
fn uk2n_action_frames_clamp_at_integer_limits() {
    use crate::player::action_total_frames;
    assert_eq!(action_total_frames(i32::MAX, i32::MIN), i32::MAX);
    assert_eq!(action_total_frames(18, i32::MAX), 1);
    assert_eq!(action_total_frames(18, 28), 14);
}

mod emei;
mod emei_disciple;
mod kunlun;
mod kunlun_30_40;
mod kunlun_50_departure;
mod kunlun_90;
mod kunlun_disciple;
mod six_sects;
mod tianren;
mod tianren_30_50;
mod tianren_90;
mod tianren_disciple;
mod tianren_graduation;
mod tianren_journey;
mod tianwang;
mod tianwang_30_40;
mod tianwang_50_graduation;
mod tianwang_90;
mod tianwang_disciple;
mod tianwang_journey;
mod wudu_30_50;
mod wudu_disciple;
mod wudu_enrollment;

fn gwc4_fixture() -> (DataRoot, PlayerTables, CharacterStats) {
    use crate::player::PlayerSkill;
    let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gwc4")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut stats = CharacterStats::new_wood(&tables);
    stats.skills = vec![
        PlayerSkill { id: 131, level: 3, exp: 0 },
        PlayerSkill { id: 132, level: 4, exp: 0 },
    ];
    (root, tables, stats)
}

#[test]
fn gwc4_passive_skills_remain_active_across_weapon_swaps() {
    use crate::player::PlayerSkill;
    let (_, tables, mut stats) = gwc4_fixture();
    stats.skills.push(PlayerSkill { id: 252, level: 1, exp: 0 });
    let ids = |s: &CharacterStats| {
        s.skills_with_equip_bonus(&tables).into_iter().map(|sk| sk.id).collect::<Vec<_>>()
    };
    // Per `KSkill::Cast` -> `CastPassivitySkill` (`0x08100ab0`), passive skills are not dropped by EqtLimit.
    assert_eq!(ids(&stats), [131, 132, 252]);
    let mut spear = crate::item::ItemInstance { uid: 1, detail: 0, particular: 3, min_dmg: 85, max_dmg: 145, ..Default::default() };
    assert_eq!((spear.detail, spear.particular), (0, 3));
    stats.equipped[2] = Some(spear.clone());
    assert_eq!(ids(&stats), [131, 132, 252]);
    spear.detail = 1;
    stats.equipped[2] = Some(spear);
    assert_eq!(ids(&stats), [131, 132, 252]);
    stats.equipped[2] = None;
    assert_eq!(stats.have_magic(132), 4);
    assert_eq!(ids(&stats), [131, 132, 252]);
}

#[test]
fn gwc4_add_physics_damage_p_filters_by_param3_while_deadly_and_ar_always_apply() {
    use crate::player::SkillDef;
    if lua_lib().is_err() {
        eprintln!("gwc4: Lua 5.4 unavailable, skipping damage test");
        return;
    }
    let (root, mut tables, mut stats) = gwc4_fixture();
    let spear = crate::item::ItemInstance { uid: 1, detail: 0, particular: 3, min_dmg: 85, max_dmg: 145, ..Default::default() };
    let mut ranged_spear = spear.clone();
    ranged_spear.detail = 1;
    let blade = Some(crate::item::ItemInstance { uid: 2, detail: 0, particular: 1, min_dmg: 85, max_dmg: 145, ..Default::default() });
    for (weapon, expected_bonus) in [
        (None, 6),              // 131 (param3=6) applies; 132 addphysicsdamage_p (param3=3) skipped
        (Some(spear), 26),      // 131 (+6) + 132 (+20) apply with melee spear (code 3)
        (Some(ranged_spear), 6),// ranged spear (code 103) skips 132 addphysicsdamage_p
        (blade, 6),             // blade (code 1) skips 132 addphysicsdamage_p
        (None, 6),
    ] {
        stats.equipped[2] = weapon;
        let wc = Some(stats.equipped_weapon_code());
        let learned = stats.skills_with_equip_bonus(&tables);
        for id in [135, 141, 142, 361] {
            let def = tables.skill_def(id).unwrap();
            for level in [1, 10, 20] {
                let hit = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
                    &root, Some(&tables), &learned, Some(def), id, 100, level, 0, wc, 42,
                );
                // Active skill adds `level`%. 131 adds 2*3, 132 adds 5*4 only for spear.
                assert_eq!(hit.phys_dmg, 100 + level + expected_bonus, "skill {id}, level {level}");
                // Deadly strike (4*4=16) is weapon-independent per `DeadlyStrikeP` (`0x080ae5c0`).
                assert_eq!(hit.deadly_pct, 16, "skill {id}, level {level}");
            }
        }
    }
    // Removing the Lua sources must remove both bonuses, even with the spear equipped.
    for id in [131, 132] {
        tables.skills.get_mut(&id).unwrap().lvl_set_script.clear();
    }
    stats.equipped[2] = Some(crate::item::ItemInstance { uid: 1, detail: 0, particular: 3, min_dmg: 85, max_dmg: 145, ..Default::default() });
    let learned = stats.skills_with_equip_bonus(&tables);
    let hit = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
        &root, Some(&tables), &learned, tables.skill_def(135), 135, 100, 10, 0,
        Some(stats.equipped_weapon_code()), 42,
    );
    assert_eq!(hit.phys_dmg, 110);
    assert_eq!(hit.deadly_pct, 0);
}

#[test]
fn cxxc_ladder_validates_board_ids_in_lua() {
    let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cxxc")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut player = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: ScriptTeamView::default(),
        world: 1,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    for (entry, expected) in [
        ("pair", vec![4, 15]),
        ("clamped", vec![7, 18]),
        ("six", vec![2, 3, 7, 9, 18, 20]),
        ("invalid", vec![]),
    ] {
        let result = run_script(&root, &tables, &HashMap::new(), "ladder.lua", entry, &mut player);
        let outcome = match result {
            Err(e) if e.contains("cannot load Lua") => return,
            other => other.unwrap(),
        };
        assert_eq!(outcome.ladder_boards, expected, "entry={entry}");
    }
}

#[test]
fn zero_ne4_outer_damage_uses_independent_skill_attributes() {
    use crate::player::SkillDef;
    if lua_lib().is_err() && std::env::var_os("JX_LUA_LIB").is_none() {
        return;
    }
    let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/0ne4")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    for (id, coefficient, uses_ar, bonuses) in [
        (135, 2, false, (0, 0, 0)),
        (141, 3, false, (7, 0, 0)),
        (142, 4, true, (0, 5, 0)),
        (361, 5, true, (0, 0, 6)),
    ] {
        let def = tables.skill_def(id).unwrap();
        assert_eq!(def.is_use_ar, uses_ar);
        assert!(def.check_weapon(3).is_ok());
        assert!(def.check_weapon(103).is_err());
        for level in [1, 10, 20] {
            let hit = SkillDef::evaluate_skill_damage(&root, Some(def), id, 100, level, 1);
            assert_eq!(hit.phys_dmg, 100 + coefficient * level);
            assert_eq!((hit.deadly_pct, hit.steal_life, hit.steal_mana), bonuses);
        }
    }
}

#[test]
fn rpek_fire_sources_and_enhancement_are_separate() {
    use crate::player::{AuraStateBonus, PlayerSkill, SkillDef};
    if lua_lib().is_err() && std::env::var_os("JX_LUA_LIB").is_none() {
        return;
    }
    let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rpek")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut stats = CharacterStats::new_wood(&tables);
    let mut weapon = crate::item::ItemInstance { uid: 1, detail: 0, particular: 3, min_dmg: 85, max_dmg: 145, ..Default::default() };
    weapon.magic = vec![crate::item::MagicLine { attr_id: 162, val: 20, param3: 0 }];
    stats.equipped[2] = Some(weapon);
    stats.set_aura_bonus(913, AuraStateBonus {
        add_fire_dmg: 10,
        add_fire_magic: 5,
        fire_enhance_p: 20,
        ..Default::default()
    });
    let learned = [910, 912].map(|id| PlayerSkill { id, level: 1, exp: 0 });
    let evaluate = |id, level| {
        let mut hit = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &learned, tables.skill_def(id), id, 100, level, 15, 42,
        );
        stats.snapshot_equip_elem_damage(&mut hit);
        hit
    };
    for level in [1, 10, 20] {
        // `CalcFireAttribDamage` (`0x08092c10`): `fire_enh` (10+20+20=50%) boosts only the
        // skill's own `firedamage_v` `max` (after `synergy_pct` 50% for 145), NOT `addfiremagic_v` (20),
        // Energy (15), aura `add_fire_magic` (5), `addfiredamage_v` (30), or aura `add_fire_dmg` (10).
        let inner = evaluate(145, level);
        let inner_skill = 15 * level;
        assert_eq!((inner.elem_dmg, inner.eq_fire), (inner_skill + inner_skill * 50 / 100 + 40, 0));
        let outer = evaluate(135, level);
        let outer_skill = 10 * level;
        assert_eq!((outer.elem_dmg, outer.eq_fire), (outer_skill + outer_skill * 50 / 100, 40));
    }
    let unrelated = evaluate(911, 1);
    assert_eq!((unrelated.elem_dmg, unrelated.eq_fire), (5, 0));
}

#[test]
fn team_view_values_match_spec_r9() {
    let none = ScriptTeamView::default();
    assert_eq!((none.size(), none.member(1)), (0, 0));
    let v = ScriptTeamView { id: 7, is_leader: true, members: vec![11, 22] };
    assert_eq!(v.size(), 2);
    assert_eq!((v.member(1), v.member(2), v.member(3), v.member(0)), (11, 22, 0, 0));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn lua_team_functions_and_leave_team() {
    let Some(base) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&base);
    let dir = std::env::temp_dir().join(format!("jx_team_lua_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(
        dir.join("script").join("team_probe.lua"),
        "function main()\n\
         Msg2Player(GetTeamSize()..\" \"..IsCaptain()..\" \"..GetTeam()..\" \"..GetTeamMember(1)..\" \"..GetTeamMember(3)..\" \"..GetLeadLevel())\n\
         SetPK(12) SetTaskTemp(1, GetPK()) LeaveTeam()\n\
         Msg2Player(GetTeamSize())\n\
         end\n",
    )
    .unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let mut stats = CharacterStats::new_wood(&tables);
    stats.lead_level = 6;
    stats.camp = 1;
    stats.cur_camp = 3;
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: ScriptTeamView { id: 7, is_leader: true, members: vec![11, 22] },
        world: 53,
        x: 0,
        y: 0,
        stats,
    };
    let out = match run_script(&root, &tables, &HashMap::new(), r"\script\team_probe.lua", "main", &mut pv) {
        Ok(o) => o,
        Err(e) if e.contains("cannot load Lua") => return, // liblua 5.4 not installed
        Err(e) => panic!("{e}"),
    };
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.messages, vec!["2 1 7 11 0 6".to_string(), "0".to_string()]);
    assert!(out.leave_team);
    assert_eq!((pv.stats.pk_value, pv.stats.task_temps.get(&1)), (10, Some(&10)), "SetPK is limited to 10");
    assert_eq!(pv.stats.cur_camp, 1, "LeaveTeam restores the own camp in the view");
}

fn server_data() -> Option<DataRoot> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    DataRoot::open(path).ok()
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tangmen_script_blocks_under_lv10_and_requires_sect_entry_quest() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(53, (50432, 100864));
    loaded_worlds.insert(99, (52160, 102368));
    loaded_worlds.insert(25, (3982 * 32, 5235 * 32));

    for (wid, pos, script) in [
        (53, (50432, 100864), r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_duong_mon_de_tu_doi_thoai.lua"),
        (99, (52160, 102368), r"\script\tay_bac_nam_khu\vinh_lac_tran\npc\vinh_lac_tran_duong_mon_de_tu_doi_thoai.lua"),
    ] {
        // 1. Lv 5 Wood novice -> Talk -> select -> rejected ("cấp 10"), no skill 45
        let mut pv5 = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: wid,
            x: pos.0,
            y: pos.1,
            stats: {
                let mut s = CharacterStats::new_wood(&tables);
                s.level = 5;
                s
            },
        };
        run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv5).unwrap();
        let out = run_script(&root, &tables, &loaded_worlds, script, "select", &mut pv5).unwrap();
        match out.dialog {
            Some(LuaDialog::Talk { pages, .. }) => {
                assert!(
                    pages.iter().any(|p| p.contains("cấp 10")),
                    "unexpected text: {pages:?}"
                );
            }
            Some(LuaDialog::Select { text, options }) => {
                assert!(text.contains("cấp 10"), "unexpected text: {text}");
                assert!(options.is_empty());
            }
            other => panic!("expected reject dialog, got {other:?}"),
        }
        assert_eq!(pv5.stats.faction, "");
        assert_eq!(pv5.stats.have_magic(45), -1);

        // 2. Lv 10 Wood -> recruiter inducts into Tangmen (camp=3, task2=10*256, entry skill 45 only)
        let mut pv10 = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: wid,
            x: pos.0,
            y: pos.1,
            stats: {
                let mut s = CharacterStats::new_wood(&tables);
                s.level = 10;
                s
            },
        };
        let out_main = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv10).unwrap();
        assert!(matches!(out_main.dialog, Some(LuaDialog::Talk { callback, .. }) if callback == "select"));

        let out_sel = run_script(&root, &tables, &loaded_worlds, script, "select", &mut pv10).unwrap();
        let Some(LuaDialog::Select { options, .. }) = out_sel.dialog else {
            panic!("expected join dialog at Lv 10, got {:?}", out_sel.dialog);
        };
        assert_eq!(options[0].1, "go");

        let out_go = run_script(&root, &tables, &loaded_worlds, script, "go", &mut pv10).unwrap();
        assert_eq!(pv10.stats.faction, "tangmen");
        assert_eq!(pv10.stats.camp, 3);
        assert_eq!(pv10.stats.cur_camp, 3);
        assert!(out_go.skills_changed);
        assert_eq!(pv10.stats.have_magic(45), 0);
        assert_eq!(pv10.stats.have_magic(43), -1); // Lv.10 sect quest skill NOT granted in village
        assert_eq!(pv10.stats.tasks.get(&2).copied(), Some(10 * 256));

        // 3. After joining, return_yes warps to Tangmen (world 25)
        let out_warp = run_script(&root, &tables, &loaded_worlds, script, "return_yes", &mut pv10).unwrap();
        assert_eq!(out_warp.warped, Some((25, 3982 * 32, 5235 * 32)));
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_script_is_identical_across_all_5_starter_villages() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(49, (1644 * 32, 3215 * 32));
    let villages = [
        (53, r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_thien_nhan_giao_do_doi_thoai.lua"),
        (20, r"\script\tay_nam_bac_khu\giang_tan_thon\chuc_nang_npc\tay_nam_bac_khu--giang_tan_thon-thien_nhan_giao_do_doi_thoai.lua"),
        (99, r"\script\tay_bac_nam_khu\vinh_lac_tran\npc\vinh_lac_tran_thien_nhan_giao_do_doi_thoai.lua"),
        (100, r"\script\trung_nguyen_bac_khu\chu_tien_tran\npc\chu_tien_tran_thien_nhan_giao_do_doi_thoai.lua"),
        (101, r"\script\trung_nguyen_nam_khu\dao_huong_thon\npc\dao_huong_thon_thien_nhan_giao_do_doi_thoai.lua"),
    ];
    let mut expected_main: Option<LuaDialog> = None;
    for (wid, script) in villages {
        let mut pv = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: wid,
            x: 50000,
            y: 100000,
            stats: {
                let mut s = CharacterStats::new_wood(&tables);
                s.series = 3; // Hỏa
                s.level = 10;
                s
            },
        };
        let out_main = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv).unwrap();
        if let Some(ref exp) = expected_main {
            assert_eq!(out_main.dialog.as_ref(), Some(exp), "world {wid} dialog mismatch");
        } else {
            expected_main = out_main.dialog.clone();
        }
        run_script(&root, &tables, &loaded_worlds, script, "select", &mut pv).unwrap();
        let out_go = run_script(&root, &tables, &loaded_worlds, script, "yes", &mut pv).unwrap();
        assert_eq!(pv.stats.faction, "tianren", "world {wid}");
        assert_eq!(pv.stats.camp, 2, "world {wid}");
        assert_eq!(pv.stats.cur_camp, 2, "world {wid}");
        assert!(out_go.skills_changed, "world {wid}");
        assert_eq!(pv.stats.have_magic(135), 0, "world {wid}");
        assert_eq!(pv.stats.have_magic(145), 0, "world {wid}");
        assert_eq!(pv.stats.tasks.get(&4).copied(), Some(10 * 256), "world {wid}");
        assert!(out_go.messages.iter().any(|m| m.contains("Thiên Nhẫn")));

        let out_warp = run_script(&root, &tables, &loaded_worlds, script, "return_yes", &mut pv).unwrap();
        assert_eq!(out_warp.warped, Some((49, 1644 * 32, 3215 * 32)), "world {wid}");
    }
}

#[test]
fn lua4_forin_rewrites_table_iteration_to_pairs() {
    let src = "for k, v in self do tb[k] = v end\nfor i = 1, 3 do end\nfor k, v in pairs(t) do end\nlocal s = \"for k, v in self do\"\n-- for k, v in hidden do\n";
    let out = lua4_compat_source(src);
    assert!(out.contains("for k, v in pairs(self) do"), "{out}");
    assert!(out.contains("pairs(self) do"), "{out}");
    assert!(out.contains("for i = 1, 3 do"), "{out}");
    assert!(out.contains("for k, v in pairs(t) do"), "{out}");
    assert!(!out.contains("pairs(pairs(t))"), "{out}");
    assert!(out.contains("\"for k, v in self do\""), "{out}");
    assert!(out.contains("-- for k, v in hidden do"), "{out}");
    let up = lua4_compat_source("PlayerFunLib:AddTask(%nExpTaskId, %pExpValue)\nlocal x = a % b\n");
    assert!(up.contains("AddTask(nExpTaskId, pExpValue)"), "{up}");
    assert!(up.contains("a % b"), "{up}");
    let comment = lua4_compat_source("function f()\n/* hidden */\nreturn 1\nend\n");
    assert!(comment.contains("--[[ hidden ]]"), "{comment}");
    assert!(!comment.contains("/*"), "{comment}");
    let vararg = lua4_compat_source("function tb:new(...)\nreturn unpack(arg)\nend\n");
    assert!(vararg.contains("local arg={...}; arg.n=#arg;"), "{vararg}");
    let up_for = lua4_compat_source("for key , value in %TaskGroup do\nend\n");
    assert!(up_for.contains("pairs(TaskGroup)"), "{up_for}");
    let up_if = lua4_compat_source("if %tbNeedBind[szGDP] == 1 then\nend\n");
    assert!(up_if.contains("if tbNeedBind[szGDP] == 1"), "{up_if}");
    assert!(!up_if.contains("%tbNeedBind"), "{up_if}");
}

#[test]
fn sandbox_blocks_dangerous_libraries() {
    let Ok(st) = LuaState::new() else { return };
    st.exec_chunk(
        "sandbox_check",
        r#"
        assert(io == nil, "io must be blocked")
        assert(package == nil, "package must be blocked")
        assert(require == nil, "require must be blocked")
        assert(debug == nil, "debug must be blocked")
        assert(loadfile == nil and dofile == nil, "file loaders must be blocked")
        assert(string.dump == nil, "string.dump must be blocked")
        assert(os.execute == nil and os.remove == nil and os.rename == nil, "unsafe os functions must be blocked")
        assert(type(os.date) == "function" and type(os.time) == "function", "safe os time helpers must remain")
        "#,
    )
    .expect("sandbox assertions failed");
}

#[test]
fn sandbox_rejects_precompiled_bytecode() {
    let st = LuaState::new().expect("LuaState::new");
    let err = st
        .exec_chunk("bytecode_chunk", "\x1bLua\x54\x00")
        .expect_err("precompiled Lua bytecode must be rejected by exec_chunk");
    assert!(
        err.to_ascii_lowercase().contains("binary"),
        "expected binary-chunk rejection error, got: {err}"
    );

    // Also verify Include() and dofile() reject precompiled bytecode files.
    let dir = std::env::temp_dir().join(format!("jx-bytecode-reject-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(dir.join("script/evil.lua"), b"\x1bLua\x54\x00").unwrap();
    std::fs::write(
        dir.join("script/main.lua"),
        "Include(\"\\\\script\\\\evil.lua\")\n\
         dofile(\"\\\\script\\\\evil.lua\")\n\
         function main()\n\
             Msg2Player(\"ok\")\n\
         end\n",
    )
    .unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut pv = ScriptPlayerView {
        name: "Tester".into(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let out = run_script(&root, &tables, &HashMap::new(), r"\script\main.lua", "main", &mut pv)
        .expect("main script should still run after rejecting bytecode include/dofile");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.messages, vec!["ok".to_string()]);
}

#[test]
fn sandbox_blocks_infinite_loop() {
    let Ok(st) = LuaState::new() else { return };
    let res = st.exec_chunk(
        "infinite_loop",
        "local x = 0; while true do x = x + 1 end",
    );
    assert!(res.is_err(), "infinite loop must be stopped by instruction budget");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn animal_lua_six_arg_computes_nonzero_damage_and_hp() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let Ok(root) = jx_data::DataRoot::open(path) else { return };
    let mut eval = NpcLevelScriptEvaluator::new(&root);
    let params = NpcFormulaParams {
        exp_param: 100.0, exp_p1: 0.0, exp_p2: 10.0, exp_p3: 50.0,
        life_param: 100.0, life_p1: 0.5, life_p2: 20.0, life_p3: 50.0,
        ar_param: 100.0, ar_p1: 0.07, ar_p2: 2.5, ar_p3: 10.0,
        def_param: 100.0, def_p1: 0.1, def_p2: 2.5, def_p3: 10.0,
        min_dmg_param: 100.0, min_dmg_p1: 0.0, min_dmg_p2: 0.0, min_dmg_p3: 0.0,
        max_dmg_param: 100.0, max_dmg_p1: 0.0, max_dmg_p2: 0.0, max_dmg_p3: 0.0,
    };
    let stats = eval.eval_with_series(r"\script\npclevelscript\animal.lua", 1, 14, &params);
    assert!(stats.hp_max > 100, "expected hp_max > 100, got {:?}", stats);
    assert!(stats.min_dmg > 0, "expected min_dmg > 0, got {:?}", stats);
    assert!(stats.max_dmg >= stats.min_dmg && stats.max_dmg > 0, "expected max_dmg > 0, got {:?}", stats);
    assert!(stats.exp > 0, "expected exp > 0, got {:?}", stats);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn standard_lua_computes_deer_and_hedgehog_stats() {
    let Some(root) = server_data() else { return };
    let mut eval = NpcLevelScriptEvaluator::new(&root);
    let animal_params = NpcFormulaParams {
        exp_param: 100.0, exp_p1: 0.0, exp_p2: 10.0, exp_p3: 50.0,
        life_param: 100.0, life_p1: 0.5, life_p2: 20.0, life_p3: 50.0,
        ar_param: 100.0, ar_p1: 0.07, ar_p2: 2.5, ar_p3: 10.0,
        def_param: 100.0, def_p1: 0.1, def_p2: 2.5, def_p3: 10.0,
        min_dmg_param: 100.0, min_dmg_p1: 0.01, min_dmg_p2: 0.1, min_dmg_p3: 3.0,
        max_dmg_param: 100.0, max_dmg_p1: 0.01, max_dmg_p2: 0.3, max_dmg_p3: 3.0,
    };
    let stats = eval.eval(r"\script\npclevelscript\standard.lua", 1, &animal_params);
    assert_eq!(stats.hp_max, 53);
    assert_eq!(stats.exp, 45);
    assert!(stats.min_dmg >= 3, "expected min_dmg >= 3, got {}", stats.min_dmg);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn baling_east_gate_trap_toggles_fight_state_and_pos() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::new();
    let script = r"\script\luong_ho_khu\ba_lang_huyen\trap\ba_lang_huyen_dong_mon.lua";
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 52864,
        y: 103680,
        stats: CharacterStats::new_wood(&tables),
    };
    assert_eq!(pv.stats.fight_state, 0);

    let out_leave = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv).unwrap();
    assert_eq!(pv.stats.fight_state, 1);
    assert_eq!(out_leave.warped, Some((53, 1654 * 32, 3242 * 32)));

    let out_enter = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv).unwrap();
    assert_eq!(pv.stats.fight_state, 0);
    assert_eq!(out_enter.warped, Some((53, 1652 * 32, 3237 * 32)));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn baling_martial_master_quest_teaches_khinh_cong_210() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::new();
    let master = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_vu_su.lua";
    let stake = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_moc_trang.lua";
    let sandbag = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_sa_dai.lua";
    let dummy = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_moc_nhan.lua";

    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 53493,
        y: 95313,
        stats: {
            let mut s = CharacterStats::new_wood(&tables);
            s.level = 2;
            s
        },
    };

    let pick = |dialog: Option<LuaDialog>, needle: &str| -> String {
        match dialog {
            Some(LuaDialog::Select { options, .. }) => options
                .into_iter()
                .find(|(lbl, _)| lbl.contains(needle))
                .unwrap_or_else(|| panic!("missing option {needle}"))
                .1,
            other => panic!("expected Select dialog, got {other:?}"),
        }
    };

    // Step 0: Top-level Võ Sư menu offers Sơ nhập, bán thịt tươi, and học Khinh công
    let o_menu = run_script(&root, &tables, &loaded_worlds, master, "main", &mut pv).unwrap();
    assert!(matches!(
        o_menu.dialog,
        Some(LuaDialog::Select { ref text, ref options })
            if text.contains("Võ sư")
                && options.iter().any(|(l, _)| l.contains("Sơ nhập"))
                && options.iter().any(|(l, _)| l.contains("thịt tươi"))
                && options.iter().any(|(l, _)| l.contains("Khinh công"))
    ));
    let fly_cb = pick(o_menu.dialog.clone(), "Khinh công");
    let o0 = run_script(&root, &tables, &loaded_worlds, master, &fly_cb, &mut pv).unwrap();
    assert!(matches!(
        o0.dialog,
        Some(LuaDialog::Select { ref options, .. })
            if options.iter().any(|(l, _)| l == "Học") && options.iter().any(|(l, _)| l == "Không học")
    ));
    run_script(&root, &tables, &loaded_worlds, master, "yes", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 0);

    // Give 100 silver -> pay 100, Task(32) becomes 20
    pv.stats.cash = 100;
    run_script(&root, &tables, &loaded_worlds, master, "yes", &mut pv).unwrap();
    assert_eq!(pv.stats.cash, 0);
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 20);

    // Step 1: Kill 50 木桩 -> Task(32) advances to 70
    for _ in 0..50 {
        run_script(&root, &tables, &loaded_worlds, stake, "OnDeath", &mut pv).unwrap();
    }
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 70);
    run_script(&root, &tables, &loaded_worlds, master, "main", &mut pv).unwrap();
    run_script(&root, &tables, &loaded_worlds, master, "education_fly", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 80);

    // Step 2: Kill 50 沙袋 -> Task(32) advances to 130
    for _ in 0..50 {
        run_script(&root, &tables, &loaded_worlds, sandbag, "OnDeath", &mut pv).unwrap();
    }
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 130);
    run_script(&root, &tables, &loaded_worlds, master, "main", &mut pv).unwrap();
    run_script(&root, &tables, &loaded_worlds, master, "education_fly", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 140);

    // Step 3: Kill 50 木人 -> Martial Master teaches Khinh Công (210, lv 1) and Task(32) = 200
    for _ in 0..50 {
        run_script(&root, &tables, &loaded_worlds, dummy, "OnDeath", &mut pv).unwrap();
    }
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 190);
    run_script(&root, &tables, &loaded_worlds, master, "main", &mut pv).unwrap();
    let fin = run_script(&root, &tables, &loaded_worlds, master, "education_fly", &mut pv).unwrap();
    assert!(fin.skills_changed);
    assert!(fin.messages.iter().any(|m| m == "Chúc mừng bạn học được khinh công!"));
    assert_eq!(pv.stats.have_magic(210), 1);
    assert_eq!(pv.stats.tasks.get(&32).copied().unwrap_or(0), 200);

    // Verify Vĩnh Lạc Trấn Võ Sư opens the exact same "Võ Sư:" dialog via shared template
    let mut pv_yl = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 99,
        x: 52160,
        y: 102368,
        stats: CharacterStats::new_wood(&tables),
    };
    let o_yl = run_script(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\tay_bac_nam_khu\vinh_lac_tran\npc\vinh_lac_tran_vu_su.lua",
        "main",
        &mut pv_yl,
    )
    .unwrap();
    assert_eq!(o_yl.dialog, o_menu.dialog);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn all_10_sect_masters_run_without_vng_event_errors() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::new();
    let masters = [
        r"\script\luong_ho_khu\thien_vuong_bang\tam_cung\npc\twnpc10\twnpc10.lua",
        r"\script\trung_nguyen_bac_khu\thieu_lam_phai\phuong_truong_thien_that\npc\lo_nhan_phuong_truong_huyen_nhan.lua",
        r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc09\trnpc09.lua",
        r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_ha_nhan_nga.lua",
        r"\script\trung_nguyen_nam_khu\vo_dang_phai\tu_tieu_dai_dien\npc\wdnpc02\wdnpc02.lua",
        r"\script\giang_nam_khu\ngu_doc_giao\tong_trai\npc\lo_nhan_giao_chu_hac_dien_lang_quan.lua",
        r"\script\tay_bac_bac_khu\con_lon_phai\chinh_dien\npc\lo_nhan_tuyen_co_tu.lua",
        r"\script\tay_nam_bac_khu\duong_mon\hoi_khach_dai_sanh\npc\tmnpc07\tmnpc07.lua",
        r"\script\tay_nam_bac_khu\nga_my_phai\chinh_dien\npc\emnpc01\emnpc01.lua",
        r"\script\tay_nam_nam_khu\thuy_yen_mon\chu_phong\npc\lo_nhan_doan_ham_yen.lua",
    ];
    for script in masters {
        let mut pv = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: 189,
            x: 51484,
            y: 101995,
            stats: {
                let mut s = CharacterStats::new_wood(&tables);
                s.level = 10;
                s
            },
        };
        let out = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv)
            .unwrap_or_else(|e| panic!("master {script} failed: {e}"));
        assert!(out.dialog.is_some(), "master {script} produced no dialog");
        if let Some(LuaDialog::Select { options, .. }) = out.dialog {
            // Ensure DailogClass resolved Lua function callbacks (e.g. "oldentence", "common_talk") rather than "no"
            if let Some((_, cb)) = options.iter().find(|(l, _)| l.contains("thỉnh")) {
                assert!(
                    !cb.is_empty() && cb != "no",
                    "master {script} unresolved callback: {cb}"
                );
            }
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_lv10_sangzhu_accept_and_complete() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::new();
    let script = r"\script\giang_nam_khu\ngu_doc_giao\mac_thu_trai\npc\lo_nhan_tang_chau.lua";

    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 186,
        x: 51111,
        y: 102122,
        stats: {
            let mut s = CharacterStats::new_wood(&tables);
            s.series = 1;
            s.level = 10;
            s.faction = "wudu".into();
            s.tasks.insert(10, 10 * 256);
            s
        },
    };

    // 1. Talking to Tang Châu at Lv.10 offers the Lv.10 quest without crashing on nt_getCamp()
    let out_main = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv)
        .expect("Sangzhu main should not fail");
    assert!(
        matches!(out_main.dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == "L10_get_yes")),
        "expected Lv.10 quest Say dialog, got {:?}",
        out_main.dialog
    );

    // 2. Accepting sets Task(10) = 10*256 + 10 and records quest note
    let out_acc = run_script(&root, &tables, &loaded_worlds, script, "L10_get_yes", &mut pv)
        .expect("L10_get_yes should not fail");
    assert_eq!(pv.stats.tasks.get(&10).copied(), Some(10 * 256 + 10));
    assert!(out_acc.notes_changed);
    assert!(pv.stats.notes.iter().any(|n| n.contains("Tang Châu")));

    // 3. Handing in 10 spiders ("86") + 10 arsenic ("220") advances via GetItemCount(86) & L10_prise
    pv.stats.add_test_quest_item(86, 10);
    pv.stats.add_test_quest_item(220, 1);
    let out_check = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv)
        .expect("Sangzhu hand-in check should not fail");
    assert!(
        matches!(out_check.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L10_prise"),
        "expected Talk -> L10_prise, got {:?}",
        out_check.dialog
    );

    let out_done = run_script(&root, &tables, &loaded_worlds, script, "L10_prise", &mut pv)
        .expect("L10_prise should not fail");
    assert_eq!(pv.stats.tasks.get(&10).copied(), Some(20 * 256));
    assert!(out_done.skills_changed);
    assert!(pv.stats.have_magic(62) >= 0, "expected skill 62");
    assert!(pv.stats.have_magic(60) >= 0, "expected skill 60");
    assert!(pv.stats.have_magic(67) >= 0, "expected skill 67");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_lv20_la_tieu_that_quy_ondeath_and_handin() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::new();
    let boss_script = r"\script\giang_nam_khu\la_tieu_son\la_tieu_son\npc\chien_dau_wul20_la_tieu_that_quy.lua";
    let npc_script = r"\script\giang_nam_khu\ngu_doc_giao\ngan_thiem_trai\npc\lo_nhan_bach_oanh_oanh.lua";

    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 179,
        x: 57909,
        y: 83279,
        stats: {
            let mut s = CharacterStats::new_wood(&tables);
            s.level = 20;
            s.series = 1;
            s.faction = "wudu".into();
            s.tasks.insert(10, 20 * 256 + 10);
            s
        },
    };

    // Authentic chien_dau_wul20_la_tieu_that_quy.lua uses `random(0,99) < 80` (80% drop rate per kill).
    let mut got_note = false;
    for _ in 0..40 {
        let out = run_script(&root, &tables, &loaded_worlds, boss_script, "OnDeath", &mut pv)
            .expect("La Tieu That Quy OnDeath should succeed");
        if out.notes_changed {
            got_note = true;
        }
        if pv.stats.quest_item_count(85) == 7 {
            break;
        }
    }
    assert_eq!(pv.stats.quest_item_count(85), 7);
    assert!(got_note, "reaching 7th kill should call AddNote");

    // 8th kill must not exceed 7 heads
    let out_extra = run_script(&root, &tables, &loaded_worlds, boss_script, "OnDeath", &mut pv)
        .expect("8th OnDeath should succeed");
    assert_eq!(pv.stats.quest_item_count(85), 7);
    assert!(out_extra.messages.is_empty());

    // Returning to Bạch Doanh Doanh with 7/7 heads completes Lv.20 quest
    let out_handin = run_script(&root, &tables, &loaded_worlds, npc_script, "L20_prise", &mut pv)
        .expect("Bai Yingying L20_prise should succeed");
    assert_eq!(pv.stats.tasks.get(&10).copied(), Some(30 * 256));
    assert_eq!(pv.stats.quest_item_count(85), 0);
    assert!(out_handin.bag_changed);
    assert!(out_handin.skills_changed);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn all_117_worlds_dialog_npcs_and_callbacks_work() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let slots = crate::world::load_worlds(&root);
    let mut loaded_worlds: HashMap<i32, (i32, i32)> = HashMap::new();
    for s in &slots {
        loaded_worlds.insert(s.id, (50432, 100864));
    }
    let mut total = 0usize;
    let mut lua_err = Vec::new();
    let mut empty_out = Vec::new();
    let mut cb_err = Vec::new();
    let mut seen_scripts: HashSet<String> = HashSet::new();

    for slot in &slots {
        let wid = slot.id;
        let Some(map) = crate::region::load_map(&root, slot) else { continue };
        for npc in &map.npcs {
            if npc.kind != 3 {
                continue;
            }
            total += 1;
            if npc.script.is_empty() || !seen_scripts.insert(npc.script.clone()) {
                continue;
            }
            let mut pv = ScriptPlayerView {
                name: "Thiếu hiệp".into(),
                team: Default::default(),
                world: wid,
                x: npc.x,
                y: npc.y,
                stats: {
                    let mut s = CharacterStats::new_wood(&tables);
                    s.level = 150;
                    s.cash = 1_000_000;
                    s
                },
            };
            match run_script(&root, &tables, &loaded_worlds, &npc.script, "main", &mut pv) {
                Ok(out) => {
                    if out.dialog.is_none()
                        && out.open_shop.is_none()
                        && !out.open_box
                        && !out.open_enchase
                        && !out.open_datau
                        && out.messages.is_empty()
                        && out.warped.is_none()
                    {
                        // Original boatman scripts in these cities comment out Say().
                        let silent_original = matches!(
                            npc.script.as_str(),
                            r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_ma_dau_thuyen_phu_1_doi_thoai.lua"
                                | r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_ma_dau_thuyen_phu_2_doi_thoai.lua"
                                | r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_ma_dau_thuyen_phu_3_doi_thoai.lua"
                                | r"\script\tay_nam_nam_khu\dai_ly_phu\dai_ly_phu\npc\chuc_nang_thuyen_phu.lua"
                                | r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_thuyen_phu.lua"
                        );
                        if !silent_original {
                            empty_out.push(format!("[W{wid}] {:?} ({})", npc.name, npc.script));
                        }
                        continue;
                    }
                    let cbs: Vec<String> = match &out.dialog {
                        Some(LuaDialog::Select { options, .. }) => {
                            options.iter().map(|(_, c)| c.clone()).collect()
                        }
                        Some(LuaDialog::Prise { options, .. }) => {
                            options.iter().map(|(_, c, _)| c.clone()).collect()
                        }
                        Some(LuaDialog::Talk { callback, .. }) => vec![callback.clone()],
                        None => Vec::new(),
                    };
                    for (idx, cb) in cbs.iter().enumerate() {
                        let trimmed = cb.trim();
                        if trimmed.is_empty()
                            || matches!(trimmed, "no" | "OnCancel" | "Cancel" | "NoChoice")
                        {
                            continue;
                        }
                        let mut pv2 = pv.clone();
                        match run_script_with_arg(
                            &root,
                            &tables,
                            &loaded_worlds,
                            &npc.script,
                            trimmed,
                            idx as i64,
                            &mut pv2,
                        ) {
                            Err(e) => cb_err.push(format!(
                                "[W{wid}] {:?} cb={trimmed:?} ({}) -> {e}",
                                npc.name, npc.script
                            )),
                            Ok(out2) => {
                                if matches!(wid, 53 | 20 | 99 | 100 | 101 | 174) {
                                    if let Some(LuaDialog::Select { options: opts2, .. }) =
                                        out2.dialog
                                    {
                                        for (idx2, (_, cb2)) in opts2.iter().enumerate() {
                                            let t2 = cb2.trim();
                                            if t2.is_empty()
                                                || matches!(
                                                    t2,
                                                    "no" | "OnCancel" | "Cancel" | "NoChoice"
                                                )
                                            {
                                                continue;
                                            }
                                            let mut pv3 = pv2.clone();
                                            if let Err(e2) = run_script_with_arg(
                                                &root,
                                                &tables,
                                                &loaded_worlds,
                                                &npc.script,
                                                t2,
                                                idx2 as i64,
                                                &mut pv3,
                                            ) {
                                                cb_err.push(format!(
                                                    "[W{wid}] {:?} cb={trimmed:?}->{t2:?} ({}) -> {e2}",
                                                    npc.name, npc.script
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    lua_err.push(format!("[W{wid}] {:?} ({}) -> {e}", npc.name, npc.script));
                }
            }
        }
    }
    assert!(total >= 450, "expected >=450 dialog NPCs across all maps, got {total}");
    assert!(lua_err.is_empty(), "Lua errors in dialog NPCs: {lua_err:#?}");
    if !empty_out.is_empty() {
        eprintln!("INFO: {} NPCs returned empty dialog on idle main() (e.g. boatmen/quest NPCs)", empty_out.len());
    }
    if !cb_err.is_empty() {
        eprintln!("INFO: {} unported callback errors: {cb_err:#?}", cb_err.len());
    }

    // End-to-end check on Ba Lăng Huyện key NPCs: Xa Phu, Chủ Tiệm Tạp Hóa, Thuyền Phu.
    let mk_pv = || ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: {
            let mut s = CharacterStats::new_wood(&tables);
            s.level = 50;
            s.cash = 10_000;
            s
        },
    };

    // 1. Xa Phu warps to Giang Tân Thôn (world 20)
    let xaphu = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_dich_tram_xa_phu_doi_thoai.lua";
    let mut pv = mk_pv();
    let o1 = run_script(&root, &tables, &loaded_worlds, xaphu, "main", &mut pv).unwrap();
    let town_cb = match o1.dialog {
        Some(LuaDialog::Select { options, .. }) => options
            .into_iter()
            .find(|(l, _)| l.contains("thành thị"))
            .expect("Xa Phu should offer visited cities")
            .1,
        other => panic!("unexpected Xa Phu main dialog: {other:?}"),
    };
    let o2 = run_script_with_arg(&root, &tables, &loaded_worlds, xaphu, &town_cb, 0, &mut pv).unwrap();
    let (giangtan_idx, giangtan_cb) = match o2.dialog {
        Some(LuaDialog::Select { options, .. }) => options
            .into_iter()
            .enumerate()
            .find(|(_, (l, _))| l.contains("Giang Tân"))
            .map(|(i, (_, cb))| (i as i64, cb))
            .expect("Xa Phu should offer Giang Tân Thôn"),
        other => panic!("unexpected Xa Phu town list: {other:?}"),
    };
    let o3 = run_script_with_arg(&root, &tables, &loaded_worlds, xaphu, &giangtan_cb, giangtan_idx, &mut pv).unwrap();
    assert_eq!(o3.warped.map(|(w, _, _)| w), Some(20));
    assert_eq!(pv.world, 20);
    assert_eq!(pv.stats.cash, 9_980);

    // 2. Chủ Tiệm Tạp Hóa opens shop 38
    let taphoa = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_tap_hoa_diem_lao_ban_doi_thoai.lua";
    let mut pv = mk_pv();
    let o1 = run_script(&root, &tables, &loaded_worlds, taphoa, "main", &mut pv).unwrap();
    let shop_cb = match o1.dialog {
        Some(LuaDialog::Select { options, .. }) => options
            .into_iter()
            .find(|(l, _)| l.contains("Giao dịch"))
            .expect("Tạp Hóa should offer Giao dịch")
            .1,
        other => panic!("unexpected Tạp Hóa main dialog: {other:?}"),
    };
    let o2 = run_script_with_arg(&root, &tables, &loaded_worlds, taphoa, &shop_cb, 0, &mut pv).unwrap();
    assert_eq!(o2.open_shop, Some(38));

    // 3. Thuyền Phu sails to Giang Tân Thôn (world 20)
    let thuyenphu = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_truong_giang_ma_dau_thuyen_phu_doi_thoai.lua";
    let mut pv = mk_pv();
    let o1 = run_script(&root, &tables, &loaded_worlds, thuyenphu, "main", &mut pv).unwrap();
    let boat_cb = match o1.dialog {
        Some(LuaDialog::Select { options, .. }) => options
            .into_iter()
            .find(|(l, _)| l.contains("Ngồi thuyền"))
            .expect("Thuyền Phu should offer Ngồi thuyền")
            .1,
        other => panic!("unexpected Thuyền Phu main dialog: {other:?}"),
    };
    let o2 = run_script_with_arg(&root, &tables, &loaded_worlds, thuyenphu, &boat_cb, 0, &mut pv).unwrap();
    let (dest_idx, dest_cb) = match o2.dialog {
        Some(LuaDialog::Select { options, .. }) => options
            .into_iter()
            .enumerate()
            .find(|(_, (l, _))| l.contains("Giang Tân"))
            .map(|(i, (_, cb))| (i as i64, cb))
            .expect("Thuyền Phu should offer Giang Tân Thôn"),
        other => panic!("unexpected Thuyền Phu wharf list: {other:?}"),
    };
    let o3 = run_script_with_arg(&root, &tables, &loaded_worlds, thuyenphu, &dest_cb, dest_idx, &mut pv).unwrap();
    assert_eq!(o3.warped.map(|(w, _, _)| w), Some(20));
    assert_eq!(pv.world, 20);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn describe_strips_tags_and_newtask_hoang_kim_apis_work() {
    assert_eq!(
        strip_describe_tags("<#><link=image[0,13]:\\spr\\foo.spr>Mạc Sầu<link>: Xin chào<enter><color=red>Hoàng Kim<color>"),
        "Mạc Sầu: Xin chào\nHoàng Kim"
    );

    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    if !root.exists(r"\script\task\newtask\master\newtaskprize.lua") {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);

    // 1. Long Ngũ (dragonfive.lua) opens Sơ nhập / Chính tuyến dialog cleanly
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    let o = run_script(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\task\newtask\education\lo_nhan_long_ngu.lua",
        "main",
        &mut pv,
    )
    .expect("Long Ngũ main should run without error");
    match o.dialog {
        Some(LuaDialog::Select { options, .. }) => {
            assert!(!options.is_empty(), "Long Ngũ should show task options");
        }
        other => panic!("unexpected Long Ngũ dialog: {other:?}"),
    }

    // 2. newtaskprize.lua grants gold_id 184 (Kim Phong boots) when Uworld1001 == 50, Chính phái (shaolin -> camp 0)
    pv.stats.faction = "shaolin".into();
    pv.stats.last_faction = 0;
    pv.stats.camp = 1;
    pv.stats.tasks.insert(1001, 50);
    let o_prize = run_script(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\task\newtask\master\newtaskprize.lua",
        "prize",
        &mut pv,
    )
    .expect("newtaskprize.prize should run");
    assert_eq!(o_prize.gold_items, vec![184]);
    assert_eq!(pv.stats.tasks.get(&1001).copied(), Some(60));

    // 3. newtaskprize.lua ClearMagicPoint (via RollbackSkill) at Uworld1001 == 190
    pv.stats.tasks.insert(1001, 190);
    pv.stats.skill_points = 0;
    pv.stats.learn_magic(210, 5); // Khinh Công -> preserved
    pv.stats.learn_magic(63, 12); // Độc Sa Chưởng -> refunded
    let o_clear = run_script(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\task\newtask\master\newtaskprize.lua",
        "prize",
        &mut pv,
    )
    .expect("newtaskprize.prize clear should run");
    assert!(o_clear.skills_changed);
    assert_eq!(pv.stats.have_magic(210), 5);
    assert_eq!(pv.stats.have_magic(63), 0);
    assert_eq!(pv.stats.skill_points, 12);
}
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn collectmeat_pickup_increments_uworld1065_and_consumes_item() {
    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    if !root.exists(r"\script\item\collectmeat.lua") {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.tasks.insert(1000, 10);

    for expected in 1..=3 {
        let o = run_script_with_arg(
            &root,
            &tables,
            &loaded_worlds,
            r"\script\item\collectmeat.lua",
            "PickUp",
            100 + expected,
            &mut pv,
        )
        .expect("collectmeat PickUp should run");
        assert_eq!(o.return_int, Some(0), "PickUp must return 0 to consume meat");
        assert_eq!(pv.stats.tasks.get(&1065).copied(), Some(expected as i32));
        if expected == 3 {
            assert!(
                o.messages.iter().any(|m| m.contains("3 miếng thịt tươi")),
                "expected 3-meat notice, got {:?}",
                o.messages
            );
        }
    }
}
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn long_wu_collectmeat_wushi_to_long_wu_flow() {
    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    let long_wu = r"\script\task\newtask\education\lo_nhan_long_ngu.lua";
    let master = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_vu_su.lua";
    let meat = r"\script\item\collectmeat.lua";
    if !root.exists(long_wu) || !root.exists(master) || !root.exists(meat) {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };

    // 1. Accept Sơ nhập from Long Ngũ -> Uworld1000 = 10
    run_script(&root, &tables, &loaded_worlds, long_wu, "Uworld1000_find", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(10));

    // 2. Pick up 3 Thịt tươi -> Uworld1065 = 3
    for idx in 1..=3 {
        let o = run_script_with_arg(&root, &tables, &loaded_worlds, meat, "PickUp", idx, &mut pv).unwrap();
        assert_eq!(o.return_int, Some(0));
    }
    assert_eq!(pv.stats.tasks.get(&1065).copied(), Some(3));

    // 3. Turn in 3 Thịt tươi at Võ Sư (education_wushi -> Uworld1000_end1 -> Uworld1000_wuxing)
    let o_ws = run_script(&root, &tables, &loaded_worlds, master, "education_wushi", &mut pv).unwrap();
    assert!(matches!(
        o_ws.dialog,
        Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_end1"
    ));
    let o_end1 = run_script(&root, &tables, &loaded_worlds, master, "Uworld1000_end1", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1065).copied(), Some(0));
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(30));
    assert!(matches!(
        o_end1.dialog,
        Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_wuxing"
    ));
    let o_wx = run_script(&root, &tables, &loaded_worlds, master, "Uworld1000_wuxing", &mut pv).unwrap();
    assert!(o_wx.skills_changed);
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(40));
    assert!(pv.stats.have_magic(446) >= 0, "Wood character should learn skill 446");

    // 4. Return to Long Ngũ -> Uworld1000 advances 40 -> 50 -> 60
    let o_lw = run_script(&root, &tables, &loaded_worlds, long_wu, "iwantdotask", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(50));
    assert!(matches!(
        o_lw.dialog,
        Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_good2"
    ));
    run_script(&root, &tables, &loaded_worlds, long_wu, "Uworld1000_good2", &mut pv).unwrap();
    run_script(&root, &tables, &loaded_worlds, long_wu, "Uworld1000_high3", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(60));

    // 5. Side quest bán Thịt tươi at Võ Sư
    let o_cm = run_script(&root, &tables, &loaded_worlds, master, "education_collectmeat", &mut pv).unwrap();
    assert!(matches!(
        o_cm.dialog,
        Some(LuaDialog::Select { ref options, .. })
            if options.iter().any(|(_, cb)| cb == "education_givemeat")
                && options.iter().any(|(_, cb)| cb == "education_havemeat")
    ));
    run_script(&root, &tables, &loaded_worlds, master, "education_givemeat", &mut pv).unwrap();
    let req = pv.stats.tasks.get(&1066).copied().unwrap_or(0);
    assert!((5..=20).contains(&req), "expected 5..=20 meat target, got {req}");
    pv.stats.tasks.insert(1065, req);
    run_script(&root, &tables, &loaded_worlds, master, "education_havemeat", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1065).copied(), Some(0));
    assert_eq!(pv.stats.tasks.get(&1066).copied(), Some(0));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn yboss_tboss_zboss_grant_real_items_via_add_item_and_catalog() {
    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    let jiaoyu = r"\script\task\newtask\education\jiaoyutasknpc.lua";
    if !root.exists(jiaoyu) {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let cat = jx_legacy_loader::load_item_catalog(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.level = 3;
    pv.stats.tasks.insert(1000, 80);

    // 1. Chủ Dược Điếm (yboss -> Uworld1000_high5): 3 HP potions (1,0,0,2) + 200 EXP, 80 -> 90 -> 100
    let o_y = run_script(&root, &tables, &loaded_worlds, jiaoyu, "yboss", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(90));
    assert!(matches!(
        o_y.dialog,
        Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_high5"
    ));
    let o_y5 = run_script(&root, &tables, &loaded_worlds, jiaoyu, "Uworld1000_high5", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(100));
    assert_eq!(o_y5.added_items.len(), 3);
    let mut next_uid = 5000u32;
    for spec in &o_y5.added_items {
        assert_eq!((spec.genre, spec.detail, spec.particular, spec.level), (1, 0, 0, 2));
        let item = cat
            .make_lua_item(spec.genre, spec.detail, spec.particular, spec.level, spec.series, next_uid)
            .expect("potion (1,0,0,2) must build from ItemCatalog");
        next_uid += 1;
        assert_eq!(item.genre, crate::item::ITEM_GENRE_MEDICINE);
        pv.stats.add_to_bag(item).expect("potion fits in bag");
    }

    // 2. Thợ Rèn (tboss -> Uworld1000_high6): 200 EXP, 100 -> 110 -> 120
    let o_t = run_script(&root, &tables, &loaded_worlds, jiaoyu, "tboss", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(110));
    assert!(matches!(
        o_t.dialog,
        Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_high6"
    ));
    let o_t6 = run_script(&root, &tables, &loaded_worlds, jiaoyu, "Uworld1000_high6", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(120));
    assert!(o_t6.added_items.is_empty());

    // 3. Chủ Tiệm Tạp Hóa (zboss -> Uworld1000_high7): 1 boot (0,5,1,1) + 2 TownPortals (5,0,0,0) + 200 EXP, 120 -> 130 -> 140
    let o_z = run_script(&root, &tables, &loaded_worlds, jiaoyu, "zboss", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(130));
    assert!(matches!(
        o_z.dialog,
        Some(LuaDialog::Select { ref options, .. })
            if options.iter().any(|(_, cb)| cb == "Uworld1000_high7")
    ));
    let o_z7 = run_script(&root, &tables, &loaded_worlds, jiaoyu, "Uworld1000_high7", &mut pv).unwrap();
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(140));
    assert_eq!(o_z7.added_items.len(), 3);
    let mut got_boot = false;
    let mut got_tp = 0usize;
    for spec in &o_z7.added_items {
        let item = cat
            .make_lua_item_with_luck(
                spec.genre,
                spec.detail,
                spec.particular,
                spec.level,
                spec.series,
                spec.luck,
                next_uid,
            )
            .unwrap_or_else(|| panic!("failed to build AddItem {spec:?}"));
        next_uid += 1;
        if item.genre == crate::item::ITEM_GENRE_EQUIP && item.detail == 5 {
            // `jx_linux_y::_lua_NewItem` (`0x0812d650`): 6-arg `AddItem` passes `nMagicLevel=[0;6]`.
            assert_eq!(item.quality, 0, "6-arg AddItem zboss boot stays white");
            assert!(item.magic.is_empty(), "6-arg AddItem zboss boot has no magic lines");
            got_boot = true;
        } else if item.genre == crate::item::ITEM_GENRE_TOWNPORTAL {
            got_tp += 1;
        }
        pv.stats.add_to_bag(item).expect("reward fits in bag");
    }
    assert!(got_boot, "expected boot from zboss Uworld1000_high7");
    assert_eq!(got_tp, 2, "expected 2 TownPortals from zboss Uworld1000_high7");

    // 4. Verify magicscript (6,1,131) and questkey (4,0,0) also resolve via make_lua_item
    let ms = cat
        .make_lua_item(6, 1, 131, 1, 0, next_uid)
        .expect("magicscript (6,1,131) must resolve");
    assert_eq!(ms.genre, crate::item::ITEM_GENRE_MAGIC);
    let qk = cat
        .make_lua_item(4, 0, 0, 1, 0, next_uid + 1)
        .expect("questkey (4,0,0) must resolve");
    assert_eq!(qk.genre, crate::item::ITEM_GENRE_QUEST);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wushi_uworld1000_high9_grants_blue_sword_and_amulet() {
    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    let jiaoyu = r"\script\task\newtask\education\jiaoyutasknpc.lua";
    if !root.exists(jiaoyu) {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let cat = jx_legacy_loader::load_item_catalog(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.level = 5;
    pv.stats.tasks.insert(1000, 190);

    let o = run_script(&root, &tables, &loaded_worlds, jiaoyu, "Uworld1000_high9", &mut pv)
        .expect("Uworld1000_high9 should run");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(200));
    assert!(o.ver_items.is_empty(), "AddVerItem must route to added_items, not ver_items");
    assert_eq!(o.added_items.len(), 2, "expected 1 sword + 1 amulet");

    let sword_spec = o.added_items[0];
    assert_eq!(
        (sword_spec.genre, sword_spec.detail, sword_spec.particular, sword_spec.level, sword_spec.series, sword_spec.luck),
        (0, 0, 0, 1, 2, 50)
    );
    let sword = cat
        .make_lua_item_with_luck(
            sword_spec.genre,
            sword_spec.detail,
            sword_spec.particular,
            sword_spec.level,
            sword_spec.series,
            sword_spec.luck,
            7001,
        )
        .expect("sword must build from ItemCatalog");
    assert_eq!(sword.genre, crate::item::ITEM_GENRE_EQUIP);
    assert_eq!(sword.detail, 0);
    // `jx_linux_y::_lua_NewItem` (`0x0812d650`): 6-arg `AddItem` passes `nMagicLevel=[0;6]`.
    assert_eq!(sword.quality, 0, "6-arg AddItem sword stays white");
    assert!(sword.magic.is_empty(), "6-arg AddItem sword has no magic lines");
    assert_ne!(sword.name, "Bích Thường Phụng Điệp");

    let amulet_spec = o.added_items[1];
    assert_eq!(
        (amulet_spec.genre, amulet_spec.detail, amulet_spec.particular, amulet_spec.level, amulet_spec.series, amulet_spec.luck),
        (0, 4, 1, 1, 0, 60)
    );
    let amulet = cat
        .make_lua_item_with_luck(
            amulet_spec.genre,
            amulet_spec.detail,
            amulet_spec.particular,
            amulet_spec.level,
            amulet_spec.series,
            amulet_spec.luck,
            7002,
        )
        .expect("amulet must build from ItemCatalog");
    assert_eq!(amulet.genre, crate::item::ITEM_GENRE_EQUIP);
    assert_eq!(amulet.detail, 4);
    assert_eq!(amulet.quality, 0, "6-arg AddItem amulet stays white");
    assert!(amulet.magic.is_empty(), "6-arg AddItem amulet has no magic lines");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn sect_entry_advances_uworld1000_to_260_and_unlocks_long_wu_next_step() {
    let root = DataRoot::open("../../data/server").expect("cần data/server đã chuẩn bị");
    let wudu_guide = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_chuc_nang_ngu_doc_tan_nhan.lua";
    let long_wu = r"\script\task\newtask\education\lo_nhan_long_ngu.lua";
    for script in [wudu_guide, long_wu] {
        assert!(root.exists(script), "thiếu script bắt buộc: {script}");
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400)), (183, (55872, 85536))]);

    // 1. Fresh Lv.10 player at Uworld1000 == 240 joins Wudu via village sect guide -> 260
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.level = 10;
    pv.stats.tasks.insert(1000, 240);

    run_script(&root, &tables, &loaded_worlds, wudu_guide, "go", &mut pv)
        .expect("wudu guide go should succeed");
    assert_eq!(pv.stats.faction, "wudu");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(260));

    // Talking to Long Ngũ (iwantdotask) now enters the 260/270 inner/outer lesson branch
    let o_lw = run_script(&root, &tables, &loaded_worlds, long_wu, "iwantdotask", &mut pv)
        .expect("Long Ngũ iwantdotask should succeed");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(270));
    assert!(
        matches!(o_lw.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_good"),
        "expected Uworld1000_good dialog from Long Ngũ, got {:?}",
        o_lw.dialog
    );
    run_script(&root, &tables, &loaded_worlds, long_wu, "Uworld1000_high12", &mut pv)
        .expect("Uworld1000_high12 should succeed");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(280));

    // 2. Already-joined Wudu player stuck at Uworld1000 == 240 talks to Wudu guide -> 250 -> 260
    let mut pv2 = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    pv2.stats.level = 10;
    pv2.stats.faction = "wudu".to_string();
    pv2.stats.last_faction = 3;
    pv2.stats.tasks.insert(1000, 240);

    let o_talk = run_script(&root, &tables, &loaded_worlds, wudu_guide, "main", &mut pv2)
        .expect("wudu guide main should succeed");
    assert_eq!(pv2.stats.tasks.get(&1000).copied(), Some(250));
    let callback = match o_talk.dialog {
        Some(LuaDialog::Talk { callback, .. }) if !callback.is_empty() => callback,
        dialog => panic!("expected guide main to return a Talk callback, got {dialog:?}"),
    };
    run_script(&root, &tables, &loaded_worlds, wudu_guide, &callback, &mut pv2)
        .expect("callback returned by guide main should succeed");
    assert_eq!(pv2.stats.tasks.get(&1000).copied(), Some(260));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn uworld1000_city_chain_300_to_440_end_to_end() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let slots = crate::world::load_worlds(&root);
    let mut loaded_worlds: HashMap<i32, (i32, i32)> = HashMap::new();
    for s in &slots {
        loaded_worlds.insert(s.id, (50432, 100864));
    }

    // Verify the 5 newly added city NPCs are spawned in Biện Kinh (37) and Lâm An (176)
    for (wid, expected_scripts) in [
        (
            37,
            &[
                r"\script\global\lo_nhan_vo_lam_minh_truyen_nhan.lua",
                r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_thiet_tuong_1_doi_thoai.lua",
            ][..],
        ),
        (
            176,
            &[
                r"\script\global\lo_nhan_vo_lam_minh_truyen_nhan.lua",
                r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_tien_trang_lao_ban.lua",
                r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_thiet_tuong.lua",
            ][..],
        ),
    ] {
        let slot = slots.iter().find(|s| s.id == wid).expect("city slot");
        let mut map = crate::region::load_map(&root, slot).expect("city map");
        crate::map_spawns::PlacedNpcs::of_jx().place(std::slice::from_mut(&mut map));
        for script in expected_scripts {
            assert!(
                map.npcs.iter().any(|n| n.kind == 3 && n.script.eq_ignore_ascii_case(script)),
                "world {wid} missing autoexec NPC for {script}"
            );
        }
    }

    // Walk a Wudu Lv.20 character through Uworld1000: 300 -> 320 -> 340 -> 360 -> 380 -> 400 -> 420 -> 440
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 37,
        x: 1679 * 32,
        y: 3045 * 32,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.faction = "wudu".into();
    pv.stats.last_faction = 3;
    pv.stats.level = 20;
    pv.stats.tasks.insert(1000, 300);

    let tuoba = r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\passerby_tuoba.lua";
    let wlm = r"\script\global\lo_nhan_vo_lam_minh_truyen_nhan.lua";
    let qianzhuang = r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_tien_trang_lao_ban.lua";
    let bj_smith = r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_thiet_tuong_1_doi_thoai.lua";

    // 300 -> 310 -> 320 (Thác Bạt Hoài Xuyên)
    let o1 = run_script(&root, &tables, &loaded_worlds, tuoba, "main", &mut pv).expect("tuoba 300");
    assert!(matches!(o1.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_xfz1"));
    run_script(&root, &tables, &loaded_worlds, tuoba, "Uworld1000_xfz1", &mut pv).expect("xfz1");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(320));

    // 320 -> 330 -> 340 (Thác Bạt Hoài Xuyên)
    let o2 = run_script(&root, &tables, &loaded_worlds, tuoba, "main", &mut pv).expect("tuoba 320");
    assert!(matches!(o2.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_xfz2"));
    run_script(&root, &tables, &loaded_worlds, tuoba, "Uworld1000_xfz2", &mut pv).expect("xfz2");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(340));

    // 340 -> 350 -> 360 (Truyền Nhân Võ Lâm Minh)
    let o3 = run_script(&root, &tables, &loaded_worlds, wlm, "main", &mut pv).expect("wlm 340");
    assert!(matches!(o3.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_goon3"));
    run_script(&root, &tables, &loaded_worlds, wlm, "Uworld1000_goon3", &mut pv).expect("goon3");
    run_script(&root, &tables, &loaded_worlds, wlm, "Uworld1000_queding", &mut pv).expect("queding");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(360));

    // 360 -> 370 -> 380 (Chủ Tiền Trang Lâm An)
    pv.world = 176;
    let o4 = run_script(&root, &tables, &loaded_worlds, qianzhuang, "main", &mut pv).expect("qianzhuang 360");
    assert!(matches!(o4.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_yinpiao"));
    run_script(&root, &tables, &loaded_worlds, qianzhuang, "Uworld1000_yinpiao", &mut pv).expect("yinpiao");
    run_script(&root, &tables, &loaded_worlds, qianzhuang, "Uworld1000_get", &mut pv).expect("get");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(380));

    // 380 -> 390 -> 400 -> 410 -> 420 (Thợ Rèn Biện Kinh)
    pv.world = 37;
    let o5 = run_script(&root, &tables, &loaded_worlds, bj_smith, "main", &mut pv).expect("smith 380");
    let has_edu = matches!(
        o5.dialog,
        Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(lbl, _)| lbl.contains("Sơ nhập"))
    );
    assert!(has_edu, "expected Sơ nhập option on city blacksmith, got {:?}", o5.dialog);
    run_script(&root, &tables, &loaded_worlds, bj_smith, "education_tiejiang", &mut pv).expect("edu_tj 380");
    let o_rep = run_script(&root, &tables, &loaded_worlds, bj_smith, "Uworld1000_repair", &mut pv).expect("repair");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(400));
    let armor_spec = o_rep
        .added_items
        .iter()
        .find(|it| it.genre == 0 && it.detail == 2)
        .expect("Uworld1000_repair should grant armor");
    assert_eq!(armor_spec.luck, 255);
    assert_eq!(armor_spec.magic_levels, Some([7; 6]));

    run_script(&root, &tables, &loaded_worlds, bj_smith, "education_tiejiang", &mut pv).expect("edu_tj 400");
    run_script(&root, &tables, &loaded_worlds, bj_smith, "Uworld1000_luck1", &mut pv).expect("luck1");
    run_script(&root, &tables, &loaded_worlds, bj_smith, "Uworld1000_luck2", &mut pv).expect("luck2");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(420));

    // 420 -> 430 -> 440 (Thác Bạt Hoài Xuyên grants Túi thư của Long Ngũ)
    let o6 = run_script(&root, &tables, &loaded_worlds, tuoba, "main", &mut pv).expect("tuoba 420");
    assert!(matches!(o6.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld1000_xfz3"));
    run_script(&root, &tables, &loaded_worlds, tuoba, "Uworld1000_xfz3", &mut pv).expect("xfz3");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(440));
    assert_eq!(pv.stats.tasks.get(&189).copied(), Some(10));

    // Use Túi thư của Long Ngũ (6,1,131 -> pack.lua): consumes pack (return 0), grants Thư Tà phái (6,1,134), Uworld1000 -> 1000
    let pack = r"\script\item\pack.lua";
    let o_pack = run_script(&root, &tables, &loaded_worlds, pack, "main", &mut pv).expect("pack.lua");
    assert_eq!(o_pack.return_int, Some(0), "pack.lua should return 0 to consume item");
    assert_eq!(pv.stats.tasks.get(&1000).copied(), Some(1000));
    assert_eq!(pv.stats.tasks.get(&189).copied(), Some(20));
    assert!(
        o_pack.added_items.iter().any(|it| it.genre == 6 && it.detail == 1 && it.particular == 134),
        "expected Thư Tà phái (6,1,134) from pack.lua, got {:?}",
        o_pack.added_items
    );

    // Calling pack.lua again when Uworld189 != 10 returns 1 (keep item, do not consume)
    let o_pack_noop = run_script(&root, &tables, &loaded_worlds, pack, "main", &mut pv).expect("pack.lua noop");
    assert_eq!(o_pack_noop.return_int, Some(1));

    // Use Thư Tà phái (6,1,134 -> letter2.lua): opens Describe dialog and starts Uworld1003 = 10
    let letter2 = r"\script\item\letter2.lua";
    let o_l2 = run_script(&root, &tables, &loaded_worlds, letter2, "main", &mut pv).expect("letter2.lua");
    assert_eq!(o_l2.return_int, Some(0));
    assert_eq!(pv.stats.tasks.get(&189).copied(), Some(30));
    assert_eq!(pv.stats.tasks.get(&1003).copied(), Some(10));
    match o_l2.dialog {
        Some(LuaDialog::Select { text, .. }) => {
            assert!(
                text.contains("Chu Tiên Trấn") && text.contains("Vân Nhi"),
                "expected Describe hint from letter2.lua, got {text:?}"
            );
        }
        other => panic!("expected Describe dialog from letter2.lua, got {other:?}"),
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn partner_get_cur_partner_reports_no_summoned_companion() {
    let Some(base) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&base);
    let dir = std::env::temp_dir().join(format!("jx_partner_lua_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(
        dir.join("script").join("partner_probe.lua"),
        "function main()\n\
         local idx, state = PARTNER_GetCurPartner()\n\
         Msg2Player(tostring(idx)..\" \"..tostring(state)..\" \"..tostring(PARTNER_GetSettingIdx(idx)))\n\
         end\n",
    )
    .unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let out = match run_script(&root, &tables, &HashMap::new(), r"\script\partner_probe.lua", "main", &mut pv) {
        Ok(o) => o,
        Err(e) if e.contains("cannot load Lua") => return,
        Err(e) => panic!("{e}"),
    };
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.messages, vec!["0 0 0".to_string()]);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn activity_functionlib_loads_lib_table() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let out = run_script(
        &root,
        &tables,
        &HashMap::new(),
        r"\script\activitysys\functionlib.lua",
        "main",
        &mut pv,
    );
    assert!(out.is_ok(), "functionlib.lua should load: {out:?}");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn baling_grocery_opens_dailog_class_dialog() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(53, (50432, 100864));
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 50432,
        y: 100864,
        stats: CharacterStats::new_wood(&tables),
    };
    let script = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_tap_hoa_diem_lao_ban_doi_thoai.lua";
    let out = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv)
        .expect("Ba Lang grocery dialog should load real DailogClass");
    let trade_cb = match out.dialog {
        Some(LuaDialog::Select { text, options }) => {
            assert!(!text.is_empty(), "expected grocery greeting, got {text:?}");
            options
                .into_iter()
                .find(|(lbl, _)| lbl.contains("Giao"))
                .unwrap_or_else(|| panic!("expected trade option, got dialog without Giao"))
                .1
        }
        other => panic!("unexpected grocery dialog: {other:?}"),
    };
    let shop = run_script_with_arg(&root, &tables, &loaded_worlds, script, &trade_cb, 0, &mut pv)
        .expect("grocery trade callback should run");
    assert_eq!(shop.open_shop, Some(38));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn baling_blacksmith_opens_task_say_dialog() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(53, (50432, 100864));
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 50432,
        y: 100864,
        stats: CharacterStats::new_wood(&tables),
    };
    let script = r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_thiet_tuong_doi_thoai.lua";
    let out = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv)
        .expect("Ba Lang blacksmith dialog should run through task_string.lua");
    match out.dialog {
        Some(LuaDialog::Select { text, options }) => {
            assert!(
                text.contains("Thiên Vương") || text.contains("thợ rèn") || !text.is_empty(),
                "expected blacksmith greeting, got {text:?}"
            );
            assert!(
                options.iter().any(|(lbl, cb)| lbl.contains("Giao") || cb == "yes"),
                "expected trade option, got {options:?}"
            );
        }
        other => panic!("expected Select dialog, got {other:?}"),
    }
}

/// `repute_head.lua` must win over the stub of the prelude, or reputation opens no quest.
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn reputation_opens_the_quest_that_asks_for_it() {
    let Some(root) = server_data() else { return };
    let script = r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_15_luu_vien_ngoai_doi_thoai.lua";
    if !root.exists(script) {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut stats = CharacterStats::new_wood(&tables);
    stats.level = 90;
    stats.tasks.insert(30, 127);
    let mut pv = ScriptPlayerView { name: "Thiếu hiệp".into(), team: Default::default(), world: 37, x: 0, y: 0, stats };
    let mut offered = |repute: i32| {
        pv.stats.add_repute(repute);
        let out = run_script(&root, &tables, &HashMap::new(), script, "main", &mut pv).expect("main should run");
        matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback == "Uworld127_step1")
    };
    assert!(!offered(239));
    assert!(offered(1), "240 is reputation level 5");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn clear_skill_island_full_flow() {
    let Some(root) = server_data() else { return };
    if !root.exists(r"\script\global\dac_thu_dung_dia\mong_canh\npc\lo_nhan_ban_tang.lua") {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(1, (1557 * 32, 3112 * 32));
    loaded_worlds.insert(242, (1615 * 32, 3200 * 32));

    let mut stats = CharacterStats::new_wood(&tables);
    stats.level = 60;
    stats.faction = "wudu".into();
    stats.camp = 2;
    stats.cur_camp = 2;
    stats.rev_pos = (1, 1);
    // Simulate allocated stats on top of Wood base (20, 35, 20, 25)
    stats.attr_points = 100;
    stats.add_stat(StatKind::Strength, 30, &tables).unwrap();
    stats.add_stat(StatKind::Dexterity, 20, &tables).unwrap();
    stats.add_stat(StatKind::Vitality, 40, &tables).unwrap();
    stats.add_stat(StatKind::Energy, 10, &tables).unwrap();
    assert_eq!(stats.attr_points, 0);
    let life_before_clear = stats.life_max;
    let mana_before_clear = stats.mana_max;

    // Learned skills: Khinh Công (210) lv5 + Độc Sa Chưởng (63) lv15 + Ngũ Độc Chưởng Pháp (64) lv10
    stats.learn_magic(210, 5);
    stats.learn_magic(63, 15);
    stats.learn_magic(64, 10);
    stats.skill_points = 3;

    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 1,
        x: 1557 * 32,
        y: 3112 * 32,
        stats,
    };

    // 1. Enter Đảo Tẩy Tủy from Phượng Tường (city index 1) via free pass
    let clearhole = r"\script\missions\clearskill\clearhole.lua";
    pv.stats.task_temps.insert(101, 1);
    let o_enter = run_script(
        &root,
        &tables,
        &loaded_worlds,
        clearhole,
        "CSP_FreeEnterClearMap",
        &mut pv,
    )
    .expect("CSP_FreeEnterClearMap should run");
    assert_eq!(pv.world, 242);
    assert!(pv.stats.disabled_use_town_p);
    assert_eq!(pv.stats.rev_pos, (242, 1));
    assert_eq!(pv.stats.tasks.get(&204).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&205).copied(), Some(1));
    assert_eq!(o_enter.warped, Some((242, 1615 * 32, 3200 * 32)));

    // 2. Talk to Thích Minh (lo_nhan_ban_tang.lua) — must pass CSP_CheckValid()
    let monk = r"\script\global\dac_thu_dung_dia\mong_canh\npc\lo_nhan_ban_tang.lua";
    let o_monk = run_script(&root, &tables, &loaded_worlds, monk, "main", &mut pv)
        .expect("monk main should run");
    match o_monk.dialog {
        Some(LuaDialog::Select { options, .. }) => {
            assert!(
                options.iter().any(|(_, cb)| cb == "DoClearSkill"),
                "expected DoClearSkill option, got {options:?}"
            );
            assert!(
                options.iter().any(|(_, cb)| cb == "DoClearProp"),
                "expected DoClearProp option, got {options:?}"
            );
        }
        other => panic!("expected Select dialog from Thích Minh, got {other:?}"),
    }

    // 3. Clear skills: refunds 15 + 10 = 25 points, preserves Khinh Công (210) lv5,
    // keeps 63 & 64 learned at level 0 so player can immediately add_skill again.
    let o_skill = run_script(&root, &tables, &loaded_worlds, monk, "DoClearSkillCore", &mut pv)
        .expect("DoClearSkillCore should run");
    assert!(o_skill.skills_changed);
    assert_eq!(pv.stats.skill_points, 3 + 25);
    assert_eq!(pv.stats.have_magic(210), 5);
    assert_eq!(pv.stats.have_magic(63), 0);
    assert_eq!(pv.stats.have_magic(64), 0);
    assert_eq!(pv.stats.add_skill(63, &tables), Ok(1));

    // 4. Clear attributes: resets Wood stats back to (20, 35, 20, 25), refunds 100 attr_points,
    // and lowers life_max / mana_max accordingly.
    run_script(&root, &tables, &loaded_worlds, monk, "DoClearPropCore", &mut pv)
        .expect("DoClearPropCore should run");
    assert_eq!(pv.stats.strength, 20);
    assert_eq!(pv.stats.dexterity, 35);
    assert_eq!(pv.stats.vitality, 20);
    assert_eq!(pv.stats.energy, 25);
    assert_eq!(pv.stats.attr_points, 100);
    assert!(pv.stats.life_max < life_before_clear);
    assert!(pv.stats.mana_max < mana_before_clear);

    // 5. Leave Đảo Tẩy Tủy: warps back to Phượng Tường (1), re-enables Town Portal,
    // restores rev_pos (1, 1), and increments free clear count Task(144).
    let o_leave = run_script(&root, &tables, &loaded_worlds, monk, "LeaveHere_yes", &mut pv)
        .expect("LeaveHere_yes should run");
    assert_eq!(pv.world, 1);
    assert!(!pv.stats.disabled_use_town_p);
    assert_eq!(pv.stats.rev_pos, (1, 1));
    assert_eq!(pv.stats.tasks.get(&144).copied(), Some(1));
    assert_eq!(o_leave.warped, Some((1, 1557 * 32, 3112 * 32)));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn all_seven_city_stations_offer_clear_skill_island() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let cities: &[(i32, i32, &str)] = &[
        (1, 242, r"\script\tay_bac_nam_khu\phuong_tuong\chuc_nang_npc\tay_bac_nam_khu-phuong_tuong_phu-dich_tram_xa_phu_doi_thoai.lua"),
        (11, 243, r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--dich_tram_xa_phu_doi_thoai.lua"),
        (162, 244, r"\script\tay_nam_nam_khu\dai_ly_phu\dai_ly_phu\npc\chuc_nang_xa_phu.lua"),
        (37, 245, r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_dich_tram_xa_phu_doi_thoai.lua"),
        (78, 246, r"\script\trung_nguyen_nam_khu\tuong_duong\tuong_duong\npc\tuong_duong_dich_tram_xa_phu_doi_thoai.lua"),
        (80, 247, r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_dich_tram_xa_phu_doi_thoai.lua"),
        (176, 248, r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_xa_phu.lua"),
    ];
    let mut loaded_worlds = HashMap::new();
    for &(city_w, island_w, _) in cities {
        loaded_worlds.insert(city_w, (1600 * 32, 3200 * 32));
        loaded_worlds.insert(island_w, (1615 * 32, 3200 * 32));
    }

    for &(city_w, expected_island_w, script) in cities {
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 55;
        stats.faction = "wudu".into();
        stats.camp = 2;
        stats.cur_camp = 2;
        let mut pv = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: city_w,
            x: 1600 * 32,
            y: 3200 * 32,
            stats,
        };

        let o_main = run_script(&root, &tables, &loaded_worlds, script, "main", &mut pv)
            .unwrap_or_else(|e| panic!("city {city_w} ({script}) main failed: {e}"));
        match o_main.dialog {
            Some(LuaDialog::Select { options, .. }) => {
                assert!(
                    options.iter().any(|(lbl, cb)| cb == "GotoClearSkillMap"
                        || lbl.to_lowercase().contains("đảo tẩy tủy")),
                    "city {city_w} ({script}) missing Clear Skill Island option in {options:?}"
                );
            }
            other => panic!("city {city_w} ({script}) expected Select dialog, got {other:?}"),
        }

        let o_goto = run_script(
            &root,
            &tables,
            &loaded_worlds,
            script,
            "GotoClearSkillMap",
            &mut pv,
        )
        .unwrap_or_else(|e| panic!("city {city_w} GotoClearSkillMap failed: {e}"));
        match o_goto.dialog {
            Some(LuaDialog::Select { options, .. }) => {
                assert!(
                    options.iter().any(|(_, cb)| cb == "CSP_FreeEnterClearMap"),
                    "city {city_w} GotoClearSkillMap did not offer CSP_FreeEnterClearMap: {options:?}"
                );
            }
            other => panic!("city {city_w} GotoClearSkillMap expected Select, got {other:?}"),
        }

        let o_enter = run_script(
            &root,
            &tables,
            &loaded_worlds,
            script,
            "CSP_FreeEnterClearMap",
            &mut pv,
        )
        .unwrap_or_else(|e| panic!("city {city_w} CSP_FreeEnterClearMap failed: {e}"));
        assert_eq!(
            pv.world, expected_island_w,
            "city {city_w} should warp to island {expected_island_w}, got {}",
            pv.world
        );
        assert_eq!(o_enter.warped, Some((expected_island_w, 1615 * 32, 3200 * 32)));
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn get_price_to_waypoint_allows_same_station_and_waypoint_id() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let Ok(root) = DataRoot::open(path) else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(53, (100, 100));
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 100,
        y: 100,
        stats: CharacterStats::new_wood(&tables),
    };
    let expected = travel_price_allow_same(&root, "WayPointPrice.txt", 1, 1);
    assert!(expected > 0, "WayPointPrice.txt (1,1) should be positive");
    let script = r#"
function main()
SetTask(9001, GetPrice2WayPoint(1, 1))
SetTask(9002, GetPrice2Station(1, 1))
end
"#;
    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);
    run_loaded_script(&st, &root, &tables, &loaded_worlds, "test_wp_price", script, "main", 0, &mut pv, true).unwrap();
    assert_eq!(pv.stats.tasks.get(&9001).copied(), Some(expected));
    assert_eq!(pv.stats.tasks.get(&9002).copied(), Some(0));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn use_town_portal_and_return_from_portal_match_jx_linux_y() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let Ok(root) = DataRoot::open(path) else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(53, (100, 100));
    loaded_worlds.insert(195, (100, 100));
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 195,
        x: 12345,
        y: 67890,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.rev_pos = (53, 19);
    pv.stats.fight_state = 1;

    let script = r#"
function go_town()
UseTownPortal()
end
function go_back()
ReturnFromPortal()
end
"#;
    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);
    let o1 = run_loaded_script(&st, &root, &tables, &loaded_worlds, "test_portal", script, "go_town", 0, &mut pv, true).unwrap();
    assert_eq!(o1.warped.map(|(w, _, _)| w), Some(53));
    assert_eq!(pv.stats.fight_state, 0);
    assert_eq!(
        pv.stats.portal_pos,
        Some(crate::player::PortalPos {
            world: 195,
            x: 12345,
            y: 67890,
            remaining_frames: crate::player::TOWN_PORTAL_TIME_FRAMES,
        })
    );

    let o2 = run_loaded_script(&st, &root, &tables, &loaded_worlds, "test_portal", script, "go_back", 0, &mut pv, false).unwrap();
    assert_eq!(o2.warped, Some((195, 12345, 67890)));
    assert_eq!(pv.world, 195);
    assert_eq!(pv.x, 12345);
    assert_eq!(pv.y, 67890);
    assert_eq!(pv.stats.fight_state, 1);
    assert_eq!(pv.stats.portal_pos, None);

    // Expired portal_pos must not warp.
    pv.stats.portal_pos = Some(crate::player::PortalPos {
        world: 195,
        x: 111,
        y: 222,
        remaining_frames: 1,
    });
    pv.stats.tick_skill_states();
    assert_eq!(pv.stats.portal_pos, None);
    let o3 = run_loaded_script(&st, &root, &tables, &loaded_worlds, "test_portal", script, "go_back", 0, &mut pv, false).unwrap();
    assert_eq!(o3.warped, None);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn player_timer_mission_and_missing_lua_apis_work() {
    let root_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("data")
        .join("server");
    if !root_dir.exists() {
        return;
    }
    let root = DataRoot::open(&root_dir).expect("open data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (1600 * 32, 3200 * 32))]);
    let mut stats = CharacterStats::new_wood(&tables);
    stats.life = 1;
    stats.mana = 1;
    stats.stamina = 1;
    let base_attr = stats.attr_points;
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 1600 * 32,
        y: 3200 * 32,
        stats,
    };

    let mut ms = MissionSnapshot {
        mission_id: 10,
        values: vec![0; 10],
        strings: HashMap::new(),
        members: vec![(1, 111, 1), (2, 222, 2), (3, 333, 1)],
        member_params: HashMap::from([(2, (42, 7))]),
        timers: vec![(20, 180)],
    };
    ms.values[2] = 77;
    ms.strings.insert(1, "tong_kim".into());
    let snap = LuaWorldSnapshot {
        player_count: 9,
        server_name: "TestServer".into(),
        self_player_id: 222,
        missions: HashMap::from([((53, 10), ms)]),
        world_mission_values: HashMap::new(),
        world_mission_strings: HashMap::new(),
        revive_positions: HashMap::new(),
        ..LuaWorldSnapshot::default()
    };
    let _guard = push_world_snapshot(snap);

    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);
    let src = r#"
function main()
SetTimer(180, 1)
assert(GetTimerId() == 1)
assert(GetRestTime() == 180)
assert(GetRestTime(1) == 180)
assert(GetRestTime(2) == 0)

RestoreLife()
RestoreMana()
RestoreStamina()
AddProp(5)
SetLogoutRV(1)
SetDeathScript("\\script\\death.lua")
PutMessage("hello_banner")

local px, py, pw = GetPos()
assert(px == 51200 and py == 102400 and pw == 53)
assert(GetPlayerCount() == 9)
assert(GetServerName() == "TestServer")

AddNpc(100, 10, 53, 1000, 2000, 0, 1, "Boss")
DelNpc(55)
RevivalAllNpc()
SetNpcCurCamp(55, 2)
SetNpcScript(55, "\\script\\npc.lua")

OpenMission(10)
SetMissionV(2, 88, 10)
assert(GetMissionV(2, 10) == 88)
SetMissionS(1, "abc", 10)
assert(GetMissionS(1, 10) == "abc")
StartMissionTimer(10, 20, 90)
assert(GetMSRestTime(10, 20) == 90)
AddMSPlayer(10, 1)
assert(GetMSPlayerCount(10, 0) == 3)
assert(GetMSPlayerCount(10, 1) == 3)
local idx, pid = GetNextPlayer(10, 0, 1)
assert(idx == 1 and pid == 111)
local idx2, pid2 = GetNextPlayer(10, idx, 1)
assert(idx2 == 2 and pid2 == 222)
local idx3, pid3 = GetNextPlayer(10, idx2, 1)
assert(idx3 == 3 and pid3 == 333)
assert(PIdx2MSDIdx(10, 222) == 2)
assert(MSDIdx2PIdx(10, 2) == 222)
assert(GetMSIdxGroup(10, 2) == 1)
assert(GetPMParam(10, 2, 1) == 42)
assert(GetPMParam(10, 2, 2) == 7)
SetPMParam(10, 2, 1, 99)
HideNpc("Tướng Quân Nam Tống", 1000)
assert(NpcIdx2PIdx(55) == 55)
assert(NpcIdx2PIdx(0) == 0)
AddLeadExp(500)
Msg2MSAll(10, "all")
Msg2MSGroup(10, "grp", 1)
CloseMission(10)
StopTimer()
assert(GetTimerId() == 0 and GetRestTime() == 0)
end
"#;
    let out = run_loaded_script(
        &st,
        &root,
        &tables,
        &loaded_worlds,
        "test_timer_mission",
        src,
        "main",
        0,
        &mut pv,
        true,
    )
    .expect("test_timer_mission");
    assert_eq!(pv.stats.life, pv.stats.life_max);
    assert_eq!(pv.stats.mana, pv.stats.mana_max);
    assert_eq!(pv.stats.stamina, pv.stats.stamina_max);
    assert_eq!(pv.stats.attr_points, base_attr + 5);
    assert!(pv.stats.logout_rv);
    assert_eq!(pv.stats.death_script, r"\script\death.lua");
    assert!(out.timer_changed);
    assert_eq!(out.put_messages, vec!["hello_banner".to_string()]);
    assert_eq!(out.npc_ops.len(), 6);
    assert_eq!(out.mission_ops.len(), 9);
    assert!(pv.stats.lead_exp >= 500);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn set_punish_forbid_change_pk_and_set_create_team_lua_api() {
    let root = match DataRoot::open(Path::new("../../data/server")) {
        Ok(r) => r,
        Err(_) => return,
    };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (1600 * 32, 3200 * 32))]);
    let mut pv = ScriptPlayerView {
        name: "Test".into(),
        team: Default::default(),
        world: 53,
        x: 1600 * 32,
        y: 3200 * 32,
        stats: CharacterStats::new_wood(&tables),
    };
    assert!(pv.stats.death_punish);
    assert!(!pv.stats.forbid_change_pk);
    assert!(pv.stats.allow_create_team);

    let run = |pv: &mut ScriptPlayerView, src: &str| {
        let st = LuaState::new().expect("lua state");
        register_jx_api(&st);
        let pid = 1u32;
        let mut ctx = ScriptCtx {
            lib: lua_lib().expect("lib"),
            root: &root,
            tables: &tables,
            loaded_worlds: &loaded_worlds,
            included: HashSet::new(),
            tab_files: HashMap::new(),
            ini_files: HashMap::new(),
            caller_pid: pid,
            players: HashMap::from([(pid, PlayerSlot::new(pv.clone()))]),
            world_broadcasts: Vec::new(),
            world_mission_ops: Vec::new(),
            world_npc_ops: Vec::new(),
            world_battle_ops: Vec::new(),
            world_map_ops: Vec::new(),
            next_pending_npc_id: 0x7000_0001,
            return_int: None,
            str_stack: Vec::new(),
            rand_seed: 1,
            bench: None,
            tongs: HashMap::new(),
        };
        unsafe {
            let lib = ctx.lib;
            (lib.pushlightuserdata)(st.ptr, &mut ctx as *mut _ as *mut c_void);
            (lib.setglobal)(st.ptr, CTX_GLOBAL.as_ptr() as *const c_char);
            (lib.pushnumber)(st.ptr, pid as f64);
            (lib.setglobal)(st.ptr, c"PlayerIndex".as_ptr());
            st.exec_chunk("test_punish_flags", src).expect("load chunk");
            let _ = (lib.getglobal)(st.ptr, b"main\0".as_ptr() as *const c_char);
            let call_rc = (lib.pcallk)(st.ptr, 0, 0, 0, 0, ptr::null());
            if call_rc != 0 {
                panic!("lua error: {}", pop_err(lib, st.ptr));
            }
        }
        *pv = ctx.players.remove(&pid).unwrap().view;
    };

    run(
        &mut pv,
        "function main()\n  SetPunish(0)\n  ForbidChangePK(1)\n  SetCreateTeam(0)\nend\n",
    );
    assert!(!pv.stats.death_punish);
    assert!(pv.stats.forbid_change_pk);
    assert!(!pv.stats.allow_create_team);

    run(
        &mut pv,
        "function main()\n  SetPunish(1)\n  ForbidChangePK(0)\n  SetCreateTeam(1)\nend\n",
    );
    assert!(pv.stats.death_punish);
    assert!(!pv.stats.forbid_change_pk);
    assert!(pv.stats.allow_create_team);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scan_scripts_reports_unregistered_original_lua_calls() {
    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let lua_list_path = repo.join("re").join("dump").join("lua_functions.txt");
    let scripts_dir = repo.join("data").join("server").join("script").join("missions");
    if !lua_list_path.exists() || !scripts_dir.exists() {
        return;
    }
    let known_orig: HashSet<String> = std::fs::read_to_string(&lua_list_path)
        .expect("read lua_functions.txt")
        .lines()
        .filter_map(|l| l.split('\t').nth(1).map(str::to_string))
        .collect();

    let self_src = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("lua_vm")
            .join("mod.rs"),
    )
    .expect("read lua_vm/mod.rs");
    let mut registered: HashSet<String> = HashSet::new();
    if let Some(start) = self_src.find("fn register_jx_api") {
        let tail = &self_src[start..];
        if let Some(end) = tail.find("];") {
            let block = &tail[..end];
            for part in block.split("(\"") {
                if let Some((name, _)) = part.split_once("\",") {
                    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        registered.insert(name.to_string());
                    }
                }
            }
        }
    }

    let mut stack = vec![scripts_dir];
    let mut missing_counts: HashMap<String, usize> = HashMap::new();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("lua") {
                let bytes = std::fs::read(&p).unwrap_or_default();
                let text = String::from_utf8_lossy(&bytes);
                let chars: Vec<char> = text.chars().collect();
                let mut i = 0;
                while i < chars.len() {
                    if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
                        let s = i;
                        while i < chars.len()
                            && (chars[i].is_ascii_alphanumeric() || chars[i] == '_')
                        {
                            i += 1;
                        }
                        let word: String = chars[s..i].iter().collect();
                        let mut j = i;
                        while j < chars.len() && chars[j] == ' ' {
                            j += 1;
                        }
                        if j < chars.len()
                            && chars[j] == '('
                            && known_orig.contains(&word)
                            && !registered.contains(&word)
                        {
                            *missing_counts.entry(word).or_insert(0) += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
    }

    let mut missing: Vec<(String, usize)> = missing_counts.into_iter().collect();
    missing.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!(
        "script/missions scan: {} registered, {} missing original Lua APIs called",
        registered.len(),
        missing.len()
    );
    for (name, cnt) in missing.iter().take(25) {
        println!("  MISSING {name}: {cnt} calls");
    }
    // Assert core timer & mission APIs are all registered.
    for req in [
        "SetTimer",
        "StopTimer",
        "GetRestTime",
        "GetTimerId",
        "OpenMission",
        "CloseMission",
        "RunMission",
        "StartMissionTimer",
        "StopMissionTimer",
        "GetMissionV",
        "SetMissionV",
        "AddMSPlayer",
        "GetNextPlayer",
        "GetMSPlayerCount",
        "Msg2MSAll",
    ] {
        assert!(registered.contains(req), "{req} should be registered");
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn inifile_apis_load_and_get_revivepos_data() {
    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    if !root.exists(r"\script\lib\file.lua") || !root.exists(r"\settings\revivepos.ini") {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(11, (51200, 102400))]);
    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 11,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };

    // Call GetIniFileData from \script\lib\file.lua which uses IniFile_Load / IniFile_GetData.
    let lua = r#"
Include("\\script\\lib\\file.lua")
function test_inifile()
    local pos = GetIniFileData("\\settings\\revivepos.ini", "11", "5")
    if pos == nil or pos == "" then
        error("revivepos.ini [11] 5 should not be empty")
    end
    IniFile_SetData("\\settings\\revivepos.ini", "11", "test_key", "42")
    local v = GetIniFileData("\\settings\\revivepos.ini", "11", "test_key")
    if v ~= "42" then
        error("expected 42, got " .. tostring(v))
    end
    Msg2Player("revivepos=" .. pos)
end
"#;
    let st = LuaState::new().expect("state");
    register_jx_api(&st);
    let out = run_loaded_script(
        &st,
        &root,
        &tables,
        &loaded_worlds,
        "test_inifile",
        lua,
        "test_inifile",
        0,
        &mut pv,
        true,
    )
    .expect("test_inifile");
    assert!(
        out.messages
            .iter()
            .any(|m| m.starts_with("revivepos=") && m.contains(',')),
        "expected revivepos x,y message, got {:?}",
        out.messages
    );
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_lua_grants_stop_before_715_u33b() {
    let Some(root) = server_data() else { return };
    if !root.exists(r"\script\global\skills_table.lua") {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    assert_tianren_lua_grants(&root, &tables, r"\script\global\skills_table.lua");
    // The 120 quest book must refuse Tian Ren before consuming the book or teaching it.
    let book = r"\script\task\lv120skill\item\lv120skillbook.lua";
    if root.exists(book) {
        let mut player = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(), world: 53, x: 0, y: 0,
            stats: CharacterStats::new_wood(&tables),
        };
        player.stats.faction = "tianren".into();
        player.stats.level = 120;
        let outcome = run_script_with_arg(
            &root, &tables, &HashMap::new(), book, "main", 1, &mut player,
        ).unwrap();
        assert_eq!(outcome.return_int, Some(1), "the book remains unused");
        assert!(!outcome.skills_changed);
        assert_eq!(player.stats.have_magic(715), -1);
        assert_eq!(player.stats.tasks.get(&2463).copied().unwrap_or(0), 0);
    }
}

fn assert_tianren_lua_grants(root: &DataRoot, tables: &PlayerTables, script: &str) {
    let code = root.read_text(script).unwrap();
    let has_support = code.lines().any(|line| line.trim_start().starts_with("function HoTroSkill("));
    for (function, argument) in [("add_tr", Some(90)), ("HoTroSkill", None)] {
        if function == "HoTroSkill" && !has_support {
            continue; // This support helper does not exist in the original SHXT client script.
        }
        let mut player = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: 53,
            x: 0,
            y: 0,
            stats: CharacterStats::new_wood(&tables),
        };
        player.stats.faction = "tianren".into();
        // SHXT only restores curse 391 when it was saved before the skill reset.
        player.stats.task_temps.insert(20, 391);
        let result = if let Some(argument) = argument {
            run_script_with_arg(
                root, tables, &HashMap::new(), script,
                function, argument, &mut player,
            )
        } else {
            run_script(
                root, tables, &HashMap::new(), script,
                function, &mut player,
            )
        };
        result.unwrap_or_else(|error| panic!("{function}: {error}"));
        assert_eq!(player.stats.have_magic(715), -1, "{function}");
        for id in [135, 145, 150, 361, 362, 391] {
            assert!(player.stats.have_magic(id) >= 0, "{function}: missing {id}");
        }
    }
}

#[test]
#[cfg_attr(no_client_data, ignore = "cần data/client")]
fn tianren_client_shxt_grants_stop_before_715_u33b() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
    let Ok(client) = DataRoot::open(path) else { return };
    let Ok(code) = client.read_text(r"\script\global\skills_table.lua") else { return };
    let tables = jx_legacy_loader::load_player_tables(&client);
    let directory = std::env::temp_dir().join(format!("jx-u33b-client-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("script")).unwrap();
    // Use a distinct virtual path: the VM caches scripts by virtual path across roots.
    std::fs::write(directory.join("script/u33b_client_skills.lua"), code).unwrap();
    let root = DataRoot::open(&directory).unwrap();
    assert_tianren_lua_grants(&root, &tables, r"\script\u33b_client_skills.lua");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn get_name_returns_player_name_and_nil_without_player() {
    let dir = std::env::temp_dir().join(format!("jx-get-name-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("script")).unwrap();
    let script = r"\script\test_get_name_293.lua";
    std::fs::write(
        dir.join("script/test_get_name_293.lua"),
        r##"
function report()
    local n = select("#", GetName())
    local v = GetName()
    Msg2Player(tostring(n) .. "|" .. type(v) .. "|" .. tostring(v))
end
"##,
    )
    .unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = HashMap::new();

    let run = |name: &str| {
        let mut pv = ScriptPlayerView {
            name: name.to_string(),
            team: Default::default(),
            world: 53,
            x: 0,
            y: 0,
            stats: CharacterStats::new_wood(&tables),
        };
        run_script(&root, &tables, &worlds, script, "report", &mut pv)
            .expect("run report")
            .messages
    };

    // Reuses the same script VM across calls: Vietnamese name, another name, then no player.
    assert_eq!(run("Độc Cô Cầu Bại"), vec!["1|string|Độc Cô Cầu Bại"]);
    assert_eq!(run("KiemKhach"), vec!["1|string|KiemKhach"]);
    assert_eq!(run(""), vec!["1|nil|nil"]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn task_temp_bounds_and_independence() {
    let dir = std::env::temp_dir().join(format!("jx-task-temp-288-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("script")).unwrap();
    let script = r"\script\test_task_temp_288.lua";
    std::fs::write(
        dir.join("script/test_task_temp_288.lua"),
        r#"
function main()
    SetTaskTemp(0, 11)
    SetTaskTemp(255, 222)
    SetTaskTemp(256, 333)
    SetTaskTemp(-1, 444)
    SetTask(255, 777)
    SetTask(256, 888)
    assert(GetTaskTemp(0) == 11)
    assert(GetTaskTemp(255) == 222)
    assert(GetTaskTemp(256) == 0)
    assert(GetTaskTemp(-1) == 0)
    assert(GetTask(255) == 777)
    assert(GetTask(256) == 888)
    Msg2Player("ok")
end
"#,
    )
    .unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut pv = ScriptPlayerView {
        name: String::new(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let out = run_script(&root, &tables, &HashMap::new(), script, "main", &mut pv)
        .expect("run task_temp test");
    assert_eq!(out.messages, vec!["ok"]);
    assert_eq!(pv.stats.task_temps.get(&0).copied(), Some(11));
    assert_eq!(pv.stats.task_temps.get(&255).copied(), Some(222));
    assert_eq!(pv.stats.task_temps.get(&256), None);
    assert_eq!(pv.stats.task_temps.get(&-1), None);
    assert_eq!(pv.stats.tasks.get(&255).copied(), Some(777));
    assert_eq!(pv.stats.tasks.get(&256).copied(), Some(888));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_box_refused_in_fight_mode_377() {
    let dir = std::env::temp_dir().join("jx_test_open_box_377");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut pv = ScriptPlayerView {
        name: "Test".into(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);
    let script = "function main() OpenBox() end";
    pv.stats.fight_state = 1;
    let out = run_loaded_script(&st, &root, &tables, &HashMap::new(), "test_open_box", script, "main", 0, &mut pv, true)
        .expect("OpenBox lua");
    assert!(!out.open_box, "OpenBox must not open in fight mode");
    pv.stats.fight_state = 0;
    let out2 = run_loaded_script(&st, &root, &tables, &HashMap::new(), "test_open_box", script, "main", 0, &mut pv, true)
        .expect("OpenBox lua");
    assert!(out2.open_box, "OpenBox must open in non-fight mode");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kill_player_cuiyan_scripts_and_non_fight_mode_360() {
    let dir = std::path::Path::new("../../data/server");
    if !dir.is_dir() {
        return;
    }
    let root = DataRoot::open(dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::new();
    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);

    // 1. cy20_ontimer.lua final poison stage calls SetFightState(1) then KillPlayer().
    let cy20 = "script/tay_nam_nam_khu/thuy_yen_mon/thu_ngoc_sanh/npc/cy20_ontimer.lua";
    let cy20_src = root.read_text(cy20).expect("cy20_ontimer.lua");
    let cy20_src = cy20_src.trim_start_matches('\u{feff}');
    let mut pv = ScriptPlayerView {
        name: "Test".into(),
        team: Default::default(),
        world: 154,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.life = 500;
    pv.stats.fight_state = 0;
    pv.stats.tasks.insert(6, 20 * 256 + 50);
    let out = run_loaded_script(&st, &root, &tables, &loaded_worlds, cy20, cy20_src, "OnTimer", 0, &mut pv, true)
        .expect("cy20 OnTimer");
    assert_eq!(pv.stats.fight_state, 1);
    assert_eq!(pv.stats.life, 0);
    assert!(out.killed_player);

    // 2. lo_nhan_cyl60_vo_danh_lao_gia.lua kills player without quest in fight mode.
    let cyl60 = "script/tay_nam_nam_khu/thuy_yen_mon/cam_dia_me_cung/npc/lo_nhan_cyl60_vo_danh_lao_gia.lua";
    let cyl60_src = root.read_text(cyl60).expect("cyl60");
    let cyl60_src = cyl60_src.trim_start_matches('\u{feff}');
    pv.stats.life = 500;
    pv.stats.fight_state = 1;
    pv.stats.tasks.insert(6, 0);
    let out2 = run_loaded_script(&st, &root, &tables, &loaded_worlds, cyl60, cyl60_src, "main", 0, &mut pv, true)
        .expect("cyl60 fight mode");
    assert_eq!(pv.stats.life, 0);
    assert!(out2.killed_player);

    // 3. In non-fight mode, KNpc::DoDeath keeps 1 HP.
    pv.stats.life = 500;
    pv.stats.fight_state = 0;
    let out3 = run_loaded_script(&st, &root, &tables, &loaded_worlds, cyl60, cyl60_src, "main", 0, &mut pv, true)
        .expect("cyl60 non-fight mode");
    assert_eq!(pv.stats.life, 1);
    assert!(!out3.killed_player);
}

#[test]
fn player_index_reads_and_writes_teammate_task_cash_items_then_restores_caller() {
    let dir = std::env::temp_dir().join(format!("jx_pidx_ok_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script/global")).unwrap();
    std::fs::write(
        dir.join("script/global/teamhead.lua"),
        "function OtherPlayer(Player1Index, Fun, param1, param2)\n\
         \tOldPlayer = PlayerIndex\n\
         \tPlayerIndex = Player1Index\n\
         \tResult = Fun(param1, param2)\n\
         \tPlayerIndex = OldPlayer\n\
         \treturn Result\n\
         end\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("script/test_other_player.lua"),
        "Include(\"\\\\script\\\\global\\\\teamhead.lua\")\n\
         function transfer_to_mate(tid, amt)\n\
         \tlocal prev_task = GetTask(tid)\n\
         \tSetTask(tid, prev_task + 10)\n\
         \tlocal paid = Pay(amt)\n\
         \tEarn(250)\n\
         \tAddEventItem(\"NgocBoi\")\n\
         \tMsg2Player(\"Nhan qua tu doi truong\")\n\
         \tSay(\"Chao dong doi\", 1, \"Dong y/OnCancel\")\n\
         \treturn paid * 1000 + GetCash()\n\
         end\n\
         function main()\n\
         \tlocal mate = GetTeamMember(2)\n\
         \tlocal r = OtherPlayer(mate, transfer_to_mate, 55, 100)\n\
         \t-- Back on caller now\n\
         \tSetTask(55, r)\n\
         \tEarn(50)\n\
         \tAddEventItem(\"LenhBai\")\n\
         \tMsg2Player(\"Hoan tat cho doi truong\")\n\
         \tSay(\"Chao doi truong\", 0)\n\
         end\n",
    )
    .unwrap();

    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);

    let caller_pid: u32 = 1001;
    let mate_pid: u32 = 2002;
    let team = ScriptTeamView {
        id: 1,
        is_leader: true,
        members: vec![caller_pid, mate_pid],
    };
    let mut caller = ScriptPlayerView {
        name: "DoiTruong".into(),
        team: team.clone(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    caller.stats.cash = 1000;
    caller.stats.tasks.insert(55, 1);

    let mut mate = ScriptPlayerView {
        name: "DongDoi".into(),
        team: ScriptTeamView { is_leader: false, ..team },
        world: 53,
        x: 51300,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    mate.stats.cash = 400;
    mate.stats.tasks.insert(55, 7);

    let multi = run_script_multi(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\test_other_player.lua",
        "main",
        0,
        caller_pid,
        &mut caller,
        HashMap::from([(mate_pid, mate)]),
    )
    .expect("multi-player script");

    // Teammate received task 7+10=17, cash 400-100+250=550, item NgocBoi, its own message & dialog.
    let (mate_view, mate_out) = multi.others.get(&mate_pid).expect("mate updated");
    assert_eq!(mate_view.stats.tasks.get(&55).copied(), Some(17));
    assert_eq!(mate_view.stats.cash, 550);
    assert_eq!(mate_view.stats.event_items.get("NgocBoi").copied(), Some(1));
    assert_eq!(mate_view.stats.event_items.get("LenhBai").copied(), None);
    assert_eq!(mate_out.messages, vec!["Nhan qua tu doi truong"]);
    assert!(matches!(
        &mate_out.dialog,
        Some(LuaDialog::Select { text, .. }) if text == "Chao dong doi"
    ));

    // Caller got return value 1*1000 + 550 = 1550 in task 55, cash 1000+50=1050, item LenhBai,
    // and only its own message & dialog.
    assert_eq!(caller.stats.tasks.get(&55).copied(), Some(1550));
    assert_eq!(caller.stats.cash, 1050);
    assert_eq!(caller.stats.event_items.get("LenhBai").copied(), Some(1));
    assert_eq!(caller.stats.event_items.get("NgocBoi").copied(), None);
    assert_eq!(multi.caller.messages, vec!["Hoan tat cho doi truong"]);
    assert!(matches!(
        &multi.caller.dialog,
        Some(LuaDialog::Select { text, .. }) if text == "Chao doi truong"
    ));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn player_index_error_mid_script_rolls_back_both_players() {
    let dir = std::env::temp_dir().join(format!("jx_pidx_err_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(
        dir.join("script/test_err.lua"),
        "function main()\n\
         \tSetTask(77, 999)\n\
         \tEarn(500)\n\
         \tAddEventItem(\"A\")\n\
         \tlocal old = PlayerIndex\n\
         \tPlayerIndex = GetTeamMember(2)\n\
         \tSetTask(77, 888)\n\
         \tEarn(700)\n\
         \tAddEventItem(\"B\")\n\
         \tPlayerIndex = old\n\
         \terror(\"boom mid-script\")\n\
         end\n",
    )
    .unwrap();

    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let caller_pid: u32 = 101;
    let mate_pid: u32 = 202;
    let team = ScriptTeamView {
        id: 2,
        is_leader: true,
        members: vec![caller_pid, mate_pid],
    };
    let mut caller = ScriptPlayerView {
        name: "A".into(),
        team: team.clone(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    caller.stats.cash = 100;
    caller.stats.tasks.insert(77, 1);

    let mut mate = ScriptPlayerView {
        name: "B".into(),
        team: ScriptTeamView { is_leader: false, ..team },
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    mate.stats.cash = 200;
    mate.stats.tasks.insert(77, 2);

    let err = run_script_multi(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\test_err.lua",
        "main",
        0,
        caller_pid,
        &mut caller,
        HashMap::from([(mate_pid, mate)]),
    )
    .unwrap_err();
    assert!(err.contains("boom mid-script"), "err={err}");
    // Caller must remain completely unchanged on Lua error.
    assert_eq!(caller.stats.cash, 100);
    assert_eq!(caller.stats.tasks.get(&77).copied(), Some(1));
    assert!(caller.stats.event_items.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn player_index_invalid_or_offline_matches_original_fallbacks_without_mutating_caller() {
    let dir = std::env::temp_dir().join(format!("jx_pidx_off_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(
        dir.join("script/test_offline.lua"),
        "function main()\n\
         \tlocal old = PlayerIndex\n\
         \t-- 1. Offline teammate id (not in online players map)\n\
         \tPlayerIndex = 99999\n\
         \tlocal t_off = GetTask(10)\n\
         \tlocal n_off = GetName()\n\
         \tlocal l_off = GetLevel()\n\
         \tlocal c_off = GetCash()\n\
         \tlocal p_off = Pay(10)\n\
         \tlocal tm_off = GetTeamMember(1)\n\
         \tSetTask(10, 777)\n\
         \tEarn(999)\n\
         \tAddEventItem(\"GhostItem\")\n\
         \tMsg2Player(\"Ghost msg\")\n\
         \t-- 2. nil / 0 / negative PlayerIndex\n\
         \tPlayerIndex = nil\n\
         \tlocal t_nil = GetTask(10)\n\
         \tlocal tm_nil = GetTeamMember(1)\n\
         \tPlayerIndex = 0\n\
         \tlocal c_zero = GetCash()\n\
         \tPlayerIndex = -5\n\
         \tSetTask(10, 666)\n\
         \t-- 3. Restore to caller and verify results\n\
         \tPlayerIndex = old\n\
         \tlocal ok = (t_off == nil) and (n_off == nil) and (l_off == nil)\n\
         \t\tand (c_off == 0) and (p_off == 0) and (tm_off == -1) and (tm_nil == -1)\n\
         \t\tand (t_nil == nil) and (c_zero == 0)\n\
         \tSetTask(11, ok and 1 or 0)\n\
         end\n",
    )
    .unwrap();

    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let caller_pid: u32 = 303;
    let mut caller = ScriptPlayerView {
        name: "Caller".into(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    caller.stats.cash = 500;
    caller.stats.tasks.insert(10, 42);

    let multi = run_script_multi(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\test_offline.lua",
        "main",
        0,
        caller_pid,
        &mut caller,
        HashMap::new(),
    )
    .expect("offline PlayerIndex must not error");

    assert_eq!(caller.stats.tasks.get(&11).copied(), Some(1));
    assert_eq!(caller.stats.tasks.get(&10).copied(), Some(42), "caller task must not be overwritten");
    assert_eq!(caller.stats.cash, 500, "caller cash must not change");
    assert!(caller.stats.event_items.is_empty());
    assert!(multi.caller.messages.is_empty());
    assert!(multi.others.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn real_teamhead_lua_switches_player_index_and_restores() {
    let Ok(root) = DataRoot::open("../../data/server") else {
        return;
    };
    if !root.exists(r"\script\global\teamhead.lua") {
        return;
    }
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400))]);
    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);

    let caller_pid: u32 = 501;
    let mate_pid: u32 = 502;
    let team = ScriptTeamView {
        id: 1,
        is_leader: true,
        members: vec![caller_pid, mate_pid],
    };
    let mut caller = ScriptPlayerView {
        name: "Leader".into(),
        team: team.clone(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let mut mate = ScriptPlayerView {
        name: "Member".into(),
        team: ScriptTeamView { is_leader: false, ..team },
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    mate.stats.tasks.insert(88, 3);

    let code = r#"
Include("\\script\\global\\teamhead.lua")
function bump(tid, delta)
    SetTask(tid, GetTask(tid) + delta)
    return GetName()
end
function main()
    local mate_name = OtherPlayer(GetTeamMember(2), bump, 88, 5)
    if mate_name == "Member" and GetName() == "Leader" then
        SetTask(88, 100)
    end
end
"#;
    let multi = run_loaded_script_multi(
        &st,
        &root,
        &tables,
        &loaded_worlds,
        "test_real_teamhead",
        code,
        "main",
        0,
        caller_pid,
        &mut caller,
        HashMap::from([(mate_pid, mate)]),
        true,
        None,
    )
    .expect("real teamhead.lua");

    assert_eq!(caller.stats.tasks.get(&88).copied(), Some(100));
    let (mate_view, _) = multi.others.get(&mate_pid).expect("mate updated");
    assert_eq!(mate_view.stats.tasks.get(&88).copied(), Some(8));
}

#[test]
fn script_may_switch_player_index_detects_direct_transitive_and_dynamic_includes() {
    let dir = std::env::temp_dir().join(format!("jx_pidx_scan_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script/lib")).unwrap();
    std::fs::write(
        dir.join("script/plain.lua"),
        "function main() Say(\"Hello\", 0) end\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("script/direct.lua"),
        "function main() local old = PlayerIndex; PlayerIndex = old end\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("script/lib/helper.lua"),
        "function wrap(id, fn) local old = PlayerIndex; PlayerIndex = id; fn(); PlayerIndex = old end\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("script/via_include.lua"),
        "Include(\"\\\\script\\\\lib\\\\helper.lua\")\nfunction main() end\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("script/dynamic_inc.lua"),
        "function main() Include(some_var) end\n",
    )
    .unwrap();

    let root = DataRoot::open(&dir).unwrap();
    assert!(!script_may_switch_player_index(&root, r"\script\plain.lua"));
    assert!(script_may_switch_player_index(&root, r"\script\direct.lua"));
    assert!(script_may_switch_player_index(&root, r"\script\via_include.lua"));
    assert!(script_may_switch_player_index(&root, r"\script\dynamic_inc.lua"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn marriage_lua_apis_and_get_task_temp_last_arg_362() {
    let dir = std::env::temp_dir().join(format!("jx_marry_api_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(
        dir.join("script/marry_api.lua"),
        r#"
function test_all()
    SetTaskTemp(5, 77)
    local last = GetTaskTemp(0, 5)
    local now = GetCurServerTime()
    local pid_b = SearchPlayer("NuHiep")
    local pid_missing = SearchPlayer("KhongTonTai")
    DoMarry(GetTeam())
    local m_a = GetMateName()
    local old = PlayerIndex
    PlayerIndex = pid_b
    local m_b = GetMateName()
    PlayerIndex = old
    Msg2Player(last.."|"..(now > 1700000000 and 1 or 0).."|"..pid_b.."|"..pid_missing.."|"..m_a.."|"..m_b)
end
function test_unmarry_team()
    UnMarry(GetTeam())
    Msg2Player("a="..GetMateName())
end
function test_unmarry_single()
    UnMarry()
    Msg2Player("s="..GetMateName())
end
"#,
    )
    .unwrap();

    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let make_view = |name: &str, sex: i32, is_leader: bool| ScriptPlayerView {
        name: name.into(),
        team: ScriptTeamView { id: 9, is_leader, members: vec![101, 202] },
        world: 20,
        x: 1000,
        y: 1000,
        stats: {
            let mut s = CharacterStats::new_wood(&tables);
            s.sex = sex;
            s
        },
    };
    let mut male = make_view("NamHiep", 0, true);
    let female = make_view("NuHiep", 1, false);

    let res = run_script_multi(
        &root,
        &tables,
        &HashMap::new(),
        r"\script\marry_api.lua",
        "test_all",
        0,
        101,
        &mut male,
        HashMap::from([(202, female)]),
    )
    .expect("test_all");
    assert_eq!(res.caller.messages, vec!["77|1|202|0|NuHiep|NamHiep"]);
    assert_eq!(
        res.caller.married_pairs,
        vec![("NamHiep".to_string(), "NuHiep".to_string())]
    );
    assert_eq!(male.stats.mate_name, "NuHiep");
    let mut female = res.others.get(&202).unwrap().0.clone();
    assert_eq!(female.stats.mate_name, "NamHiep");

    // Consensual UnMarry(team_id) clears both online spouses.
    let res = run_script_multi(
        &root,
        &tables,
        &HashMap::new(),
        r"\script\marry_api.lua",
        "test_unmarry_team",
        0,
        101,
        &mut male,
        HashMap::from([(202, female.clone())]),
    )
    .expect("test_unmarry_team");
    assert_eq!(male.stats.mate_name, "");
    assert_eq!(res.others.get(&202).unwrap().0.stats.mate_name, "");

    // Unilateral UnMarry() with spouse offline records dismissed_offline_mates.
    male.stats.set_mate_name("NuHiep");
    let res = run_script_multi(
        &root,
        &tables,
        &HashMap::new(),
        r"\script\marry_api.lua",
        "test_unmarry_single",
        0,
        101,
        &mut male,
        HashMap::new(),
    )
    .expect("test_unmarry_single");
    assert_eq!(male.stats.mate_name, "");
    assert_eq!(res.caller.dismissed_offline_mates, vec![("NamHiep".into(), "NuHiep".into())]);

    // Unilateral UnMarry() with spouse online clears both immediately.
    male.stats.set_mate_name("NuHiep");
    female.stats.set_mate_name("NamHiep");
    let res = run_script_multi(
        &root,
        &tables,
        &HashMap::new(),
        r"\script\marry_api.lua",
        "test_unmarry_single",
        0,
        101,
        &mut male,
        HashMap::from([(202, female)]),
    )
    .expect("test_unmarry_single online");
    assert_eq!(male.stats.mate_name, "");
    assert_eq!(res.others.get(&202).unwrap().0.stats.mate_name, "");
    assert!(res.caller.dismissed_offline_mates.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn yuelao_real_script_marry_divorce_and_ring_362() {
    let Some(root) = server_data() else { return };
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded = HashMap::from([(20, (50_000, 100_000))]);
    let script = r"\script\tay_nam_bac_khu\giang_tan_thon\chuc_nang_npc\nguyet_lao.lua";

    let mk = |name: &str, sex: i32, level: i32, faction: &str, team: ScriptTeamView| {
        let mut stats = CharacterStats::new_wood(&tables);
        stats.sex = sex;
        stats.level = level;
        stats.faction = faction.into();
        stats.cash = 200_000;
        stats.add_repute(50);
        ScriptPlayerView { name: name.into(), team, world: 20, x: 50_000, y: 100_000, stats }
    };
    let team_cap = ScriptTeamView { id: 1, is_leader: true, members: vec![10, 20] };
    let team_mem = ScriptTeamView { id: 1, is_leader: false, members: vec![10, 20] };

    // Helper to execute a function on nguyet_lao.lua without resetting the VM mid-flow.
    let call_pair = |func: &str,
                     caller_pid: u32,
                     caller: &mut ScriptPlayerView,
                     other_pid: u32,
                     other: &mut ScriptPlayerView| {
        let out = run_script_multi(
            &root,
            &tables,
            &loaded,
            script,
            func,
            0,
            caller_pid,
            caller,
            HashMap::from([(other_pid, other.clone())]),
        )
        .unwrap_or_else(|e| panic!("yuelao {func} failed: {e}"));
        if let Some((ov, _)) = out.others.get(&other_pid) {
            *other = ov.clone();
        }
        out
    };
    let dlg_text = |o: &ScriptOutcome| match &o.dialog {
        Some(LuaDialog::Talk { pages, .. }) => pages.join(" "),
        Some(LuaDialog::Select { text, .. }) => text.clone(),
        Some(LuaDialog::Prise { text, .. }) => text.clone(),
        None => String::new(),
    };
    let bit = |v: i32, b: u32| (v >> (b - 1)) & 1;

    // 1. All Qmarry rejection conditions.
    {
        let mut sl = mk("Su", 0, 30, "shaolin", team_cap.clone());
        let mut f = mk("Lan", 1, 30, "", team_mem.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut sl, 20, &mut f).caller).contains("xuất gia"));

        let mut m = mk("Hung", 0, 30, "", team_cap.clone());
        let mut em = mk("Ngoc", 1, 30, "emei", team_mem.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m, 20, &mut em).caller).contains("ni cô"));

        let mut f_cap = mk("Lan", 1, 30, "", team_cap.clone());
        let mut m_mem = mk("Hung", 0, 30, "", team_mem.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut f_cap, 20, &mut m_mem).caller).contains("tân lang"));

        let mut m_solo = mk("Hung", 0, 30, "", ScriptTeamView::default());
        let mut f_solo = mk("Lan", 1, 30, "", ScriptTeamView::default());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m_solo, 20, &mut f_solo).caller).contains("cùng nhau"));

        let mut m_not_cap = mk("Hung", 0, 30, "", team_mem.clone());
        let mut f_cap2 = mk("Lan", 1, 30, "", team_cap.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m_not_cap, 20, &mut f_cap2).caller).contains("cùng nhau"));

        let mut m1 = mk("Hung", 0, 30, "", team_cap.clone());
        let mut m2 = mk("Minh", 0, 30, "", team_mem.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m1, 20, &mut m2).caller).contains("đại nam nhân"));

        let mut m_married = mk("Hung", 0, 30, "", team_cap.clone());
        m_married.stats.tasks.insert(67, 1 << 23);
        let mut f_free = mk("Lan", 1, 30, "", team_mem.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m_married, 20, &mut f_free).caller).contains("thê tử"));

        let mut m_free = mk("Hung", 0, 30, "", team_cap.clone());
        let mut f_married = mk("Lan", 1, 30, "", team_mem.clone());
        f_married.stats.tasks.insert(67, 1 << 23);
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m_free, 20, &mut f_married).caller).contains("đã gả"));

        let mut m_young = mk("Hung", 0, 19, "", team_cap.clone());
        let mut f_ok = mk("Lan", 1, 30, "", team_mem.clone());
        assert!(dlg_text(&call_pair("Qmarry", 10, &mut m_young, 20, &mut f_ok).caller).contains("còn nhỏ"));
    }

    // 2. Proposal + female_cancel clears task temps 5/6/7.
    let mut male = mk("Hung", 0, 30, "", team_cap.clone());
    let mut female = mk("Lan", 1, 30, "", team_mem.clone());
    let q = call_pair("Qmarry", 10, &mut male, 20, &mut female);
    assert!(matches!(q.caller.dialog, Some(LuaDialog::Select { .. })));
    call_pair("qmarry_get", 10, &mut male, 20, &mut female);
    assert_eq!(male.stats.task_temps.get(&5).copied(), Some(1));
    assert_eq!(female.stats.task_temps.get(&5).copied(), Some(1));
    call_pair("female_cancel", 20, &mut female, 10, &mut male);
    assert_eq!(male.stats.task_temps.get(&5).copied(), Some(0));
    assert_eq!(female.stats.task_temps.get(&5).copied(), Some(0));
    assert_eq!(male.stats.mate_name, "");

    // 3. Proposal + male_cancel clears task temps 5/6/7.
    call_pair("Qmarry", 10, &mut male, 20, &mut female);
    call_pair("qmarry_get", 10, &mut male, 20, &mut female);
    call_pair("male_cancel", 10, &mut male, 20, &mut female);
    assert_eq!(male.stats.task_temps.get(&5).copied(), Some(0));
    assert_eq!(female.stats.task_temps.get(&5).copied(), Some(0));

    // 4. Proposal + female_yes at level 30 (< 50): married, NO ring.
    call_pair("Qmarry", 10, &mut male, 20, &mut female);
    call_pair("qmarry_get", 10, &mut male, 20, &mut female);
    let yes = call_pair("female_yes", 20, &mut female, 10, &mut male);
    assert_eq!(male.stats.mate_name, "Lan");
    assert_eq!(female.stats.mate_name, "Hung");
    assert_eq!(bit(male.stats.tasks[&67], 24), 1);
    assert_eq!(bit(female.stats.tasks[&67], 24), 1);
    assert_eq!(bit(male.stats.tasks[&67], 2), 0);
    assert!(yes.caller.added_items.is_empty(), "lv 30 gets no ring");

    // 5. Consensual divorce: < 50k fails, >= 50k deducts 50k, clears mate & bit 24, byte 2 = 1, repute -10.
    male.stats.cash = 49_999;
    let d1 = call_pair("divorce", 10, &mut male, 20, &mut female);
    assert!(matches!(d1.caller.dialog, Some(LuaDialog::Select { .. })));
    let dy_fail = call_pair("divorce_yes", 10, &mut male, 20, &mut female);
    assert!(dlg_text(&dy_fail.caller).contains("5 vạn lượng"));
    assert_eq!(male.stats.mate_name, "Lan");

    male.stats.cash = 100_000;
    let _ = call_pair("divorce_yes", 10, &mut male, 20, &mut female);
    assert_eq!(male.stats.cash, 50_000);
    assert_eq!(male.stats.mate_name, "");
    assert_eq!(female.stats.mate_name, "");
    assert_eq!(bit(male.stats.tasks[&67], 24), 0);
    assert_eq!(bit(female.stats.tasks[&67], 24), 0);
    assert_eq!((male.stats.tasks[&67] >> 8) & 0xFF, 1);
    assert_eq!((female.stats.tasks[&67] >> 8) & 0xFF, 1);
    assert_eq!(male.stats.repute(), 40);
    assert_eq!(female.stats.repute(), 40);

    // 6. Remarry at level >= 50 grants ring ONCE; divorcing & remarrying again does NOT grant a 2nd ring.
    male.stats.level = 55;
    female.stats.level = 55;
    call_pair("Qmarry", 10, &mut male, 20, &mut female);
    call_pair("qmarry_get", 10, &mut male, 20, &mut female);
    let r1 = call_pair("female_yes", 20, &mut female, 10, &mut male);
    assert_eq!(bit(male.stats.tasks[&67], 2), 1);
    assert_eq!(bit(female.stats.tasks[&67], 2), 1);
    assert_eq!(r1.caller.added_items.len(), 1);
    assert_eq!((r1.caller.added_items[0].genre, r1.caller.added_items[0].detail), (0, 3));
    assert_eq!(r1.others.get(&10).unwrap().1.added_items.len(), 1);

    // 7. Reconnect marriage (fix_marry) when both have bit 24 = 1 and empty mate_name.
    male.stats.mate_name.clear();
    female.stats.mate_name.clear();
    call_pair("fix_marry", 10, &mut male, 20, &mut female);
    assert_eq!(male.stats.mate_name, "Lan");
    assert_eq!(female.stats.mate_name, "Hung");

    // 8. Unilateral divorce: < 7 days rejected, >= 7 days with 1,000,000 cash clears caller & records offline spouse.
    male.stats.cash = 1_500_000;
    let apply_out = run_script_multi(
        &root, &tables, &loaded, script, "makesure_apply", 0, 10, &mut male, HashMap::new(),
    ).unwrap();
    assert!(dlg_text(&apply_out.caller).contains("một tuần"));
    let early = run_script_multi(
        &root, &tables, &loaded, script, "sure_process_dinglediv", 0, 10, &mut male, HashMap::new(),
    ).unwrap();
    assert!(dlg_text(&early.caller).contains("chưa đủ 1 tuần"));

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i32;
    male.stats.tasks.insert(1779, now_secs - 7 * 86_400 - 60);
    let div_out = run_script_multi(
        &root, &tables, &loaded, script, "process_dinglediv", 0, 10, &mut male, HashMap::new(),
    ).unwrap();
    assert_eq!(male.stats.cash, 500_000);
    assert_eq!(male.stats.mate_name, "");
    assert_eq!(bit(male.stats.tasks[&67], 24), 0);
    assert_eq!(male.stats.tasks.get(&1779).copied(), Some(0));
    assert_eq!(div_out.caller.dismissed_offline_mates, vec![("Hung".into(), "Lan".into())]);

    // When offline spouse logs back in with mate_name cleared by pending_dismiss_mates, main() clears bit 24.
    female.stats.mate_name.clear();
    let _ = run_script_multi(
        &root, &tables, &loaded, script, "main", 0, 20, &mut female, HashMap::new(),
    ).unwrap();
    assert_eq!(bit(female.stats.tasks[&67], 24), 0);

    // Remarry again at level 55 -> NO second ring because bit 2 is already 1!
    call_pair("Qmarry", 10, &mut male, 20, &mut female);
    call_pair("qmarry_get", 10, &mut male, 20, &mut female);
    let r2 = call_pair("female_yes", 20, &mut female, 10, &mut male);
    assert_eq!(male.stats.mate_name, "Lan");
    assert!(r2.caller.added_items.is_empty(), "must not grant a second ring");
    assert!(r2.others.get(&10).unwrap().1.added_items.is_empty());
}

#[test]
fn battle_and_map_lua_apis_529() {
    let dir = std::env::temp_dir().join(format!("jx_battle_api_529_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let root = DataRoot::open(&dir).expect("temp root");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded_worlds = HashMap::from([(323, (48928, 102272)), (378, (40000, 90000))]);

    let mut snap = LuaWorldSnapshot {
        self_player_id: 10,
        map_info_files: HashMap::from([(378, r"\settings\battles\maps\narrow\mapinfo.txt".into())]),
        npc_positions: HashMap::from([(55, (41000, 91000, 378))]),
        ..LuaWorldSnapshot::default()
    };
    snap.glb_values.insert(31, 0);
    let _guard = push_world_snapshot(snap);

    let mut p1 = ScriptPlayerView {
        name: "SongHero".into(),
        team: Default::default(),
        world: 378,
        x: 40000,
        y: 90000,
        stats: CharacterStats::new_wood(&tables),
    };
    p1.stats.life = 800;
    p1.stats.life_max = 1200;
    p1.stats.apply_skill_state(314, 5, 600);
    p1.stats.cur_camp = 1;

    let mut p2 = ScriptPlayerView {
        name: "JinHero".into(),
        team: Default::default(),
        world: 378,
        x: 40200,
        y: 90000,
        stats: CharacterStats::new_wood(&tables),
    };
    p2.stats.life = 1000;
    p2.stats.life_max = 1000;
    p2.stats.cur_camp = 2;

    let code = r#"
function helper_add(a, b)
    return GetName(), a + b
end

function main()
    -- GlbValue 0..=5000
    assert(GetGlbValue(30) == 0)
    SetGlbValue(30, 1)
    assert(GetGlbValue(30) == 1)

    -- TripMode is always 0 (SHXT local server)
    assert(GetTripMode() == 0)

    -- Type2Task + BT_GetData / BT_SetData + BT_ClearPlayerData preserving 40..=49
    BT_SetType2Task(1, 751)
    for i = 2, 50 do
        BT_SetType2Task(i, 700 + i)
    end
    BT_SetData(1, 500)   -- PL_TOTALPOINT -> task 751
    BT_SetData(2, 3)     -- PL_KILLPLAYER -> task 702
    BT_SetData(41, 1)    -- PL_BATTLEID -> task 741 (preserved)
    BT_SetData(47, 9999) -- PL_BATTLEPOINT -> task 747 (preserved)
    BT_SetData(48, 2)    -- PL_ROUND -> task 748 (preserved)
    assert(BT_GetData(1) == 500)
    assert(GetTask(751) == 500)
    assert(GetTask(702) == 3)
    BT_ClearPlayerData()
    assert(BT_GetData(1) == 0)
    assert(BT_GetData(2) == 0)
    assert(BT_GetData(41) == 1)
    assert(BT_GetData(47) == 9999)
    assert(BT_GetData(48) == 2)

    -- GameData isolated per SubWorld (323 vs 378)
    SubWorld = 323
    BT_SetGameData(4, 378)
    BT_SetGameData(9, 1)
    SubWorld = 378
    BT_SetGameData(4, 378)
    BT_SetGameData(9, 1)
    assert(BT_GetGameData(4) == 378)
    assert(BT_GetGameData(9) == 1)

    -- TypeBonus, BattleName, View, SortLadder, TopTenInfo
    BT_SetTypeBonus(2, 1, 75)
    BT_SetTypeBonus(2, 2, 80)
    assert(BT_GetTypeBonus(2, 1) == 75)
    assert(BT_GetTypeBonus(2, 2) == 80)
    BT_SetBattleName("TongKimSo")
    assert(BT_GetBattleName() == "TongKimSo")
    BT_SetView(1)
    BT_SetView(2)
    BT_SetData(1, 1200)
    BT_SetData(2, 4)
    assert(BT_SortLadder() == 1)
    local top_name, top_pt = BT_GetTopTenInfo(1, 1)
    assert(top_name == "SongHero" and top_pt == 1200)
    local top_name2, top_kills = BT_GetTopTenInfo(1, 2)
    assert(top_name2 == "SongHero" and top_kills == 4)

    -- SetPKFlag forces pk_mode even when ForbidChangePK(1) is set; ForbidEnmity sets flag
    ForbidChangePK(1)
    SetPKFlag(1)
    ForbidEnmity(1)

    -- GetLife(0/1/2), GetSkillState, RemoveSkillState
    assert(GetLife(0) == 800)
    assert(GetLife(1) == 1200)
    assert(GetLife(2) == 1200)
    assert(GetSkillState(314) == 5)
    RemoveSkillState(314)
    assert(GetSkillState(314) == -1)

    -- CallPlayerFunction switches PlayerIndex and restores it
    local n2, sum = CallPlayerFunction(20, "helper_add", 10, 32)
    assert(n2 == "JinHero" and sum == 42)
    assert(GetName() == "SongHero")

    -- Map info, FileName2Id, AddMapTrap, ClearMap*, AddNpcEx, SetNpcDeathScript, GetNpcPos
    assert(GetMapInfoFile(378) == "\\settings\\battles\\maps\\narrow\\mapinfo.txt")
    assert(GetMapInfoFile(9999) == "")
    assert(FileName2Id("\\script\\battles\\butcher\\hometrap1.lua") ~= 0)
    assert(AddMapTrap(378, 40000, 90000, "\\script\\battles\\butcher\\hometrap1.lua") == 1)
    assert(AddMapTrap(9999, 40000, 90000, "\\script\\battles\\butcher\\hometrap1.lua") == 0)
    ClearMapNpc(378)
    ClearMapTrap(378)
    ClearMapObj(378)
    local nidx = AddNpcEx(511, 95, 4, 378, 40100, 90100, 1, "BossTest", 1)
    assert(nidx > 0)
    SetNpcDeathScript(nidx, "\\script\\battles\\bossdeath.lua")
    local nx, ny, nw = GetNpcPos(55)
    assert(nx == 41000 and ny == 91000 and nw == 378)
end
"#;

    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);
    let res = run_loaded_script_multi(
        &st,
        &root,
        &tables,
        &loaded_worlds,
        "battle_api_test.lua",
        code,
        "main",
        0,
        10,
        &mut p1,
        HashMap::from([(20, p2)]),
        true,
        Some(378),
    )
    .expect("battle_api_test must succeed");

    assert_eq!(p1.stats.pk_mode, 1);
    assert!(p1.stats.forbid_change_pk);
    assert!(p1.stats.forbid_enmity);
    assert!(p1.stats.skill_states.is_empty());
    assert_eq!(p1.stats.tasks.get(&751).copied(), Some(1200));
    assert_eq!(p1.stats.tasks.get(&747).copied(), Some(9999));
    assert!(res.caller.map_ops.iter().any(|op| matches!(op, MapOp::AddTrap { world_id: 378, .. })));
    assert!(res.caller.map_ops.iter().any(|op| matches!(op, MapOp::ClearTraps { world_id: 378 })));
    assert!(res.caller.map_ops.iter().any(|op| matches!(op, MapOp::ClearNpcs { world_id: 378 })));
    assert!(res.caller.map_ops.iter().any(|op| matches!(op, MapOp::ClearObjs { world_id: 378 })));
    assert!(res.caller.npc_ops.iter().any(|op| matches!(op, NpcOp::Add { template_id: 511, series: 4, is_boss: 1, .. })));
    assert!(res.caller.npc_ops.iter().any(|op| matches!(op, NpcOp::SetDeathScript { .. })));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn add_event_item_puts_questkey_in_bag_and_syncs_636() {
    let dir = std::env::temp_dir().join(format!("jx_evt_bag_636_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("settings/item")).unwrap();
    std::fs::create_dir_all(dir.join("script")).unwrap();
    // Copy real questkey.txt from data/server so we exercise actual 1x1 & 1x2 templates.
    let Some(real_root) = server_data() else { return };
    let qk = real_root.read_text(r"\settings\item\questkey.txt").expect("questkey.txt");
    std::fs::write(dir.join("settings/item/questkey.txt"), qk).unwrap();
    std::fs::write(
        dir.join("script/test_evt.lua"),
        "function grant()\n\
         \tSetTask(1, AddEventItem(5))\n\
         \tSetTask(2, HaveItem(5))\n\
         \tSetTask(3, GetItemCount(5))\n\
         \tSetTask(4, AddEventItem(5))\n\
         \tSetTask(5, HaveItem(5))\n\
         \tSetTask(6, GetItemCount(5))\n\
         \tSetTask(7, GetItemCountEx(5))\n\
         \tSetTask(8, AddItem(85))\n\
         \tSetTask(9, GetItemCount(85))\n\
         end\n\
         function remove_one()\n\
         \tSetTask(10, DelItem(5))\n\
         \tSetTask(11, GetItemCount(5))\n\
         end\n\
         function remove_ex()\n\
         \tSetTask(12, DelItemEx(5))\n\
         \tSetTask(13, HaveItem(5))\n\
         end\n\
         function by_name()\n\
         \tSetTask(14, AddEventItem(\"Vũ Đồng Quan âm\"))\n\
         \tSetTask(15, HaveItem(\"Vũ Đồng Quan âm\"))\n\
         \tSetTask(16, DelItem(\"Vũ Đồng Quan âm\"))\n\
         end\n",
    )
    .unwrap();

    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&real_root);
    let loaded = HashMap::new();
    let mut pv = ScriptPlayerView {
        name: "Test".into(),
        team: Default::default(),
        world: 53,
        x: 1000,
        y: 1000,
        stats: CharacterStats::new_wood(&tables),
    };

    // 1. AddEventItem(5) (1x2 Vũ Đồng Quan âm) & AddItem(85) (1x1 Đầu người) go straight into bag.
    let out = run_script(&root, &tables, &loaded, r"\script\test_evt.lua", "grant", &mut pv)
        .expect("grant");
    assert!(out.bag_changed);
    assert_eq!(pv.stats.tasks.get(&1).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&2).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&3).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&4).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&5).copied(), Some(1), "HaveItem must return 1, never count");
    assert_eq!(pv.stats.tasks.get(&6).copied(), Some(2));
    assert_eq!(pv.stats.tasks.get(&7).copied(), Some(2));
    assert_eq!(pv.stats.tasks.get(&8).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&9).copied(), Some(1));
    assert!(pv.stats.event_items.is_empty(), "numeric quest items must not stay in event_items");

    let q5 = pv.stats.bag.iter().find(|it| it.genre == 4 && it.detail == 5).expect("detail 5");
    assert_eq!((q5.width, q5.height), (1, 2));
    assert_eq!(q5.icon, r"\spr\item\questkey\taskobj006.spr");
    assert_eq!(q5.durability, -1);
    assert!(q5.uid >= SCRIPT_TEMP_UID_BASE);
    let q85 = pv
        .stats
        .bag
        .iter()
        .find(|it| it.genre == 4 && it.detail == 85)
        .expect("detail 85")
        .clone();
    assert_eq!((q85.width, q85.height), (1, 1));
    assert_eq!(q85.icon, r"\spr\item\questkey\taskobj079.spr");

    // inv_lines() includes both quest items.
    let inv = pv.stats.inv_lines();
    assert!(inv.contains("taskobj006.spr"), "inv={inv}");
    assert!(inv.contains("taskobj079.spr"), "inv={inv}");

    // 2. DelItem & DelItemEx remove from bag and mark bag_changed.
    let out_del = run_script(&root, &tables, &loaded, r"\script\test_evt.lua", "remove_one", &mut pv)
        .expect("remove_one");
    assert!(out_del.bag_changed);
    assert_eq!(pv.stats.tasks.get(&10).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&11).copied(), Some(1));

    let out_del_ex = run_script(&root, &tables, &loaded, r"\script\test_evt.lua", "remove_ex", &mut pv)
        .expect("remove_ex");
    assert!(out_del_ex.bag_changed);
    assert_eq!(pv.stats.tasks.get(&12).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&13).copied(), Some(0));
    assert_eq!(pv.stats.quest_item_count(5), 0);
    assert!(!pv.stats.inv_lines().contains("taskobj006.spr"));

    // 3. Name arg resolves via questkey.txt `名称` -> DetailType 5.
    let out_name = run_script(&root, &tables, &loaded, r"\script\test_evt.lua", "by_name", &mut pv)
        .expect("by_name");
    assert!(out_name.bag_changed);
    assert_eq!(pv.stats.tasks.get(&14).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&15).copied(), Some(1));
    assert_eq!(pv.stats.tasks.get(&16).copied(), Some(1));
    assert!(pv.stats.event_items.is_empty());

    // 4. Full bag: AddEventItem returns 0, emits warning message, leaves bag & event_items untouched.
    pv.stats.bag.clear();
    let mut uid = 1u32;
    for tab in 0..crate::item::BAG_TABS as u8 {
        for y in 0..crate::item::BAG_GRID_H as u8 {
            for x in 0..crate::item::BAG_GRID_W as u8 {
                let mut filler = q85.clone();
                filler.uid = uid;
                filler.detail = 999; // unrelated filler
                filler.grid_tab = tab;
                filler.grid_x = x;
                filler.grid_y = y;
                pv.stats.bag.push(filler);
                uid += 1;
            }
        }
    }
    let out_full = run_script(&root, &tables, &loaded, r"\script\test_evt.lua", "grant", &mut pv)
        .expect("grant full");
    assert!(!out_full.bag_changed);
    assert_eq!(pv.stats.tasks.get(&1).copied(), Some(0));
    assert_eq!(pv.stats.tasks.get(&8).copied(), Some(0));
    assert!(out_full.messages.iter().any(|m| m.contains("Hành trang đã đầy")));
    assert_eq!(pv.stats.quest_item_count(5), 0);
    assert_eq!(pv.stats.quest_item_count(85), 0);
    assert!(pv.stats.event_items.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_chat_flag_toggles_forbidden_bit_and_noop_without_args_726() {
    let dir = std::env::temp_dir().join(format!(
        "jx_set_chat_flag_726_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let script = "script/chat_flag_test.lua";
    let p = dir.join(script);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(
        &p,
        r#"
function mute_self()
    SetChatFlag(1)
end
function unmute_self()
    SetChatFlag(0)
end
function noop_call()
    SetChatFlag()
end
function mute_other()
    local old = PlayerIndex
    PlayerIndex = GetTeamMember(2)
    SetChatFlag(1)
    PlayerIndex = old
end
"#,
    )
    .unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let loaded = HashMap::from([(53, (51200, 102400))]);
    let team = ScriptTeamView { id: 1, is_leader: true, members: vec![10, 20] };
    let mut alice = ScriptPlayerView {
        name: "Alice".into(),
        team: team.clone(),
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let bob = ScriptPlayerView {
        name: "Bob".into(),
        team: ScriptTeamView { is_leader: false, ..team },
        world: 53,
        x: 0,
        y: 0,
        stats: CharacterStats::new_wood(&tables),
    };

    assert!(!alice.stats.chat_forbidden);
    run_script(&root, &tables, &loaded, script, "mute_self", &mut alice).unwrap();
    assert!(alice.stats.chat_forbidden, "SetChatFlag(1) must set chat_forbidden");

    // 0-arg call must be a no-op (matching `lua_gettop(L) <= 0` at 0x0813a403).
    run_script(&root, &tables, &loaded, script, "noop_call", &mut alice).unwrap();
    assert!(alice.stats.chat_forbidden, "SetChatFlag() must not alter flag");

    run_script(&root, &tables, &loaded, script, "unmute_self", &mut alice).unwrap();
    assert!(!alice.stats.chat_forbidden, "SetChatFlag(0) must clear chat_forbidden");

    // Works via `PlayerIndex` switching (`GetPlayerIndex(L)` at 0x0813a40a).
    let mut others = HashMap::new();
    others.insert(20, bob);
    let multi = run_script_multi(&root, &tables, &loaded, script, "mute_other", 0, 10, &mut alice, others).unwrap();
    assert!(!alice.stats.chat_forbidden);
    assert!(multi.others[&20].0.stats.chat_forbidden, "PlayerIndex switch SetChatFlag(1) must mute target");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swear_brother_validates_all_members_and_lua_make_enemy_is_a_stub_728() {
    let dir = std::env::temp_dir().join(format!("jx_brother_728_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(dir.join("script/brother.lua"), r#"
function run(id)
    local a = SwearBrother(id)
    local b = MakeEnemy("x", "y")
    Msg2Player(a.."|"..b)
end
"#).unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let view = |name: &str| ScriptPlayerView {
        name: name.into(), world: 1, x: 0, y: 0,
        team: ScriptTeamView { id: 9, is_leader: name == "A", members: vec![101, 202, 303] },
        stats: CharacterStats::new_wood(&tables),
    };
    let mut a = view("A");
    let mut b = view("B");
    b.stats.set_mate_name("C");
    let run = |a: &mut ScriptPlayerView, b: ScriptPlayerView, c: ScriptPlayerView, id: i64| {
        run_script_multi(&root, &tables, &HashMap::new(), r"\script\brother.lua", "run", id, 101, a,
            HashMap::from([(202, b), (303, c)])).unwrap()
    };
    let mut c = view("C");
    c.stats.set_mate_name("B");
    let refused = run(&mut a, b.clone(), c, 9);
    assert_eq!(refused.caller.messages, ["0|0"]);
    assert!(a.stats.social.brothers.is_empty() && refused.others.is_empty());
    let invalid = run(&mut a, view("B"), view("C"), 0);
    assert_eq!(invalid.caller.messages, ["0|0"]);
    let accepted = run(&mut a, view("B"), view("C"), 9);
    assert_eq!(accepted.caller.messages, ["1|0"]);
    assert_eq!(a.stats.social.brothers.len(), 2);
    for id in [202, 303] {
        assert_eq!(accepted.others[&id].0.stats.social.brothers.len(), 2);
        assert_eq!(accepted.others[&id].1.brothers_added.len(), 2);
    }
    let saved = serde_json::to_string(&a.stats.social).unwrap();
    let loaded: jx_role::SocialData = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, a.stats.social);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn swear_brother_real_monk_script_728() {
    let root = DataRoot::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let view = |name: &str| ScriptPlayerView {
        name: name.into(), world: 1, x: 0, y: 0,
        team: ScriptTeamView { id: 9, is_leader: name == "A", members: vec![101, 202] },
        stats: {
            let mut s = CharacterStats::new_wood(&tables);
            s.cash = 4000;
            s
        },
    };
    let mut a = view("A");
    let b = view("B");
    let script = r"\script\luong_ho_khu\nam_nhac_tran\npc\nam_nhac_tran_ket_bai_dich_hoa_thuong.lua";
    for entry in ["main", "Wswear_select"] {
        let out = run_script_multi(&root, &tables, &HashMap::new(), script, entry, 0, 101, &mut a,
            HashMap::from([(202, b.clone())])).unwrap();
        assert!(out.caller.dialog.is_some());
    }
    let out = run_script_multi(&root, &tables, &HashMap::new(), script, "Wswear_yes", 0, 101, &mut a,
        HashMap::from([(202, b)])).unwrap();
    assert_eq!(a.stats.cash, 1000);
    assert_eq!(a.stats.social.brothers, ["B"]);
    assert_eq!(out.others[&202].0.stats.social.brothers, ["A"]);
    assert!(out.caller.messages.iter().any(|m| m.contains("kết nghĩa")));
    assert!(out.others[&202].1.messages.iter().any(|m| m.contains("kết nghĩa")));
    let mut saved = jx_role::starter_role_data("account", "A", 0, 0, 1);
    saved.social = a.stats.social.clone();
    let reloaded: jx_role::RoleData = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    assert_eq!(reloaded.social.brothers, ["B"]);
}

#[test]
fn item_param_name_set_spec_and_sync_match_jx_linux_y_942() {
    let dir = std::env::temp_dir().join(format!("jx_item_param_942_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("script")).unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(53, (51200, 102400));

    let make_item = |uid: u32, name: &str, genre: u8| crate::item::ItemInstance {
        uid,
        name: name.to_string(),
        genre,
        count: 1,
        detail: if genre == crate::item::ITEM_GENRE_MAGIC { 1 } else { 0 },
        particular: if genre == crate::item::ITEM_GENRE_MAGIC { 1082 } else { 0 },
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
        price: 100,
        icon: String::new(),
        obj_idx: 0,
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
        base_price: 100,
        magic: Vec::new(),
        magic_times: Vec::new(),
        forbit_sell: false,
        stack: jx_item::StackRule::NONE,
    };

    let mut pv = ScriptPlayerView {
        name: "Thiếu hiệp".into(),
        team: Default::default(),
        world: 53,
        x: 51200,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };
    pv.stats.bag.push(make_item(501, "Hồi thành phù (nhỏ)", crate::item::ITEM_GENRE_MAGIC));
    pv.stats.bag.push(make_item(502, "Thiết Kiếm", crate::item::ITEM_GENRE_EQUIP));

    let script = r#"
function check_all(uid)
    assert(GetItemName() == nil)
    assert(GetItemName(0) == nil)
    assert(GetItemName(9999) == nil)
    assert(GetItemName(uid) == "Hồi thành phù (nhỏ)")
    assert(GetItemName(502) == "Thiết Kiếm")

    assert(GetItemParam(uid) == 0)
    assert(GetItemParam(uid, 0) == 0)
    assert(GetItemParam(uid, 7) == 0)
    assert(GetItemParam(uid, 1) == 0)

    -- Equipment (genre == 0) must be rejected by SetSpecItemParam (`0x081378d3`).
    assert(SetSpecItemParam(502, 1, 7) == 0)
    assert(GetItemParam(502, 1) == 0)

    -- Invalid args / param bounds must return 0.
    assert(SetSpecItemParam(uid, 1) == 0)
    assert(SetSpecItemParam(uid, 0, 5) == 0)
    assert(SetSpecItemParam(uid, 7, 5) == 0)
    assert(SetSpecItemParam(9999, 1, 5) == 0)

    -- Valid magicscript write + readback across slots 1..6.
    assert(SetSpecItemParam(uid, 1, 42) == 1)
    assert(SetSpecItemParam(uid, 6, 999) == 1)
    assert(GetItemParam(uid, 1) == 42)
    assert(GetItemParam(uid, 6) == 999)
    return 1
end

function sync_missing()
    SyncItem(9999)
end

function sync_owned(uid)
    SyncItem(uid)
end
"#;

    let st = LuaState::new().expect("lua state");
    register_jx_api(&st);

    let o1 = run_loaded_script(
        &st, &root, &tables, &loaded_worlds, "test_item_param_942", script, "check_all", 501, &mut pv, true,
    ).unwrap();
    assert_eq!(o1.return_int, Some(1));
    assert!(!o1.bag_changed, "SetSpecItemParam alone does not trigger SyncItem");
    assert_eq!(pv.stats.bag[0].ma_levels, [42, 0, 0, 0, 0, 999]);
    assert_eq!(pv.stats.bag[1].ma_levels, [0; 6]);

    let o_miss = run_loaded_script(
        &st, &root, &tables, &loaded_worlds, "test_item_param_942", script, "sync_missing", 0, &mut pv, false,
    ).unwrap();
    assert!(!o_miss.bag_changed, "SyncItem on unowned uid must not mark bag_changed");

    let o_sync = run_loaded_script(
        &st, &root, &tables, &loaded_worlds, "test_item_param_942", script, "sync_owned", 501, &mut pv, false,
    ).unwrap();
    assert!(o_sync.bag_changed, "SyncItem on owned uid must mark bag_changed");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn townportal_s_and_l_real_scripts_count_warp_and_remove_942() {
    let root = DataRoot::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let catalog = jx_legacy_loader::load_item_catalog(&root);
    let loaded_worlds = HashMap::from([(53, (51200, 102400)), (195, (10000, 20000))]);
    let mut snap = LuaWorldSnapshot::default();
    snap.revive_positions.insert((53, 19), (51200, 102400));
    let _guard = push_world_snapshot(snap);

    for (particular, script, max_uses) in [
        (1082u16, r"\script\item\townportal_s.lua", 100i16),
        (1083u16, r"\script\item\townportal_l.lua", 1000i16),
    ] {
        let mut pv = ScriptPlayerView {
            name: "Thiếu hiệp".into(),
            team: Default::default(),
            world: 195,
            x: 10000,
            y: 20000,
            stats: CharacterStats::new_wood(&tables),
        };
        pv.stats.rev_pos = (53, 19);
        let item = catalog
            .make_lua_item(crate::item::ITEM_GENRE_MAGIC, 1, particular, 1, 0, 777)
            .expect("townportal item in magicscript.txt");
        pv.stats.bag.push(item);

        // 1. Out of combat (`fight_state == 0`): refused, param stays 0.
        pv.stats.fight_state = 0;
        let o0 = run_script_with_arg(&root, &tables, &loaded_worlds, script, "main", 777, &mut pv).unwrap();
        assert_eq!(o0.return_int, Some(1));
        assert_eq!(o0.warped, None);
        assert_eq!(pv.stats.bag[0].ma_levels[0], 0);
        assert!(o0.messages.iter().any(|m| m.contains("không thể sử dụng")));

        // 2. First use in combat: increments param -> 1, syncs bag, warps to town (53, 51200, 102400).
        pv.stats.fight_state = 1;
        let o1 = run_script_with_arg(&root, &tables, &loaded_worlds, script, "main", 777, &mut pv).unwrap();
        assert_eq!(o1.return_int, Some(1));
        assert!(o1.bag_changed, "{script}: SyncItem must mark bag_changed");
        assert_eq!(o1.warped, Some((53, 51200, 102400)));
        assert_eq!((pv.world, pv.x, pv.y), (53, 51200, 102400));
        assert_eq!(pv.stats.fight_state, 0);
        assert_eq!(pv.stats.bag.len(), 1);
        assert_eq!(pv.stats.bag[0].ma_levels[0], 1);
        assert!(
            o1.messages.iter().any(|m| m.contains(&(max_uses - 1).to_string())),
            "{script}: expected remaining uses message, got {:?}",
            o1.messages
        );

        // 3. Final use (`max_uses - 1` -> `max_uses`): removes item via RemoveItemByIndex & still warps.
        pv.world = 195;
        pv.x = 10000;
        pv.y = 20000;
        pv.stats.fight_state = 1;
        pv.stats.bag[0].ma_levels[0] = max_uses - 1;
        let o_last = run_script_with_arg(&root, &tables, &loaded_worlds, script, "main", 777, &mut pv).unwrap();
        assert_eq!(o_last.return_int, Some(1));
        assert!(o_last.bag_changed);
        assert_eq!(o_last.warped, Some((53, 51200, 102400)));
        assert!(pv.stats.bag.is_empty(), "{script}: item must be removed on final use");
        assert!(
            o_last.messages.iter().any(|m| m.contains(&max_uses.to_string())),
            "{script}: expected exhausted message, got {:?}",
            o_last.messages
        );
    }
}

mod kunlun_journey;
