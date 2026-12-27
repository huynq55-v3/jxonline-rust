//! What a simbot does next (#663). Each decision gives at most one player command, and the next
//! decision looks at the result. All bots use the same rules on all maps: a map without players
//! only gets fewer decisions, never made-up results.

use std::collections::{HashMap, HashSet};

use jx_simbot::{ActivityKind, ArchetypeConfig, BotProfile, SimbotConfig, TrainMapBand};

use crate::combat::{scene_dist, NpcInstance};
use crate::item::{GroundItem, ITEM_GENRE_MEDICINE};
use crate::listen::{Role, World};
use crate::player::{is_trap_skill, CharacterStats, MoveState, PlayerTables, SkillRelation, SkillTarget};

use super::client::{stand_line, ServerLine};
use super::client::TALK_REACH;
use super::quest::Quests;
use super::shop::{self, Counter, Errand, Shops, Want};
use super::travel::{band_place, is_open, Travel, TravelStep};
use super::walk::{run_to, WalkStep, Walker};
use super::{gear, spread_spawn_pos};

const SECOND: u64 = 18;
/// `WalkSpeed` of `BaseValue.ini`, as in the client.
const WALK_SPEED: i32 = 5;
/// A bot leaves a target that it cannot reach or hurt alone for 30 seconds.
const NO_WAY_TICKS: u64 = 30 * SECOND;
/// Time without damage before the bot leaves a monster.
const NO_HARM_TICKS: u64 = 15 * SECOND;
/// The list of monsters of each map is renewed after this time. Monsters do not change their map.
const HERD_TICKS: u64 = 2 * SECOND;
/// Another bot does not choose the same monster in this time.
const CLAIM_TICKS: u64 = 10 * SECOND;
/// Bare-handed or plain weapon attack.
const PLAIN_ATTACK: u16 = 53;
const DROP_REACH: f64 = 260.0;
const PICKUP_REACH: f64 = 140.0;
const DANGER_REACH: f64 = 360.0;
/// A dead bot waits this long before it goes to town, like a player who looks at the screen.
const DEAD_TICKS: u64 = 8 * SECOND;
/// Pause in town after that.
const TOWN_REST_TICKS: u64 = 10 * SECOND;
/// Time between two looks at medicine, bag and gear.
const SHOP_LOOK_TICKS: u64 = 5 * SECOND;
const SHOP_AGAIN_TICKS: u64 = 5 * 60 * SECOND;
/// A shop that did not open for a bot.
const SHUT_TICKS: u64 = 3600 * SECOND;
/// From here on a bot in town goes back to its training place on the same map.
const FAR_FROM_BAND: f64 = 1500.0;

/// The answer of a bot to "what now?".
#[derive(Debug, PartialEq, Eq)]
pub enum Act {
    Cmd(String),
    /// Busy, but nothing to send.
    Wait,
    /// Nothing to do here: ask the next rule.
    Pass,
}

/// What all bots share in one tick.
pub struct Scene<'a> {
    pub world: &'a World,
    pub now: u64,
    pub cfg: &'a SimbotConfig,
    /// Training areas that can be reached.
    pub bands: &'a [TrainMapBand],
    /// Account -> team, for all people in a team.
    pub teams: &'a HashMap<String, u32>,
    pub npcs: &'a [NpcInstance],
    pub ground: &'a [GroundItem],
}

/// The bot that decides now.
pub struct Me<'a> {
    pub rank: usize,
    pub key: &'a str,
    pub bot: &'a mut BotProfile,
    pub role: &'a Role,
    /// Ticks until its next decision.
    pub pace: u64,
}

impl Me<'_> {
    fn at(&self) -> (i32, i32, i32) {
        (self.role.world, self.role.x, self.role.y)
    }

    /// How far the bot runs until its next decision, at its real speed.
    fn reach(&self, now: u64) -> i32 {
        let slow = self.role.status.curse_walk_speed_p(now);
        let stats = &self.role.stats;
        // The server lets a tired fighter only walk.
        let speed = if stats.fight_state != 0 && stats.stamina <= 0 { WALK_SPEED } else { stats.run_speed };
        (speed * (100 + slow).clamp(10, 300) / 100).max(1) * self.pace as i32
    }

    fn archetype<'c>(&self, cfg: &'c SimbotConfig) -> Option<&'c ArchetypeConfig> {
        cfg.archetypes.iter().find(|a| a.id == self.bot.archetype)
    }

    /// True once in `seconds`.
    fn every(&self, now: u64, seconds: u64) -> bool {
        (now + u64::from(self.bot.bot_id)) % (seconds * SECOND) < self.pace
    }
}

