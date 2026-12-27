//! What a player sees of a bot that moves. The client draws a character from its place, state and
//! direction, so each fault here is a bad animation.

use super::*;
use crate::combat::scene_dist;
use crate::player::MoveState;

/// Decisions of a bot that a player can see.
const PACE: u64 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    at: (i32, i32, i32),
    state: MoveState,
    dir: u8,
    speed: i32,
}

impl Seen {
    fn is_moving(&self) -> bool {
        matches!(self.state, MoveState::Run | MoveState::Walk)
    }

    fn dist(&self, other: &Seen) -> f64 {
        scene_dist(self.at.0, self.at.1, other.at.0, other.at.1)
    }
}

#[derive(Debug, Default)]
struct Faults {
    steps: usize,
    /// Moving state without a new place for more than two decisions: it runs on the spot.
    on_the_spot: usize,
    /// A slow step in the middle of a run.
    hitches: usize,
    /// It turns for one step and turns back.
    flickers: usize,
    /// It slides without a walk or run state.
    slides: usize,
}

/// `seen` has one entry per decision.
fn faults(seen: &[Seen]) -> Faults {
    let mut out = Faults::default();
    let mut still = 0;
    for w in seen.windows(2) {
        let same_map = w[0].at.2 == w[1].at.2;
        let step = if same_map { w[0].dist(&w[1]) } else { 0.0 };
        still = if w[1].is_moving() && step < 1.0 { still + 1 } else { 0 };
        out.on_the_spot += usize::from(still >= 3);
        out.steps += usize::from(step >= 1.0);
        out.slides += usize::from(step >= 1.0 && !w[1].is_moving());
    }
    for w in seen.windows(4).filter(|w| w.iter().all(|s| s.is_moving() && s.at.2 == w[0].at.2)) {
        let steps = [w[0].dist(&w[1]), w[1].dist(&w[2]), w[2].dist(&w[3])];
        let full = f64::from(w[1].speed) * PACE as f64;
        out.hitches += usize::from(steps[0] >= 1.0 && steps[2] >= 1.0 && steps[1] < full * 0.7);
        out.flickers += usize::from(w[1].dir != w[2].dir && w[1].dir == w[3].dir);
    }
    out
}

fn watch(world: &World, bots: u32, seconds: u64) -> Vec<Vec<Seen>> {
    world.simbot.lock().unwrap().as_mut().unwrap().config.background_decision_ticks = PACE;
    let mut fx = crate::listen::NpcFx::default();
    let mut seen = vec![Vec::new(); bots as usize];
    for tick in 0..18 * seconds {
        if tick > 0 {
            play(world, &mut fx);
        }
        if tick % PACE == 0 {
            for id in 1..=bots {
                let now = with_bot(world, id, |r| Seen { at: (r.x, r.y, r.world), state: r.stats.move_state, dir: r.dir, speed: if r.stats.move_state == MoveState::Walk { 5 } else { r.stats.run_speed } });
                seen[id as usize - 1].push(now);
            }
        }
    }
    seen
}

fn check(what: &str, seen: &[Vec<Seen>]) {
    let all: Vec<Faults> = seen.iter().map(|s| faults(s)).collect();
    let sum = |f: fn(&Faults) -> usize| all.iter().map(f).sum::<usize>();
    let steps = sum(|f| f.steps);
    let total = (sum(|f| f.on_the_spot), sum(|f| f.slides), sum(|f| f.hitches), sum(|f| f.flickers));
    println!("MOTION {what}: steps={steps} on_the_spot={} slides={} hitches={} flickers={}", total.0, total.1, total.2, total.3);
    assert!(steps > 30, "{what}: the bots move");
    assert_eq!((total.0, total.1), (0, 0), "{what}: (on the spot, slides)");
    // A target can jump or die: rare breaks are normal.
    assert!(total.2 * 50 <= steps && total.3 * 50 <= steps, "{what}: {total:?} of {steps} steps");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_hunting_bot_moves_like_a_player() {
    let (world, dir) = training_world("motion-hunt", 4, &[(20, 49, 78, 1580, 3240)], &[78]);
    tick(&world, 0);
    let seen = watch(&world, 4, 60);
    check("hunt", &seen);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_bot_that_strolls_in_town_stops_between_its_steps() {
    let (world, dir) = training_world("motion-town", 4, &[(1, 99, 53, 1620, 3200)], &[53]);
    // Nothing to hunt.
    world.npcs.lock().unwrap().retain(|n| n.kind != 0);
    let (x, y) = (world.spawn_x, world.spawn_y);
    tick(&world, 0);
    for id in 1..=4 {
        with_bot(&world, id, |r| (r.x, r.y) = free_place(&world, 53, (x, y), id as usize));
    }
    let seen = watch(&world, 4, 60);
    check("stroll", &seen);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn a_vendor_walks_to_its_place_and_then_sits() {
    let (world, dir) = training_world("motion-stall", 1, &[(1, 99, 53, 1620, 3200)], &[53]);
    world.simbot.lock().unwrap().as_mut().unwrap().config.stalls.enabled = true;
    tick(&world, 0);
    let (x, y) = (world.spawn_x + 400, world.spawn_y + 400);
    with_bot(&world, 1, |r| {
        (r.x, r.y) = free_place(&world, 53, (x, y), 1);
        r.stats.move_state = MoveState::Stand;
    });
    world.simbot.lock().unwrap().as_mut().unwrap().snapshot.bots[0].state = jx_simbot::ActivityKind::Training;
    let seen = watch(&world, 1, 30);
    println!("MOTION stall end {:?}", seen[0].last());
    let found = faults(&seen[0]);
    println!("MOTION stall {found:?}");
    assert_eq!((found.slides, found.on_the_spot), (0, 0));
    assert!(found.steps > 10, "it walks there");
    assert_eq!(seen[0].last().unwrap().state, MoveState::Sit);
    let _ = fs::remove_dir_all(&dir);
}
