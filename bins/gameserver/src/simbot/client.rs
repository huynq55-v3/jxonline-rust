//! Virtual client of a simbot (#657): a bot is a player, so it acts only with player commands.
//!
//! [`BotClient`] sends commands through the same pipeline as a real socket, reads the reply
//! lines, and picks dialog branches by Lua callback name. It never changes a role directly.
//! Do not use it while a `World` lock is held.

use crate::combat::scene_dist;
use crate::listen::{ActiveDialog, Role, World};
use crate::player::{MoveState, PlayerTables};

use super::adapter;

/// Distance at which the real client stops walking and sends `talk` (`bins/client/src/lib.rs`).
pub const TALK_REACH: f64 = 220.0;

/// Commands that a bot may send. All others are refused before they reach the server:
/// session commands (`login`, `enter`, ...), `addexp`, `warp` and everything of an admin.
const ALLOWED: &[&str] = &[
    "move", "jump", "revive", "horse", "pk", "say",
    "attack", "cast", "aura",
    "addstat", "addskill",
    "talk", "useobj", "use_portal",
    "choose", "dlg_number", "dlg_give", "dlg_give_cancel", "dialog_close",
    "pickup", "dropitem", "equip", "unequip", "useitem", "usepotion",
    "buy", "sell", "sell_white", "repair", "shop_close",
    "box_put", "box_take", "box_deposit", "box_withdraw", "box_close",
    "team_invite", "team_reply", "team_leave", "team_dismiss", "team_kick", "team_captain",
    "trade", "trade_accept", "trade_decline", "trade_offer", "trade_move", "trade_remove",
    "trade_cash", "trade_lock", "trade_unlock", "trade_confirm", "trade_unconfirm", "trade_cancel",
];

/// Commands for which a player stops first. The server makes a fighter stand by itself.
const STANDING: &[&str] = &["talk", "useobj", "use_portal", "choose", "dlg_number", "dlg_give", "buy", "sell", "repair"];

/// True if a player who runs must stop before this command.
fn needs_stand(cmd: &str) -> bool {
    STANDING.contains(&cmd.split_whitespace().next().unwrap_or(""))
}

/// The report of a player who stops. `None`: it does not move.
pub fn stand_line(r: &Role) -> Option<String> {
    let moves = matches!(r.stats.move_state, MoveState::Run | MoveState::Walk);
    moves.then(|| format!("move {} {} stand {}", r.x, r.y, r.dir))
}

/// One line from the server.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // The quest tasks of epic #597 read the fields.
pub enum ServerLine {
    /// `ok <text>`: the command is done.
    Ok(String),
    /// `fail <text>`: the server refused the command.
    Fail(String),
    /// `msg <text>`: system message for the player.
    Msg(String),
    Warp { world: i32, x: i32, y: i32 },
    DialogText(String),
    DialogOption { idx: usize, label: String },
    DialogEnd,
    DialogClose,
    /// All other lines, for example `stat`, `inv` or `chat`.
    Other(String),
}

impl ServerLine {
    fn parse(line: &str) -> Self {
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        let parsed = match head {
            "ok" => Some(Self::Ok(rest.into())),
            "fail" => Some(Self::Fail(rest.into())),
            "msg" => Some(Self::Msg(rest.into())),
            "warp" => {
                let mut n = rest.split_whitespace().map(|v| v.parse::<i32>().ok());
                match (n.next().flatten(), n.next().flatten(), n.next().flatten()) {
                    (Some(world), Some(x), Some(y)) => Some(Self::Warp { world, x, y }),
                    _ => None,
                }
            }
            "dlg_text" => Some(Self::DialogText(rest.into())),
            "dlg_opt" => rest.split_once(' ').and_then(|(idx, label)| {
                Some(Self::DialogOption { idx: idx.parse().ok()?, label: label.into() })
            }),
            "dlg_end" => Some(Self::DialogEnd),
            "dlg_close" => Some(Self::DialogClose),
            _ => None,
        };
        parsed.unwrap_or_else(|| Self::Other(line.into()))
    }
}

fn parse_lines(raw: &str) -> Vec<ServerLine> {
    raw.lines().filter(|l| !l.is_empty()).map(ServerLine::parse).collect()
}

/// Reply to one command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub lines: Vec<ServerLine>,
}

