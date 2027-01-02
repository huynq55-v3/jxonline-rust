//! Quests of the simbots (#664): when a bot starts one, how it sees that it is stuck, and what it
//! does then. The steps of each quest are in their own files, and the Lua scripts of the game
//! decide everything about conditions and rewards.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use jx_simbot::{ActiveQuest, Event, EventKind, Reason};

use crate::combat::scene_dist;
use crate::listen::{ActiveDialog, Role, World};

use super::client::TALK_REACH;
use super::da_tau::{self, DaTau};
use super::life::{Act, Life, Me, Scene};
use super::shop::{free_cells, stock, Shops, Want};
use super::travel::Place;
use super::{event_of, unix_now};

const MINUTE: u64 = 60 * 18;
const DAY: u64 = 86_400;
/// Failed searches for a way before the bot gives up.
const MAX_NO_WAY: u8 = 3;
/// Seconds between two looks for a new quest.
const LOOK_SECONDS: u64 = 5;
/// `wait_until` of a bot that got stuck again and again: it is offline until then.
pub const OFFLINE: &str = "offline";
/// First step of each quest: the script did not give it yet.
pub const ASK: &str = "ask";
/// The script gave the quest.
pub const DO: &str = "do";

/// The name of a quest for players.
pub fn title(id: &str) -> &str {
    match id {
        da_tau::ID => "Dã Tẩu",
        other => other,
    }
}

/// An NPC with a talk script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Talker {
    pub id: u32,
    pub place: Place,
}

/// What a quest wants to do now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Cmd(String),
    /// Talk to the nearest of these NPCs.
    Visit(Vec<Talker>),
    /// Train and pick up, on this map or at the usual place.
    Hunt(Option<i32>),
    /// Travel to a map coordinate.
    GoTo(Place),
    /// Hunt only monsters with these scripts.
    HuntNamed(i32, Vec<String>),
    Buy(Want),
    /// Sell things to get free cells in the bag.
    Sell,
    /// The script gave the quest.
    Started,
    Done,
    /// The script took the quest back, because the bot asked for it.
    Cancelled(Reason, String),
    /// Leave the quest alone until tomorrow.
    Tomorrow(Reason, String),
    Stuck(Reason, String),
}

/// Memory of a running quest. It is not saved: the variables of the character tell where it is.
#[derive(Default)]
pub struct Run {
    npc: Option<Talker>,
    /// What the last progress looked like, and when.
    seen: u64,
    seen_at: u64,
    /// Smallest distance to the goal.
    nearest: f64,
    no_way: u8,
    /// Where the bot trains for this quest.
    pub hunt_at: Option<Place>,
    pub hunt_scripts: Vec<String>,
    /// The bot takes the quest back for this reason.
    pub cancel: Option<(Reason, String)>,
    pub cancel_seen: Option<(i32, i32)>,
    /// Answers without the expected branch.
    pub refused: u8,
    pub buys: u8,
    pub sells: u8,
    /// The goods for this quest, after the search in the shops: number and price.
    pub goods: Option<Option<(usize, i32)>>,
    /// The server could not run the script.
    failure: Option<(Reason, String)>,
}

/// What a quest reads for its next step.
pub struct Ctx<'a> {
    pub scene: &'a Scene<'a>,
    pub role: &'a Role,
    pub bot: u32,
    pub shops: &'a Shops,
    pub now_unix: u64,
}

impl Ctx<'_> {
    pub fn task(&self, id: i32) -> i32 {
        self.role.stats.tasks.get(&id).copied().unwrap_or(0)
    }

    /// A number for a random choice, other for each bot and second.
    pub fn dice(&self) -> usize {
        let mut h = DefaultHasher::new();
        (self.bot, self.scene.now / 18).hash(&mut h);
        h.finish() as usize
    }
}

