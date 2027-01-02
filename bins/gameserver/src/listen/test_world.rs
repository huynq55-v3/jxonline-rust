//! Worlds for the tests that need the bots or the real data of a map.

use super::*;

/// A test world with the real data of some maps: obstacles, monsters, NPCs, exits and safe zones.
pub(crate) fn new_real_test_world(host: crate::module::simbot::SimbotHost, map_ids: &[i32]) -> World {
    let mut w = new_simbot_test_world(host);
    let root = w.root.get_mut().unwrap();
    let slots = crate::world::load_worlds(root);
    let maps: Vec<LoadedMap> = map_ids
        .iter()
        .map(|id| crate::region::load_map(root, slots.iter().find(|s| s.id == *id).expect("slot")).expect("map"))
        .collect();
    w.npc_templates = jx_legacy_loader::load_npc_templates(root);
    w.gold_templates = jx_legacy_loader::load_npc_gold_templates(root);
    w.item_catalog = jx_legacy_loader::load_item_catalog(root);
    w.repair_params = jx_legacy_loader::load_repair_params(root);
    let mut npcs = build_npcs(root, &maps, &w.npc_templates);
    for npc in &mut npcs {
        crate::combat::apply_npc_passive_skill(npc, root, &w.player_tables);
    }
    w.map_objs = build_map_objs(root, &maps);
    w.trap_scripts = index_trap_scripts(root);
    (w.revive_positions, w.default_revive) = load_revive_positions(root);
    (w.safe_zones.ready, w.toggle_gate_tids) = build_safe_zones(root, &maps, &w.trap_scripts, &w.map_rules);
    *w.npcs.get_mut().unwrap() = npcs;
    for m in &maps {
        w.traps.ready.extend(m.traps.iter().map(|(&(gx, gy), &tid)| ((m.id, gx, gy), tid)));
        w.obstacles.ready.extend(m.obstacles.iter().map(|(&(rx, ry), g)| ((m.id, rx, ry), g.clone())));
        w.real_regions.insert(m.id, m.real_regions.clone());
        w.loaded_worlds.insert(m.id, (m.spawn_x, m.spawn_y));
    }
    (w.spawn_world, w.spawn_x, w.spawn_y) = spawn_of(&maps, jx_data::Start { map: 53, at: None });
    w
}

/// Receives what the server would save in `goddess`.
pub(crate) struct TestSaves(mpsc::Receiver<SaveJob>);

impl TestSaves {
    pub(crate) fn names(&self) -> Vec<String> {
        self.0.try_iter().map(|j| j.data.name).collect()
    }
}

impl World {
    pub(crate) fn watch_saves(&mut self) -> TestSaves {
        let (tx, rx) = mpsc::channel();
        self.save_tx = Some(tx);
        TestSaves(rx)
    }
}

pub(crate) fn new_simbot_test_world(host: crate::module::simbot::SimbotHost) -> World {
    let mut root = DataRoot::open(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"),
    )
    .expect("data/server");
    let player_tables = jx_legacy_loader::load_player_tables(&root);
    let missions = jx_legacy_loader::load_mission_manager(&mut root);
    let map_names = MapNames::of_jx(&root, &[]);
    let modules = Modules::of_jx(&root);
    crate::module::admin_card::set_admins(&modules, &["gm"]);
    modules.get::<crate::module::simbot::SimbotModule>().unwrap().set_host(Some(host));
    World {
        accounts: Mutex::new(HashMap::new()),
        spawn_world: 53,
        spawn_x: 1600,
        spawn_y: 3200,
        frames: AtomicU64::new(0),
        next_session: AtomicU64::new(1),
        push_txs: Mutex::new(HashMap::new()),
        swapped_home: Mutex::new(HashMap::new()),
            world_chat_last_tick: Mutex::new(HashMap::new()),
        quest_tp_last_tick: Mutex::new(HashMap::new()),
        goddess: None,
        modules,
        save_tx: None,
        tickets: Arc::new(Mutex::new(HashMap::new())),
        online_count: Arc::new(AtomicU32::new(0)),
        bishop_tx: None,
        root: Mutex::new(root),
        player_tables,
        loaded_worlds: HashMap::new(),
        indoor_worlds: HashSet::new(),
        revive_positions: HashMap::new(),
        default_revive: HashMap::new(),
        npcs: Mutex::new(Vec::new()),
        npc_script_params: Default::default(),
        map_objs: Vec::new(),
        late_maps: None,
        gold_templates: NpcGoldTemplateTable::default(),
        npc_templates: NpcTemplateTable::default(),
        item_catalog: ItemCatalog::default(),
        repair_params: crate::item::RepairParams::default(),
        ground_items: Mutex::new(Vec::new()),
        next_uid: AtomicU32::new(1),
        obstacles: Default::default(),
        real_regions: Default::default(),
        playable_cache: Default::default(),
        teams: Mutex::new(crate::team::TeamManager::default()),
        missions: Mutex::new(missions),
        battles: Default::default(),
        map_info_files: Default::default(),
        dynamic_traps: Default::default(),
        dynamic_trap_scripts: Default::default(),
        cleared_trap_worlds: Default::default(),
        projectiles: Mutex::new(Vec::new()),
        missiles: Mutex::new(Vec::new()),
        pending_melee: Mutex::new(Vec::new()),
        pending_casts: Mutex::new(Vec::new()),
        laid_traps: Default::default(),
        traps: Default::default(),
        trap_scripts: HashMap::new(),
        map_rules: MapRules::of_jx(),
        safe_zones: Default::default(),
        toggle_gate_tids: HashSet::new(),
        no_spawn_worlds: Default::default(),
        map_names,
        pending_dismiss_mates: Default::default(),
        social: Default::default(),
        tongs: Default::default(),
    }
}