/// Something on the map that a bot walks to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Npc(u32),
    Drop(u32),
}

/// The monster that a bot fights.
#[derive(Clone, Copy)]
struct Prey {
    /// Place in the list of the server.
    index: usize,
    id: u32,
    hp: i32,
    /// Last tick when it lost life, or when the bot chose it.
    hurt_at: u64,
}

/// The attack that a bot uses now.
#[derive(Clone, Copy)]
struct Attack {
    skill: u16,
    range: f64,
    /// Kind (mana, stamina, life) and amount. The server runs a script to find it.
    cost: (u8, i32),
}

/// Short-term memory of one bot.
#[derive(Default)]
struct Mind {
    prey: Option<Prey>,
    attack: Option<Attack>,
    /// Look for a better attack at this tick.
    attack_until: u64,
    next_drink: u64,
    /// Sitting until life and mana are back.
    resting: bool,
    /// `gear_key` of the last look in the bag.
    gear_seen: u64,
    errand: Option<Errand>,
    /// Next look at medicine, bag and gear.
    next_errand: u64,
    dead_since: Option<u64>,
    /// Map where it is at its training place. A town trip sets it to 0.
    settled: i32,
    pause_until: u64,
    /// Where it walks for fun.
    stroll_to: Option<(i32, i32)>,
    /// The last thing that it earned while it trains, when, and how often it was stuck since then.
    gain: Option<((i32, i32), u64, u8)>,
}

/// Living places of the monsters: map -> places in the list of the server.
#[derive(Default)]
struct Herd {
    by_map: HashMap<i32, Vec<usize>>,
    until: u64,
    /// Monster -> the bot that goes to it, and until when.
    claims: HashMap<u32, (u32, u64)>,
}

fn is_alive(n: &NpcInstance) -> bool {
    n.kind == 0 && n.hp > 0 && !n.state.is_dead()
}

impl Herd {
    fn refresh(&mut self, npcs: &[NpcInstance], now: u64) {
        if now < self.until {
            return;
        }
        self.until = now + HERD_TICKS;
        self.claims.retain(|_, (_, until)| *until > now);
        self.by_map.values_mut().for_each(Vec::clear);
        for (i, n) in npcs.iter().enumerate().filter(|(_, n)| n.kind == 0) {
            self.by_map.entry(n.world).or_default().push(i);
        }
    }

    fn on_map<'n>(&self, map: i32, npcs: &'n [NpcInstance]) -> impl Iterator<Item = (usize, &'n NpcInstance)> + use<'_, 'n> {
        let list = self.by_map.get(&map).into_iter().flatten();
        list.filter_map(move |&i| Some((i, npcs.get(i)?))).filter(move |(_, n)| n.world == map && is_alive(n))
    }
}

/// Walking, travel and memory of all bots.
#[derive(Default)]
pub struct Life {
    pub quests: Quests,
    pub walker: Walker,
    pub travel: Travel,
    minds: HashMap<u32, Mind>,
    herd: Herd,
    /// Targets that a bot could not walk to or hurt, and the tick until which it leaves them.
    no_way: HashMap<(u32, Target), u64>,
    shops: Option<Shops>,
    /// (bot, store) -> until when the bot does not go there.
    shut: HashMap<(u32, usize), u64>,
}

fn part(now: i32, max: i32) -> i64 {
    if max > 0 { i64::from(now) * 100 / i64::from(max) } else { 100 }
}

/// A medicine of the bag that gives life (`detail` 0) or mana (1). Kind 2 gives both.
fn medicine(role: &Role, detail: u16) -> Option<u32> {
    role.stats.bag.iter().find(|i| i.genre == ITEM_GENRE_MEDICINE && (i.detail == detail || i.detail == 2)).map(|i| i.uid)
}

impl Life {
    pub fn prepare(&mut self, world: &World, train_maps: &[TrainMapBand]) {
        self.travel.prepare(world, train_maps);
        self.shops.get_or_insert_with(|| Shops::build(world));
        self.quests.prepare(world);
    }

    pub fn start_tick(&mut self, scene: &Scene) {
        self.no_way.retain(|_, until| *until > scene.now);
        self.shut.retain(|_, until| *until > scene.now);
        self.herd.refresh(scene.npcs, scene.now);
    }

    #[cfg(test)]
    pub fn prey_of(&self, bot: u32) -> Option<u32> {
        self.minds.get(&bot)?.prey.map(|p| p.id)
    }

