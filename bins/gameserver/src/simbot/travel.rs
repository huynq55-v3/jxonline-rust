//! Travel of simbots between maps (#661), only with the ways that a player has: walk into an exit,
//! pay a Xa Phu, or use Thần Hành Phù.
//!
//! The ways come from the original data: exit scripts, `StationPrice.txt` and the tables in the
//! script of the talisman. Each decision of a bot gives one player command. After each way the
//! bot compares its real map with the expected one.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use jx_data::DataRoot;
use jx_simbot::TrainMapBand;

use crate::combat::scene_dist;
use crate::item::ITEM_GENRE_MAGIC;
use crate::listen::{ActiveDialog, Role, World};
use crate::lua_vm::travel_tables;

use super::bot_card::{THAN_HANH_PHU_DETAIL, THAN_HANH_PHU_PARTICULAR};
use super::client::TALK_REACH;
use super::walk::{WalkStep, Walker};

/// (map, x, y) in scene units.
pub type Place = (i32, i32, i32);

/// A bot does not try a failed way again for 1 hour.
const BROKEN_TICKS: u64 = 18 * 3600;
/// Pause after `no route`.
const NO_ROUTE_TICKS: u64 = 18 * 60;
/// The bot is at its target when it is this near.
const ARRIVED_REACH: f64 = 64.0;
/// Route searches of all bots in one tick.
const SEARCHES_PER_TICK: u32 = 4;
/// Time for one menu, in the unit of the route cost (seconds).
const MENU_SECONDS: f64 = 3.0;
const TALISMAN_SCRIPT: &str = r"\script\item\ib\shenxingfu.lua";

/// One choice in a menu: the Lua callback, and the start of the label where callbacks are equal.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pick {
    call: String,
    label: String,
}

impl Pick {
    fn call(call: impl Into<String>) -> Self {
        Self { call: call.into(), label: String::new() }
    }

    fn matches(&self, label: &str, callback: &str) -> bool {
        // `#gopos_step3( 1,2)` -> `gopos_step3(1,2)`
        let full: String = callback.trim_start_matches('#').split_whitespace().collect();
        let name = full.split('(').next().unwrap_or("");
        (full == self.call || name == self.call) && label.trim().starts_with(&self.label)
    }
}

#[derive(Clone, Debug)]
enum Way {
    /// Walk into one of these cells (scene units).
    Exit { cells: Vec<(i32, i32)> },
    /// Talk to a Xa Phu and pay `price` lượng.
    Driver { npc: u32, x: i32, y: i32, price: i32, menu: Vec<Pick> },
    /// Use Thần Hành Phù, from any map.
    Talisman { min_level: i32, menu: Vec<Pick> },
}

#[derive(Clone, Debug)]
struct Edge {
    /// `None`: from any map.
    from: Option<i32>,
    to: i32,
    arrive: (i32, i32),
    way: Way,
}

/// Who travels: what the choice of the route depends on.
struct Traveller {
    at: Place,
    level: i32,
    cash: i32,
    talisman: bool,
    /// Scene units per second.
    speed: f64,
}

impl Traveller {
    fn of(role: &Role) -> Self {
        Self {
            at: (role.world, role.x, role.y),
            level: role.stats.level,
            cash: role.stats.cash,
            talisman: talisman_of(role).is_some(),
            speed: f64::from(role.stats.run_speed.max(1) * 18),
        }
    }
}

#[derive(Default)]
struct Graph {
    edges: Vec<Edge>,
    by_map: HashMap<i32, Vec<usize>>,
}

