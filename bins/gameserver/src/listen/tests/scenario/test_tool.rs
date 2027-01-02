use super::*;
use crate::module::admin_card::set_admins;

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn test_tool_dev_flags_faction_skills_and_mob_controls() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    sc.world.npc_templates = {
        let root = sc.world.root.lock().unwrap();
        jx_legacy_loader::combat::load_npc_templates(&root)
    };
    set_admins(&sc.world.modules, &["admin"]);

    sc.spawn_player(PlayerCfg {
        acct: "admin",
        name: "AdminTest",
        faction: "shaolin",
        series: 0,
        camp: 1,
        level: 90,
        x: 1000,
        y: 1000,
        life: 5000,
        mana: 0,
        fight_state: 1,
        weapon_particular: Some(0),
        skills: vec![],
        ..PlayerCfg::new("admin", "AdminTest")
    });
    sc.spawn_player(PlayerCfg {
        acct: "guest",
        name: "GuestTest",
        x: 1100,
        y: 1000,
        ..PlayerCfg::new("guest", "GuestTest")
    });
    sc.spawn_dummy(DummyCfg {
        id: 50001,
        name: "DummyOne",
        x: 1050,
        y: 1000,
        hp: 20_000,
        def: 0,
        ..DummyCfg::new(50001, 1050, 1000, 20_000)
    });

    let mut report = ScenarioReport::new("Công cụ thử (test_tool) — Backend E2E");

    // 1. Non-admin is denied.
    let denied = sc.exec("guest", "test_tool heal");
    report.record(
        "Non-admin blocked",
        "fail admin_card_denied",
        denied.trim().to_string(),
        denied.contains("admin_card_denied"),
        denied,
    );

    // 2. Switching faction clears buffs/auras/potions and leaves ZERO pre-learned sect skills.
    {
        let mut acc = sc.world.accounts.lock().unwrap();
        let role = acc.get_mut("admin").unwrap().role.as_mut().unwrap();
        role.active_aura = Some((93, 1));
        role.stats.skill_states.push(crate::player::SkillStateEntry {
            skill_id: 440,
            level: 1,
            remaining_frames: 1800,
            keep_on_death: true,
            state_type: 0,
        });
        role.stats.aura_bonuses.push((93, crate::player::AuraStateBonus::default()));
        role.stats.life_potion.remaining_frames = 10;
        role.stats.mana_potion.remaining_frames = 10;
        role.stats.stamina_potion.remaining_frames = 10;
    }
    let sw = sc.exec("admin", "test_tool faction 8"); // wudang
    let (fac_after, sect_skills_after, cleared_all) = {
        let acc = sc.world.accounts.lock().unwrap();
        let role = acc.get("admin").unwrap().role.as_ref().unwrap();
        let cleared = role.active_aura.is_none()
            && role.stats.skill_states.is_empty()
            && role.stats.aura_bonuses.is_empty()
            && role.stats.life_potion.remaining_frames == 0
            && role.stats.mana_potion.remaining_frames == 0
            && role.stats.stamina_potion.remaining_frames == 0;
        (
            role.stats.faction.clone(),
            role.stats
                .skills
                .iter()
                .filter(|s| !matches!(s.id, 1 | 2 | 53 | 210 | 400))
                .count(),
            cleared,
        )
    };
    report.record(
        "Switch faction clears buffs & skills",
        "wudang, 0 sect skills, all buffs/potions cleared & pcurse none emitted",
        format!("{fac_after}, {sect_skills_after} sect skills, cleared={cleared_all}, pcurse_none={}", sw.contains("pcurse ") && sw.contains(" none")),
        fac_after == "wudang" && sect_skills_after == 0 && cleared_all && sw.contains("pcurse ") && sw.contains(" none"),
        sw,
    );

    // 3. Learn basic (10x-6x), max all SHXT skills (no 120/150), learn/remove 90, reset skills.
    let b_out = sc.exec("admin", "test_tool skills_learn_basic");
    let basic_cnt = {
        let acc = sc.world.accounts.lock().unwrap();
        acc.get("admin").unwrap().role.as_ref().unwrap().stats.skills.iter().filter(|s| s.level >= 1 && !matches!(s.id, 1 | 2 | 53 | 210 | 400)).count()
    };
    report.record(
        "Learn basic 10x-6x",
        "> 0 sect skills at lv >= 1",
        format!("{basic_cnt} skills"),
        basic_cnt > 0,
        b_out,
    );

    let m_out = sc.exec("admin", "test_tool skills_max");
    let (has_365_max, has_716) = {
        let acc = sc.world.accounts.lock().unwrap();
        let stats = &acc.get("admin").unwrap().role.as_ref().unwrap().stats;
        (stats.have_magic(365) >= 20, stats.have_magic(716) > 0)
    };
    report.record(
        "Max skills SHXT cap",
        "skill 365 maxed, NO skill 716 (120)",
        format!("365_max={has_365_max}, has_716={has_716}"),
        has_365_max && !has_716,
        m_out,
    );

    let r90_out = sc.exec("admin", "test_tool skills_90_remove");
    let has_365_after = {
        let acc = sc.world.accounts.lock().unwrap();
        acc.get("admin").unwrap().role.as_ref().unwrap().stats.have_magic(365)
    };
    report.record(
        "Remove 90 skills",
        "skill 365 removed (< 0)",
        format!("have_magic(365)={has_365_after}"),
        has_365_after < 0,
        r90_out,
    );

    let l90_out = sc.exec("admin", "test_tool skills_90_learn");
    let has_365_relearned = {
        let acc = sc.world.accounts.lock().unwrap();
        acc.get("admin").unwrap().role.as_ref().unwrap().stats.have_magic(365)
    };
    report.record(
        "Re-learn 90 skills",
        "skill 365 learned (>= 1)",
        format!("have_magic(365)={has_365_relearned}"),
        has_365_relearned >= 1,
        l90_out,
    );

    let rst_out = sc.exec("admin", "test_tool skills_reset");
    let max_lv_after_reset = {
        let acc = sc.world.accounts.lock().unwrap();
        acc.get("admin")
            .unwrap()
            .role
            .as_ref()
            .unwrap()
            .stats
            .skills
            .iter()
            .filter(|s| !matches!(s.id, 1 | 2 | 53 | 210 | 400))
            .map(|s| s.level)
            .max()
            .unwrap_or(0)
    };
    report.record(
        "Reset skills",
        "all sect skill levels == 0",
        format!("max_lv={max_lv_after_reset}"),
        max_lv_after_reset == 0,
        rst_out,
    );

    // 4. Reset to white name (`faction none`).
    let w_out = sc.exec("admin", "test_tool faction none");
    let (wf, wc) = {
        let acc = sc.world.accounts.lock().unwrap();
        let r = acc.get("admin").unwrap().role.as_ref().unwrap();
        (r.stats.faction.clone(), r.stats.camp)
    };
    report.record(
        "Reset về chữ trắng",
        "faction='', camp=0",
        format!("faction='{wf}', camp={wc}"),
        wf.is_empty() && wc == 0,
        w_out,
    );

    // 5. Dev flags: god, one_hit, no_mana, no_cd.
    sc.exec("admin", "test_tool flag god 1");
    sc.exec("admin", "test_tool flag one_hit 1");
    sc.exec("admin", "test_tool flag no_mana 1");
    sc.exec("admin", "test_tool flag no_cd 1");
    let flags = {
        let acc = sc.world.accounts.lock().unwrap();
        acc.get("admin").unwrap().role.as_ref().unwrap().dev_flags
    };
    report.record(
        "Dev flags set",
        "god/one_hit/no_mana/no_cd all true",
        format!("{flags:?}"),
        flags.god && flags.one_hit && flags.no_mana && flags.no_cd,
        "tt_flags",
    );

    // 6. Durability 1 / 0 / full (ignores indestructible items).
    {
        let mut acc = sc.world.accounts.lock().unwrap();
        let r = acc.get_mut("admin").unwrap().role.as_mut().unwrap();
        let mut eq = ItemInstance {
            uid: 90001,
            name: "Áo thử".into(),
            detail: 2,
            durability: 40,
            max_durability: 50,
            ..Default::default()
        };
        eq.width = 2;
        eq.height = 3;
        r.stats.equipped[3] = Some(eq);
    }
    let d1 = sc.exec("admin", "test_tool durability 1");
    let dur1 = sc.world.accounts.lock().unwrap().get("admin").unwrap().role.as_ref().unwrap().stats.equipped[3].as_ref().unwrap().durability;
    let d0 = sc.exec("admin", "test_tool durability 0");
    let dur0 = sc.world.accounts.lock().unwrap().get("admin").unwrap().role.as_ref().unwrap().stats.equipped[3].as_ref().unwrap().durability;
    let df = sc.exec("admin", "test_tool durability full");
    let durf = sc.world.accounts.lock().unwrap().get("admin").unwrap().role.as_ref().unwrap().stats.equipped[3].as_ref().unwrap().durability;
    report.record(
        "Durability control",
        "1 -> 0 -> 50",
        format!("{dur1} -> {dur0} -> {durf}"),
        dur1 == 1 && dur0 == 0 && durf == 50,
        format!("{d1}{d0}{df}"),
    );

    // 7. Monster kill_all, clear_all, no_spawn.
    let ns_out = sc.exec("admin", "test_tool mob_no_spawn 1");
    let ns_on = sc.world.no_spawn_worlds.lock().unwrap().contains(&53);
    report.record(
        "Mob no-spawn toggle",
        "world 53 paused",
        format!("paused={ns_on}"),
        ns_on,
        ns_out,
    );

    let ka_out = sc.exec("admin", "test_tool mob_kill_all");
    let alive_after_kill = sc.world.npcs.lock().unwrap().iter().filter(|n| n.world == 53 && n.kind == 0 && !n.state.is_dead()).count();
    report.record(
        "Mob kill all",
        "0 alive mobs in world 53",
        format!("alive={alive_after_kill}"),
        alive_after_kill == 0,
        ka_out,
    );

    let ca_out = sc.exec("admin", "test_tool mob_clear_all");
    let count_after_clear = sc.world.npcs.lock().unwrap().iter().filter(|n| n.world == 53 && n.kind == 0).count();
    report.record(
        "Mob clear all",
        "0 combat mobs in world 53",
        format!("count={count_after_clear}"),
        count_after_clear == 0,
        ca_out,
    );

    // 8. Map list & item search.
    let ml_out = sc.exec("admin", "test_tool map_list");
    report.record(
        "Map list",
        "contains tt_map_list_begin & tt_map_list_end",
        format!("{} bytes", ml_out.len()),
        ml_out.contains("tt_map_list_begin") && ml_out.contains("tt_map_list_end"),
        ml_out,
    );

    let is_out = sc.exec("admin", "test_tool item_search all");
    report.record(
        "Item search",
        "contains tt_item_list_begin & tt_item_list_end",
        format!("{} bytes", is_out.len()),
        is_out.contains("tt_item_list_begin") && is_out.contains("tt_item_list_end"),
        is_out,
    );

    // 9. Turn no_cd and god OFF and confirm flags reset cleanly.
    let ncd_off = sc.exec("admin", "test_tool flag no_cd 0");
    let god_off = sc.exec("admin", "test_tool flag god 0");
    let (no_cd_after, god_after) = {
        let acc = sc.world.accounts.lock().unwrap();
        let f = acc.get("admin").unwrap().role.as_ref().unwrap().dev_flags;
        (f.no_cd, f.god)
    };
    report.record(
        "no_cd & god toggle off",
        "no_cd=false, god=false & tt_flags updated",
        format!("no_cd={no_cd_after}, god={god_after}"),
        !no_cd_after && !god_after && ncd_off.contains("tt_flags 1 1 1 0") && god_off.contains("tt_flags 0 1 1 0"),
        format!("{ncd_off}{god_off}"),
    );

    // 10. Spawn 5M HP wooden dummy.
    let dm_out = sc.exec("admin", "test_tool mob_dummy");
    let dummy_ok = sc
        .world
        .npcs
        .lock()
        .unwrap()
        .iter()
        .any(|n| n.world == 53 && n.hp == 5_000_000 && n.hp_max == 5_000_000 && n.min_dmg == 0 && n.max_dmg == 0 && n.walk_speed == 0);
    report.record(
        "Spawn wooden dummy 5M HP",
        "hp=5_000_000, stationary, 0 dmg",
        format!("dummy_ok={dummy_ok}"),
        dummy_ok,
        dm_out,
    );

    // 11. Warp from safe zone (fight_state=0) to a non-safe hunting map flips fight_state=1.
    sc.world.loaded_worlds.insert(9999, (1000, 1000));
    sc.world.default_revive.insert(9999, (1000, 1000));
    {
        let mut acc = sc.world.accounts.lock().unwrap();
        let r = acc.get_mut("admin").unwrap().role.as_mut().unwrap();
        r.world = 53;
        r.stats.set_fight_state(0);
    }
    let warp_out = sc.exec("admin", "test_tool map 9999");
    let fs_after = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get("admin")
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .fight_state;
    report.record(
        "Map warp updates fight_state",
        "fight_state 0 -> 1 & stat line emitted",
        format!("fight_state={fs_after}"),
        fs_after == 1 && warp_out.contains("fight=1"),
        warp_out,
    );

    // 12. Random max 6-line blue equip.
    let eq_key = sc
        .world
        .item_catalog
        .templates
        .iter()
        .find(|t| t.detail == 0 && t.level == 10)
        .map(|t| format!("eq:{}:{}:{}", t.detail, t.particular, t.level))
        .expect("level 10 weapon template");
    let rnd_out = sc.exec("admin", &format!("test_tool item_create_random {eq_key}"));
    let bag_last_magic = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get("admin")
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .bag
        .last()
        .map(|it| (it.quality, it.magic.len()))
        .unwrap_or((0, 0));
    report.record(
        "Random 6-line max blue equip",
        "quality=1 & magic.len() in 1..=6",
        format!("{bag_last_magic:?}"),
        bag_last_magic.0 == 1 && (1..=6).contains(&bag_last_magic.1),
        rnd_out,
    );

    // 13. Add stackable potion with qty=10 & ore key (`ore:1:147:5`).
    let add_pt_out = sc.exec("admin", "test_tool item_add pt:0:1 10");
    let pt_count = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get("admin")
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .bag
        .iter()
        .filter(|it| it.genre == 1 && it.detail == 0 && it.level == 1)
        .map(|it| it.count)
        .sum::<u16>();
    report.record(
        "Item add stackable qty=10",
        "potion count == 10",
        format!("pt_count={pt_count}"),
        pt_count == 10 && add_pt_out.contains("ok test_tool item_add"),
        add_pt_out,
    );

    let add_ore_out = sc.exec("admin", "test_tool item_add ore:1:147:5 2");
    let ore_count = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get("admin")
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .bag
        .iter()
        .filter(|it| it.genre == 6 && it.detail == 1 && it.particular == 147 && it.level == 5)
        .count();
    report.record(
        "Item add ore qty=2",
        "2 distinct Huyền Tinh lv5 in bag",
        format!("ore_count={ore_count}"),
        ore_count == 2 && add_ore_out.contains("ok test_tool item_add"),
        add_ore_out,
    );

    // 14. Clear bag removes all items in bag.
    let bc_out = sc.exec("admin", "test_tool bag_clear");
    let bag_len_after = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get("admin")
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .bag
        .len();
    report.record(
        "Clear bag",
        "bag.len() == 0",
        format!("bag_len={bag_len_after}"),
        bag_len_after == 0 && bc_out.contains("inv_end"),
        bc_out,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
