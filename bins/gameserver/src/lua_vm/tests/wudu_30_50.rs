use std::collections::HashMap;

use super::*;

const DO_DI: &str = r"\script\giang_nam_khu\ngu_doc_giao\xich_yet_trai\npc\lo_nhan_do_di.lua";
const VAN_BAT_TA: &str =
    r"\script\giang_nam_khu\ngu_doc_giao\kim_xa_trai\npc\lo_nhan_van_bat_ta.lua";
const THANG_BAT: &str =
    r"\script\giang_nam_khu\ngu_doc_giao\thanh_ngo_trai\npc\lo_nhan_thang_bat.lua";
const BAN_TAC: &str = r"\script\giang_nam_khu\vu_di_son\vu_di_son\npc\chien_dau_wul30_ban_tac.lua";
const BAN_TAC_DAU_MUC: &str =
    r"\script\giang_nam_khu\vu_di_son\vu_di_son\npc\chien_dau_wul30_ban_tac_dau_muc.lua";
const MANG_XA: &str = r"\script\giang_nam_khu\ngu_doc_giao\ngu_doc_giao\npc\chien_dau_wul40_nhan_kinh_vuong_mang_xa.lua";
const LUU_KHAU: &str =
    r"\script\giang_nam_khu\vu_di_son\ngoc_hoa_dong_me_cung\npc\chien_dau_wul50_luu_khau.lua";