/// Lua text without line comments.
pub fn code_of(text: &str) -> String {
    text.lines().map(|l| l.split("--").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

/// The only `NewWorld(map, x, y)` target of an exit script. A script with more targets depends on
/// something that the graph cannot know.
fn exit_target(code: &str) -> Option<Place> {
    let mut found: Option<Place> = None;
    for part in code.split("NewWorld").skip(1) {
        let inner = part.trim_start().strip_prefix('(')?.split(')').next()?;
        let n: Vec<i32> = inner.split(',').map(|v| v.trim().parse().ok()).collect::<Option<_>>()?;
        let &[map, x, y] = n.as_slice() else { return None };
        let place = (map, x * 32, y * 32);
        if found.is_some_and(|f| f != place) {
            return None;
        }
        found = Some(place);
    }
    found
}

/// Rows `{a, b, "c"}` of the Lua table `name`: (number of the group `[n]` or 0, 1-based index, fields).
fn table_rows(code: &str, name: &str) -> Vec<(i32, usize, Vec<String>)> {
    let mut rows = Vec::new();
    let Some(open) = code.find(name).and_then(|at| code[at..].find('{').map(|o| at + o)) else {
        return rows;
    };
    let (mut depth, mut group, mut index) = (0, 0, 0);
    let mut text = String::new();
    for c in code[open..].chars() {
        match c {
            '{' => {
                if let Some(n) = text.split('[').nth(1).and_then(|t| t.split(']').next()?.trim().parse().ok()) {
                    (group, index) = (n, 0);
                }
                depth += 1;
                text.clear();
            }
            '}' => {
                depth -= 1;
                let fields: Vec<String> =
                    text.split(',').map(|f| f.trim().trim_matches('"').to_string()).filter(|f| !f.is_empty()).collect();
                if fields.len() >= 3 {
                    index += 1;
                    rows.push((group, index, fields));
                }
                text.clear();
                if depth == 0 {
                    break;
                }
            }
            _ => text.push(c),
        }
    }
    rows
}

fn cur_station(code: &str) -> Option<i32> {
    let rest = code.split("CurStation").nth(1)?.trim_start().strip_prefix('=')?.trim_start();
    rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

pub fn is_open(world: &World, map: i32, x: i32, y: i32) -> bool {
    let ((rx, ry), cell) = jx_data::locate(x, y);
    world.obstacles.get(&(map, rx, ry)).is_some_and(|g| !jx_data::is_blocked(g, cell))
}

/// Groups of cells that touch: one exit script can have several doors on a map.
fn doors(cells: &[(i32, i32)]) -> Vec<Vec<(i32, i32)>> {
    let mut left: HashSet<(i32, i32)> = cells.iter().copied().collect();
    let mut sorted = cells.to_vec();
    sorted.sort_unstable();
    let mut out = Vec::new();
    for start in sorted {
        if !left.remove(&start) {
            continue;
        }
        let mut door = vec![start];
        let mut next = 0;
        while next < door.len() {
            let (gx, gy) = door[next];
            next += 1;
            for dx in -2..=2 {
                for dy in -2..=2 {
                    if left.remove(&(gx + dx, gy + dy)) {
                        door.push((gx + dx, gy + dy));
                    }
                }
            }
        }
        out.push(door);
    }
    out
}

impl Graph {
    fn build(world: &World) -> Self {
        let mut graph = Self::default();
        let drivers: Vec<(u32, i32, i32, i32, String)> = {
            let npcs = world.npcs.lock().expect("npcs");
            npcs.iter()
                .filter(|n| n.kind == 3 && !n.script.is_empty())
                .map(|n| (n.id, n.world, n.x, n.y, n.script.clone()))
                .collect()
        };
        let root = world.root.lock().expect("root");
        graph.add_exits(world, &root);
        graph.add_drivers(&root, &drivers);
        graph.add_talisman(world, &root);
        let maps: HashSet<i32> = world.obstacles.keys().map(|k| k.0).collect();
        graph.edges.retain(|e| maps.contains(&e.to) && e.from != Some(e.to));
        for (i, e) in graph.edges.iter().enumerate() {
            if let Some(from) = e.from {
                graph.by_map.entry(from).or_default().push(i);
            }
        }
        graph
    }

    fn add_exits(&mut self, world: &World, root: &DataRoot) {
        let mut cells: HashMap<(i32, u32), Vec<(i32, i32)>> = HashMap::new();
        for (&(map, gx, gy), &trap) in &world.traps {
            cells.entry((map, trap)).or_default().push((gx, gy));
        }
        let mut targets: HashMap<u32, Option<Place>> = HashMap::new();
        let mut exits: Vec<_> = cells.into_iter().collect();
        exits.sort_unstable();
        for ((map, trap), cells) in exits {
            let target = *targets.entry(trap).or_insert_with(|| {
                let text = root.read_text(world.trap_scripts.get(&trap)?).ok()?;
                exit_target(&code_of(&text))
            });
            let Some((to, x, y)) = target else { continue };
            for door in doors(&cells) {
                // The server also accepts a cell next to a blocked exit cell.
                let mut open: Vec<(i32, i32)> = Vec::new();
                for (gx, gy) in door {
                    let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (gx + dx, gy + dy)));
                    let own = std::iter::once((gx, gy));
                    let center = |(gx, gy): (i32, i32)| (gx * 32 + 16, gy * 32 + 16);
                    open.extend(own.chain(around).map(center).find(|&(x, y)| is_open(world, map, x, y)));
                }
                if !open.is_empty() {
                    self.edges.push(Edge { from: Some(map), to, arrive: (x, y), way: Way::Exit { cells: open } });
                }
            }
        }
    }

    fn add_drivers(&mut self, root: &DataRoot, npcs: &[(u32, i32, i32, i32, String)]) {
        let mut stations: HashMap<&str, Option<i32>> = HashMap::new();
        for (id, map, x, y, script) in npcs {
            let station = *stations.entry(script.as_str()).or_insert_with(|| {
                let code = code_of(&root.read_text(script).ok()?);
                // Only a Xa Phu: the boatmen use `WharfFun` of the same script.
                if code.contains("StationCommon") { cur_station(&code) } else { None }
            });
            let Some(station) = station else { continue };
            for stop in travel_tables::station_stops(root, station) {
                let menu = vec![Pick::call("StationFun"), Pick { call: "SelStation".into(), label: format!("{}[", stop.name) }];
                self.edges.push(Edge {
                    from: Some(*map),
                    to: stop.map,
                    arrive: (stop.x, stop.y),
                    way: Way::Driver { npc: *id, x: *x, y: *y, price: stop.price, menu },
                });
            }
        }
    }

    fn add_talisman(&mut self, world: &World, root: &DataRoot) {
        let Ok(text) = root.read_text(TALISMAN_SCRIPT) else { return };
        let code = code_of(&text);
        let mut add = |to: i32, arrive: (i32, i32), min_level: i32, calls: Vec<String>| {
            let menu = std::iter::once("gototown".to_string()).chain(calls).map(Pick::call).collect();
            self.edges.push(Edge { from: None, to, arrive, way: Way::Talisman { min_level, menu } });
        };
        // The talisman refuses a player below level 5.
        for (group, i, f) in table_rows(&code, "tab_RevivePos") {
            let (Ok(point), Ok(map)) = (f[1].parse::<i32>(), f[2].parse::<i32>()) else { continue };
            let Some(&at) = world.revive_positions.get(&(map, point)) else { continue };
            // Groups 1-7 are towns, one menu deeper than villages and sects.
            let mut calls = if group <= 7 { vec!["gopos_step2town".to_string()] } else { Vec::new() };
            calls.extend([format!("gopos_step2({group})"), format!("gopos_step3({group},{i})")]);
            add(map, at, 5, calls);
        }
        for (level, _, f) in table_rows(&code, "MAPTRAIN") {
            let (Ok(map), Ok(x), Ok(y)) = (f[0].parse::<i32>(), f[1].parse::<i32>(), f[2].parse::<i32>()) else { continue };
            let calls =
                vec!["MapsTrain".into(), format!("GotoMapTrainLevel({level})"), format!("GoToNewWorld({map},{x},{y})")];
            add(map, (x * 32, y * 32), level.max(5), calls);
        }
    }

    /// Cheapest way from the traveller to `target`: seconds plus the price in lượng.
    fn route(&self, who: &Traveller, target: Place, usable: impl Fn(usize) -> bool) -> Option<VecDeque<usize>> {
        self.nearest(who, &[target], usable).map(|(_, route)| route).filter(|r| !r.is_empty())
    }

    /// The target with the cheapest way, and the way: empty when it is on the same map.
    fn nearest(&self, who: &Traveller, targets: &[Place], usable: impl Fn(usize) -> bool) -> Option<(usize, VecDeque<usize>)> {
        // Nearest target to a place: its number and the seconds to it.
        let end_of = |map: i32, x: i32, y: i32| {
            let here = targets.iter().enumerate().filter(|(_, t)| t.0 == map);
            here.map(|(n, t)| (scene_dist(x, y, t.1, t.2) / who.speed, n)).min_by(|a, b| a.0.total_cmp(&b.0))
        };
        // Seconds to the start of the way and through it, and its price.
        let cost = |edge: &Edge, x: i32, y: i32| -> (f64, i32) {
            match &edge.way {
                Way::Exit { cells } => {
                    let near = cells.iter().map(|c| scene_dist(x, y, c.0, c.1)).fold(f64::MAX, f64::min);
                    (near / who.speed, 0)
                }
                Way::Driver { x: nx, y: ny, price, .. } => {
                    (scene_dist(x, y, *nx, *ny) / who.speed + MENU_SECONDS, *price)
                }
                Way::Talisman { .. } => (MENU_SECONDS, 0),
            }
        };
        // Best known (cost, silver spent, way before) at the end of each way.
        let mut best: HashMap<usize, (f64, i32, Option<usize>)> = HashMap::new();
        let mut open: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
        let mut done: HashSet<usize> = HashSet::new();
        // Cost, target, last way.
        let mut goal: Option<(f64, usize, Option<usize>)> = end_of(who.at.0, who.at.1, who.at.2).map(|(s, n)| (s, n, None));
        let relax = |i: usize, at: (i32, i32), before: (f64, i32, Option<usize>), open: &mut BinaryHeap<_>, best: &mut HashMap<_, _>| {
            if !usable(i) {
                return;
            }
            let (seconds, price) = cost(&self.edges[i], at.0, at.1);
            let spent = before.1 + price;
            let total = before.0 + seconds + f64::from(price);
            if spent <= who.cash && best.get(&i).is_none_or(|b: &(f64, i32, Option<usize>)| total < b.0) {
                best.insert(i, (total, spent, before.2));
                open.push(Reverse(((total * 1000.0) as u64, i)));
            }
        };
        let from_map = |map: i32| self.by_map.get(&map).into_iter().flatten().copied();
        for i in from_map(who.at.0) {
            relax(i, (who.at.1, who.at.2), (0.0, 0, None), &mut open, &mut best);
        }
        if who.talisman {
            for (i, e) in self.edges.iter().enumerate() {
                if matches!(e.way, Way::Talisman { min_level, .. } if min_level <= who.level) {
                    relax(i, (who.at.1, who.at.2), (0.0, 0, None), &mut open, &mut best);
                }
            }
        }
        while let Some(Reverse((_, i))) = open.pop() {
            if !done.insert(i) {
                continue;
            }
            let (total, spent, _) = best[&i];
            if goal.is_some_and(|(g, ..)| g <= total) {
                break;
            }
            let e = &self.edges[i];
            if let Some((rest, n)) = end_of(e.to, e.arrive.0, e.arrive.1) {
                if goal.is_none_or(|(g, ..)| total + rest < g) {
                    goal = Some((total + rest, n, Some(i)));
                }
                continue;
            }
            for next in from_map(e.to) {
                relax(next, e.arrive, (total, spent, Some(i)), &mut open, &mut best);
            }
        }
        let (_, target, mut at) = goal?;
        let mut route = VecDeque::new();
        while let Some(i) = at {
            route.push_front(i);
            at = best[&i].2;
        }
        Some((target, route))
    }
}

/// What the bot does now for its trip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TravelStep {
    /// Send this player command.
    Cmd(String),
    /// Nothing at this decision, for example because the path search still runs.
    Wait,
    Arrived,
    /// No way that the bot can use now.
    NoRoute,
}

