use super::*;

fn assert_emei_shxt_grants_vuwa(root: &DataRoot, tables: &PlayerTables, script: &str) {
    let source = root.read_text(script).unwrap();
    let has_support = source.lines().any(|line| line.trim_start().starts_with("function HoTroSkill("));
    for (function, argument) in [("add_em", 90), ("HoTroSkill", 0)] {
        if function == "HoTroSkill" && !has_support {
            continue; // This helper is absent from the original SHXT client script.
        }
        for previously_learned in [false, true] {
            let mut player = ScriptPlayerView {
                name: String::new(),
                team: Default::default(), world: 53, x: 0, y: 0,
                stats: CharacterStats::new_wood(tables),
            };
            player.stats.faction = "emei".into();
            // The original SHXT add_em only restores 332 after a reset that recorded it.
            player.stats.task_temps.insert(20, 332);
            if previously_learned {
                for id in [712, 1061, 1062, 1114] { player.stats.learn_magic(id, 3); }
            }
            run_script_with_arg(
                root, tables, &HashMap::new(), script, function, argument, &mut player,
            ).unwrap_or_else(|error| panic!("{function}: {error}"));
            for id in [712, 1061, 1062, 1114] {
                assert_eq!(
                    player.stats.have_magic(id), if previously_learned { 3 } else { -1 },
                    "{function}: {id}, previously_learned={previously_learned}",
                );
            }
            for id in [328, 380, 332] {
                assert!(player.stats.have_magic(id) >= 0, "{function}: missing SHXT skill {id}");
            }
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn emei_runtime_lua_grants_stop_at_shxt_vuwa() {
    let Some(root) = server_data() else { return };
    if !root.exists(r"\script\global\skills_table.lua") { return; }
    let tables = jx_legacy_loader::load_player_tables(&root);
    assert_emei_shxt_grants_vuwa(&root, &tables, r"\script\global\skills_table.lua");
}

#[test]
#[cfg_attr(no_client_data, ignore = "cần data/client")]
fn emei_original_client_lua_grants_stop_at_shxt_vuwa() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
    let Ok(client) = DataRoot::open(path) else { return };
    let Ok(source) = client.read_text(r"\script\global\skills_table.lua") else { return };
    let tables = jx_legacy_loader::load_player_tables(&client);
    let directory = std::env::temp_dir().join(format!("jx-vuwa-client-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("script")).unwrap();
    // A distinct virtual path prevents reusing the server script's cached VM.
    std::fs::write(directory.join("script/vuwa_client_skills.lua"), source).unwrap();
    let root = DataRoot::open(&directory).unwrap();
    assert_emei_shxt_grants_vuwa(&root, &tables, r"\script\vuwa_client_skills.lua");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
#[cfg_attr(no_client_data, ignore = "cần data/client")]
fn uk2n_real_data_emei_passives_77_79_252_and_aura_86() {
    use crate::player::{action_total_frames, PlayerSkill};
    if lua_lib().is_err() && std::env::var_os("JX_LUA_LIB").is_none() {
        return;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
    let root = DataRoot::open(path).expect("data/client required");
    let tables = jx_legacy_loader::load_player_tables(&root);

    let eval = |id: u16, level: i32| {
        let def = tables.skill_def(id).unwrap_or_else(|| panic!("missing skill {id}"));
        eval_skill_script_attribs(&root, &def.lvl_set_script, &def.lvl_settings, level)
    };

    // Epic #100: 77 Nga Mi Kiếm pháp (cấp 1 / 10 / 20)
    for (level, phys, crit) in [(1, 15, 6), (10, 109, 20), (20, 215, 36)] {
        let attrs = eval(77, level);
        assert_eq!(attrs.get("addphysicsdamage_p").map(|v| v.0), Some(phys), "77 lv{level} phys");
        assert_eq!(attrs.get("deadlystrikeenhance_p").map(|v| v.0), Some(crit), "77 lv{level} crit");
    }

    // Epic #100: 79 Nga Mi Chưởng pháp (cấp 1 / 10 / 20)
    for (level, in_cold) in [(1, 15), (10, 251), (20, 515)] {
        let attrs = eval(79, level);
        assert_eq!(attrs.get("addcoldmagic_v").map(|v| v.0), Some(in_cold), "79 lv{level} in_cold");
    }

    // Epic #100: 252 Phật Pháp Vô Biên (cấp 1 / 10 / 20 / 30)
    let mut stats = CharacterStats::new_wood(&tables);
    let base_run_speed = stats.run_speed;
    let base_atk_ms = stats.attack_interval_ms(&tables, 1);
    let base_cast_ms = stats.attack_interval_ms(&tables, 912);
    for (level, in_cold, out_cold, speed) in [
        (1, 30, 70, 12),
        (10, 118, 146, 28),
        (20, 216, 230, 46),
        (30, 315, 315, 65),
    ] {
        let attrs = eval(252, level);
        assert_eq!(attrs.get("addcoldmagic_v").map(|v| v.0), Some(in_cold), "252 lv{level} in_cold");
        assert_eq!(attrs.get("addcolddamage_v").map(|v| v.0), Some(out_cold), "252 lv{level} out_cold");
        assert_eq!(attrs.get("attackspeed_v").map(|v| v.0), Some(speed), "252 lv{level} attackspeed_v");
        assert_eq!(attrs.get("castspeed_v").map(|v| v.0), Some(speed), "252 lv{level} castspeed_v");

        stats.skills = vec![
            PlayerSkill { id: 252, level, exp: 0 },
            PlayerSkill { id: 86, level: level.min(20), exp: 0 },
        ];
        stats.refresh_passives(&tables, || &root);
        let eb = stats.compute_equip_bonuses();
        assert_eq!(eb.attack_speed, speed, "252 lv{level} applied attack_speed");
        assert_eq!(eb.cast_speed, speed, "252 lv{level} applied cast_speed");
        assert_eq!(
            stats.attack_interval_ms(&tables, 1),
            action_total_frames(tables.attack_frame, speed) as u128 * 1000 / 18,
            "252 lv{level} attack_interval_ms"
        );
        assert_eq!(
            stats.attack_interval_ms(&tables, 912),
            action_total_frames(tables.cast_frame, speed) as u128 * 1000 / 18,
            "252 lv{level} cast_interval_ms"
        );
        assert!(stats.attack_interval_ms(&tables, 1) < base_atk_ms, "252 lv{level} faster attack");
        assert!(stats.attack_interval_ms(&tables, 912) < base_cast_ms, "252 lv{level} faster cast");
        assert_eq!(stats.run_speed, base_run_speed, "learning aura 86 must not add run speed");
    }

    // Epic #100: 86 Lưu Thủy (cấp 1 / 10 / 20)
    for (level, walk_p) in [(1, 9), (10, 36), (20, 66)] {
        let attrs = eval(86, level);
        assert_eq!(attrs.get("fastwalkrun_p").map(|v| v.0), Some(walk_p), "86 lv{level} fastwalkrun_p");
    }
}

#[test]
fn uk2n_no_hardcoded_bonus_by_skill_id() {
    use crate::player::PlayerSkill;
    if lua_lib().is_err() && std::env::var_os("JX_LUA_LIB").is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("jx-uk2n-no-hardcode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let skills_txt = "\
SkillId\tIsAura\tSkillStyle\tLvlSetScript\tLvlSetting1\tLvlData1\tLvlSetting2\tLvlData2\tLvlSetting3\tLvlData3\tLvlSetting4\tLvlData4\n\
77\t0\t3\t\\zero.lua\taddphysicsdamage_p\tz\tdeadlystrikeenhance_p\tz\t\t\t\t\n\
79\t0\t3\t\\zero.lua\taddcoldmagic_v\tz\t\t\t\t\t\t\n\
86\t1\t2\t\\zero.lua\tfastwalkrun_p\tz\t\t\t\t\t\t\n\
252\t0\t3\t\\zero.lua\taddcoldmagic_v\tz\taddcolddamage_v\tz\tattackspeed_v\tz\tcastspeed_v\tz\n";
    let zero_lua = "function GetSkillLevelData(levelname, data, level) return \"0,0,0\" end\n";
    std::fs::write(dir.join("settings/Skills.txt"), skills_txt).unwrap();
    std::fs::write(dir.join("zero.lua"), zero_lua).unwrap();

    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut stats = CharacterStats::new_wood(&tables);
    let base_run_speed = stats.run_speed;
    let base_eb = stats.compute_equip_bonuses();

    stats.skills = vec![
        PlayerSkill { id: 77, level: 20, exp: 0 },
        PlayerSkill { id: 79, level: 20, exp: 0 },
        PlayerSkill { id: 86, level: 20, exp: 0 },
        PlayerSkill { id: 252, level: 30, exp: 0 },
    ];
    stats.refresh_passives(&tables, || &root);
    let after_eb = stats.compute_equip_bonuses();
    assert_eq!(after_eb.attack_speed, base_eb.attack_speed, "no hardcoded attack_speed for 252");
    assert_eq!(after_eb.cast_speed, base_eb.cast_speed, "no hardcoded cast_speed for 252");
    assert_eq!(after_eb.dmg_pct, base_eb.dmg_pct, "no hardcoded dmg_pct for 77");
    assert_eq!(after_eb.deadly_strike, base_eb.deadly_strike, "no hardcoded deadly_strike for 77");
    assert_eq!(after_eb.in_cold_dmg, base_eb.in_cold_dmg, "no hardcoded in_cold_dmg for 79/252");
    assert_eq!(after_eb.cold_dmg, base_eb.cold_dmg, "no hardcoded cold_dmg for 252");
    assert_eq!(stats.run_speed, base_run_speed, "no hardcoded run_speed for 86");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn emei_join_grants_only_entry_skills_at_any_level() {
    let root = server_data().expect("cần data/server");
    let script = r"\script\global\各派接引弟子\峨嵋接引弟子.lua";
    let source = root.read(script).expect("cần script tiếp dẫn Nga My");
    let text = String::from_utf8(source).expect("script UTF-8");
    let patched = if text.contains("add_em(10)") && !text.contains("add_em(GetLevel())") {
        text
    } else {
        assert_eq!(text.matches("add_em(GetLevel())").count(), 1);
        text.replace("add_em(GetLevel())", "add_em(10)")
    };
    let dir = std::env::temp_dir().join(format!("jx-emei-join-{}", std::process::id()));
    let path = dir.join("script/global/各派接引弟子/峨嵋接引弟子.lua");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, patched).unwrap();
    let overlay = DataRoot::open_layers(vec![
        jx_data::Layer { dir: dir.clone(), ..Default::default() },
        jx_data::Layer { dir: root.root().to_path_buf(), ..Default::default() },
    ]).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&overlay);
    for level in [10, 60, 90] {
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = level;
        stats.series = 2;
        let mut player = ScriptPlayerView {
            name: "Nga My".into(), team: Default::default(), world: 13, x: 0, y: 0, stats,
        };
        run_script(&overlay, &tables, &HashMap::new(), script, "go", &mut player).unwrap();
        assert_eq!(player.stats.faction, "emei");
        assert_eq!(player.stats.last_faction, 4);
        for id in [85, 80] { assert!(player.stats.have_magic(id) >= 0, "{level}: {id}"); }
        for id in [77, 79, 93, 385, 82, 89, 88, 91] {
            assert_eq!(player.stats.have_magic(id), -1, "{level}: {id}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn emei_legacy_graduation_last_faction() {
    let dir = std::env::temp_dir().join(format!("jx-emei-last-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::write(dir.join("script/emei_last.lua"), r#"
function verify()
    assert(GetLastFactionNumber() == 4)
end
function verify_other()
    assert(GetLastFactionNumber() == GetTask(99))
end
function leave_emei()
    assert(SetFaction("emei") == 1)
    assert(SetFaction("") == 1)
    assert(GetLastFactionNumber() == 4)
end
function verify_none()
    assert(GetLastFactionNumber() == -1)
end
"#).unwrap();
    let root = DataRoot::open(&dir).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut player = ScriptPlayerView {
        name: String::new(), team: Default::default(), world: 13, x: 0, y: 0,
        stats: CharacterStats::new_wood(&tables),
    };
    let script = r"\script\emei_last.lua";
    player.stats.tasks.insert(1, 70 * 256);
    run_script(&root, &tables, &HashMap::new(), script, "verify", &mut player).unwrap();
    player.stats.tasks.insert(1, 75 * 256);
    run_script(&root, &tables, &HashMap::new(), script, "verify_none", &mut player).unwrap();
    player.stats.tasks.insert(1, 70 * 256);
    for id in 0..10 {
        player.stats.last_faction = id;
        player.stats.tasks.insert(99, id);
        run_script(&root, &tables, &HashMap::new(), script, "verify_other", &mut player).unwrap();
        assert_eq!(player.stats.last_faction, id);
    }
    player.stats.last_faction = -1;
    player.stats.series = 2;
    run_script(&root, &tables, &HashMap::new(), script, "leave_emei", &mut player).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
