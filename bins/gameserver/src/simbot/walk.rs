//! Walking of simbots on one map (#660): the A* of the client (`jx-nav`) on the obstacle grid of
//! the server, one `move` command at a time and at the run speed of the bot.
//!
//! Searches run on one worker thread. [`Walker::step`] never waits for it.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use jx_nav::{ObstacleMap, LONG_PATH_BUDGET, LONG_PATH_DIST, LONG_PATH_H_WEIGHT_X10, SHORT_PATH_BUDGET};
use jx_nav::glam::Vec2;

use crate::listen::{dir8_from_delta, World};

/// Refused steps before the walk is given up.
const MAX_REFUSED: u8 = 3;
/// A goal that moves less than this keeps the path to its old place.
const GOAL_DRIFT: f32 = 64.0;
/// A goal that moves less than this is the same target: the bot runs on while it searches again.
const CHASE_DRIFT: f32 = 256.0;

/// What the bot does now to reach its goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkStep {
    /// Send [`run_to`], and tell a failure with [`Walker::refused`]. `dir` is where the way leads,
    /// not the direction of this short step, so the character does not turn to and fro.
    Move { x: i32, y: i32, dir: u8 },
    /// The path is not known yet. Ask again at the next decision.
    Searching,
    /// The bot is at the goal, or at the nearest place where it can stand.
    Arrived,
    /// `path_not_found`: no way to the goal, or [`MAX_REFUSED`] steps were refused.
    PathNotFound,
}

/// The command of a [`WalkStep::Move`].
pub fn run_to(x: i32, y: i32, dir: u8) -> String {
    format!("move {x} {y} run {dir}")
}

struct Job {
    bot: u32,
    map: i32,
    grid: Arc<ObstacleMap>,
    start: Vec2,
    goal: Vec2,
}

struct Found {
    bot: u32,
    map: i32,
    goal: Vec2,
    path: Option<Vec<Vec2>>,
}

#[derive(Default)]
struct Walk {
    map: i32,
    goal: Vec2,
    path: VecDeque<Vec2>,
    /// Goal for which `path` was made.
    path_goal: Vec2,
    /// `path` is new: the bot may be past its first points.
    is_new: bool,
    /// Target of the last step. When the bot is elsewhere, the path is not valid: search again.
    sent_to: Option<(i32, i32)>,
    /// A search of this bot is with the worker. There is never a second one.
    searching: bool,
    no_path: bool,
    refused: u8,
}

/// Paths of all bots. It belongs to `SimbotHost`.
#[derive(Default)]
pub struct Walker {
    /// Started at the first search, so a server without bots has no extra thread.
    worker: Option<(Sender<Job>, Receiver<Found>)>,
    /// Obstacle grid of each map that a bot walked on.
    grids: HashMap<i32, Arc<ObstacleMap>>,
    walks: HashMap<u32, Walk>,
}

fn search(job: &Job) -> Option<Vec<Vec2>> {
    // Limits of a click in the client.
    let (budget, weight) = if job.start.distance(job.goal) > LONG_PATH_DIST {
        (LONG_PATH_BUDGET, LONG_PATH_H_WEIGHT_X10)
    } else {
        (SHORT_PATH_BUDGET, 10)
    };
    job.grid.find_path_with_options(job.start, job.goal, None, budget, weight, true)
}

fn start_worker() -> (Sender<Job>, Receiver<Found>) {
    let (jobs, todo) = channel::<Job>();
    let (done, found) = channel();
    std::thread::Builder::new()
        .name("simbot-path".into())
        // Ends when the `Walker` is dropped.
        .spawn(move || {
            for job in todo {
                let path = search(&job);
                if done.send(Found { bot: job.bot, map: job.map, goal: job.goal, path }).is_err() {
                    break;
                }
            }
        })
        .expect("start simbot-path thread");
    (jobs, found)
}

fn point(x: i32, y: i32) -> Vec2 {
    Vec2::new(x as f32, y as f32)
}

/// The whole-number place next to `p` where the server lets a player stand.
fn whole(grid: &ObstacleMap, p: Vec2) -> (i32, i32) {
    let (x, y) = (p.x.round() as i32, p.y.round() as i32);
    let (fx, fy) = (p.x.floor() as i32, p.y.floor() as i32);
    [(x, y), (fx, fy), (fx + 1, fy), (fx, fy + 1), (fx + 1, fy + 1)]
        .into_iter()
        .find(|&(x, y)| grid.is_walkable_point(point(x, y), None))
        .unwrap_or((x, y))
}

impl Walker {
    fn grid(&mut self, world: &World, map: i32) -> Arc<ObstacleMap> {
        let grid = self.grids.entry(map).or_insert_with(|| {
            let mut grid = ObstacleMap::default();
            for ((id, rx, ry), cells) in &world.obstacles {
                if *id == map {
                    grid.regions.insert((*rx, *ry), cells.clone());
                }
            }
            Arc::new(grid)
        });
        Arc::clone(grid)
    }