struct Trip {
    target: Place,
    route: VecDeque<usize>,
    /// Map where the first way of `route` starts.
    from: i32,
    /// Menu commands for this way.
    menu_cmds: usize,
    retry_at: u64,
}

/// Trips of all bots. It belongs to `SimbotHost`.
#[derive(Default)]
pub struct Travel {
    graph: Option<Graph>,
    /// The `train_maps` that `bands` was made from.
    checked: Vec<TrainMapBand>,
    bands: Vec<TrainMapBand>,
    trips: HashMap<u32, Trip>,
    broken: HashMap<(u32, usize), u64>,
    searches: (u64, u32),
}

impl Travel {
    /// Build the graph once, and check `train_maps` when it changed. Do not hold a `World` lock.
    pub fn prepare(&mut self, world: &World, train_maps: &[TrainMapBand]) {
        if self.graph.is_some() && self.checked == train_maps {
            return;
        }
        let graph = self.graph.get_or_insert_with(|| Graph::build(world));
        self.checked = train_maps.to_vec();
        self.bands.clear();
        for (i, band) in train_maps.iter().enumerate() {
            match check_band(world, graph, band) {
                Ok(()) => self.bands.push(band.clone()),
                Err(why) => eprintln!(
                    "simbot: train_maps[{i}] (cấp {}-{}, map {}, {}, {}): {why}; bỏ qua mục này",
                    band.min_level, band.max_level, band.world, band.x, band.y
                ),
            }
        }
    }