#[allow(dead_code)] // For the quest tasks of epic #597.
impl Reply {
    /// Text after `fail`, when the server or the allowlist refused the command.
    pub fn failure(&self) -> Option<&str> {
        self.lines.iter().find_map(|l| match l {
            ServerLine::Fail(code) => Some(code.as_str()),
            _ => None,
        })
    }

    pub fn is_ok(&self) -> bool {
        self.failure().is_none()
    }
}

/// Take all lines that wait for the bot, as the client of a real player does.
/// Without this the queue of a bot only grows.
pub fn read_pending(role: &mut Role, tables: &PlayerTables) -> Vec<ServerLine> {
    let mut raw = String::new();
    crate::listen::commands::flush_pending(role, tables, &mut raw);
    parse_lines(&raw)
}

/// What the open dialog of the bot waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogState {
    Closed,
    /// A page with only "continue".
    Page,
    /// Branches of `Say` or `Prise`: the Lua callback of each option, in option order.
    Branches(Vec<String>),
    /// `GiveItemUI`: the callback that receives the items.
    GiveItems(String),
    /// A card dialog of an admin. A bot never answers it.
    Admin,
}

/// Why no branch was chosen. No command was sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChooseError {
    /// The open dialog has no branches.
    NoBranches,
    NotFound,
    /// Two branches have this function name: give the arguments too, for example `Task_Cancel(1)`.
    Ambiguous,
}

/// `#Task_Cancel(1)` -> (`Task_Cancel(1)`, `Task_Cancel`).
fn callback_names(callback: &str) -> (&str, &str) {
    let full = callback.trim().trim_start_matches('#');
    (full, full.split('(').next().unwrap_or(full).trim_end())
}

pub struct BotClient<'a> {
    world: &'a World,
    acct: &'a str,
}

impl<'a> BotClient<'a> {
    pub fn new(world: &'a World, acct: &'a str) -> Self {
        Self { world, acct }
    }

    /// Send one player command and read the reply.
    pub fn send(&self, cmd: &str) -> Reply {
        let verb = cmd.split_whitespace().next().unwrap_or("");
        let admin_dialog = matches!(verb, "choose" | "dlg_number") && self.dialog() == DialogState::Admin;
        if !ALLOWED.contains(&verb) || admin_dialog {
            return Reply { lines: vec![ServerLine::Fail(format!("bot_not_allowed {verb}"))] };
        }
        Reply { lines: parse_lines(&adapter::exec_as_bot(self.world, self.acct, cmd)) }
    }

    /// Send a command of the plan. A bot that runs stops before it talks or trades, as a player does.
    pub fn act(&self, cmd: &str) -> Reply {
        if needs_stand(cmd) {
            if let Some(stand) = self.with_role(stand_line).flatten() {
                self.send(&stand);
            }
        }
        self.send(cmd)
    }

    fn with_role<T>(&self, read: impl FnOnce(&Role) -> T) -> Option<T> {
        let accounts = self.world.accounts.lock().expect("accounts");
        accounts.get(self.acct).and_then(|a| a.role.as_ref()).map(read)
    }

    pub fn dialog(&self) -> DialogState {
        self.with_role(|role| match &role.dialog {
            None => DialogState::Closed,
            Some(ActiveDialog::Talk { .. }) => DialogState::Page,
            Some(ActiveDialog::Select { script, .. }) if script == "simbot_card" => DialogState::Admin,
            Some(ActiveDialog::Select { options, .. }) => {
                DialogState::Branches(options.iter().map(|(_, callback)| callback.clone()).collect())
            }
            Some(ActiveDialog::GiveItem { ok_cb, .. }) => DialogState::GiveItems(ok_cb.clone()),
            Some(ActiveDialog::AdminCard(_) | ActiveDialog::AdminCardNumber(_)) => DialogState::Admin,
        })
        .unwrap_or(DialogState::Closed)
    }
}

