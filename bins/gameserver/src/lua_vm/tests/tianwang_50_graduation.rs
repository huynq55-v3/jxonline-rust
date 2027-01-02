//! #573: Lua thật từ nhiệm vụ 50 qua xuất sư và trùng phản; không thay core.
use super::*;
use crate::quest_walk::{data, Walk};

const NPC50: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc09\twnpc09.lua";
const MASTER: &str = r"\script\两湖区\天王帮\寝宫\npc\twnpc10\twnpc10.lua";
const WATER: &str = r"\script\两湖区\天王帮\洞庭湖底山洞2\npc\twenemy05\twenemy05.lua";
const BOAT: &str = r"\script\两湖区\天王帮\天王帮\npc\天王帮_码头帮众对话.lua";
const RETURN_BOAT: &str = r"\script\两湖区\天王帮\青螺岛\npc\twnpc11\twnpc11.lua";
const ISLAND: &str = r"\script\两湖区\天王帮\青螺岛\npc\twenemy06_1\twenemy06_1.lua";
const CAVE: &str = r"\script\两湖区\天王帮\青螺岛山洞\npc\twenemy06_2\twenemy06_2.lua";
const CHEST: &str = r"\script\两湖区\天王帮\青螺岛\obj\twobj01.lua";
const ENTER_CAVE: &str = r"\script\两湖区\天王帮\青螺岛\trap\青螺岛to青螺岛山洞.lua";
const EXIT_CAVE: &str = r"\script\两湖区\天王帮\青螺岛山洞\trap\青螺岛山洞to青螺岛.lua";
const ENTER_PALACE: &str = r"\script\两湖区\天王帮\天王帮\trap\天王帮to寝宫.lua";
const EXIT_PALACE: &str = r"\script\两湖区\天王帮\寝宫\trap\寝宫to天王帮.lua";

fn disciple(level: i32, step: i32) -> Walk {
    let root = data(&[
        NPC50,
        MASTER,
        WATER,
        BOAT,
        RETURN_BOAT,
        ISLAND,
        CAVE,
        CHEST,
        ENTER_CAVE,
        EXIT_CAVE,
        ENTER_PALACE,
        EXIT_PALACE,
    ])
    .expect("thiếu dữ liệu #573; chuẩn bị bằng scripts/sync_tianwang.py");
    let mut w = Walk::new(root, 59, 0, 0, level);
    // Chỉ khởi tạo đầu ca. Tiến độ sau đó do hội thoại/quái/trap Lua đặt.
    w.pv.stats.faction = "tianwang".into();
    w.pv.stats.last_faction = 1;
    w.pv.stats.camp = 3;
    w.pv.stats.cur_camp = 3;
    w.pv.stats.tasks.insert(3, step);
    w
}

