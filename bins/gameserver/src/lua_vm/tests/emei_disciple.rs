//! Ký danh Nga My qua Lua thật, gồm rơi và lấy lại vật phẩm (#114).
use super::*;

const NPC: &str = r"\script\西南北区\峨嵋派\峨嵋派\npc";

fn script(name: &str) -> String {
    format!(r"{NPC}\{name}\{name}.lua")
}

fn byte1(p: &ScriptPlayerView) -> i32 {
    p.stats.tasks.get(&36).copied().unwrap_or(0) & 255
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn emei_disciple_questions_drop_and_reward_114() {
    let root = server_data().expect("cần data/server");
    let dir = std::env::temp_dir().join(format!("jx-emei-disciple-{}", std::process::id()));
    let npc04 = script("emnpc04");
    let enemy = script("emenemy01");
    for (virtual_path, name) in [(&npc04, "emnpc04"), (&enemy, "emenemy01")] {
        let source = root.read_text(virtual_path).unwrap();
        let content = if name == "emnpc04" {
            if source.contains("elseif (Uworld36 == 60) then") {
                assert!(!source.contains("elseif (Uworld == 60) then"));
                source
            } else {
                assert_eq!(source.matches("elseif (Uworld == 60) then").count(), 1);
                source.replace("elseif (Uworld == 60) then", "elseif (Uworld36 == 60) then")
            }
        } else {
            // Chỉ cố định số ngẫu nhiên trong bản sao thử nghiệm.
            format!("{source}\nfunction test_roll(n)\n random = function() return n end\n OnDeath()\nend\n")
        };
        let path = dir.join("script/西南北区/峨嵋派/峨嵋派/npc").join(name).join(format!("{name}.lua"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    let overlay = DataRoot::open_layers(vec![
        jx_data::Layer { dir: dir.clone(), ..Default::default() },
        jx_data::Layer { dir: root.root().to_path_buf(), ..Default::default() },
    ]).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&overlay);
    let mut stats = CharacterStats::new_wood(&tables);
    stats.level = 10;
    stats.series = 2;
    // Byte của phái khác phải được giữ nguyên trong suốt chuỗi.
    stats.tasks.insert(36, 77 << 8);
    let mut p = ScriptPlayerView {
        name: "Nga My".into(), team: Default::default(), world: 13, x: 0, y: 0, stats,
    };
    let worlds = HashMap::new();
    let npc02 = script("emnpc02");
    let npc03 = script("emnpc03");
    let npc05 = script("emnpc05");
    let npc06 = script("emnpc06");
    p.stats.level = 9;
    let out = run_script(&overlay, &tables, &worlds, &npc02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    p.stats.level = 10;
    p.stats.faction = "emei".into();
    let out = run_script(&overlay, &tables, &worlds, &npc02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    p.stats.faction.clear();
    let out = run_script(&overlay, &tables, &worlds, &npc02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    for (path, callbacks, expected) in [
        (&npc02, ["Uworld36_get_yes", "select", "False1", "True1", "True2", "True3"], 20),
        (&npc03, ["main", "False4", "True4", "False5", "True5", "True6"], 40),
        (&npc04, ["main", "False7", "True7", "True8", "False9", "True9"], 60),
    ] {
        for callback in callbacks {
            run_script(&overlay, &tables, &worlds, path, callback, &mut p).unwrap();
        }
        assert_eq!(byte1(&p), expected);
        assert_eq!(p.stats.tasks[&36] >> 8, 77);
    }
    let out = run_script(&overlay, &tables, &worlds, &npc04, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref pages, .. })
        if pages.iter().any(|page| page.contains("Tạ Vân Lâu"))));
    run_script(&overlay, &tables, &worlds, &npc05, "main", &mut p).unwrap();
    run_script(&overlay, &tables, &worlds, &npc05, "yes", &mut p).unwrap();
    assert_eq!(byte1(&p), 70);
    let out = run_script(&overlay, &tables, &worlds, &npc06, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(byte1(&p), 70);
    run_script_with_arg(&overlay, &tables, &worlds, &enemy, "test_roll", 40, &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(17), 0);
    run_script_with_arg(&overlay, &tables, &worlds, &enemy, "test_roll", 39, &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(17), 1);
    run_script_with_arg(&overlay, &tables, &worlds, &enemy, "test_roll", 0, &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(17), 1);
    p.stats.remove_test_quest_item(17);
    assert_eq!(p.stats.quest_item_count(17), 0);
    run_script_with_arg(&overlay, &tables, &worlds, &enemy, "test_roll", 0, &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(17), 1);
    let repute = p.stats.repute();
    run_script(&overlay, &tables, &worlds, &npc06, "main", &mut p).unwrap();
    assert_eq!(byte1(&p), 127);
    assert_eq!(p.stats.tasks[&36] >> 8, 77);
    assert_eq!(p.stats.quest_item_count(17), 0);
    assert!(p.stats.repute() > repute);
    let repute = p.stats.repute();
    run_script(&overlay, &tables, &worlds, &npc06, "main", &mut p).unwrap();
    assert_eq!(p.stats.repute(), repute);
    std::fs::remove_dir_all(dir).unwrap();
}
