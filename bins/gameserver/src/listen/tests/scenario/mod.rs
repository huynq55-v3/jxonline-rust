use super::*;
use crate::item::{ItemCatalog, ItemInstance};
use crate::player::{CharacterStats, PlayerSkill};
use std::path::Path;

/// Configuration for spawning a single minimal player inside a scenario world.
#[derive(Clone, Debug)]
struct PlayerCfg {
    acct: &'static str,
    name: &'static str,
    faction: &'static str,
    series: u8,
    camp: i32,
    pk_mode: u8,
    pk_value: i32,
    team_id: u32,
    level: i32,
    x: i32,
    y: i32,
    life: i32,
    mana: i32,
    fight_state: i32,
    weapon_particular: Option<u16>,
    skills: Vec<(u16, i32)>,
}

impl PlayerCfg {
    fn new(acct: &'static str, name: &'static str) -> Self {
        Self {
            acct,
            name,
            faction: "",
            series: 0,
            camp: 1,
            pk_mode: 0,
            pk_value: 0,
            team_id: 0,
            level: 80,
            x: 1000,
            y: 1000,
            life: 10_000,
            mana: 5_000,
            fight_state: 1,
            weapon_particular: None,
            skills: Vec::new(),
        }
    }
}

/// Configuration for spawning a minimal stationary target dummy NPC.
#[derive(Clone, Debug)]
struct DummyCfg {
    id: u32,
    name: &'static str,
    x: i32,
    y: i32,
    hp: i32,
    def: i32,
    phys_res: i32,
    fire_res: i32,
}

impl DummyCfg {
    fn new(id: u32, x: i32, y: i32, hp: i32) -> Self {
        Self {
            id,
            name: "Dummy",
            x,
            y,
            hp,
            def: 10,
            phys_res: 0,
            fire_res: 0,
        }
    }
}

#[derive(Clone, Debug)]
struct StepRecord {
    name: String,
    expected: String,
    actual: String,
    passed: bool,
    output: String,
}

struct ScenarioReport {
    title: String,
    steps: Vec<StepRecord>,
}

impl ScenarioReport {
    fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            steps: Vec::new(),
        }
    }

    fn record(
        &mut self,
        name: impl Into<String>,
        expected: impl Into<String>,
        actual: impl Into<String>,
        passed: bool,
        output: impl Into<String>,
    ) {
        self.steps.push(StepRecord {
            name: name.into(),
            expected: expected.into(),
            actual: actual.into(),
            passed,
            output: output.into(),
        });
    }

    fn to_markdown(&self) -> String {
        let mut s = format!("### Scenario: {}\n\n", self.title);
        s.push_str("| Bước | Kỳ vọng | Thực tế | Kết quả |\n");
        s.push_str("|---|---|---|---|\n");
        for st in &self.steps {
            let status = if st.passed { "PASS" } else { "FAIL" };
            let exp = st.expected.replace('\n', " / ");
            let act = st.actual.replace('\n', " / ");
            s.push_str(&format!("| {} | {} | {} | {} |\n", st.name, exp, act, status));
        }
        let failed: Vec<&StepRecord> = self.steps.iter().filter(|st| !st.passed).collect();
        if !failed.is_empty() {
            s.push_str("\n#### Chi tiết bước FAIL\n");
            for st in failed {
                let snippet = st.output.replace('\n', " | ");
                s.push_str(&format!("- **{}**: `{}`\n", st.name, snippet));
            }
        }
        s
    }

    fn assert_all_passed(&self) {
        let md = self.to_markdown();
        println!("{md}");
        assert!(
            self.steps.iter().all(|s| s.passed),
            "Scenario failed:\n{md}"
        );
    }
}

/// Minimal headless world for deterministic PvE and PvP/PK scenario testing.
struct ScenarioWorld {
    world: World,
    world_id: i32,
    next_session: u64,
}

