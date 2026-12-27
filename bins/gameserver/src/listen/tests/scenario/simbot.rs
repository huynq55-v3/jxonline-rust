//! A simbot plays through [`BotClient`]; a real character plays through a session (#657).

use super::*;
use crate::simbot::client::{BotClient, ChooseError, DialogState, TalkStep};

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