fn option(dialog: &Option<LuaDialog>, callback: &str) -> bool {
    matches!(dialog, Some(LuaDialog::Select {options,..}) if options.iter().any(|(_,cb)|cb==callback))
}
fn assert_shxt(w: &Walk) {
    for id in [708, 1058, 1059, 1060] {
        assert_eq!(w.pv.stats.have_magic(id), -1);
    }
}
fn finish_level50(w: &mut Walk) {
    assert!(option(&w.call(NPC50, "main"), "L50_get_yes"));
    w.talk(NPC50, &["L50_get_yes"]);
    assert_eq!(w.task(3), 50 * 256 + 20);
    // Chuẩn bị vị trí cho ca Lua VM; không giả lập hành trình tới map 67.
    w.pv.world = 67;
    w.hunt(WATER, |w| w.item("95") == 1);
    for _ in 0..10 {
        w.call(WATER, "OnDeath");
    }
    assert_eq!(w.item("95"), 1);
    w.pv.world = 59;
    w.talk(NPC50, &[]);
    assert_eq!(
        (w.task(3), w.item("95"), w.pv.stats.rank),
        (60 * 256, 0, 48)
    );
    assert_eq!(w.pv.stats.have_magic(42), 0);
    assert_shxt(w);
}
fn finish_graduation(w: &mut Walk) {
    finish_level50(w);
    assert!(!option(&w.call(BOAT, "main"), "yes1"));
    w.call(ENTER_PALACE, "main");
    assert_eq!(w.pv.world, 62);
    w.talk(MASTER, &["L60_get_yes"]);
    assert_eq!(w.task(3), 60 * 256 + 20);
    w.call(EXIT_PALACE, "main");
    assert_eq!(w.pv.world, 59);
    assert!(option(&w.call(BOAT, "main"), "yes1"));
    w.talk(BOAT, &["yes1", "ok3"]);
    assert_eq!((w.pv.world, w.pv.stats.fight_state), (68, 1));
    assert!(matches!(
        w.call(CHEST, "main"),
        Some(LuaDialog::Talk { .. })
    ));
    w.call(CAVE, "OnDeath");
    assert_eq!((w.task(3), w.item("96")), (60 * 256 + 20, 0));
    w.hunt(ISLAND, |w| w.item("101") == 1);
    for _ in 0..10 {
        w.call(ISLAND, "OnDeath");
    }
    assert_eq!(w.item("101"), 1);
    w.talk(CHEST, &[]);
    assert_eq!((w.task(3), w.item("101")), (60 * 256 + 40, 0));
    w.talk(CHEST, &[]);
    assert_eq!(w.task(3), 60 * 256 + 40);
    w.call(ENTER_CAVE, "main");
    assert_eq!(w.pv.world, 69);
    w.hunt(CAVE, |w| w.item("96") == 1);
    for _ in 0..10 {
        w.call(CAVE, "OnDeath");
    }
    assert_eq!(w.item("96"), 1);
    w.call(EXIT_CAVE, "main");
    assert_eq!(w.pv.world, 68);
    let cash = w.pv.stats.cash;
    w.talk(RETURN_BOAT, &["yes"]);
    assert_eq!(
        (w.pv.world, w.pv.stats.fight_state, w.pv.stats.cash),
        (59, 0, cash)
    );
    w.call(ENTER_PALACE, "main");
    let repute = w.pv.stats.repute();
    w.talk(MASTER, &[]);
    assert_eq!(
        (w.task(3), w.item("96"), w.pv.stats.rank),
        (70 * 256, 0, 79)
    );
    assert_eq!(w.pv.stats.repute(), repute + 120);
    assert_eq!(
        (
            &*w.pv.stats.faction,
            w.pv.stats.camp,
            w.pv.stats.cur_camp,
            w.pv.stats.last_faction
        ),
        ("", 4, 4, 1)
    );
    assert_shxt(w);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_573_level50_reward_and_graduated_dialog() {
    let mut w = disciple(50, 50 * 256);
    assert_eq!(w.pv.stats.have_magic(42), -1);
    finish_level50(&mut w);
    let notes = w.pv.stats.notes.clone();
    w.talk(NPC50, &[]);
    assert_eq!(
        (w.task(3), w.pv.stats.rank, &w.pv.stats.notes),
        (60 * 256, 48, &notes)
    );
    for (level, series, faction) in [(49, 0, "tianwang"), (50, 4, "tianwang"), (50, 0, "shaolin")] {
        let mut denied = disciple(level, 50 * 256);
        denied.pv.stats.series = series;
        denied.pv.stats.faction = faction.into();
        assert!(!option(&denied.call(NPC50, "main"), "L50_get_yes"));
        assert_eq!(denied.task(3), 50 * 256);
    }
    let mut graduated = disciple(50, 70 * 256);
    graduated.pv.stats.faction.clear();
    assert!(
        matches!(graduated.call(NPC50,"main"),Some(LuaDialog::Talk{pages,..}) if pages.iter().any(|p|p.contains("Một ngày làm huynh đệ")))
    );
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_573_graduation_boat_chest_cave_and_reward_once() {
    let mut w = disciple(50, 50 * 256);
    finish_graduation(&mut w);
    let repute = w.pv.stats.repute();
    let notes = w.pv.stats.notes.clone();
    w.talk(MASTER, &[]);
    assert_eq!(
        (w.task(3), w.pv.stats.repute(), &w.pv.stats.notes),
        (70 * 256, repute, &notes)
    );
    w.call(CAVE, "OnDeath");
    w.call(ISLAND, "OnDeath");
    assert_eq!((w.item("96"), w.item("101")), (0, 0));
    let mut low = disciple(49, 60 * 256);
    assert!(
        !matches!(low.call(MASTER,"main"),Some(LuaDialog::Talk{callback,..}) if callback=="L60_get")
    );
    let mut outsider = disciple(50, 60 * 256 + 20);
    outsider.pv.stats.faction.clear();
    assert!(!option(&outsider.call(BOAT, "main"), "yes1"));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_573_return_gates_cash_leave_and_return_again() {
    let mut w = disciple(50, 50 * 256);
    finish_graduation(&mut w);
    w.pv.stats.level = 60;
    for id in [32, 36, 41, 324] {
        assert_eq!(w.pv.stats.have_magic(id), -1);
    }
    w.talk(MASTER, &["return_yes"]);
    assert_eq!(w.task(3), 70 * 256 + 20);
    w.pv.stats.cash = 49_999;
    w.talk(MASTER, &["return_complete"]);
    assert_eq!(
        (w.task(3), w.pv.stats.cash, &*w.pv.stats.faction),
        (70 * 256 + 20, 49_999, "")
    );
    w.pv.stats.cash = 60_000;
    let out = run_script(
        &w.root,
        &w.tables,
        &w.worlds,
        MASTER,
        "return_complete",
        &mut w.pv,
    )
    .unwrap();
    assert!(out
        .messages
        .iter()
        .any(|m| m.contains(&w.pv.name) && m.contains("đã trở lại Thiên Vương bang")));
    assert_eq!(
        (w.task(3), w.pv.stats.cash, &*w.pv.stats.faction),
        (80 * 256, 10_000, "tianwang")
    );
    assert_eq!(
        (
            w.pv.stats.rank,
            w.pv.stats.camp,
            w.pv.stats.cur_camp,
            w.pv.stats.last_faction
        ),
        (69, 3, 3, 1)
    );
    for id in [32, 36, 41, 324] {
        assert_eq!(w.pv.stats.have_magic(id), 0);
    }
    assert!(!option(&w.call(MASTER, "main"), "return_complete"));
    assert_eq!(w.pv.stats.cash, 10_000);
    w.talk(MASTER, &["goff_yes"]);
    assert_eq!(
        (
            w.task(3),
            &*w.pv.stats.faction,
            w.pv.stats.camp,
            w.pv.stats.cur_camp,
            w.pv.stats.last_faction
        ),
        (70 * 256, "", 4, 4, 1)
    );
    w.pv.stats.cash = 50_000;
    w.talk(MASTER, &["return_yes"]);
    w.talk(MASTER, &["return_complete"]);
    assert_eq!(
        (
            w.task(3),
            w.pv.stats.cash,
            &*w.pv.stats.faction,
            w.pv.stats.last_faction
        ),
        (80 * 256, 0, "tianwang", 1)
    );
    assert_shxt(&w);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_573_return_conditions_and_shxt_dialogs() {
    for (level, series, camp, shaolin_task) in [
        (59, 0, 4, 0),
        (60, 1, 4, 0),
        (60, 0, 3, 0),
        (60, 0, 4, 10 * 256),
    ] {
        let mut w = disciple(level, 70 * 256);
        w.pv.stats.faction.clear();
        w.pv.stats.series = series;
        w.pv.stats.camp = camp;
        w.pv.stats.tasks.insert(7, shaolin_task);
        assert!(
            !matches!(w.call(MASTER,"main"),Some(LuaDialog::Talk{callback,..}) if callback=="return_select")
        );
        assert_eq!(w.task(3), 70 * 256);
    }
    let w = disciple(60, 70 * 256);
    let script = w.root.read_text(MASTER).unwrap();
    for token in [
        "vt06_",
        "G_TASK",
        "lvl120skill",
        "daiyitoushi",
        "DailogClass",
    ] {
        assert!(!script.contains(token));
    }
    assert!(script.contains("common_talk()"));
    assert!(script.contains("Msg2Faction(GetName()"));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_573_preserves_legacy_repairs_before_common_talk() {
    let mut faction = disciple(60, 70 * 256);
    faction.call(MASTER, "main");
    assert!(faction.pv.stats.faction.is_empty());
    assert_eq!(faction.task(3), 70 * 256);

    let mut pending = disciple(60, 70 * 256);
    pending.pv.stats.faction.clear();
    pending.pv.stats.camp = 4;
    pending.pv.stats.tasks.insert(7, 5 * 256);
    pending.call(MASTER, "main");
    assert_eq!((pending.task(3), pending.task(7)), (70 * 256, 0));
    assert!(matches!(
        pending.call(MASTER, "main"),
        Some(LuaDialog::Talk { callback, .. }) if callback == "return_select"
    ));

    let mut camp = disciple(60, 80 * 256);
    camp.pv.stats.faction.clear();
    camp.pv.stats.camp = 4;
    camp.call(MASTER, "main");
    assert_eq!(camp.task(3), 70 * 256);
    assert_eq!(camp.pv.stats.last_faction, 1);
}
