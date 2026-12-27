//! Dã Tẩu (#665, #666, #667): `script/global/seasonnpc.lua` and
//! `script/task/newtask/tasklink/tasklink_head.lua`. A bot reads its task from the variables of
//! the character and the target from `settings/task/tasklink_*.txt`, as those scripts do.

use jx_simbot::{ActiveQuest, OptionFilter, Reason};

use crate::item::{ItemInstance, ITEM_GENRE_EQUIP};
use crate::listen::{ActiveDialog, World};
use jx_role::MagicLineData;

use super::bot_card::is_bot_bound_instance;
use super::quest::{has_room, script_of, Ctx, Run, Step, Talker, ASK, DO};
use super::shop::Want;

pub const ID: &str = "da_tau";

/// Task variables of the script.
mod var {
    /// Bytes: tasks done in this link, link, loop, chances to cancel.
    pub const STATE: i32 = 1020;
    pub const KIND: i32 = 1021;
    pub const MAPS: i32 = 1025;
    pub const FRAGMENTS: i32 = 1027;
    pub const COURSE: i32 = 1028;
    pub const ROW: i32 = 1030;
    /// Type 5: level and EXP at the start.
    pub const OLD_LEVEL: i32 = 1033;
    pub const OLD_EXP: i32 = 1034;
    pub const OLD_EXP_HIGH: i32 = 2574;
    /// Cancels at the start of a chain. The third one is punished.
    pub const BAD_CANCELS: i32 = 1036;
    pub const DAY: i32 = 2419;
    pub const COUNT: i32 = 2420;
    pub const CANCELS: i32 = 2797;
}

/// `COURSE`: a task runs, the reward waits, the reward is taken.
const RUNS: i32 = 1;
const REWARD: i32 = 2;
const TAKEN: i32 = 3;
/// The script gives no more tasks on a day.
const DAY_LIMIT: i32 = 40;
const MAX_REFUSED: u8 = 3;

const TABLES: [&str; 6] = ["buygoods", "findgoods", "showgoods", "findmaps", "upground", "worldmaps"];

/// A table with a header, as `TabFile_GetCell` reads it: row 1 is the header.
#[derive(Default)]
struct Table {
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn parse(text: &str) -> Self {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let cells = |l: &str| l.split('\t').map(|c| c.trim().to_string()).collect::<Vec<_>>();
        Self { head: lines.next().map(cells).unwrap_or_default(), rows: lines.map(cells).collect() }
    }

    fn cell(&self, row: i32, name: &str) -> Option<&str> {
        let col = self.head.iter().position(|h| h.eq_ignore_ascii_case(name))?;
        self.rows.get(usize::try_from(row).ok()?.checked_sub(2)?)?.get(col).map(String::as_str)
    }

    fn number(&self, row: i32, name: &str) -> Option<i32> {
        self.cell(row, name)?.parse().ok()
    }
}

/// What the task asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Goal {
    /// An item that the bot gives away, or only shows. `None` in a field: anything fits.
    Item { show: bool, kind: Option<(u8, u16, u16)>, level: Option<i32>, series: Option<u8>, magic: Option<(u16, i32, i32)> },
    Maps { map: i32, count: i32 },
    Exp(i64),
    Fragments(i32),
    /// Repute, fortune, PK or Tống Kim points: not for a bot.
    Other,
}

pub struct DaTau {
    npcs: Vec<Talker>,
    tables: Vec<Table>,
}

fn byte(value: i32, n: u32) -> i32 {
    (value >> (8 * (n - 1))) & 0xff
}

fn function_of(callback: &str) -> &str {
    let name = callback.trim_start_matches('#');
    name.split('(').next().unwrap_or(name).trim()
}

fn is_da_tau(script: &str) -> bool {
    script.to_ascii_lowercase().ends_with(r"\seasonnpc.lua")
}

impl DaTau {
    pub fn load(world: &World) -> Self {
        let npcs = world.npcs.lock().expect("npcs");
        let npcs = npcs
            .iter()
            .filter(|n| n.kind == 3 && (is_da_tau(&n.script) || (n.script.is_empty() && n.name.trim() == "Dã Tẩu")))
            .map(|n| Talker { id: n.id, place: (n.world, n.x, n.y) })
            .collect();
        let root = world.root.lock().expect("root");
        let tables = TABLES.map(|t| Table::parse(&root.read_text(&format!(r"\settings\task\tasklink_{t}.txt")).unwrap_or_default()));
        Self { npcs, tables: tables.into() }
    }