const CUONG_DAO: &str =
    r"\script\giang_nam_khu\la_tieu_son\nghiet_long_dong_me_cung\npc\chien_dau_wul50_cuong_dao.lua";

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_650_level_30_to_50_real_scripts() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = HashMap::new();
    let mut stats = CharacterStats::new_wood(&tables);
    stats.series = 1;
    stats.faction = "wudu".into();
    stats.level = 29;
    stats.tasks.insert(10, 30 * 256);
    let mut player = ScriptPlayerView {
        name: "Ngũ Độc".into(),
        team: Default::default(),
        world: 184,
        x: 0,
        y: 0,
        stats,
    };
    let initial_skills: std::collections::BTreeSet<_> =
        player.stats.skills.iter().map(|s| s.id).collect();
    let assert_skills = |p: &ScriptPlayerView, expected: &[u16]| {
        let actual: std::collections::BTreeSet<_> = p
            .stats
            .skills
            .iter()
            .map(|s| s.id)
            .filter(|id| !initial_skills.contains(id))
            .collect();
        assert_eq!(actual, expected.iter().copied().collect());
    };
    let low = run_script(&root, &tables, &worlds, DO_DI, "main", &mut player).unwrap();
    assert!(!format!("{:?}", low.dialog).contains("L30_get"));
    player.stats.level = 30;
    let call = |p: &mut ScriptPlayerView, script: &str, callback: &str| {
        run_script(&root, &tables, &worlds, script, callback, p)
            .unwrap_or_else(|e| panic!("{script} {callback}: {e}"))
    };
    let loot = |p: &mut ScriptPlayerView, script: &str, item: u16| {
        for _ in 0..300 {
            call(p, script, "OnDeath");
            if p.stats.quest_item_count(item) > 0 {
                break;
            }
        }
        assert_eq!(p.stats.quest_item_count(item), 1, "item {item}");
    };
    let menu = call(&mut player, DO_DI, "main");
    assert!(format!("{:?}", menu.dialog).contains("L30_get"));
    call(&mut player, DO_DI, "L30_get");
    call(&mut player, DO_DI, "L30_get_yes");
    assert_eq!(player.stats.tasks[&10], 30 * 256 + 10);
    loot(&mut player, BAN_TAC, 87);
    player.stats.remove_test_quest_item(87);
    loot(&mut player, BAN_TAC, 87);
    call(&mut player, DO_DI, "main");
    call(&mut player, DO_DI, "L30_step1");
    assert_eq!(player.stats.tasks[&10], 30 * 256 + 20);
    assert_eq!(player.stats.quest_item_count(87), 0);
    loot(&mut player, BAN_TAC_DAU_MUC, 221);
    player.stats.remove_test_quest_item(221);
    loot(&mut player, BAN_TAC_DAU_MUC, 221);
    call(&mut player, DO_DI, "main");
    assert_eq!(player.stats.tasks[&10], 40 * 256);
    assert_eq!(player.stats.quest_item_count(221), 0);
    for id in [64, 68, 69, 384] {
        assert!(player.stats.have_magic(id) >= 0, "{id}");
    }
    for id in [72, 73, 356] {
        assert_eq!(player.stats.have_magic(id), -1, "{id}");
    }
    assert_skills(&player, &[63, 65, 62, 60, 67, 70, 66, 68, 384, 64, 69]);
    let skills = player.stats.skills.len();
    call(&mut player, DO_DI, "main");
    assert_eq!(player.stats.skills.len(), skills);

    player.stats.level = 39;
    call(&mut player, VAN_BAT_TA, "main");
    let low = call(&mut player, VAN_BAT_TA, "main2");
    assert!(!format!("{:?}", low.dialog).contains("L40_get_yes"));
    player.stats.level = 40;
    call(&mut player, VAN_BAT_TA, "main");
    let menu = call(&mut player, VAN_BAT_TA, "main2");
    assert!(format!("{:?}", menu.dialog).contains("L40_get_yes"));
    call(&mut player, VAN_BAT_TA, "L40_get_yes");
    assert_eq!(player.stats.tasks[&10], 40 * 256 + 10);
    for _ in 0..20 {
        call(&mut player, MANG_XA, "OnDeath");
    }
    assert_eq!(player.stats.quest_item_count(143), 0);
    // The authentic Hành tẩu merchant sells the prerequisite for 200 silver.
    const MERCHANT: &str = "script/trung_nguyen_nam_khu/dao_huong_thon/npc/dao_huong_thon_hanh_cuoc_thuong_nhan_doi_thoai.lua";
    player.stats.cash = 199;
    call(&mut player, MERCHANT, "main");
    call(&mut player, MERCHANT, "yes");
    assert_eq!(player.stats.cash, 199);
    assert_eq!(player.stats.quest_item_count(142), 0);
    player.stats.cash = 200;
    call(&mut player, MERCHANT, "main");
    call(&mut player, MERCHANT, "yes");
    assert_eq!(player.stats.cash, 0);
    assert_eq!(player.stats.quest_item_count(142), 1);
    loot(&mut player, MANG_XA, 143);
    assert_eq!(player.stats.quest_item_count(142), 0);
    player.stats.remove_test_quest_item(143);
    player.stats.cash = 200;
    call(&mut player, MERCHANT, "main");
    call(&mut player, MERCHANT, "yes");
    loot(&mut player, MANG_XA, 143);
    assert_eq!(player.stats.quest_item_count(142), 0);
    call(&mut player, VAN_BAT_TA, "main");
    call(&mut player, VAN_BAT_TA, "main2");
    assert_eq!(player.stats.tasks[&10], 50 * 256);
    assert_eq!(player.stats.quest_item_count(143), 0);
    for id in [73, 356] {
        assert!(player.stats.have_magic(id) >= 0, "{id}");
    }
    assert_eq!(player.stats.have_magic(72), -1);

    assert_skills(
        &player,
        &[63, 65, 62, 60, 67, 70, 66, 68, 384, 64, 69, 356, 73],
    );
    player.stats.level = 49;
    let low = call(&mut player, THANG_BAT, "main");
    assert!(!format!("{:?}", low.dialog).contains("L50_get"));
    player.stats.level = 50;
    let menu = call(&mut player, THANG_BAT, "main");
    assert!(format!("{:?}", menu.dialog).contains("L50_get"));
    call(&mut player, THANG_BAT, "L50_get");
    call(&mut player, THANG_BAT, "L50_get_yes");
    assert_eq!(player.stats.tasks[&10], 50 * 256 + 10);
    call(&mut player, LUU_KHAU, "OnDeath");
    assert_eq!(player.stats.tasks[&10], 50 * 256 + 20);
    loot(&mut player, CUONG_DAO, 88);
    player.stats.remove_test_quest_item(88);
    loot(&mut player, CUONG_DAO, 88);
    call(&mut player, THANG_BAT, "main");
    assert_eq!(player.stats.tasks[&10], 60 * 256);
    assert_eq!(player.stats.quest_item_count(88), 0);
    assert!(player.stats.have_magic(72) >= 0);
    assert_skills(
        &player,
        &[63, 65, 62, 60, 67, 70, 66, 68, 384, 64, 69, 356, 73, 72],
    );
    let skills = player.stats.skills.len();
    call(&mut player, THANG_BAT, "main");
    assert_eq!(player.stats.skills.len(), skills);
}
