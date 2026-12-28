//! Plays a fixed list of commands on the real map 53 and writes down every reply. To compare two
//! versions of the server, run this with `JX_REPLAY_OUT=<file>` in both and compare the files:
//!
//! ```bash
//! JX_REPLAY_OUT=/tmp/a.txt cargo test -p gameserver replay
//! ```

use super::super::*;

/// `<player>: <command>`, `tick <frames>` or `go <player> <place>`. In a command, `@talker` and
/// `@monster` are the nearest ones, `@binh` is that player and `@item` the first item in the bag.
const SCRIPT: &str = include_str!("replay.txt");

struct Player {
    account: Option<String>,
    session: u64,
    pushed: mpsc::Receiver<String>,
}

fn player(world: &World, session: u64) -> Player {
    let (tx, pushed) = mpsc::channel();
    world.push_txs.lock().unwrap().insert(session, tx);
    Player { account: None, session, pushed }
}

/// The nearest living monster or person: ID and place.
fn nearest(world: &World, who: &str, place: &str) -> (u32, i32, i32) {
    let accounts = world.accounts.lock().unwrap();
    let role = accounts[who].role.as_ref().unwrap();
    let kind = if place == "talker" { 3 } else { 0 };
    let npcs = world.npcs.lock().unwrap();
    npcs.iter()
        .filter(|n| n.world == role.world && n.kind == kind && n.hp > 0)
        .min_by_key(|n| ((n.x - role.x).abs() + (n.y - role.y).abs(), n.id))
        .map(|n| (n.id, n.x, n.y))
        .expect(place)
}

fn fill_in(world: &World, who: &str, text: &str) -> String {
    let mut text = text.replace("@binh", &crate::team::fnv1a("binh").to_string());
    for place in ["talker", "monster"] {
        if text.contains(&format!("@{place}")) {
            text = text.replace(&format!("@{place}"), &nearest(world, who, place).0.to_string());
        }
    }
    if text.contains("@item") {
        let accounts = world.accounts.lock().unwrap();
        let bag = &accounts[who].role.as_ref().unwrap().stats.bag;
        text = text.replace("@item", &bag.first().map_or(0, |i| i.uid).to_string());
    }
    text
}

fn play(run: u8) -> String {
    let dir = std::env::temp_dir().join(format!("jx-replay-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("config.json");
    std::fs::write(&config, r#"{"enabled": false}"#).unwrap();
    let mut world = new_real_test_world(crate::simbot::SimbotHost::from_config_path(config), &[53]);
    *world.simbot.get_mut().unwrap() = None;
    world.admin_card_accounts = HashSet::from(["an".to_string()]);
    *world.ladder.lock().unwrap() = vec![vec![LadderEntry { name: "Đầu Bảng".into(), value: 90 }]];

    let mut players = [player(&world, 1), player(&world, 2)];
    let mut fx = NpcFx::default();
    let mut out = String::new();
    for line in SCRIPT.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        out.push_str(&format!("> {line}\n"));
        if let Some(frames) = line.strip_prefix("tick ") {
            for _ in 0..frames.parse().unwrap() {
                game_tick(&world, &mut fx);
            }
        } else if let Some((who, place)) = line.strip_prefix("go ").and_then(|l| l.split_once(' ')) {
            let (_, x, y) = nearest(&world, who, place);
            let mut accounts = world.accounts.lock().unwrap();
            let role = accounts.get_mut(who).unwrap().role.as_mut().unwrap();
            (role.x, role.y) = (x, y);
            role.stats.fight_state = i32::from(place == "monster");
        } else {
            let (who, text) = line.split_once(": ").expect("<player>: <command>");
            let p = &mut players[if who == "an" { 0 } else { 1 }];
            let text = fill_in(&world, who, text);
            out.push_str(&command(&text, &mut p.account, p.session, &world));
        }
        for (name, p) in ["an", "binh"].iter().zip(&players) {
            for text in p.pushed.try_iter() {
                for line in text.lines() {
                    out.push_str(&format!("[{name}] {line}\n"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// Without this, a difference between two versions would mean nothing.
#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn replay_gives_the_same_replies_each_time() {
    let (first, second) = std::thread::scope(|s| {
        let other = s.spawn(|| play(1));
        (play(0), other.join().unwrap())
    });
    if let Some(path) = std::env::var_os("JX_REPLAY_OUT") {
        std::fs::write(path, &first).unwrap();
    }
    for (a, b) in first.lines().zip(second.lines()) {
        assert_eq!(a, b);
    }
    assert_eq!(first.lines().count(), second.lines().count());
    assert!(!first.contains("fail unknown"), "the script has a command that the server does not know");
}