impl ScenarioWorld {
    fn from_server_data(world_id: i32) -> Option<Self> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        if !path.is_dir() {
            return None;
        }
        let root = DataRoot::open(path).ok()?;
        let tables = PlayerTables::load(&root);
        let catalog = ItemCatalog::load(&root);
        let mut obstacles = HashMap::new();
        let ((rx, ry), _, _, _) = jx_data::locate_with_offset(1000, 1000);
        for dx in -1..=1 {
            for dy in -1..=1 {
                obstacles.insert((world_id, rx + dx, ry + dy), Box::new([0u8; 512]));
            }
        }
        let world = World {
            accounts: Default::default(),
            admin_card_accounts: Default::default(),
            spawn_world: world_id,
            spawn_x: 1000,
            spawn_y: 1000,
            frames: AtomicU64::new(100),
            next_session: Default::default(),
            push_txs: Mutex::new(HashMap::new()),
            goddess: None,
            ladder: Default::default(),
            save_tx: None,
            tickets: Default::default(),
            online_count: Default::default(),
            bishop_tx: None,
            player_tables: tables,
            item_catalog: catalog,
            quest_guide: QuestGuideIndex::build(&root, &[], &[], &HashMap::new()),
            root: Mutex::new(root),
            loaded_worlds: Default::default(),
            indoor_worlds: Default::default(),
            revive_positions: Default::default(),
            default_revive: Default::default(),
            npcs: Default::default(),
            map_objs: Default::default(),
            gold_templates: Default::default(),
            npc_templates: Default::default(),
            repair_params: Default::default(),
            ground_items: Default::default(),
            next_uid: AtomicU32::new(1),
            obstacles,
            trades: Default::default(),
            teams: Default::default(),
            missions: Default::default(),
            npc_script_params: Default::default(),
            projectiles: Default::default(),
            missiles: Default::default(),
            pending_melee: Default::default(),
            pending_casts: Default::default(),
            laid_traps: Default::default(),
            pending_dismiss_mates: Default::default(),
            traps: Default::default(),
            trap_scripts: Default::default(),
            safe_zones: Default::default(),
            toggle_gate_tids: Default::default(),
            #[cfg(feature = "simbot")]
            simbot: Default::default(),
        };
        Some(Self {
            world,
            world_id,
            next_session: 1,
        })
    }

    fn spawn_player(&mut self, cfg: PlayerCfg) -> u32 {
        let mut stats = CharacterStats::new_wood(&self.world.player_tables);
        stats.faction = cfg.faction.into();
        stats.series = cfg.series;
        stats.camp = cfg.camp;
        stats.cur_camp = cfg.camp;
        stats.pk_mode = cfg.pk_mode;
        stats.pk_value = cfg.pk_value;
        stats.level = cfg.level;
        stats.fight_state = cfg.fight_state;
        stats.life_max = cfg.life;
        stats.life = cfg.life;
        stats.mana_max = cfg.mana;
        stats.mana = cfg.mana;
        stats.skills = cfg
            .skills
            .into_iter()
            .map(|(id, level)| PlayerSkill { id, level, exp: 0 })
            .collect();
        if let Some(particular) = cfg.weapon_particular {
            let mut weapon: ItemInstance =
                ItemCatalog::make_sect_gold_weapons("天忍教", &mut || self.world.next_uid.fetch_add(1, Ordering::Relaxed))
                    .remove(0);
            weapon.particular = particular;
            stats.equipped[2] = Some(weapon);
            stats.recalc_equip_bonuses(&self.world.player_tables);
            stats.life = cfg.life;
            stats.life_max = cfg.life;
            stats.mana = cfg.mana;
            stats.mana_max = cfg.mana;
        }
        let role = Role {
            name: cfg.name.into(),
            world: self.world_id,
            x: cfg.x,
            y: cfg.y,
            stats,
            stat_dirty: false,
            inv_dirty: false,
            last_combat_tick: 0,
            last_trap_id: 0,
            dialog: None,
            pending_events: Vec::new(),
            pending_msgs: Vec::new(),
            pending_warp: None,
            open_box_at: None,
            open_shop_at: None,
            open_shop_id: 0,
            open_ktc: false,
            active_aura: None,
            status: crate::combat::CombatStatus::default(),
            last_move_at: None,
            action_ready_frame: 0,
            skill_next_cast_frame: HashMap::new(),
            last_chat_tick: None,
            pk_switch_at: None,
            revenge: None,
            dir: 0,
            last_pushed_sflags: 0,
            team_id: cfg.team_id,
            is_simbot: false,
        };
        let sid = self.next_session;
        self.next_session += 1;
        self.world.accounts.lock().unwrap().insert(
            cfg.acct.into(),
            Account {
                password: String::new(),
                role: Some(role),
                active_session: Some(sid),
            },
        );
        crate::team::fnv1a(cfg.acct)
    }

    fn spawn_dummy(&self, cfg: DummyCfg) -> u32 {
        let mut npc = test_npc(self.world_id, cfg.id, cfg.x, cfg.y, cfg.name);
        npc.hp = cfg.hp;
        npc.hp_max = cfg.hp;
        npc.base_hp_max = cfg.hp;
        npc.def = cfg.def;
        npc.base_def = cfg.def;
        npc.phys_res = cfg.phys_res;
        npc.base_phys_res = cfg.phys_res;
        npc.fire_res = cfg.fire_res;
        npc.base_fire_res = cfg.fire_res;
        self.world.npcs.lock().unwrap().push(npc);
        cfg.id
    }

    fn with_role_mut<F: FnOnce(&mut Role)>(&self, acct: &str, f: F) {
        let mut accounts = self.world.accounts.lock().unwrap();
        let role = accounts
            .get_mut(acct)
            .and_then(|a| a.role.as_mut())
            .expect("role exists");
        f(role);
    }

    fn role_snapshot(&self, acct: &str) -> (i32, i32, u8, i32, usize) {
        let accounts = self.world.accounts.lock().unwrap();
        let r = accounts[acct].role.as_ref().unwrap();
        (
            r.stats.life,
            r.stats.mana,
            r.stats.pk_mode,
            r.stats.pk_value,
            r.stats.skill_states.len(),
        )
    }

    fn dummy_hp(&self, id: u32) -> i32 {
        self.world
            .npcs
            .lock()
            .unwrap()
            .iter()
            .find(|n| n.id == id)
            .map(|n| n.hp)
            .unwrap_or(0)
    }

    fn exec(&self, acct: &str, cmd: &str) -> String {
        let sid = self
            .world
            .accounts
            .lock()
            .unwrap()
            .get(acct)
            .and_then(|a| a.active_session)
            .unwrap_or(1);
        let mut acc = Some(acct.to_string());
        command(cmd, &mut acc, sid, &self.world)
    }

    fn tick(&self, frames: u64) {
        for _ in 0..frames {
            let now = self.world.frames.fetch_add(1, Ordering::Relaxed) + 1;
            tick_pending_casts(&self.world, now);
            tick_pending_melee(&self.world, now);
            tick_projectiles(&self.world, now);
            tick_missiles(&self.world, now);
            let mut accounts = self.world.accounts.lock().unwrap();
            crate::pk::tick(&mut accounts, now);
        }
    }

    fn clear_combat_queues(&self) {
        self.world.missiles.lock().unwrap().clear();
        self.world.projectiles.lock().unwrap().clear();
        self.world.pending_casts.lock().unwrap().clear();
        self.world.pending_melee.lock().unwrap().clear();
    }
}


