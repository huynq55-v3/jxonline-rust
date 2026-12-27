//! A simbot plays through [`BotClient`]; a real character plays through a session (#657).

use super::*;
use crate::simbot::client::{BotClient, ChooseError, DialogState, TalkStep};
use crate::simbot::walk::{WalkStep, Walker};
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
            sc.world.obstacles.get_mut(&(53, rx, ry)).expect("region")[cell] = 1;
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
            WalkStep::Move { x, y } => {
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
            sc.world.obstacles.insert((53, rx, ry), Box::new([0u8; 512]));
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
        assert_eq!(step, WalkStep::Move { x: 1020, y: 1000 }, "round {round}");
        // These do not count: a stun, and a refused step that is not of the walk.
        walker.refused(77, "move 1020 1000 run", "stunned");
        walker.refused(77, "move 1 1 run", "blocked 1000 1000");
        walker.refused(77, "move 1020 1000 run", "blocked 1000 1000");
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
    sc.world.simbot = Mutex::new(Some(crate::simbot::SimbotHost::from_config_path(cfg)));
    // A player on the map makes the bot hunt with real commands.
    sc.spawn_player(PlayerCfg { x: 600, y: 200, ..PlayerCfg::new("real", "NguoiThat") });
    crate::simbot::tick(&sc.world, 1);
    {
        let mut host = sc.world.simbot.lock().unwrap();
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
        crate::simbot::tick(&sc.world, now);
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
