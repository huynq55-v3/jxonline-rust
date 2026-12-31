//! Features that a pack can switch on and off. The engine knows them only through [`ServerModule`].

pub(crate) mod activity_guide;
pub(crate) mod admin_card;
mod enchase;
pub(crate) mod ladder;
pub(crate) mod quest_guide;
#[cfg(feature = "simbot")]
pub(crate) mod simbot;
pub(crate) mod trade;

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use jx_data::DataRoot;
use jx_role::GoddessClient;

use crate::combat::NpcInstance;
use crate::item::ItemInstance;
use crate::listen::{Account, Role, World};
use crate::map_names::MapNames;
use crate::region::LoadedMap;

/// A command of a player who is logged in.
pub(crate) struct Call<'a> {
    pub account: &'a str,
    pub session: u64,
    pub name: &'a str,
    pub args: &'a [&'a str],
}

/// A window that a module opened for a player, with the data that the module needs for the answer.
pub(crate) struct ModuleDialog {
    pub module: &'static str,
    pub data: Box<dyn Any + Send>,
}

/// The answer of a player in the window of a module.
pub(crate) struct Choice<'a> {
    pub account: &'a str,
    pub data: Box<dyn Any + Send>,
    pub index: usize,
    /// False when the player is in the game with another connection.
    pub active: bool,
}

/// What the server read before the world starts.
pub(crate) struct WorldData<'a> {
    pub root: &'a DataRoot,
    pub maps: &'a [LoadedMap],
    pub npcs: &'a [NpcInstance],
    pub trap_scripts: &'a HashMap<u32, String>,
    pub map_names: &'a MapNames,
}

/// The parts of the engine that a module can use. A module writes only the functions that it needs.
///
/// A module keeps its own state. The lock order of the server is `accounts`, `trades`, `teams`,
/// `ground_items`, and `accounts`, `npcs`, `ground_items`.
pub(crate) trait ServerModule: Any + Send + Sync {
    /// The name of the module in `pack.json`.
    fn id(&self) -> &'static str;

    /// The first words of the lines that this module answers.
    fn commands(&self) -> &'static [&'static str] {
        &[]
    }

    fn command(&self, _world: &World, _call: &Call) -> String {
        UNKNOWN.to_string()
    }

    /// The modules that must be on too.
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    /// True when the module cannot work with maps that open late.
    fn needs_all_maps(&self) -> bool {
        false
    }

    /// Called once when the server starts. Without Goddess the characters live only in memory.
    fn start(&self, _goddess: Option<&Arc<GoddessClient>>) {}

    /// Called once before the world starts.
    fn load(&self, _data: &WorldData) {}

    /// The player comes into the game. True when the character changed and must be saved.
    fn on_enter(&self, _world: &World, _role: &mut Role, _account: &str) -> bool {
        false
    }

    /// The answer when the item belongs to this module. The caller holds `accounts`.
    fn use_item(
        &self,
        _world: &World,
        _role: &mut Role,
        _account: &str,
        _item: &ItemInstance,
        _active: bool,
    ) -> Option<String> {
        None
    }

    /// The player chose a line in a window of this module. The caller holds no lock.
    fn choose(&self, _world: &World, _choice: Choice) -> String {
        "dlg_close\nok choose\n".to_string()
    }

    fn tick(&self, _world: &World, _now: u64) {}

    /// Called when the engine finished a tick, with its teams, timers and missions.
    fn after_tick(&self, _world: &World, _now: u64) {}

    /// The player said something on `near` or `world`. The caller holds no lock.
    fn on_chat(&self, _world: &World, _account: &str, _channel: &str, _text: &str) {}

    /// A bound item cannot be sold or thrown away.
    fn is_bound(&self, _item: &ItemInstance) -> bool {
        false
    }

    /// Called in each tick when the deaths of the tick are known. The caller holds `accounts`.
    fn after_deaths(&self, _world: &World, _accounts: &mut HashMap<String, Account>) {}

    /// A player killed this player. The caller holds `accounts`.
    fn on_death(&self, _world: &World, _accounts: &mut HashMap<String, Account>, _account: &str) {}

    /// The player went to another map. The caller holds `accounts`.
    fn on_map_change(&self, _world: &World, _accounts: &mut HashMap<String, Account>, _account: &str) {}

    /// The player leaves the game. The caller holds no lock.
    fn on_leave(&self, _world: &World, _account: &str) {}

    /// A busy player cannot use, move, sell or drop items. The caller can hold `accounts`.
    fn is_busy(&self, _account: &str) -> bool {
        false
    }

    /// Lines that go with the answer when a quest, a kill or a script changed the player.
    fn status_lines(&self, _role: &Role) -> String {
        String::new()
    }

    /// Optional Dã Tẩu task detail line (`datau_task ...`) synced alongside `datau ...`.
    fn datau_task_line(
        &self,
        _root: Option<&std::sync::Mutex<DataRoot>>,
        _stats: &crate::player::CharacterStats,
        _tables: &crate::player::PlayerTables,
        _item_catalog: &crate::item::ItemCatalog,
    ) -> String {
        String::new()
    }

    /// Items of the player that are not in the bag now. They are saved with the bag.
    fn held_items(&self, _account: &str) -> Vec<ItemInstance> {
        Vec::new()
    }

    /// Text at the end of the answer to `status` of the admin socket. It starts with a space.
    fn admin_status(&self) -> String {
        String::new()
    }

    /// The commands of the admin socket that this module answers, for `help`.
    fn admin_commands(&self) -> &'static [&'static str] {
        &[]
    }

    /// The answer to a line of the admin socket, or `None` when it is not for this module.
    fn admin(&self, _world: &World, _line: &str) -> Option<String> {
        None
    }
}