#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_boss_gold_ai_movement_586() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("AI di chuyển của Boss Hoàng Kim 562 (#586)");

    sc.spawn_player(PlayerCfg {
        acct: "p_boss",
        name: "Hero",
        faction: "天忍教",
        series: 3,
        camp: 1,
        pk_mode: 0,
        pk_value: 0,
        fight_state: 1,
        x: 51_200,
        y: 102_400,
        life: 100_000,
        mana: 10_000,
        weapon_particular: None,
        team_id: 0,
        level: 95,
        skills: Vec::new(),
    });
    let p = "p_boss".to_string();

    let root = sc.world.root.lock().unwrap();
    let npc_templates = crate::combat::NpcTemplateTable::load(&root);
    let mut boss = crate::combat::build_npc_from_template(
        &root,
        &npc_templates,
        900_001,
        53,
        562,
        95,
        51_280,
        102_400,
        "Đạo Thanh Chân Nhân".into(),
        1,
    )
    .expect("template 562 Đạo Thanh Chân Nhân");
    boss.spawn_x = 51_200;
    boss.spawn_y = 102_400;
    boss.aggro = Some(p.clone());

    let mut npcs = vec![boss];
    let mut projs = Vec::new();
    let mut ground = Vec::new();
    let next_uid = AtomicU32::new(1);
    let leaders = HashMap::new();
    let mut obs = HashMap::new();
    for rx in 98..=102 {
        for ry in 98..=102 {
            obs.insert((53, rx, ry), Box::new([0u8; 16 * 32]));
        }
    }
    let safe = HashMap::new();
    let gold = crate::combat::NpcGoldTemplateTable::default();

    let mut prev_target: Option<(i32, i32)> = None;
    let mut flips = 0usize;
    let mut same_target_streak = 0usize;
    let mut max_streak = 0usize;
    let mut committed_ticks = 0usize;
    for t in 1..=90u64 {
        let mut accounts = sc.world.accounts.lock().unwrap();
        crate::combat::tick_npcs_with_skills(
            t,
            Some(&root),
            &mut projs,
            &mut accounts,
            &mut npcs,
            &gold,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &obs,
            &safe,
            &leaders,
        );
        drop(accounts);
        let cur = npcs[0].patrol_target;
        if let Some(pt) = cur {
            committed_ticks += 1;
            if prev_target == Some(pt) {
                same_target_streak += 1;
            } else {
                if prev_target.is_some() {
                    flips += 1;
                }
                same_target_streak = 1;
                prev_target = Some(pt);
            }
            max_streak = max_streak.max(same_target_streak);
        } else {
            prev_target = None;
            same_target_streak = 0;
        }
    }

    let player_hp_after = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get(&p)
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .life;
    report.record(
        "Boss 562 giữ mục tiêu CommonAction (không random lại mỗi tick)",
        "committed_ticks == 0 || max_streak >= 2",
        format!("committed_ticks={committed_ticks}, max_streak={max_streak}, flips={flips}"),
        committed_ticks == 0 || max_streak >= 2,
        "",
    );
    report.record(
        "Boss 562 vẫn gây sát thương cho người chơi",
        "HP < 100000",
        format!("HP={player_hp_after}"),
        player_hp_after < 100_000,
        "",
    );

    // Close-range reposition check (`dist == 0` -> `KeepAttackRange` steps away).
    npcs[0].patrol_target = None;
    npcs[0].x = 51_200;
    npcs[0].y = 102_400;
    npcs[0].next_attack_tick = 0;
    npcs[0].state = crate::combat::NpcState::Stand;
    npcs[0].skills = [(1, 1), (0, 0), (0, 0), (0, 0)];
    npcs[0].ai_params = [0, 100, 0, 0, 0, 0, 0, 0, 0];
    {
        let mut accounts = sc.world.accounts.lock().unwrap();
        crate::combat::tick_npcs_with_skills(
            100,
            Some(&root),
            &mut projs,
            &mut accounts,
            &mut npcs,
            &gold,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &obs,
            &safe,
            &leaders,
        );
    }
    let moved_dist = crate::combat::scene_dist(npcs[0].x, npcs[0].y, 51_200, 102_400);
    report.record(
        "Boss đứng trùng ô (dist=0) lùi ra theo KeepAttackRange",
        "dist > 0 && state == Walk",
        format!("dist={moved_dist:.1}, state={:?}", npcs[0].state),
        moved_dist > 0.0 && npcs[0].state == crate::combat::NpcState::Walk,
        "",
    );

    // Long-range combat check (450px — Thiên Ngoại Lưu Tinh range) on Boss 562:
    // `Skill1=368` (melee) while `Skill3/4=365` (Lua `skill_attackradius` = 480).
    // `m_AiParam[10]` uses max radius across all 4 slots so the boss stays in combat
    // (casts ranged skill 365 and closes distance on melee skill rolls) instead of roaming.
    {
        let mut accounts = sc.world.accounts.lock().unwrap();
        let role = accounts.get_mut(&p).unwrap().role.as_mut().unwrap();
        role.x = 51_200;
        role.y = 102_400;
        role.stats.life = 100_000;
        role.stats.fight_state = 1;
    }
    let mut boss_ranged = crate::combat::build_npc_from_template(
        &root,
        &npc_templates,
        900_002,
        53,
        562,
        95,
        51_650,
        102_400,
        "Đạo Thanh Chân Nhân".into(),
        1,
    )
    .expect("template 562 Đạo Thanh Chân Nhân");
    boss_ranged.spawn_x = 51_650;
    boss_ranged.spawn_y = 102_400;
    boss_ranged.aggro = Some(p.clone());
    boss_ranged.next_ai_tick = 0;
    boss_ranged.next_attack_tick = 0;
    boss_ranged.patrol_target = None;
    boss_ranged.state = crate::combat::NpcState::Stand;
    let mut ranged_npcs = vec![boss_ranged];
    let mut ranged_projs = Vec::new();
    let mut min_dist = crate::combat::scene_dist(ranged_npcs[0].x, ranged_npcs[0].y, 51_200, 102_400);
    let mut saw_ncast = false;
    for t in 1..=60u64 {
        let mut accounts = sc.world.accounts.lock().unwrap();
        crate::combat::tick_npc_projectiles(
            t,
            &mut ranged_projs,
            &mut accounts,
            &mut ranged_npcs,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &leaders,
        );
        crate::combat::tick_npcs_with_skills(
            t,
            Some(&root),
            &mut ranged_projs,
            &mut accounts,
            &mut ranged_npcs,
            &gold,
            &sc.world.player_tables,
            &mut ground,
            &next_uid,
            &obs,
            &safe,
            &leaders,
        );
        if let Some(role) = accounts.get_mut(&p).and_then(|a| a.role.as_mut()) {
            if role.pending_events.iter().any(|e| e.starts_with("ncast ")) {
                saw_ncast = true;
            }
            role.pending_events.clear();
        }
        drop(accounts);
        let d = crate::combat::scene_dist(ranged_npcs[0].x, ranged_npcs[0].y, 51_200, 102_400);
        min_dist = min_dist.min(d);
    }
    let hp_ranged_after = sc
        .world
        .accounts
        .lock()
        .unwrap()
        .get(&p)
        .unwrap()
        .role
        .as_ref()
        .unwrap()
        .stats
        .life;
    report.record(
        "Boss 562 ở 450px áp sát khi roll skill cận chiến",
        "min_dist < 400.0",
        format!("min_dist={min_dist:.1}"),
        min_dist < 400.0,
        "",
    );
    report.record(
        "Boss 562 ở 450px tung skill tầm xa và gây sát thương",
        "saw_ncast && hp < 100000",
        format!("saw_ncast={saw_ncast}, hp={hp_ranged_after}"),
        saw_ncast && hp_ranged_after < 100_000,
        "",
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_boss_ha_nhan_nga_server_missiles() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Boss Đại Hoàng Kim Hà Nhân Ngã (#594) — đạn server thật");
    let mut target_cfg = PlayerCfg::new("target", "TargetPlayer");
    target_cfg.faction = "天忍教";
    target_cfg.level = 95;
    target_cfg.fight_state = 1;
    target_cfg.x = 51_200;
    target_cfg.y = 102_400;
    target_cfg.life = 100_000;
    target_cfg.mana = 10_000;
    let target_hash = sc.spawn_player(target_cfg);
    let mut ally_cfg = PlayerCfg::new("ally", "AllyPlayer");
    ally_cfg.faction = "天忍教";
    ally_cfg.level = 95;
    ally_cfg.fight_state = 1;
    ally_cfg.x = 51_200;
    ally_cfg.y = 102_432;
    ally_cfg.life = 100_000;
    ally_cfg.mana = 10_000;
    let _ally_hash = sc.spawn_player(ally_cfg);
    let (target_tx, target_rx) = std::sync::mpsc::channel();
    let (ally_tx, ally_rx) = std::sync::mpsc::channel();
    {
        let accounts = sc.world.accounts.lock().unwrap();
        let t_sid = accounts["target"].active_session.unwrap();
        let a_sid = accounts["ally"].active_session.unwrap();
        drop(accounts);
        let mut txs = sc.world.push_txs.lock().unwrap();
        txs.insert(t_sid, target_tx);
        txs.insert(a_sid, ally_tx);
    }

    let npc_templates = {
        let root = sc.world.root.lock().unwrap();
        crate::combat::NpcTemplateTable::load(&root)
    };
    let gold = crate::combat::NpcGoldTemplateTable::default();
    let mut obs = HashMap::new();
    for rx in 98..=102 {
        for ry in 98..=102 {
            obs.insert((53, rx, ry), Box::new([0u8; 16 * 32]));
        }
    }
    sc.world.obstacles.extend(obs.clone());
    let safe = HashMap::new();
    let leaders = HashMap::new();
    let next_uid = AtomicU32::new(1);
    let mut ground = Vec::new();

    let mut run_boss_case = |start_x: i32, ai_params: [i32; 9], frames: u64, base_tick: u64| {
        sc.world.missiles.lock().unwrap().clear();
        while target_rx.try_recv().is_ok() {}
        while ally_rx.try_recv().is_ok() {}
        {
            let mut accounts = sc.world.accounts.lock().unwrap();
            for acct in ["target", "ally"] {
                let role = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
                role.stats.life = 100_000;
                role.stats.fight_state = 1;
                role.pending_events.clear();
            }
        }
        let mut boss = {
            let root = sc.world.root.lock().unwrap();
            crate::combat::build_npc_from_template(
                &root,
                &npc_templates,
                900_745,
                53,
                745,
                95,
                start_x,
                102_400,
                "Hà Nhân Ngã".into(),
                2,
            )
            .expect("template 745 Hà Nhân Ngã")
        };
        let skills_loaded = boss.skills;
        boss.spawn_x = start_x;
        boss.spawn_y = 102_400;
        boss.aggro = Some("target".into());
        boss.ai_mode = 1;
        boss.ai_max_time = 100;
        boss.ai_params = ai_params;
        boss.next_ai_tick = 0;
        boss.next_attack_tick = 0;
        boss.patrol_target = None;
        boss.state = crate::combat::NpcState::Stand;
        {
            let mut npcs = sc.world.npcs.lock().unwrap();
            npcs.clear();
            npcs.push(boss);
        }
        let mut projs = Vec::new();
        let mut npc_casts = Vec::new();
        let mut target_ncasts = Vec::new();
        let mut ally_ncasts = Vec::new();
        for i in 1..=frames {
            let now = base_tick + i;
            sc.world.frames.store(now, Ordering::Relaxed);
            // Keep boss from casting a second volley during the same measurement window.
            if i == 2 {
                if let Some(b) = sc.world.npcs.lock().unwrap().first_mut() {
                    b.next_attack_tick = base_tick + frames + 100;
                }
            }
            {
                let mut accounts = sc.world.accounts.lock().unwrap();
                let mut npcs = sc.world.npcs.lock().unwrap();
                let _ = crate::combat::tick_npc_projectiles(
                    now,
                    &mut projs,
                    &mut accounts,
                    &mut npcs,
                    &sc.world.player_tables,
                    &mut ground,
                    &next_uid,
                    &leaders,
                );
                let root = sc.world.root.lock().unwrap();
                let _ = crate::combat::tick_npcs_with_skill_casts(
                    now,
                    Some(&root),
                    &mut projs,
                    Some(&mut npc_casts),
                    &mut accounts,
                    &mut npcs,
                    &gold,
                    &sc.world.player_tables,
                    &mut ground,
                    &next_uid,
                    &obs,
                    &safe,
                    &leaders,
                );
                if let Some(r) = accounts.get_mut("target").and_then(|a| a.role.as_mut()) {
                    target_ncasts.extend(r.pending_events.drain(..).filter(|e| e.starts_with("ncast ")));
                }
                if let Some(r) = accounts.get_mut("ally").and_then(|a| a.role.as_mut()) {
                    ally_ncasts.extend(r.pending_events.drain(..).filter(|e| e.starts_with("ncast ")));
                }
            }
            for cast in npc_casts.drain(..) {
                crate::listen::combat_tick::spawn_npc_skill_missiles(&sc.world, &cast, 0, now);
            }
            tick_missiles(&sc.world, now);
        }
        let target_pushes: Vec<String> = target_rx.try_iter().collect();
        let ally_pushes: Vec<String> = ally_rx.try_iter().collect();
        let (target_hp, ally_hp) = {
            let accounts = sc.world.accounts.lock().unwrap();
            (
                accounts["target"].role.as_ref().unwrap().stats.life,
                accounts["ally"].role.as_ref().unwrap().stats.life,
            )
        };
        (skills_loaded, target_ncasts, ally_ncasts, target_pushes, ally_pushes, target_hp, ally_hp)
    };

    let mnew_for = |pushes: &[String], sid: u16| -> Vec<Vec<String>> {
        let sid_s = sid.to_string();
        pushes
            .iter()
            .filter_map(|l| {
                let f: Vec<String> = l.split_whitespace().map(str::to_string).collect();
                (f.first().map(String::as_str) == Some("mnew")
                    && f.get(3).map(String::as_str) == Some(sid_s.as_str()))
                .then_some(f)
            })
            .collect()
    };

    // Case 1: Skill 357 (Phi Long Tại Thiên Lv.20) -> 4 homing missiles + child explosion 389.
    let (skills_loaded, t_nc, a_nc, t_push, _a_push, t_hp, a_hp) =
        run_boss_case(51_500, [0, 100, 0, 0, 0, 0, 0, 0, 0], 40, 100);
    let m357 = mnew_for(&t_push, 357);
    let m389 = mnew_for(&t_push, 389);
    let want_arg = -(target_hash as i64);
    let all_357_follow = m357.len() == 4
        && m357.iter().all(|f| f.get(9).map(String::as_str) == Some("5") && f.get(12).and_then(|v| v.parse::<i64>().ok()) == Some(want_arg));
    let has_hit_end = t_push.iter().any(|l| l.starts_with("mend ") && l.trim_end().ends_with(" hit"));
    let ncast_357_ok = t_nc.iter().any(|e| e.starts_with("ncast 900745 357 ") && e.ends_with(" 20 srv"))
        && a_nc.iter().any(|e| e.starts_with("ncast 900745 357 ") && e.ends_with(" 20 srv"));
    report.record(
        "Boss 745 Hà Nhân Ngã nạp đúng bộ skill Lv.20",
        "[(357,20),(128,20),(359,20),(359,20)]",
        format!("{skills_loaded:?}"),
        skills_loaded == [(357, 20), (128, 20), (359, 20), (359, 20)],
        "",
    );
    report.record(
        "Skill 357 (Phi Long Tại Thiên Lv.20) bắn 4 rồng bám người + nổ 389",
        "mnew(357)=4 (mk=5, arg<0), mnew(389)>=1, mend hit, target & ally mất HP, ncast 20 srv cả 2",
        format!(
            "m357={}, follow_ok={all_357_follow}, m389={}, hit_end={has_hit_end}, hp={t_hp}/{a_hp}, ncast_ok={ncast_357_ok}",
            m357.len(),
            m389.len()
        ),
        all_357_follow && !m389.is_empty() && has_hit_end && t_hp < 100_000 && a_hp < 100_000 && ncast_357_ok,
        "",
    );

    // Case 2: Skill 359 (Thiên Hạ Vô Cẩu Lv.20) -> 3 homing missiles.
    let (_s, t_nc, a_nc, t_push, _a_push, t_hp, a_hp) =
        run_boss_case(51_500, [0, 0, 0, 100, 0, 0, 0, 0, 0], 40, 200);
    let m359 = mnew_for(&t_push, 359);
    let all_359_follow = m359.len() == 3
        && m359.iter().all(|f| f.get(9).map(String::as_str) == Some("5") && f.get(12).and_then(|v| v.parse::<i64>().ok()) == Some(want_arg));
    let has_hit_359 = t_push.iter().any(|l| l.starts_with("mend ") && l.trim_end().ends_with(" hit"));
    let ncast_359_ok = t_nc.iter().any(|e| e.starts_with("ncast 900745 359 ") && e.ends_with(" 20 srv"))
        && a_nc.iter().any(|e| e.starts_with("ncast 900745 359 ") && e.ends_with(" 20 srv"));
    report.record(
        "Skill 359 (Thiên Hạ Vô Cẩu Lv.20) bắn 3 bổng bám người",
        "mnew(359)=3 (mk=5, arg<0), mend hit, target mất HP, ncast 20 srv cả 2",
        format!("m359={}, follow_ok={all_359_follow}, hit_end={has_hit_359}, hp={t_hp}/{a_hp}, ncast_ok={ncast_359_ok}", m359.len()),
        all_359_follow && has_hit_359 && t_hp < 100_000 && ncast_359_ok,
        "",
    );

    // Case 3: Skill 128 (Kháng Long Hữu Hối Lv.20) -> 15 spread missiles (distance 140px <= 160px flight range).
    let (_s, t_nc, a_nc, t_push, _a_push, t_hp, a_hp) =
        run_boss_case(51_340, [0, 0, 100, 0, 0, 0, 0, 0, 0], 40, 300);
    let m128 = mnew_for(&t_push, 128);
    let mend_128: Vec<&String> = t_push.iter().filter(|l| l.starts_with("mend ")).collect();
    let ncast_128_ok = t_nc.iter().any(|e| e.starts_with("ncast 900745 128 ") && e.ends_with(" 20 srv"))
        && a_nc.iter().any(|e| e.starts_with("ncast 900745 128 ") && e.ends_with(" 20 srv"));
    report.record(
        "Skill 128 (Kháng Long Hữu Hối Lv.20) bắn 15 rồng rẻ quạt",
        "mnew(128)=15, target mất HP, ncast 20 srv cả 2",
        format!("m128={}, hp={t_hp}/{a_hp}, ncast_ok={ncast_128_ok}, mend_sample={:?}", m128.len(), mend_128.first()),
        m128.len() == 15 && t_hp < 100_000 && ncast_128_ok,
        "",
    );

    // Case 4: Close range (`dist = 80px <= 112px`) still emits `ncast ... 20 srv` and 4 missiles for 357.
    let (_s, t_nc, a_nc, t_push, _a_push, t_hp, _a_hp) =
        run_boss_case(51_280, [0, 100, 0, 0, 0, 0, 0, 0, 0], 40, 400);
    let m357_close = mnew_for(&t_push, 357);
    let ncast_close_ok = t_nc.iter().any(|e| e.starts_with("ncast 900745 357 ") && e.ends_with(" 20 srv"))
        && a_nc.iter().any(|e| e.starts_with("ncast 900745 357 ") && e.ends_with(" 20 srv"));
    report.record(
        "Skill 357 tầm gần (dist=80px <= 112px) vẫn gửi ncast srv và 4 rồng",
        "mnew(357)=4, target mất HP, ncast 20 srv cả 2",
        format!("m357={}, hp={t_hp}, ncast_ok={ncast_close_ok}", m357_close.len()),
        m357_close.len() == 4 && t_hp < 100_000 && ncast_close_ok,
        "",
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

mod cuiyan;
mod pvp;
#[cfg(feature = "simbot")]
mod simbot;
mod tianren;
mod wudang;