    /// What the bots do now, for the load test.
    #[cfg(test)]
    pub fn describe(&self) -> String {
        let count = |f: &dyn Fn(&Mind) -> bool| self.minds.values().filter(|m| f(m)).count();
        let skills: std::collections::BTreeMap<u16, usize> =
            self.minds.values().filter_map(|m| m.attack).fold(Default::default(), |mut all, a| {
                *all.entry(a.skill).or_default() += 1;
                all
            });
        format!(
            "resting={} with_prey={} no_way={} skills={skills:?}",
            count(&|m| m.resting),
            count(&|m| m.prey.is_some()),
            self.no_way.len()
        )
    }

    pub fn forget(&mut self, bot: u32) {
        self.minds.remove(&bot);
        self.quests.forget(bot);
        self.travel.stop(bot);
    }

    /// The server refused `cmd`.
    pub fn refused(&mut self, bot: u32, cmd: &str, failure: &str, now: u64) {
        self.walker.refused(bot, cmd, failure);
        let mut words = cmd.split_whitespace();
        self.quests.refused(bot, words.clone().next().unwrap_or(""), failure);
        let (verb, id) = (words.next(), words.next().and_then(|v| v.parse::<u32>().ok()));
        match (verb, id) {
            // For example a full bag.
            (Some("pickup"), Some(id)) => {
                self.no_way.insert((bot, Target::Drop(id)), now + NO_WAY_TICKS);
            }
            (Some("attack" | "cast" | "aura"), _) => {
                if let Some(mind) = self.minds.get_mut(&bot) {
                    mind.attack_until = 0;
                }
            }
            _ => {}
        }
    }

    pub fn heard(&mut self, _bot: u32, _lines: &[ServerLine]) {}

    /// The next command of a bot.
    pub fn decide(&mut self, scene: &Scene, me: &mut Me) -> Act {
        match self.next_act(scene, me) {
            // Like the client of a player: tell that the run is over. Without it, the others see the
            // bot run on the spot, and it loses stamina.
            Act::Wait => stand_line(me.role).map_or(Act::Wait, Act::Cmd),
            act => act,
        }
    }

    fn next_act(&mut self, scene: &Scene, me: &mut Me) -> Act {
        if me.role.stats.is_dead() {
            return self.wake_up(scene, me);
        }
        if me.bot.state == ActivityKind::Trading {
            return Act::Wait;
        }
        let rules = [
            Self::keep_stall,
            Self::pause,
            Self::drink,
            Self::quest,
            Self::watch_training,
            Self::go_shopping,
            Self::close_menus,
            Self::rest,
            Self::improve,
            Self::travel_to_training,
            Self::pick_up,
            Self::hunt,
            Self::stroll,
        ];
        for rule in rules {
            let act = rule(self, scene, me);
            if act != Act::Pass {
                return act;
            }
        }
        Act::Wait
    }

    /// One third of the bots sit as vendors in the first town.
    fn keep_stall(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let w = scene.world;
        if !scene.cfg.stalls.enabled || me.rank % 3 != 0 || me.role.world != w.spawn_world {
            if me.bot.state != ActivityKind::Training {
                me.bot.state = ActivityKind::Training;
            }
            return Act::Pass;
        }
        if me.bot.state == ActivityKind::Stall {
            return Act::Wait;
        }
        let place = spread_spawn_pos(w.spawn_x, w.spawn_y, me.rank);
        match self.walker.step(w, me.bot.bot_id, me.at(), place, me.reach(scene.now)) {
            WalkStep::Move { x, y, dir } => return Act::Cmd(run_to(x, y, dir)),
            WalkStep::Searching => return Act::Wait,
            WalkStep::Arrived | WalkStep::PathNotFound => {}
        }
        me.bot.state = ActivityKind::Stall;
        let (_, x, y) = me.at();
        Act::Cmd(format!("move {x} {y} sit"))
    }

    /// Dead: wait a little, then go to town as a player does.
    fn wake_up(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let id = me.bot.bot_id;
        let mind = self.minds.entry(id).or_default();
        let since = *mind.dead_since.get_or_insert(scene.now);
        (mind.prey, mind.errand, mind.resting, mind.settled) = (None, None, false, 0);
        self.travel.stop(id);
        if scene.now < since + DEAD_TICKS {
            return Act::Wait;
        }
        Act::Cmd("revive".into())
    }

    /// Rest in town after a death.
    fn pause(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let mind = self.minds.entry(me.bot.bot_id).or_default();
        if mind.dead_since.take().is_some() {
            mind.pause_until = scene.now + TOWN_REST_TICKS;
            // Then look for medicine.
            mind.next_errand = 0;
        }
        if scene.now >= mind.pause_until {
            return Act::Pass;
        }
        let (_, x, y) = me.at();
        if me.role.stats.move_state == MoveState::Sit { Act::Wait } else { Act::Cmd(format!("move {x} {y} sit")) }
    }

