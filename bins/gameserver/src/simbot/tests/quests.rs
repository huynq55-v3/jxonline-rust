//! Quests of the simbots (#664 to #668). The bots play in real maps with the original scripts.

use super::*;
use crate::simbot::quest::{ASK, DO, OFFLINE};
use jx_simbot::DaTauConfig;

const DA_TAU: &str = "da_tau";
const TOWN: (u16, u16, i32, i32, i32) = (1, 99, 53, 1600, 3200);
const STATE: i32 = 1020;
const KIND: i32 = 1021;
const COURSE: i32 = 1028;
const ROW: i32 = 1030;

/// Fixes the random numbers of the scripts until the end of the test.
struct Seed;

impl Drop for Seed {
    fn drop(&mut self) {
        crate::lua_vm::TEST_RANDOM_SEED.set(None);
    }
}

fn set_seed(seed: i64) -> Seed {
    crate::lua_vm::TEST_RANDOM_SEED.set(Some(seed));
    Seed
}

/// Bots with real quests in Ba Lăng Huyện, rich enough for a trip.
fn quest_world(tag: &str, count: usize, maps: &[i32]) -> (World, PathBuf) {
    quest_world_at(tag, count, maps, 30)
}

fn quest_world_at(tag: &str, count: usize, maps: &[i32], level: u16) -> (World, PathBuf) {
    quest_world_on(tag, count, maps, level, TOWN)
}

fn quest_world_on(tag: &str, count: usize, maps: &[i32], level: u16, band: (u16, u16, i32, i32, i32)) -> (World, PathBuf) {
    let (world, dir) = training_world(tag, count, &[band], maps);
    {
        let mut guard = world.simbot.lock().unwrap();
        let host = guard.as_mut().unwrap();
        host.config.quests.enabled = true;
        host.config.quests.da_tau.min_level = level;
        for bot in &mut host.snapshot.bots {
            (bot.level, bot.cash) = (level, 100_000);
        }
    }
    tick(&world, 0);
    (world, dir)
}

fn host<T>(world: &World, f: impl FnOnce(&mut SimbotHost) -> T) -> T {
    f(world.simbot.lock().unwrap().as_mut().unwrap())
}

fn bot<T>(world: &World, f: impl FnOnce(&mut BotProfile) -> T) -> T {
    host(world, |h| f(&mut h.snapshot.bots[0]))
}

fn task(world: &World, id: i32) -> i32 {
    with_bot(world, 1, |r| r.stats.tasks.get(&id).copied().unwrap_or(0))
}

fn set_task(world: &World, id: i32, value: i32) {
    with_bot(world, 1, |r| r.stats.tasks.insert(id, value));
}

/// The quest events of bot 1, oldest first.
fn events(world: &World) -> Vec<Event> {
    use EventKind::*;
    host(world, |h| h.events.recent(1).filter(|e| matches!(e.event, QuestStart | QuestDone | QuestCancel | Stuck)).cloned().collect())
}

fn has(world: &World, kind: EventKind) -> bool {
    events(world).iter().any(|e| e.event == kind)
}

fn add_player(world: &World) {
    let mut role = build_role(world, &BotProfile::new(9999, "RealPlayer".into(), "d".into(), "wudang".into()), None);
    role.is_simbot = false;
    let account = Account { password: "x".into(), role: Some(role), active_session: Some(1) };
    world.accounts.lock().unwrap().insert("real_acc".into(), account);
}

/// What the player read on the world channel.
fn heard(world: &World) -> Vec<String> {
    let mut accounts = world.accounts.lock().unwrap();
    let role = accounts.get_mut("real_acc").unwrap().role.as_mut().unwrap();
    std::mem::take(&mut role.pending_events).into_iter().filter(|l| l.starts_with("chat all ")).collect()
}