/// All quests, and the bots that do one.
#[derive(Default)]
pub struct Quests {
    da_tau: Option<DaTau>,
    sect: Option<jx_simbot::sect::Plan>,
    kunlun: Option<jx_simbot::sect::Plan>,
    runs: HashMap<u32, Run>,
    /// Number of bots with a quest at the start of this tick.
    active: usize,
    /// For the event log and the world channel.
    pub news: Vec<Event>,
}

impl Quests {
    pub fn prepare(&mut self, world: &World) {
        self.da_tau.get_or_insert_with(|| DaTau::load(world));
        self.kunlun.get_or_insert_with(|| jx_simbot::sect::kunlun().expect("invalid built-in Côn Lôn route"));
        self.sect.get_or_insert_with(|| jx_simbot::sect::tianwang().expect("invalid built-in Thiên Vương route"));
    }

    pub fn start_tick(&mut self, active: usize) {
        self.active = active;
    }

    pub fn forget(&mut self, bot: u32) {
        self.runs.remove(&bot);
    }

    pub fn hunt_scripts(&self, bot: u32) -> &[String] {
        self.runs.get(&bot).map_or(&[], |r| r.hunt_scripts.as_slice())
    }

    pub fn hunt_at(&self, bot: u32) -> Option<Place> {
        self.runs.get(&bot)?.hunt_at
    }

    pub fn no_way(&mut self, bot: u32) {
        if let Some(run) = self.runs.get_mut(&bot) {
            run.no_way = run.no_way.saturating_add(1);
        }
    }

    /// The server refused a command of a bot with a quest.
    pub fn refused(&mut self, bot: u32, verb: &str, failure: &str) {
        let Some(run) = self.runs.get_mut(&bot) else { return };
        if !matches!(verb, "talk" | "choose" | "dlg_give" | "useobj") {
            return;
        }
        let reason = match failure.split_whitespace().next().unwrap_or("") {
            "lua" => Reason::ScriptError,
            "no_npc" | "not_talker" => Reason::NpcNotFound,
            _ => return,
        };
        run.failure = Some((reason, failure.to_string()));
    }

    /// Does the server have this quest?
    pub fn exists(&self, id: &str) -> bool {
        (id == da_tau::ID && self.da_tau.is_some())
            || (id == "tianwang_10_40" && self.sect.is_some())
            || (id == "kunlun_10_40" && self.kunlun.is_some())
    }
}

/// May the bot start `id` by itself?
fn may_start(scene: &Scene, me: &Me, id: &str, active: usize, now_unix: u64) -> bool {
    let (cfg, quests, s) = (&scene.cfg.quests, &me.bot.quests, &me.role.stats);
    let waits = quests.wait_until.get(id).is_some_and(|t| now_unix < *t);
    if !cfg.enabled || waits || active >= cfg.max_concurrent {
        return false;
    }
    let done = quests.today.get(id).copied().unwrap_or(0);
    let d = &cfg.da_tau;
    id == da_tau::ID && d.enabled && s.level >= i32::from(d.min_level) && s.cash >= d.min_cash && done < d.daily_max
}

fn next_day(now_unix: u64) -> u64 {
    (now_unix / DAY + 1) * DAY
}

impl Life {
    /// Log something about a quest, and maybe tell it on the world channel.
    fn quest_news(&mut self, scene: &Scene, me: &Me, kind: EventKind, reason: Option<Reason>, detail: &str) {
        self.quests.news.push(event_of(me.bot, scene.now, kind, reason, detail.to_string()));
    }

    /// The bot has no quest from now on.
    fn end_quest(&mut self, me: &mut Me) {
        let id = me.bot.bot_id;
        me.bot.quests.active = None;
        self.quests.forget(id);
        self.travel.stop(id);
        self.unsettle(id);
    }