#[allow(dead_code)] // The quest tasks of epic #597 are the callers.
impl BotClient<'_> {
    /// Choose the branch that runs the Lua function `callback`, never by label or index.
    /// `callback` is a name (`Task_Confirm`) or, to separate two branches, a call (`Task_Cancel(1)`).
    pub fn choose(&self, callback: &str) -> Result<Reply, ChooseError> {
        let DialogState::Branches(branches) = self.dialog() else {
            return Err(ChooseError::NoBranches);
        };
        let (wanted, _) = callback_names(callback);
        let mut found = branches.iter().enumerate().filter(|(_, branch)| {
            let (full, name) = callback_names(branch);
            !full.is_empty() && (wanted == full || wanted == name)
        });
        match (found.next(), found.next()) {
            (None, _) => Err(ChooseError::NotFound),
            (Some(_), Some(_)) => Err(ChooseError::Ambiguous),
            (Some((idx, _)), None) => Ok(self.send(&format!("choose {idx}"))),
        }
    }

    /// Go to the next page of a `Talk` dialog. The last page runs its callback.
    pub fn next_page(&self) -> Reply {
        self.send("choose 0")
    }

    /// Put bag items in the open `GiveItemUI` dialog.
    pub fn give(&self, uids: &[u32]) -> Reply {
        let uids: Vec<String> = uids.iter().map(u32::to_string).collect();
        self.send(&format!("dlg_give {}", uids.join(" ")))
    }

    /// Answer a dialog that asks for a number.
    pub fn answer_number(&self, number: i32) -> Reply {
        self.send(&format!("dlg_number {number}"))
    }

    /// Walk one step to `npc_id`, or `talk` when the bot is near enough.
    /// Call it once per decision. It walks in a straight line: long paths are not its work.
    pub fn talk_to(&self, npc_id: u32) -> TalkStep {
        let Some((world, x, y, run_speed)) =
            self.with_role(|r| (r.world, r.x, r.y, r.stats.run_speed.max(10)))
        else {
            return TalkStep::NoNpc;
        };
        let npc = {
            let npcs = self.world.npcs.lock().expect("npcs");
            npcs.iter().find(|n| n.id == npc_id && n.world == world).map(|n| (n.x, n.y))
        };
        let Some((nx, ny)) = npc else {
            return TalkStep::NoNpc;
        };
        let dist = scene_dist(x, y, nx, ny);
        if dist <= TALK_REACH {
            return TalkStep::Talked(self.send(&format!("talk {npc_id}")));
        }
        // Two ticks of running, like the hunt loop.
        let part = f64::from(run_speed * 2).min(dist) / dist;
        let tx = x + (f64::from(nx - x) * part).round() as i32;
        let ty = y + (f64::from(ny - y) * part).round() as i32;
        let reply = self.send(&format!("move {tx} {ty} run"));
        if reply.is_ok() { TalkStep::Walking } else { TalkStep::Blocked(reply) }
    }
}

/// Result of one [`BotClient::talk_to`] step.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // The quest tasks of epic #597 read the fields.
pub enum TalkStep {
    /// The NPC is not on the map of the bot.
    NoNpc,
    Walking,
    /// The server refused the step, for example because of an obstacle.
    Blocked(Reply),
    Talked(Reply),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listen::new_simbot_test_world;
    use crate::simbot::{handle_gm_command, tick, SimbotHost};