    /// Go to a shop when medicine, bag or gear needs it: sell, repair, buy, and close the shop.
    pub fn go_shopping(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let id = me.bot.bot_id;
        let mind = self.minds.entry(id).or_default();
        if mind.errand.is_none() {
            if scene.now < mind.next_errand {
                return Act::Pass;
            }
            mind.next_errand = scene.now + SHOP_LOOK_TICKS;
            let shops = self.shops.as_ref().expect("prepared");
            if !shop::needs_shop(shops, scene.world, me.role, uses_mana(scene, me)) {
                return Act::Pass;
            }
            let mut errand = Errand::new(Want::Supplies);
            // In danger without medicine: the fastest way to town.
            let s = &me.role.stats;
            errand.portal = s.fight_state != 0 && part(s.life, s.life_max) < 55 && shop::stock(me.role, 0) == 0;
            mind.errand = Some(errand);
        }
        match self.errand_step(scene, me) {
            Ok(act) => act,
            Err(_) => Act::Pass,
        }
    }

    /// Start a trip to a shop for a quest.
    pub fn start_errand(&mut self, bot: u32, want: Want) {
        let mind = self.minds.entry(bot).or_default();
        mind.errand = Some(Errand::new(want));
    }

    /// One step of the errand. `Err`: the errand is over, `true` when it was done.
    fn errand_step(&mut self, scene: &Scene, me: &mut Me) -> Result<Act, bool> {
        let id = me.bot.bot_id;
        let mind = self.minds.entry(id).or_default();
        let Some(mut errand) = mind.errand.take() else { return Err(false) };
        mind.next_errand = scene.now + SHOP_AGAIN_TICKS;
        (mind.prey, mind.resting, mind.settled) = (None, false, 0);
        if std::mem::take(&mut errand.portal) {
            if let Some(uid) = shop::town_portal(me.role) {
                mind.errand = Some(errand);
                return Ok(Act::Cmd(format!("useitem {uid}")));
            }
        }
        let shops = self.shops.as_ref().expect("prepared");
        // A shop that refuses the bot is followed by the next one.
        for _ in 0..3 {
            let store = match errand.store {
                Some(i) => i,
                None => {
                    let mut open = shops.for_want(scene.world, &errand.want);
                    open.retain(|&i| !self.shut.contains_key(&(id, i)));
                    let places: Vec<_> = open.iter().map(|&i| shops.stores[i].place).collect();
                    let Some(n) = self.travel.nearest(me.role, id, &places) else { return Err(false) };
                    errand.next_store(Some(open[n]));
                    self.travel.stop(id);
                    open[n]
                }
            };
            let place = shops.stores[store].place;
            if me.role.world != place.0 || scene_dist(me.role.x, me.role.y, place.1, place.2) > TALK_REACH {
                let reach = me.reach(scene.now);
                let act = match self.travel.step(scene.world, &mut self.walker, id, me.role, reach, place, scene.now) {
                    TravelStep::Cmd(cmd) => Some(Act::Cmd(cmd)),
                    TravelStep::Wait => Some(Act::Wait),
                    TravelStep::Arrived | TravelStep::NoRoute => None,
                };
                if let Some(act) = act {
                    self.minds.entry(id).or_default().errand = Some(errand);
                    return Ok(act);
                }
            } else {
                self.travel.stop(id);
                match errand.at_counter(scene.world, &shops.stores[store], me.role, uses_mana(scene, me)) {
                    Counter::Cmd(cmd) => {
                        self.minds.entry(id).or_default().errand = Some(errand);
                        return Ok(Act::Cmd(cmd));
                    }
                    Counter::Done => return Err(true),
                    Counter::Refused => {}
                }
            }
            self.shut.insert((id, store), scene.now + SHUT_TICKS);
            errand.next_store(None);
        }
        Err(false)
    }

    /// A menu that no rule needs stops the bot.
    fn close_menus(&mut self, _: &Scene, me: &mut Me) -> Act {
        let r = me.role;
        if r.open_shop_at.is_some() || r.open_ktc {
            Act::Cmd("shop_close".into())
        } else if r.dialog.is_some() && !self.travel.is_travelling(me.bot.bot_id) {
            Act::Cmd("dialog_close".into())
        } else {
            Act::Pass
        }
    }

    fn drink(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let mind = self.minds.entry(me.bot.bot_id).or_default();
        let s = &me.role.stats;
        if scene.now < mind.next_drink {
            return Act::Pass;
        }
        let life = (part(s.life, s.life_max) < 55).then(|| medicine(me.role, 0)).flatten();
        let mana = || (part(s.mana, s.mana_max) < 25).then(|| medicine(me.role, 1)).flatten();
        let Some(uid) = life.or_else(mana) else { return Act::Pass };
        // A medicine works for some seconds.
        mind.next_drink = scene.now + 3 * SECOND;
        Act::Cmd(format!("useitem {uid}"))
    }