/// The answer to a command that does not exist, or that belongs to a module that is off.
const UNKNOWN: &str = "fail unknown\n";

/// Every module of the server. This order is also the order in which they run.
fn all() -> Vec<Box<dyn ServerModule>> {
    vec![
        Box::new(ladder::LadderModule::default()),
        Box::new(trade::TradeModule::default()),
        Box::new(enchase::EnchaseModule),
        Box::new(quest_guide::QuestGuideModule::default()),
        Box::new(activity_guide::ActivityGuideModule::default()),
        Box::new(admin_card::AdminCardModule::default()),
        #[cfg(feature = "simbot")]
        Box::new(simbot::SimbotModule::default()),
    ]
}

/// The modules that are on.
#[derive(Default)]
pub(crate) struct Modules(Vec<Box<dyn ServerModule>>);

impl Modules {
    /// Switches on the modules that a pack names.
    pub fn of_pack(ids: &[String]) -> Result<Self, String> {
        // A server that is built without the bots can still open a pack that names them.
        #[cfg(not(feature = "simbot"))]
        let ids = &ids.iter().filter(|id| *id != "simbot").cloned().collect::<Vec<_>>();
        Self::pick(all(), ids)
    }

    fn pick(all: Vec<Box<dyn ServerModule>>, ids: &[String]) -> Result<Self, String> {
        if let Some(id) = ids.iter().find(|id| all.iter().all(|module| module.id() != id.as_str())) {
            return Err(format!("modules: there is no module {id}"));
        }
        let on: Vec<_> = all.into_iter().filter(|module| ids.iter().any(|id| id == module.id())).collect();
        for (i, module) in on.iter().enumerate() {
            if let Some(id) = module.requires().iter().find(|id| on.iter().all(|other| other.id() != **id)) {
                return Err(format!("modules: {} needs {id}", module.id()));
            }
            for name in module.commands() {
                if let Some(other) = on[..i].iter().find(|other| other.commands().contains(name)) {
                    return Err(format!("modules: {} and {} both have the command {name}", other.id(), module.id()));
                }
            }
        }
        Ok(Self(on))
    }

    pub fn start(&self, goddess: Option<&Arc<GoddessClient>>) {
        for module in &self.0 {
            module.start(goddess);
        }
    }