    /// Start, continue or end a quest.
    pub fn quest(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let id = me.bot.bot_id;
        if me.role.team_id != 0 || self.is_busy(id) {
            return Act::Pass;
        }
        let now_unix = unix_now();
        if me.bot.quests.active.is_none() {
            let look = (scene.now + u64::from(id)) % (LOOK_SECONDS * 18) < me.pace;
            let sect_plan = match me.bot.faction.as_str() {
                "tianwang" => Some(("tianwang_10_40", 3)),
                "kunlun" => Some(("kunlun_10_40", 9)),
                _ => None,
            };
            let sect_ready = sect_plan.filter(|(quest_id, task)| {
                let state = me.role.stats.tasks.get(task).copied().unwrap_or(0);
                scene.cfg.quests.enabled && self.quests.active < scene.cfg.quests.max_concurrent
                    && me.bot.start_factionless && super::sect::eligible(me.role, &me.bot.faction)
                    && me.role.stats.level >= 10 && me.role.stats.level >= state / 256
                    && state < 50 * 256
                    && !me.bot.quests.wait_until.get(*quest_id).is_some_and(|t| *t > now_unix)
            });
            let chosen = sect_ready.map_or(da_tau::ID, |(id, _)| id);
            if !look || (chosen == da_tau::ID && !may_start(scene, me, da_tau::ID, self.quests.active, now_unix)) {
                return Act::Pass;
            }
            self.quests.active += 1;
            me.bot.quests.active = Some(ActiveQuest { id: chosen.into(), step: ASK.into(), started_unix: now_unix });
        }
        if me.bot.quests.active.as_ref().is_some_and(|q| q.id == da_tau::ID) && stock(me.role, 0) == 0 {
            // Without medicine a long way is too dangerous.
            let act = self.go_shopping(scene, me);
            if act != Act::Pass {
                return act;
            }
        }
        let mut active = me.bot.quests.active.clone().expect("just set");
        let mut run = self.quests.runs.remove(&id).unwrap_or_else(|| Run { seen_at: scene.now, nearest: f64::MAX, ..Run::default() });
        let ctx = Ctx { scene, role: me.role, bot: id, shops: self.shops(), now_unix };
        let step = match (run.failure.take(), self.quests.da_tau.as_ref()) {
            (Some((reason, detail)), _) => Step::Stuck(reason, detail),
            (None, _) if matches!(active.id.as_str(), "tianwang_10_40" | "kunlun_10_40") => match
                if active.id == "kunlun_10_40" { self.quests.kunlun.as_ref() } else { self.quests.sect.as_ref() }
            {
                Some(plan) => super::sect::next(plan, scene, me.role),
                None => Step::Stuck(Reason::ScriptError, "Thiếu dữ liệu nhiệm vụ".into()),
            },
            (None, Some(rules)) if active.id == da_tau::ID => rules.next(&ctx, &mut run, &mut active, me.bot.quests.today.get(da_tau::ID).copied().unwrap_or(0)),
            _ => Step::Stuck(Reason::TypeOff, "không có nhiệm vụ này".into()),
        };
        let step = match step {
            Step::HuntNamed(map, scripts) => {
                if run.hunt_scripts != scripts { run.hunt_at = None; }
                run.hunt_scripts = scripts;
                Step::Hunt(Some(map))
            }
            other => { run.hunt_scripts.clear(); other }
        };
        me.bot.quests.active = Some(active);
        let step = match watch(scene, me, &mut run, &step) {
            Some(stuck) => stuck,
            None => step,
        };
        self.quests.runs.insert(id, run);
        self.do_step(scene, me, step, now_unix)
    }