    /// The entries of `train_maps` that a bot can reach.
    pub fn bands(&self) -> &[TrainMapBand] {
        &self.bands
    }

    /// The place of `places` that the character reaches first.
    pub fn nearest(&self, role: &Role, bot: u32, places: &[Place]) -> Option<usize> {
        let usable = |i: usize| !self.broken.contains_key(&(bot, i));
        self.graph.as_ref()?.nearest(&Traveller::of(role), places, usable).map(|(n, _)| n)
    }

    pub fn stop(&mut self, bot: u32) {
        self.trips.remove(&bot);
    }

    pub fn is_travelling(&self, bot: u32) -> bool {
        self.trips.contains_key(&bot)
    }

    /// Next step of `bot` to `target`. `reach` is how far it runs until the next decision.
    pub fn step(&mut self, world: &World, walker: &mut Walker, bot: u32, role: &Role, reach: i32, target: Place, now: u64) -> TravelStep {
        if self.trips.get(&bot).is_none_or(|t| t.target != target) {
            let trip = Trip { target, route: VecDeque::new(), from: role.world, menu_cmds: 0, retry_at: 0 };
            self.trips.insert(bot, trip);
        }
        let Some(graph) = &self.graph else { return TravelStep::NoRoute };
        let trip = self.trips.get_mut(&bot).expect("just added");
        if role.stats.is_dead() {
            return TravelStep::Wait;
        }

        // The map changed: is it the expected one?
        if role.world != trip.from {
            if let Some(way) = trip.route.pop_front() {
                if graph.edges[way].to != role.world {
                    self.broken.insert((bot, way), now + BROKEN_TICKS);
                    trip.route.clear();
                }
            }
            trip.from = role.world;
            trip.menu_cmds = 0;
        }

        if role.world == target.0 {
            if role.dialog.is_some() {
                return TravelStep::Cmd("dialog_close".into());
            }
            if scene_dist(role.x, role.y, target.1, target.2) > ARRIVED_REACH {
                match walker.step(world, bot, (role.world, role.x, role.y), (target.1, target.2), reach) {
                    WalkStep::Move { x, y } => return TravelStep::Cmd(format!("move {x} {y} run")),
                    WalkStep::Searching => return TravelStep::Wait,
                    WalkStep::Arrived | WalkStep::PathNotFound => {}
                }
            }
            self.trips.remove(&bot);
            return TravelStep::Arrived;
        }

        if trip.route.is_empty() {
            if now < trip.retry_at {
                return TravelStep::NoRoute;
            }
            if self.searches.0 != now {
                self.searches = (now, 0);
            }
            if self.searches.1 >= SEARCHES_PER_TICK {
                return TravelStep::Wait;
            }
            self.searches.1 += 1;
            self.broken.retain(|_, until| *until > now);
            let who = Traveller::of(role);
            match graph.route(&who, target, |i| !self.broken.contains_key(&(bot, i))) {
                Some(route) => trip.route = route,
                None => {
                    trip.retry_at = now + NO_ROUTE_TICKS;
                    return TravelStep::NoRoute;
                }
            }
            trip.menu_cmds = 0;
        }

        let way = trip.route[0];
        let at = (role.world, role.x, role.y);
        let next = match &graph.edges[way].way {
            Way::Exit { cells } => {
                let goal = *cells.iter().min_by_key(|c| scene_dist(role.x, role.y, c.0, c.1) as i64).expect("not empty");
                if role.dialog.is_some() {
                    Some(TravelStep::Cmd("dialog_close".into()))
                } else {
                    // `Arrived` and still on this map: the exit did not work.
                    walk(walker.step(world, bot, at, goal, reach))
                }
            }
            Way::Driver { npc, x, y, menu, .. } => {
                if role.dialog.is_none() && scene_dist(role.x, role.y, *x, *y) > TALK_REACH {
                    walk(walker.step(world, bot, at, (*x, *y), reach))
                } else {
                    menu_step(role, menu, &mut trip.menu_cmds, || Some(format!("talk {npc}")))
                }
            }
            Way::Talisman { menu, .. } => {
                menu_step(role, menu, &mut trip.menu_cmds, || talisman_of(role).map(|uid| format!("useitem {uid}")))
            }
        };
        next.unwrap_or_else(|| {
            self.broken.insert((bot, way), now + BROKEN_TICKS);
            trip.route.clear();
            if role.dialog.is_some() { TravelStep::Cmd("dialog_close".into()) } else { TravelStep::Wait }
        })
    }
}