    /// Run from monsters with low life, then sit until it is back.
    fn rest(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let s = &me.role.stats;
        let (life, mana) = (part(s.life, s.life_max), part(s.mana, s.mana_max));
        let mind = self.minds.entry(me.bot.bot_id).or_default();
        let uses_mana = mind.attack.is_some_and(|a| a.skill != PLAIN_ATTACK);
        if life < 35 || (uses_mana && mana < 10) {
            mind.resting = true;
        } else if life >= 85 && (!uses_mana || mana >= 60) {
            mind.resting = false;
        }
        if !mind.resting {
            return Act::Pass;
        }
        let (map, x, y) = me.at();
        let near = self
            .herd
            .on_map(map, scene.npcs)
            .map(|(_, n)| (scene_dist(x, y, n.x, n.y), n.x, n.y))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, nx, ny)) = near.filter(|n| n.0 < DANGER_REACH) {
            if let Some((tx, ty)) = away_from(scene.world, map, (x, y), (nx, ny), f64::from(me.reach(scene.now))) {
                return Act::Cmd(format!("move {tx} {ty} run"));
            }
            // No way out: fight.
            return Act::Pass;
        }
        // Time to look in the bag.
        let act = self.improve(scene, me);
        if act != Act::Pass {
            return act;
        }
        if me.role.stats.move_state == MoveState::Sit { Act::Wait } else { Act::Cmd(format!("move {x} {y} sit")) }
    }

    /// Spend the points of a new level, and wear better items.
    fn improve(&mut self, scene: &Scene, me: &mut Me) -> Act {
        if !me.every(scene.now, 1) {
            return Act::Pass;
        }
        let s = &me.role.stats;
        let tables = &scene.world.player_tables;
        let mind = self.minds.entry(me.bot.bot_id).or_default();
        let skill = mind.attack.map_or(PLAIN_ATTACK, |a| a.skill);
        if s.attr_points > 0 {
            return Act::Cmd(format!("addstat {} {}", stat_to_raise(s, tables, skill), s.attr_points.min(5)));
        }
        if s.skill_points > 0 {
            if let Some(id) = skill_to_raise(s, tables, me.archetype(scene.cfg)) {
                return Act::Cmd(format!("addskill {id}"));
            }
        }
        let gear = gear::gear_key(s, skill);
        if mind.gear_seen != gear {
            mind.gear_seen = gear;
            if let Some((uid, slot)) = gear::better_item(s, skill, tables) {
                return Act::Cmd(format!("equip {uid} {slot}"));
            }
        }
        Act::Pass
    }

    fn travel_to_training(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let id = me.bot.bot_id;
        let quest = self.quests.hunt_at(id);
        let band = || jx_simbot::select_train_map(me.role.stats.level.max(1) as u16, scene.bands).map(band_place);
        let trip = quest.or_else(band).filter(|(map, x, y)| {
            // After a visit to the town part of the same map too.
            let in_town = me.role.stats.fight_state == 0 && scene_dist(me.role.x, me.role.y, *x, *y) > FAR_FROM_BAND;
            let settled = self.minds.get(&id).is_some_and(|m| m.settled == me.role.world);
            *map != me.role.world || (in_town && !settled) || self.travel.is_travelling(id)
        });
        let Some((map, x, y)) = trip else {
            self.minds.entry(id).or_default().settled = me.role.world;
            return Act::Pass;
        };
        // Each bot has its own place in the area.
        let (x, y) = if quest.is_some() { (x, y) } else { spread_spawn_pos(x, y, id as usize) };
        let act = self.go_to(scene, me, (map, x, y));
        if act == Act::Pass && quest.is_some() && me.role.world != map {
            self.quests.no_way(id);
            return Act::Wait;
        }
        act
    }

    pub fn shops(&self) -> &Shops {
        self.shops.as_ref().expect("prepared")
    }

    /// Sitting to get life back, or on the way to a shop.
    pub fn is_busy(&self, bot: u32) -> bool {
        self.minds.get(&bot).is_some_and(|m| m.resting || m.errand.is_some())
    }

    /// The bot left its training place.
    pub fn unsettle(&mut self, bot: u32) {
        let mind = self.minds.entry(bot).or_default();
        (mind.settled, mind.prey) = (0, None);
    }

    /// A place on `map` with monsters that fit the level of the bot.
    pub fn hunting_ground(&self, scene: &Scene, me: &Me, map: i32) -> Option<(i32, i32, i32)> {
        let level = me.role.stats.level;
        let mix = |id: u32| (id ^ me.bot.bot_id).wrapping_mul(2_654_435_761);
        self.herd
            .on_map(map, scene.npcs)
            .filter(|(_, n)| n.elite < 2 && i32::from(n.level) <= level + 10)
            .min_by_key(|(_, n)| ((i32::from(n.level) - level).abs() / 5, mix(n.id)))
            .map(|(_, n)| (map, n.x, n.y))
    }

    /// `Some(n)`: for the `n`-th time in a row `mark` did not change for `limit` ticks.
    pub fn no_gain(&mut self, bot: u32, mark: (i32, i32), busy: bool, now: u64, limit: u64) -> Option<u8> {
        let gain = &mut self.minds.entry(bot).or_default().gain;
        if busy || gain.is_none_or(|g| g.0 != mark) {
            *gain = Some((mark, now, 0));
            return None;
        }
        let (_, since, times) = gain.as_mut().expect("checked above");
        if now <= *since + limit {
            return None;
        }
        (*since, *times) = (now, *times + 1);
        Some(*times)
    }

    /// One step of a trip, also to another map. `Pass`: the bot is there, or there is no route.
    pub fn go_to(&mut self, scene: &Scene, me: &Me, target: (i32, i32, i32)) -> Act {
        let reach = me.reach(scene.now);
        match self.travel.step(scene.world, &mut self.walker, me.bot.bot_id, me.role, reach, target, scene.now) {
            TravelStep::Cmd(cmd) => Act::Cmd(cmd),
            TravelStep::Wait => Act::Wait,
            TravelStep::Arrived | TravelStep::NoRoute => Act::Pass,
        }
    }

    /// One step to a target on this map. A target without a path is left alone for some time.
    fn walk_to(&mut self, scene: &Scene, me: &Me, target: Target, place: (i32, i32)) -> Act {
        match self.walker.step(scene.world, me.bot.bot_id, me.at(), place, me.reach(scene.now)) {
            WalkStep::Move { x, y, dir } => Act::Cmd(run_to(x, y, dir)),
            WalkStep::Searching => Act::Wait,
            WalkStep::Arrived | WalkStep::PathNotFound => {
                self.no_way.insert((me.bot.bot_id, target), scene.now + NO_WAY_TICKS);
                Act::Wait
            }
        }
    }

    fn pick_up(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let (map, x, y) = me.at();
        let near = scene
            .ground
            .iter()
            .filter(|g| g.world == map && !self.no_way.contains_key(&(me.bot.bot_id, Target::Drop(g.id))))
            .filter(|g| g.owner.as_deref().is_none_or(|o| o == me.key) || scene.now >= g.belong_until)
            .map(|g| (f64::from(g.x - x).hypot(f64::from(g.y - y)), g))
            .filter(|(dist, _)| *dist <= DROP_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            None => Act::Pass,
            Some((dist, g)) if dist <= PICKUP_REACH => Act::Cmd(format!("pickup {}", g.id)),
            Some((_, g)) => self.walk_to(scene, me, Target::Drop(g.id), (g.x, g.y)),
        }
    }

    /// Fight the monster of the last decision, or choose the best near one.
    fn hunt(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let id = me.bot.bot_id;
        let mind = self.minds.entry(id).or_default();
        let prey = mind.prey.take().filter(|p| {
            let same = scene.npcs.get(p.index).filter(|n| n.id == p.id && n.world == me.role.world);
            same.is_some_and(|n| is_alive(n) && may_attack(scene, me, n)) && !self.no_way.contains_key(&(id, Target::Npc(p.id)))
        });
        let Some(mut prey) = prey.or_else(|| self.choose_prey(scene, me)) else { return Act::Pass };
        let foe = &scene.npcs[prey.index];
        if foe.hp < prey.hp {
            prey.hurt_at = scene.now;
        }
        prey.hp = foe.hp;
        if scene.now > prey.hurt_at + NO_HARM_TICKS && near_enough(me, foe, 200.0) {
            self.no_way.insert((id, Target::Npc(prey.id)), scene.now + NO_WAY_TICKS);
            return Act::Wait;
        }
        self.herd.claims.insert(prey.id, (id, scene.now + CLAIM_TICKS));

        let mind = self.minds.entry(id).or_default();
        mind.prey = Some(prey);
        if mind.attack.is_none() || scene.now >= mind.attack_until {
            mind.attack = Some(best_attack(scene.world, &me.role.stats, me.archetype(scene.cfg)));
            mind.attack_until = scene.now + 10 * SECOND;
        }
        let mut attack = mind.attack.expect("just set");
        if !me.role.stats.can_pay_skill_cost(attack.cost.0, attack.cost.1) {
            attack = plain_attack(scene.world);
        }
        if !near_enough(me, foe, attack.range) {
            return self.walk_to(scene, me, Target::Npc(prey.id), (foe.x, foe.y));
        }
        if me.role.check_skill_cadence(attack.skill, scene.now).is_err() {
            return Act::Wait;
        }
        Act::Cmd(format!("attack {} {}", prey.id, attack.skill))
    }

    fn choose_prey(&self, scene: &Scene, me: &Me) -> Option<Prey> {
        let id = me.bot.bot_id;
        let (map, x, y) = me.at();
        let score = |n: &NpcInstance| {
            // A stronger monster is as good as a normal one that is farther away.
            let above = (i32::from(n.level) - me.role.stats.level - 5).max(0);
            scene_dist(x, y, n.x, n.y) * (1.0 + 0.2 * f64::from(above))
        };
        self.herd
            .on_map(map, scene.npcs)
            // Alone, a player leaves Hoàng Kim bosses.
            .filter(|(_, n)| n.elite < 2 && may_attack(scene, me, n))
            .filter(|(_, n)| self.herd.claims.get(&n.id).is_none_or(|c| c.0 == id || c.1 <= scene.now))
            .map(|(i, n)| (score(n), i, n))
            .filter(|(_, _, n)| !self.no_way.contains_key(&(id, Target::Npc(n.id))))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, index, n)| Prey { index, id: n.id, hp: n.hp, hurt_at: scene.now })
    }

    /// Walk around in the first town when there is nothing to hunt.
    fn stroll(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let w = scene.world;
        let far = scene_dist(me.role.x, me.role.y, w.spawn_x, w.spawn_y) > 500.0;
        let mind = self.minds.entry(me.bot.bot_id).or_default();
        if me.role.world != w.spawn_world || far {
            mind.stroll_to = None;
            return Act::Pass;
        }
        if me.every(scene.now, 3) {
            let (ax, ay) = spread_spawn_pos(w.spawn_x, w.spawn_y, me.bot.bot_id.saturating_sub(1) as usize);
            let turn = (scene.now / (3 * SECOND) + u64::from(me.bot.bot_id)) % 8;
            let angle = turn as f64 * std::f64::consts::FRAC_PI_4;
            let x = (me.role.x + (60.0 * angle.cos()) as i32).clamp(ax - 96, ax + 96);
            let y = (me.role.y + (60.0 * angle.sin()) as i32).clamp(ay - 96, ay + 96);
            mind.stroll_to = is_open(w, me.role.world, x, y).then_some((x, y));
        }
        let Some(place) = mind.stroll_to else { return Act::Pass };
        match self.walker.step(w, me.bot.bot_id, me.at(), place, WALK_SPEED * me.pace as i32) {
            WalkStep::Move { x, y, dir } => Act::Cmd(format!("move {x} {y} walk {dir}")),
            WalkStep::Searching => Act::Wait,
            WalkStep::Arrived | WalkStep::PathNotFound => {
                mind.stroll_to = None;
                Act::Pass
            }
        }
    }
}