    /// A world with 2 online bots. `simbot:2` is on a map where no player is.
    fn bot_world(tag: &str) -> (World, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("jx-gs-botclient-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("config.json");
        let json = format!(
            r#"{{"enabled": false, "data_dir": "{}", "online_min": 1, "online_max": 20, "target_online": 2, "circadian_waves": false}}"#,
            dir.display()
        );
        std::fs::write(&cfg, json).unwrap();
        let world = new_simbot_test_world(SimbotHost::from_config_path(cfg));
        let on = handle_gm_command(&world, "on");
        assert!(on.contains("online=2"), "{on}");
        (world, dir)
    }

    fn with_bot<T>(world: &World, edit: impl FnOnce(&mut Role) -> T) -> T {
        edit(world.accounts.lock().unwrap().get_mut("simbot:2").unwrap().role.as_mut().unwrap())
    }

    fn branches(callbacks: &[&str]) -> Option<ActiveDialog> {
        Some(ActiveDialog::Select {
            script: r"\script\none.lua".into(),
            options: callbacks.iter().map(|c| ("Đồng ý".to_string(), c.to_string())).collect(),
        })
    }

    #[test]
    fn reply_lines_are_typed() {
        let raw = "msg Xin chào\nwarp 53 100 200\ndlg_text Chào bạn\ndlg_opt 1 Nhận nhiệm vụ\ndlg_end\n\
                   dlg_close\nstat 1 2\nwarp x\nfail too_far\nok talk\n";
        let lines = parse_lines(raw);
        assert_eq!(
            lines,
            [
                ServerLine::Msg("Xin chào".into()),
                ServerLine::Warp { world: 53, x: 100, y: 200 },
                ServerLine::DialogText("Chào bạn".into()),
                ServerLine::DialogOption { idx: 1, label: "Nhận nhiệm vụ".into() },
                ServerLine::DialogEnd,
                ServerLine::DialogClose,
                ServerLine::Other("stat 1 2".into()),
                ServerLine::Other("warp x".into()),
                ServerLine::Fail("too_far".into()),
                ServerLine::Ok("talk".into()),
            ]
        );
        assert_eq!(Reply { lines }.failure(), Some("too_far"));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn session_and_admin_commands_are_refused() {
        let (world, dir) = bot_world("allow");
        let bot = BotClient::new(&world, "simbot:2");
        for cmd in ["login a b", "enter X", "addexp 1000", "warp 53 1 1", "token x", "quit", "simbot off", ""] {
            let reply = bot.send(cmd);
            assert!(reply.failure().is_some_and(|f| f.starts_with("bot_not_allowed")), "{cmd}: {reply:?}");
        }
        // An open admin dialog stays unanswered.
        with_bot(&world, |r| {
            crate::simbot::bot_card::open_dialog_reply(r);
        });
        assert_eq!(bot.dialog(), DialogState::Admin);
        assert_eq!(bot.send("choose 7").failure(), Some("bot_not_allowed choose"));
        assert_eq!(bot.choose("7"), Err(ChooseError::NoBranches));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_branch_is_found_by_callback_only() {
        let (world, dir) = bot_world("choose");
        let bot = BotClient::new(&world, "simbot:2");
        assert_eq!(bot.choose("Task_Confirm"), Err(ChooseError::NoBranches));

        with_bot(&world, |r| r.dialog = branches(&["", "#Task_Cancel(1)", "#Task_Cancel(2)"]));
        assert_eq!(bot.choose("Task_Confirm"), Err(ChooseError::NotFound));
        assert_eq!(bot.choose(""), Err(ChooseError::NotFound));
        assert_eq!(bot.choose("Task_Cancel"), Err(ChooseError::Ambiguous));
        // A refused choice sends nothing: the dialog is still open.
        assert!(matches!(bot.dialog(), DialogState::Branches(_)));
        assert!(bot.choose("Task_Cancel(2)").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The bot is a GM here, so its near chat needs the `simbot` lock, which the old tick held.
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn bot_says_near_in_a_tick_without_a_deadlock() {
        let (mut world, dir) = bot_world("say");
        world.admin_card_accounts.insert("simbot:2".into());
        // `simbot:1` stands next to the speaker.
        let here = with_bot(&world, |r| (r.world, r.x, r.y));
        {
            let mut accounts = world.accounts.lock().unwrap();
            let r = accounts.get_mut("simbot:1").unwrap().role.as_mut().unwrap();
            (r.world, r.x, r.y) = here;
        }
        world.simbot.lock().unwrap().as_mut().unwrap().test_cmds.push((1, "say near lại đây".into()));

        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            tick(&world, 1);
            let _ = done.send(world);
        });
        let world = wait
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect("the tick must not wait for its own lock");
        let accounts = world.accounts.lock().unwrap();
        let heard = &accounts["simbot:1"].role.as_ref().unwrap().pending_events;
        assert!(heard.iter().any(|l| l.starts_with("chat near ") && l.ends_with("lại đây")), "{heard:?}");
        drop(accounts);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn chat_does_not_fill_the_queue_of_a_bot() {
        let (world, dir) = bot_world("queue");
        let mut longest = 0;
        for now in 1..=200 {
            world.world_chat_last_tick.lock().unwrap().clear();
            for bot in ["simbot:1", "simbot:2"] {
                let mut acct = Some(bot.to_string());
                let out = crate::listen::commands::command("say all bán đồ", &mut acct, 0, &world);
                assert!(out.ends_with("ok say\n"), "{out}");
            }
            tick(&world, now);
            longest = longest.max(with_bot(&world, |r| r.pending_events.len()));
        }
        // Two lines come in each tick, and a bot without an audience reads every 9 ticks.
        assert!(longest <= 18, "{longest} lines wait");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