    /// The task in the variables of the character.
    fn goal(&self, c: &Ctx) -> Option<Goal> {
        let (kind, row) = (c.task(var::KIND), c.task(var::ROW));
        let t = self.tables.get(usize::try_from(kind).ok()?.checked_sub(1)?)?;
        let number = |name: &str| t.number(row, name);
        let item = || Some((number("Genre")? as u8, number("Detail")? as u16, number("Particular")? as u16));
        let magic = || Some((number("MagicEnName")? as u16, number("MinValue")?, number("MaxValue")?));
        Some(match kind {
            1 => Goal::Item { show: false, kind: Some(item()?), level: Some(number("Level")?), series: Some(number("GoodsFive")? as u8), magic: None },
            // With an attribute the script looks only at the kind of the item and the attribute.
            2 if magic().is_some() => Goal::Item { show: false, kind: Some(item()?), level: None, series: None, magic: magic() },
            2 => Goal::Item { show: false, kind: Some(item()?), level: number("Level"), series: number("GoodsFive").map(|v| v as u8), magic: None },
            3 => Goal::Item { show: true, kind: None, level: None, series: None, magic: Some(magic()?) },
            4 => Goal::Maps { map: number("MapID")?, count: number("Num")? },
            5 if number("NumericType")? == 2 => Goal::Exp(number("NumericValue")?.into()),
            5 => Goal::Other,
            6 => Goal::Fragments(number("Num")?),
            _ => return None,
        })
    }

    /// The next step of a bot. `today`: tasks that it did or gave back today.
    pub fn next(&self, c: &Ctx, run: &mut Run, active: &mut ActiveQuest, today: u32) -> Step {
        let cfg = &c.scene.cfg.quests.da_tau;
        let course = c.task(var::COURSE);
        let cancels = (c.task(var::CANCELS), c.task(var::DAY));
        if run.cancel_seen.is_some_and(|seen| seen != cancels) {
            run.cancel_seen = None;
            active.step = ASK.into();
            let (reason, detail) = run.cancel.take().unwrap_or((Reason::TimeLimit, String::new()));
            return Step::Cancelled(reason, detail);
        }
        if active.step == ASK {
            if today >= cfg.daily_max {
                return Step::Tomorrow(Reason::DailyLimit, format!("{today} lần"));
            }
            match course {
                RUNS => {
                    (active.step, active.started_unix) = (DO.into(), c.now_unix);
                    return Step::Started;
                }
                // The bot went offline before it took its reward.
                REWARD => active.step = DO.into(),
                _ => {}
            }
        } else if course == TAKEN {
            return Step::Done;
        }

        let goal = (course == RUNS).then(|| self.goal(c)).flatten();
        let mut give = None;
        let mut ready = false;
        if let Some(goal) = &goal {
            (ready, give) = is_ready(c, goal);
            if !ready && run.cancel.is_none() {
                let late = c.now_unix > active.started_unix + cfg.limit_minutes * 60;
                let kind = c.task(var::KIND);
                run.cancel = if !cfg.types.contains(&(kind as u8)) || *goal == Goal::Other {
                    Some((Reason::TypeOff, format!("loại {kind}")))
                } else {
                    late.then(|| (Reason::TimeLimit, format!("loại {kind}, {} phút", cfg.limit_minutes)))
                };
            }
        } else if course == RUNS {
            return Step::Stuck(Reason::ScriptError, format!("không đọc được loại {} dòng {}", c.task(var::KIND), c.task(var::ROW)));
        }
        if ready {
            run.cancel = None;
        }
        if let Some((reason, detail)) = &run.cancel {
            let state = c.task(var::STATE);
            let punished = byte(state, 1) == 0 && byte(state, 4) == 0 && c.task(var::BAD_CANCELS) >= 2;
            if punished {
                return Step::Tomorrow(*reason, format!("{detail}, hết lượt hủy"));
            }
        }

        // Other dialogs belong to the trip.
        if let Some(dialog) = c.role.dialog.as_ref().filter(|d| is_da_tau(script_of(d))) {
            return self.answer(c, run, dialog, course, ready, give);
        }
        if course != RUNS || run.cancel.is_some() {
            return Step::Visit(self.npcs.clone());
        }
        if ready {
            if has_room(c.role) {
                return Step::Visit(self.npcs.clone());
            }
            return if run.sells < 2 { Step::Sell } else { Step::Stuck(Reason::BagFull, String::new()) };
        }
        self.work(c, run, goal.expect("checked above"))
    }

    /// Choose a branch by the name of its Lua function.
    fn answer(&self, c: &Ctx, run: &mut Run, dialog: &ActiveDialog, course: i32, ready: bool, give: Option<u32>) -> Step {
        let close = Step::Cmd("dialog_close".into());
        let options = match dialog {
            ActiveDialog::Select { options, .. } => options,
            ActiveDialog::GiveItem { ok_cb, .. } if ok_cb.starts_with("Task_Accept") => {
                return give.map_or(close, |uid| Step::Cmd(format!("dlg_give {uid}")));
            }
            _ => return close,
        };
        let find = |name: &str| options.iter().position(|(_, cb)| cb.trim_start_matches('#') == name || function_of(cb) == name);
        let choose = |i: usize| Step::Cmd(format!("choose {i}"));
        let pick = match course {
            RUNS if run.cancel.is_some() => {
                let ask = find("Task_CancelConfirm").or_else(|| find("Task_NormalCancel"));
                ask.or_else(|| {
                    // Never `Task_Cancel(2)`: it costs 100 fragments.
                    let i = find("Task_Cancel(1)")?;
                    run.cancel_seen = Some((c.task(var::CANCELS), c.task(var::DAY)));
                    Some(i)
                })
            }
            RUNS if ready => find("Task_Accept"),
            RUNS => return close,
            REWARD => {
                let is_reward = |cb: &str| function_of(cb).starts_with("SelectAward") || function_of(cb) == "mySG";
                (options.len() >= 3 && options.iter().all(|(_, cb)| is_reward(cb))).then(|| c.dice() % options.len())
            }
            TAKEN => find("Task_TaskProcess"),
            _ => find("Task_Confirm"),
        };
        if let Some(i) = pick {
            return choose(i);
        }
        if course == TAKEN && c.task(var::COUNT) >= DAY_LIMIT {
            return Step::Tomorrow(Reason::DailyLimit, "giới hạn của Dã Tẩu".into());
        }
        run.refused += 1;
        if run.refused >= MAX_REFUSED {
            let names: Vec<&str> = options.iter().map(|(_, cb)| function_of(cb)).filter(|n| !n.is_empty()).collect();
            let reason = if names.is_empty() { Reason::ScriptRefused } else { Reason::UnknownDialog };
            return Step::Stuck(reason, names.join(" "));
        }
        close
    }