    fn do_step(&mut self, scene: &Scene, me: &mut Me, step: Step, now_unix: u64) -> Act {
        let id = me.bot.bot_id;
        let quest = me.bot.quests.active.as_ref().map(|q| q.id.clone()).unwrap_or_default();
        let run = self.quests.runs.get_mut(&id).expect("just added");
        if !matches!(step, Step::Hunt(_)) {
            run.hunt_at = None;
        }
        match step {
            Step::HuntNamed(..) => unreachable!("normalized above"),
            Step::Cmd(cmd) => Act::Cmd(cmd),
            Step::GoTo(place) => {
                let act = self.go_to(scene, me, place);
                if act == Act::Pass {
                    self.quests.no_way(id);
                    Act::Wait
                } else {
                    act
                }
            }
            Step::Visit(npcs) => self.visit(scene, me, &npcs),
            Step::Hunt(map) => {
                if let Some(map) = map.filter(|m| run.hunt_at.is_none_or(|p| p.0 != *m)) {
                    let Some(place) = self.hunting_ground(scene, me, map) else {
                        let run = self.quests.runs.get_mut(&id).expect("just added");
                        run.cancel = Some((Reason::NoRoute, format!("map {map} không có quái vừa sức")));
                        return Act::Wait;
                    };
                    self.unsettle(id);
                    self.quests.runs.get_mut(&id).expect("just added").hunt_at = Some(place);
                }
                Act::Pass
            }
            Step::Buy(want) => {
                run.buys += 1;
                self.start_errand(id, want);
                Act::Pass
            }
            Step::Sell => {
                run.sells += 1;
                self.start_errand(id, Want::Supplies);
                Act::Pass
            }
            Step::Started => {
                let run = self.quests.runs.get_mut(&id).expect("just added");
                *run = Run { npc: run.npc, seen_at: scene.now, nearest: f64::MAX, ..Run::default() };
                self.quest_news(scene, me, EventKind::QuestStart, None, "");
                Act::Wait
            }
            Step::Done => {
                *me.bot.quests.today.entry(quest).or_default() += 1;
                self.quest_news(scene, me, EventKind::QuestDone, None, "");
                self.end_quest(me);
                Act::Pass
            }
            Step::Cancelled(reason, detail) => {
                *me.bot.quests.today.entry(quest).or_default() += 1;
                self.quest_news(scene, me, EventKind::QuestCancel, Some(reason), &detail);
                Act::Wait
            }
            Step::Tomorrow(reason, detail) => {
                self.quest_news(scene, me, EventKind::QuestCancel, Some(reason), &detail);
                me.bot.quests.wait_until.insert(quest, next_day(now_unix));
                self.end_quest(me);
                Act::Pass
            }
            Step::Stuck(reason, detail) => {
                self.quest_news(scene, me, EventKind::Stuck, Some(reason), &detail);
                me.bot.quests.wait_until.insert(quest, now_unix + scene.cfg.quests.wait_hours * 3600);
                self.end_quest(me);
                Act::Pass
            }
        }
    }

    /// Go to the nearest of `npcs` and talk.
    fn visit(&mut self, scene: &Scene, me: &mut Me, npcs: &[Talker]) -> Act {
        let id = me.bot.bot_id;
        self.unsettle(id);
        let known = self.quests.runs.get(&id).and_then(|r| r.npc).filter(|n| npcs.contains(n));
        let npc = known.or_else(|| {
            let places: Vec<Place> = npcs.iter().map(|n| n.place).collect();
            self.travel.nearest(me.role, id, &places).map(|i| npcs[i])
        });
        let run = self.quests.runs.get_mut(&id).expect("a quest runs");
        run.npc = npc;
        let Some(npc) = npc else {
            run.failure = Some(if npcs.is_empty() { (Reason::NpcNotFound, String::new()) } else { (Reason::NoRoute, String::new()) });
            return Act::Wait;
        };
        let near = me.role.world == npc.place.0 && scene_dist(me.role.x, me.role.y, npc.place.1, npc.place.2) <= TALK_REACH;
        if near {
            self.travel.stop(id);
            return Act::Cmd(format!("talk {}", npc.id));
        }
        let act = self.go_to(scene, me, npc.place);
        if act == Act::Pass {
            // There is no way, or the way ends before the NPC.
            self.quests.no_way(id);
            return Act::Wait;
        }
        act
    }