    /// Wait for the searches that run now. A test plays faster than the clock.
    #[cfg(test)]
    pub fn settle(&mut self) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while self.walks.values().any(|w| w.searching) && std::time::Instant::now() < end {
            self.take_results();
            std::thread::sleep(std::time::Duration::from_micros(50));
        }
    }

    fn take_results(&mut self) {
        let Some((_, found)) = &self.worker else {
            return;
        };
        for f in found.try_iter() {
            let Some(walk) = self.walks.get_mut(&f.bot) else {
                continue;
            };
            walk.searching = false;
            // The bot has another goal now: the next step asks again.
            if walk.map != f.map || walk.goal.distance(f.goal) > GOAL_DRIFT {
                continue;
            }
            walk.no_path = f.path.is_none();
            walk.path = f.path.unwrap_or_default().into();
            walk.path_goal = f.goal;
            walk.is_new = true;
        }
    }

    /// Next step of `bot` from `at` (map, x, y) to `goal`. `reach` is how far it runs until the
    /// next decision.
    pub fn step(&mut self, world: &World, bot: u32, at: (i32, i32, i32), goal: (i32, i32), reach: i32) -> WalkStep {
        self.take_results();
        let (map, x, y) = at;
        let grid = self.grid(world, map);
        let (here, goal) = (point(x, y), point(goal.0, goal.1));
        let walk = self.walks.entry(bot).or_default();
        let drift = walk.goal.distance(goal);
        if walk.map != map || drift > CHASE_DRIFT {
            *walk = Walk { map, goal, searching: walk.searching, ..Walk::default() };
        } else if drift > GOAL_DRIFT {
            (walk.goal, walk.no_path, walk.refused) = (goal, false, 0);
        }
        if walk.no_path || walk.refused >= MAX_REFUSED {
            *walk = Walk { map, goal, searching: walk.searching, ..Walk::default() };
            return WalkStep::PathNotFound;
        }
        if walk.sent_to.take().is_some_and(|p| p != (x, y)) {
            walk.path.clear();
        }
        if here.distance(goal) < 1.0 {
            walk.path.clear();
            return WalkStep::Arrived;
        }
        let had_path = !walk.path.is_empty();
        if std::mem::take(&mut walk.is_new) {
            while walk.path.len() > 1 && grid.scene_line_clear(here, walk.path[1], None) {
                walk.path.pop_front();
            }
        }
        while walk.path.front().is_some_and(|p| p.distance(here) < 1.0) {
            walk.path.pop_front();
        }
        let is_old = !walk.path.is_empty() && walk.path_goal.distance(goal) > GOAL_DRIFT;
        if walk.path.is_empty() || is_old {
            if had_path && !is_old && walk.path_goal.distance(goal) <= GOAL_DRIFT {
                return WalkStep::Arrived;
            }
            if grid.scene_line_clear(here, goal, None) {
                walk.path = [goal].into();
                walk.path_goal = goal;
            } else {
                if !walk.searching {
                    walk.searching = true;
                    let job = Job { bot, map, grid: Arc::clone(&grid), start: here, goal };
                    let (jobs, _) = self.worker.get_or_insert_with(start_worker);
                    jobs.send(job).expect("simbot-path thread runs");
                }
                if !is_old {
                    return WalkStep::Searching;
                }
            }
        }
        // Run round the corners at full speed. The place after a corner is what a player reports too.
        let mut from = here;
        let mut left = reach.max(1) as f32;
        while walk.path.len() > 1 && from.distance(walk.path[0]) <= left {
            let corner = walk.path.pop_front().expect("not empty");
            left -= from.distance(corner);
            from = corner;
        }
        let next = walk.path[0];
        let dist = from.distance(next);
        let (x, y) = if dist <= left {
            (next.x as i32, next.y as i32)
        } else {
            whole(&grid, from + (next - from) * (left / dist))
        };
        walk.sent_to = Some((x, y));
        let way = if dist < 1.0 { next - here } else { next - from };
        WalkStep::Move { x, y, dir: dir8_from_delta(way.x, way.y * 0.5) }
    }

    /// The server refused the command `cmd` of `bot` with `failure`, the text after `fail`.
    pub fn refused(&mut self, bot: u32, cmd: &str, failure: &str) {
        let Some(walk) = self.walks.get_mut(&bot) else {
            return;
        };
        // The bot also moves for other reasons, for example to flee.
        let is_step = walk.sent_to.is_some_and(|(x, y)| cmd.starts_with(&format!("move {x} {y} run")));
        // Other failures, for example `stunned`, do not say that the way is wrong.
        if is_step && (failure.starts_with("blocked") || failure.starts_with("speed_hack")) {
            walk.refused += 1;
            walk.path.clear();
        }
    }
}