/// `None`: the bot cannot come nearer.
fn walk(step: WalkStep) -> Option<TravelStep> {
    match step {
        WalkStep::Move { x, y } => Some(TravelStep::Cmd(format!("move {x} {y} run"))),
        WalkStep::Searching => Some(TravelStep::Wait),
        WalkStep::Arrived | WalkStep::PathNotFound => None,
    }
}

/// One command in the menus of a Xa Phu or a talisman. `None`: the menu does not lead there.
fn menu_step(role: &Role, menu: &[Pick], sent: &mut usize, open: impl FnOnce() -> Option<String>) -> Option<TravelStep> {
    *sent += 1;
    if *sent > menu.len() + 3 {
        return None;
    }
    match &role.dialog {
        None => open().map(TravelStep::Cmd),
        Some(ActiveDialog::Talk { .. }) => Some(TravelStep::Cmd("choose 0".into())),
        // The deepest menu that is open.
        Some(ActiveDialog::Select { options, .. }) => menu
            .iter()
            .rev()
            .find_map(|pick| options.iter().position(|(label, callback)| pick.matches(label, callback)))
            .map(|i| TravelStep::Cmd(format!("choose {i}"))),
        Some(_) => None,
    }
}

fn talisman_of(role: &Role) -> Option<u32> {
    role.stats
        .bag
        .iter()
        .find(|i| i.genre == ITEM_GENRE_MAGIC && i.detail == THAN_HANH_PHU_DETAIL && i.particular == THAN_HANH_PHU_PARTICULAR)
        .map(|i| i.uid)
}