/// Random numbers with which Dã Tẩu gives a task that `wanted(kind, row)` takes.
fn seed_for(world: &World, wanted: impl Fn(i32, i32) -> bool) -> Seed {
    let level = with_bot(world, 1, |r| r.stats.level) as u16;
    let npc = {
        let npcs = world.npcs.lock().unwrap();
        npcs.iter().find(|n| [53, 78].contains(&n.world) && n.name.trim() == "Dã Tẩu").map(|n| (n.id, n.world, n.x, n.y)).unwrap()
    };
    let mut role = build_role(world, &BotProfile { level, ..BotProfile::new(9998, "Probe".into(), "d".into(), "wudang".into()) }, None);
    (role.is_simbot, role.world, role.x, role.y) = (false, npc.1, npc.2, npc.3);
    let account = Account { password: "x".into(), role: Some(role), active_session: Some(2) };
    world.accounts.lock().unwrap().insert("probe".into(), account);
    let send = |cmd: &str| crate::listen::commands::command(cmd, &mut Some("probe".into()), 2, world);
    let found = (1..3000).find(|&seed| {
        world.accounts.lock().unwrap().get_mut("probe").unwrap().role.as_mut().unwrap().stats.tasks.clear();
        crate::lua_vm::TEST_RANDOM_SEED.set(Some(seed));
        send(&format!("talk {}", npc.0));
        send("choose 0");
        let accounts = world.accounts.lock().unwrap();
        let tasks = &accounts["probe"].role.as_ref().unwrap().stats.tasks;
        tasks.get(&COURSE) == Some(&1) && wanted(tasks[&KIND], tasks[&ROW])
    });
    world.accounts.lock().unwrap().remove("probe");
    set_seed(found.expect("no such task"))
}

