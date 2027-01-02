//! A simbot plays through [`BotClient`]; a real character plays through a session (#657).

use super::*;
use crate::module::simbot::client::{BotClient, ChooseError, DialogState, TalkStep};
use crate::module::simbot::travel::{Travel, TravelStep};
use crate::module::simbot::walk::{WalkStep, Walker};
use std::time::{Duration, Instant};

const DA_TAU: u32 = 7001;
const MONSTER: u32 = 7002;

fn player_cfg() -> PlayerCfg {
    PlayerCfg { x: 1000, y: 1000, ..PlayerCfg::new("simbot:77", "NguoiThu") }
}

/// The original Dã Tẩu script (`script/Global/seasonnpc.lua`), `dx` away from the player.
fn add_da_tau(sc: &ScenarioWorld, dx: i32) {
    let mut npc = test_npc(sc.world_id, DA_TAU, 1000 + dx, 1000, "Dã Tẩu");
    npc.kind = 3;
    sc.world.npcs.lock().unwrap().push(npc);
}

fn tasks(sc: &ScenarioWorld, acct: &str) -> std::collections::BTreeMap<i32, i32> {
    let accounts = sc.world.accounts.lock().unwrap();
    let r = accounts[acct].role.as_ref().unwrap();
    r.stats.tasks.iter().map(|(&k, &v)| (k as i32, v as i32)).collect()
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_walks_to_da_tau_and_takes_the_quest_by_callback() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    sc.spawn_player(player_cfg());
    sc.with_role_mut("simbot:77", |r| r.is_simbot = true);
    add_da_tau(&sc, 500);
    let bot = BotClient::new(&sc.world, "simbot:77");

    let mut steps = 0;
    loop {
        match bot.talk_to(DA_TAU) {
            TalkStep::Walking => steps += 1,
            TalkStep::Talked(reply) => {
                assert!(reply.is_ok(), "{reply:?}");
                break;
            }
            other => panic!("{other:?}"),
        }
        assert!(steps < 200, "the bot never arrives");
    }
    assert!(steps > 1, "the bot must walk, not jump: {steps}");

    let DialogState::Branches(callbacks) = bot.dialog() else { panic!("{:?}", bot.dialog()) };
    assert_eq!(callbacks, ["Task_Confirm", "Task_Info", "Task_Exit"]);
    assert_eq!(bot.choose("Task_Accept"), Err(ChooseError::NotFound));

    // "No" does not start the quest, "yes" does.
    let before = tasks(&sc, "simbot:77");
    assert!(bot.choose("Task_Exit").unwrap().is_ok());
    assert_eq!(tasks(&sc, "simbot:77"), before);

    assert!(matches!(bot.talk_to(DA_TAU), TalkStep::Talked(_)));
    let reply = bot.choose("Task_Confirm").unwrap();
    assert!(reply.is_ok(), "{reply:?}");
    let after = tasks(&sc, "simbot:77");
    println!("before={before:?}\nafter={after:?}\nreply={reply:?}");
    assert_ne!(after, before);
    assert!(matches!(bot.talk_to(99), TalkStep::NoNpc));
}

/// Everything that a player earns. The names of items are in it, their order too.
#[derive(Debug, PartialEq)]
struct Gains {
    level: i32,
    exp: i32,
    cash: i32,
    items: Vec<String>,
    tasks: std::collections::BTreeMap<i32, i32>,
}