    pub fn need_all_maps(&self) -> bool {
        self.0.iter().any(|module| module.needs_all_maps())
    }

    pub fn load(&self, data: &WorldData) {
        for module in &self.0 {
            module.load(data);
        }
    }

    pub fn status_lines(&self, role: &Role) -> String {
        self.0.iter().map(|module| module.status_lines(role)).collect()
    }

    pub fn datau_task_line(
        &self,
        root: Option<&std::sync::Mutex<DataRoot>>,
        stats: &crate::player::CharacterStats,
        tables: &crate::player::PlayerTables,
        item_catalog: &crate::item::ItemCatalog,
    ) -> String {
        for module in &self.0 {
            let line = module.datau_task_line(root, stats, tables, item_catalog);
            if !line.is_empty() {
                return line;
            }
        }
        String::new()
    }

    pub fn on_enter(&self, world: &World, role: &mut Role, account: &str) -> bool {
        let mut changed = false;
        for module in &self.0 {
            changed |= module.on_enter(world, role, account);
        }
        changed
    }

    pub fn use_item(
        &self,
        world: &World,
        role: &mut Role,
        account: &str,
        item: &ItemInstance,
        active: bool,
    ) -> Option<String> {
        self.0.iter().find_map(|module| module.use_item(world, role, account, item, active))
    }

    pub fn choose(&self, world: &World, module: &str, choice: Choice) -> String {
        match self.0.iter().find(|m| m.id() == module) {
            Some(module) => module.choose(world, choice),
            None => "dlg_close\nok choose\n".to_string(),
        }
    }

    pub fn tick(&self, world: &World, now: u64) {
        for module in &self.0 {
            module.tick(world, now);
        }
    }

    pub fn after_deaths(&self, world: &World, accounts: &mut HashMap<String, Account>) {
        for module in &self.0 {
            module.after_deaths(world, accounts);
        }
    }

    pub fn after_tick(&self, world: &World, now: u64) {
        for module in &self.0 {
            module.after_tick(world, now);
        }
    }

    pub fn on_chat(&self, world: &World, account: &str, channel: &str, text: &str) {
        for module in &self.0 {
            module.on_chat(world, account, channel, text);
        }
    }

    pub fn is_bound(&self, item: &ItemInstance) -> bool {
        self.0.iter().any(|module| module.is_bound(item))
    }

    pub fn on_death(&self, world: &World, accounts: &mut HashMap<String, Account>, account: &str) {
        for module in &self.0 {
            module.on_death(world, accounts, account);
        }
    }

    pub fn on_map_change(&self, world: &World, accounts: &mut HashMap<String, Account>, account: &str) {
        for module in &self.0 {
            module.on_map_change(world, accounts, account);
        }
    }

    pub fn on_leave(&self, world: &World, account: &str) {
        for module in &self.0 {
            module.on_leave(world, account);
        }
    }

    pub fn is_busy(&self, account: &str) -> bool {
        self.0.iter().any(|module| module.is_busy(account))
    }

    pub fn held_items(&self, account: &str) -> Vec<ItemInstance> {
        self.0.iter().flat_map(|module| module.held_items(account)).collect()
    }

    #[cfg(unix)]
    pub fn admin_status(&self) -> String {
        self.0.iter().map(|module| module.admin_status()).collect()
    }

    /// The names of the admin commands, each with a space after it.
    #[cfg(unix)]
    pub fn admin_help(&self) -> String {
        self.0.iter().flat_map(|module| module.admin_commands()).map(|name| format!("{name} ")).collect()
    }

    #[cfg(unix)]
    pub fn admin(&self, world: &World, line: &str) -> Option<String> {
        self.0.iter().find_map(|module| module.admin(world, line))
    }