    /// Get what the task asks for.
    fn work(&self, c: &Ctx, run: &mut Run, goal: Goal) -> Step {
        match goal {
            Goal::Item { magic: None, .. } => {
                let only_shop = c.task(var::KIND) == 1;
                match *run.goods.get_or_insert_with(|| in_shops(c, &goal)) {
                    Some((goods, price)) if run.buys < 3 => {
                        if c.role.stats.cash < price {
                            // Earn it first.
                            return Step::Hunt(None);
                        }
                        return Step::Buy(Want::Goods { goods, count: 1 });
                    }
                    _ if only_shop => {
                        run.cancel = Some((Reason::ShopNotFound, "không tiệm nào bán món này".into()));
                        Step::Visit(self.npcs.clone())
                    }
                    _ => Step::Hunt(None),
                }
            }
            Goal::Maps { map, .. } => Step::Hunt(Some(map)),
            _ => Step::Hunt(None),
        }
    }
}

/// Is the task done, and which item does the bot put into the dialog?
fn is_ready(c: &Ctx, goal: &Goal) -> (bool, Option<u32>) {
    let s = &c.role.stats;
    match goal {
        Goal::Item { .. } => {
            let filter = OptionFilter::new(c.scene.cfg.economy.blocked_options.clone());
            let own = |i: &&ItemInstance| !is_bot_bound_instance(i) && !i.magic.iter().any(|m| filter.is_line_blocked(&MagicLineData { attr_id: m.attr_id, val: m.val, param3: m.param3 }));
            let item = s.bag.iter().filter(|i| fits(goal, i)).find(own);
            (item.is_some(), item.map(|i| i.uid))
        }
        Goal::Maps { count, .. } => (c.task(var::MAPS) >= *count, None),
        Goal::Fragments(count) => (c.task(var::FRAGMENTS) >= *count, None),
        Goal::Exp(need) => {
            // `tl_countuplevelexp`.
            let old_level = c.task(var::OLD_LEVEL);
            let old = i64::from(c.task(var::OLD_EXP_HIGH)) * 100_000 + i64::from(c.task(var::OLD_EXP));
            let of_levels: i64 = (old_level..s.level).map(|l| i64::from(c.scene.world.player_tables.next_exp(l))).sum();
            (of_levels - old + i64::from(s.exp) >= *need, None)
        }
        Goal::Other => (false, None),
    }
}

/// `tl_checktask` for the types 1 to 3.
fn fits(goal: &Goal, item: &ItemInstance) -> bool {
    let Goal::Item { kind, level, series, magic, .. } = goal else { return false };
    kind.is_none_or(|k| k == (item.genre, item.detail, item.particular))
        && level.is_none_or(|l| l == item.level)
        && series.is_none_or(|f| f == item.series)
        && magic.is_none_or(|(id, min, max)| {
            item.genre == ITEM_GENRE_EQUIP && item.magic.iter().take(6).any(|m| m.attr_id == id && (min..=max).contains(&m.val))
        })
}

/// The cheapest goods that fit and that some NPC sells for silver.
fn in_shops(c: &Ctx, goal: &Goal) -> Option<(usize, i32)> {
    let catalog = &c.scene.world.item_catalog;
    let good = |g: usize| {
        let spec = catalog.good_spec(g).filter(|s| s.coin_price <= 0)?;
        let Goal::Item { kind: Some(kind), .. } = goal else { return None };
        if *kind != (spec.genre, spec.detail, spec.particular) {
            return None;
        }
        let (item, price) = catalog.make_good_instance(g, 0)?;
        fits(goal, &item).then_some((g, price))
    };
    let mut all: Vec<_> = catalog.shops.values().flatten().copied().collect();
    all.sort_unstable();
    all.dedup();
    let sold = |g: usize| !c.shops.for_want(c.scene.world, &Want::Goods { goods: g, count: 1 }).is_empty();
    all.into_iter().filter_map(good).filter(|(g, _)| sold(*g)).min_by_key(|(g, price)| (*price, *g))
}