/// A monster that fights somebody else belongs to them, unless they are in the team of the bot.
fn may_attack(scene: &Scene, me: &Me, foe: &NpcInstance) -> bool {
    let Some(owner) = foe.aggro.as_deref().filter(|o| *o != me.key) else { return true };
    let team = me.role.team_id;
    let mate = team != 0 && scene.teams.get(owner) == Some(&team);
    mate || (scene.cfg.allow_ks_in_pk && me.role.stats.pk_mode != 0)
}

fn uses_mana(scene: &Scene, me: &Me) -> bool {
    main_skill(&me.role.stats, &scene.world.player_tables, me.archetype(scene.cfg), |_| true).is_some()
}

fn near_enough(me: &Me, foe: &NpcInstance, range: f64) -> bool {
    scene_dist(me.role.x, me.role.y, foe.x, foe.y) <= range
}

/// A free place `step` away from `foe`, straight back or to a side.
pub fn away_from(world: &World, map: i32, me: (i32, i32), foe: (i32, i32), step: f64) -> Option<(i32, i32)> {
    let back = f64::from(me.1 - foe.1).atan2(f64::from(me.0 - foe.0));
    [0.0, 0.8, -0.8, 1.6, -1.6].into_iter().map(|turn: f64| back + turn).find_map(|a| {
        let at = |d: f64| (me.0 + (d * a.cos()).round() as i32, me.1 + (d * a.sin()).round() as i32);
        let free = [0.5, 1.0].iter().all(|p| {
            let (x, y) = at(step * p);
            is_open(world, map, x, y)
        });
        free.then(|| at(step))
    })
}