    /// GM: start `quest` without the rules of the config, or stop the quest of a bot.
    pub fn force_quest(&mut self, bot: &mut jx_simbot::BotProfile, quest: Option<&str>) {
        self.quests.forget(bot.bot_id);
        self.travel.stop(bot.bot_id);
        self.unsettle(bot.bot_id);
        bot.quests.active = quest.map(|id| ActiveQuest { id: id.into(), step: ASK.into(), started_unix: unix_now() });
        if let Some(id) = quest {
            bot.quests.wait_until.remove(id);
        }
    }

    /// A bot that earns nothing for a long time goes to town, and then offline.
    pub fn watch_training(&mut self, scene: &Scene, me: &mut Me) -> Act {
        let has_place = !scene.bands.is_empty();
        let mark = (me.role.stats.exp, me.role.stats.level);
        let limit = scene.cfg.quests.stuck_minutes * MINUTE;
        let busy = !has_place || me.role.team_id != 0 || me.bot.quests.active.is_some();
        let Some(times) = self.no_gain(me.bot.bot_id, mark, busy, scene.now, limit) else { return Act::Pass };
        self.quest_news(scene, me, EventKind::Stuck, Some(if times > 1 { Reason::StuckAgain } else { Reason::NoProgress }), "luyện cấp");
        let id = me.bot.bot_id;
        self.travel.stop(id);
        self.unsettle(id);
        if times > 1 {
            me.bot.quests.wait_until.insert(OFFLINE.into(), unix_now() + scene.cfg.quests.offline_minutes * 60);
            return Act::Wait;
        }
        super::shop::town_portal(me.role).map_or(Act::Wait, |uid| Act::Cmd(format!("useitem {uid}")))
    }
}

/// `Some`: the bot is stuck. Progress is a change of a quest variable, the bag, the silver or the
/// map, a smaller distance to the goal, and for a hunt also EXP.
fn watch(scene: &Scene, me: &Me, run: &mut Run, step: &Step) -> Option<Step> {
    let s = &me.role.stats;
    let mut h = DefaultHasher::new();
    let mut tasks: Vec<_> = s.tasks.iter().collect();
    tasks.sort();
    let mut items: Vec<_> = s.event_items.iter().collect();
    items.sort();
    let mut temps: Vec<_> = s.task_temps.iter().collect();
    temps.sort();
    (tasks, items, temps, s.bag.len(), s.cash, me.role.world).hash(&mut h);
    if matches!(step, Step::Hunt(_)) {
        (s.exp, s.level).hash(&mut h);
    }
    let seen = h.finish();
    let dist = run.npc.or(match step {
        Step::Visit(npcs) => npcs.first().copied(),
        _ => None,
    });
    let dist = dist.filter(|n| n.place.0 == me.role.world).map_or(f64::MAX, |n| scene_dist(me.role.x, me.role.y, n.place.1, n.place.2));
    if seen != run.seen {
        (run.seen, run.seen_at, run.nearest) = (seen, scene.now, dist);
        if matches!(step, Step::Hunt(_)) {
            run.no_way = 0;
        }
    } else if dist + 50.0 < run.nearest {
        (run.nearest, run.seen_at) = (dist, scene.now);
    }
    if run.no_way >= MAX_NO_WAY {
        let here = run.npc.is_none_or(|n| n.place.0 == me.role.world);
        return Some(Step::Stuck(if here { Reason::PathNotFound } else { Reason::NoRoute }, String::new()));
    }
    let minutes = scene.cfg.quests.stuck_minutes;
    (scene.now > run.seen_at + minutes * MINUTE).then(|| Step::Stuck(Reason::NoProgress, format!("{minutes} phút không có tiến độ")))
}

/// The script that opened a dialog.
pub fn script_of(dialog: &ActiveDialog) -> &str {
    match dialog {
        ActiveDialog::Talk { script, .. } | ActiveDialog::Select { script, .. } | ActiveDialog::GiveItem { script, .. } => script,
        _ => "",
    }
}

/// Enough free cells for a reward (the scripts ask for 5)?
pub fn has_room(role: &Role) -> bool {
    free_cells(role) >= 5
}