    /// Answers a line that is not a command of the engine.
    pub fn command(&self, world: &World, name: &str, account: Option<&str>, session: u64, args: &[&str]) -> String {
        let Some(module) = self.0.iter().find(|module| module.commands().contains(&name)) else {
            return UNKNOWN.to_string();
        };
        let Some(account) = account else {
            return "fail login first\n".to_string();
        };
        module.command(world, &Call { account, session, name, args })
    }

    /// The modules of the pack `jx`.
    #[cfg(test)]
    pub fn of_jx(root: &DataRoot) -> Self {
        Self::of_jx_with(root, &[], &[])
    }

    #[cfg(test)]
    pub fn of_jx_with(
        root: &DataRoot,
        maps: &[LoadedMap],
        npcs: &[NpcInstance],
    ) -> Self {
        let pack = jx_data::Pack::open(jx_data::original_pack_dir()).expect("packs/jx");
        let modules = Self::of_pack(&pack.modules).expect("modules of packs/jx");
        modules.load(&WorldData {
            root,
            maps,
            npcs,
            trap_scripts: &HashMap::new(),
            map_names: &MapNames::of_jx(root, maps),
        });
        modules
    }

    /// The module itself, for a module that needs another one.
    pub fn get<M: ServerModule>(&self) -> Option<&M> {
        self.0.iter().find_map(|module| (module.as_ref() as &dyn Any).downcast_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str, &'static [&'static str], &'static [&'static str]);

    impl ServerModule for Fake {
        fn id(&self) -> &'static str {
            self.0
        }

        fn commands(&self) -> &'static [&'static str] {
            self.1
        }

        fn requires(&self) -> &'static [&'static str] {
            self.2
        }
    }

    fn choose(ids: &[&str]) -> Result<Vec<&'static str>, String> {
        let all: Vec<Box<dyn ServerModule>> =
            vec![
                Box::new(Fake("a", &["go"], &[])),
                Box::new(Fake("b", &["stop"], &[])),
                Box::new(Fake("c", &["go"], &[])),
                Box::new(Fake("d", &[], &["b"])),
            ];
        let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        Modules::pick(all, &ids).map(|on| on.0.iter().map(|module| module.id()).collect())
    }

    #[test]
    fn a_pack_chooses_modules_and_the_code_keeps_their_order() {
        assert_eq!(choose(&[]).unwrap(), Vec::<&str>::new());
        assert_eq!(choose(&["b", "a"]).unwrap(), ["a", "b"]);
    }

    #[test]
    fn a_wrong_choice_of_modules_is_an_error() {
        assert_eq!(choose(&["a", "x"]).unwrap_err(), "modules: there is no module x");
        assert_eq!(choose(&["a", "c"]).unwrap_err(), "modules: a and c both have the command go");
        assert_eq!(choose(&["a", "d"]).unwrap_err(), "modules: d needs b");
        assert_eq!(choose(&["d", "b"]).unwrap(), ["b", "d"]);
    }

    #[test]
    fn the_pack_of_the_original_game_switches_on_every_module() {
        let ids = |modules: &[Box<dyn ServerModule>]| modules.iter().map(|module| module.id()).collect::<Vec<_>>();
        assert_eq!(ids(&Modules::of_jx(&DataRoot::open(env!("CARGO_MANIFEST_DIR")).unwrap()).0), ids(&all()));
    }

    /// Only the list in this file knows the modules. The engine calls them through the hooks.
    #[test]
    fn the_engine_does_not_name_a_module() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files(&path, out);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    out.push(path);
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let (mut engine, mut modules) = (Vec::new(), Vec::new());
        files(&src, &mut engine);
        for entry in std::fs::read_dir(src.join("module")).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            if name != "mod" && !name.ends_with("_tests") {
                modules.push(name);
            }
        }
        assert_eq!(modules.len(), all().len() + usize::from(cfg!(not(feature = "simbot"))));
        for path in engine {
            let name = path.strip_prefix(&src).unwrap().to_str().unwrap();
            if name.starts_with("module") || name.contains("test") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            for module in &modules {
                assert!(!code.contains(&format!("module::{module}")), "{name} names the module {module}");
            }
        }
    }
}