/// The point of `band` in scene units. The file has the coordinates of `NewWorld` in the scripts.
pub fn band_place(band: &TrainMapBand) -> Place {
    (band.world, band.x * 32, band.y * 32)
}

fn check_band(world: &World, graph: &Graph, band: &TrainMapBand) -> Result<(), String> {
    let (map, x, y) = band_place(band);
    if !world.obstacles.keys().any(|k| k.0 == map) {
        return Err("map này chưa có dữ liệu".into());
    }
    if !is_open(world, map, x, y) {
        return Err("điểm này không đứng được".into());
    }
    if map == world.spawn_world {
        return Ok(());
    }
    let who = Traveller {
        at: (world.spawn_world, world.spawn_x, world.spawn_y),
        level: i32::from(band.min_level),
        cash: i32::MAX / 2,
        talisman: true,
        speed: 180.0,
    };
    graph.route(&who, (map, x, y), |_| true).map(|_| ()).ok_or_else(|| "không có đường tới map này".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_scripts_with_one_fixed_target_are_ways() {
        let one = "function main(sel)\n SetFightState(1)\n NewWorld(53, 1788, 3404) -- NewWorld(1,2,3)\nend;";
        assert_eq!(exit_target(&code_of(one)), Some((53, 1788 * 32, 3404 * 32)));
        assert_eq!(exit_target("NewWorld(53,1,2) NewWorld(53,1,2)"), Some((53, 32, 64)));
        assert_eq!(exit_target("NewWorld(53,1,2) NewWorld(54,1,2)"), None);
        assert_eq!(exit_target("NewWorld(w, x, y)"), None);
        assert_eq!(exit_target("SetPos(1, 2)"), None);
    }

    #[test]
    fn lua_tables_and_menu_choices_are_read() {
        let lua = "T = {\n [1] = { --\"x\"\n {\"A đông\", 6, 11},{\"A tây\", 7, 11}\n },\n [20] =\n {\n {19, 3102, 3963, \"K\"},\n },\n}\nU={ {1,2,3} }";
        let rows = table_rows(&code_of(lua), "T = ");
        let short: Vec<(i32, usize, &str)> = rows.iter().map(|(g, i, f)| (*g, *i, f[0].as_str())).collect();
        assert_eq!(short, [(1, 1, "A đông"), (1, 2, "A tây"), (20, 1, "19")]);

        assert!(Pick::call("gopos_step3(1,2)").matches("Thành Đô", "#gopos_step3( 1,2)"));
        assert!(!Pick::call("gopos_step3(1,2)").matches("Thành Đô", "#gopos_step3( 1,3)"));
        let stop = Pick { call: "SelStation".into(), label: "Đại Lý[".into() };
        assert!(stop.matches("Đại Lý[50 lượng]", "SelStation"));
        assert!(!stop.matches("Đại Lý phủ[50 lượng]", "SelStation"));
        assert_eq!(cur_station("\nCurStation = 10;\n"), Some(10));
    }
}