fn attack_with(world: &World, skill: u16, level: i32) -> Attack {
    let root = world.root.lock().expect("root");
    let range = world.player_tables.skill_range_at_level(&root, skill, level);
    let cost = match world.player_tables.skill_def(skill) {
        Some(def) if !CharacterStats::is_basic_attack(skill) => def.skill_cost_at_level(&root, level),
        _ => (0, 0),
    };
    // The target moves, so stay a little nearer than the limit.
    Attack { skill, range: (f64::from(range) * 0.85).clamp(60.0, 480.0), cost }
}

fn plain_attack(world: &World) -> Attack {
    attack_with(world, PLAIN_ATTACK, 1)
}

/// The attribute that is most behind: strength and body for a fighter with weapons, body and
/// energy for the others. The names are those of `addstat`.
pub fn stat_to_raise(s: &CharacterStats, tables: &PlayerTables, skill: u16) -> &'static str {
    let physical = tables.skill_def(skill).is_none_or(|d| d.is_physical || d.is_melee);
    let weights = if physical { [4, 2, 4, 0] } else { [2, 1, 5, 2] };
    let have = [("str", s.strength), ("dex", s.dexterity), ("vit", s.vitality), ("eng", s.energy)];
    let behind = have.iter().zip(weights).filter(|(_, w)| *w > 0).min_by_key(|((_, v), w)| v * 100 / w);
    behind.map_or("vit", |((kind, _), _)| kind)
}

