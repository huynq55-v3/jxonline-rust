use super::*;

const START: &str =
    "script/giang_nam_khu/ngu_doc_giao/ngu_doc_giao/npc/lo_nhan_ngu_doc_de_tu_1.lua";
const FINISH: &str =
    "script/giang_nam_khu/ngu_doc_giao/nhap_mon_me_cung/npc/lo_nhan_ngu_doc_de_tu_2.lua";
const MOBS: [&str; 5] = [
    "script/giang_nam_khu/ngu_doc_giao/nhap_mon_me_cung/npc/chien_dau_wuen_01_doc_xa.lua",
    "script/giang_nam_khu/ngu_doc_giao/nhap_mon_me_cung/npc/chien_dau_wuen_02_doc_hat.lua",
    "script/giang_nam_khu/ngu_doc_giao/nhap_mon_me_cung/npc/chien_dau_wuen_03_tri_chu.lua",
    "script/giang_nam_khu/ngu_doc_giao/nhap_mon_me_cung/npc/chien_dau_wuen_04_thiem_thu.lua",
    "script/giang_nam_khu/ngu_doc_giao/nhap_mon_me_cung/npc/chien_dau_wuen_05_ngo_cong.lua",
];
const TANGMEN: &str = "script/tay_nam_bac_khu/duong_mon/duong_mon/npc/tmnpc01/tmnpc01.lua";
const ITEMS: [u16; 5] = [227, 223, 224, 225, 226];

fn player(tables: &PlayerTables, level: i32, task: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.level = level;
    stats.series = 1;
    stats.tasks.insert(37, task);
    ScriptPlayerView {
        name: "Ngũ Độc".into(),
        team: Default::default(),
        world: 183,
        x: 0,
        y: 0,
        stats,
    }
}

fn task_bytes(p: &ScriptPlayerView) -> (i32, i32) {
    let task = p.stats.tasks.get(&37).copied().unwrap_or(0);
    (task & 255, (task >> 8) & 255)
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_651_disciple_real_scripts_and_byte_isolation() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = HashMap::new();
    let call = |p: &mut ScriptPlayerView, script: &str, callback: &str| {
        run_script(&root, &tables, &worlds, script, callback, p)
            .unwrap_or_else(|e| panic!("{script} {callback}: {e}"))
    };

    let mut low = player(&tables, 9, 0x55);
    let out = call(&mut low, START, "main");
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(task_bytes(&low), (0x55, 0));

    let mut p = player(&tables, 20, 0x55);
    let out = call(&mut p, START, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == "enroll_get_yes"))
    );
    call(&mut p, START, "enroll_get_yes");
    assert_eq!(task_bytes(&p), (0x55, 10));

    p.world = 190;
    for (mob, item) in MOBS.into_iter().zip(ITEMS) {
        for _ in 0..100 {
            call(&mut p, mob, "OnDeath");
            if p.stats.quest_item_count(item) > 0 {
                break;
            }
        }
        assert_eq!(p.stats.quest_item_count(item), 1, "{item}");
        call(&mut p, mob, "OnDeath");
        assert_eq!(p.stats.quest_item_count(item), 1, "no duplicate {item}");
    }

    let repute = p.stats.repute();
    for (index, item) in ITEMS.into_iter().enumerate() {
        p.stats.remove_test_quest_item(item);
        let out = call(&mut p, FINISH, "main");
        assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
        assert_eq!(task_bytes(&p), (0x55, 10), "missing {item}");
        assert_eq!(p.stats.repute(), repute);
        for _ in 0..100 {
            call(&mut p, MOBS[index], "OnDeath");
            if p.stats.quest_item_count(item) > 0 {
                break;
            }
        }
        assert_eq!(p.stats.quest_item_count(item), 1, "recover {item}");
    }
    call(&mut p, FINISH, "main");
    assert_eq!(task_bytes(&p), (0x55, 127));
    assert_eq!(p.stats.repute(), repute + 25);
    for item in ITEMS {
        assert_eq!(p.stats.quest_item_count(item), 0);
    }
    call(&mut p, FINISH, "main");
    assert_eq!(p.stats.repute(), repute + 25, "no duplicate reward");

    // Đường Môn writes byte 1 without changing the Ngũ Độc byte.
    let mut tm = player(&tables, 20, 127 << 8);
    call(&mut tm, TANGMEN, "enroll_get_yes");
    assert_eq!(task_bytes(&tm), (20, 127));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_651_original_faction_guard_is_a_function_comparison() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut member = player(&tables, 20, 0);
    member.stats.faction = "wudu".into();
    // The original compares GetFaction itself, without calling it. Preserve and document it.
    let out = run_script(&root, &tables, &HashMap::new(), START, "main", &mut member).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
}