/// One column of a row in `tasklink_<table>.txt`; row 1 is the header.
fn cell(table: &str, row: i32, column: &str) -> String {
    let path = format!("{}/../../data/server/settings/task/tasklink_{table}.txt", env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(path).unwrap();
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(|l| l.split('\t').map(str::trim).collect::<Vec<_>>());
    let col = lines.next().unwrap().iter().position(|h| *h == column).unwrap();
    lines.nth(row as usize - 2).unwrap()[col].to_string()
}

fn number(table: &str, row: i32, column: &str) -> i32 {
    cell(table, row, column).parse().unwrap()
}

/// An item with exactly these properties, as a monster drops it.
fn item(world: &World, (genre, detail, particular): (u8, u16, u16), level: i32, series: u8, uid: u32) -> crate::item::ItemInstance {
    world.item_catalog.make_lua_item(genre, detail, particular, level, series, uid).unwrap()
}

fn started(world: &World, kind: i32) {
    let time = play_until(world, 300, || has(world, EventKind::QuestStart));
    assert!(time.is_some(), "no quest: {:?} {:?}", bot(world, |b| b.quests.clone()), host(world, |h| h.tally.clone()));
    assert_eq!(task(world, KIND), kind);
}

fn finished(world: &World, seconds: u64) {
    let time = play_until(world, seconds, || has(world, EventKind::QuestDone) || has(world, EventKind::Stuck) || has(world, EventKind::QuestCancel));
    let all: Vec<_> = events(world).iter().map(|e| (e.event, e.reason, e.detail.clone())).collect();
    println!("done after {:?} s: {all:?}", time.map(|t| t / 18));
    assert_eq!(all.last().map(|e| e.0), Some(EventKind::QuestDone), "{:?}", host(world, |h| h.tally.clone()));
    assert_eq!(task(world, COURSE), 3, "the reward is taken");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_takes_a_buy_task_by_itself_and_gets_the_reward() {
    // The towns whose shops are in the table.
    let (world, dir) = quest_world("dt-buy", 1, &[53, 78, 11, 1, 37, 80, 162, 176]);
    add_player(&world);
    let _seed = seed_for(&world, |kind, row| kind == 1 && row < 30);
    started(&world, 1);
    let row = task(&world, ROW);
    println!("wants {}", cell("buygoods", row, "Genre") + "/" + &cell("buygoods", row, "Detail") + "/" + &cell("buygoods", row, "Particular"));
    finished(&world, 1800);
    let bought: Vec<_> = trades(&world).into_iter().filter(|(cmd, _)| cmd.starts_with("buy ")).collect();
    println!("{bought:?}");
    assert!(bought.iter().any(|(cmd, paid)| cmd.ends_with(" 1") && *paid < 0), "{bought:?}");
    let kind = |i: &crate::item::ItemInstance| (i32::from(i.genre), i32::from(i.detail), i32::from(i.particular), i.level);
    let want = (number("buygoods", row, "Genre"), number("buygoods", row, "Detail"), number("buygoods", row, "Particular"), number("buygoods", row, "Level"));
    assert!(!with_bot(&world, 1, |r| r.stats.bag.iter().any(|i| kind(i) == want)), "the item is given away");
    assert_eq!(bot(&world, |b| b.quests.today[DA_TAU]), 1);
    // The player reads about it, without numbers of variables or places.
    play_until(&world, 20, || false);
    let lines = heard(&world);
    println!("{lines:#?}");
    assert!(lines.iter().any(|l| l.contains("Dã Tẩu")), "{lines:?}");
    assert!(lines.iter().all(|l| !l.contains(DA_TAU)), "{lines:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_finds_items_with_and_without_an_attribute() {
    for with_magic in [false, true] {
        let (world, dir) = quest_world(&format!("dt-find-{with_magic}"), 1, &[53]);
        let is_magic = |row: i32| cell("findgoods", row, "MagicEnName") != "n";
        let _seed = seed_for(&world, |kind, row| kind == 2 && is_magic(row) == with_magic && number("findgoods", row, "Genre") == 0);
        started(&world, 2);
        let row = task(&world, ROW);
        let kind = (0, number("findgoods", row, "Detail") as u16, number("findgoods", row, "Particular") as u16);
        let or = |column: &str, any: i32| cell("findgoods", row, column).parse().unwrap_or(any);
        assert_eq!(play_until(&world, 60, || !has(&world, EventKind::QuestStart)), None);
        assert!(!has(&world, EventKind::QuestDone), "nothing found yet");
        let mut found = item(&world, kind, or("Level", 1), or("GoodsFive", 0) as u8, 900_001);
        let magic = |val: i32| crate::item::MagicLine { attr_id: or("MagicEnName", 0) as u16, val, param3: 0 };
        // The wrong value of the attribute does not fit.
        let mut wrong = item(&world, kind, or("Level", 1), or("GoodsFive", 0) as u8, 900_002);
        if with_magic {
            found.magic = vec![magic(or("MinValue", 0))];
            wrong.magic = vec![magic(or("MaxValue", 0) + 1)];
        }
        with_bot(&world, 1, |r| {
            r.stats.bag.retain(|i| i.genre != 0);
            if with_magic {
                r.stats.add_to_bag(wrong).unwrap();
            }
            r.stats.add_to_bag(found).unwrap();
        });
        finished(&world, 300);
        assert!(!with_bot(&world, 1, |r| r.stats.bag.iter().any(|i| i.uid == 900_001)), "the item is given away");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_shows_an_item_and_keeps_it() {
    let (world, dir) = quest_world("dt-show", 1, &[53]);
    let _seed = seed_for(&world, |kind, _| kind == 3);
    started(&world, 3);
    let row = task(&world, ROW);
    let mut found = item(&world, (0, 3, 0), 5, 0, 900_001);
    let val = number("showgoods", row, "MinValue");
    found.magic = vec![crate::item::MagicLine { attr_id: number("showgoods", row, "MagicEnName") as u16, val, param3: 0 }];
    // The bot would wear it at once.
    found.req_level = 99;
    with_bot(&world, 1, |r| r.stats.add_to_bag(found).unwrap());
    finished(&world, 300);
    assert!(with_bot(&world, 1, |r| r.stats.bag.iter().any(|i| i.uid == 900_001)), "the bot still has it");
    let _ = fs::remove_dir_all(&dir);
}

/// Puts `count` map pieces on the ground next to the bot, as monsters drop them, one by one.
fn drop_maps(world: &World, map: i32, count: i32, done: impl Fn() -> bool) {
    for n in 0..count {
        let (at, x, y) = with_bot(world, 1, |r| (r.world, r.x, r.y));
        assert_eq!(at, map);
        let piece = item(world, (6, 1, 206), 1, 0, 910_000 + n as u32);
        world.ground_items.lock().unwrap().push(crate::item::GroundItem {
            id: 910_000 + n as u32,
            world: map,
            x: x + 20,
            y,
            spawned_tick: world.frames.load(std::sync::atomic::Ordering::Relaxed),
            owner: Some("simbot:1".into()),
            belong_until: u64::MAX,
            life_ticks: 18 * 600,
            kind: crate::item::GroundKind::Item(piece),
        });
        let mine = |world: &World| world.ground_items.lock().unwrap().iter().any(|g| g.id >= 910_000);
        assert!(play_until(world, 120, || !mine(world)).is_some(), "the bot leaves the piece");
        if done() {
            break;
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_collects_maps_on_the_right_map() {
    let (world, dir) = quest_world_at("dt-maps", 1, &[53, 78], 10);
    let _seed = seed_for(&world, |kind, row| kind == 4 && number("findmaps", row, "MapID") == 78);
    started(&world, 4);
    let time = play_until(&world, 600, || with_bot(&world, 1, |r| r.world) == 78 && host(&world, |h| h.life.prey_of(1)).is_some());
    assert!(time.is_some(), "the bot does not hunt on map 78: {:?}", events(&world));
    let count = number("findmaps", task(&world, ROW), "Num");
    drop_maps(&world, 78, count, || false);
    finished(&world, 600);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_collects_fragments() {
    let (world, dir) = quest_world("dt-fragments", 1, &[53]);
    let _seed = seed_for(&world, |kind, row| kind == 6 && number("worldmaps", row, "Num") <= 5);
    started(&world, 6);
    let count = number("worldmaps", task(&world, ROW), "Num");
    drop_maps(&world, 53, count, || false);
    finished(&world, 300);
    assert_eq!(task(&world, 1027), 0, "the pieces are given away");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_earns_exp_for_a_task() {
    let (world, dir) = quest_world_on("dt-exp", 1, &[78], 20, (1, 99, 78, 1580, 3240));
    let _seed = seed_for(&world, |kind, row| kind == 5 && number("upground", row, "NumericType") == 2 && number("upground", row, "NumericValue") <= 15_000);
    started(&world, 5);
    let start = with_bot(&world, 1, |r| r.stats.exp);
    finished(&world, 1800);
    println!("EXP {start} -> {}", with_bot(&world, 1, |r| r.stats.exp));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_task_that_is_off_is_given_back_but_never_with_a_punishment() {
    let (world, dir) = quest_world("dt-cancel", 1, &[53]);
    host(&world, |h| h.config.quests.da_tau.types.clear());
    // At the start of a chain: twice, then the bot waits for the next day.
    let time = play_until(&world, 300, || bot(&world, |b| b.quests.wait_until.contains_key(DA_TAU)));
    assert!(time.is_some(), "{:?}", events(&world));
    let cancels = |world: &World| events(world).iter().filter(|e| e.event == EventKind::QuestCancel).map(|e| e.reason).collect::<Vec<_>>();
    assert_eq!(cancels(&world), [Some(Reason::TypeOff); 3], "two are given back, the third stays");
    assert_eq!((task(&world, 1036), task(&world, 1029)), (2, 0), "not punished");
    let day = 86_400;
    assert_eq!(bot(&world, |b| b.quests.wait_until[DA_TAU]) % day, 0);
    assert_eq!(play_until(&world, 60, || bot(&world, |b| b.quests.active.is_some())), None);

    // In a chain with one chance: the first cancel keeps the chain, the second starts a new one.
    let state = task(&world, STATE);
    set_task(&world, STATE, (state & 0x00ff_ff00) | (1 << 24) | 3);
    bot(&world, |b| b.quests.wait_until.clear());
    let byte = |n: i32| (task(&world, STATE) >> (8 * (n - 1))) & 0xff;
    assert!(play_until(&world, 60, || byte(4) == 0).is_some());
    assert_eq!(byte(1), 3, "the chain goes on");
    assert!(play_until(&world, 60, || byte(1) == 0).is_some());
    assert_eq!(task(&world, 1036), 0, "a new chain has no bad marks");
    let time = play_until(&world, 300, || bot(&world, |b| b.quests.wait_until.contains_key(DA_TAU)));
    assert!(time.is_some());
    assert_eq!((task(&world, 1036), task(&world, 1029)), (2, 0), "not punished");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_late_task_is_given_back_with_its_reason() {
    let (world, dir) = quest_world("dt-late", 1, &[53]);
    let _seed = seed_for(&world, |kind, _| kind == 2);
    started(&world, 2);
    bot(&world, |b| b.quests.active.as_mut().unwrap().started_unix -= 46 * 60);
    assert!(play_until(&world, 120, || has(&world, EventKind::QuestCancel)).is_some());
    let last = events(&world).into_iter().find(|e| e.event == EventKind::QuestCancel).unwrap();
    assert_eq!(last.reason, Some(Reason::TimeLimit), "{last:?}");
    assert_eq!(task(&world, 1036), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_stops_at_the_daily_number() {
    let (world, dir) = quest_world("dt-daily", 1, &[53]);
    host(&world, |h| h.config.quests.da_tau.daily_max = 3);
    let _seed = seed_for(&world, |kind, _| kind == 6);
    set_task(&world, 1027, 100_000);
    let done = |world: &World| bot(world, |b| b.quests.today.get(DA_TAU).copied().unwrap_or(0));
    assert!(play_until(&world, 300, || done(&world) == 3).is_some(), "{:?}", events(&world));
    assert_eq!(play_until(&world, 120, || done(&world) > 3 || bot(&world, |b| b.quests.active.is_some())), None);
    assert_eq!(events(&world).iter().filter(|e| e.event == EventKind::QuestDone).count(), 3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_starts_only_when_the_config_allows_it() {
    let (world, dir) = quest_world("dt-rules", 2, &[53]);
    let start = host(&world, |h| h.config.quests.clone());
    let active = |world: &World| host(world, |h| h.snapshot.bots.iter().filter(|b| b.quests.active.is_some()).count());
    let off = |edit: &dyn Fn(&mut jx_simbot::QuestsConfig)| {
        let mut cfg = start.clone();
        edit(&mut cfg);
        host(&world, |h| h.config.quests = cfg);
        assert_eq!(play_until(&world, 11, || active(&world) > 0), None);
    };
    off(&|c| c.enabled = false);
    off(&|c| c.max_concurrent = 0);
    off(&|c| c.da_tau.enabled = false);
    off(&|c| c.da_tau.min_level = 31);
    off(&|c| c.da_tau = DaTauConfig { min_cash: 1_000_000, ..c.da_tau.clone() });
    host(&world, |h| h.snapshot.bots.iter_mut().for_each(|b| { b.quests.wait_until.insert(DA_TAU.into(), unix_now() + 1000); }));
    off(&|_| {});
    host(&world, |h| h.snapshot.bots.iter_mut().for_each(|b| b.quests.wait_until.clear()));
    host(&world, |h| h.config.quests.max_concurrent = 1);
    assert!(play_until(&world, 11, || active(&world) > 0).is_some());
    assert_eq!(play_until(&world, 11, || active(&world) > 1), None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_closed_way_is_reported_and_the_bot_trains_again() {
    let (mut world, dir) = quest_world("dt-closed", 1, &[53]);
    let (nx, ny) = {
        let npcs = world.npcs.lock().unwrap();
        npcs.iter().find(|n| n.world == 53 && n.name.trim() == "Dã Tẩu").map(|n| (n.x, n.y)).unwrap()
    };
    // The bot starts far away, and all ground around the NPC is closed.
    let (x, y) = {
        let npcs = world.npcs.lock().unwrap();
        let far = |n: &&crate::combat::NpcInstance| n.world == 53 && n.kind == 0 && crate::combat::scene_dist(n.x, n.y, nx, ny) > 1500.0;
        npcs.iter().find(far).map(|n| (n.x, n.y)).unwrap()
    };
    with_bot(&world, 1, |r| (r.x, r.y) = (x, y));
    for ((map, rx, ry), cells) in world.obstacles.iter_mut() {
        let (left, top) = (rx * 512, ry * 1024);
        if *map == 53 && (left - 400..left + 912).contains(&nx) && (top - 400..top + 1424).contains(&ny) {
            cells.iter_mut().for_each(|c| *c = 1);
        }
    }
    let time = play_until(&world, 900, || has(&world, EventKind::Stuck));
    assert!(time.is_some(), "{:?}", bot(&world, |b| b.quests.clone()));
    let stuck = events(&world).pop().unwrap();
    assert_eq!(stuck.reason, Some(Reason::PathNotFound), "{stuck:?}");
    let wait = bot(&world, |b| b.quests.wait_until[DA_TAU]) - unix_now();
    assert!((5 * 3600..=6 * 3600).contains(&wait), "{wait}");
    let exp = with_bot(&world, 1, |r| r.stats.exp);
    assert!(play_until(&world, 300, || with_bot(&world, 1, |r| r.stats.exp) > exp).is_some(), "the bot does not train");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_restart_goes_on_with_the_same_task() {
    let (world, dir) = quest_world("dt-restart", 1, &[53]);
    let _seed = seed_for(&world, |kind, row| kind == 6 && number("worldmaps", row, "Num") <= 5);
    started(&world, 6);
    let tasks = |world: &World| with_bot(world, 1, |r| r.stats.tasks.clone());
    let (before, quest) = (tasks(&world), bot(&world, |b| b.quests.active.clone().unwrap()));
    assert_eq!(quest.step, DO);
    host(&world, |h| {
        save_roles(&world, h.snapshot.bots.iter_mut());
        h.flush().unwrap();
    });
    drop(world);

    let mut host2 = SimbotHost::from_config_path(dir.join("config.json"));
    host2.config.quests.enabled = true;
    let world = crate::listen::new_real_test_world(host2, &[53]);
    tick(&world, 0);
    assert_eq!(tasks(&world), before);
    assert_eq!(bot(&world, |b| b.quests.active.clone().unwrap()), quest);
    set_task(&world, 1027, 50);
    finished(&world, 300);
    assert!(!has(&world, EventKind::QuestStart), "it is the same task");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn no_start_is_told_when_the_script_refuses() {
    let (world, dir) = quest_world("dt-refused", 1, &[53]);
    add_player(&world);
    // The script gives 40 tasks a day.
    let today = with_bot(&world, 1, |_| {
        let out = std::process::Command::new("date").arg("+%y%m%d").output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().parse::<i32>().unwrap()
    });
    for (id, value) in [(COURSE, 3), (2419, today), (2420, 40)] {
        set_task(&world, id, value);
    }
    assert!(play_until(&world, 120, || bot(&world, |b| b.quests.wait_until.contains_key(DA_TAU))).is_some(), "{:?}", events(&world));
    play_until(&world, 30, || false);
    assert!(!has(&world, EventKind::QuestStart));
    assert_eq!(events(&world).pop().unwrap().reason, Some(Reason::DailyLimit));
    let lines = heard(&world);
    assert!(!lines.iter().any(|l| l.contains("Dã Tẩu")), "{lines:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn the_gm_sees_starts_and_stops_quests() {
    let (world, dir) = quest_world("dt-gm", 2, &[53]);
    host(&world, |h| h.config.quests.enabled = false);
    let gm = |cmd: &str| handle_gm_command(&world, cmd);
    assert!(gm("quest status").starts_with("ok simbot quest active=0 max=30 waiting=0 today=0"), "{}", gm("quest status"));
    assert_eq!(gm("quest Bot0 nothing"), "fail unknown_quest nothing");
    assert_eq!(gm("quest Nobody da_tau"), "fail bot_not_found Nobody");
    assert_eq!(gm("quest Bot0 stop"), "fail no_quest Bot0");
    assert!(gm("quest a b c").starts_with("fail usage"));

    // Not the level, the silver or the waiting time of the config, but the script has to agree.
    host(&world, |h| h.config.quests.da_tau.min_level = 99);
    bot(&world, |b| b.quests.wait_until.insert(DA_TAU.into(), unix_now() + 1000));
    assert_eq!(gm("quest Bot0 da_tau"), "ok simbot quest start Bot0 da_tau");
    assert_eq!(bot(&world, |b| b.quests.active.clone().unwrap().step), ASK);
    assert!(play_until(&world, 120, || has(&world, EventKind::QuestStart)).is_some());
    let status = gm("quest status");
    assert!(status.contains("active=1") && status.contains("Bot0 da_tau bước do"), "{status}");
    assert_eq!(gm("quest Bot0 stop"), "ok simbot quest stop Bot0 da_tau");
    assert!(bot(&world, |b| b.quests.active.is_none()));
    let log = gm("quest log Bot0");
    assert!(log.contains("\"quest_start\"") && log.contains("\"quest_cancel\"") && log.contains("\"gm\""), "{log}");
    let _ = fs::remove_dir_all(&dir);
}

/// A bot that earns nothing uses its talisman, and then it is offline for an hour.
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_without_monsters_goes_to_town_and_then_offline() {
    let (world, dir) = training_world("no-gain", 1, &[(20, 49, 78, 1580, 3240)], &[53, 78]);
    world.npcs.lock().unwrap().retain(|n| n.kind != 0);
    tick(&world, 0);
    let stuck = |world: &World| events(world).iter().filter(|e| e.event == EventKind::Stuck).map(|e| e.reason.unwrap()).collect::<Vec<_>>();
    assert!(play_until(&world, 660, || !stuck(&world).is_empty()).is_some());
    assert_eq!(stuck(&world), [Reason::NoProgress]);
    assert!(play_until(&world, 660, || world.accounts.lock().unwrap().is_empty()).is_some());
    assert_eq!(stuck(&world), [Reason::NoProgress, Reason::StuckAgain]);
    assert!(bot(&world, |b| b.quests.wait_until[OFFLINE]) > unix_now() + 3500);
    // The hour is over.
    bot(&world, |b| b.quests.wait_until.insert(OFFLINE.into(), unix_now() - 1));
    assert!(play_until(&world, 5, || !world.accounts.lock().unwrap().is_empty()).is_some());
    let _ = fs::remove_dir_all(&dir);
}