/// Can `attack <npc> <skill>` hurt a monster with this skill, with the right weapon?
fn is_attack_skill(tables: &PlayerTables, skill: u16) -> bool {
    let foe = SkillTarget::Entity { is_player: false, is_dialoger: false, relation: SkillRelation::Enemy };
    skill != 210
        && !is_trap_skill(skill)
        && tables.skill_def(skill).is_some_and(|d| {
            d.skill_style != 3 && !d.is_curse() && !d.is_buff_or_heal() && d.target_enemy && d.check_target(foe).is_ok()
        })
}

/// The best attack skill that the bot knows, also when it needs another weapon.
pub fn main_skill(stats: &CharacterStats, tables: &PlayerTables, arch: Option<&ArchetypeConfig>, ready: impl Fn(u16) -> bool) -> Option<u16> {
    let ready = |id: u16| stats.have_magic(id) > 0 && is_attack_skill(tables, id) && ready(id);
    let wanted = arch.into_iter().flat_map(|a| a.skill_priority.iter().copied()).find(|&id| ready(id));
    wanted.or_else(|| {
        let own = stats.skills.iter().map(|k| k.id).filter(|&id| ready(id));
        own.max_by_key(|&id| (tables.skill_limits(id).0, stats.have_magic(id)))
    })
}

/// The first usable skill of the archetype, else the usable skill with the highest need of level.
fn best_attack(world: &World, stats: &CharacterStats, arch: Option<&ArchetypeConfig>) -> Attack {
    let tables = &world.player_tables;
    let usable = |id: u16| {
        let def = tables.skill_def(id);
        def.is_some_and(|d| d.check_horse(stats.horse).is_ok() && d.check_weapon(stats.equipped_weapon_code()).is_ok())
    };
    match main_skill(stats, tables, arch, usable) {
        Some(id) => attack_with(world, id, stats.effective_skill_level(id, tables)),
        None => plain_attack(world),
    }
}

/// Where the next skill point goes: the skills of the archetype in their order, then the attack
/// skills and at last the others, those of a high level first.
pub fn skill_to_raise(stats: &CharacterStats, tables: &PlayerTables, arch: Option<&ArchetypeConfig>) -> Option<u16> {
    // The same limits as the command `addskill`.
    let can_rise = |id: u16| {
        let level = stats.have_magic(id);
        let (need, max) = tables.skill_limits(id);
        let known = level >= 0 && !CharacterStats::is_basic_attack(id);
        known && tables.skill_def(id).is_some_and(|d| !d.is_exp_skill) && level < max.min(20) && level < stats.level - need + 1
    };
    let wanted = arch.into_iter().flat_map(|a| a.skill_priority.iter().copied()).find(|&id| can_rise(id));
    wanted.or_else(|| {
        let own: HashSet<u16> = stats.skills.iter().map(|k| k.id).filter(|&id| can_rise(id)).collect();
        own.into_iter().max_by_key(|&id| {
            let attacks = tables.skill_def(id).is_some_and(|d| d.target_enemy && d.skill_style != 3 && !d.is_curse());
            (attacks, tables.skill_limits(id).0, std::cmp::Reverse(id))
        })
    })
}