/// Fight a monster with drops, pick up all, then take the quest of Dã Tẩu.
fn play(as_bot: bool) -> (Gains, Gains) {
    let mut sc = ScenarioWorld::from_server_data(53).unwrap();
    let acct = "simbot:77";
    sc.spawn_player(player_cfg());
    sc.with_role_mut(acct, |r| r.is_simbot = as_bot);
    add_da_tau(&sc, 100);
    let mut monster = test_npc(53, MONSTER, 1040, 1000, "Monster");
    (monster.level, monster.exp, monster.base_exp) = (80, 5000, 5000);
    (monster.has_drops, monster.treasure, monster.base_treasure) = (true, 32, 32);
    sc.world.npcs.lock().unwrap().push(monster);

    let gains = |sc: &ScenarioWorld| {
        let tasks = tasks(sc, acct);
        let accounts = sc.world.accounts.lock().unwrap();
        let s = &accounts[acct].role.as_ref().unwrap().stats;
        Gains {
            level: s.level,
            exp: s.exp,
            cash: s.cash,
            items: s.bag.iter().map(|i| i.protocol_fields(0)).collect(),
            tasks,
        }
    };
    let start = gains(&sc);
    let send = |sc: &ScenarioWorld, cmd: &str| {
        if as_bot {
            BotClient::new(&sc.world, acct).send(cmd);
        } else {
            sc.exec(acct, cmd);
        }
    };
    for _ in 0..200 {
        send(&sc, &format!("attack {MONSTER} 53"));
        sc.tick(18);
        if sc.dummy_hp(MONSTER) <= 0 {
            break;
        }
    }
    let drops: Vec<u32> = sc.world.ground_items.lock().unwrap().iter().map(|g| g.id).collect();
    for id in drops {
        send(&sc, &format!("pickup {id}"));
    }
    send(&sc, &format!("talk {DA_TAU}"));
    send(&sc, "choose 0");
    (start, gains(&sc))
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_and_real_character_earn_the_same() {
    if ScenarioWorld::from_server_data(53).is_none() {
        return;
    }
    crate::lua_vm::TEST_RANDOM_SEED.set(Some(77));
    let (start, bot) = play(true);
    let (_, player) = play(false);
    crate::lua_vm::TEST_RANDOM_SEED.set(None);
    println!("start={start:?}\nbot={bot:?}\nplayer={player:?}");
    assert_eq!(bot, player);
    // The run must really earn each kind of gain, or the comparison proves nothing.
    assert_ne!((bot.level, bot.exp), (start.level, start.exp), "no EXP");
    assert_ne!(bot.cash, start.cash, "no silver");
    assert_ne!(bot.items, start.items, "no items");
    assert_ne!(bot.tasks, start.tasks, "no quest");
}

/// Block the 32 x 32 cells `x0..=x1`, `y0..=y1` (cell numbers) of map 53.
fn wall(sc: &mut ScenarioWorld, x0: i32, x1: i32, y0: i32, y1: i32) {
    for gx in x0..=x1 {
        for gy in y0..=y1 {
            let ((rx, ry), cell) = jx_data::locate(gx * 32 + 16, gy * 32 + 16);
            sc.world.obstacles.ready.get_mut(&(53, rx, ry)).expect("region")[cell] = 1;
        }
    }
}

/// A closed room around the cell (`gx`, `gy`).
fn room(sc: &mut ScenarioWorld, gx: i32, gy: i32) {
    wall(sc, gx - 4, gx + 4, gy - 4, gy - 4);
    wall(sc, gx - 4, gx + 4, gy + 4, gy + 4);
    wall(sc, gx - 4, gx - 4, gy - 4, gy + 4);
    wall(sc, gx + 4, gx + 4, gy - 4, gy + 4);
}

fn place_of(sc: &ScenarioWorld, acct: &str) -> (i32, i32, i32) {
    let accounts = sc.world.accounts.lock().unwrap();
    let r = accounts[acct].role.as_ref().unwrap();
    (r.world, r.x, r.y)
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_walks_round_a_wall_at_its_own_speed() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    // A wall between the bot (1000, 1000) and the goal, open only in the south, from y = 1632.
    wall(&mut sc, 35, 35, -32, 50);
    sc.spawn_player(player_cfg());
    let bot = BotClient::new(&sc.world, "simbot:77");
    let mut walker = Walker::default();
    let reach = 20;
    let goal = (1300, 1000);
    let (mut moves, mut south) = (0, 0);
    for _ in 0..5000 {
        let at = place_of(&sc, "simbot:77");
        match walker.step(&sc.world, 77, at, goal, reach) {
            WalkStep::Move { x, y, .. } => {
                let len = crate::combat::scene_dist(at.1, at.2, x, y);
                assert!(len <= f64::from(reach) + 1.5, "step of {len}");
                let reply = bot.send(&format!("move {x} {y} run"));
                assert!(reply.is_ok(), "{:?} at {at:?} to {x},{y}", reply.failure());
                south = south.max(y);
                moves += 1;
            }
            WalkStep::Searching => std::thread::sleep(Duration::from_millis(1)),
            WalkStep::Arrived => break,
            WalkStep::PathNotFound => panic!("there is a way"),
        }
    }
    assert_eq!(place_of(&sc, "simbot:77"), (53, goal.0, goal.1));
    assert!(south >= 1632, "the only way is round the south end: {south}");
    println!("{moves} moves, south end {south}");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn unreachable_goal_gives_path_not_found_and_never_blocks() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    // A large open map, so that the search is long.
    for rx in 0..30 {
        for ry in 0..12 {
            sc.world.obstacles.ready.insert((53, rx, ry), Box::new([0u8; 512]));
        }
    }
    room(&mut sc, 300, 200);
    let goal = (300 * 32 + 16, 200 * 32 + 16);
    let mut walker = Walker::default();
    let started = Instant::now();
    let mut slowest = Duration::ZERO;
    let mut waits = 0;
    let result = loop {
        let before = Instant::now();
        let step = walker.step(&sc.world, 77, (53, 1000, 1000), goal, 20);
        slowest = slowest.max(before.elapsed());
        if step != WalkStep::Searching {
            break step;
        }
        waits += 1;
        assert!(started.elapsed() < Duration::from_secs(60), "no answer");
        std::thread::sleep(Duration::from_millis(5));
    };
    let total = started.elapsed();
    println!("search {total:?}, slowest step {slowest:?}, {waits} waits");
    assert_eq!(result, WalkStep::PathNotFound);
    assert!(waits > 1 && slowest * 4 < total, "a step waited for the search");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn three_refused_steps_give_path_not_found() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else { return };
    let mut walker = Walker::default();
    for round in 0..3 {
        let step = walker.step(&sc.world, 77, (53, 1000, 1000), (1300, 1000), 20);
        assert_eq!(step, WalkStep::Move { x: 1020, y: 1000, dir: 6 }, "round {round}");
        // These do not count: a stun, and a refused step that is not of the walk.
        walker.refused(77, "move 1020 1000 run 6", "stunned");
        walker.refused(77, "move 1 1 run", "blocked 1000 1000");
        walker.refused(77, "move 1020 1000 run 6", "blocked 1000 1000");
    }
    let step = walker.step(&sc.world, 77, (53, 1000, 1000), (1300, 1000), 20);
    assert_eq!(step, WalkStep::PathNotFound);
}

/// The hunt loop of the real tick: the nearest monster is in a closed room, the next one is
/// behind a wall.
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn hunting_bot_leaves_a_locked_monster_and_walks_round_a_wall() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    wall(&mut sc, 40, 40, -32, 45);
    room(&mut sc, 31, 22);
    // Not the town of the test world, where bots keep a stall.
    sc.world.spawn_world = 1;
    let dir = std::env::temp_dir().join(format!("jx-gs-simbot-hunt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("config.json");
    let json = format!(
        r#"{{"enabled": true, "data_dir": "{}", "online_min": 1, "online_max": 5, "target_online": 1,
            "circadian_waves": false, "save_interval_ticks": 999999,
            "train_maps": [{{"min_level": 1, "max_level": 200, "world": 53, "x": 1000, "y": 1000}}]}}"#,
        dir.display()
    );
    std::fs::write(&cfg, json).unwrap();
    sc.world.modules.get::<crate::module::simbot::SimbotModule>().unwrap().set_host(Some(crate::module::simbot::SimbotHost::from_config_path(cfg)));
    // A player on the map makes the bot hunt with real commands.
    sc.spawn_player(PlayerCfg { x: 600, y: 200, ..PlayerCfg::new("real", "NguoiThat") });
    crate::module::simbot::tick(&sc.world, 1);
    {
        let mut host = crate::module::simbot::lock_host(&sc.world);
        let bot = &mut host.as_mut().unwrap().snapshot.bots[0];
        (bot.world, bot.x, bot.y) = (53, 1000, 1000);
    }
    sc.with_role_mut("simbot:1", |r| {
        (r.world, r.x, r.y) = (53, 1000, 1000);
        r.stats.fight_state = 1;
        (r.stats.life, r.stats.life_max) = (100_000, 100_000);
    });
    let locked = sc.spawn_dummy(DummyCfg::new(801, 31 * 32 + 16, 22 * 32 + 16, 100_000));
    let behind = sc.spawn_dummy(DummyCfg::new(802, 1450, 1000, 100_000));

    for _ in 0..4000 {
        sc.tick(1);
        let now = sc.world.frames.load(Ordering::Relaxed);
        crate::module::simbot::tick(&sc.world, now);
        if sc.dummy_hp(behind) < 100_000 {
            break;
        }
        // The game has 55 ms for a tick; the worker needs only a part of it.
        std::thread::sleep(Duration::from_micros(300));
    }
    let at = place_of(&sc, "simbot:1");
    assert!(sc.dummy_hp(behind) < 100_000, "the bot never came to the monster: {at:?}");
    assert_eq!(sc.dummy_hp(locked), 100_000);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Load real maps with their obstacles, exits and talking NPCs. The test region at (1000, 1000) goes away.
fn load_real_maps(sc: &mut ScenarioWorld, ids: &[i32]) {
    let w = &mut sc.world;
    w.obstacles.ready.clear();
    let root = w.root.get_mut().unwrap();
    let slots = crate::world::load_worlds(root);
    let maps: Vec<_> = ids
        .iter()
        .map(|id| crate::region::load_map(root, slots.iter().find(|s| s.id == *id).expect("slot")).expect("map"))
        .collect();
    let templates = jx_legacy_loader::load_npc_templates(root);
    let mut npcs = crate::combat::build_npcs(root, &maps, &templates);
    npcs.retain(|n| n.kind == 3);
    w.trap_scripts = index_trap_scripts(root);
    (w.revive_positions, w.default_revive) = load_revive_positions(root);
    *w.npcs.get_mut().unwrap() = npcs;
    for m in &maps {
        w.traps.ready.extend(m.traps.iter().map(|(&(gx, gy), &tid)| ((m.id, gx, gy), tid)));
        w.obstacles.ready.extend(m.obstacles.iter().map(|(&(rx, ry), g)| ((m.id, rx, ry), g.clone())));
        w.loaded_worlds.insert(m.id, (m.spawn_x, m.spawn_y));
    }
    (w.spawn_x, w.spawn_y) = w.revive_positions[&(53, 19)];
}

fn band(world: i32, x: i32, y: i32) -> jx_simbot::TrainMapBand {
    jx_simbot::TrainMapBand { min_level: 1, max_level: 200, world, x, y }
}

/// Play a trip of `simbot:77` until it ends. Returns the last step and all commands.
fn play_trip(sc: &ScenarioWorld, target: (i32, i32, i32)) -> (TravelStep, Vec<String>) {
    let mut travel = Travel::default();
    travel.prepare(&sc.world, &[]);
    let mut walker = Walker::default();
    let bot = BotClient::new(&sc.world, "simbot:77");
    let mut sent = Vec::new();
    for now in 1..20_000 {
        let step = {
            let accounts = sc.world.accounts.lock().unwrap();
            let role = accounts["simbot:77"].role.as_ref().unwrap();
            travel.step(&sc.world, &mut walker, 77, role, role.stats.run_speed * 2, target, now)
        };
        match step {
            TravelStep::Cmd(cmd) => {
                let reply = bot.send(&cmd);
                if let Some(failure) = reply.failure() {
                    walker.refused(77, &cmd, failure);
                }
                sent.push(cmd);
            }
            TravelStep::Wait => std::thread::sleep(Duration::from_millis(1)),
            end => return (end, sent),
        }
    }
    panic!("the trip does not end: {:?}", &sent[sent.len().saturating_sub(5)..]);
}

fn menu_cmds(sent: &[String]) -> Vec<&str> {
    sent.iter().map(|c| c.split(' ').next().unwrap()).filter(|c| *c != "move").collect()
}

/// `simbot:77` at the revive point of Ba Lăng huyện, with silver and without a talisman.
fn traveller(ids: &[i32], level: i32, cash: i32) -> Option<ScenarioWorld> {
    let mut sc = ScenarioWorld::from_server_data(53)?;
    load_real_maps(&mut sc, ids);
    let (x, y) = (sc.world.spawn_x, sc.world.spawn_y);
    sc.spawn_player(PlayerCfg { x, y, level, ..player_cfg() });
    sc.with_role_mut("simbot:77", |r| {
        r.is_simbot = true;
        r.stats.cash = cash;
    });
    Some(sc)
}

fn cash_of(sc: &ScenarioWorld) -> i32 {
    sc.world.accounts.lock().unwrap()["simbot:77"].role.as_ref().unwrap().stats.cash
}

/// The real tick: a bot of level 20 must train on another map, and walks there through the exit.
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_walks_through_an_exit_to_its_training_map() {
    // Nam Nhạc trấn, where the exit script of Ba Lăng huyện puts a player.
    let Some(mut sc) = traveller(&[53, 54], 20, 0) else { return };
    let script = sc.world.root.lock().unwrap().read_text(r"\script\两湖区\巴陵县\trap\巴陵县to南岳镇.lua").unwrap();
    let args = script.split("NewWorld").nth(1).unwrap().split(['(', ')']).nth(1).unwrap().to_string();
    let to: Vec<i32> = args.split(',').map(|v| v.trim().parse().unwrap()).collect();
    assert_eq!(to[0], 54);

    let dir = std::env::temp_dir().join(format!("jx-gs-simbot-exit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("config.json");
    let json = format!(
        r#"{{"enabled": true, "data_dir": "{}", "online_min": 1, "online_max": 5, "target_online": 2,
            "circadian_waves": false, "save_interval_ticks": 999999, "stalls": {{"enabled": false}},
            "train_maps": [{{"min_level": 1, "max_level": 19, "world": 53, "x": {}, "y": {}}},
                           {{"min_level": 20, "max_level": 49, "world": 54, "x": {}, "y": {}}}]}}"#,
        dir.display(),
        sc.world.spawn_x / 32,
        sc.world.spawn_y / 32,
        to[1],
        to[2]
    );
    std::fs::write(&cfg, json).unwrap();
    sc.world.modules.get::<crate::module::simbot::SimbotModule>().unwrap().set_host(Some(crate::module::simbot::SimbotHost::from_config_path(cfg)));
    crate::module::simbot::tick(&sc.world, 1);
    for (i, bot) in ["simbot:1", "simbot:2"].into_iter().enumerate() {
        sc.with_role_mut(bot, |r| {
            r.stats.level = 20;
            // Without the talisman the only way is the exit.
            r.stats.bag.clear();
        });
        crate::module::simbot::lock_host(&sc.world).as_mut().unwrap().snapshot.bots[i].level = 20;
    }

    let gates: Vec<(i32, i32)> = ["东", "南", "西", "北"]
        .iter()
        .flat_map(|side| {
            let path = format!(r"\script\两湖区\巴陵县\trap\巴陵县{side}门.lua");
            let text = sc.world.root.lock().unwrap().read_text(&path).unwrap();
            text.lines().filter_map(parse_set_pos_args).map(|(x, y)| (x * 32, y * 32)).collect::<Vec<_>>()
        })
        .collect();
    assert!(!gates.is_empty());
    let (mut last, mut ticks) = (place_of(&sc, "simbot:1"), 0);
    let run = sc.world.accounts.lock().unwrap()["simbot:1"].role.as_ref().unwrap().stats.run_speed;
    for now in 2..12_000 {
        crate::module::simbot::tick(&sc.world, now);
        let at = place_of(&sc, "simbot:1");
        if at.0 == 54 {
            break;
        }
        assert_eq!(at.0, 53);
        let step = crate::combat::scene_dist(last.1, last.2, at.1, at.2);
        // The gates of the village move every player with `SetPos`.
        let by_gate = gates.contains(&(at.1, at.2));
        assert!(by_gate || step <= f64::from(run * 9) + 1.5, "the bot jumped {step}: {last:?} -> {at:?}");
        (last, ticks) = (at, now);
        std::thread::sleep(Duration::from_micros(200));
    }
    let at = place_of(&sc, "simbot:1");
    println!("map {} at {},{} after {ticks} ticks", at.0, at.1, at.2);
    assert_eq!(at.0, 54);
    let host = crate::module::simbot::lock_host(&sc.world);
    let saved = &host.as_ref().unwrap().snapshot.bots[0];
    assert_eq!((saved.world, saved.x, saved.y), at);
    drop(host);

    // Both bots walk on to their own place in the area.
    for now in ticks + 2..ticks + 3000 {
        crate::module::simbot::tick(&sc.world, now);
        std::thread::sleep(Duration::from_micros(200));
    }
    let (a, b) = (place_of(&sc, "simbot:1"), place_of(&sc, "simbot:2"));
    assert_eq!((a.0, b.0), (54, 54));
    for p in [a, b] {
        assert!(crate::combat::scene_dist(p.1, p.2, to[1] * 32, to[2] * 32) < 400.0, "{p:?}");
    }
    assert!(crate::combat::scene_dist(a.1, a.2, b.1, b.2) > 60.0, "{a:?} {b:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_pays_the_xa_phu_the_exact_price() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else { return };
    // Station 10 is Ba Lăng huyện.
    let stop = crate::lua_vm::travel_tables::station_stops(&sc.world.root.lock().unwrap(), 10).remove(0);
    let target = (stop.map, stop.x, stop.y);

    let sc = traveller(&[53, stop.map], 20, stop.price + 7).unwrap();
    let (end, sent) = play_trip(&sc, target);
    println!("{} for {} lượng: {} commands, menu {:?}", stop.name, stop.price, sent.len(), menu_cmds(&sent));
    assert_eq!(end, TravelStep::Arrived);
    assert_eq!(place_of(&sc, "simbot:77"), target);
    assert_eq!(cash_of(&sc), 7);
    assert_eq!(menu_cmds(&sent), ["talk", "choose", "choose"]);

    // Too poor: the bot does not even ask.
    let sc = traveller(&[53, stop.map], 20, stop.price - 1).unwrap();
    assert_eq!(play_trip(&sc, target), (TravelStep::NoRoute, vec![]));

    // The Xa Phu of a village refuses a player below level 5. The bot tries once, and pays nothing.
    let sc = traveller(&[53, stop.map], 4, 1000).unwrap();
    let (end, sent) = play_trip(&sc, target);
    assert_eq!(end, TravelStep::NoRoute);
    assert!(menu_cmds(&sent).len() < 8, "{:?}", menu_cmds(&sent));
    assert_eq!((place_of(&sc, "simbot:77").0, cash_of(&sc)), (53, 1000));
    assert!(sc.world.accounts.lock().unwrap()["simbot:77"].role.as_ref().unwrap().dialog.is_none());
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_uses_its_talisman_like_a_player() {
    // Dương Châu (town menu) and Kiếm Các Tây Nam (training menu, level 20).
    for (target, level, end) in [
        ((80, 0, 0), 5, TravelStep::Arrived),
        ((19, 3102 * 32, 3963 * 32), 20, TravelStep::Arrived),
        ((19, 3102 * 32, 3963 * 32), 19, TravelStep::NoRoute),
    ] {
        let Some(sc) = traveller(&[53, target.0], level, 0) else { return };
        let target = if target.0 == 80 {
            let (x, y) = sc.world.revive_positions[&(80, 34)];
            (80, x, y)
        } else {
            target
        };
        let bag = crate::module::simbot::bot_card::make_bot_talismans(&sc.world);
        sc.with_role_mut("simbot:77", |r| r.stats.bag = bag);
        let (result, sent) = play_trip(&sc, target);
        println!("map {}: {:?}", target.0, menu_cmds(&sent));
        assert_eq!(result, end, "{target:?} level {level}");
        if end == TravelStep::Arrived {
            assert_eq!(place_of(&sc, "simbot:77").0, target.0);
            assert_eq!(menu_cmds(&sent)[0], "useitem");
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_training_point_that_nobody_can_reach_is_left_out() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    load_real_maps(&mut sc, &[53]);
    let (x, y) = (sc.world.spawn_x / 32, sc.world.spawn_y / 32);
    let good = band(53, x, y);
    let mut travel = Travel::default();
    travel.prepare(&sc.world, &[band(53, 1, 1), good.clone(), band(9999, x, y)]);
    assert_eq!(travel.bands(), [good]);
}

/// Saved bots of older versions stand outside the map, where no path starts.
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn bot_saved_outside_the_map_starts_in_the_village() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    load_real_maps(&mut sc, &[53, 78]);
    let dir = std::env::temp_dir().join(format!("jx-gs-simbot-void-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("config.json");
    let json = format!(
        r#"{{"enabled": true, "data_dir": "{}", "online_min": 1, "online_max": 5, "target_online": 3, "circadian_waves": false}}"#,
        dir.display()
    );
    std::fs::write(&cfg, json).unwrap();
    let mut host = crate::module::simbot::SimbotHost::from_config_path(cfg);
    let (tx, ty) = sc.world.revive_positions[&(78, 29)];
    for (bot_id, x, y) in [(1, 1580, 3240), (2, tx, ty)] {
        let mut bot = jx_simbot::BotProfile::new(bot_id, format!("Bot{bot_id}"), "default".into(), "wudang".into());
        (bot.world, bot.x, bot.y) = (78, x, y);
        host.snapshot.bots.push(bot);
    }
    sc.world.modules.get::<crate::module::simbot::SimbotModule>().unwrap().set_host(Some(host));
    crate::module::simbot::tick(&sc.world, 1);
    let (map, x, y) = place_of(&sc, "simbot:1");
    assert_eq!(map, 53);
    assert!(crate::combat::scene_dist(x, y, sc.world.spawn_x, sc.world.spawn_y) < 400.0);
    assert_eq!(place_of(&sc, "simbot:2"), (78, tx, ty));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg(feature = "simbot")]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_simbot_tianwang_route_669() {
    use crate::module::simbot::{life::Scene, quest::Step, sect};
    use crate::lua_vm::{run_script, ScriptPlayerView};
    use jx_simbot::{sect::tianwang, SimbotConfig};
    use std::collections::HashMap;

    let Some(mut sc) = ScenarioWorld::from_server_data(11) else { return };
    sc.spawn_player(PlayerCfg { level: 40, faction: "", series: 0, camp: 0,
        ..PlayerCfg::new("simbot:669", "Bot") });
    sc.with_role_mut("simbot:669", |r| r.stats.cash = 1000);
    for map in [11, 53, 59, 60, 61, 65, 71, 73, 77] {
        sc.world.loaded_worlds.insert(map, (1000, 1000));
    }
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../../../../scripts/tianwang_data_manifest.json")).unwrap();
    let paths: Vec<String> = manifest["scripts"].as_array().unwrap().iter()
        .filter_map(|v| v.as_str().map(str::to_owned)).collect();
    let maps = [
        ("天王接引弟子.lua", 11), ("twnpc02.lua", 60), ("twnpc03.lua", 59),
        ("twnpc04.lua", 59), ("twnpc05.lua", 61), ("twnpc06.lua", 59),
        ("twnpc07.lua", 59), ("twnpc08.lua", 59),
        ("巴陵县_药店老板对话.lua", 53), ("巴陵县_杂货店老板对话.lua", 53),
    ];
    for (i, (name, map)) in maps.iter().enumerate() {
        let path = paths.iter().find(|p| p.ends_with(name)).unwrap();
        let mut npc = test_npc(*map, 9000 + i as u32, 1000, 1000, name);
        npc.kind = 3;
        npc.script = format!("\\\\{}", path.replace('/', "\\"));
        sc.world.npcs.lock().unwrap().push(npc);
    }
    let plan = tianwang().unwrap();
    let cfg = SimbotConfig::default();
    let teams = HashMap::new();
    let mut commands = 0;
    let mut kills = 0;
    let mut done = false;
    for turn in 0..500 {
        let step = {
            let accounts = sc.world.accounts.lock().unwrap();
            let role = accounts["simbot:669"].role.as_ref().unwrap();
            let npcs = sc.world.npcs.lock().unwrap();
            let empty = HashMap::new();
            let scene = Scene { world: &sc.world, now: turn, cfg: &cfg, bands: &[], teams: &teams,
                leaders: &empty, positions: &HashMap::new(), heal_targets: &empty,
                npcs: &npcs, ground: &[], pk_targets: &HashMap::new(), squad_orders: &HashMap::new(), party_allies: &HashMap::new() };
            sect::next(&plan, &scene, role)
        };
        match step {
            Step::Visit(npcs) => {
                let npc = npcs.first().expect("NPC của tuyến phải tồn tại");
                sc.with_role_mut("simbot:669", |r| {
                    (r.world, r.x, r.y) = npc.place;
                });
                let reply = sc.exec("simbot:669", &format!("talk {}", npc.id));
                assert!(!reply.contains("fail "), "{reply}");
                commands += 1;
            }
            Step::Cmd(cmd) => {
                let reply = sc.exec("simbot:669", &cmd);
                assert!(!reply.contains("fail "), "{cmd}: {reply}");
                commands += 1;
            }
            Step::HuntNamed(map, scripts) => {
                // Travel and combat are simulated here. Each death runs the real Lua OnDeath.
                for script in scripts {
                    let path = paths.iter().find(|p| p.ends_with(script.as_str())).unwrap();
                    let path = format!("\\\\{}", path.replace('/', "\\"));
                    let mut accounts = sc.world.accounts.lock().unwrap();
                    let role = accounts.get_mut("simbot:669").unwrap().role.as_mut().unwrap();
                    role.dialog = None;
                    role.world = map;
                    let mut view = ScriptPlayerView { name: role.name.clone(), team: Default::default(),
                        world: map, x: role.x, y: role.y, stats: role.stats.clone() };
                    let root = sc.world.root.lock().unwrap();
                    crate::lua_vm::TEST_RANDOM_SEED.set(Some(turn as i64 + 1));
                    run_script(&root, &sc.world.player_tables, &HashMap::new(), &path, "OnDeath", &mut view)
                        .unwrap_or_else(|e| panic!("{path}: {e}"));
                    crate::lua_vm::TEST_RANDOM_SEED.set(None);
                    role.stats = view.stats;
                    kills += 1;
                }
            }
            Step::Done => { done = true; break; }
            other => panic!("Bước không thực hiện được ở lượt {turn}: {other:?}"),
        }
    }
    let accounts = sc.world.accounts.lock().unwrap();
    let role = accounts["simbot:669"].role.as_ref().unwrap();
    println!("Lệnh đối thoại={commands}, lần OnDeath={kills}, task3={:?}, task14={:?}, hoàn tất={done}",
        role.stats.tasks.get(&3), role.stats.tasks.get(&14));
    assert!(done);
    assert_eq!(role.stats.faction, "tianwang");
    assert_eq!(role.stats.tasks.get(&3), Some(&(50 * 256)));
}

#[test]
#[cfg(feature = "simbot")]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_simbot_kunlun_route_670() {
    use crate::module::simbot::{life::Scene, quest::Step, sect};
    use crate::lua_vm::{run_script, ScriptPlayerView};
    use jx_simbot::{sect::kunlun, SimbotConfig};
    use std::collections::HashMap;

    let Some(mut sc) = ScenarioWorld::from_server_data(53) else { return };
    let acct = "simbot:670";
    sc.spawn_player(PlayerCfg { level: 40, faction: "", series: 4, camp: 0,
        ..PlayerCfg::new(acct, "Bot") });
    for map in [11, 53, 131, 139, 140, 141, 145, 135] {
        sc.world.loaded_worlds.insert(map, (1000, 1000));
    }
    let base = "script/tay_bac_bac_khu";
    let npcs = [
        ("script/luong_ho_khu/ba_lang_huyen/npc/ba_lang_chuc_nang_con_lon_ho_phap.lua".to_string(), 53),
        (format!("{base}/con_lon_phai/con_lon_phai/npc/lo_nhan_tieu_han.lua"), 131),
        (format!("{base}/con_lon_phai/con_lon_phai/npc/lo_nhan_than_tuc_lao_nhan.lua"), 131),
        (format!("{base}/con_lon_phai/con_lon_phai/npc/lo_nhan_chu_khuyet.lua"), 131),
        (format!("{base}/con_lon_phai/tu_vi_dien/npc/lo_nhan_thanh_lien_tu.lua"), 139),
    ];
    for (i, (path, map)) in npcs.iter().enumerate() {
        let mut npc = test_npc(*map, 9000 + i as u32, 1000, 1000, path);
        npc.kind = 3;
        npc.script = format!("\\\\{}", path.replace('/', "\\"));
        sc.world.npcs.lock().unwrap().push(npc);
    }
    let chest = format!("{base}/con_lon_phai/kien_tinh_phong_son_dong/obj/kiem_thap_kll40_bao_tuong.lua");
    sc.world.map_objs.push(crate::listen::world_data::MapObjInstance {
        id: 90000, world: 135, x: 1000, y: 1000, data_id: 1, dir: 0,
        name: String::new(), script: format!("\\\\{}", chest.replace('/', "\\")),
    });
    let mobs = [
        format!("{base}/duoc_vuong_coc/duoc_vuong_coc/npc/chien_dau_kll10_dong_vat.lua"),
        format!("{base}/duoc_vuong_coc/duoc_vuong_dong_tang_1/npc/chien_dau_kll20_tho_phi.lua"),
        format!("{base}/duoc_vuong_coc/tuyet_bao_dong_tang_1/npc/chien_dau_kll30_tuyet_bao.lua"),
        format!("{base}/con_lon_phai/kien_tinh_phong_son_dong/npc/chien_dau_kll40_son_tac_tieu_dau_muc.lua"),
        format!("{base}/con_lon_phai/kien_tinh_phong_son_dong/npc/chien_dau_kll40_son_tac_thu_linh.lua"),
    ];
    let plan = kunlun().unwrap();
    let cfg = SimbotConfig::default();
    let teams = HashMap::new();
    let mut done = false;
    let mut states = std::collections::BTreeSet::new();
    for turn in 0..1000 {
        let step = {
            let accounts = sc.world.accounts.lock().unwrap();
            let role = accounts[acct].role.as_ref().unwrap();
            if let Some(state) = role.stats.tasks.get(&9) { states.insert(*state); }
            let npcs = sc.world.npcs.lock().unwrap();
            let empty = HashMap::new();
            let scene = Scene { world: &sc.world, now: turn, cfg: &cfg, bands: &[], teams: &teams,
                leaders: &empty, positions: &HashMap::new(), heal_targets: &empty,
                npcs: &npcs, ground: &[], pk_targets: &HashMap::new(), squad_orders: &HashMap::new(), party_allies: &HashMap::new() };
            sect::next(&plan, &scene, role)
        };
        match step {
            Step::Visit(npcs) => {
                let npc = npcs.first().expect("NPC của tuyến phải tồn tại");
                sc.with_role_mut(acct, |r| { (r.world, r.x, r.y) = npc.place; });
                let reply = sc.exec(acct, &format!("talk {}", npc.id));
                assert!(!reply.contains("fail "), "turn={turn} npc={} place={:?}: {reply}", npc.id, npc.place);
            }
            Step::Cmd(cmd) => {
                let reply = sc.exec(acct, &cmd);
                assert!(!reply.contains("fail "), "{cmd}: {reply}");
            }
            Step::GoTo(place) => sc.with_role_mut(acct, |r| { (r.world, r.x, r.y) = place; }),
            Step::HuntNamed(map, scripts) => {
                for script in scripts {
                    let path = mobs.iter().find(|p| p.ends_with(&script)).expect("script quái");
                    let path = format!("\\\\{}", path.replace('/', "\\"));
                    let mut accounts = sc.world.accounts.lock().unwrap();
                    let role = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
                    role.dialog = None;
                    role.world = map;
                    let mut view = ScriptPlayerView { name: role.name.clone(), team: Default::default(),
                        world: map, x: role.x, y: role.y, stats: role.stats.clone() };
                    let root = sc.world.root.lock().unwrap();
                    crate::lua_vm::TEST_RANDOM_SEED.set(Some(turn as i64 + 1));
                    run_script(&root, &sc.world.player_tables, &HashMap::new(), &path, "OnDeath", &mut view)
                        .unwrap_or_else(|e| panic!("{path}: {e}"));
                    crate::lua_vm::TEST_RANDOM_SEED.set(None);
                    role.stats = view.stats;
                }
            }
            Step::Done => { done = true; break; }
            other => panic!("Bước không thực hiện được ở lượt {turn}: {other:?}"),
        }
    }
    let accounts = sc.world.accounts.lock().unwrap();
    let role = accounts[acct].role.as_ref().unwrap();
    println!("Côn Lôn: task9={:?}, hoàn tất={done}", role.stats.tasks.get(&9));
    let mut report = ScenarioReport::new("Bot Côn Lôn cấp 10–40");
    report.record("Nhập môn", "kunlun", &role.stats.faction, role.stats.faction == "kunlun", "");
    for (level, state) in [(10, 10 * 256), (20, 20 * 256), (30, 30 * 256),
        (40, 40 * 256), (41, 40 * 256 + 20)] {
        report.record(format!("Bước {level}"), state.to_string(), format!("{states:?}"),
            states.contains(&state), "");
    }
    report.record("Hoàn thành", "task9=12800", format!("{:?}", role.stats.tasks.get(&9)),
        done && role.stats.tasks.get(&9) == Some(&(50 * 256)), "");
    report.assert_all_passed();
}
